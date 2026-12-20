// Texte d'un PDF produit par anvaya (Typst / krilla), pour les tests e2e et la recette.
//
//   import { textePdf } from "../outils/pdf-texte.mjs";
//   const texte = textePdf(readFileSync(chemin));
//
//   node e2e/outils/pdf-texte.mjs fichier.pdf      affiche le texte
//
// Lecteur volontairement minimal, fait pour les PDF d'anvaya et eux seuls : objets non
// compressés (pas de flux d'objets), polices Type0 « Identity-H » avec une table ToUnicode,
// contenus compressés en Flate. Les morceaux de texte sont renvoyés dans l'ordre du flux,
// séparés par une espace ; les espaces multiples sont réduites. Les polices d'impression n'ont
// ni `⟦` ni `⟧` : en pseudo-langue, elles sortent « ? » (docs/i18n.md).
import { readFileSync } from "node:fs";
import { inflateSync } from "node:zlib";
import { fileURLToPath } from "node:url";

/** Objets du PDF : numéro → { dict, flux (Buffer décompressé ou null) }. */
function objets(octets) {
  const brut = octets.toString("latin1");
  const table = new Map();
  const re = /(\d+) 0 obj\s*([\s\S]*?)endobj/g;
  let m;
  while ((m = re.exec(brut))) {
    const corps = m[2];
    const debutFlux = corps.search(/stream\r?\n/);
    let dict = corps;
    let flux = null;
    if (debutFlux >= 0 && /^\s*<</.test(corps)) {
      dict = corps.slice(0, debutFlux);
      const saut = corps.slice(debutFlux).match(/^stream\r?\n/)[0].length;
      const longueur = Number(dict.match(/\/Length (\d+)(?! \d+ R)/)?.[1] ?? NaN);
      const debut = m.index + m[0].indexOf(corps) + debutFlux + saut;
      const fin = Number.isFinite(longueur) ? debut + longueur : brut.indexOf("endstream", debut);
      let donnees = octets.subarray(debut, fin);
      if (/\/FlateDecode/.test(dict)) {
        try {
          donnees = inflateSync(donnees);
        } catch {
          donnees = null;
        }
      }
      flux = donnees;
    }
    table.set(Number(m[1]), { dict, flux });
  }
  return table;
}

const ref = (texte, cle) => Number(texte.match(new RegExp(`/${cle}\\s*(\\d+) 0 R`))?.[1] ?? NaN);

/** Table ToUnicode : code (hexadécimal, 4 chiffres) → texte. */
function cmap(flux) {
  const table = new Map();
  const texte = flux.toString("latin1");
  const versTexte = (hex) => {
    let s = "";
    for (let i = 0; i + 4 <= hex.length; i += 4) s += String.fromCharCode(parseInt(hex.slice(i, i + 4), 16));
    return s;
  };
  for (const bloc of texte.matchAll(/beginbfchar([\s\S]*?)endbfchar/g)) {
    for (const [, code, uni] of bloc[1].matchAll(/<([0-9a-fA-F]+)>\s*<([0-9a-fA-F]*)>/g)) table.set(code.toUpperCase().padStart(4, "0"), versTexte(uni));
  }
  for (const bloc of texte.matchAll(/beginbfrange([\s\S]*?)endbfrange/g)) {
    for (const [, de, a, suite] of bloc[1].matchAll(/<([0-9a-fA-F]+)>\s*<([0-9a-fA-F]+)>\s*(<[0-9a-fA-F]*>|\[[^\]]*\])/g)) {
      const debut = parseInt(de, 16);
      const fin = parseInt(a, 16);
      const tableau = suite.startsWith("[") ? [...suite.matchAll(/<([0-9a-fA-F]*)>/g)].map((x) => x[1]) : null;
      const base = tableau ? 0 : parseInt(suite.slice(1, -1), 16);
      for (let c = debut; c <= fin; c++) {
        const cle = c.toString(16).toUpperCase().padStart(4, "0");
        table.set(cle, tableau ? versTexte(tableau[c - debut] ?? "") : String.fromCodePoint(base + (c - debut)));
      }
    }
  }
  return table;
}

