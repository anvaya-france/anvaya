// Comptabilité, étape 10B (docs/comptabilite.md) : achats et paiements fournisseurs.
// - une prestation enregistrée : 604, TVA en attente (44564), 401 du fournisseur, sur sa fiche ;
// - payée par virement : 401 / banque sur la fiche du paiement ; la TVA du mois passe en 44566 ;
// - fournisseur qui a opté pour les débits (case de sa fiche) : sa TVA se déduit à la facture ;
// - catégorie comptable : le taux de la TVA autoliquidée.
import { pause } from "../cdp.mjs";

const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);
// Date du jour locale, comme celle de l'application (`toISOString` donne la date UTC : la veille
// entre minuit et 1 h du matin, heure de Paris).
const iso = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Comptes des lignes de la carte « Écriture comptable » affichée. */
const comptesCarte = (page) =>
  page.js(`[...document.querySelectorAll('[data-ecritures-source] tr[data-ecriture-compte]')].map((tr) => tr.getAttribute('data-ecriture-compte'))`);

/** Facture fournisseur en saisie rapide, enregistrée. */
async function achat(page, fournisseurId, numeroFournisseur, ht, compte, t20) {
  const d = await invoquer(page, "creer_document_achat", {
    saisie: { type: "facture_fournisseur", fournisseurId, date: iso(), numeroFournisseur, lignes: [{ type: "libre", designation: "Prestation", montant: ht, tauxTvaId: t20, compteAchat: compte }] },
  });
  const e = await invoquer(page, "enregistrer_facture_achat", { id: d.ok?.id });
  if (!e.ok) throw new Error(`facture fournisseur non enregistrée : ${JSON.stringify(d.erreur ?? e.erreur)}`);
  return e.ok;
}

