// Comptabilité, étape 10D (docs/comptabilite.md) : lettrage et validation.
// - une facture payée se lettre d'elle-même (code AA, « auto ») ;
// - deux écritures saisies se lettrent à la main, se délettrent, puis « par montant » ;
// - validation jusqu'à hier : aperçu par journal, concordance (une écriture sur 411 fait un
//   écart), confirmation, numéros définitifs, verrouillage, plus de « Modifier » ;
// - Préférences › Exercice : écritures validées et dernier numéro.
import { pause } from "../cdp.mjs";

const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);
const iso = (d = new Date()) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
const hier = () => iso(new Date(Date.now() - 24 * 3600 * 1000));

/** Valeur d'un champ et événement `change`. */
const changer = (page, selecteur, valeur) =>
  page.js(`(() => { const el = document.querySelector(${JSON.stringify(selecteur)}); el.value = ${JSON.stringify(valeur)}; el.dispatchEvent(new Event('change', { bubbles: true })); })()`);

/** Coche la case de la ligne dont la pièce est `piece`. */
const cocher = (page, piece) => page.js(`document.querySelector('tr[data-ligne-lettrage=${JSON.stringify(piece)}] input[type=checkbox]').click()`);

/** Codes de lettrage affichés, par pièce. */
const codes = (page) =>
  page.js(`Object.fromEntries([...document.querySelectorAll('tr[data-ligne-lettrage]')].map((tr) => [tr.dataset.ligneLettrage, tr.querySelector('[data-code]').dataset.code]))`);

/** Une écriture d'opérations diverses saisie, datée d'hier. */
async function od(page, piece, lignes) {
  const r = await invoquer(page, "creer_ecritures", { ecritures: [{ journal: "OD", date: hier(), pieceRef: piece, libelle: `Pièce ${piece}`, lignes }] });
  if (!r.ok) throw new Error(`écriture ${piece} : ${JSON.stringify(r.erreur)}`);
  return r.ok[0];
}

const ligne = (compte, debit, credit, clientId = null) => ({ compte, clientId, fournisseurId: null, libelle: "", debit, credit, echeance: null });

