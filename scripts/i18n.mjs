// Outils de traduction d'anvaya (docs/i18n.md).
//
//   node scripts/i18n.mjs extraire              messages Angular (ng extract-i18n) et Rust (tr!)
//   node scripts/i18n.mjs fusionner             retire les traductions orphelines, prépare les lots
//   node scripts/i18n.mjs verifier [--complet]  contrôle les traductions (--complet : aucune ne manque)
//   node scripts/i18n.mjs reperer [chemin]      textes français non balisés (--details pour la liste)
//   node scripts/i18n.mjs integrer [langue]     reporte les traductions des lots dans les catalogues
//
// Fichiers suivis : src/locale/messages.json (source Angular), src/locale/messages.<langue>.json,
// src-tauri/i18n/source.json (source Rust), src-tauri/i18n/<langue>.json, src/locale/glossaire.json.
// Fichiers de travail (non suivis) : .i18n/ (contexte des messages, lots de traduction).
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const racine = join(dirname(fileURLToPath(import.meta.url)), "..");
const LANGUES = ["en-GB", "es-ES"];
const SEPARATEUR_SENS = "\u0004";
const TRAVAIL = join(racine, ".i18n");
const CHEMINS = {
  sourceAngular: join(racine, "src/locale/messages.json"),
  cibleAngular: (l) => join(racine, `src/locale/messages.${l}.json`),
  contexteAngular: join(TRAVAIL, "contexte.xlf"),
  sourceRust: join(racine, "src-tauri/i18n/source.json"),
  cibleRust: (l) => join(racine, `src-tauri/i18n/${l}.json`),
  contexteRust: join(TRAVAIL, "contexte-rust.json"),
  glossaire: join(racine, "src/locale/glossaire.json"),
};

const args = process.argv.slice(3);
const option = (nom) => args.includes(`--${nom}`);
const positionnels = args.filter((a) => !a.startsWith("--"));

const lireJson = (chemin, defaut) => (existsSync(chemin) ? JSON.parse(readFileSync(chemin, "utf8")) : defaut);
const ecrireJson = (chemin, valeur) => {
  mkdirSync(dirname(chemin), { recursive: true });
  // Écriture atomique : plusieurs traducteurs lancent `integrer` en même temps.
  const temporaire = `${chemin}.${process.pid}.tmp`;
  writeFileSync(temporaire, JSON.stringify(valeur, null, 2) + "\n");
  renameSync(temporaire, chemin);
};
const chemin = (absolu) => relative(racine, absolu).replaceAll("\\", "/");

function fichiers(dossier, filtre) {
  const sortie = [];
  for (const nom of readdirSync(dossier)) {
    const complet = join(dossier, nom);
    if (statSync(complet).isDirectory()) sortie.push(...fichiers(complet, filtre));
    else if (filtre(complet)) sortie.push(complet);
  }
  return sortie;
}

// ---------------------------------------------------------------------------
// Extraction
// ---------------------------------------------------------------------------

function ng(...arguments_) {
  const cli = join(racine, "node_modules/@angular/cli/bin/ng.js");
  execFileSync(process.execPath, [cli, ...arguments_], { cwd: racine, stdio: ["ignore", "ignore", "inherit"] });
}

function extraireAngular() {
  ng("extract-i18n", "--format", "json", "--out-file", "messages.json", "--output-path", "src/locale");
  ng("extract-i18n", "--format", "xlf2", "--out-file", "contexte.xlf", "--output-path", ".i18n");
}

/** Littéraux de chaîne Rust : "…" (échappements), r"…", r#"…"#. Renvoie [texte, fin] ou null. */
function litteralRust(src, i) {
  let j = i;
  if (src[j] === "r") {
    j++;
    let dieses = 0;
    while (src[j] === "#") (dieses++, j++);
    if (src[j] !== '"') return null;
    const fin = src.indexOf('"' + "#".repeat(dieses), j + 1);
    return fin < 0 ? null : [src.slice(j + 1, fin), fin + 1 + dieses];
  }
  if (src[j] !== '"') return null;
  let texte = "";
  for (j++; j < src.length; j++) {
    const c = src[j];
    if (c === '"') return [texte, j + 1];
    if (c !== "\\") {
      texte += c;
      continue;
    }
    const e = src[++j];
    if (e === "\n" || e === "\r") {
      // Continuation de ligne : l'échappement mange le saut et les blancs qui suivent.
      while (/\s/.test(src[j + 1] ?? "")) j++;
    } else if (e === "u") {
      const fin = src.indexOf("}", j);
      texte += String.fromCodePoint(parseInt(src.slice(j + 2, fin), 16));
      j = fin;
    } else if (e === "x") {
      texte += String.fromCharCode(parseInt(src.slice(j + 1, j + 3), 16));
      j += 2;
    } else {
      texte += { n: "\n", t: "\t", r: "\r", 0: "\0", "\\": "\\", '"': '"', "'": "'" }[e] ?? e;
    }
  }
  return null;
}

/** Les appels `tr!(…)` d'un fichier Rust : texte, sens, ligne. Les commentaires sont ignorés. */
function appelsTr(src) {
  const appels = [];
  const ligneDe = (i) => src.slice(0, i).split("\n").length;
  for (let i = 0; i < src.length; i++) {
    if (src.startsWith("//", i)) {
      i = src.indexOf("\n", i);
      if (i < 0) break;
      continue;
    }
    if (src.startsWith("/*", i)) {
      i = src.indexOf("*/", i) + 1;
      continue;
    }
    if (src[i] === "'") {
      // Caractère ('"', '\n', '\u{a0}') ; une durée de vie ('a) n'a pas d'apostrophe fermante.
      const c = /^'(\\(u\{[0-9a-fA-F]+\}|x[0-9a-fA-F]{2}|.)|[^\\'])'/u.exec(src.slice(i, i + 12));
      if (c) i += c[0].length - 1;
      continue;
    }
    if (src[i] === '"' || (src[i] === "r" && /^r#*"/.test(src.slice(i, i + 4)) && !/\w/.test(src[i - 1] ?? ""))) {
      const l = litteralRust(src, i);
      if (l) i = l[1] - 1;
      continue;
    }
    if (!src.startsWith("tr!(", i) || /\w/.test(src[i - 1] ?? "")) continue;
    // Les jetons de premier niveau de l'appel : littéraux, `;`, `sens`, `=`, `,`.
    let profondeur = 0;
    const jetons = [];
    let j = i + 4;
    for (; j < src.length; j++) {
      const c = src[j];
      if (c === '"' || (c === "r" && /^r#*"/.test(src.slice(j, j + 4)) && !/\w/.test(src[j - 1]))) {
        const l = litteralRust(src, j);
        if (profondeur === 0) jetons.push({ litteral: l[0] });
        j = l[1] - 1;
      } else if ("([{".includes(c)) profondeur++;
      else if (")]}".includes(c)) {
        if (profondeur === 0) break;
        profondeur--;
      } else if (profondeur === 0 && c === ";") jetons.push({ point: true });
      else if (profondeur === 0 && src.startsWith("sens", j) && !/\w/.test(src[j - 1]) && /^sens\s*=/.test(src.slice(j, j + 8))) {
        jetons.push({ sens: true });
        j += 3;
      }
    }
    const point = jetons.findIndex((t) => t.point);
    let texte;
    let sens;
    if (point >= 0) {
      texte = jetons.slice(point + 1).find((t) => "litteral" in t)?.litteral;
      const s = jetons.findIndex((t) => t.sens);
      if (s >= 0 && s < point) sens = jetons.slice(s + 1, point).find((t) => "litteral" in t)?.litteral;
    } else {
      texte = jetons[0]?.litteral;
    }
    if (texte !== undefined) appels.push({ texte, sens, ligne: ligneDe(i), debut: i, fin: j });
    i = j;
  }
  return appels;
}

