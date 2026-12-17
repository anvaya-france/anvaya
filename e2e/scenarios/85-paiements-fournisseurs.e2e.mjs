// Paiements fournisseurs (étape 7D) : « Factures fournisseurs à payer », une facture cochée puis
// « Payer la sélection… » par chèque, l'avoir du fournisseur déduit d'abord ; « Débité le » ;
// deux factures de deux fournisseurs par « Virement SEPA… » : le fichier pain.001 enregistré puis
// relu, le virement marqué exporté ; compte du fournisseur soldé ; remboursement reçu sur un
// avoir. Le scénario crée ses données : une banque et deux fournisseurs avec leur IBAN, leurs
// factures et avoirs enregistrés.
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { pause } from "../cdp.mjs";

const annee = String(new Date().getFullYear());
const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();
const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);
// Date du jour locale, comme celle de l'application (`toISOString` donne la date UTC : la veille
// entre minuit et 1 h du matin, heure de Paris).
const iso = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Facture (ou avoir) fournisseur en saisie rapide, enregistrée : `ht` en centimes, TVA 20 %. */
async function piece(page, type, fournisseurId, numeroFournisseur, ht, t20) {
  const d = (
    await invoquer(page, "creer_document_achat", {
      saisie: { type, fournisseurId, date: iso(), numeroFournisseur, lignes: [{ type: "libre", designation: "Fournitures", montant: ht, tauxTvaId: t20 }] },
    })
  ).ok;
  return (await invoquer(page, "enregistrer_facture_achat", { id: d?.id })).ok;
}

async function donnees(page) {
  // Joué seul, le scénario part d'une base sans société (l'assistant de démarrage la remplit sinon) :
  // le fichier de virement porte le nom de l'entreprise.
  const societe = (await invoquer(page, "lire_societe")).ok;
  if (societe && !societe.raisonSociale?.trim()) await invoquer(page, "enregistrer_societe", { societe: { ...societe, raisonSociale: "Atelier des Achats" } });
  const t20 = ((await invoquer(page, "lister_taux_tva")).ok ?? []).find((t) => t.taux === 2000)?.id;
  const banque = (
    await invoquer(page, "enregistrer_banque", {
      banque: { id: null, nom: "Banque des Achats", domiciliation: null, iban: "FR7630006000011234567890189", bic: "AGRIFRPP", compte: null, journal: null, parDefaut: false, actif: true, formatSepa: "pain.001.001.09" },
      creerCompte: true,
    })
  ).ok;
  const fournisseur = async (raisonSociale, iban) => (await invoquer(page, "creer_fournisseur", { fournisseur: { raisonSociale, iban } })).ok;
  const menuiseries = await fournisseur("Menuiseries Payées", "FR1420041010050500013M02606");
  const visserie = await fournisseur("Visserie Express", "DE89370400440532013000");
  const f1 = await piece(page, "facture_fournisseur", menuiseries?.id, "MP-2026-1", 100_000, t20); // 1 200,00 € TTC
  const f2 = await piece(page, "facture_fournisseur", menuiseries?.id, "MP-2026-2", 50_000, t20); // 600,00 € TTC
  const av = await piece(page, "avoir_fournisseur", menuiseries?.id, "MP-AV-9", 10_000, t20); // 120,00 € TTC
  const f3 = await piece(page, "facture_fournisseur", visserie?.id, "VX-77", 20_000, t20); // 240,00 € TTC
  const av2 = await piece(page, "avoir_fournisseur", visserie?.id, "VX-AV-1", 5_000, t20); // 60,00 € TTC
  return { banque, menuiseries, visserie, f1, f2, av, f3, av2 };
}