export default async function (page, { verifier, capture }) {
  const t20 = ((await invoquer(page, "lister_taux_tva")).ok ?? []).find((t) => t.taux === 2000)?.id;
  let banque = ((await invoquer(page, "lister_banques")).ok ?? []).find((b) => b.actif);
  if (!banque) {
    const id = (
      await invoquer(page, "enregistrer_banque", {
        banque: { id: null, nom: "Banque des Achats", domiciliation: null, iban: "FR7630006000011234567890189", bic: "AGRIFRPP", compte: null, journal: null, parDefaut: true, actif: true, formatSepa: "pain.001.001.09" },
        creerCompte: true,
      })
    ).ok;
    banque = { id };
  }

  // --- Une prestation enregistrée : sa TVA attend le paiement ----------------------------------
  const etudes = (await invoquer(page, "creer_fournisseur", { fournisseur: { raisonSociale: "Bureau d'études Compta" } })).ok;
  const f = await achat(page, etudes.id, "BE-2026-1", 50_000, "604", t20);
  await page.aller(`/factures-fournisseurs/${f.id}`);
  await page.attendre(`document.querySelector('[data-ecritures-source] tr[data-ecriture-compte]')`, { delai: 8000 }).then(
    () => verifier("fiche de la facture fournisseur : son écriture", true),
    (e) => verifier("fiche de la facture fournisseur : son écriture", false, e.message),
  );
  verifier("604, TVA en attente (44564), 401", JSON.stringify(await comptesCarte(page)) === JSON.stringify(["604", "44564", "401"]), JSON.stringify(await comptesCarte(page)));
  await capture("facture-fournisseur");

  // --- Payée par virement : 401 / banque ; la TVA du mois passe en 44566 -----------------------
  const echeances = (await invoquer(page, "echeances_fournisseurs_ouvertes", { fournisseurId: etudes.id })).ok ?? [];
  const e = echeances.find((x) => x.documentId === f.id);
  const r = await invoquer(page, "payer_fournisseur", {
    saisie: { fournisseurId: etudes.id, date: iso(), moyen: "virement", montant: 60_000, banqueId: banque.id, reference: "VIR-1", affectations: [{ echeanceId: e?.id, montant: 60_000 }], avoirs: [] },
  });
  const paiement = r.ok?.paiement;
  verifier("paiement enregistré", !!paiement?.id, JSON.stringify(r.erreur));
  await page.aller(`/paiements-fournisseurs/${paiement.id}`);
  await page.attendre(`document.querySelector('[data-ecritures-source] tr[data-ecriture-compte]')`, { delai: 8000 });
  const comptes = await comptesCarte(page);
  verifier("paiement : 401 au débit, la banque au crédit", comptes.length === 2 && comptes[0] === "401" && comptes[1].startsWith("51"), JSON.stringify(comptes));
  await page.aller("/ecritures");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('TVA sur décaissements')`, { delai: 8000 }).then(
    () => verifier("TVA sur décaissements du mois", true),
    (err) => verifier("TVA sur décaissements du mois", false, err.message),
  );
  verifier("journal des achats dans les filtres", await page.js(`[...document.querySelectorAll('app-liste [role=tab], app-liste button')].some((b) => b.textContent.trim().startsWith('HA'))`));
  await capture("ecritures");

  // --- Un fournisseur qui a opté pour les débits (case de sa fiche) ----------------------------
  await page.aller("/fournisseurs/nouveau");
  await page.attendre(`document.querySelector('#raisonSociale') && document.querySelector('#tvaSurDebits')`, { delai: 8000 });
  await page.saisir("#raisonSociale", "Maintenance sur débits");
  await page.cliquer("#tvaSurDebits");
  await page.cliquer('button[type="submit"]');
  await page.attendre(`location.pathname === '/fournisseurs'`, { delai: 8000 }).catch(() => {});
  await pause(300);
  const fournisseurs = (await invoquer(page, "lister_fournisseurs", { inclureArchives: false })).ok ?? [];
  const debits = fournisseurs.find((x) => x.raisonSociale === "Maintenance sur débits");
  const fiche = debits ? (await invoquer(page, "lire_fournisseur", { id: debits.id })).ok : null;
  verifier("option pour les débits enregistrée sur la fiche", fiche?.tvaSurDebits === true, JSON.stringify(fiche?.tvaSurDebits));
  if (debits) {
    const g = await achat(page, debits.id, "MD-1", 20_000, "6156", t20);
    await page.aller(`/factures-fournisseurs/${g.id}`);
    await page.attendre(`document.querySelector('[data-ecritures-source] tr[data-ecriture-compte]')`, { delai: 8000 });
    const c = await comptesCarte(page);
    verifier("sur les débits : TVA déductible tout de suite (44566), rien en attente", c.includes("44566") && !c.includes("44564"), JSON.stringify(c));
  }

  // --- Catégorie comptable : taux de la TVA autoliquidée ---------------------------------------
  const categories = (await invoquer(page, "lister_categories_comptables")).ok ?? [];
  verifier("Union européenne : TVA autoliquidée à 20 % par défaut", categories.find((k) => k.categorieTva === "K")?.tauxAutoliquidation === 2000, JSON.stringify(categories.map((k) => [k.nom, k.tauxAutoliquidation])));
  await page.aller("/structure/categories-comptables");
  await page.attendre(`document.querySelector('app-liste tbody tr')`, { delai: 8000 });
  await page.cliquer('[aria-label="Actions pour Union européenne"]');
  await page.attendre(`document.querySelector('[data-action="modifier"]')`, { delai: 5000 });
  await page.cliquer('[data-action="modifier"]');
  await page.attendre(`document.querySelector('#categorie-taux-autoliquidation')`, { delai: 5000 }).then(
    async () => verifier("champ du taux d'autoliquidation", (await page.js(`document.querySelector('#categorie-taux-autoliquidation').value`)) === "20"),
    (err) => verifier("champ du taux d'autoliquidation", false, err.message),
  );
  await capture("categorie");
}
