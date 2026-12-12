// Articles fournisseurs sur les devis et dans les ouvrages (étape C5b), avec le catalogue
// « Scierie du Jura » du scénario 56 (chêne à 1 950 € : −30 % → coût 1 365 €, × 1,35 de
// « Bois massif » → 1 842,75 €) : ouvrage avec un composant fournisseur, remise client sur la
// famille liée, ligne de devis prise dans le groupe du catalogue, fiche « Utilisé dans » et
// simulateur, réimports (prix figé sur le devis, ouvrage qui suit, ouvrage prévenu de
// l'archivage), catalogue désactivé. Après 74/75 : les numéros vérifiés par 60–74 ne bougent pas.
import { writeFileSync } from "node:fs";
import { join } from "node:path";

import { pause } from "../cdp.mjs";

const ENTETE = "Référence;Désignation;Prix public HT;Unité;Famille;Libellé famille;Sous-famille;Libellé sous-famille;TVA";
const CHE = "CHE-27-SEC;Chêne sec 27 mm;1 950,00;M3;BOIS;Bois massif;FEUIL;Feuillus;20";
const HET = "HET-27;Hêtre étuvé 27 mm;1 420,00;M3;BOIS;Bois massif;FEUIL;Feuillus;20";
const SAP = "SAP-RAB;Sapin raboté 27 × 200;6,20;ML;BOIS;Bois massif;RES;Résineux;20";
const MEL = "MEL-LAM-21;Lame mélèze 21 mm;4,90;M2;BOIS;Bois massif;RES;Résineux;20";
const DOUG = "DOUG-45;Douglas 45 × 70;3,15;ML;BOIS;Bois massif;RES;Résineux;20";

const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;
const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();
const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);

function csv(dossier, nom, lignes) {
  const chemin = join(dossier, nom);
  writeFileSync(chemin, Buffer.from(["Tarif Scierie du Jura 2026", "", ENTETE, ...lignes].join("\r\n") + "\r\n", "latin1"));
  return chemin;
}

/** Réimport depuis le catalogue : fichier, correspondance mémorisée, aperçu. */
async function reimporter(page, catalogue, chemin, partiel = false) {
  await page.aller(`/catalogues-fournisseurs/${catalogue}/import`);
  await page.attendre(`document.querySelector('[data-import="choisir"]')`);
  await page.js(`window.__e2eDialogues = { ouvrir: () => ${JSON.stringify(chemin)} }`);
  await page.cliquer('[data-import="choisir"]');
  await page.attendre(`document.querySelector('[data-import="correspondance"]') || document.querySelector('[data-import="erreur"]')`, { delai: 10000 });
  if (partiel) {
    await page.cliquer('[data-import="partiel"]');
    await pause(150);
  }
  await page.cliquer('[data-import="apercu"]');
  await page.attendre(`document.querySelector('[data-import="compteurs"]') || document.querySelector('[data-import="erreur"]')`, { delai: 10000 });
}

async function importer(page) {
  await page.cliquer('[data-import="importer"]');
  await page.attendre(`document.querySelector('[data-import="bilan"]') || document.querySelector('[data-import="erreur"]')`, { delai: 15000 });
}

