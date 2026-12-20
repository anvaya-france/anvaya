// Recette visuelle des langues (docs/i18n.md, phase 7) : captures, textes non balisés, débordements
// et PDF, à relire par l'utilisateur.
//
//   node e2e/outils/recette-langues.mjs [dossier] [options]
//
//   dossier          dossier de sortie, HORS du dépôt (une écriture dans le dépôt recharge
//                    l'application) ; par défaut : <dossier temporaire>/anvaya-recette-langues-<date>
//   --langues=a,b    langues de l'interface à capturer (défaut : fr,en-GB,es-ES)
//   --sans-pseudo    pas de balayage en pseudo-langue (qps)
//   --sans-pdf       pas de PDF
//   --garder         garde la base de test (sinon supprimée à la fin)
//
// Comme `npm run e2e`, l'outil lance l'application (`tauri dev`) sur une base temporaire neuve,
// avec un faux Gemini et une fausse plateforme Super PDP : aucune autre instance ne doit tourner
// (port 9223), et aucun fichier du dépôt ne doit changer pendant l'exécution.
//
// Il produit, dans le dossier de sortie :
// - captures/<langue>/NN-<écran>.png : chaque écran du menu (MENU de src/app/layout/menu.ts,
//   entrées qui ont une route, « + Nouveau » compris), puis des écrans clés : fiche devis, fiche
//   facture, éditeur de facture, fiche et formulaire client, chaque section des Préférences ;
// - pdf/<langue du client>/ : devis, facture et lettres de relance (niveaux 1 à 3) d'un client
//   de chaque langue, avec leur texte (.txt) ;
// - pseudo.json : en pseudo-langue, écran par écran, les textes visibles sans ⟦…⟧ (hors données
//   de test connues) et les textes à deux paires de crochets (phrases assemblées) ;
// - resultats.json et synthese.md : la synthèse (captures, textes non balisés, textes qui
//   débordent de leur conteneur : `scrollWidth > clientWidth` sur les boutons, onglets, en-têtes
//   de colonne et entrées du menu, mots français restés dans les PDF traduits).
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { connecter, pause } from "../cdp.mjs";
import { demarrerGeminiFactice } from "../gemini-factice.mjs";
import { lancerApp } from "../lancer-app.mjs";
import { demarrerSuperPdpFactice } from "../superpdp-factice.mjs";
import { textePdf } from "./pdf-texte.mjs";

const racine = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");

// --- Arguments -------------------------------------------------------------------------------
const args = process.argv.slice(2);
const option = (nom) => args.find((a) => a.startsWith(`--${nom}=`))?.split("=")[1];
const drapeau = (nom) => args.includes(`--${nom}`);
const horodatage = new Date().toISOString().slice(0, 16).replace(/[-:T]/g, "");
const sortie = resolve(args.find((a) => !a.startsWith("--")) ?? join(tmpdir(), `anvaya-recette-langues-${horodatage}`));
const LANGUES = (option("langues") ?? "fr,en-GB,es-ES").split(",").map((l) => l.trim()).filter(Boolean);
const avecPseudo = !drapeau("sans-pseudo");
const avecPdf = !drapeau("sans-pdf");
const garder = drapeau("garder");

const rel = relative(racine, sortie);
if (!rel.startsWith("..") && !isAbsolute(rel)) {
  console.error(`Le dossier de sortie doit être hors du dépôt (${sortie}) : une écriture dans le dépôt recharge l'application.`);
  process.exit(2);
}
mkdirSync(sortie, { recursive: true });

// --- Outils ----------------------------------------------------------------------------------
const invoquer = (page, commande, a = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(a)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);

/** Comme `invoquer`, mais une erreur arrête l'outil (préparation des données). */
async function exiger(page, commande, a = {}) {
  const r = await invoquer(page, commande, a);
  if (r.erreur !== undefined) throw new Error(`${commande} : ${JSON.stringify(r.erreur)}`);
  return r.ok;
}