function extraireRust() {
  const source = {};
  const contexte = {};
  const rs = fichiers(join(racine, "src-tauri/src"), (f) => f.endsWith(".rs") && !/[\\/]tests?(_\w+)?\.rs$/.test(f));
  for (const f of rs) {
    for (const a of appelsTr(readFileSync(f, "utf8"))) {
      const cle = a.sens ? `${a.sens}${SEPARATEUR_SENS}${a.texte}` : a.texte;
      source[cle] = a.sens ? { texte: a.texte, sens: a.sens } : { texte: a.texte };
      (contexte[cle] ??= []).push(`${chemin(f)}:${a.ligne}`);
    }
  }
  // Messages des déclencheurs SQL (`RAISE(ABORT, '…')`) : traduits à la sortie, dans l'enveloppe
  // des erreurs de base (src-tauri/src/error.rs), d'après leur texte français.
  for (const f of fichiers(join(racine, "src-tauri/migrations"), (f) => f.endsWith(".sql"))) {
    const sql = readFileSync(f, "utf8");
    for (const m of sql.matchAll(/RAISE\(ABORT,\s*'((?:[^']|'')*)'\)/g)) {
      const texte = m[1].replace(/''/g, "'");
      source[texte] = { texte };
      (contexte[texte] ??= []).push(`${chemin(f)}:${sql.slice(0, m.index).split("\n").length}`);
    }
  }
  const trie = Object.fromEntries(Object.keys(source).sort().map((k) => [k, source[k]]));
  ecrireJson(CHEMINS.sourceRust, trie);
  ecrireJson(CHEMINS.contexteRust, contexte);
  return Object.keys(trie).length;
}

function extraire() {
  console.log("Extraction des messages Angular (ng extract-i18n)…");
  extraireAngular();
  const n = Object.keys(lireJson(CHEMINS.sourceAngular, { translations: {} }).translations).length;
  const r = extraireRust();
  console.log(`Messages : ${n} (interface), ${r} (Rust).`);
}

// ---------------------------------------------------------------------------
// Sources et contexte
// ---------------------------------------------------------------------------

/** Contexte des messages Angular : emplacements, sens, description (XLIFF 2 de ng extract-i18n). */
function contexteAngular() {
  const contexte = {};
  if (!existsSync(CHEMINS.contexteAngular)) return contexte;
  const xlf = readFileSync(CHEMINS.contexteAngular, "utf8");
  const decoder = (t) => t.replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&amp;/g, "&");
  for (const unite of xlf.matchAll(/<unit id="([^"]+)">([\s\S]*?)<\/unit>/g)) {
    const notes = [...unite[2].matchAll(/<note category="([^"]+)">([\s\S]*?)<\/note>/g)];
    contexte[unite[1]] = {
      emplacements: notes.filter((n) => n[1] === "location").map((n) => n[2].replace(/,\d+$/, "")),
      sens: notes.find((n) => n[1] === "meaning")?.[2] && decoder(notes.find((n) => n[1] === "meaning")[2]),
      description: notes.find((n) => n[1] === "description")?.[2] && decoder(notes.find((n) => n[1] === "description")[2]),
    };
  }
  return contexte;
}

/** Tous les messages sources : { id, texte, sens?, description?, emplacements, rust }. */
function messages() {
  const liste = [];
  const ctx = contexteAngular();
  for (const [id, texte] of Object.entries(lireJson(CHEMINS.sourceAngular, { translations: {} }).translations)) {
    liste.push({ id, texte, rust: false, sens: ctx[id]?.sens, description: ctx[id]?.description, emplacements: ctx[id]?.emplacements ?? [] });
  }
  const ctxRust = lireJson(CHEMINS.contexteRust, {});
  for (const [cle, m] of Object.entries(lireJson(CHEMINS.sourceRust, {}))) {
    liste.push({ id: cle, texte: m.texte, sens: m.sens, rust: true, emplacements: ctxRust[cle] ?? [] });
  }
  return liste;
}

const lireCible = (langue, rust) =>
  rust ? lireJson(CHEMINS.cibleRust(langue), {}) : lireJson(CHEMINS.cibleAngular(langue), { locale: langue, translations: {} }).translations;

