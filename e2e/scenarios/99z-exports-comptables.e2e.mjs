// Comptabilité, étape 10F (docs/comptabilite.md) : exports pour le comptable, imports d'écritures.
// - import d'un tableau CSV (journal choisi) ;
// - FEC : définitif refusé tant que tout n'est pas validé, provisoire écrit (en-tête, tabulations) ;
// - EBP Pivot écrit, puis « nouvelles écritures seulement » : plus rien ;
// - historique ; un import pas encore validé s'annule.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { pause } from "../cdp.mjs";

const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);
const iso = (d = new Date()) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
const fr = (d) => d.split("-").reverse().join("/");

export default async function (page, { verifier, capture, dossierDonnees }) {
  // Joué seul, le scénario part d'une entreprise sans fiche.
  const societe = (await invoquer(page, "lire_societe")).ok;
  if (societe && !(societe.raisonSociale?.trim() && societe.siret && societe.tvaIntracom && societe.adresseLigne1)) {
    await invoquer(page, "enregistrer_societe", {
      societe: {
        ...societe,
        raisonSociale: societe.raisonSociale?.trim() || "Atelier des Comptes",
        adresseLigne1: societe.adresseLigne1 || "1 rue du Bois",
        codePostal: societe.codePostal || "69001",
        ville: societe.ville || "Lyon",
        siret: societe.siret || "73282932000074",
        tvaIntracom: societe.tvaIntracom || "FR44732829320",
      },
    });
  }
  const siren = ((await invoquer(page, "lire_societe")).ok?.siret ?? "").slice(0, 9);
  const jour = iso();

  // --- Import d'un tableau CSV ------------------------------------------------------------------
  const csv = join(dossierDonnees, "salaires-e2e.csv");
  writeFileSync(csv, `Journal;Date;Pièce;Compte;Libellé;Débit;Crédit\nSAL;${fr(jour)};PAIE-E2E;641;Salaires du mois;2 000,00;\nSAL;${fr(jour)};PAIE-E2E;421;Salaires du mois;;2 000,00\n`);
  await page.aller("/exports-comptables?vue=importer", { strict: false });
  await page.attendre(`document.querySelector('[data-action="choisir-import"]')`, { delai: 8000 });
  await page.js(`window.__e2eDialogues = { ouvrir: () => ${JSON.stringify(csv)} }`);
  await page.cliquer('[data-action="choisir-import"]');
  await page.attendre(`document.querySelector('[data-journal-import="SAL"]')`, { delai: 8000 }).then(
    () => verifier("analyse : le journal SAL à faire correspondre", true),
    async (e) => verifier("analyse : le journal SAL à faire correspondre", false, (await page.texte('[data-echanges="analyse"]')) ?? (await page.texte('[data-echanges="erreur"]')) ?? e.message),
  );
  verifier("journal inconnu : OD proposé", (await page.js(`document.querySelector('[data-journal-import="SAL"]').selectedOptions[0]?.textContent.trim().startsWith('OD')`)) === true);
  await capture("import");
  await page.cliquer('[data-action="importer-compta"]');
  await page.attendre(`document.querySelector('[data-echanges="bilan-import"]')`, { delai: 8000 }).then(
    () => verifier("tableau CSV importé", true),
    async (e) => verifier("tableau CSV importé", false, (await page.texte('[data-echanges="erreur"]')) ?? e.message),
  );
  verifier("une écriture de deux lignes", (await page.texte('[data-echanges="bilan-import"]')).startsWith("1 écriture importée (2 lignes)"), await page.texte('[data-echanges="bilan-import"]'));
  await page.cliquer('[data-action="choisir-import"]');
  await page.attendre(`document.querySelector('[data-echanges="erreur-import"]')?.textContent.includes('déjà importé')`, { delai: 8000 }).then(
    () => verifier("le même fichier : déjà importé", true),
    (e) => verifier("le même fichier : déjà importé", false, e.message),
  );

  // Tout validé jusqu'à aujourd'hui (sans verrouiller).
  const v = await invoquer(page, "valider_ecritures", { jusquAu: jour, verrouiller: false });
  verifier("écritures validées jusqu'à aujourd'hui", !!v.ok, JSON.stringify(v.erreur));
  // Une écriture datée de demain : pas encore validée.
  const demain = iso(new Date(Date.now() + 24 * 3600 * 1000));
  const od = await invoquer(page, "creer_ecritures", {
    ecritures: [{ journal: "OD", date: demain, pieceRef: "DEMAIN-E2E", libelle: "Écriture de demain", lignes: [
      { compte: "6251", clientId: null, fournisseurId: null, libelle: "", debit: 1_000, credit: 0, echeance: null },
      { compte: "421", clientId: null, fournisseurId: null, libelle: "", debit: 0, credit: 1_000, echeance: null },
    ] }],
  });
  verifier("une écriture de demain, pas validée", !!od.ok, JSON.stringify(od.erreur));

  // --- FEC -----------------------------------------------------------------------------------------
  await page.aller("/exports-comptables", { strict: false });
  await page.attendre(`document.querySelector('[data-echanges="apercu"]') || document.querySelector('[data-echanges="erreur"]')`, { delai: 15000 });
  const fecDefinitif = await page.texte('[data-echanges="apercu"]');
  verifier("FEC de l'exercice : nommé d'après le SIREN", (fecDefinitif ?? "").includes(`${siren}FEC`), fecDefinitif ?? "");
  // L'exercice compte une écriture de demain, pas encore validée.
  const bloque = await page.js(`!!document.querySelector('[data-echanges="erreur-export"]') && document.querySelector('[data-action="exporter-compta"]').disabled`);
  verifier("FEC définitif refusé tant que tout n'est pas validé", bloque);
  await page.choisir('[data-champ="format"]', "FEC provisoire");
  await page.attendre(`document.querySelector('[data-echanges="apercu"]')?.textContent.includes('_provisoire.txt')`, { delai: 8000 });
  await page.js(`window.__e2eDialogues = { enregistrer: (nom) => ${JSON.stringify(dossierDonnees + "\\")} + nom }`);
  await page.cliquer('[data-action="exporter-compta"]');
  await page.attendre(`document.querySelector('[data-echanges="bilan-export"]')`, { delai: 15000 }).then(
    () => verifier("FEC provisoire écrit", true),
    async (e) => verifier("FEC provisoire écrit", false, (await page.texte('[data-echanges="erreur"]')) ?? e.message),
  );
  const nomFec = (await page.texte('[data-echanges="apercu"]')).match(/\d{9}FEC\d{8}_provisoire\.txt/)?.[0];
  const fec = readFileSync(join(dossierDonnees, nomFec ?? "absent")).toString("latin1").split("\r\n").filter(Boolean);
  verifier("FEC : en-tête des 18 colonnes", fec[0].startsWith("JournalCode\tJournalLib\tEcritureNum") && fec[0].split("\t").length === 18, fec[0]);
  verifier("FEC : 18 zones par ligne, la paie importée", fec.slice(1).every((l) => l.split("\t").length === 18) && fec.some((l) => l.includes("PAIE-E2E")));
  await capture("export");

  // --- EBP Pivot, puis « nouvelles écritures seulement » --------------------------------------------
  await page.choisir('[data-champ="format"]', "EBP");
  await page.attendre(`document.querySelector('[data-champ="du"]')`, { delai: 8000 });
  await page.saisir('[data-champ="du"]', jour);
  await page.saisir('[data-champ="au"]', jour);
  await page.attendre(`Number(document.querySelector('[data-apercu-export="ecritures"]')?.textContent) > 0`, { delai: 8000 }).then(
    () => verifier("EBP : les écritures validées du jour", true),
    async (e) => verifier("EBP : les écritures validées du jour", false, (await page.texte('[data-echanges="apercu"]')) ?? e.message),
  );
  await page.cliquer('[data-action="exporter-compta"]');
  await page.attendre(`document.querySelector('[data-echanges="bilan-export"]')`, { delai: 15000 });
  const nomEbp = (await page.texte('[data-echanges="bilan-export"]')).match(/Export EBP Pivot [\d-]+\.txt/)?.[0];
  const ebp = readFileSync(join(dossierDonnees, nomEbp ?? "absent"), "latin1");
  verifier("EBP Pivot : en-tête et lignes", ebp.startsWith("###EBPPivotV1\r\n") && ebp.includes(",EUR\r\n"), ebp.slice(0, 80));
  await page.cliquer('[data-champ="nouvelles"]');
  await page.attendre(`document.querySelector('[data-apercu-export="ecritures"]')?.textContent.trim() === '0'`, { delai: 8000 }).then(
    () => verifier("nouvelles seulement : rien de plus à exporter", true),
    async (e) => verifier("nouvelles seulement : rien de plus à exporter", false, (await page.texte('[data-echanges="apercu"]')) ?? e.message),
  );

  // --- Un import pas encore validé s'annule ----------------------------------------------------------
  const csv2 = join(dossierDonnees, "frais-e2e.csv");
  writeFileSync(csv2, `Journal;Date;Pièce;Compte;Libellé;Débit;Crédit\nOD;${fr(jour)};FR-E2E;6251;Déplacement;45,00;\nOD;${fr(jour)};FR-E2E;421;Déplacement;;45,00\n`);
  await page.cliquer('[data-onglet-fiche="importer"]');
  await page.js(`window.__e2eDialogues = { ouvrir: () => ${JSON.stringify(csv2)} }`);
  await page.cliquer('[data-action="choisir-import"]');
  await page.attendre(`document.querySelector('[data-action="importer-compta"]')`, { delai: 8000 });
  await page.cliquer('[data-action="importer-compta"]');
  await page.attendre(`document.querySelector('[data-echanges="bilan-import"]')`, { delai: 8000 });
  await page.cliquer('[data-onglet-fiche="historique"]');
  await page.attendre(`document.querySelectorAll('[data-echanges="historique"] tr[data-echange]').length >= 4`, { delai: 8000 }).then(
    () => verifier("historique : imports et exports", true),
    async (e) => verifier("historique : imports et exports", false, (await page.texte('[data-echanges="historique"]')) ?? e.message),
  );
  verifier("l'import validé ne s'annule plus, le nouveau si", (await page.js(`document.querySelectorAll('[data-action="annuler-import"]').length`)) === 1);
  await capture("historique");
  await page.cliquer('[data-action="annuler-import"]');
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await page.attendre(`!document.querySelector('[data-action="annuler-import"]') && document.querySelector('[data-echanges="historique"]')?.textContent.includes('Annulé')`, { delai: 8000 }).then(
    () => verifier("import annulé", true),
    (e) => verifier("import annulé", false, e.message),
  );
  await pause(200);
  await page.js(`window.__e2eDialogues = undefined`);
}