const iso = (d = new Date()) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
const dansJours = (n) => iso(new Date(Date.now() + n * 24 * 3600 * 1000));
const slug = (route) => route.replace(/^\//, "").replace(/[^\w-]+/g, "_") || "accueil";

/** Routes des entrées du menu (src/app/layout/menu.ts lu sans être exécuté), dans l'ordre. */
function routesDuMenu() {
  const source = readFileSync(join(racine, "src", "app", "layout", "menu.ts"), "utf8");
  const re = /\be\(\s*"([^"]+)",\s*\$localize`(?:[^`\\]|\\.)*`\s*,\s*"([^"]+)"\s*\)/g;
  const routes = [];
  for (const m of source.matchAll(re)) routes.push({ id: m[1], route: m[2] });
  return routes;
}

/** Attend la fenêtre rechargée dans `langue` (attribut `lang` du document ; `fr` en pseudo-langue). */
async function attendreLangue(page, langue) {
  const lang = langue === "qps" ? "fr" : langue;
  await page.attendre(`document.readyState === 'complete' && document.documentElement.lang === ${JSON.stringify(lang)} && document.querySelector('app-shell main')`, {
    delai: 20000,
  });
  await pause(500);
}

async function changerLangue(page, langue) {
  await exiger(page, "changer_langue_interface", { langue });
  await page.aller("/tableau", { strict: false });
  await attendreLangue(page, langue);
}

/** Ouvre tous les groupes du menu (leur état est mémorisé d'un écran à l'autre). */
async function ouvrirMenu(page) {
  await page.js(`(async () => {
    for (const b of document.querySelectorAll('[data-groupe]')) {
      if (b.getAttribute('aria-expanded') !== 'true') { b.click(); await new Promise((r) => setTimeout(r, 80)); }
    }
  })()`);
  await pause(300);
}

/** Routes visibles dans le menu affiché (complément de `routesDuMenu`). */
const routesAffichees = (page) =>
  page.js(`[...document.querySelectorAll('aside a[data-menu]')].map((a) => ({ id: a.dataset.menu, route: a.getAttribute('href') })).filter((r) => r.route)`);

/** Éléments dont le texte déborde : boutons, onglets, en-têtes de colonne, entrées du menu. */
const DEBORDEMENTS = `(() => {
  const selecteurs = 'button, a.btn, [role=tab], [data-onglet], [data-onglet-fiche], th, aside a[data-menu], [data-groupe], [data-section]';
  const resultat = [];
  for (const el of document.querySelectorAll(selecteurs)) {
    const r = el.getBoundingClientRect();
    const s = getComputedStyle(el);
    if (!r.width || !r.height || s.visibility === 'hidden' || s.display === 'none' || !el.clientWidth) continue;
    if (el.scrollWidth > el.clientWidth + 1) {
      const texte = (el.innerText || el.textContent || el.getAttribute('aria-label') || '').replace(/\\s+/g, ' ').trim();
      if (!texte) continue;
      const attributs = [...el.attributes].filter((a) => a.name.startsWith('data-') && !a.name.startsWith('data-ng')).map((a) => a.name + (a.value ? '=' + a.value : '')).join(' ');
      resultat.push({ element: el.tagName.toLowerCase() + (attributs ? ' [' + attributs + ']' : ''), texte: texte.slice(0, 120), scrollWidth: el.scrollWidth, clientWidth: el.clientWidth });
    }
  }
  return resultat;
})()`;

/** Textes visibles sans ⟦…⟧ (pseudo-langue), et textes à deux paires de crochets. */
const NON_BALISES = `(() => {
  const textes = new Set();
  const assembles = new Set();
  const visible = (el) => { const r = el.getBoundingClientRect(); const s = getComputedStyle(el); return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none'; };
  const CONTENEURS = 'p, li, td, th, label, button, a, h1, h2, h3, h4, h5, dt, dd, legend, summary, figcaption, [i18n]';
  const marche = document.createTreeWalker(document.querySelector('app-root') ?? document.body, NodeFilter.SHOW_TEXT);
  let n;
  while ((n = marche.nextNode())) {
    const t = n.textContent.replace(/\\s+/g, ' ').trim();
    if (!/\\p{L}{2,}/u.test(t)) continue;
    const el = n.parentElement;
    if (!el || el.closest('script, style, svg, [data-e2e-ignorer]') || !visible(el)) continue;
    if ((t.match(/⟦/g) ?? []).length >= 2) assembles.add(t.slice(0, 160));
    if (t.includes('⟦') || t.includes('⟧')) continue;
    // Morceau d'un message à balises (« ⟦Texte <strong>…</strong> suite⟧ ») : le conteneur a les crochets.
    const conteneur = el.closest(CONTENEURS) ?? el.parentElement?.parentElement ?? el;
    const texteConteneur = conteneur.textContent;
    if (texteConteneur.length < 600 && texteConteneur.includes('⟦')) continue;
    textes.add(t.slice(0, 160));
  }
  for (const el of document.querySelectorAll('app-root [placeholder], app-root [title], app-root [aria-label]')) {
    for (const a of ['placeholder', 'title', 'aria-label']) {
      const v = el.getAttribute(a);
      if (v && /\\p{L}{2,}/u.test(v) && !v.includes('⟦')) textes.add('@' + a + ' ' + v.slice(0, 160));
    }
  }
  return { textes: [...textes], assembles: [...assembles] };
})()`;

/** Chaînes des données de test (clients, articles, société…) : ignorées dans le balayage. */
async function donneesConnues(page) {
  const chaines = new Set(["anvaya", "Clippy", "OpenConcerto", "GPL-3.0-only", "Français", "English", "Español"]);
  const glossaire = JSON.parse(readFileSync(join(racine, "src", "locale", "glossaire.json"), "utf8"));
  for (const c of glossaire.conserves ?? []) if (c.terme) chaines.add(c.terme);
  const ajouter = (v) => {
    if (typeof v === "string") {
      const t = v.replace(/\s+/g, " ").trim();
      if (t.length >= 2) chaines.add(t);
    } else if (Array.isArray(v)) v.forEach(ajouter);
    else if (v && typeof v === "object") Object.values(v).forEach(ajouter);
  };
  for (const [commande, a] of [
    ["lister_clients", { inclureArchives: true }],
    ["lister_fournisseurs", { inclureArchives: true }],
    ["lister_articles", { inclureArchives: true }],
    ["lister_familles_articles", {}],
    ["lister_unites", {}],
    ["lister_produits_configurables", {}],
    ["lire_societe", {}],
  ]) {
    const r = await invoquer(page, commande, a);
    if (r.ok) ajouter(r.ok);
  }
  return chaines;
}

/** Vrai si le texte n'est fait que de données connues, de nombres, de codes, d'adresses e-mail. */
function estDonnee(texte, donnees, triees) {
  const t = texte.startsWith("@") ? texte.replace(/^@\S+ /, "") : texte;
  if (donnees.has(t)) return true;
  let reste = t.replace(/\S+@\S+\.\S+/g, " ").replace(/https?:\/\/\S+/g, " ");
  for (const d of triees) if (reste.includes(d)) reste = reste.split(d).join(" ");
  // Codes (D2026-0001, POR-ALV-83, FR76…) : majuscules, chiffres et ponctuation.
  reste = reste.replace(/\b[A-Z0-9][A-Z0-9._\/-]*\d[A-Z0-9._\/-]*\b/g, " ");
  return !/\p{L}{2,}/u.test(reste);
}

/** Mots français qui ne doivent plus figurer dans un PDF traduit (libellés fixes d'anvaya). */
const FRANCAIS_PDF = [
  "FACTURE", "DEVIS", "Total HT", "Total TTC", "Désignation", "Qté", "Échéance", "Net à payer", "Règlement par", "Merci",
  "Bon pour accord", "Date d'échéance", "Pénalités", "Indemnité forfaitaire", "Madame, Monsieur", "Veuillez", "restant dû",
];

// --- Déroulement -----------------------------------------------------------------------------
const dossierDonnees = mkdtempSync(join(tmpdir(), "anvaya-recette-"));
const resultats = { date: new Date().toISOString(), sortie, langues: {}, pseudo: null, pdf: [], erreurs: [] };
console.log(`Sortie : ${sortie}\nDonnées de test : ${dossierDonnees}\nDémarrage de l'application…`);

// La base de test démarre en français : pas de langue de premier lancement imposée.
delete process.env.ANVAYA_LANGUE_SYSTEME;
process.env.ANVAYA_CLIPPY_API_URL = await demarrerGeminiFactice();
process.env.ANVAYA_SUPERPDP_API_URL = await demarrerSuperPdpFactice();
const app = await lancerApp({ racine, dossierDonnees, dossierCaptures: sortie });
let page;
let codeSortie = 0;
try {
  page = await connecter({ dossierCaptures: sortie });
  await page.attendre(`window.__TAURI_INTERNALS__`, { delai: 15000 });
  await exiger(page, "ignorer_assistant");
  await exiger(page, "installer_catalogue_depart", { depart: "menuiserie" });
  await changerLangue(page, "fr");

  // 1. Données : une société complète, un client par langue, leurs devis, factures et relances.
  const societe = await exiger(page, "lire_societe");
  await exiger(page, "enregistrer_societe", {
    societe: {
      ...societe,
      raisonSociale: societe.raisonSociale?.trim() || "Atelier du Chêne",
      adresseLigne1: societe.adresseLigne1 || "1 rue du Bois",
      codePostal: societe.codePostal || "69001",
      ville: societe.ville || "Lyon",
      siret: societe.siret || "73282932000074",
      tvaIntracom: societe.tvaIntracom || "FR44732829320",
    },
  });
  const t20 = (await exiger(page, "lister_taux_tva")).find((t) => t.taux === 2000)?.id ?? null;
  const ligne = (designation, unite, quantite, prix) => ({
    id: null, type: "libre", articleId: null, code: null, designation, description: null, unite, nature: null,
    quantite, prixUnitaire: prix, remise: 0, tauxTvaId: t20, coutUnitaire: null, avancement: null,
  });
  const lignes = () => [ligne("Pose de parquet chêne", "m²", 12_500, 450_000), ligne("Plinthes assorties", "ml", 18_000, 120_000)];
  const CLIENTS = { fr: ["Martin", "Claire"], "en-GB": ["Smith", "Oliver"], "es-ES": ["Fernández", "Lucía"] };
  const documents = {};
  for (const [langue, [nom, prenom]] of Object.entries(CLIENTS)) {
    const client = await exiger(page, "creer_client", {
      client: {
        type: "particulier", nom, prenom, langue, email: `${prenom.toLowerCase()}@exemple.fr`,
        adresse: { id: null, type: "facturation", libelle: null, destinataire: null, ligne1: "12 rue de la Paix", ligne2: null, codePostal: "75002", ville: "Paris", pays: null, parDefaut: true },
      },
    });
    const creer = async (typeDocument, objet) => {
      const saisie = await exiger(page, "preparer_document_vente", { typeDocument, clientId: client.id, depuis: null });
      saisie.objet = objet;
      saisie.lignes = lignes();
      return exiger(page, "creer_document_vente", { saisie });
    };
    const devis = await creer("devis", "Rénovation du séjour");
    await exiger(page, "changer_etat_document_vente", { id: devis.id, action: "finaliser", details: null });
    const facture = await creer("facture", "Rénovation du séjour");
    await exiger(page, "emettre_document_vente", { id: facture.id, date: null });
    const brouillon = await creer("facture", "Travaux complémentaires");
    documents[langue] = { client, devis, facture, brouillon };
  }

  // 2. PDF : ils suivent la langue du client, pas celle de l'écran (une seule fois suffit).
  if (avecPdf) {
    const ecrirePdf = async (langue, nom, enregistrer) => {
      const dossier = join(sortie, "pdf", langue);
      mkdirSync(dossier, { recursive: true });
      const chemin = join(dossier, `${nom}.pdf`);
      const r = await enregistrer(chemin);
      if (r.erreur !== undefined || !existsSync(chemin)) {
        resultats.erreurs.push(`PDF ${langue}/${nom} : ${JSON.stringify(r.erreur)}`);
        return;
      }
      let texte = "";
      try {
        texte = textePdf(readFileSync(chemin));
      } catch (e) {
        resultats.erreurs.push(`texte du PDF ${langue}/${nom} : ${e.message}`);
      }
      writeFileSync(join(dossier, `${nom}.txt`), texte);
      const restes = langue === "fr" ? [] : FRANCAIS_PDF.filter((m) => texte.includes(m));
      resultats.pdf.push({ langue, nom, pdf: relative(sortie, chemin), texte: relative(sortie, join(dossier, `${nom}.txt`)), francaisRestant: restes });
    };
    for (const [langue, d] of Object.entries(documents)) {
      await ecrirePdf(langue, "devis", (chemin) => invoquer(page, "enregistrer_pdf_document_vente", { id: d.devis.id, chemin }));
      await ecrirePdf(langue, "facture", (chemin) => invoquer(page, "enregistrer_pdf_document_vente", { id: d.facture.id, chemin }));
    }
    // Relances : l'horloge de test avance de 120 jours, les factures du jour sont alors en retard.
    await exiger(page, "definir_date_du_jour_de_test", { jour: dansJours(120) });
    try {
      for (const [langue, d] of Object.entries(documents)) {
        for (const niveau of [1, 2, 3]) {
          await ecrirePdf(langue, `relance-niveau-${niveau}`, async (chemin) => {
            const apercu = await invoquer(page, "apercu_proposition_relance", { clientId: d.client.id, niveau });
            if (apercu.erreur !== undefined) return apercu;
            return invoquer(page, "enregistrer_apercu", { jeton: apercu.ok.jeton, chemin });
          });
        }
      }
    } finally {
      await invoquer(page, "definir_date_du_jour_de_test", { jour: null });
    }
  }

  // 3. Écrans : ceux du menu, puis les écrans clés.
  const es = documents["es-ES"];
  const routes = new Map(routesDuMenu().map((r) => [r.route, r.id]));
  await ouvrirMenu(page);
  for (const r of await routesAffichees(page)) if (!routes.has(r.route)) routes.set(r.route, r.id);
  routes.delete("/tableau");
  // Sections des Préférences (celle de la langue comprise, si elle est affichée).
  await page.aller("/parametres/societe");
  await page.attendre(`document.querySelector('nav a[data-section]')`, { delai: 15000 });
  const sections = await page.js(`[...document.querySelectorAll('nav a[data-section]')].map((a) => a.dataset.section)`);
  const ecrans = [
    { route: "/tableau", nom: "tableau" },
    ...[...routes].map(([route, id]) => ({ route, nom: id })),
    { route: `/devis/${es.devis.id}`, nom: "fiche-devis" },
    { route: `/factures/${es.facture.id}`, nom: "fiche-facture" },
    { route: `/factures/${es.brouillon.id}/modifier`, nom: "editeur-facture" },
    { route: "/factures/nouveau/libre", nom: "nouvelle-facture-libre" },
    { route: `/clients/${es.client.id}`, nom: "fiche-client" },
    ...sections.map((s) => ({ route: `/parametres/${s}`, nom: `preferences-${s}` })),
  ];

  for (const langue of LANGUES) {
    console.log(`\n▶ ${langue} : ${ecrans.length} écrans`);
    await changerLangue(page, langue);
    await ouvrirMenu(page);
    const dossier = join(sortie, "captures", langue);
    mkdirSync(dossier, { recursive: true });
    page.dossierCaptures = dossier;
    const bilan = { captures: [], debordements: [], erreurs: [] };
    resultats.langues[langue] = bilan;
    // Débordements du menu : mesurés une fois, tous groupes ouverts.
    for (const d of await page.js(DEBORDEMENTS)) if (d.element.includes("data-menu") || d.element.includes("data-groupe")) bilan.debordements.push({ ecran: "menu", ...d });
    let n = 0;
    for (const e of ecrans) {
      const nom = `${String(++n).padStart(3, "0")}-${slug(e.nom)}`;
      try {
        await page.aller(e.route, { strict: false });
        await pause(900);
        const fichier = await page.capture(nom);
        bilan.captures.push({ route: e.route, nom: e.nom, fichier: relative(sortie, fichier) });
        for (const d of await page.js(DEBORDEMENTS)) {
          if (d.element.includes("data-menu") || d.element.includes("data-groupe")) continue;
          bilan.debordements.push({ ecran: e.route, ...d });
        }
      } catch (err) {
        bilan.erreurs.push(`${e.route} : ${err.message}`);
      }
      process.stdout.write(".");
    }
    console.log(`\n  ${bilan.captures.length} captures, ${bilan.debordements.length} débordements, ${bilan.erreurs.length} erreurs`);
  }

  // 4. Pseudo-langue : textes visibles sans ⟦…⟧, écran par écran.
  if (avecPseudo) {
    console.log(`\n▶ qps : balayage de ${ecrans.length} écrans`);
    const donnees = await donneesConnues(page);
    const triees = [...donnees].filter((d) => d.length >= 3).sort((a, b) => b.length - a.length);
    await changerLangue(page, "qps");
    await ouvrirMenu(page);
    const parEcran = {};
    const assembles = {};
    for (const e of ecrans) {
      try {
        await page.aller(e.route, { strict: false });
        await pause(900);
        const r = await page.js(NON_BALISES);
        const textes = r.textes.filter((t) => !estDonnee(t, donnees, triees));
        if (textes.length) parEcran[e.route] = textes;
        if (r.assembles.length) assembles[e.route] = r.assembles;
      } catch (err) {
        parEcran[e.route] = [`ERREUR ${err.message}`];
      }
      process.stdout.write(".");
    }
    const distincts = new Map();
    for (const [route, textes] of Object.entries(parEcran)) for (const t of textes) distincts.set(t, [...(distincts.get(t) ?? []), route]);
    resultats.pseudo = { parEcran, assembles, distincts: Object.fromEntries(distincts) };
    writeFileSync(join(sortie, "pseudo.json"), JSON.stringify(resultats.pseudo, null, 1));
    console.log(`\n  ${distincts.size} textes distincts sans ⟦…⟧ sur ${Object.keys(parEcran).length} écrans`);
  }

  if (page.erreursConsole.length) resultats.erreurs.push(...page.erreursConsole.slice(0, 50).map((e) => `console : ${e}`));
} catch (e) {
  codeSortie = 1;
  resultats.erreurs.push(`arrêt : ${e.stack ?? e.message}`);
  console.error(e);
} finally {
  // L'application revient au français, puis s'arrête.
  if (page) {
    await invoquer(page, "changer_langue_interface", { langue: "fr" }).catch(() => {});
    page.fermer();
  }
  await app.arreter();
  if (!garder) {
    try {
      rmSync(dossierDonnees, { recursive: true, force: true, maxRetries: 20, retryDelay: 500 });
    } catch {
      console.warn(`Impossible de supprimer ${dossierDonnees} (fichiers encore verrouillés).`);
    }
  }
}

// --- Synthèse --------------------------------------------------------------------------------
writeFileSync(join(sortie, "resultats.json"), JSON.stringify(resultats, null, 1));
writeFileSync(join(sortie, "synthese.md"), synthese(resultats));
console.log(`\nSynthèse : ${join(sortie, "synthese.md")}`);
process.exit(codeSortie);

function synthese(r) {
  const lien = (chemin) => `[${chemin.replace(/\\/g, "/")}](${encodeURI(chemin.replace(/\\/g, "/"))})`;
  const cellule = (t) => String(t ?? "").replace(/\|/g, "\\|").replace(/\n/g, " ");
  const l = [`# Recette des langues : ${r.date.slice(0, 16).replace("T", " ")}`, ""];
  l.push(`Sortie : \`${r.sortie}\``, "");
  if (r.erreurs.length) {
    l.push("## Erreurs", "", ...r.erreurs.map((e) => `- ${cellule(e)}`), "");
  }
  l.push("## Sommaire", "", "| Langue | Captures | Débordements | Erreurs |", "|---|---|---|---|");
  for (const [langue, b] of Object.entries(r.langues)) l.push(`| ${langue} | ${b.captures.length} | ${b.debordements.length} | ${b.erreurs.length} |`);
  if (r.pseudo) l.push("", `Pseudo-langue : ${Object.keys(r.pseudo.distincts).length} textes distincts sans ⟦…⟧, ${Object.keys(r.pseudo.assembles).length} écrans avec des phrases assemblées.`);
  l.push("", `PDF : ${r.pdf.length}, dont ${r.pdf.filter((p) => p.francaisRestant.length).length} avec des mots français restants.`, "");

  for (const [langue, b] of Object.entries(r.langues)) {
    l.push(`## Interface ${langue}`, "");
    if (b.debordements.length) {
      l.push("### Textes qui débordent", "", "| Écran | Élément | Texte | scrollWidth / clientWidth |", "|---|---|---|---|");
      for (const d of b.debordements) l.push(`| ${cellule(d.ecran)} | ${cellule(d.element)} | ${cellule(d.texte)} | ${d.scrollWidth} / ${d.clientWidth} |`);
      l.push("");
    } else l.push("Aucun texte ne déborde.", "");
    if (b.erreurs.length) l.push("### Écrans en erreur", "", ...b.erreurs.map((e) => `- ${cellule(e)}`), "");
    l.push("### Captures", "", ...b.captures.map((c) => `- \`${c.route}\` : ${lien(c.fichier)}`), "");
  }

  if (r.pseudo) {
    l.push("## Pseudo-langue : textes non balisés", "", "Textes visibles sans ⟦…⟧ (données de test connues écartées). Un texte peut rester une donnée saisie : à juger.", "");
    const distincts = Object.entries(r.pseudo.distincts).sort((a, b) => b[1].length - a[1].length);
    if (distincts.length) {
      l.push("| Texte | Écrans |", "|---|---|");
      for (const [t, routes] of distincts) l.push(`| ${cellule(t)} | ${cellule(routes.slice(0, 6).join(", "))}${routes.length > 6 ? ` (+${routes.length - 6})` : ""} |`);
      l.push("");
    } else l.push("Aucun.", "");
    const assembles = Object.entries(r.pseudo.assembles);
    if (assembles.length) {
      l.push("### Deux paires de crochets dans un même texte (phrase assemblée ?)", "");
      for (const [route, textes] of assembles) for (const t of textes) l.push(`- \`${route}\` : ${cellule(t)}`);
      l.push("");
    }
  }

  if (r.pdf.length) {
    l.push("## PDF", "", "| Langue du client | Document | PDF | Texte | Mots français restants |", "|---|---|---|---|---|");
    for (const p of r.pdf) l.push(`| ${p.langue} | ${p.nom} | ${lien(p.pdf)} | ${lien(p.texte)} | ${cellule(p.francaisRestant.join(", ")) || "-"} |`);
    l.push("");
  }
  return l.join("\n");
}
