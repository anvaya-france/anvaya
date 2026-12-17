// Factures reçues par la plateforme (étape 7E, docs/facture-electronique.md « Réception ») contre
// la fausse plateforme Super PDP :
// - « Actualiser » lit deux factures de fournisseurs : l'une d'un fournisseur connu (SIREN), avec
//   ses lignes et son rendu PDF ; l'autre d'un fournisseur inconnu ;
// - « Enregistrer la facture d'achat » prépare la facture fournisseur, enregistrée ensuite ;
//   « Approuver » part à la plateforme (fr:205) ;
// - « Créer le fournisseur » ouvre sa fiche préremplie, la facture s'y rattache ; « Refuser… »
//   exige motif et commentaire (fr:210) ;
// - un événement d'une facture inconnue, à l'actualisation des statuts, fait lire la facture reçue ;
// - e-reporting : une facture d'un fournisseur allemand dans l'onglet « Achats à l'étranger »,
//   transmise côté acheteur.
// Joué seul, le scénario configure lui-même la fausse plateforme.
import { pause } from "../cdp.mjs";
import { ajouterFactureRecue, recues } from "../superpdp-factice.mjs";

const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();
const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);
// Date du jour locale, comme celle de l'application (`toISOString` donne la date UTC : la veille
// entre minuit et 1 h du matin, heure de Paris).
const iso = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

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

const siren = (debut) => `${debut}${cleLuhn(debut)}`;
const siret = (s) => `${s}0001${cleLuhn(`${s}0001`)}`;
const tvaFr = (s) => `FR${String((12 + 3 * (Number(s) % 97)) % 97).padStart(2, "0")}${s}`;

/** Attend qu'une requête de plus arrive à la fausse plateforme sur ce chemin. */
async function attendreRequete(methode, chemin, avant, delai = 10000) {
  const fin = Date.now() + delai;
  while (recues(methode, chemin).length <= avant) {
    if (Date.now() > fin) return false;
    await pause(100);
  }
  return true;
}

const ligne = (quantite, prix, montant, nom, reference = null) => ({
  invoiced_quantity: quantite,
  net_amount: montant,
  price_details: { item_net_price: prix },
  item_information: { name: nom, seller_identifier: reference },
  vat_information: { invoiced_item_vat_category_code: "S", invoiced_item_vat_rate: "20.00" },
});