/** Le texte sans ses valeurs nommées ni le code cité, pour les contrôles du glossaire. */
function sansCode(texte) {
  return texte
    .replace(/`[^`]*`/g, " ")
    // route de l'application : /parametres/tva, /factures/nouveau
    .replace(/(?<![\p{L}\d])\/[a-z][a-z0-9_\-]*(?:\/[a-z0-9_:\-]+)*/gu, " ")
    // code d'une formule : article.poids, client.tarif, article.{code}
    .replace(/\b[a-z_][a-z0-9_]*\.(?:[a-z_{<][\p{L}\w{}<>.]*|…)/gu, " ")
    // un seul mot cité entre guillemets : un nom ou un mot-clé (« article », “prix_base”)
    .replace(/[«“"]\s?[\p{L}\w.{}$]+\s?[»”"]/gu, " ")
    // référence légale : Article 257, articles L441-10 et D441-5
    .replace(/\b[Aa]rt(?:icles?|\.)\s+[LDR]?\.?\s?\d/g, " ")
    // termes composés où un mot interdit seul est juste (« fixed asset » : immobilisation, pas avoir)
    .replace(/\bfixed assets?\b/gi, " ")
    .replace(/\{\$[A-Za-z0-9_]+\}/g, " ")
    .replace(/\{[a-z_][a-z0-9_]*(:[^}]*)?\}/g, " ");
}

function ecrireCible(langue, rust, traductions) {
  if (rust) ecrireJson(CHEMINS.cibleRust(langue), traductions);
  else ecrireJson(CHEMINS.cibleAngular(langue), { locale: langue, translations: traductions });
}

/** Domaine d'un emplacement : `ventes`, `layout`, `shared-ui`, `rust-clients`… */
function domaine(emplacement) {
  const p = (emplacement ?? "").replaceAll("\\", "/");
  let m = /^src\/app\/(pages|core|shared)\/([^/:]+)/.exec(p);
  if (m) return m[1] === "pages" ? m[2] : `${m[1]}-${m[2].replace(/\.[^.]+$/, "")}`;
  if (/^src\/app\/layout/.test(p)) return "layout";
  if (/^src\/app\/app\./.test(p)) return "app";
  m = /^src-tauri\/src\/([^/:]+)/.exec(p);
  if (m) return `rust-${m[1].replace(/\.rs$/, "")}`;
  return "divers";
}

// ---------------------------------------------------------------------------
// Fusion : orphelins retirés, lots de traduction
// ---------------------------------------------------------------------------

function glossaire() {
  const g = lireJson(CHEMINS.glossaire, { termes: [], conserves: [] });
  const formes = (v) => (Array.isArray(v) ? v : v ? [v] : []);
  // Un mot à plusieurs sens (échéance : date ou ligne d'échéancier) : toute traduction de l'un de
  // ses sens est acceptée, le texte seul ne dit pas lequel s'applique.
  const sens = (t, l) => g.termes.filter((x) => x.fr === t.fr).flatMap((x) => formes(x[l]));
  return {
    termes: g.termes
      .map((t) => ({ ...t, attendus: Object.fromEntries(LANGUES.map((l) => [l, [...new Set(sens(t, l))]])) }))
      .sort((a, b) => b.fr.length - a.fr.length),
    conserves: g.conserves.flatMap((c) => c.terme.split(/,\s*/)),
  };
}

const echapper = (t) => t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
/** Mot ou expression entière, pluriel régulier accepté (s, x, es). */
const motif = (terme) => new RegExp(`(?<![\\p{L}\\p{N}])${echapper(terme)}(s|x|es)?(?![\\p{L}\\p{N}])`, "giu");

/**
 * Un terme attendu dans une traduction, sous ses formes fléchies : pluriel de chaque mot (« solicitudes de
 * presupuesto », « journal entries », « quantities »), féminin en -a (« aceptada »), sans tenir compte des
 * accents (« albarán » / « albaranes »). À appliquer à un texte passé par `sansAccents`.
 */
const sansAccents = (t) => t.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
function motifAttendu(terme) {
  const mots = sansAccents(terme).split(/\s+/).map((w) => {
    if (/[^aeiou]y$/.test(w)) return `${echapper(w.slice(0, -1))}(?:y|ies)`;
    if (/o$/.test(w)) return `${echapper(w.slice(0, -1))}(?:o|a|os|as|oes)`;
    return `${echapper(w)}(?:s|es|x)?`;
  });
  return new RegExp(`(?<![\\p{L}\\p{N}])${mots.join("\\s+")}(?![\\p{L}\\p{N}])`, "iu");
}

/** Termes du glossaire présents dans un texte source (les plus longs masquent les plus courts). */
function termesDe(texte, g) {
  let reste = texte;
  const trouves = [];
  for (const t of g.termes) {
    const re = motif(t.fr);
    if (re.test(reste)) {
      trouves.push(t);
      reste = reste.replace(motif(t.fr), " ");
    }
  }
  return trouves;
}

function extrait(emplacement) {
  const m = /^(.*):(\d+)$/.exec(emplacement ?? "");
  if (!m || !existsSync(join(racine, m[1]))) return undefined;
  const lignes = readFileSync(join(racine, m[1]), "utf8").split(/\r?\n/);
  const n = Number(m[2]) - 1;
  return lignes.slice(Math.max(0, n - 3), n + 4).join("\n");
}

function fusionner() {
  const tous = messages();
  const g = glossaire();
  rmSync(join(TRAVAIL, "lots"), { recursive: true, force: true });
  for (const langue of LANGUES) {
    for (const rust of [false, true]) {
      const ids = new Set(tous.filter((m) => m.rust === rust).map((m) => m.id));
      const cible = lireCible(langue, rust);
      const orphelins = Object.keys(cible).filter((id) => !ids.has(id));
      const gardees = Object.fromEntries(
        tous.filter((m) => m.rust === rust && cible[m.id] !== undefined).map((m) => [m.id, cible[m.id]]),
      );
      ecrireCible(langue, rust, gardees);
      if (orphelins.length) console.log(`${langue}${rust ? " (Rust)" : ""} : ${orphelins.length} traduction(s) orpheline(s) retirée(s).`);
    }
    // Lots : les messages sans traduction, par domaine, 120 au plus par fichier.
    const parDomaine = new Map();
    for (const m of tous) {
      if (lireCibleMemo(langue, m.rust)[m.id] !== undefined) continue;
      const d = domaine(m.emplacements[0]);
      if (!parDomaine.has(d)) parDomaine.set(d, []);
      parDomaine.get(d).push({
        id: m.id,
        source: m.texte,
        sens: m.sens,
        description: m.description,
        rust: m.rust || undefined,
        emplacements: m.emplacements,
        extrait: extrait(m.emplacements[0]),
        glossaire: termesDe(m.texte, g).map((t) => ({ fr: t.fr, sens: t.sens, traduction: t[langue], note: t.note })),
        traduction: "",
      });
    }
    let total = 0;
    for (const [d, lot] of [...parDomaine].sort()) {
      for (let i = 0; i < lot.length; i += 120) {
        const nom = lot.length > 120 ? `${d}-${i / 120 + 1}` : d;
        ecrireJson(join(TRAVAIL, "lots", langue, `${nom}.json`), lot.slice(i, i + 120));
      }
      total += lot.length;
    }
    console.log(`${langue} : ${total} message(s) à traduire, en ${parDomaine.size} domaine(s) (.i18n/lots/${langue}/).`);
  }
}

const memoCibles = new Map();
function lireCibleMemo(langue, rust) {
  const cle = `${langue}|${rust}`;
  if (!memoCibles.has(cle)) memoCibles.set(cle, lireCible(langue, rust));
  return memoCibles.get(cle);
}

// ---------------------------------------------------------------------------
// Vérification
// ---------------------------------------------------------------------------

/** Placeholders d'un message : `{$NOM}` (Angular) ou `{nom}` (Rust). */
function placeholders(texte, rust) {
  const re = rust ? /\{([^{}$\s]+)\}/g : /\{\$([^}]+)\}/g;
  return [...texte.matchAll(re)].map((m) => m[1]).sort().join("|");
}

/** Accolades équilibrées et en-têtes ICU (`{VAR, plural, …}`) identiques, avec un cas `other`. */
function erreurIcu(source, cible) {
  let profondeur = 0;
  for (const c of cible) {
    if (c === "{") profondeur++;
    if (c === "}" && --profondeur < 0) return "accolade fermante en trop";
  }
  if (profondeur !== 0) return "accolade non fermée";
  const entetes = (t) => [...t.matchAll(/\{([A-Z_0-9]+),\s*(plural|select|selectordinal)\s*,/g)].map((m) => `${m[1]},${m[2]}`).sort().join("|");
  if (entetes(source) !== entetes(cible)) return "les ICU diffèrent de la source";
  if (/\b(plural|select)\s*,/.test(cible) && !/\bother\s*\{/.test(cible)) return "ICU sans cas « other »";
  return null;
}

// ---------------------------------------------------------------------------
// Chemins de menu cités (« Trésorerie › Banque › Banques »)
// ---------------------------------------------------------------------------

const SEPARATEUR_CHEMIN = /^\s›\s/;

/**
 * Les chemins qu'un texte peut citer, en arbre : les groupes du menu (MENU, menu.ts) avec leurs
 * sections et leurs entrées, « + Nouveau › … » (CREATIONS), « Préférences › section »
 * (parametres.component.ts), « Paramètres › … » et « Aide › … » (des groupes du menu).
 * menu.ts est lu par le compilateur TypeScript, sans être exécuté ; chaque nœud porte le message
 * extrait correspondant, pour retrouver sa traduction.
 */
async function arbreMenu(tous) {
  const ts = (await import("typescript")).default;
  const lireLocalize = (n) => {
    if (!n || !ts.isTaggedTemplateExpression(n) || n.tag.getText() !== "$localize" || !ts.isNoSubstitutionTemplateLiteral(n.template)) return null;
    const m = /^:([^:]*):([\s\S]*)$/.exec(n.template.text);
    const meta = m ? m[1] : "";
    return {
      texte: m ? m[2] : n.template.text,
      sens: meta.includes("|") ? meta.split("|")[0] : undefined,
      description: meta.includes("|") ? meta.split("|").slice(1).join("|") : meta,
    };
  };
  const lireFichier = (fichier) => ts.createSourceFile(fichier, readFileSync(join(racine, fichier), "utf8"), ts.ScriptTarget.Latest, true);
  /** Tous les $localize d'un fichier. */
  const localizes = (sf) => {
    const sortie = [];
    const visiter = (n) => {
      const l = lireLocalize(n);
      if (l) sortie.push(l);
      ts.forEachChild(n, visiter);
    };
    visiter(sf);
    return sortie;
  };
  const fichierMenu = "src/app/layout/menu.ts";
  // Un même texte, avec le même sens, partage son id (et sa traduction) avec ses autres emplois :
  // la description de contexte.xlf peut être celle d'un autre fichier, d'où la recherche par emplacement.
  const message = (fichier, l) =>
    tous.find((m) => !m.rust && m.texte === l.texte && (m.sens || undefined) === l.sens && m.emplacements.some((e) => e.startsWith(fichier)));
  const noeud = (fichier, l, enfants = []) => ({ texte: l.texte, message: message(fichier, l), enfants });
  const propriete = (obj, nom) => obj.properties.find((p) => ts.isPropertyAssignment(p) && p.name.getText() === nom)?.initializer;
  const entrees = (tableau) =>
    tableau.elements.filter((x) => ts.isCallExpression(x)).map((x) => lireLocalize(x.arguments[1])).filter(Boolean).map((l) => noeud(fichierMenu, l));

  const sf = lireFichier(fichierMenu);
  const tableaux = {};
  sf.forEachChild((n) => {
    if (!ts.isVariableStatement(n)) return;
    for (const d of n.declarationList.declarations) if (d.initializer && ts.isArrayLiteralExpression(d.initializer)) tableaux[d.name.getText()] = d.initializer;
  });
  const sections = (tableau) =>
    tableau.elements.filter(ts.isObjectLiteralExpression).flatMap((s) => {
      const elements = entrees(propriete(s, "elements"));
      const libelle = lireLocalize(propriete(s, "libelle"));
      return libelle ? [noeud(fichierMenu, libelle, elements)] : elements;
    });
  const racines = tableaux.MENU.elements.filter(ts.isObjectLiteralExpression).map((g) => noeud(fichierMenu, lireLocalize(propriete(g, "libelle")), sections(propriete(g, "sections"))));

  // « + Nouveau › Devis » : les entrées de CREATIONS, sans le titre de leur section.
  const creations = tableaux.CREATIONS.elements.filter(ts.isObjectLiteralExpression).flatMap((s) => entrees(propriete(s, "elements")));
  const fichierBarre = "src/app/layout/sidebar.component.ts";
  const nouveau = localizes(lireFichier(fichierBarre)).find((l) => l.texte === "Nouveau" && /^Bouton du menu qui crée/.test(l.description));
  racines.push({ texte: "+ Nouveau", message: nouveau && message(fichierBarre, nouveau), prefixe: "+ ", enfants: creations });

  // « Préférences › Société » : les sections de Paramètres › Préférences.
  const fichierPreferences = "src/app/pages/parametres/parametres.component.ts";
  const preferences = localizes(lireFichier(fichierPreferences)).filter((l) => /^Section des préférences/.test(l.description));
  const entreePreferences = racines.find((r) => r.texte === "Paramètres")?.enfants.find((e) => e.texte === "Préférences");
  if (entreePreferences) {
    entreePreferences.enfants = preferences.map((l) => noeud(fichierPreferences, l));
    racines.push(entreePreferences);
  }
  return racines;
}

/**
 * Les chemins cités dans un texte français : `noeuds` (les nœuds reconnus, dans l'ordre) et
 * `inconnu` (le morceau qui ne correspond à aucune entrée, s'il y en a un). Un chemin commence
 * par une racine (groupe du menu, « + Nouveau », « Préférences ») suivie de « › ». Après une entrée
 * finale, la suite est libre (« … › Commandes fournisseurs › Nouvelle commande » : un bouton).
 */
function cheminsCites(texte, racines) {
  const chemins = [];
  const lettre = (c) => /[\p{L}\p{N}]/u.test(c ?? "");
  const tries = (liste) => [...liste].sort((a, b) => b.texte.length - a.texte.length);
  for (const r of tries(racines)) {
    for (let i = texte.indexOf(r.texte); i >= 0; i = texte.indexOf(r.texte, i + 1)) {
      if (lettre(texte[i - 1]) || /\s›\s$/.test(texte.slice(Math.max(0, i - 3), i))) continue;
      let pos = i + r.texte.length;
      if (lettre(texte[pos]) || !SEPARATEUR_CHEMIN.test(texte.slice(pos))) continue;
      const noeuds = [r];
      let inconnu;
      while (SEPARATEUR_CHEMIN.test(texte.slice(pos))) {
        const courant = noeuds.at(-1);
        if (!courant.enfants.length) break;
        let debut = pos + texte.slice(pos).match(SEPARATEUR_CHEMIN)[0].length;
        // Un segment peut être cité entre guillemets : « Comptabilité › États › « Écritures » ».
        const guillemet = /^«\s?/.exec(texte.slice(debut));
        if (guillemet) debut += guillemet[0].length;
        const suivant = tries(courant.enfants).find((e) => texte.startsWith(e.texte, debut) && !lettre(texte[debut + e.texte.length]));
        if (!suivant) {
          inconnu = texte.slice(debut).split(/[.,;:()«»*{}\n]|\s›\s/)[0].trim();
          break;
        }
        noeuds.push(suivant);
        pos = debut + suivant.texte.length;
        if (guillemet) pos += /^\s?»/.exec(texte.slice(pos))?.[0].length ?? 0;
      }
      chemins.push({ noeuds, inconnu, francais: [...noeuds.map((n) => n.texte), ...(inconnu !== undefined ? [inconnu] : [])].join(" › ") });
    }
  }
  return chemins;
}

async function verifier() {
  if (option("extraire")) extraire();
  const tous = messages();
  const g = glossaire();
  const racinesMenu = await arbreMenu(tous);
  const cheminsDe = new Map(tous.map((m) => [m, cheminsCites(m.texte, racinesMenu)]));
  const details = option("details");
  const conserves = new Set(g.conserves.map((c) => c.toLowerCase()));
  let erreurs = 0;
  let manquants = 0;
  // Une source qui commence par une espace : le bloc `:sens|description:` d'un $localize a été
  // coupé par un « : » de la description, dont la fin s'affiche (docs/i18n.md).
  // (Un texte de gabarit garde ses blancs des deux côtés : « ␣Ouvrir␣ » n'est pas concerné.)
  // Seuls les $localize du code TS sont concernés : un texte de gabarit peut commencer par une espace.
  const ligneSource = (emplacement) => {
    const m = /^(.*):(\d+)$/.exec(emplacement ?? "");
    return m && existsSync(join(racine, m[1])) ? (readFileSync(join(racine, m[1]), "utf8").split(/\r?\n/)[Number(m[2]) - 1] ?? "") : "";
  };
  for (const m of tous.filter((m) => !m.rust && /^\s/.test(m.texte) && !/\s$/.test(m.texte) && m.emplacements.some((e) => ligneSource(e).includes("$localize`")))) {
    console.log(`  ✘ ${m.emplacements[0] ?? m.id} « ${m.texte.slice(0, 60)} » : commence par une espace (un « : » dans la description d'un $localize ?)`);
    erreurs++;
  }
  // Texte de gabarit qui commence par « : » juste après un élément ou une valeur (« <span>: texte</span> ») :
  // $localize le lit comme un bloc de métadonnées et plante à l'exécution (« Unterminated $localize
  // metadata block »). Mettre le « : » avant l'élément. Les traductions ne sont pas concernées.
  for (const m of tous.filter((m) => !m.rust && /\{\$[^}]+\}:/.test(m.texte))) {
    console.log(`  ✘ ${m.emplacements[0] ?? m.id} « ${m.texte.slice(0, 60)} » : un texte commence par « : » après un élément ($localize plante)`);
    erreurs++;
  }
  // Placeholder anonyme d'un gabarit (`{$INTERPOLATION}`) : le traducteur ne sait pas ce qu'il contient.
  const anonymes = tous.filter((m) => /\{\$INTERPOLATION(_\d+)?\}/.test(m.texte));
  if (anonymes.length) {
    console.log(`⚠ ${anonymes.length} message(s) avec un placeholder anonyme : nommer avec {{ expr // i18n(ph="nom") }}.`);
    if (option("details")) for (const m of anonymes) console.log(`  ⚠ ${m.emplacements[0] ?? m.id} « ${m.texte.slice(0, 60)} »`);
  }
  // Chemin de menu cité qui n'existe pas (« Préférences › Plan comptable ») : l'utilisateur ne le trouve pas.
  const inconnus = tous.flatMap((m) => cheminsDe.get(m).filter((c) => c.inconnu !== undefined).map((c) => ({ m, c })));
  if (inconnus.length) {
    console.log(`⚠ ${inconnus.length} chemin(s) inconnu(s) cité(s) dans le français (menu.ts, sections des préférences).`);
    if (details) for (const { m, c } of inconnus) console.log(`  ⚠ ${m.emplacements[0] ?? m.id} : chemin inconnu « ${c.francais} »`);
  }
  for (const langue of LANGUES) {
    const rapport = { manque: 0, erreurs: [], avertissements: [] };
    // Libellés cités : un texte court de l'interface, repris entre « », en **gras** ou dans un chemin « A › B »,
    // doit être repris dans la traduction tel que l'interface le traduit (sinon l'utilisateur ne le trouve pas).
    const traductionsDe = new Map();
    for (const x of tous) {
      const t = lireCibleMemo(langue, x.rust)[x.id];
      if (!t || x.texte.length > 60 || /[{]/.test(x.texte)) continue;
      const cle = x.texte.trim().replace(/…$/, "");
      if (!traductionsDe.has(cle)) traductionsDe.set(cle, new Set());
      traductionsDe.get(cle).add(t.trim().replace(/…$/, ""));
    }
    const libellesCites = (texte) => {
      const cites = new Set();
      for (const [, l] of texte.matchAll(/«\s?([^«»{}]{2,60}?)\s?»|\*\*([^*{}]{2,60})\*\*/g).map((r) => [r[0], r[1] ?? r[2]]))
        for (const morceau of [l, ...l.split(/\s›\s/)]) cites.add(morceau.trim().replace(/^\+\s/, "").replace(/…$/, ""));
      return [...cites].filter((c) => traductionsDe.has(c));
    };
    const sansAccent = (t) => t.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

    for (const m of tous) {
      const cible = lireCibleMemo(langue, m.rust)[m.id];
      if (cible === undefined || cible.trim() === "") {
        rapport.manque++;
        continue;
      }
      const ou = `${m.emplacements[0] ?? m.id} « ${m.texte.slice(0, 60)} »`;
      if (placeholders(m.texte, m.rust) !== placeholders(cible, m.rust)) rapport.erreurs.push(`${ou} : valeurs nommées différentes (${placeholders(cible, m.rust)})`);
      const icu = m.rust ? null : erreurIcu(m.texte, cible);
      if (icu) rapport.erreurs.push(`${ou} : ${icu}`);
      // Le glossaire ne regarde que la prose : ni les noms des valeurs nommées ({$TVA}, {client}),
      // ni le code cité (`…`, article.poids, client.tarif), qui ne se traduisent pas.
      const proseCible = sansCode(cible);
      for (const t of termesDe(sansCode(m.texte), g)) {
        for (const interdit of t.interdits?.[langue] ?? []) {
          if (motif(interdit).test(proseCible)) rapport.erreurs.push(`${ou} : « ${interdit} » est interdit pour « ${t.fr} » (glossaire : ${t.attendus[langue].join(" / ")})`);
        }
        if (t.attendus[langue].length && !t.attendus[langue].some((a) => motifAttendu(a).test(sansAccents(proseCible)))) {
          rapport.avertissements.push(`${ou} : « ${t.fr} » attendu comme « ${t.attendus[langue].join(" / ")} »`);
        }
      }
      for (const l of libellesCites(m.texte)) {
        const attendues = [...traductionsDe.get(l)];
        if (!attendues.some((a) => sansAccent(cible).includes(sansAccent(a)))) rapport.avertissements.push(`${ou} : libellé cité « ${l} » attendu comme « ${attendues.join(" / ")} »`);
      }
      // Chemin cité : chaque morceau traduit comme le menu le traduit.
      for (const c of cheminsDe.get(m)) {
        const morceaux = c.noeuds.map((n) => {
          const t = n.message && lireCibleMemo(langue, false)[n.message.id];
          return t ? (n.prefixe ?? "") + t : undefined;
        });
        if (morceaux.includes(undefined)) continue;
        if (!morceaux.every((t) => sansAccent(cible).includes(sansAccent(t)))) {
          rapport.avertissements.push(`${ou} : chemin cité « ${c.noeuds.map((n) => n.texte).join(" › ")} » attendu comme « ${morceaux.join(" › ")} »`);
        }
      }
      const mots = m.texte.match(/\p{L}{3,}/gu) ?? [];
      if (cible === m.texte && mots.some((w) => !conserves.has(w.toLowerCase()))) rapport.avertissements.push(`${ou} : identique au français`);
      if (m.texte.length <= 40 && cible.length > m.texte.length * 1.4 + 3) rapport.avertissements.push(`${ou} : bien plus long que la source (${cible.length} / ${m.texte.length} caractères)`);
    }
    erreurs += rapport.erreurs.length;
    manquants += rapport.manque;
    console.log(`${langue} : ${tous.length - rapport.manque}/${tous.length} traduits, ${rapport.erreurs.length} erreur(s), ${rapport.avertissements.length} avertissement(s).`);
    for (const e of rapport.erreurs) console.log(`  ✘ ${e}`);
    if (details) for (const a of rapport.avertissements) console.log(`  ⚠ ${a}`);
  }
  if (!details) console.log("(--details : liste des avertissements)");
  if (erreurs) process.exitCode = 1;
  if (option("complet") && manquants) {
    console.log(`✘ ${manquants} traduction(s) manquante(s) : une version ne sort pas ainsi.`);
    process.exitCode = 1;
  }
}

