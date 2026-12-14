// Comptabilité, étape 10A (docs/comptabilite.md) : les écritures se tiennent d'après les pièces.
// - une facture de services émise : 411 du client, 704, TVA en attente (44574), sur sa fiche ;
// - un chèque reçu : 5112 / 411 ; remis en banque : banque / 5112 ; la TVA du mois passe en 44571 ;
// - Comptabilité › Écritures : la liste, ses journaux, la fiche d'une écriture équilibrée ;
// - Préférences › Comptabilité : début de la comptabilité et journaux.
import { pause } from "../cdp.mjs";

const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);
const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();

/** Comptes (« 411:120000/0 ») des lignes de la carte « Écriture comptable » affichée. */
const comptesCarte = (page) =>
  page.js(`[...document.querySelectorAll('[data-ecritures-source] tr[data-ecriture-compte]')].map((tr) => tr.getAttribute('data-ecriture-compte'))`);

export default async function (page, { verifier, capture }) {
  // Joué seul, le scénario part d'une entreprise sans fiche (l'assistant de démarrage la remplit sinon).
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

  // --- Données : un client, une facture de pose émise, un chèque, une remise ----------------
  const taux = (await invoquer(page, "lister_taux_tva")).ok ?? [];
  const t20 = taux.find((t) => t.taux === 2000)?.id;
  const reponseClient = (
    await invoquer(page, "creer_client", {
      client: { type: "particulier", nom: "Comptable", prenom: "Claire", adresse: { id: null, type: "facturation", libelle: null, destinataire: null, ligne1: "2 rue des Comptes", ligne2: null, codePostal: "69002", ville: "Lyon", pays: null, parDefaut: true } },
    })
  );
  const client = reponseClient.ok;
  const preparation = await invoquer(page, "preparer_document_vente", { typeDocument: "facture", clientId: client?.id, depuis: null });
  const saisie = preparation.ok;
  if (!saisie) throw new Error(`facture non préparée : ${JSON.stringify(reponseClient.erreur ?? preparation.erreur)}`);
  saisie.lignes = [
    { id: null, type: "libre", articleId: null, code: null, designation: "Pose de parquet", description: null, unite: "h", nature: null, quantite: 10_000, prixUnitaire: 500_000, remise: 0, tauxTvaId: t20, coutUnitaire: null, avancement: null },
  ];
  const brouillon = await invoquer(page, "creer_document_vente", { saisie });
  const emission = await invoquer(page, "emettre_document_vente", { id: brouillon.ok?.id, date: null });
  const f = emission.ok;
  verifier("facture de services émise (500 € HT, 600 € TTC)", f?.etat === "emis" && f?.totaux?.totalTtc === 60_000, JSON.stringify(f?.totaux ?? brouillon.erreur ?? emission.erreur));
  if (!f) return;

  // --- La fiche de la facture montre son écriture ---------------------------------------------
  await page.aller(`/factures/${f.id}`);
  await page.attendre(`document.querySelector('[data-onglet-fiche="reglements"]')`, { delai: 8000 });
  await page.cliquer('[data-onglet-fiche="reglements"]');
  await page.attendre(`document.querySelector('[data-ecritures-source] tr[data-ecriture-compte]')`, { delai: 8000 }).then(
    () => verifier("onglet Règlements : l'écriture de la facture", true),
    (e) => verifier("onglet Règlements : l'écriture de la facture", false, e.message),
  );
  const comptes = await comptesCarte(page);
  verifier("411, 704 et TVA des services en attente (44574)", ["411", "704", "44574"].every((c) => comptes.includes(c)) && !comptes.includes("44571"), JSON.stringify(comptes));
  await capture("facture");

  // --- Un chèque reçu, puis remis en banque ---------------------------------------------------
  const ouvertes = (await invoquer(page, "lister_echeances_ouvertes", { clientId: client.id, saufReglement: null })).ok ?? [];
  const e = ouvertes.find((x) => x.documentId === f.id && x.nature === "net");
  if (!e) throw new Error(`échéance introuvable : ${JSON.stringify(ouvertes.map((x) => [x.documentId, x.nature]))}`);
  const reponseReglement = (
    await invoquer(page, "creer_reglement", {
      saisie: {
        clientId: client.id, date: f.date, moyen: "cheque", montant: 60_000, banqueId: null, reference: "7700001", tireur: "C. Comptable",
        banqueEmettrice: "LCL", deposerApresLe: null, documentLieId: null, remarque: null,
        affectations: [{ echeanceId: e.id, montant: 60_000 }], ecarts: [], ecartExcedent: 0,
      },
    })
  );
  const r = reponseReglement.ok;
  if (!r) throw new Error(`règlement refusé : ${JSON.stringify(reponseReglement.erreur)}`);
  await page.aller(`/encaissements/${r.id}`);
  await page.attendre(`document.querySelector('[data-ecritures-source] tr[data-ecriture-compte]')`, { delai: 8000 }).then(
    () => verifier("fiche du règlement : son écriture", true),
    (err) => verifier("fiche du règlement : son écriture", false, err.message),
  );
  verifier("chèque reçu : 5112 au débit, 411 au crédit", JSON.stringify(await comptesCarte(page)) === JSON.stringify(["5112", "411"]), JSON.stringify(await comptesCarte(page)));

  const banques = (await invoquer(page, "lister_banques")).ok ?? [];
  let banque = banques.find((b) => b.actif);
  if (!banque) {
    const id = (
      await invoquer(page, "enregistrer_banque", {
        banque: { id: null, nom: "Banque des Comptes", domiciliation: null, iban: "FR7630006000011234567890189", bic: "AGRIFRPP", compte: null, journal: null, parDefaut: true, actif: true, formatSepa: "pain.001.001.09" },
        creerCompte: true,
      })
    ).ok;
    banque = { id };
  }
  const remise = (await invoquer(page, "creer_remise_cheques", { saisie: { date: f.date, banqueId: banque.id, remarque: null, cheques: [r.id] } })).ok;
  const validee = (await invoquer(page, "valider_remise_cheques", { id: remise?.id })).ok;
  verifier("remise validée", validee?.etat === "validee", JSON.stringify(validee ?? remise));
  await page.aller(`/remises-cheques/${remise.id}`);
  await page.attendre(`document.querySelector('[data-ecritures-source] tr[data-ecriture-compte]')`, { delai: 8000 });
  const remiseComptes = await comptesCarte(page);
  verifier("remise : la banque reçoit, 5112 se vide", remiseComptes.length === 2 && remiseComptes[0].startsWith("51") && remiseComptes[1] === "5112", JSON.stringify(remiseComptes));

  // --- Comptabilité › Écritures ---------------------------------------------------------------
  await page.aller("/ecritures");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes(${JSON.stringify(f.numero)})`, { delai: 8000 }).then(
    () => verifier("la liste des écritures montre la facture", true),
    (err) => verifier("la liste des écritures montre la facture", false, err.message),
  );
  const texte = await page.texte("app-liste tbody");
  verifier("règlement, remise et TVA sur encaissements du mois", texte.includes(r.numero) && texte.includes("Remise de chèques") && texte.includes("TVA sur encaissements"), espaces(texte).slice(0, 400));
  verifier("aucune écriture impossible", !(await page.js(`!!document.querySelector('[data-anomalie="erreur"]')`)));
  verifier("écritures provisoires", await page.js(`!!document.querySelector('[data-etat-ecriture="provisoire"]')`));
  await capture("ecritures");
  await page.saisir('[data-liste="recherche"]', f.numero);
  await pause(300);
  // Double-clic sur la ligne : la fiche de l'écriture.
  await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find((tr) => tr.textContent.includes(${JSON.stringify(f.numero)}))?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))`);
  await page.attendre(`/^\\/ecritures\\/\\d+$/.test(location.pathname) && document.querySelector('[data-ecriture="lignes"]')`, { delai: 8000 }).then(
    () => verifier("fiche de l'écriture de la facture", true),
    (err) => verifier("fiche de l'écriture de la facture", false, err.message),
  );
  verifier("journal des ventes, 600 € au débit", (await page.texte('[data-ecriture="journal"]')) === "VE" && espaces(await page.texte('[data-ecriture="total-debit"]')) === "600,00 €", espaces(await page.texte('[data-ecriture="total-debit"]')));
  verifier("lien vers la facture", (await page.texte('[data-ecriture="source"]')).includes(f.numero));
  await capture("fiche");
  await page.saisir('[data-liste="recherche"]', "").catch(() => {});

  // --- Tout recalculer : rien ne change ---------------------------------------------------------
  const bilan = (await invoquer(page, "recalculer_compta")).ok;
  verifier("tout recalculer ne refait rien d'inchangé", bilan && bilan.creees === 0 && bilan.modifiees === 0 && bilan.supprimees === 0, JSON.stringify(bilan));

  // --- Préférences › Comptabilité ----------------------------------------------------------------
  await page.aller("/parametres/comptabilite");
  await page.attendre(`document.querySelector('#debut')?.value && document.querySelector('#journalVentes')?.value === 'VE'`, { delai: 8000 }).then(
    () => verifier("préférences : début et journaux", true),
    (err) => verifier("préférences : début et journaux", false, err.message),
  );
  await page.cliquer('[data-action="enregistrer"]');
  await page.attendre(`document.querySelector('app-notifications')?.textContent.includes('Préférences de la comptabilité enregistrées')`, { delai: 8000 }).then(
    () => verifier("préférences enregistrées", true),
    (err) => verifier("préférences enregistrées", false, err.message),
  );
  await capture("preferences");
}
