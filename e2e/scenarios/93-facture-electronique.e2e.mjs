// Facture électronique (phase 12, docs/facture-electronique.md) contre la fausse plateforme Super
// PDP de `superpdp-factice.mjs` :
// - réglages : identifiants, connexion au bac à sable, régime de TVA transmis, adresse de réception ;
// - une facture à une entreprise rappelle sa transmission, part avec une autre depuis « Factures à
//   transmettre », puis « Actualiser les statuts » : l'une acceptée, l'autre refusée avec son motif ;
// - la facture refusée s'annule par un avoir interne, qui ne se transmet pas ;
// - e-reporting : statut « Encaissée » de la facture acceptée et payée par virement, vente et
//   paiement d'un particulier ; la plateforme reçoit les montants attendus.
import { pause } from "../cdp.mjs";
import { SIREN, ajouterEvenement, facturesDeposees, recues } from "../superpdp-factice.mjs";

const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);

/** Clé de Luhn qui rend `chiffres` + elle valide (SIREN, SIRET). */
function cleLuhn(chiffres) {
  let somme = 0;
  [...chiffres].reverse().forEach((c, i) => {
    let d = Number(c);
    if (i % 2 === 0) {
      d *= 2;
      if (d > 9) d -= 9;
    }
    somme += d;
  });
  return String((10 - (somme % 10)) % 10);
}

/** Attend qu'une requête de plus arrive à la fausse plateforme sur ce chemin. */
async function attendreRequete(methode, chemin, avant, delai = 10000) {
  const fin = Date.now() + delai;
  while (recues(methode, chemin).length <= avant) {
    if (Date.now() > fin) return false;
    await pause(100);
  }
  return true;
}

/** Coche, transmet depuis la page E-reporting et attend la requête reçue par la plateforme. */
async function transmettreEreporting(page, onglet, numero, chemin) {
  await page.js(`document.querySelector('[data-ereporting="resultats"] button')?.click()`);
  await page.saisir('[data-liste="recherche"]', "");
  await page.cliquer(`[data-onglet="${onglet}"]`);
  await cocher(page, numero);
  await page.attendre(`document.querySelector('[data-action="transmettre-ereporting"]')`);
  const avant = recues("POST", chemin).length;
  await page.cliquer('[data-action="transmettre-ereporting"]');
  const recue = await attendreRequete("POST", chemin, avant);
  await page.attendre(`document.querySelector('[data-ereporting="resultats"] [data-resultat="ok"]')`, { delai: 10000 }).catch(() => {});
  return recue ? recues("POST", chemin).at(-1).corps : null;
}

const viderNotifications = (page) => page.js(`document.querySelectorAll('app-notifications button[aria-label="Fermer"]').forEach((b) => b.click())`);

/** Facture émise de 10 h de pose à 50 € HT (20 %) : 500 € HT, 600 € TTC. */
async function factureEmise(page, clientId, tauxId, designation) {
  const saisie = (await invoquer(page, "preparer_document_vente", { typeDocument: "facture", clientId, depuis: null })).ok;
  saisie.lignes = [
    {
      id: null, type: "libre", articleId: null, code: null, designation, description: null, unite: "h", nature: null,
      quantite: 10_000, prixUnitaire: 500_000, remise: 0, tauxTvaId: tauxId, coutUnitaire: null, avancement: null,
    },
  ];
  const brouillon = await invoquer(page, "creer_document_vente", { saisie });
  if (!brouillon.ok) throw new Error(`facture non créée : ${JSON.stringify(brouillon.erreur)}`);
  const emise = await invoquer(page, "emettre_document_vente", { id: brouillon.ok.id, date: null });
  if (!emise.ok) throw new Error(`facture non émise : ${JSON.stringify(emise.erreur)}`);
  return emise.ok;
}