// ---------------------------------------------------------------------------
// Repérage des textes non balisés
// ---------------------------------------------------------------------------

/** Attributs techniques : jamais affichés. */
const TECHNIQUES = new Set(
  (
    "class style id type name href src srcset sizes rel target role for autocomplete inputmode pattern accept method " +
    "enctype value viewBox d fill stroke stroke-width stroke-linecap stroke-linejoin points transform xmlns cx cy r x y rx ry " +
    "x1 x2 y1 y2 width height step min max minlength maxlength rows cols wrap lang dir colspan rowspan scope headers " +
    "tabindex loading decoding crossorigin referrerpolicy sandbox allow download routerLink routerLinkActive " +
    "ariaCurrentWhenActive formControlName formGroupName formArrayName ngModel ngSrc spellcheck draggable hidden " +
    "stop-color stop-opacity offset gradientUnits gradientTransform selector select icone name icon variante taille size format mode"
  ).split(" "),
);
const technique = (nom) =>
  TECHNIQUES.has(nom) || /^(data-|aria-(hidden|live|haspopup|controls|expanded|current|selected|checked|pressed|labelledby|describedby|owns|level|valuenow|valuemin|valuemax|sort|busy|modal|atomic|orientation|multiselectable|disabled|invalid|required|readonly)$|i18n|cdk|on|#|\*|\()/.test(nom);

/** Attributs qui portent toujours du texte affiché, même en un seul mot en minuscules. */
const TEXTUELS = new Set("placeholder title alt aria-label aria-description libelle aide titre subtitle description label texte message".split(" "));
/** Une valeur d'attribut comme `numero`, `compte-collectif` ou une route `/clients` : un identifiant, pas un texte. */
const identifiant = (nom, valeur) => !TEXTUELS.has(nom) && /^([a-z][\w.-]*|\/[\w/:.-]*)$/.test(valeur.trim());

/** Un texte à traduire : au moins un mot de deux lettres qui n'est ni un sigle gardé ni technique. */
function aTraduire(texte, gardes) {
  const mots = texte.replace(/\{\{[\s\S]*?\}\}/g, " ").match(/\p{L}[\p{L}'’-]*/gu) ?? [];
  return mots.some((m) => m.length >= 2 && !gardes.has(m.toLowerCase()));
}

async function reperer() {
  const ts = (await import("typescript")).default;
  const compilateur = await import("@angular/compiler");
  const { parseTemplate, TmplAstText, TmplAstBoundText, TmplAstTextAttribute, TmplAstBoundAttribute, TmplAstIcu, LiteralPrimitive } = compilateur;
  const g = glossaire();
  const gardes = new Set(
    [
      // Seuls les sigles d'un mot sont gardés : « Code de commerce » ne doit pas faire ignorer « Code ».
      ...g.conserves.filter((c) => !/\s/.test(c)),
      ..."anvaya Clippy PDF CSV XLSX XML JSON ZIP Gemini Google Drive Windows URL API ID SMTP IMAP OAuth HTTP HTTPS Typst Excel OK UBL CII EAN UN ECE MIME Ko Mo Go kB MB GB TTC HT".split(" "),
    ].map((m) => m.toLowerCase()),
  );
  const filtre = positionnels[0] ? join(racine, positionnels[0]) : join(racine, "src/app");
  /** Une chaîne qui ressemble à du français affiché : accent, deux mots, ou un mot à majuscule. */
  // Une liste de classes CSS (« flex items-center text-[13px] ») n'est pas du texte.
  const classesCss = (t) => t.trim().split(/\s+/).every((m) => /^[a-z0-9:[\]./%#_!-]+$/.test(m)) && /-/.test(t);
  const francais = (t) => !classesCss(t) && (/[À-ÿŒœ]/.test(t) || /\p{L}{2,}\s+\p{L}{2,}/u.test(t) || /^[A-ZÀ-Ý][a-zà-ÿ]{2,}$/.test(t));
  const trouves = [];
  // « i18n-ignorer » (commentaire // ou <!-- -->) sur la ligne signalée ou celle d'avant écarte un faux positif.
  const lignesFichier = new Map();
  const ignore = (fichier, ligne) => {
    if (!lignesFichier.has(fichier)) lignesFichier.set(fichier, readFileSync(fichier, "utf8").split(/\r?\n/));
    const l = lignesFichier.get(fichier);
    return [l[ligne - 1], l[ligne - 2]].some((x) => x?.includes("i18n-ignorer"));
  };
  const noter = (fichier, ligne, genre, texte) => {
    if (ignore(fichier, ligne)) return;
    trouves.push({ fichier: chemin(fichier), ligne, genre, texte: texte.replace(/\s+/g, " ").trim().slice(0, 90) });
  };

  // Gabarits : textes, attributs et expressions sans i18n.
  const litteraux = (ast, sortie = []) => {
    if (!ast || typeof ast !== "object") return sortie;
    if (ast instanceof LiteralPrimitive && typeof ast.value === "string") sortie.push(ast.value);
    for (const [cle, v] of Object.entries(ast)) {
      if (cle === "sourceSpan" || cle === "span" || cle === "nameSpan") continue;
      if (Array.isArray(v)) v.forEach((x) => litteraux(x, sortie));
      else if (v && typeof v === "object" && !(v instanceof String) && cle !== "parent") litteraux(v, sortie);
    }
    return sortie;
  };
  function gabarit(contenu, fichier, ligneDebut) {
    const r = parseTemplate(contenu, fichier, { preserveWhitespaces: false });
    const ligne = (span) => ligneDebut + (span?.start?.line ?? 0);
    const vus = new Set();
    // `dansI18n` : un ancêtre porte `i18n` ; ses textes font partie de son message.
    const visiter = (n, dansI18n = false) => {
      if (!n || typeof n !== "object" || vus.has(n)) return;
      vus.add(n);
      // Un ICU est toujours traduit ; ses cas sont dans son message.
      if (n instanceof TmplAstIcu) return;
      if (n instanceof TmplAstText) {
        if (!n.i18n && !dansI18n && aTraduire(n.value, gardes)) noter(fichier, ligne(n.sourceSpan), "texte", n.value);
        return;
      }
      if (n instanceof TmplAstBoundText) {
        const statiques = n.value?.ast?.strings?.join(" ") ?? "";
        const dedans = litteraux(n.value?.ast).filter((t) => francais(t) && aTraduire(t, gardes));
        if (!n.i18n && !dansI18n && (aTraduire(statiques, gardes) || dedans.length)) noter(fichier, ligne(n.sourceSpan), "texte", n.sourceSpan.toString());
        return;
      }
      if (n instanceof TmplAstTextAttribute) {
        if (!n.i18n && !technique(n.name) && !identifiant(n.name, n.value) && aTraduire(n.value, gardes)) noter(fichier, ligne(n.sourceSpan), `attribut ${n.name}`, n.value);
        return;
      }
      if (n instanceof TmplAstBoundAttribute) {
        // Un aria-* interpolé ET balisé n'est pas rendu par Angular (posé comme propriété, pas attribut).
        if (n.i18n && /^aria-/.test(n.name)) noter(fichier, ligne(n.sourceSpan), `${n.name} interpolé et balisé : non rendu, utiliser [attr.${n.name}] et $localize`, n.sourceSpan.toString());
        if (!n.i18n && !technique(n.name) && !/^(class|style|attr\.data-|attr\.aria-(controls|expanded|current|hidden))/.test(n.name)) {
          const textes = litteraux(n.value?.ast).filter((t) => francais(t) && aTraduire(t, gardes));
          if (textes.length) noter(fichier, ligne(n.sourceSpan), `[${n.name}]`, textes.join(" | "));
        }
        return;
      }
      const balise = dansI18n || (!!n.i18n && Array.isArray(n.children));
      for (const [cle, v] of Object.entries(n)) {
        if (["sourceSpan", "startSourceSpan", "endSourceSpan", "nameSpan", "keySpan", "valueSpan", "i18n", "parent"].includes(cle)) continue;
        // Les attributs d'un élément balisé ont leur propre i18n-… : seuls les enfants héritent.
        const herite = cle === "children" ? balise : dansI18n && cle !== "attributes" && cle !== "inputs";
        if (Array.isArray(v)) v.forEach((x) => visiter(x, herite));
        else if (v && typeof v === "object" && cle !== "value" && cle !== "expression") visiter(v, herite);
      }
    };
    r.nodes.forEach((n) => visiter(n));
  }

  // Code TS : chaînes françaises hors $localize.
  const ignorerLigne = (texteSource, pos) => {
    const debut = texteSource.lastIndexOf("\n", pos - 1);
    const precedente = texteSource.lastIndexOf("\n", debut - 1);
    return texteSource.slice(precedente + 1, texteSource.indexOf("\n", pos)).includes("i18n-ignorer");
  };
  const APPELS_TECHNIQUES = /^(invoke|appeler|console\.\w+|querySelector(All)?|closest|getElementById|setAttribute|getAttribute|addEventListener|removeEventListener|localStorage\.\w+|sessionStorage\.\w+|import|require|RegExp|Error|lire|ecrire|matches|navigate|navigateByUrl|createElement|setInput|emit|test|replace|split|startsWith|endsWith|includes|indexOf)$/;

  function code(fichier) {
    const texteSource = readFileSync(fichier, "utf8");
    const sf = ts.createSourceFile(fichier, texteSource, ts.ScriptTarget.Latest, true);
    const ligne = (n) => sf.getLineAndCharacterOfPosition(n.getStart(sf)).line + 1;
    const visiter = (n) => {
      // Décorateur @Component : son gabarit est analysé à part, le reste est technique.
      if (ts.isDecorator(n)) {
        const appel = n.expression;
        if (ts.isCallExpression(appel) && ts.isIdentifier(appel.expression) && appel.expression.text === "Component") {
          const obj = appel.arguments[0];
          if (obj && ts.isObjectLiteralExpression(obj)) {
            for (const p of obj.properties) {
              if (!ts.isPropertyAssignment(p) || !ts.isIdentifier(p.name)) continue;
              if (p.name.text === "template" && (ts.isNoSubstitutionTemplateLiteral(p.initializer) || ts.isStringLiteral(p.initializer))) {
                gabarit(p.initializer.text, fichier, ligne(p.initializer));
              }
              if (p.name.text === "templateUrl" && ts.isStringLiteral(p.initializer)) {
                const html = join(dirname(fichier), p.initializer.text);
                if (existsSync(html)) gabarit(readFileSync(html, "utf8"), html, 1);
              }
            }
          }
        }
        return;
      }
      if (ts.isImportDeclaration(n) || ts.isExportDeclaration(n) || ts.isLiteralTypeNode(n) || ts.isTypeNode(n)) return;
      if (ts.isTaggedTemplateExpression(n) && n.tag.getText(sf) === "$localize") return;
      if (ts.isCaseClause(n)) {
        n.statements.forEach(visiter);
        return;
      }
      if (ts.isBinaryExpression(n) && [ts.SyntaxKind.EqualsEqualsEqualsToken, ts.SyntaxKind.ExclamationEqualsEqualsToken].includes(n.operatorToken.kind)) return;
      if (ts.isCallExpression(n)) {
        const nom = ts.isPropertyAccessExpression(n.expression) ? n.expression.name.text : n.expression.getText(sf);
        const complet = n.expression.getText(sf);
        if (APPELS_TECHNIQUES.test(nom) || APPELS_TECHNIQUES.test(complet)) return;
      }
      if (ts.isStringLiteral(n) || ts.isNoSubstitutionTemplateLiteral(n) || ts.isTemplateExpression(n)) {
        const parent = n.parent;
        // Clé d'objet ou d'accès (`{ "clé": … }`, `obj["clé"]`) : jamais affichée.
        const cle = ((ts.isPropertyAssignment(parent) || ts.isPropertyDeclaration(parent) || ts.isEnumMember(parent)) && parent.name === n) || ts.isElementAccessExpression(parent);
        const texte = ts.isTemplateExpression(n) ? [n.head.text, ...n.templateSpans.map((s) => s.literal.text)].join(" … ") : n.text;
        if (!cle && francais(texte) && aTraduire(texte, gardes) && !ignorerLigne(texteSource, n.getStart(sf))) noter(fichier, ligne(n), "code", texte);
        if (ts.isTemplateExpression(n)) n.templateSpans.forEach((s) => visiter(s.expression));
        return;
      }
      ts.forEachChild(n, visiter);
    };
    visiter(sf);
  }

  // Code Rust : chaînes françaises hors tr!, sauf journaux, assertions, attributs et SQL.
  const APPELS_RUST = /^(eprintln!|println!|print!|eprint!|panic!|unreachable!|todo!|assert!|assert_eq!|assert_ne!|debug_assert!|debug_assert_eq!|expect|include_str!|include_bytes!|execute|execute_batch|prepare|prepare_cached|query_row|query_map|query|concat!|env!|matches|contains|starts_with|ends_with|split|replace|trim_start_matches|trim_end_matches|strip_prefix|strip_suffix|find|get|join|push_str)$/;
  function rust(fichier) {
    const src = readFileSync(fichier, "utf8");
    const appels = appelsTr(src);
    const dansTr = (pos) => appels.some((a) => pos > a.debut && pos < a.fin);
    const appelant = (pos) => {
      let profondeur = 0;
      for (let k = pos - 1; k >= 0; k--) {
        const c = src[k];
        if (c === ")" || c === "]") profondeur++;
        else if (c === "(" || c === "[") {
          if (profondeur === 0) {
            if (c === "[" && src[k - 1] === "#") return "#[";
            return /([\w]+!?)\s*$/.exec(src.slice(Math.max(0, k - 40), k))?.[1] ?? "";
          }
          profondeur--;
        } else if (c === ";" || c === "{" || c === "}") return "";
      }
      return "";
    };
    const ligneDe = (i) => src.slice(0, i).split("\n").length;
    for (let i = 0; i < src.length; i++) {
      if (src.startsWith("//", i)) {
        i = src.indexOf("\n", i);
        if (i < 0) break;
        continue;
      }
      if (src.startsWith("/*", i)) {
        i = src.indexOf("*/", i) + 1;
        continue;
      }
      // Un module de test en ligne (`#[cfg(test)] mod x {`) clôt le fichier ; une déclaration
      // `#[cfg(test)] mod tests;` ou une fonction d'aide de test ne l'arrête pas.
      if (src.startsWith("#[cfg(test)]", i) && /^#\[cfg\(test\)\]\s*(pub(\([^)]*\))?\s+)?mod\s+\w+\s*\{/.test(src.slice(i, i + 80))) break;
      if (src[i] === "'") {
        const c = /^'(\\(u\{[0-9a-fA-F]+\}|x[0-9a-fA-F]{2}|.)|[^\\'])'/u.exec(src.slice(i, i + 12));
        if (c) i += c[0].length - 1;
        continue;
      }
      if (src[i] !== '"' && !(src[i] === "r" && /^r#*"/.test(src.slice(i, i + 4)) && !/\w/.test(src[i - 1] ?? ""))) continue;
      const l = litteralRust(src, i);
      if (!l) continue;
      const [texte, fin] = l;
      if (!dansTr(i) && francais(texte) && aTraduire(texte, gardes) && !APPELS_RUST.test(appelant(i)) && !/\b(SELECT|INSERT|UPDATE|DELETE|CREATE|WHERE|FROM|PRAGMA)\b/.test(texte)) {
        noter(fichier, ligneDe(i), "rust", texte);
      }
      i = fin - 1;
    }
  }

  const cibles = statSync(filtre).isDirectory()
    ? fichiers(filtre, (f) => (f.endsWith(".ts") && !f.endsWith(".spec.ts") && !/[\\/]core[\\/]i18n[\\/]/.test(f)) || (f.endsWith(".rs") && !/[\\/](tests?(_\w+)?|i18n[\\/]mod)\.rs$/.test(f) && !/[\\/]target[\\/]/.test(f)))
    : [filtre];
  // Un .html donné seul est un gabarit (templateUrl) ; dans un dossier, il est lu par son .ts.
  for (const f of cibles) (f.endsWith(".rs") ? rust(f) : f.endsWith(".html") ? gabarit(readFileSync(f, "utf8"), f, 1) : code(f));

  const parDomaine = new Map();
  for (const t of trouves) parDomaine.set(domaine(t.fichier), (parDomaine.get(domaine(t.fichier)) ?? 0) + 1);
  for (const [d, n] of [...parDomaine].sort((a, b) => b[1] - a[1])) console.log(`${String(n).padStart(6)}  ${d}`);
  console.log(`${String(trouves.length).padStart(6)}  textes non balisés dans ${chemin(filtre) || "."}`);
  if (option("details")) for (const t of trouves) console.log(`${t.fichier}:${t.ligne}  [${t.genre}]  ${t.texte}`);
  else if (trouves.length) console.log("(--details : la liste ; « // i18n-ignorer » sur la ligne ou celle d'avant écarte un faux positif)");
  if (option("strict") && trouves.length) process.exitCode = 1;
}

// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Intégration des lots traduits
// ---------------------------------------------------------------------------

/**
 * Reporte dans les catalogues les traductions écrites dans les lots (`.i18n/lots/<langue>/*.json`,
 * champ `traduction`) ; un lot sans traduction ne change rien. `[langue]` limite à une langue.
 */
/**
 * Lots de relecture : TOUS les messages d'une langue, traduction comprise, par domaine, dans
 * `.i18n/relecture/<langue>/`. Le relecteur corrige `traduction` ; `integrer <langue> --relecture`
 * reporte ses corrections. Les lots de traduction (`.i18n/lots/`) ne sont pas touchés.
 */
function relecture() {
  const tous = messages();
  const g = glossaire();
  for (const langue of LANGUES.filter((l) => !positionnels[0] || l === positionnels[0])) {
    rmSync(join(TRAVAIL, "relecture", langue), { recursive: true, force: true });
    const parDomaine = new Map();
    for (const m of tous) {
      const d = domaine(m.emplacements[0]);
      if (!parDomaine.has(d)) parDomaine.set(d, []);
      parDomaine.get(d).push({
        id: m.id,
        source: m.texte,
        sens: m.sens,
        description: m.description,
        rust: m.rust || undefined,
        emplacements: m.emplacements,
        extrait: extrait(m.emplacements[0]),
        glossaire: termesDe(m.texte, g).map((t) => ({ fr: t.fr, sens: t.sens, traduction: t[langue], note: t.note })),
        traduction: lireCibleMemo(langue, m.rust)[m.id] ?? "",
      });
    }
    for (const [d, lot] of [...parDomaine].sort()) {
      for (let i = 0; i < lot.length; i += 120) {
        const nom = lot.length > 120 ? `${d}-${i / 120 + 1}` : d;
        ecrireJson(join(TRAVAIL, "relecture", langue, `${nom}.json`), lot.slice(i, i + 120));
      }
    }
    console.log(`${langue} : ${tous.length} message(s) à relire, en ${parDomaine.size} domaine(s) (.i18n/relecture/${langue}/).`);
  }
}

function integrer() {
  for (const langue of LANGUES.filter((l) => !positionnels[0] || l === positionnels[0])) {
    const dossier = join(TRAVAIL, option("relecture") ? "relecture" : "lots", langue);
    if (!existsSync(dossier)) continue;
    const cibles = { false: lireCible(langue, false), true: lireCible(langue, true) };
    let n = 0;
    for (const f of readdirSync(dossier).filter((f) => f.endsWith(".json"))) {
      for (const m of lireJson(join(dossier, f), [])) {
        if (typeof m.traduction !== "string" || !m.traduction.trim()) continue;
        cibles[!!m.rust][m.id] = m.traduction;
        n++;
      }
    }
    ecrireCible(langue, false, cibles.false);
    ecrireCible(langue, true, cibles.true);
    console.log(`${langue} : ${n} traduction(s) intégrée(s) depuis ${chemin(dossier)}/.`);
  }
}

const commandes = { extraire, fusionner, verifier, reperer, integrer, relecture };
if (!commandes[process.argv[2]]) {
  console.log("Usage : node scripts/i18n.mjs extraire | fusionner | verifier [--complet] [--details] | reperer [chemin] [--details] [--strict]");
  process.exit(process.argv[2] ? 1 : 0);
}
await commandes[process.argv[2]]();