export default async function (page, { verifier, capture }) {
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

  // --- Une facture payée : lettrée d'elle-même --------------------------------------------------
  const t20 = ((await invoquer(page, "lister_taux_tva")).ok ?? []).find((t) => t.taux === 2000)?.id;
  const client = (
    await invoquer(page, "creer_client", {
      client: { type: "particulier", nom: "Lettrage", prenom: "Lucie", adresse: { id: null, type: "facturation", libelle: null, destinataire: null, ligne1: "4 rue des Lettres", ligne2: null, codePostal: "69004", ville: "Lyon", pays: null, parDefaut: true } },
    })
  ).ok;
  const saisie = (await invoquer(page, "preparer_document_vente", { typeDocument: "facture", clientId: client?.id, depuis: null })).ok;
  saisie.lignes = [
    { id: null, type: "libre", articleId: null, code: null, designation: "Pose de lambris", description: null, unite: "h", nature: null, quantite: 1_000, prixUnitaire: 1_000_000, remise: 0, tauxTvaId: t20, coutUnitaire: null, avancement: null },
  ];
  const brouillon = await invoquer(page, "creer_document_vente", { saisie });
  const f = (await invoquer(page, "emettre_document_vente", { id: brouillon.ok?.id, date: null })).ok;
  if (!f) throw new Error(`facture non émise : ${JSON.stringify(brouillon.erreur)}`);
  const e = ((await invoquer(page, "lister_echeances_ouvertes", { clientId: client.id, saufReglement: null })).ok ?? []).find((x) => x.documentId === f.id && x.nature === "net");
  await invoquer(page, "creer_reglement", {
    saisie: {
      clientId: client.id, date: f.date, moyen: "virement", montant: e.reste, banqueId: null, reference: "VIR-LET", tireur: null,
      banqueEmettrice: null, deposerApresLe: null, documentLieId: null, remarque: null,
      affectations: [{ echeanceId: e.id, montant: e.reste }], ecarts: [], ecartExcedent: 0,
    },
  });
  await page.aller(`/lettrage?compte=411&client=${client.id}`, { strict: false });
  await page.attendre(`document.querySelector('[data-champ="tiers"]')?.value.startsWith(${JSON.stringify(client.code)})`, { delai: 8000 });
  await page.cliquer('[data-vue="toutes"]');
  await page.attendre(`document.querySelectorAll('tr[data-ligne-lettrage]').length >= 2`, { delai: 8000 });
  const auto = await codes(page);
  verifier("facture et règlement lettrés AA", auto[f.numero] === "AA" && Object.values(auto).filter((c) => c === "AA").length === 2, JSON.stringify(auto));
  verifier("lettrage automatique signalé", (await page.texte(`tr[data-ligne-lettrage="${f.numero}"] [data-code]`)).includes("auto"));

  // --- Deux écritures saisies : lettrer, délettrer, par montant ---------------------------------
  await od(page, "PEN-E2E", [ligne("411", 4_000, 0, client.id), ligne("7631", 0, 4_000)]);
  await od(page, "VIR-PEN-E2E", [ligne("512", 4_000, 0), ligne("411", 0, 4_000, client.id)]);
  await page.cliquer('[data-vue="a_lettrer"]');
  await page.attendre(`document.querySelector('tr[data-ligne-lettrage="PEN-E2E"]') && document.querySelector('tr[data-ligne-lettrage="VIR-PEN-E2E"]')`, { delai: 8000 }).then(
    () => verifier("à lettrer : les deux écritures saisies", true),
    (err) => verifier("à lettrer : les deux écritures saisies", false, err.message),
  );
  verifier("la facture lettrée n'est plus à lettrer", !(await page.js(`!!document.querySelector('tr[data-ligne-lettrage=${JSON.stringify(f.numero)}]')`)));
  await cocher(page, "PEN-E2E");
  await cocher(page, "VIR-PEN-E2E");
  await pause(200);
  verifier("la sélection se solde", (await page.texte('[data-lettrage="ecart"]')) === "se soldent", await page.texte('[data-lettrage="ecart"]'));
  await capture("selection");
  await page.cliquer('[data-action="lettrer"]');
  await page.attendre(`!document.querySelector('tr[data-ligne-lettrage="PEN-E2E"]')`, { delai: 8000 }).then(
    () => verifier("« Lettrer » : les deux lignes lettrées", true),
    async (err) => verifier("« Lettrer » : les deux lignes lettrées", false, (await page.texte('[data-lettrage="erreur"]')) ?? err.message),
  );
  await page.cliquer('[data-vue="toutes"]');
  await page.attendre(`document.querySelector('tr[data-ligne-lettrage="PEN-E2E"]')`, { delai: 8000 });
  const manuels = await codes(page);
  verifier("code AB pour la pénalité et son paiement", manuels["PEN-E2E"] === "AB" && manuels["VIR-PEN-E2E"] === "AB", JSON.stringify(manuels));
  await cocher(page, "PEN-E2E");
  await page.cliquer('[data-action="delettrer"]');
  await page.attendre(`document.querySelector('tr[data-ligne-lettrage="PEN-E2E"] [data-code]')?.dataset.code === ''`, { delai: 8000 }).then(
    () => verifier("« Délettrer »", true),
    (err) => verifier("« Délettrer »", false, err.message),
  );
  await page.cliquer('[data-action="lettrer-par-montant"]');
  await page.attendre(`document.querySelector('tr[data-ligne-lettrage="PEN-E2E"] [data-code]')?.dataset.code !== ''`, { delai: 8000 }).then(
    () => verifier("« Lettrer par montant » les relettre", true),
    (err) => verifier("« Lettrer par montant » les relettre", false, err.message),
  );
  await capture("lettrage");

  // Une écriture sur 411 sans contrepartie : le compte du client ne concorde plus.
  const ecart = await od(page, "OD-ECART-E2E", [ligne("411", 2_500, 0, client.id), ligne("7631", 0, 2_500)]);

  // --- Validation jusqu'à hier ------------------------------------------------------------------
  await page.aller("/validation-ecritures");
  await page.attendre(`document.querySelector('[data-champ="jusquAu"]')?.value && document.querySelector('[data-validation="journaux"]')`, { delai: 15000 });
  await changer(page, '[data-champ="jusquAu"]', hier());
  await page.attendre(`document.querySelector('[data-validation="journaux"] [data-journal="OD"]')`, { delai: 15000 }).then(
    () => verifier("aperçu : le journal OD à valider", true),
    (err) => verifier("aperçu : le journal OD à valider", false, err.message),
  );
  const bloquantes = await page.texte('[data-validation="bloquantes"]');
  verifier("rien ne bloque la validation", !bloquantes, bloquantes ?? "");
  verifier("concordance : l'écart du client", await page.js(`!!document.querySelector('[data-ecart=${JSON.stringify(client.code)}]')`));
  verifier("« Verrouiller la période » coché par défaut", await page.js(`document.querySelector('[data-champ="verrouiller"]').checked`));
  await capture("apercu");
  await page.cliquer('[data-action="valider-ecritures"]');
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  verifier("confirmation : définitive, sauvegarde, écart signalé", /définitive/.test(await page.texte("dialog[open]")) && /ne concorde/.test(await page.texte("dialog[open]")));
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await page.attendre(`document.querySelector('[data-validation="bilan"]')`, { delai: 20000 }).then(
    () => verifier("écritures validées", true),
    async (err) => verifier("écritures validées", false, (await page.texte('[data-validation="erreur"]')) ?? err.message),
  );
  verifier("sauvegarde faite juste avant", (await page.texte('[data-validation="bilan"]')).includes("Sauvegarde"));
  const lue = (await invoquer(page, "lire_ecriture", { id: ecart })).ok;
  verifier("numéro définitif et date de validation", !!lue?.validee && /^\d{6}$/.test(lue?.numero ?? ""), JSON.stringify({ numero: lue?.numero, validee: lue?.validee }));
  const p = (await invoquer(page, "lire_parametres_compta")).ok;
  verifier("verrouillée jusqu'à hier", p?.dateVerrouillage === hier(), p?.dateVerrouillage);
  const refus = await invoquer(page, "creer_ecritures", { ecritures: [{ journal: "OD", date: hier(), pieceRef: "TROP-TARD", libelle: "Trop tard", lignes: [ligne("627", 100, 0), ligne("512", 0, 100)] }] });
  verifier("plus rien ne se date d'hier", JSON.stringify(refus.erreur ?? "").includes("validée jusqu"), JSON.stringify(refus));
  await page.aller(`/ecritures/${ecart}`);
  await page.attendre(`document.querySelector('[data-ecriture="etat"]')?.textContent.includes('Validée')`, { delai: 8000 }).then(
    () => verifier("fiche : « Validée », sans « Modifier »", true),
    (err) => verifier("fiche : « Validée », sans « Modifier »", false, err.message),
  );
  verifier("pas de « Modifier » sur une écriture validée", !(await page.js(`!!document.querySelector('[data-action="modifier-ecriture"]')`)));
  await capture("validee");

  // --- Préférences › Exercice -------------------------------------------------------------------
  await page.aller("/parametres/exercice");
  await page.attendre(`document.querySelector('[data-exercices="liste"] tbody tr')`, { delai: 8000 });
  const validees = await page.js(
    `[...document.querySelectorAll('[data-exercices="liste"] tbody tr')].some((tr) => Number(tr.cells[3]?.textContent.trim()) > 0 && /^\\d{6}$/.test(tr.cells[4]?.textContent.trim()))`,
  );
  verifier("exercice : écritures validées et dernier numéro", validees);
  verifier("exercice : date de verrouillage", !!(await page.texte('[data-exercices="verrou"]')));
}