/** Règlement par virement de tout ce qui reste dû sur la facture. */
async function payerParVirement(page, facture) {
  const ouvertes = (await invoquer(page, "lister_echeances_ouvertes", { clientId: null, saufReglement: null })).ok ?? [];
  const e = ouvertes.find((x) => x.documentId === facture.id && x.nature === "net");
  const saisie = {
    clientId: facture.clientId, date: facture.date, moyen: "virement", montant: e.reste, banqueId: null, reference: null, tireur: null,
    banqueEmettrice: null, deposerApresLe: null, documentLieId: null, remarque: null,
    affectations: [{ echeanceId: e.id, montant: e.reste }], ecarts: [], ecartExcedent: 0,
  };
  return (await invoquer(page, "creer_reglement", { saisie })).ok;
}

/** Cherche `recherche` dans la liste, puis coche les lignes qui portent ces textes (une nouvelle recherche vide la sélection). */
async function cocher(page, recherche, textes = [recherche]) {
  await page.saisir('[data-liste="recherche"]', recherche);
  for (const texte of textes) {
    await page.attendre(`[...document.querySelectorAll('app-liste tbody tr')].some((tr) => tr.textContent.includes(${JSON.stringify(texte)}))`, { delai: 8000 });
    await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find((tr) => tr.textContent.includes(${JSON.stringify(texte)})).querySelector('input[type=checkbox]').click()`);
  }
}

export default async function (page, { verifier, capture }) {
  // --- Préférences › Facture électronique -------------------------------------------------
  await page.aller("/parametres/pdp");
  await page.attendre(`document.querySelector('#pdp-client-id')`, { delai: 8000 });
  await page.saisir("#pdp-client-id", "client-factice");
  await page.saisir("#pdp-client-secret", "secret-factice");
  await page.cliquer('[data-pdp="enregistrer"]');
  await page.attendre(`document.querySelector('[data-pdp="statut"]')?.textContent.includes('Configuré') && !document.querySelector('[data-pdp="statut"]').textContent.includes('Non')`, { delai: 8000 });
  await page.cliquer('[data-pdp="tester"]');
  await page.attendre(`document.querySelector('[data-pdp="environnement"]')?.textContent.includes('Bac à sable')`, { delai: 10000 }).then(
    () => verifier("connexion au bac à sable de la fausse plateforme", true),
    (e) => verifier("connexion au bac à sable de la fausse plateforme", false, e.message),
  );
  await page.choisir("#pdp-regime", "Réel normal, déclaration mensuelle");
  await page.cliquer('[data-pdp="enregistrer-regime"]');
  await page.attendre(`document.querySelector('app-notifications')?.textContent.includes('transmis à Super PDP')`, { delai: 8000 }).catch(() => {});
  const regime = recues("PATCH", "/v1.beta/companies").at(-1)?.corps;
  verifier("régime de TVA transmis à la plateforme", regime?.vat_regime === "monthly" && regime?.has_vat_on_debits === false, JSON.stringify(regime));
  await page.cliquer('[data-pdp="verifier-reception"]');
  await page.attendre(`document.querySelector('[data-pdp="reception-resultat"]')`, { delai: 8000 });
  verifier("adresse de réception inscrite", (await page.texte('[data-pdp="reception-resultat"]')).includes("Inscrite et active"), await page.texte('[data-pdp="reception-resultat"]'));
  verifier("annuaire interrogé avec le SIREN de l'entreprise", recues("GET", "/v1.beta/french_directory/entries").some((r) => r.recherche.includes(SIREN)));
  await capture("preferences");
  await viderNotifications(page);

  // --- Factures à une entreprise : rappel, envoi par lots ------------------------------------
  const taux = (await invoquer(page, "lister_taux_tva")).ok ?? [];
  const t20 = taux.find((t) => t.taux === 2000)?.id;
  // Des clients propres au scénario : une entreprise française (SIRET) et un particulier.
  const adresse = (ligne1) => ({ id: null, type: "facturation", libelle: null, destinataire: null, ligne1, ligne2: null, codePostal: "69003", ville: "Lyon", pays: null, parDefaut: true });
  const siren = `93120120${cleLuhn("93120120")}`;
  const creerClient = async (client) => (await invoquer(page, "creer_client", { client })).ok;
  const hotel = await creerClient({ type: "entreprise", raisonSociale: "Hôtel de la Plateforme", siret: `${siren}0001${cleLuhn(`${siren}0001`)}`, adresse: adresse("3 quai du Rhône") });
  const particulier = await creerClient({ type: "particulier", nom: "Plateau", prenom: "Anne", adresse: adresse("8 rue des Lilas") });
  verifier("clients du scénario : une entreprise et un particulier", !!hotel?.id && !!particulier?.id && !!t20, JSON.stringify({ hotel: !!hotel, particulier: !!particulier }));
  const f1 = await factureEmise(page, hotel.id, t20, "Pose plateforme 1");
  const f2 = await factureEmise(page, hotel.id, t20, "Pose plateforme 2");
  verifier("facture à l'entreprise : circuit et état", f1.circuit === "b2b" && f1.plateforme === "non_transmise", `${f1.circuit} ${f1.plateforme}`);

  await page.aller(`/factures/${f1.id}`);
  await page.attendre(`document.querySelector('[data-document="plateforme"]')`, { delai: 8000 }).then(
    () => verifier("la fiche rappelle la transmission", true),
    (e) => verifier("la fiche rappelle la transmission", false, e.message),
  );
  verifier("« Envoyer via PDP… » proposé par le rappel", await page.js(`!!document.querySelector('[data-rappel="transmettre"]')`));
  verifier("pastille « à transmettre »", (await page.texte('[data-circuit="b2b"]')).includes("à transmettre"));

  await page.aller("/factures-a-transmettre");
  await page.attendre(`document.querySelector('app-liste tbody')`, { delai: 8000 });
  await cocher(page, "Hôtel de la Plateforme", [f1.numero, f2.numero]);
  await page.attendre(`document.querySelector('[data-action="transmettre-selection"]')?.textContent.includes('(2)')`);
  await page.cliquer('[data-action="transmettre-selection"]');
  await page.attendre(`document.querySelectorAll('[data-suivi="resultats"] [data-resultat="ok"]').length === 2`, { delai: 15000 }).then(
    () => verifier("deux factures transmises par lots", true),
    (e) => verifier("deux factures transmises par lots", false, e.message),
  );
  const deposees = facturesDeposees();
  const id1 = deposees.find((f) => f.externalId?.startsWith(`anvaya-${f1.id}-`))?.id;
  const id2 = deposees.find((f) => f.externalId?.startsWith(`anvaya-${f2.id}-`))?.id;
  verifier("la plateforme a reçu les deux Factur-X", !!id1 && !!id2, JSON.stringify(deposees));
  await capture("transmises");

  // --- Actualiser les statuts : acceptée, refusée avec son motif ---------------------------
  ajouterEvenement(id1, "fr:203", "Mise à disposition");
  ajouterEvenement(id2, "fr:210", "Refusée", "Commande inconnue du service achats");
  await viderNotifications(page);
  await page.saisir('[data-liste="recherche"]', "");
  await page.cliquer('[data-action="actualiser-statuts"]');
  await page.attendre(`document.querySelector('app-notifications')?.textContent.includes('Commande inconnue du service achats')`, { delai: 10000 }).then(
    () => verifier("le refus est notifié avec son motif", true),
    (e) => verifier("le refus est notifié avec son motif", false, e.message),
  );
  await page.saisir('[data-liste="recherche"]', f2.numero);
  await page.attendre(`document.querySelector('app-liste tbody [data-plateforme="refusee"]')`, { delai: 8000 }).then(
    () => verifier("facture refusée dans le suivi", true),
    (e) => verifier("facture refusée dans le suivi", false, e.message),
  );
  await page.saisir('[data-liste="recherche"]', f1.numero);
  await pause(300);
  verifier("la facture acceptée sort du suivi", !(await page.js(`[...document.querySelectorAll('app-liste tbody tr')].some((tr) => tr.textContent.includes(${JSON.stringify(f1.numero)}))`)));
  await page.saisir('[data-liste="recherche"]', "");

  // --- Facture refusée : bandeau, avoir interne ---------------------------------------------
  await page.aller(`/factures/${f2.id}`);
  await page.attendre(`document.querySelector('[data-document="plateforme"][data-ton="rose"]')`, { delai: 8000 });
  verifier("bandeau du refus avec le motif", (await page.texte('[data-rappel="motif"]')).includes("Commande inconnue"));
  await page.cliquer('[data-rappel="avoir"]');
  await page.attendre(`document.querySelector('[data-transition="avoir-interne"]')`).then(
    () => verifier("l'avoir d'annulation est annoncé comme interne", true),
    (e) => verifier("l'avoir d'annulation est annoncé comme interne", false, e.message),
  );
  await capture("refusee");
  const avoir = (await invoquer(page, "crediter_facture", { id: f2.id, nature: "annulation" })).ok;
  const avoirEmis = avoir ? (await invoquer(page, "emettre_document_vente", { id: avoir.id, date: null })).ok : null;
  verifier(
    "avoir interne : pas de transmission",
    avoirEmis?.plateforme === "avoir_interne" && !avoirEmis.actions.includes("envoyer_pdp"),
    `${avoirEmis?.plateforme} ${avoirEmis?.actions}`,
  );

  // --- E-reporting : statut « Encaissée » d'une facture payée par virement ------------------
  await payerParVirement(page, f1);
  const p1 = await factureEmise(page, particulier.id, t20, "Pose chez un particulier");
  await payerParVirement(page, p1);
  await page.aller("/e-reporting");
  await page.attendre(`document.querySelector('[data-onglet="encaissee"]')`, { delai: 8000 });
  const encaissee = await transmettreEreporting(page, "encaissee", f1.numero, "/v1.beta/invoice_events");
  const montant = encaissee?.details?.[0]?.reported_data?.[0];
  verifier(
    "statut « Encaissée » : 600,00 € encaissés à 20 %",
    encaissee?.status_code === "fr:212" && encaissee?.invoice_id === id1 && montant?.type_code === "MEN" && montant?.amount === "600.00" && montant?.value_percent === "20.00",
    JSON.stringify(encaissee),
  );

  // --- E-reporting : vente et paiement d'un particulier --------------------------------------
  const vente = (await transmettreEreporting(page, "b2c_transactions", p1.numero, "/v1.beta/b2c_transactions"))?.data?.[0];
  verifier(
    "vente à un particulier : services, 500,00 € HT et 100,00 € de TVA",
    vente?.category_code === "TPS1" && vente?.tax_exclusive_amount === "500.00" && vente?.tax_total === "100.00" && vente?.role_code === "SE",
    JSON.stringify(vente),
  );
  verifier("aucun nom de particulier transmis", !JSON.stringify(recues("POST", "/v1.beta/b2c_transactions").map((r) => r.corps)).includes("Plateau"));
  const paiement = (await transmettreEreporting(page, "b2c_paiements", p1.numero, "/v1.beta/b2c_payments"))?.data?.[0];
  verifier("paiement d'un particulier : 600,00 € à 20 %", paiement?.subtotals?.[0]?.amount === "600.00" && paiement?.subtotals?.[0]?.tax_percent === "20.00", JSON.stringify(paiement));
  await capture("e-reporting");

  // --- La fiche de la facture montre ses déclarations ----------------------------------------
  await page.aller(`/factures/${p1.id}`);
  await page.attendre(`document.querySelector('[data-onglet-fiche="reglements"]')`, { delai: 8000 });
  await page.cliquer('[data-onglet-fiche="reglements"]');
  await page.attendre(`document.querySelectorAll('[data-declarations] [data-etat-declaration="transmise"]').length === 2`, { delai: 8000 }).then(
    () => verifier("onglet Règlements : vente et paiement transmis", true),
    (e) => verifier("onglet Règlements : vente et paiement transmis", false, e.message),
  );
}