/** Les polices d'un dictionnaire de ressources : nom (`f0`) → table ToUnicode. */
function polices(table, numeroRessources, cache) {
  const ressources = table.get(numeroRessources)?.dict ?? "";
  const dictPolices = ressources.match(/\/Font\s*<<([\s\S]*?)>>/)?.[1] ?? "";
  const resultat = new Map();
  for (const [, nom, numero] of dictPolices.matchAll(/\/([^\s/<>[\]]+)\s*(\d+) 0 R/g)) {
    const n = Number(numero);
    if (!cache.has(n)) {
      const toUnicode = ref(table.get(n)?.dict ?? "", "ToUnicode");
      const flux = table.get(toUnicode)?.flux;
      cache.set(n, flux ? cmap(flux) : new Map());
    }
    resultat.set(nom, cache.get(n));
  }
  return resultat;
}

/**
 * Jetons d'un flux de contenu : `{ t: "lit", octets }` (chaîne `(…)` ou `<…>`), `{ t: "nom" }`,
 * `{ t: "nb" }`, `{ t: "[" }`, `{ t: "]" }`, `{ t: "op" }`. Les dictionnaires `<<…>>` (marques de
 * contenu balisé) sont sautés.
 */
function* jetons(c) {
  const blanc = (x) => x === " " || x === "\n" || x === "\r" || x === "\t" || x === "\f" || x === "\0";
  const delim = (x) => "()<>[]{}/%".includes(x);
  let i = 0;
  while (i < c.length) {
    const x = c[i];
    if (blanc(x)) i++;
    else if (x === "%") while (i < c.length && c[i] !== "\n" && c[i] !== "\r") i++;
    else if (x === "(") {
      const octets = [];
      let profondeur = 1;
      i++;
      while (i < c.length && profondeur > 0) {
        const y = c[i];
        if (y === "\\") {
          const z = c[i + 1];
          const octal = c.slice(i + 1, i + 4).match(/^[0-7]{1,3}/)?.[0];
          if (octal) {
            octets.push(parseInt(octal, 8) & 0xff);
            i += 1 + octal.length;
            continue;
          }
          i += 2;
          if (z === "\r" || z === "\n") {
            if (z === "\r" && c[i] === "\n") i++;
            continue;
          }
          octets.push({ n: 10, r: 13, t: 9, b: 8, f: 12 }[z] ?? z.charCodeAt(0));
          continue;
        }
        if (y === "(") profondeur++;
        if (y === ")" && --profondeur === 0) {
          i++;
          break;
        }
        octets.push(y.charCodeAt(0) & 0xff);
        i++;
      }
      yield { t: "lit", octets };
    } else if (x === "<" && c[i + 1] === "<") {
      // Dictionnaire en ligne (BDC) : sauté, imbrication comprise.
      let profondeur = 0;
      while (i < c.length) {
        if (c[i] === "<" && c[i + 1] === "<") (profondeur++, (i += 2));
        else if (c[i] === ">" && c[i + 1] === ">") {
          i += 2;
          if (--profondeur === 0) break;
        } else if (c[i] === "(") {
          // Chaîne dans le dictionnaire (/ActualText…) : sautée, parenthèses et échappements compris.
          let p = 0;
          for (; i < c.length; i++) {
            if (c[i] === "\\") i++;
            else if (c[i] === "(") p++;
            else if (c[i] === ")" && --p === 0) {
              i++;
              break;
            }
          }
        } else i++;
      }
      yield { t: "dict" };
    } else if (x === "<") {
      const fin = c.indexOf(">", i);
      const h = c.slice(i + 1, fin).replace(/\s/g, "");
      const octets = [];
      for (let k = 0; k < h.length; k += 2) octets.push(parseInt(h.slice(k, k + 2).padEnd(2, "0"), 16));
      i = fin + 1;
      yield { t: "lit", octets };
    } else if (x === "[" || x === "]") {
      i++;
      yield { t: x };
    } else if (x === "/") {
      let j = i + 1;
      while (j < c.length && !blanc(c[j]) && !delim(c[j])) j++;
      yield { t: "nom", v: c.slice(i + 1, j) };
      i = j;
    } else if (x === "{" || x === "}" || x === ")" || x === ">") i++;
    else {
      let j = i;
      while (j < c.length && !blanc(c[j]) && !delim(c[j])) j++;
      const v = c.slice(i, j);
      yield /^[-+]?(\d+\.?\d*|\.\d+)$/.test(v) ? { t: "nb", v: Number(v) } : { t: "op", v };
      i = j;
    }
  }
}