async function menuLigne(page, texte, action) {
  await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find(tr => tr.textContent.includes(${JSON.stringify(texte)}))
    .querySelector('button[aria-label^="Actions pour"]').click()`);
  await page.attendre(`document.querySelector('[data-action="${action}"]')`);
  await page.cliquer(`[data-action="${action}"]`);
}

/** Saisie dans un champ sans le quitter (la liste de suggestions reste ouverte). */
async function taper(page, selecteur, texte) {
  await page.js(`(() => { const el = document.querySelector(${JSON.stringify(selecteur)}); el.focus();
    el.value = ${JSON.stringify(texte)}; el.dispatchEvent(new Event('input', { bubbles: true })); })()`);
}

const appuyer = (page, selecteur) =>
  page.js(`document.querySelector(${JSON.stringify(selecteur)}).dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))`);

async function enregistrer(page) {
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await pause(1300);
  return { chemin: await page.js("location.pathname"), erreurs: await page.textes(".champ-erreur, [role=alert]") };
}

async function choisirClient(page, nom) {
  await page.attendre(`document.querySelector('[data-choix-client]')`, { delai: 8000 });
  await taper(page, "[data-choix-client]", nom);
  await page.attendre(`document.querySelector('[data-option-client="${nom}"]')`);
  await appuyer(page, `[data-option-client="${nom}"]`);
  await page.attendre(`document.querySelector('#adresseFacturationId')`);
  await pause(300);
}

/** Ordre des options de la liste ouverte : p (« Mes articles ») ou f (catalogue fournisseur). */
const ordreDesOptions = (page, liste) =>
  page.js(`[...document.querySelectorAll('${liste} [role=option]')].map(li => li.hasAttribute('data-option-article') ? 'p' : 'f').join('')`);

const prixDeLaLigne = (page, i) =>
  page.js(`document.querySelector('${cellule(i, "prixUnitaire")}').value + ' / ' + document.querySelector('${cellule(i, "remise")}').value`);

/** Onglet Composition d'un ouvrage. */
async function composition(page, ouvrage) {
  await page.aller(`/bibliotheque/${ouvrage}`);
  await page.attendre(`document.querySelector('[data-onglet-fiche="composition"]')`, { delai: 8000 });
  await page.cliquer('[data-onglet-fiche="composition"]');
  await page.attendre(`document.querySelector('[data-composant-code="CHE-27-SEC"]')`, { delai: 5000 });
}

export default async function (page, { verifier, capture, dossierDonnees }) {
  const catalogues = (await invoquer(page, "lister_catalogues_fournisseurs")).ok ?? [];
  const catalogue = catalogues.find((c) => c.nom === "Scierie du Jura")?.id;
  const trouves = async (texte) => (await invoquer(page, "chercher_articles_lignes", { texte })).ok ?? [];
  const che = (await trouves("CHE-27-SEC"))[0];
  verifier("chêne du catalogue : 1 842,75 €", catalogue && che?.code === "CHE-27-SEC" && che.prixVente === 18_427_500, JSON.stringify(che));

  // 1. Ouvrage « Escalier chêne posé » : ½ m³ de chêne de la scierie, 6 h de pose
  await page.aller("/bibliotheque/nouveau");
  await page.attendre(`document.querySelector('#designation')`);
  await page.choisir("#nature", "Ouvrage");
  await pause(200);
  await page.saisir("#code", "ESC-CHENE");
  await page.saisir("#designation", "Escalier chêne posé");
  await page.choisir("#uniteId", "u — ");
  await page.choisir("#tauxTvaId", "TVA 20 %");
  await page.cliquer('[data-composition="ajouter"]');
  await pause(200);
  await taper(page, '[data-choix-article="comp-0"]', "chene");
  await page.attendre(`document.querySelector('[data-option-article-fournisseur="CHE-27-SEC"]')`, { delai: 5000 }).then(
    () => verifier("composition : le chêne de la scierie proposé", true),
    async (e) => verifier("composition : le chêne de la scierie proposé", false, e.message),
  );
  const ordreComposition = await ordreDesOptions(page, '[role=listbox]');
  verifier("composition : « Mes articles » d'abord, puis la scierie", /^p+f+$/.test(ordreComposition), ordreComposition);
  verifier("composition : groupe « Scierie du Jura »", espaces(await page.texte('[data-groupe-catalogue]')) === "Scierie du Jura");
  await appuyer(page, '[data-option-article-fournisseur="CHE-27-SEC"]');
  await pause(200);
  await page.saisir("#comp-qte-0", "0,5");
  await page.cliquer('[data-composition="ajouter"]');
  await pause(200);
  await taper(page, '[data-choix-article="comp-1"]', "MO-POSE");
  await page.attendre(`document.querySelector('[data-option-article="MO-POSE"]')`);
  await appuyer(page, '[data-option-article="MO-POSE"]');
  await pause(200);
  await page.saisir("#comp-qte-1", "6");
  await page.attendre(`document.querySelector('[data-composant="0"] td:nth-child(6)')?.textContent.replace(/\\s+/g, ' ').trim() === '921,375 €'`, { delai: 5000 }).then(
    () => verifier("composition : prix du chêne en direct (921,375 €)", true),
    async () => verifier("composition : prix du chêne en direct (921,375 €)", false, await page.texte('[data-composant="0"]')),
  );
  verifier("composition : unité du chêne (m³)", espaces(await page.texte('[data-composant="0"] td:nth-child(3)')) === "m³");
  await capture("composition");
  let r = await enregistrer(page);
  verifier("ouvrage enregistré", /^\/bibliotheque\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  const ouvrage = Number(r.chemin.split("/")[2]);
  await composition(page, ouvrage);
  verifier("fiche : badge du catalogue", espaces(await page.texte('[data-composant-code="CHE-27-SEC"] [data-badge-catalogue]')) === "Scierie du Jura");
  const lien = await page.js(`document.querySelector('[data-composant-code="CHE-27-SEC"] a[data-composant-fournisseur]')?.getAttribute('href')`);
  verifier("fiche : lien vers l'article du catalogue", lien === `/catalogues-fournisseurs/${catalogue}/articles/${che?.id}`, lien);

  // 2. Le Club de voile a 10 % sur « Bois massif » : la remise vaut pour le chêne lié
  await page.aller("/clients");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length >= 5`, { delai: 8000 });
  await menuLigne(page, "Club de voile du Lac", "modifier");
  await page.attendre(`document.querySelector('#raisonSociale')?.value === 'Club de voile du Lac'`);
  const remises = await page.js(`document.querySelectorAll('[id^="rem-famille-"]').length`);
  await page.cliquer('[data-remises="ajouter"]');
  await pause(200);
  await page.choisir(`#rem-famille-${remises}`, "Bois massif");
  await page.saisir(`#rem-valeur-${remises}`, "10");
  r = await enregistrer(page);
  verifier("remise « Bois massif » du club enregistrée", /^\/clients\/\d+$/.test(r.chemin), r.erreurs.join(" | "));

  // 3. Devis : « chene » dans la cellule Code → groupe de la scierie → prix remisé, TVA 20 %
  await page.aller("/devis/nouveau");
  await page.attendre(`document.querySelector('[data-formulaire="document"]')`, { delai: 8000 });
  await choisirClient(page, "Club de voile du Lac");
  await page.saisir("#objet", "Escalier en chêne");
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(0, "code"))})`);
  await taper(page, cellule(0, "code"), "chene");
  await page.attendre(`document.querySelector('[data-option-article-fournisseur="CHE-27-SEC"]')`, { delai: 5000 }).then(
    () => verifier("devis : le chêne de la scierie proposé dès 3 lettres", true),
    async (e) => verifier("devis : le chêne de la scierie proposé dès 3 lettres", false, e.message),
  );
  const ordre = await ordreDesOptions(page, '[data-grille="articles"]');
  verifier("devis : « Mes articles » d'abord, puis la scierie", /^p+f+$/.test(ordre), ordre);
  verifier("devis : groupe « Scierie du Jura »", (await page.js(`document.querySelector('[data-option-article-fournisseur="CHE-27-SEC"]').dataset.catalogue`)) === "Scierie du Jura");
  const option = espaces(await page.texte('[data-option-article-fournisseur="CHE-27-SEC"]'));
  verifier("devis : prix dans la liste", option.includes("1 842,75 €") && option.includes("m³"), option);
  await capture("devis-recherche");
  await appuyer(page, '[data-option-article-fournisseur="CHE-27-SEC"]');
  await page.attendre(`document.querySelector('${cellule(0, "remise")}')?.value === '10'`, { delai: 5000 }).catch(() => undefined);
  let prix = await prixDeLaLigne(page, 0);
  verifier("devis : chêne à 1 842,75 € remisé de 10 % (famille liée)", prix === "1842,75 / 10", prix);
  const tva = await page.js(`document.querySelector('${cellule(0, "tauxTva")}').selectedOptions[0]?.textContent.trim()`);
  verifier("devis : TVA 20 % de « Bois massif »", tva === "TVA 20 %", tva);
  verifier("devis : total HT 1 658,48 €", espaces(await page.texte('[data-total="ht"]')) === "1 658,48 €", await page.texte('[data-total="ht"]'));
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(1, "code"))})`);
  await taper(page, cellule(1, "code"), "ESC-CHENE");
  await page.attendre(`document.querySelector('[data-option-article="ESC-CHENE"]')`);
  await appuyer(page, '[data-option-article="ESC-CHENE"]');
  await pause(900);
  await capture("devis");
  r = await enregistrer(page);
  verifier("devis enregistré", /^\/devis\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  const devis = Number(r.chemin.split("/")[2]);

  // 4. Fiche de l'article fournisseur : « Utilisé dans » et prix pour le club
  await page.aller(`/catalogues-fournisseurs/${catalogue}/articles/${che?.id}`);
  await page.attendre(`document.querySelector('[data-article-fiche="utilise"] [data-ouvrage="ESC-CHENE"]')`, { delai: 8000 }).then(
    () => verifier("fiche du chêne : utilisé dans l'escalier", true),
    async (e) => verifier("fiche du chêne : utilisé dans l'escalier", false, await page.texte('[data-article-fiche="utilise"]')),
  );
  await page.attendre(`[...(document.querySelector('#simu-client')?.options ?? [])].some(o => o.textContent.includes('Club de voile du Lac'))`, { delai: 8000 });
  await page.choisir("#simu-client", "Club de voile du Lac");
  await page.attendre(`document.querySelector('[data-simulateur="net"]')?.textContent.replace(/\\s+/g, ' ').trim() === '1 658,475 €'`, { delai: 5000 }).then(
    () => verifier("simulateur : 1 658,475 € pour le club", true),
    async () => verifier("simulateur : 1 658,475 € pour le club", false, await page.texte('[data-simulateur="net"]')),
  );
  await capture("article-utilise");

  // 5. Nouveau tarif (chêne à 2 000 € → 1 890 €) : le devis garde son prix, une nouvelle ligne
  //    prend le nouveau, l'ouvrage suit ; « SAP-RAB » : le sapin de « Mes articles » d'abord
  await reimporter(page, catalogue, csv(dossierDonnees, "jura-2027.csv", [CHE.replace("1 950,00", "2 000,00")]), true);
  verifier("tarif partiel : pas d'alerte sur les ouvrages", !(await page.js(`!!document.querySelector('[data-import="alerte-ouvrages"]')`)));
  await importer(page);
  await page.aller(`/devis/${devis}/modifier`);
  await page.attendre(`document.querySelector('${cellule(0, "prixUnitaire")}')?.value`, { delai: 8000 });
  prix = await prixDeLaLigne(page, 0);
  verifier("devis enregistré : prix figé (1 842,75 €)", prix === "1842,75 / 10", prix);
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(2, "code"))})`);
  await taper(page, cellule(2, "code"), "SAP-RAB");
  await page.attendre(`document.querySelector('[data-option-article-fournisseur="SAP-RAB"]')`, { delai: 5000 }).catch(() => undefined);
  const sapins = await page.textes('[data-grille="articles"] [role=option] span:first-child');
  verifier("« SAP-RAB » : SAP-RAB-27 de « Mes articles », puis SAP-RAB de la scierie", sapins.join(",") === "SAP-RAB-27,SAP-RAB", sapins.join(","));
  await taper(page, cellule(2, "code"), "CHE-27-SEC");
  await page.attendre(`document.querySelector('[data-option-article-fournisseur="CHE-27-SEC"]')`, { delai: 5000 });
  await appuyer(page, '[data-option-article-fournisseur="CHE-27-SEC"]');
  await page.attendre(`document.querySelector('${cellule(2, "remise")}')?.value === '10'`, { delai: 5000 }).catch(() => undefined);
  prix = await prixDeLaLigne(page, 2);
  verifier("nouvelle ligne : nouveau prix (1 890 €)", prix === "1890 / 10", prix);
  r = await enregistrer(page);
  verifier("devis modifié", /^\/devis\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  await composition(page, ouvrage);
  const ligneChene = espaces(await page.texte('[data-composant-code="CHE-27-SEC"] td:last-child'));
  verifier("l'ouvrage suit le tarif (945,00 € pour ½ m³)", ligneChene === "945,00 €", ligneChene);

  // 6. Tarif sans le chêne : l'aperçu prévient pour l'escalier ; le devis reste lisible
  await reimporter(page, catalogue, csv(dossierDonnees, "jura-2027-sans-chene.csv", [HET, SAP, MEL, DOUG]));
  const alerte = espaces(await page.texte('[data-import="alerte-ouvrages"] [data-ouvrage-touche="ESC-CHENE"]'));
  verifier("aperçu : l'escalier perd son chêne", alerte.includes("Escalier chêne posé") && alerte.includes("CHE-27-SEC"), alerte);
  await capture("alerte-ouvrages");
  await importer(page);
  verifier("bilan : l'escalier cité", (await page.texte('[data-import="bilan-ouvrages"]'))?.includes("Escalier chêne posé"));
  await page.aller(`/devis/${devis}`);
  await page.attendre(`document.querySelector('[data-document="lignes"]')`, { delai: 8000 });
  const lignes = espaces(await page.texte('[data-document="lignes"]'));
  verifier("devis toujours lisible avec le chêne archivé", lignes.includes("CHE-27-SEC") && lignes.includes("Chêne sec 27 mm"), lignes);
  await composition(page, ouvrage);
  verifier("escalier : chêne marqué archivé", (await page.texte('[data-composant-code="CHE-27-SEC"]')).includes("Archivé"));
  verifier("recherche : le chêne archivé n'est plus proposé", !(await trouves("chene")).some((a) => a.code === "CHE-27-SEC"));

  // 7. Catalogue désactivé : ses articles ne sont plus proposés
  await page.aller(`/catalogues-fournisseurs/${catalogue}`);
  await page.attendre(`document.querySelector('[data-onglet-fiche="informations"]')`, { delai: 8000 });
  await page.cliquer('[data-onglet-fiche="informations"]');
  await page.attendre(`document.querySelector('input[name="actif"]')`);
  if (await page.js(`document.querySelector('input[name="actif"]').checked`)) await page.cliquer('input[name="actif"]');
  await page.cliquerTexte('form button[type="submit"]', "Enregistrer");
  await page.attendre(`document.querySelector('h1')?.textContent.includes('Inactif')`, { delai: 5000 }).then(
    () => verifier("catalogue désactivé", true),
    async () => verifier("catalogue désactivé", false, await page.texte("h1")),
  );
  await page.aller(`/devis/${devis}/modifier`);
  await page.attendre(`document.querySelector('${cellule(0, "prixUnitaire")}')?.value`, { delai: 8000 });
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(3, "code"))})`);
  await taper(page, cellule(3, "code"), "SAP-RAB");
  await page.attendre(`document.querySelector('[data-option-article="SAP-RAB-27"]')`);
  await pause(1200);
  verifier("catalogue désactivé : plus de groupe fournisseur", !(await page.js(`!!document.querySelector('[data-option-article-fournisseur]')`)));
  verifier("recherche : rien du catalogue désactivé", (await trouves("HET-27")).length === 0);
}
