// Comptabilité, étape 10E (docs/comptabilite.md) : relevés bancaires et rapprochement.
// - « Importer un relevé… » (CAMT.053) : le virement d'une facture réglée se pointe de lui-même ;
// - des frais : « Écriture… » au compte 627, pointée ;
// - le virement d'une facture pas encore réglée : « Encaissement… » prérempli, enregistré, pointé
//   au retour ;
// - état de rapprochement sans écart ; relevés ; dépointer et pointer à la main ;
// - le même fichier refusé ; un relevé CSV avec ses colonnes.
import { writeFileSync } from "node:fs";
import { join } from "node:path";

import { pause } from "../cdp.mjs";

const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);
const iso = (d = new Date()) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
const IBAN = "FR1420041010050500013M02606";

/** Un relevé CAMT.053 : (montant en centimes, libellé, identifiant), tous datés du jour. */
function camt(operations) {
  const euros = (c) => `${Math.trunc(Math.abs(c) / 100)}.${String(Math.abs(c) % 100).padStart(2, "0")}`;
  const sens = (c) => (c < 0 ? "DBIT" : "CRDT");
  const cloture = operations.reduce((t, o) => t + o[0], 0);
  const jour = iso();
  const ntry = operations
    .map(([m, libelle, id]) => `<Ntry><Amt Ccy="EUR">${euros(m)}</Amt><CdtDbtInd>${sens(m)}</CdtDbtInd><Sts>BOOK</Sts><BookgDt><Dt>${jour}</Dt></BookgDt><AcctSvcrRef>${id}</AcctSvcrRef><AddtlNtryInf>${libelle}</AddtlNtryInf></Ntry>`)
    .join("");
  return `<?xml version="1.0" encoding="UTF-8"?><Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.02"><BkToCstmrStmt><GrpHdr><MsgId>E2E</MsgId></GrpHdr>
<Stmt><Id>E2E-1</Id><Acct><Id><IBAN>${IBAN}</IBAN></Id></Acct>
<Bal><Tp><CdOrPrtry><Cd>OPBD</Cd></CdOrPrtry></Tp><Amt Ccy="EUR">0.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>${jour}</Dt></Dt></Bal>
<Bal><Tp><CdOrPrtry><Cd>CLBD</Cd></CdOrPrtry></Tp><Amt Ccy="EUR">${euros(cloture)}</Amt><CdtDbtInd>${sens(cloture)}</CdtDbtInd><Dt><Dt>${jour}</Dt></Dt></Bal>${ntry}</Stmt></BkToCstmrStmt></Document>`;
}

