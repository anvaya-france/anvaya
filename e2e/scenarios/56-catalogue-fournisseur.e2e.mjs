// Catalogues fournisseurs (étape C5a) : catalogue de « Scierie du Jura » (scénario 22), import
// d'un CSV Excel (Windows-1252, ligne de titre, virgule décimale, unités M3/ML/M2, une ligne en
// erreur), remises fournisseur et famille liée, prix, fiche en lecture seule, réimports
// (modifié, archivé, réactivé, fichier partiel), classeur FAB-DIS, sélecteur de la
// Bibliothèque, copie « Avant import ». Avant 60 : les devis ne voient pas encore ces articles.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { pause } from "../cdp.mjs";

const FABDIS = fileURLToPath(new URL("../../fixtures/catalogue/import/fabdis-2.3.xlsx", import.meta.url));
const ENTETE = "Référence;Désignation;Prix public HT;Unité;Famille;Libellé famille;Sous-famille;Libellé sous-famille;TVA";
const CHE = "CHE-27-SEC;Chêne sec 27 mm;1 850,00;M3;BOIS;Bois massif;FEUIL;Feuillus;20";
const HET = "HET-27;Hêtre étuvé 27 mm;1 420,00;M3;BOIS;Bois massif;FEUIL;Feuillus;20";
const SAP = "SAP-RAB;Sapin raboté 27 × 200;6,20;ML;BOIS;Bois massif;RES;Résineux;20";
const BAD = "BAD-1;Ligne en erreur;12,3x;U;BOIS;Bois massif;;;20";
const MEL = "MEL-LAM-21;Lame mélèze 21 mm;4,90;M2;BOIS;Bois massif;RES;Résineux;20";
const DOUG = "DOUG-45;Douglas 45 × 70;3,15;ML;BOIS;Bois massif;RES;Résineux;20";
const CHA = "CHA-27;Châtaignier 27 mm;1 600,00;M3;BOIS;Bois massif;FEUIL;Feuillus;20";

/** CSV comme Excel l'enregistre en France : Windows-1252, fins de ligne CRLF. */
function csv(dossier, nom, lignes) {
  const chemin = join(dossier, nom);
  writeFileSync(chemin, Buffer.from(["Tarif Scierie du Jura 2026", "", ENTETE, ...lignes].join("\r\n") + "\r\n", "latin1"));
  return chemin;
}

const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);
const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();

async function confirmer(page) {
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(500);
}

/** Choisit le fichier (point d'entrée de test des boîtes de dialogue) et attend la correspondance. */
async function choisirFichier(page, chemin) {
  await page.js(`window.__e2eDialogues = { ouvrir: () => ${JSON.stringify(chemin)} }`);
  await page.cliquer('[data-import="choisir"], [data-import="nom-fichier"] ~ button');
  await page.attendre(`document.querySelector('[data-import="correspondance"]') || document.querySelector('[data-import="erreur"]')`, { delai: 10000 });
}

async function apercu(page) {
  await page.cliquer('[data-import="apercu"]');
  await page.attendre(`document.querySelector('[data-import="compteurs"]') || document.querySelector('[data-import="erreur"]')`, { delai: 10000 });
}

const compteur = async (page, cle) => Number(espaces(await page.texte(`[data-compteur="${cle}"] p:last-child`)).replace(/\s/g, ""));
const compteurs = async (page, cles) => Object.fromEntries(await Promise.all(cles.map(async (c) => [c, await compteur(page, c)])));

async function importer(page) {
  await page.cliquer('[data-import="importer"]');
  await page.attendre(`document.querySelector('[data-import="bilan"]') || document.querySelector('[data-import="erreur"]')`, { delai: 15000 });
}

/** Réimport depuis la fiche du catalogue : fichier, correspondance mémorisée, aperçu. */
async function reimporter(page, catalogue, chemin, partiel = false) {
  await page.aller(`/catalogues-fournisseurs/${catalogue}/import`);
  await page.attendre(`document.querySelector('[data-import="choisir"]')`);
  await choisirFichier(page, chemin);
  if (partiel) {
    await page.cliquer('[data-import="partiel"]');
    await pause(150);
  }
  await apercu(page);
}

