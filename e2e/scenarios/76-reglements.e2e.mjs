// Règlements clients (étape 6A) : facture payée en deux fois depuis sa fiche (pastille, reste à
// payer, onglet « Règlements ») ; un règlement pour plusieurs échéances depuis les factures non
// payées ; avoir imputé ; acompte reçu sur un devis puis facture d'acompte réglée à son émission ;
// compte du client ; liste des encaissements.
// Étape 6B : chèque remis en banque sur un bordereau validé (PDF), puis rejeté (la facture
// redevient due) ; reçu de paiement ; remboursement d'un trop-perçu.
// Conformité anti-fraude (migration 0047) : un règlement mal saisi corrigé (annulé et remplacé),
// puis annulé avec un motif ; un remboursement annulé ; rien ne se supprime.
import { pause } from "../cdp.mjs";

const sansEspaces = (t) => (t ?? "").replace(/\s/g, "").replace(/−/g, "-");
const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);
/** Centimes → saisie (« 12,34 ») et → affichage sans espaces (« 1302,00€ »). */
const saisie = (c) => (c / 100).toFixed(2).replace(".", ",");
/** Valeur saisie (« 99 », « 49,5 ») → centimes. */
const centimes = (t) => Math.round(Number(String(t ?? "").replace(/\s/g, "").replace(",", ".")) * 100);
const champMontant = (page) => page.js(`document.querySelector('#reglement-montant')?.value`);
const affiche = (c) => `${c < 0 ? "-" : ""}${Math.floor(Math.abs(c) / 100)},${String(Math.abs(c) % 100).padStart(2, "0")}€`;
const iso = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

const viderNotifications = (page) => page.js(`document.querySelectorAll('app-notifications button[aria-label="Fermer"]').forEach((b) => b.click())`);

async function ouvrir(page, chemin) {
  await page.aller(chemin);
  await page.attendre(`document.querySelector('[data-document="numero"]')`, { delai: 8000 });
}

async function emettre(page) {
  await viderNotifications(page);
  await page.attendre(`document.querySelector('[data-action="emettre"]')`, { delai: 8000 });
  await page.cliquer('[data-action="emettre"]');
  await page.attendre(`document.querySelector('[data-transition="emettre"]')`);
  await page.cliquerTexte('[data-transition="emettre"] button[type=submit]', "Émettre");
  await page.attendre(`document.querySelector('app-badge-etat [data-etat="emis"]') || document.querySelector('app-notifications [data-type="erreur"]')`, { delai: 8000 });
  return (await page.js(`!!document.querySelector('app-badge-etat [data-etat="emis"]')`)) ? null : await page.texte("app-notifications");
}

/** Enregistre le formulaire de règlement ouvert, puis attend la page suivante. */
async function enregistrerReglement(page, attente) {
  await viderNotifications(page);
  await page.cliquer('[data-action="enregistrer"]');
  await page.attendre(`(${attente}) || document.querySelector('app-notifications [data-type="erreur"], .champ-erreur')`, { delai: 8000 });
  return page.js(`document.querySelector('app-notifications [data-type="erreur"], .champ-erreur')?.textContent.trim() ?? null`);
}

const ouvertes = async (page) => (await invoquer(page, "lister_echeances_ouvertes", { clientId: null, saufReglement: null })).ok;