/** Facture de pose émise : (HT en 1/10 000 €). */
async function facture(page, clientId, prix, t20) {
  const saisie = (await invoquer(page, "preparer_document_vente", { typeDocument: "facture", clientId, depuis: null })).ok;
  saisie.lignes = [
    { id: null, type: "libre", articleId: null, code: null, designation: "Pose de plinthes", description: null, unite: "h", nature: null, quantite: 1_000, prixUnitaire: prix, remise: 0, tauxTvaId: t20, coutUnitaire: null, avancement: null },
  ];
  const brouillon = await invoquer(page, "creer_document_vente", { saisie });
  const f = (await invoquer(page, "emettre_document_vente", { id: brouillon.ok?.id, date: null })).ok;
  if (!f) throw new Error(`facture non émise : ${JSON.stringify(brouillon.erreur)}`);
  return f;
}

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

  // --- Une banque (son propre compte), un client, deux factures dont une réglée -----------------
  const banque = (
    await invoquer(page, "enregistrer_banque", {
      banque: { id: null, nom: "Banque du Rapprochement", domiciliation: null, iban: IBAN, bic: "PSSTFRPPXXX", compte: null, journal: null, parDefaut: false, actif: true, formatSepa: "pain.001.001.09" },
      creerCompte: true,
    })
  ).ok;
  verifier("banque créée avec son compte", !!banque, "");
  const t20 = ((await invoquer(page, "lister_taux_tva")).ok ?? []).find((t) => t.taux === 2000)?.id;
  const client = (
    await invoquer(page, "creer_client", {
      client: { type: "particulier", nom: "Rapproché", prenom: "Rémi", adresse: { id: null, type: "facturation", libelle: null, destinataire: null, ligne1: "5 rue des Banques", ligne2: null, codePostal: "69005", ville: "Lyon", pays: null, parDefaut: true } },
    })
  ).ok;
  const f1 = await facture(page, client.id, 10_000_000, t20);
  const f2 = await facture(page, client.id, 2_500_000, t20);
  const e1 = ((await invoquer(page, "lister_echeances_ouvertes", { clientId: client.id, saufReglement: null })).ok ?? []).find((x) => x.documentId === f1.id && x.nature === "net");
  await invoquer(page, "creer_reglement", {
    saisie: {
      clientId: client.id, date: f1.date, moyen: "virement", montant: e1.reste, banqueId: banque, reference: null, tireur: null,
      banqueEmettrice: null, deposerApresLe: null, documentLieId: null, remarque: null,
      affectations: [{ echeanceId: e1.id, montant: e1.reste }], ecarts: [], ecartExcedent: 0,
    },
  });
  const fichier = join(dossierDonnees, "releve-e2e.xml");
  writeFileSync(fichier, camt([
    [120_000, `VIR SEPA RECU RAPPROCHE ${f1.numero}`, "E2E-A"],
    [-1_250, "FRAIS TENUE DE COMPTE", "E2E-B"],
    [30_000, `VIR SEPA RECU REMI ${f2.numero}`, "E2E-C"],
  ]));

  // --- Import par le bouton : un virement se pointe de lui-même ---------------------------------
  await page.aller(`/rapprochement?banque=${banque}`, { strict: false });
  await page.attendre(`document.querySelector('[data-action="importer-releve"]') && !document.querySelector('[data-action="importer-releve"]').disabled`, { delai: 8000 });
  await page.js(`window.__e2eDialogues = { ouvrir: () => ${JSON.stringify(fichier)} }`);
  await page.cliquer('[data-action="importer-releve"]');
  await page.attendre(`document.querySelector('[data-rapprochement="bilan"]')`, { delai: 15000 }).then(
    () => verifier("relevé CAMT.053 importé", true),
    async (err) => verifier("relevé CAMT.053 importé", false, (await page.texte('[data-rapprochement="erreur"]')) ?? err.message),
  );
  const bilan = await page.texte('[data-rapprochement="bilan"]');
  verifier("3 opérations, 1 pointée automatiquement", bilan.includes("3 opérations") && bilan.includes("1 pointée"), bilan);
  verifier("le virement de la facture réglée n'est plus à pointer", !(await page.js(`!!document.querySelector('[data-operation^="VIR SEPA RECU RAPPROCHE"]')`)));
  await capture("a-pointer");

  // --- Les frais : leur écriture au 627 ---------------------------------------------------------
  await page.cliquer('[data-operation="FRAIS TENUE DE COMPTE"] [data-action="ecriture-operation"]');
  await page.attendre(`document.querySelector('[data-champ="compte-operation"]')`, { delai: 8000 });
  await page.saisir('[data-champ="compte-operation"]', "627");
  await page.cliquer('[data-action="creer-ecriture-operation"]');
  await page.attendre(`!document.querySelector('[data-operation="FRAIS TENUE DE COMPTE"]')`, { delai: 8000 }).then(
    () => verifier("« Écriture… » : les frais au 627, pointés", true),
    async (err) => verifier("« Écriture… » : les frais au 627, pointés", false, (await page.texte('[data-rapprochement="erreur"]')) ?? err.message),
  );

  // --- La facture pas encore réglée : encaissement prérempli, pointé au retour --------------------
  await page.cliquer(`[data-operation^="VIR SEPA RECU REMI"] [data-action="formulaire-operation"]`);
  await page.attendre(`location.pathname === '/encaissements/nouveau' && document.querySelector('#reglement-montant')?.value`, { delai: 8000 }).then(
    () => verifier("« Encaissement… » ouvre le formulaire prérempli", true),
    (err) => verifier("« Encaissement… » ouvre le formulaire prérempli", false, err.message),
  );
  verifier("montant de l'opération", ["300", "300,00"].includes(await page.js(`document.querySelector('#reglement-montant').value`)), await page.js(`document.querySelector('#reglement-montant').value`));
  await pause(500);
  await page.cliquer('[data-action="enregistrer"]');
  await page.attendre(`location.pathname === '/rapprochement' && !document.querySelector('[data-operation^="VIR SEPA RECU REMI"]') && document.querySelector('[data-rapprochement="releve"]')`, { delai: 15000 }).then(
    () => verifier("enregistré, l'opération se pointe au retour", true),
    async (err) => verifier("enregistré, l'opération se pointe au retour", false, (await page.texte("main")).slice(0, 300) || err.message),
  );

  // --- État de rapprochement, relevés ------------------------------------------------------------
  await page.cliquer('[data-onglet-fiche="etat"]');
  await page.attendre(`document.querySelector('[data-etat="ecart"]')`, { delai: 8000 });
  const ecart = await page.texte('[data-etat="ecart"]');
  verifier("état de rapprochement : aucun écart", /^0,00/.test(ecart), ecart);
  await capture("etat");
  await page.cliquer('[data-action="apercu-etat"]');
  await page.attendre(`document.querySelector('[data-apercu="cadre"]')`, { delai: 15000 }).then(
    () => verifier("aperçu de l'état de rapprochement", true),
    async (err) => verifier("aperçu de l'état de rapprochement", false, (await page.texte("app-apercu-pdf")) ?? err.message),
  );
  await page.cliquer('[data-apercu="fermer"]');
  await pause(300);
  await page.cliquer('[data-onglet-fiche="releves"]');
  await page.attendre(`document.querySelector('[data-releve="releve-e2e.xml"]')`, { delai: 8000 }).then(
    () => verifier("onglet Relevés : le fichier importé", true),
    (err) => verifier("onglet Relevés : le fichier importé", false, err.message),
  );

  // --- Dépointer, puis pointer à la main -----------------------------------------------------------
  await page.cliquer('[data-onglet-fiche="pointees"]');
  await page.attendre(`document.querySelectorAll('[data-pointage]').length === 3`, { delai: 8000 }).then(
    () => verifier("trois pointages", true),
    async (err) => verifier("trois pointages", false, err.message),
  );
  await page.cliquer('[data-pointage] [data-action="depointer"]');
  await page.attendre(`document.querySelectorAll('[data-pointage]').length === 2`, { delai: 8000 });
  await page.cliquer('[data-onglet-fiche="a_pointer"]');
  await page.attendre(`document.querySelectorAll('[data-rapprochement="releve"] tr[data-operation]').length === 1`, { delai: 8000 });
  await page.js(`document.querySelector('[data-rapprochement="releve"] tr[data-operation] input[type=checkbox]').click()`);
  const montant = await page.js(`document.querySelector('[data-rapprochement="releve"] tr[data-operation] td:nth-child(4)').textContent.trim()`);
  await page.js(
    `[...document.querySelectorAll('[data-rapprochement="ecritures"] tr[data-ligne-banque]')].find((tr) => tr.querySelector('td:nth-child(5)').textContent.trim() === ${JSON.stringify(montant)})?.querySelector('input[type=checkbox]').click()`,
  );
  await pause(200);
  await page.cliquer('[data-action="pointer"]');
  await page.attendre(`!document.querySelector('[data-rapprochement="releve"] tr[data-operation]')`, { delai: 8000 }).then(
    () => verifier("« Pointer » à la main", true),
    async (err) => verifier("« Pointer » à la main", false, (await page.texte('[data-rapprochement="erreur"]')) ?? err.message),
  );

  // --- Le même fichier : refusé -------------------------------------------------------------------
  await page.cliquer('[data-action="importer-releve"]');
  await page.attendre(`document.querySelector('[data-rapprochement="erreur"]')?.textContent.includes('déjà importé')`, { delai: 8000 }).then(
    () => verifier("le même fichier est refusé", true),
    async (err) => verifier("le même fichier est refusé", false, (await page.texte('[data-rapprochement="erreur"]')) ?? err.message),
  );

  // --- Un relevé CSV : ses colonnes, puis l'import ----------------------------------------------------
  const csv = join(dossierDonnees, "releve-e2e.csv");
  writeFileSync(csv, `Date;Libellé;Débit;Crédit\n${iso().split("-").reverse().join("/")};COTISATION CARTE;3,50;\n`);
  await page.js(`window.__e2eDialogues = { ouvrir: () => ${JSON.stringify(csv)} }`);
  await page.cliquer('[data-action="importer-releve"]');
  await page.attendre(`document.querySelector('[data-rapprochement="colonnes"]')`, { delai: 8000 }).then(
    () => verifier("CSV : le choix des colonnes", true),
    async (err) => verifier("CSV : le choix des colonnes", false, (await page.texte('[data-rapprochement="erreur"]')) ?? err.message),
  );
  verifier("colonnes reconnues (débit, crédit)", await page.js(`document.querySelector('[data-colonne="colonneDebit"]').selectedIndex > 0 && document.querySelector('[data-colonne="colonneCredit"]').selectedIndex > 0`));
  await capture("colonnes");
  await page.cliquer('[data-action="importer-csv"]');
  await page.attendre(`document.querySelector('[data-operation="COTISATION CARTE"]')`, { delai: 8000 }).then(
    () => verifier("CSV importé : l'opération à pointer", true),
    async (err) => verifier("CSV importé : l'opération à pointer", false, (await page.texte('[data-rapprochement="erreur"]')) ?? err.message),
  );
  await page.js(`window.__e2eDialogues = undefined`);
}