export default async function (page, { verifier, capture, dossierDonnees }) {
  // 1. Nouveau catalogue pour la scierie (le nom reprend celui du fournisseur)
  await page.aller("/catalogues-fournisseurs");
  await page.attendre(`document.querySelector('[data-catalogues="nouveau"]')`);
  await page.cliquer('[data-catalogues="nouveau"]');
  await page.attendre(`document.querySelector('#catalogue-fournisseur')`);
  await page.choisir("#catalogue-fournisseur", "Scierie du Jura");
  await pause(200);
  verifier("nom proposé : celui du fournisseur", (await page.js(`document.querySelector('#catalogue-nom').value`)) === "Scierie du Jura");
  await page.cliquer('[data-catalogues="creer"]');
  await page.attendre(`/^\\/catalogues-fournisseurs\\/\\d+\\/import$/.test(location.pathname)`, { delai: 8000 }).then(
    () => verifier("catalogue créé, import proposé", true),
    async () => verifier("catalogue créé, import proposé", false, await page.js("location.pathname")),
  );
  const catalogue = Number((await page.js("location.pathname")).split("/")[2]);

  // 2. Fichier Excel enregistré en CSV : tout est détecté
  const premier = csv(dossierDonnees, "jura-2026.csv", [CHE, HET, SAP, BAD, MEL, DOUG]);
  await page.attendre(`document.querySelector('[data-import="choisir"]')`);
  await choisirFichier(page, premier);
  verifier("colonnes reconnues", (await page.js(`document.querySelector('[data-colonne-champ="reference"]').value`)).includes("Référence"));
  verifier("en-tête trouvé ligne 3", (await page.js(`document.querySelector('#import-entete').value`)) === "3");
  verifier("exemples en Windows-1252 relus", (await page.texte('[data-champ="designation"]')).includes("Chêne sec 27 mm"));
  await capture("correspondance");
  await apercu(page);
  let c = await compteurs(page, ["crees", "erreurs", "familles", "lignes"]);
  verifier("aperçu : 5 créés, 1 ligne en erreur, 3 familles", c.crees === 5 && c.erreurs === 1 && c.familles === 3 && c.lignes === 6, JSON.stringify(c));
  verifier("erreur de la ligne 7 : prix illisible", (await page.texte('[data-erreur-ligne="7"]'))?.includes("Prix illisible"));
  await capture("apercu");
  await importer(page);
  verifier("import terminé", (await page.texte('[data-import="resume"]'))?.startsWith("5 créé(s)"), await page.texte('[data-import="resume"]'));
  await page.cliquer('[data-import="voir"]');
  await page.attendre(`document.querySelector('[data-article-fournisseur="CHE-27-SEC"]')`, { delai: 8000 }).then(
    () => verifier("articles du catalogue listés", true),
    async () => verifier("articles du catalogue listés", false, await page.js("location.pathname")),
  );

  // 3. Remise du catalogue 10 %, Feuillus −30 % liés à « Bois massif » (×1,35)
  await page.cliquer('[data-onglet-fiche="familles"]');
  await page.attendre(`document.querySelector('[data-famille-catalogue="catalogue"]')`);
  await page.cliquer('[data-famille-catalogue="catalogue"]');
  await page.saisir("#reglage-remise", "10");
  await page.cliquer('[data-reglage="enregistrer"]');
  await pause(600);
  await page.cliquer('[data-famille-catalogue="BOIS/FEUIL"]');
  await pause(200);
  await page.saisir("#reglage-remise", "30");
  await page.choisir("#reglage-famille-liee", "Bois massif");
  await page.cliquer('[data-reglage="enregistrer"]');
  await page.attendre(`document.querySelector('[data-famille-catalogue="BOIS/FEUIL"] [data-colonne="famille-liee"]')?.textContent.includes('Bois massif')`).then(
    () => verifier("Feuillus liés à « Bois massif »", true),
    async () => verifier("Feuillus liés à « Bois massif »", false, await page.texte('[data-famille-catalogue="BOIS/FEUIL"]')),
  );
  verifier("remise héritée du catalogue sur « Résineux »", espaces(await page.texte('[data-famille-catalogue="BOIS/RES"] [data-colonne="remise"]')) === "10 %");
  await capture("familles");

  // 4. Prix : coût et prix de vente, recherche sans accent, fiche en lecture seule
  await page.cliquer('[data-onglet-fiche="articles"]');
  await page.attendre(`document.querySelector('[data-articles-catalogue="recherche"]')`);
  await page.saisir('[data-articles-catalogue="recherche"]', "chene");
  await page.attendre(`document.querySelectorAll('[data-article-fournisseur]').length === 1`, { delai: 5000 }).then(
    () => verifier("recherche « chene » : le chêne seul", true),
    async () => verifier("recherche « chene » : le chêne seul", false, String(await page.js(`document.querySelectorAll('[data-article-fournisseur]').length`))),
  );
  const cout = espaces(await page.texte('[data-article-fournisseur="CHE-27-SEC"] [data-colonne="cout"]'));
  const vente = espaces(await page.texte('[data-article-fournisseur="CHE-27-SEC"] [data-colonne="prix-vente"]'));
  verifier("chêne : coût 1 295,00 €, vente 1 748,25 €", cout === "1 295,00 €" && vente === "1 748,25 €", `${cout} / ${vente}`);
  await page.saisir('[data-articles-catalogue="recherche"]', "MEL-LAM");
  await page.attendre(`document.querySelector('[data-article-fournisseur="MEL-LAM-21"]')`, { delai: 5000 });
  verifier(
    "mélèze : remise du catalogue, prix public",
    espaces(await page.texte('[data-article-fournisseur="MEL-LAM-21"] [data-colonne="cout"]')) === "4,41 €" &&
      espaces(await page.texte('[data-article-fournisseur="MEL-LAM-21"] [data-colonne="prix-vente"]')) === "4,90 €",
  );
  await page.saisir('[data-articles-catalogue="recherche"]', "chene");
  await page.attendre(`document.querySelector('[data-article-fournisseur="CHE-27-SEC"] a')`, { delai: 5000 });
  await page.cliquer('[data-article-fournisseur="CHE-27-SEC"] a');
  await page.attendre(`document.querySelector('[data-prix="calcul"]')`, { delai: 8000 });
  verifier("fiche : calcul expliqué", (await page.texte('[data-prix="calcul"]')).includes("coût × 1,35"), await page.texte('[data-prix="calcul"]'));
  verifier("fiche : remise de la famille « Feuillus »", (await page.texte('[data-prix="remise"]')).includes("Feuillus"));
  await capture("article");
  const page1 = (await invoquer(page, "chercher_articles_fournisseur", { id: catalogue, recherche: { texte: "CHE-27", taille: 10 } })).ok;
  const refus = await invoquer(page, "lire_article", { id: page1?.articles[0]?.id ?? 0 });
  verifier("article fournisseur en lecture seule", refus.erreur?.message?.includes("lecture seule"), JSON.stringify(refus));

  // 5. Réimports : prix changé, douglas absent (archivé), châtaignier nouveau ; puis retour ; puis partiel
  await reimporter(page, catalogue, csv(dossierDonnees, "jura-2026-2.csv", [CHE.replace("1 850,00", "1 900,00"), HET, SAP, MEL, CHA]));
  c = await compteurs(page, ["crees", "modifies", "inchanges", "archives"]);
  verifier("réimport : 1 créé, 1 modifié, 3 inchangés, 1 archivé", c.crees === 1 && c.modifies === 1 && c.inchanges === 3 && c.archives === 1, JSON.stringify(c));
  await importer(page);
  await reimporter(page, catalogue, premier);
  c = await compteurs(page, ["reactives", "archives"]);
  verifier("le douglas revient : réactivé ; le châtaignier archivé", c.reactives === 1 && c.archives === 1, JSON.stringify(c));
  await importer(page);
  await reimporter(page, catalogue, csv(dossierDonnees, "jura-partiel.csv", [CHE.replace("1 850,00", "1 950,00")]), true);
  c = await compteurs(page, ["modifies", "archives"]);
  verifier("fichier partiel : rien d'archivé", c.modifies === 1 && c.archives === 0, JSON.stringify(c));
  verifier("pas d'alerte d'archivage", !(await page.js(`!!document.querySelector('[data-import="alerte-archivage"]')`)));
  await importer(page);
  await page.aller(`/catalogues-fournisseurs/${catalogue}`);
  await page.attendre(`document.querySelector('[data-onglet-fiche="imports"]')`);
  await page.cliquer('[data-onglet-fiche="imports"]');
  await page.attendre(`document.querySelectorAll('[data-catalogue-fiche="imports"] tbody tr').length === 4`, { delai: 5000 }).then(
    () => verifier("historique : 4 imports", true),
    async () => verifier("historique : 4 imports", false, String(await page.js(`document.querySelectorAll('[data-catalogue-fiche="imports"] tbody tr').length`))),
  );

  // 6. Classeur FAB-DIS : reconnu et prérempli ; prix pour 100 ramené à l'unité ; article arrêté
  await page.aller("/catalogues-fournisseurs");
  await page.attendre(`document.querySelector('[data-catalogues="nouveau"]')`);
  await page.cliquer('[data-catalogues="nouveau"]');
  await page.attendre(`document.querySelector('#catalogue-fournisseur')`);
  await page.choisir("#catalogue-fournisseur", "Scierie du Jura");
  await page.saisir("#catalogue-nom", "Quincaillerie FAB-DIS");
  await page.cliquer('[data-catalogues="creer"]');
  await page.attendre(`/^\\/catalogues-fournisseurs\\/\\d+\\/import$/.test(location.pathname)`, { delai: 8000 });
  const quincaillerie = Number((await page.js("location.pathname")).split("/")[2]);
  await page.attendre(`document.querySelector('[data-import="choisir"]')`);
  await choisirFichier(page, FABDIS);
  verifier("FAB-DIS 2.3 reconnu", (await page.texte('[data-import="fabdis"]'))?.includes("FAB-DIS 2.3"));
  verifier("désignation : LIBELLE80", (await page.js(`document.querySelector('[data-colonne-champ="designation"]').value`)).includes("LIBELLE80"));
  await apercu(page);
  c = await compteurs(page, ["crees", "arretes"]);
  verifier("FAB-DIS : 1 créé, 1 arrêté", c.crees === 1 && c.arretes === 1, JSON.stringify(c));
  await importer(page);
  await page.aller(`/catalogues-fournisseurs/${quincaillerie}`);
  await page.attendre(`document.querySelector('[data-article-fournisseur="12345"]')`, { delai: 8000 });
  verifier("prix pour 100 ramené à l'unité : 12,50 €", espaces(await page.texte('[data-article-fournisseur="12345"] [data-colonne="prix-public"]')) === "12,50 €");

  // 7. La Bibliothèque parcourt les catalogues ; « Mes articles » n'a rien du fournisseur
  await page.aller("/bibliotheque");
  await page.attendre(`document.querySelector('[data-bibliotheque="catalogue"]')`, { delai: 8000 });
  await page.choisir('[data-bibliotheque="catalogue"]', "Scierie du Jura");
  await page.attendre(`document.querySelector('[data-article-fournisseur="CHE-27-SEC"]')`, { delai: 8000 }).then(
    () => verifier("Bibliothèque : catalogue fournisseur parcouru", true),
    async () => verifier("Bibliothèque : catalogue fournisseur parcouru", false, await page.js("location.search")),
  );
  await page.choisir('[data-bibliotheque="catalogue"]', "Mes articles");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length > 5`, { delai: 8000 });
  verifier("« Mes articles » sans les articles du fournisseur", !(await page.texte("app-liste tbody")).includes("CHE-27-SEC"));
  await capture("bibliotheque");

  // 8. Une copie de la base est faite avant chaque import
  await page.aller("/sauvegarde");
  await page.attendre(`document.querySelector('app-liste tbody tr')`, { delai: 8000 });
  verifier("copie « Avant import » listée", (await page.texte("app-liste tbody")).includes("Avant import"));
}