export default async function (page, { verifier, capture }) {
  // --- Factures non payées : tout ce qui reste dû ---------------------------------------
  const avant = await ouvertes(page);
  verifier("des factures émises restent à payer", Array.isArray(avant) && avant.length > 0, JSON.stringify(avant)?.slice(0, 200));
  await page.aller("/factures-non-payees");
  await page.attendre(`document.querySelector('[data-total="du"]')`, { delai: 8000 });
  const du = avant.reduce((s, e) => s + e.reste, 0);
  const totalDu = sansEspaces(await page.texte('[data-total="du"]'));
  verifier("reste dû de toutes les factures", totalDu === affiche(du), `${totalDu} ≠ ${affiche(du)}`);

  // --- Facture payée en deux fois depuis sa fiche --------------------------------------
  // Une facture sans retenue de garantie (une seule échéance), d'au moins 2 €.
  const parFacture = new Map();
  for (const e of avant) parFacture.set(e.documentId, [...(parFacture.get(e.documentId) ?? []), e]);
  const e = avant.find((x) => x.nature === "net" && x.reste >= 200 && parFacture.get(x.documentId).length === 1);
  verifier("une facture à payer en deux fois", !!e);
  if (e) {
    await ouvrir(page, `/factures/${e.documentId}`);
    verifier("pastille de paiement sur la facture", await page.js(`!!document.querySelector('app-badge-paiement [data-paiement]')`));
    await page.cliquer('[data-document="actions"] [data-action="encaisser"]');
    await page.attendre(`location.pathname === '/encaissements/nouveau' && document.querySelector('[data-affecter="${e.numero}-net"]')?.value`, { delai: 8000 });
    verifier("règlement prérempli du reste dû", centimes(await champMontant(page)) === e.reste, await champMontant(page));
    const moitie = Math.floor(e.reste / 2);
    await page.saisir("#reglement-montant", saisie(moitie));
    await page.saisir(`[data-affecter="${e.numero}-net"]`, saisie(moitie));
    await pause(200);
    verifier("rien au crédit du client", sansEspaces(await page.texte('[data-bilan="libre"]')) === affiche(0), await page.texte('[data-bilan="libre"]'));
    await capture("reglement-partiel");
    const refus = await enregistrerReglement(page, `location.pathname === '/factures/${e.documentId}' && document.querySelector('[data-paiement="reste"]')`);
    verifier("règlement partiel enregistré, retour à la facture", !refus, refus ?? "");
    const reste = sansEspaces(await page.texte('[data-paiement="reste"]'));
    verifier("reste à payer après le premier règlement", reste === affiche(e.reste - moitie), reste);
    const etat = await page.js(`document.querySelector('app-badge-paiement [data-paiement]')?.dataset.paiement`);
    verifier("facture partiellement payée (ou en retard)", etat === "partielle" || etat === "en_retard", etat);

    // Le solde : prérempli de ce qui reste.
    await page.cliquer('[data-document="actions"] [data-action="encaisser"]');
    await page.attendre(`location.pathname === '/encaissements/nouveau' && document.querySelector('#reglement-montant')?.value`, { delai: 8000 });
    verifier("solde prérempli", centimes(await champMontant(page)) === e.reste - moitie, await champMontant(page));
    const refus2 = await enregistrerReglement(page, `location.pathname === '/factures/${e.documentId}' && document.querySelector('app-badge-paiement [data-paiement="payee"]')`);
    verifier("facture soldée", !refus2 && (await page.js(`!!document.querySelector('app-badge-paiement [data-paiement="payee"]')`)), refus2 ?? "");
    verifier("plus rien à encaisser", !(await page.js(`!!document.querySelector('[data-document="actions"] [data-action="encaisser"]')`)));
    await page.aller(`/factures/${e.documentId}?onglet=reglements`, { strict: false });
    await page.attendre(`document.querySelector('[data-reglements="affectations"]')`, { delai: 8000 });
    const lignes = await page.js(`document.querySelectorAll('[data-affectation="reglement"]').length`);
    verifier("onglet « Règlements » : deux règlements", lignes === 2, String(lignes));
  }

  // --- Un règlement pour plusieurs échéances d'un client -------------------------------
  const restantes = await ouvertes(page);
  const parClient = new Map();
  for (const x of restantes) parClient.set(x.clientId, [...(parClient.get(x.clientId) ?? []), x]);
  const [clientId, siennes] = [...parClient].find(([, l]) => l.length >= 2) ?? [];
  verifier("un client avec plusieurs échéances dues", !!siennes);
  if (siennes) {
    await page.aller("/factures-non-payees");
    await page.attendre(`document.querySelectorAll('app-liste tbody input[type=checkbox]').length > 0`, { delai: 8000 });
    await page.saisir('[data-liste="recherche"]', siennes[0].clientCode);
    await page.attendre(`document.querySelectorAll('app-liste tbody input[type=checkbox]').length === ${siennes.length}`);
    await page.cliquer('app-liste thead input[type=checkbox]');
    await page.attendre(`document.querySelector('[data-action="encaisser-selection"]')`);
    await page.cliquer('[data-action="encaisser-selection"]');
    const total = siennes.reduce((s, x) => s + x.reste, 0);
    await page.attendre(`location.pathname === '/encaissements/nouveau' && document.querySelector('#reglement-montant')?.value`, { delai: 8000 });
    verifier("sélection préremplie", centimes(await champMontant(page)) === total, await champMontant(page));
    const affectees = await page.js(`[...document.querySelectorAll('[data-affecter]')].filter((i) => i.value).length`);
    verifier("toutes les échéances cochées sont réparties", affectees === siennes.length, String(affectees));
    const refus = await enregistrerReglement(page, `/^\\/encaissements\\/\\d+$/.test(location.pathname) && document.querySelector('[data-bilan="libre"]')`);
    verifier("un règlement pour plusieurs factures", !refus, refus ?? "");
    const reste = (await invoquer(page, "lister_echeances_ouvertes", { clientId, saufReglement: null })).ok;
    verifier("le client ne doit plus rien", reste.length === 0, JSON.stringify(reste).slice(0, 200));
    await capture("reglement-plusieurs-factures");

    // Compte du client.
    await page.aller(`/clients/${clientId}?onglet=compte`, { strict: false });
    await page.attendre(`document.querySelector('[data-compte="client"]')`, { delai: 8000 });
    verifier("compte du client : rien dû", sansEspaces(await page.texte('[data-compte="du"]')) === affiche(0), await page.texte('[data-compte="du"]'));
    verifier("compte du client : derniers règlements", (await page.textes('[data-compte="client"] a[href^="/encaissements/"]')).length > 0);
  }

  // --- Avoir émis : imputé sur sa facture ---------------------------------------------
  const avoirs = (await invoquer(page, "lister_documents_vente", { typeDocument: "avoir" })).ok.filter((a) => a.etat === "emis");
  verifier("des avoirs émis", avoirs.length > 0);
  if (avoirs.length) {
    const lu = (await invoquer(page, "lire_document_vente", { id: avoirs[0].id })).ok;
    verifier("crédit de l'avoir = imputé + libre", lu.credit && lu.credit.impute + lu.credit.libre === lu.credit.montant, JSON.stringify(lu.credit));
    await page.aller(`/avoirs/${avoirs[0].id}?onglet=reglements`, { strict: false });
    await page.attendre(`document.querySelector('[data-reglements="credit"] [data-credit="libre"]')`, { delai: 8000 });
    verifier("onglet « Règlements » de l'avoir", sansEspaces(await page.texte('[data-credit="libre"]')) === affiche(lu.credit.libre), await page.texte('[data-credit="libre"]'));
  }

  // --- Acompte reçu sur un devis, puis facture d'acompte -------------------------------
  // Un devis accepté tout neuf : copie d'un devis d'un client déjà facturé (adresse de facturation connue).
  const factures = (await invoquer(page, "lister_documents_vente", { typeDocument: "facture" })).ok;
  const facturés = new Set(factures.filter((f) => f.etat === "emis").map((f) => f.clientId));
  const devis = (await invoquer(page, "lister_documents_vente", { typeDocument: "devis" })).ok.sort(
    (a, b) => Number(facturés.has(b.clientId)) - Number(facturés.has(a.clientId)),
  );
  let accepte = null;
  for (const d of devis) {
    const copie = (await invoquer(page, "dupliquer_document_vente", { id: d.id })).ok;
    if (!copie) continue;
    const finalise = await invoquer(page, "changer_etat_document_vente", { id: copie.id, action: "finaliser", details: null });
    const ok = finalise.ok && (await invoquer(page, "changer_etat_document_vente", { id: copie.id, action: "accepter", details: { date: iso() } })).ok;
    if (ok?.actions.includes("facturer_acompte") && ok.totaux.totalTtc >= 10_000) {
      accepte = ok;
      break;
    }
  }
  verifier("un devis accepté pour l'acompte", !!accepte);
  if (accepte) {
    await ouvrir(page, `/devis/${accepte.id}`);
    await page.cliquer('[data-action="encaisser_acompte"]');
    await page.attendre(`location.pathname === '/encaissements/nouveau' && document.querySelector('[data-reglement="document-lie"]')`, { delai: 8000 });
    await page.choisir("#reglement-moyen", "Chèque");
    await page.attendre(`document.querySelector('#reglement-tireur')`);
    await page.saisir("#reglement-montant", "100,00");
    await page.saisir("#reglement-reference", "0001234");
    await pause(200);
    verifier("acompte : tout au crédit du client", sansEspaces(await page.texte('[data-bilan="libre"]')) === affiche(10_000), await page.texte('[data-bilan="libre"]'));
    const refus = await enregistrerReglement(page, `location.pathname === '/devis/${accepte.id}' && document.querySelector('[data-document="acomptes-recus"]')`);
    verifier("acompte reçu enregistré, retour au devis", !refus, refus ?? "");
    await page.cliquer('[data-action="facturer_acompte_recu"]');
    await page.attendre(`document.querySelector('[data-transition="acompte"] input[name="acompteValeur"]')?.value === '100'`);
    await page.cliquerTexte('[data-transition="acompte"] button[type=submit]', "Créer la facture d'acompte");
    await page.attendre(`/^\\/factures\\/\\d+$/.test(location.pathname) && document.querySelector('[data-document="numero"]')`, { delai: 8000 });
    const erreur = await emettre(page);
    verifier("facture d'acompte émise", !erreur, erreur ?? "");
    await page.attendre(`document.querySelector('app-badge-paiement [data-paiement="payee"]')`, { delai: 8000 }).then(
      () => verifier("l'acompte reçu règle sa facture à l'émission", true),
      (err) => verifier("l'acompte reçu règle sa facture à l'émission", false, err.message),
    );
    await capture("acompte-recu-affecte");
  }

  // --- Chèque remis en banque, puis rejeté (étape 6B) ----------------------------------
  const pourCheque = (await ouvertes(page)).find((x) => x.nature === "net" && x.reste >= 100);
  verifier("une échéance à régler par chèque", !!pourCheque);
  if (pourCheque) {
    const saisieCheque = {
      clientId: pourCheque.clientId, date: iso(), moyen: "cheque", montant: pourCheque.reste, banqueId: null,
      reference: "7777001", tireur: null, banqueEmettrice: "LCL", deposerApresLe: null, documentLieId: null, remarque: null,
      affectations: [{ echeanceId: pourCheque.id, montant: pourCheque.reste }], ecarts: [], ecartExcedent: 0,
    };
    const cheque = (await invoquer(page, "creer_reglement", { saisie: saisieCheque })).ok;
    verifier("chèque enregistré", !!cheque);
    await page.aller("/cheques");
    await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('7777001')`, { delai: 8000 });
    await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find((tr) => tr.textContent.includes('7777001')).querySelector('input[type=checkbox]').click()`);
    await page.attendre(`document.querySelector('[data-action="remettre-selection"]')`);
    await page.cliquer('[data-action="remettre-selection"]');
    await page.attendre(`location.pathname === '/remises-cheques/nouvelle' && document.querySelector('[data-cheque="7777001"] input[type=checkbox]')?.checked`, { delai: 8000 });
    verifier("chèque coché sur le nouveau bordereau", (await page.texte('[data-remise="selection"]')).startsWith("1 chèque"), await page.texte('[data-remise="selection"]'));
    await viderNotifications(page);
    await page.cliquer('[data-formulaire="remise"] [data-action="enregistrer"]');
    await page.attendre(`/^\\/remises-cheques\\/\\d+$/.test(location.pathname) && document.querySelector('[data-action="valider-remise"]')`, { delai: 8000 });
    await page.cliquer('[data-action="apercu"]');
    await page.attendre(`document.querySelector('[data-apercu="cadre"]')`, { delai: 15000 }).then(
      () => verifier("aperçu du bordereau en préparation", true),
      (err) => verifier("aperçu du bordereau en préparation", false, err.message),
    );
    await page.cliquer('[data-apercu="fermer"]');
    await pause(300);
    await page.cliquer('[data-action="valider-remise"]');
    await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
    await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
    await page.attendre(`document.querySelector('[data-remise="validee"]')`, { delai: 15000 }).then(
      () => verifier("remise validée", true),
      (err) => verifier("remise validée", false, err.message),
    );
    const titreRemise = await page.texte("app-page-header h1");
    verifier("bordereau numéroté à la validation", /Remise de chèques RC\d{4}-\d{4}/.test(titreRemise), titreRemise);
    await capture("remise-cheques");

    await page.aller(`/encaissements/${cheque.id}`);
    await page.attendre(`document.querySelector('[data-reglement="depose"]')`, { delai: 8000 });
    verifier("chèque remis : il ne se modifie plus", await page.js(`document.querySelector('#reglement-montant').disabled`));
    await page.cliquer('[data-action="rejeter"]');
    await page.attendre(`document.querySelector('[data-transition="rejeter"]')`);
    await page.saisir('[data-transition="rejeter"] input[name="motifRejet"]', "Sans provision");
    await viderNotifications(page);
    await page.cliquer('[data-action="confirmer-rejet"]');
    await page.attendre(`document.querySelector('[data-reglement="rejete"]')`, { delai: 8000 }).then(
      () => verifier("chèque rejeté", true),
      (err) => verifier("chèque rejeté", false, err.message),
    );
    const facture = (await invoquer(page, "lire_document_vente", { id: pourCheque.documentId })).ok;
    verifier("la facture redevient due après le rejet", facture.paiement?.reste >= pourCheque.reste, JSON.stringify(facture.paiement)?.slice(0, 120));
  }

  // --- Reçu de paiement --------------------------------------------------------------
  const reglements = (await invoquer(page, "lister_reglements", { clientId: null, moyen: null })).ok;
  const valable = reglements.find((r) => !r.rejete);
  if (valable) {
    await page.aller(`/encaissements/${valable.id}`);
    await page.attendre(`document.querySelector('[data-action="recu"]')`, { delai: 8000 });
    await page.cliquer('[data-action="recu"]');
    await page.attendre(`document.querySelector('[data-apercu="cadre"]')`, { delai: 15000 }).then(
      () => verifier("reçu de paiement en PDF", true),
      (err) => verifier("reçu de paiement en PDF", false, err.message),
    );
    await page.cliquer('[data-apercu="fermer"]');
  }

  // --- Corriger puis annuler un règlement (conformité anti-fraude) -------------------------
  const pourCorriger = (await ouvertes(page)).find((x) => x.nature === "net" && x.reste >= 300);
  verifier("une échéance pour la correction", !!pourCorriger);
  if (pourCorriger) {
    const faux = (await invoquer(page, "creer_reglement", {
      saisie: {
        clientId: pourCorriger.clientId, date: iso(), moyen: "virement", montant: 100, banqueId: null, reference: "ERREUR-SAISIE", tireur: null,
        banqueEmettrice: null, deposerApresLe: null, documentLieId: null, remarque: null,
        affectations: [{ echeanceId: pourCorriger.id, montant: 100 }], ecarts: [], ecartExcedent: 0,
      },
    })).ok;
    verifier("règlement mal saisi enregistré", !!faux);
    verifier("un règlement ne se supprime plus", !!(await invoquer(page, "supprimer_reglement", { id: faux.id })).erreur);
    await page.aller(`/encaissements/${faux.id}`);
    await page.attendre(`document.querySelector('[data-action="corriger"]')`, { delai: 8000 });
    verifier("ce qui a été reçu est figé", await page.js(`document.querySelector('#reglement-montant').disabled && !!document.querySelector('[data-reglement="fige"]')`));
    await page.cliquer('[data-action="corriger"]');
    await page.attendre(`document.querySelector('[data-transition="corriger"]') && !document.querySelector('#reglement-montant').disabled`);
    await page.saisir("#reglement-montant", saisie(200));
    await page.saisir(`[data-affecter="${pourCorriger.numero}-net"]`, saisie(200));
    await pause(200);
    await viderNotifications(page);
    await page.cliquer('[data-action="enregistrer-correction"]');
    await page.attendre(`document.querySelector('app-notifications [data-type="erreur"]')`, { delai: 8000 });
    verifier("correction sans motif refusée", (await page.js(`location.pathname`)) === `/encaissements/${faux.id}`);
    await page.saisir('[data-transition="corriger"] input[name="motifCorrection"]', "Montant mal saisi");
    await viderNotifications(page);
    await page.cliquer('[data-action="enregistrer-correction"]');
    await page.attendre(`location.pathname !== '/encaissements/${faux.id}' && document.querySelector('[data-reglement="corrige"]')`, { delai: 8000 }).then(
      () => verifier("corrigé : un nouveau règlement cite l'ancien", true),
      (err) => verifier("corrigé : un nouveau règlement cite l'ancien", false, err.message),
    );
    await capture("reglement-corrige");
    const nouveauId = Number((await page.js(`location.pathname`)).split("/").pop());
    const ancien = (await invoquer(page, "lire_reglement", { id: faux.id })).ok;
    verifier(
      "l'ancien est annulé, avec son motif et son remplaçant",
      ancien?.annule && ancien.motifRejet === "Montant mal saisi" && ancien.remplaceParId === nouveauId,
      JSON.stringify(ancien)?.slice(0, 200),
    );
    const nouveau = (await invoquer(page, "lire_reglement", { id: nouveauId })).ok;
    verifier("le nouveau a son numéro et le bon montant", nouveau?.montant === 200 && nouveau.numero !== faux.numero && nouveau.remplaceId === faux.id);

    // Annulé (saisi deux fois) : le motif est demandé, la facture redevient due.
    await page.cliquer('[data-action="annuler-reglement"]');
    await page.attendre(`document.querySelector('dialog[open] [data-confirmation="motif"]')`);
    verifier("l'annulation attend son motif", await page.js(`document.querySelector('dialog[open] [data-confirmation="confirmer"]').disabled`));
    await page.saisir('dialog[open] [data-confirmation="motif"]', "Saisi deux fois");
    await viderNotifications(page);
    await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
    await page.attendre(`document.querySelector('[data-reglement="annule"]')`, { delai: 8000 }).then(
      () => verifier("règlement annulé, avec son bandeau", true),
      (err) => verifier("règlement annulé, avec son bandeau", false, err.message),
    );
    const due = (await ouvertes(page)).find((x) => x.id === pourCorriger.id);
    verifier("la facture est de nouveau due", due?.reste === pourCorriger.reste, JSON.stringify(due));
    // La liste garde les deux, sous « Annulés ».
    await page.aller("/encaissements");
    await page.attendre(`document.querySelector('[data-onglet="annules"]')`, { delai: 8000 });
    await page.cliquer('[data-onglet="annules"]');
    await page.attendre(`document.querySelectorAll('app-liste tbody [data-etat-reglement="annule"]').length >= 2`, { delai: 8000 }).then(
      () => verifier("les deux règlements annulés restent dans la liste", true),
      (err) => verifier("les deux règlements annulés restent dans la liste", false, err.message),
    );
  }

  // --- Remboursement d'un trop-perçu ---------------------------------------------------
  const clientTrop = (await invoquer(page, "lister_documents_vente", { typeDocument: "facture" })).ok.find((f) => f.etat === "emis")?.clientId;
  const trop = (await invoquer(page, "creer_reglement", {
    saisie: {
      clientId: clientTrop, date: iso(), moyen: "virement", montant: 2_500, banqueId: null, reference: "TROP-PERCU", tireur: null,
      banqueEmettrice: null, deposerApresLe: null, documentLieId: null, remarque: null, affectations: [], ecarts: [], ecartExcedent: 0,
    },
  })).ok;
  verifier("trop-perçu enregistré", !!trop);
  if (trop) {
    await page.aller(`/remboursements/a-faire?reglement=${trop.id}`, { strict: false });
    await page.attendre(`document.querySelector('[data-formulaire="remboursement"] input[name="montant"]')?.value === '25'`, { delai: 8000 });
    await page.saisir('[data-formulaire="remboursement"] input[name="reference"]', "0000099");
    await viderNotifications(page);
    await page.cliquer('[data-action="enregistrer-remboursement"]');
    await page.attendre(`!document.querySelector('[data-formulaire="remboursement"]') && !document.querySelector('[data-credit="${trop.numero}"]')`, { delai: 8000 }).then(
      () => verifier("trop-perçu remboursé", true),
      (err) => verifier("trop-perçu remboursé", false, err.message),
    );
    await page.aller("/remboursements");
    await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes(${JSON.stringify(trop.numero)})`, { delai: 8000 }).then(
      () => verifier("remboursement listé", true),
      (err) => verifier("remboursement listé", false, err.message),
    );

    // Annulé (fait par erreur) : il reste dans la liste, le trop-perçu redevient un crédit libre.
    await page.js(`[...document.querySelectorAll('app-liste tbody tr')]
      .find((tr) => tr.textContent.includes(${JSON.stringify(trop.numero)}))
      .querySelector('button[aria-label^="Actions pour"]').click()`);
    await page.attendre(`document.querySelector('[data-action="annuler-remboursement"]')`);
    await page.cliquer('[data-action="annuler-remboursement"]');
    await page.attendre(`document.querySelector('dialog[open] [data-confirmation="motif"]')`);
    await page.saisir('dialog[open] [data-confirmation="motif"]', "Virement jamais parti");
    await viderNotifications(page);
    await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
    await page.attendre(`!document.querySelector('app-liste tbody')?.textContent.includes(${JSON.stringify(trop.numero)})`, { delai: 8000 }).then(
      () => verifier("remboursement annulé, hors de « En vigueur »", true),
      (err) => verifier("remboursement annulé, hors de « En vigueur »", false, err.message),
    );
    const credits = (await invoquer(page, "lister_credits_clients", { clientId: clientTrop })).ok;
    verifier("le trop-perçu est de nouveau libre", credits.some((c) => c.numero === trop.numero && c.libre === 2_500), JSON.stringify(credits).slice(0, 200));
  }

  // --- Liste des encaissements --------------------------------------------------------
  await page.aller("/encaissements");
  await page.attendre(`document.querySelectorAll('app-liste tbody a[data-reglement-lien]').length > 0`, { delai: 8000 });
  const nombre = await page.js(`document.querySelectorAll('app-liste tbody a[data-reglement-lien]').length`);
  verifier("encaissements listés", nombre >= 3, String(nombre));
  verifier("acompte signalé dans la liste", (await page.textes("app-liste tbody td")).some((t) => t.includes("Acompte sur")));
}