/** Texte d'un flux de contenu : `/f0 9 Tf`, `(…) Tj`, `[(…) -12 (…)] TJ`, `' "`, `ET`. */
function texteContenu(contenu, policesPage) {
  const morceaux = [];
  let courante = new Map();
  // Polices Identity-H : deux octets par glyphe, lus dans la table ToUnicode de la police.
  const decoder = (octets) => {
    let s = "";
    for (let k = 0; k + 1 < octets.length; k += 2) {
      const cle = ((octets[k] << 8) | octets[k + 1]).toString(16).toUpperCase().padStart(4, "0");
      s += courante.get(cle) ?? "";
    }
    return s;
  };
  let pile = [];
  let tableau = null;
  for (const j of jetons(contenu)) {
    if (j.t === "[") tableau = [];
    else if (j.t === "]") {
      pile.push({ t: "tab", v: tableau ?? [] });
      tableau = null;
    } else if (tableau) tableau.push(j);
    else if (j.t !== "op") pile.push(j);
    else {
      if (j.v === "Tf") {
        const nom = pile.findLast((x) => x.t === "nom");
        if (nom) courante = policesPage.get(nom.v) ?? new Map();
      } else if (j.v === "Tj" || j.v === "'" || j.v === '"') {
        const l = pile.findLast((x) => x.t === "lit");
        if (l) morceaux.push(decoder(l.octets));
      } else if (j.v === "TJ") {
        const tab = pile.findLast((x) => x.t === "tab");
        let s = "";
        for (const e of tab?.v ?? []) {
          if (e.t === "lit") s += decoder(e.octets);
          // Un grand recul entre deux morceaux (en millièmes de cadratin) marque une espace.
          else if (e.t === "nb" && e.v < -200) s += " ";
        }
        morceaux.push(s);
      } else if (j.v === "ET" || j.v === "Td" || j.v === "TD" || j.v === "Tm" || j.v === "T*") {
        morceaux.push(" ");
      }
      pile = [];
    }
  }
  return morceaux.join("");
}

/** Texte de toutes les pages, dans l'ordre des pages. */
export function textePdf(octets) {
  const table = objets(Buffer.isBuffer(octets) ? octets : Buffer.from(octets));
  const cache = new Map();
  const pages = [...table.entries()].filter(([, o]) => /\/Type\s*\/Page(?![s\w])/.test(o.dict));
  // Ordre des pages : celui du tableau /Kids de l'arbre des pages, sinon celui des numéros.
  const kids = [...table.values()].find((o) => /\/Type\s*\/Pages/.test(o.dict))?.dict.match(/\/Kids\s*\[([^\]]*)\]/)?.[1];
  const ordre = kids ? [...kids.matchAll(/(\d+) 0 R/g)].map((x) => Number(x[1])) : pages.map(([n]) => n);
  const textes = [];
  for (const n of ordre) {
    const page = table.get(n);
    if (!page) continue;
    const policesPage = polices(table, ref(page.dict, "Resources"), cache);
    const contenus = page.dict.match(/\/Contents\s*\[([^\]]*)\]/)?.[1];
    const numeros = contenus ? [...contenus.matchAll(/(\d+) 0 R/g)].map((x) => Number(x[1])) : [ref(page.dict, "Contents")];
    for (const c of numeros) {
      const flux = table.get(c)?.flux;
      if (flux) textes.push(texteContenu(flux.toString("latin1"), policesPage));
    }
  }
  return textes.join(" ").replace(/\s+/g, " ").trim();
}

// Utilisation en ligne de commande : `node e2e/outils/pdf-texte.mjs fichier.pdf`.
if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1] && process.argv[2]) {
  console.log(textePdf(readFileSync(process.argv[2])));
}