export default async function (page, { verifier, capture }) {
  // --- Plateforme configurée (par le scénario 93, ou ici s'il est joué seul) --------------
  const parametres = (await invoquer(page, "lire_parametres_pdp")).ok;
  if (!parametres?.configure || !parametres?.societe) {
    await invoquer(page, "enregistrer_parametres_pdp", { saisie: { clientId: "client-factice", clientSecret: "secret-factice", desactiverPrecontrole: false } });
    await invoquer(page, "tester_connexion_pdp");
  }
  const t20 = ((await invoquer(page, "lister_taux_tva")).ok ?? []).find((t) => t.taux === 2000)?.id;
  const sirenScierie = siren("84512345");
  const scierie = (await invoquer(page, "creer_fournisseur", { fournisseur: { raisonSociale: "Scierie des Tests", siret: siret(sirenScierie) } })).ok;
  verifier("plateforme configurée et fournisseur connu", (await invoquer(page, "lire_parametres_pdp")).ok?.configure === true && !!scierie?.id && !!t20);

  // Deux factures arrivent chez Super PDP.
  const sirenNouveau = siren("84598765");
  const idConnue = ajouterFactureRecue({
    number: "STE-2026-41",
    issue_date: iso(),
    type_code: 380,
    currency_code: "EUR",
    payment_due_date: iso(),
    purchase_order_reference: "CF-EXTERNE-1",
    seller: { name: "Scierie des Tests", legal_registration_identifier: { value: sirenScierie, scheme: "0002" } },
    totals: { total_without_vat: "510.00", total_vat_amount: { value: "102.00", currency_code: "EUR" }, total_with_vat: "612.00", amount_due_for_payment: "612.00" },
    vat_break_down: [{ vat_category_code: "S", vat_category_rate: "20.00", vat_category_taxable_amount: "510.00", vat_category_tax_amount: "102.00" }],
    lines: [ligne("10", "42.00", "420.00", "Planches de chêne", "CH-27"), ligne("2", "45.00", "90.00", "Livraison sur chantier")],
  });
  const idNouveau = ajouterFactureRecue(
    {
      number: "QN-118",
      issue_date: iso(),
      type_code: 380,
      seller: {
        name: "Quincaillerie Nouvelle",
        legal_registration_identifier: { value: sirenNouveau, scheme: "0002" },
        identifiers: [{ value: siret(sirenNouveau), scheme: "0009" }],
        vat_identifier: tvaFr(sirenNouveau),
        postal_address: { address_line1: "4 rue des Forges", post_code: "39000", city: "Lons-le-Saunier", country_code: "FR" },
      },
      totals: { total_without_vat: "150.00", total_vat_amount: { value: "25.00" }, total_with_vat: "175.00" },
      vat_break_down: [
        { vat_category_code: "S", vat_category_rate: "20.00", vat_category_taxable_amount: "100.00", vat_category_tax_amount: "20.00" },
        { vat_category_code: "S", vat_category_rate: "10.00", vat_category_taxable_amount: "50.00", vat_category_tax_amount: "5.00" },
      ],
      payment_instructions: { credit_transfers: [{ payment_account_identifier: { value: "FR76 3000 6000 0112 3456 7890 189", scheme: "IBAN" } }] },
    },
    { pdf: true },
  );

  // --- Achats › Factures reçues : « Actualiser » ----------------------------------------------
  await page.aller("/factures-recues");
  await page.attendre(`document.querySelector('[data-action="actualiser-recues"]') && !document.querySelector('[data-action="actualiser-recues"]').disabled`, { delai: 8000 });
  await page.cliquer('[data-action="actualiser-recues"]');
  await page.attendre(`['STE-2026-41', 'QN-118'].every((n) => document.querySelector('app-liste tbody')?.textContent.includes(n))`, { delai: 10000 }).then(
    () => verifier("les deux factures reçues sont dans la boîte", true),
    (e) => verifier("les deux factures reçues sont dans la boîte", false, e.message),
  );
  verifier("la liste a été demandée avec ses données dépliées", recues("GET", "/v1.beta/invoices").some((r) => r.recherche.includes("direction=in") && r.recherche.includes("expand")));
  verifier(
    "le fichier d'origine et son rendu PDF téléchargés ; un Factur-X se lit tel quel",
    recues("GET", `/v1.beta/invoices/${idConnue}`).some((r) => r.recherche.includes("format=factur-x")) &&
      recues("GET", `/v1.beta/invoices/${idNouveau}`).every((r) => r.recherche.includes("format=original")),
  );
  verifier(
    "fournisseur inconnu signalé",
    await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find((tr) => tr.textContent.includes('QN-118'))?.querySelector('[data-recue="fournisseur-inconnu"]') !== null`),
  );
  await capture("boite");

  // --- Fournisseur connu : la facture d'achat préparée, enregistrée, approuvée -------------------
  const liste = (await invoquer(page, "lister_factures_recues_pdp")).ok ?? [];
  const connue = liste.find((f) => f.numero === "STE-2026-41");
  const nouvelle = liste.find((f) => f.numero === "QN-118");
  verifier("fournisseur reconnu par son SIREN", connue?.fournisseurId === scierie?.id && nouvelle?.fournisseurId === null, JSON.stringify({ connue: connue?.fournisseurId, nouvelle: nouvelle?.fournisseurId }));
  await page.aller(`/factures-recues/${connue.id}`);
  await page.attendre(`document.querySelector('[data-recue="lignes"]') && document.querySelector('[data-recue="apercu"]')`, { delai: 8000 }).then(
    () => verifier("fiche : lignes lues et rendu PDF affiché", true),
    (e) => verifier("fiche : lignes lues et rendu PDF affiché", false, e.message),
  );
  verifier("deux lignes et le total", (await page.js(`document.querySelectorAll('[data-recue="lignes"] tbody tr').length`)) === 2 && espaces(await page.texte('[data-recue="total"]')) === "612,00 €");
  verifier("la commande citée n'est pas retrouvée", (await page.texte("body")).includes("pas retrouvée"));
  await capture("fiche-connue");
  await page.cliquer('[data-action="enregistrer-recue"]');
  await page.attendre(`/^\\/factures-fournisseurs\\/\\d+\\/modifier$/.test(location.pathname) && document.querySelector('#numeroFournisseur')?.value === 'STE-2026-41'`, { delai: 8000 }).then(
    () => verifier("la facture d'achat préparée s'ouvre en modification", true),
    (e) => verifier("la facture d'achat préparée s'ouvre en modification", false, e.message),
  );
  await page.attendre(`document.querySelector('[data-achat="total-ttc"]')?.textContent.includes('612')`, { delai: 8000 }).catch(() => {});
  verifier("même total que la facture reçue", espaces(await page.texte('[data-achat="total-ttc"]')) === "612,00 €", await page.texte('[data-achat="total-ttc"]'));
  const factureAchatId = Number(await page.js(`location.pathname.split('/')[2]`));
  const enregistree = (await invoquer(page, "enregistrer_facture_achat", { id: factureAchatId })).ok;
  verifier("facture d'achat enregistrée avec le fichier reçu", enregistree?.etat === "enregistree" && enregistree.fichiers.some((f) => f.origine === "lisible_pdp"), JSON.stringify(enregistree?.fichiers?.map((f) => f.origine)));

  await page.aller(`/factures-recues/${connue.id}`);
  await page.attendre(`document.querySelector('[data-recue="etat"]')?.textContent.includes('Enregistrée')`, { delai: 8000 }).then(
    () => verifier("la facture reçue est enregistrée", true),
    (e) => verifier("la facture reçue est enregistrée", false, e.message),
  );
  verifier("enregistrée : plus de refus possible", !(await page.js(`!!document.querySelector('[data-action="reponse-refusee"]')`)));
  const avantApprobation = recues("POST", "/v1.beta/invoice_events").length;
  await page.cliquer('[data-action="reponse-approuvee"]');
  await page.attendre(`document.querySelector('dialog[data-recue="reponse"]')`);
  await page.cliquer('[data-action="envoyer-reponse"]');
  await attendreRequete("POST", "/v1.beta/invoice_events", avantApprobation);
  const approbation = recues("POST", "/v1.beta/invoice_events").at(-1)?.corps;
  verifier("« Approuvée » envoyée à la plateforme", approbation?.status_code === "fr:205" && approbation?.invoice_id === idConnue, JSON.stringify(approbation));
  await page.attendre(`document.querySelector('[data-recue="etat"]')?.textContent.includes('Approuvée')`, { delai: 8000 }).then(
    () => verifier("la facture reçue est approuvée", true),
    (e) => verifier("la facture reçue est approuvée", false, e.message),
  );

  // --- Fournisseur inconnu : sa fiche préremplie, puis le refus ----------------------------------
  await page.aller(`/factures-recues/${nouvelle.id}`);
  await page.attendre(`document.querySelector('[data-action="creer-fournisseur"]')`, { delai: 8000 });
  await page.cliquer('[data-action="creer-fournisseur"]');
  await page.attendre(`location.pathname === '/fournisseurs/nouveau' && document.querySelector('#raisonSociale')?.value === 'Quincaillerie Nouvelle'`, { delai: 8000 }).then(
    () => verifier("fiche fournisseur préremplie d'après la facture", true),
    (e) => verifier("fiche fournisseur préremplie d'après la facture", false, e.message),
  );
  verifier(
    "SIRET, TVA et IBAN repris",
    (await page.js(`[document.querySelector('[formcontrolname="siret"]')?.value, document.querySelector('[formcontrolname="tvaIntracom"]')?.value, document.querySelector('[formcontrolname="iban"]')?.value].join('|')`)) ===
      `${siret(sirenNouveau)}|${tvaFr(sirenNouveau)}|FR7630006000011234567890189`,
  );
  await capture("fournisseur-prerempli");
  await page.cliquer('button[type="submit"]');
  await page.attendre(`location.pathname === '/factures-recues/${nouvelle.id}' && document.querySelector('[data-recue="fournisseur"]')`, { delai: 8000 }).then(
    () => verifier("retour à la facture reçue, rattachée au fournisseur créé", true),
    (e) => verifier("retour à la facture reçue, rattachée au fournisseur créé", false, e.message),
  );
  await page.cliquer('[data-action="reponse-refusee"]');
  await page.attendre(`document.querySelector('dialog[data-recue="reponse"]')`);
  await page.cliquer('[data-action="envoyer-reponse"]');
  await page.attendre(`document.querySelector('dialog[data-recue="reponse"] [role="alert"]')`).then(
    () => verifier("le refus exige un motif", true),
    (e) => verifier("le refus exige un motif", false, e.message),
  );
  await page.choisir('[data-recue="motif"]', "Facture en double");
  await page.saisir('[data-recue="commentaire"]', "Déjà reçue par courrier.");
  const avantRefus = recues("POST", "/v1.beta/invoice_events").length;
  await page.cliquer('[data-action="envoyer-reponse"]');
  await page.attendre(`document.querySelector('[data-confirmation="confirmer"]')`);
  await page.cliquer('[data-confirmation="confirmer"]');
  await attendreRequete("POST", "/v1.beta/invoice_events", avantRefus);
  const refus = recues("POST", "/v1.beta/invoice_events").at(-1)?.corps;
  verifier(
    "« Refusée » envoyée avec son motif et son commentaire",
    refus?.status_code === "fr:210" && refus?.invoice_id === idNouveau && refus?.details?.[0]?.reason === "DOUBLON" && refus?.details?.[0]?.notes?.[0]?.contents?.[0]?.content === "Déjà reçue par courrier.",
    JSON.stringify(refus),
  );
  await page.attendre(`document.querySelector('[data-recue="refusee"]')`, { delai: 8000 }).then(
    () => verifier("refusée : définitif, plus d'action", true),
    (e) => verifier("refusée : définitif, plus d'action", false, e.message),
  );
  verifier("plus d'enregistrement possible", !(await page.js(`!!document.querySelector('[data-action="enregistrer-recue"]')`)));
  verifier("l'historique montre le motif", (await page.texte('[data-recue="historique"]')).includes("Facture en double"));
  await capture("refusee");

  // --- Une facture inconnue dans les événements du compte fait lire les factures reçues ---------
  ajouterFactureRecue({
    number: "STE-2026-42",
    issue_date: iso(),
    type_code: 380,
    seller: { name: "Scierie des Tests", legal_registration_identifier: { value: sirenScierie, scheme: "0002" } },
    totals: { total_without_vat: "100.00", total_vat_amount: { value: "20.00" }, total_with_vat: "120.00" },
    vat_break_down: [{ vat_category_code: "S", vat_category_rate: "20.00", vat_category_taxable_amount: "100.00", vat_category_tax_amount: "20.00" }],
  });
  const actualisation = (await invoquer(page, "actualiser_statuts_pdp")).ok;
  verifier("actualiser les statuts lit la nouvelle facture reçue", actualisation?.recues?.nouvelles === 1, JSON.stringify(actualisation?.recues));
  verifier("elle est dans la boîte", ((await invoquer(page, "lister_factures_recues_pdp")).ok ?? []).some((f) => f.numero === "STE-2026-42" && f.etat === "a_traiter"));

  // --- E-reporting : achat à un fournisseur allemand, déclaré côté acheteur ---------------------
  const allemand = (
    await invoquer(page, "creer_fournisseur", {
      fournisseur: { raisonSociale: "Software GmbH", tvaIntracom: "DE136695976", adresse: { ligne1: "1 Hauptstraße", codePostal: "10115", ville: "Berlin", pays: "Allemagne" } },
    })
  ).ok;
  const brouillon = (
    await invoquer(page, "creer_document_achat", {
      saisie: {
        type: "facture_fournisseur",
        fournisseurId: allemand?.id,
        date: iso(),
        numeroFournisseur: "INV-DE-9",
        lignes: [{ type: "libre", designation: "Licence logicielle", montant: 50_000, tauxTvaId: t20, compteAchat: "604" }],
      },
    })
  ).ok;
  const achat = (await invoquer(page, "enregistrer_facture_achat", { id: brouillon?.id })).ok;
  verifier("facture du fournisseur allemand enregistrée", achat?.etat === "enregistree", JSON.stringify(achat?.etat));
  await page.aller("/e-reporting");
  await page.attendre(`document.querySelector('[data-onglet="achats_etranger"]')`, { delai: 8000 });
  await page.cliquer('[data-onglet="achats_etranger"]');
  await page.saisir('[data-liste="recherche"]', "");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes(${JSON.stringify(achat?.numero ?? "?")})`, { delai: 8000 }).then(
    () => verifier("onglet « Achats à l'étranger » : la facture du fournisseur allemand", true),
    (e) => verifier("onglet « Achats à l'étranger » : la facture du fournisseur allemand", false, e.message),
  );
  verifier("les factures reçues par la plateforme n'y sont pas", !(await page.texte("app-liste tbody")).includes(enregistree?.numero ?? "?"));
  await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find((tr) => tr.textContent.includes(${JSON.stringify(achat?.numero ?? "?")}))?.querySelector('input[type=checkbox]')?.click()`);
  await page.attendre(`document.querySelector('[data-action="transmettre-ereporting"]') && !document.querySelector('[data-action="transmettre-ereporting"]').disabled`);
  const avantDeclaration = recues("POST", "/v1.beta/b2bint_invoices").length;
  await page.cliquer('[data-action="transmettre-ereporting"]');
  await attendreRequete("POST", "/v1.beta/b2bint_invoices", avantDeclaration);
  const declaree = recues("POST", "/v1.beta/b2bint_invoices").at(-1)?.corps?.data?.[0];
  verifier(
    "achat déclaré côté acheteur : direction « in », vendeur allemand",
    declaree?.direction === "in" && declaree?.number === "INV-DE-9" && declaree?.seller?.country === "DE" && declaree?.total?.tax_exclusive_amount === "500.00",
    JSON.stringify(declaree),
  );
  verifier("aucun nom de fournisseur transmis", !JSON.stringify(declaree ?? {}).includes("Software GmbH"));
  await capture("ereporting-achats");
}