/** Coche les lignes de la liste qui contiennent ces textes (recherche vidée). */
async function cocher(page, textes) {
  await page.saisir('[data-liste="recherche"]', "");
  for (const texte of textes) {
    await page.attendre(`[...document.querySelectorAll('app-liste tbody tr')].some((tr) => tr.textContent.includes(${JSON.stringify(texte)}))`, { delai: 8000 });
    await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find((tr) => tr.textContent.includes(${JSON.stringify(texte)})).querySelector('input[type=checkbox]').click()`);
  }
}

export default async function (page, { verifier, capture, dossierDonnees }) {
  const d = await donnees(page);
  verifier(
    "données : banque, deux fournisseurs, factures et avoirs enregistrés",
    !!d.banque && [d.f1, d.f2, d.av, d.f3, d.av2].every((x) => x?.etat === "enregistree"),
    JSON.stringify([d.f1, d.f2, d.av, d.f3, d.av2].map((x) => x?.etat)),
  );

  // 1. Factures fournisseurs à payer : MP-2026-1 cochée, « Payer la sélection… »
  await page.aller("/factures-fournisseurs-a-payer");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('MP-2026-1')`, { delai: 8000 }).then(
    () => verifier("la facture enregistrée est à payer", true),
    (e) => verifier("la facture enregistrée est à payer", false, e.message),
  );
  await capture("a-payer");
  await cocher(page, ["MP-2026-1"]);
  await page.cliquer('[data-action="payer_selection"]');
  await page.attendre(`location.pathname === '/paiements-fournisseurs/nouveau' && document.querySelector('[data-avoir="MP-AV-9"]')`, { delai: 8000 }).then(
    () => verifier("le formulaire de paiement propose l'avoir du fournisseur", true),
    (e) => verifier("le formulaire de paiement propose l'avoir du fournisseur", false, e.message),
  );
  verifier("l'avoir est déduit d'office", await page.js(`document.querySelector('[data-avoir="MP-AV-9"]').checked`));
  verifier("1 200,00 € − 120,00 € : paiement de 1 080,00 €", espaces(await page.texte('[data-paiement="montant"]')) === "1 080,00 €", await page.texte('[data-paiement="montant"]'));
  await page.choisir('[data-paiement="moyen"]', "Chèque");
  await page.saisir('[data-paiement="reference"]', "0004567");
  await capture("paiement");
  await page.cliquer('[data-paiement="enregistrer"]');
  await page.attendre(`/^\\/paiements-fournisseurs\\/\\d+$/.test(location.pathname) && document.querySelector('[data-paiement="numero"]')`, { delai: 8000 }).then(
    () => verifier("paiement enregistré", true),
    async (e) => verifier("paiement enregistré", false, (await page.texte('[data-paiement="erreur"]')) ?? e.message),
  );
  verifier("numéroté PF…", espaces(await page.texte('[data-paiement="numero"]')).startsWith(`PF${annee}-`), await page.texte('[data-paiement="numero"]'));
  const affectations = espaces(await page.texte('[data-paiement="affectations"]'));
  verifier("il règle MP-2026-1, l'avoir déduit", affectations.includes("MP-2026-1") && affectations.includes("déduit") && affectations.includes("1 080,00 €"), affectations);
  verifier("chèque pas encore débité", espaces(await page.texte('[data-paiement="debite"]')).includes("pas encore"));

  // « Débité le » : le chèque est passé sur le compte
  await page.cliquer('[data-action="debite_le"]');
  await page.attendre(`document.querySelector('[data-paiement="debit"]')`);
  await page.cliquer('[data-paiement="debit"] button[type=submit]');
  await page.attendre(`!document.querySelector('[data-paiement="debit"]') && !document.querySelector('[data-paiement="debite"]').textContent.includes('pas encore')`, { delai: 8000 }).then(
    () => verifier("« Débité le » enregistré", true),
    (e) => verifier("« Débité le » enregistré", false, e.message),
  );
  await page.aller(`/factures-fournisseurs/${d.f1.id}`);
  await page.attendre(`document.querySelector('[data-achat="reste"]')`, { delai: 8000 });
  verifier("la facture est payée", espaces(await page.texte('[data-achat="reste"]')) === "0,00 €", await page.texte('[data-achat="reste"]'));
  verifier("une facture payée ne se rouvre plus", !(await page.js(`!!document.querySelector('[data-action="rouvrir"]')`)));

  // 2. Virement SEPA : MP-2026-2 et VX-77, deux fournisseurs, un fichier
  await page.aller("/factures-fournisseurs-a-payer");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('VX-77')`, { delai: 8000 });
  await cocher(page, ["MP-2026-2", "VX-77"]);
  await page.cliquer('[data-action="virement_sepa"]');
  await page.attendre(`document.querySelector('[data-a-payer="virement"]')`);
  await page.choisir('[data-virement="banque"]', "Banque des Achats");
  await page.cliquer('[data-action="preparer_virement"]');
  await page.attendre(`/^\\/virements-sepa\\/\\d+$/.test(location.pathname) && document.querySelector('[data-virement="numero"]')`, { delai: 8000 }).then(
    () => verifier("virement SEPA préparé", true),
    async (e) => verifier("virement SEPA préparé", false, (await page.texte('[data-a-payer="erreur"]')) ?? e.message),
  );
  verifier("deux paiements, 840,00 €", espaces(await page.texte('[data-virement="total"]')) === "840,00 €" && (await page.textes('[data-virement="paiements"] tbody tr')).length === 2, await page.texte('[data-virement="total"]'));
  await capture("virement");
  const fichier = join(dossierDonnees, "virement-fournisseurs.xml");
  await page.js(`window.__e2eDialogues = { enregistrer: () => ${JSON.stringify(fichier)} }`);
  await page.cliquer('[data-action="enregistrer_fichier"]');
  for (let i = 0; i < 50 && !existsSync(fichier); i++) await pause(100);
  const xml = existsSync(fichier) ? readFileSync(fichier, "utf8") : "";
  verifier("fichier pain.001.001.09 enregistré", xml.includes("urn:iso:std:iso:20022:tech:xsd:pain.001.001.09"), xml.slice(0, 120));
  verifier("deux virements, 840,00 € au total", xml.includes("<NbOfTxs>2</NbOfTxs>") && xml.includes("<CtrlSum>840.00</CtrlSum>"));
  verifier("payés depuis notre banque, aux IBAN des fournisseurs", xml.includes("FR7630006000011234567890189") && xml.includes("FR1420041010050500013M02606") && xml.includes("DE89370400440532013000"));
  verifier("libellés : les numéros des factures", xml.includes("<Ustrd>Facture MP-2026-2</Ustrd>") && xml.includes("<Ustrd>Facture VX-77</Ustrd>"));
  await page.cliquer('[data-action="marquer_exporte"]');
  await page.attendre(`document.querySelector('[data-etat-virement="exporte"]')`, { delai: 8000 }).then(
    () => verifier("virement marqué exporté", true),
    (e) => verifier("virement marqué exporté", false, e.message),
  );
  verifier("un virement exporté ne se supprime plus", !(await page.js(`!!document.querySelector('[data-action="supprimer"]')`)));

  // 3. Compte du fournisseur : tout est réglé
  await page.aller(`/fournisseurs/${d.menuiseries.id}`);
  await page.attendre(`document.querySelector('[data-onglet-fiche="compte"]')`, { delai: 8000 });
  await page.cliquer('[data-onglet-fiche="compte"]');
  await page.attendre(`document.querySelector('[data-compte="solde"]')`, { delai: 8000 });
  verifier("compte du fournisseur soldé", espaces(await page.texte('[data-compte="solde"]')) === "0,00 €", await page.texte('[data-compte="solde"]'));
  verifier("factures, avoir et paiements au compte", (await page.js(`document.querySelectorAll('[data-compte="mouvements"] [data-mouvement]').length`)) === 5);
  await capture("compte");

  // 4. Remboursement reçu sur l'avoir de la visserie
  await page.aller(`/avoirs-fournisseurs/${d.av2.id}`);
  await page.attendre(`document.querySelector('[data-action="remboursement_recu"]')`, { delai: 8000 });
  await page.cliquer('[data-action="remboursement_recu"]');
  await page.attendre(`document.querySelector('[data-remboursement="montant"]')?.value === '60'`, { delai: 5000 });
  await page.cliquer('[data-achat="remboursement"] button[type=submit]');
  await page.attendre(`document.querySelector('[data-achat="reste"]')?.textContent.replace(/\\s+/g, ' ').trim() === '0,00 €'`, { delai: 8000 }).then(
    () => verifier("avoir remboursé par le fournisseur", true),
    async (e) => verifier("avoir remboursé par le fournisseur", false, (await page.texte("app-notifications")) ?? e.message),
  );

  // 5. Paiements fournisseurs : le chèque, les virements, le remboursement reçu
  await page.aller("/paiements-fournisseurs");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('Menuiseries Payées') && document.querySelector('app-liste tbody').textContent.includes('reçu')`, { delai: 8000 }).then(
    () => verifier("liste des paiements fournisseurs", true),
    (e) => verifier("liste des paiements fournisseurs", false, e.message),
  );
}
