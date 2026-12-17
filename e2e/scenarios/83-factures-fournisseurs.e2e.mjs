// Factures et avoirs fournisseurs (étape 7C) : réception cochée puis « Facturer la sélection » ;
// numéro du fournisseur, prix payé différent de la commande, transport en saisie rapide, facture
// jointe affichée ; « Enregistrer la facture » (FF…), « Mettre à jour le prix d'achat » ; doublon
// refusé ; facture de carburant en saisie rapide avec sa pièce jointe avant le premier
// enregistrement ; avoir sur la facture (AF…). Le scénario crée ses données : deux fournisseurs,
// un article vendu par la scierie, une commande envoyée et sa réception validée.
import { writeFileSync } from "node:fs";
import { join } from "node:path";

import { pause } from "../cdp.mjs";

const annee = String(new Date().getFullYear());
const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;
const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();
const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);
// Date du jour locale, comme celle de l'application (`toISOString` donne la date UTC : la veille
// entre minuit et 1 h du matin, heure de Paris).
const iso = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Un PDF d'une page, valide, pour la facture du fournisseur jointe. */
function pdfMinimal(texte) {
  const flux = `BT /F1 24 Tf 72 760 Td (${texte}) Tj ET`;
  const objets = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
    `<< /Length ${flux.length} >>\nstream\n${flux}\nendstream`,
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
  ];
  let pdf = "%PDF-1.4\n";
  const positions = [];
  objets.forEach((o, i) => {
    positions.push(pdf.length);
    pdf += `${i + 1} 0 obj\n${o}\nendobj\n`;
  });
  const xref = pdf.length;
  pdf += `xref\n0 ${objets.length + 1}\n0000000000 65535 f \n${positions.map((p) => `${String(p).padStart(10, "0")} 00000 n \n`).join("")}`;
  pdf += `trailer\n<< /Size ${objets.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return Buffer.from(pdf, "latin1");
}

/** Fournisseurs, article vendu par la scierie à 18,00 €, commande de 20 planches envoyée et reçue. */
async function donnees(page) {
  const t20 = ((await invoquer(page, "lister_taux_tva")).ok ?? []).find((t) => t.taux === 2000)?.id;
  const unite = ((await invoquer(page, "lister_unites")).ok ?? [])[0]?.id ?? null;
  const fournisseur = async (raisonSociale) => (await invoquer(page, "creer_fournisseur", { fournisseur: { raisonSociale } })).ok;
  const scierie = await fournisseur("Bois du Doubs");
  const station = await fournisseur("Station des Vosges");
  const article = (
    await invoquer(page, "creer_article", {
      article: {
        code: "PLA-83",
        designation: "Planche douglas 27 × 200",
        nature: "fourniture",
        uniteId: unite,
        tauxTvaId: t20,
        prixAchat: 180_000,
        modePrix: "fixe",
        prixVente: 300_000,
        fournisseurs: [{ fournisseurId: scierie?.id, reference: "BD-DOUG27", prixAchat: 180_000, remise: 0, conditionnement: null, delaiJours: null, datePrix: null, principal: true }],
      },
    })
  ).ok;
  const ligne = { type: "article", articleId: article?.id, code: "BD-DOUG27", designation: article?.designation, unite: null, nature: "fourniture", quantite: 20_000, prixUnitaire: 180_000, remise: 0, tauxTvaId: t20 };
  const commande = (await invoquer(page, "creer_document_achat", { saisie: { type: "commande_fournisseur", fournisseurId: scierie?.id, date: iso(), lignes: [ligne] } })).ok;
  await invoquer(page, "changer_etat_document_achat", { id: commande?.id, action: "marquer_envoyee", motif: null });
  const reception = (await invoquer(page, "receptionner_commande", { id: commande?.id })).ok;
  const validee = (await invoquer(page, "valider_reception", { id: reception?.id, confirmer: false })).ok;
  return { t20, scierie, station, article, commande, reception: validee };
}

/** La boîte de choix de fichier renvoie ce chemin (développement seulement). */
const fichierChoisi = (page, chemin) => page.js(`window.__e2eDialogues = { ouvrir: () => ${JSON.stringify(chemin)} }`);

async function enregistrerBrouillon(page, verifier, nom) {
  await page.cliquer('[data-achat="enregistrer"]');
  await page.attendre(`/^\\/(factures|avoirs)-fournisseurs\\/\\d+$/.test(location.pathname) && document.querySelector('[data-achat="lignes"]')`, { delai: 8000 }).then(
    () => verifier(nom, true),
    async (e) => verifier(nom, false, (await page.textes("[role=alert]")).join(" | ") || e.message),
  );
}

async function enregistrerFacture(page, verifier, nom) {
  await page.cliquer('[data-action="enregistrer_facture"]');
  await page.attendre(`document.querySelector('[data-etat-achat="enregistree"]')`, { delai: 8000 }).then(
    () => verifier(nom, true),
    async (e) => verifier(nom, false, (await page.texte("app-notifications")) ?? e.message),
  );
}

export default async function (page, { verifier, capture, dossierDonnees }) {
  const d = await donnees(page);
  verifier("données : commande reçue, prête à facturer", d.reception?.etat === "valide" && d.reception.actions.includes("facturer"), JSON.stringify(d.reception?.actions));
  const piece = join(dossierDonnees, "facture-bois-du-doubs.pdf");
  writeFileSync(piece, pdfMinimal("Facture BD-2026-0417"));

  // 1. Achats › Réceptions : la réception cochée, « Facturer la sélection »
  await page.aller("/receptions");
  await page.saisir('[data-liste="recherche"]', d.reception.numero);
  await page.attendre(`[...document.querySelectorAll('app-liste tbody tr')].some((tr) => tr.textContent.includes(${JSON.stringify(d.reception.numero)}))`, { delai: 8000 });
  await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find((tr) => tr.textContent.includes(${JSON.stringify(d.reception.numero)})).querySelector('input[type=checkbox]').click()`);
  await page.attendre(`document.querySelector('[data-action="facturer_selection"]')`);
  await page.cliquer('[data-action="facturer_selection"]');
  await page.attendre(`/^\\/factures-fournisseurs\\/\\d+\\/modifier$/.test(location.pathname) && document.querySelector(${JSON.stringify(cellule(0, "quantite"))})?.value === '20'`, { delai: 8000 }).then(
    () => verifier("« Facturer la sélection » : la facture reprend les 20 planches reçues", true),
    (e) => verifier("« Facturer la sélection » : la facture reprend les 20 planches reçues", false, e.message),
  );
  verifier("le fournisseur de la réception ne change pas", await page.js(`document.querySelector('[data-achat="fournisseur"]').disabled`));
  verifier("échéance proposée d'après les conditions", !!(await page.js(`document.querySelector('#dateEcheance').value`)));

  // Numéro du fournisseur, prix payé 18,50 €, transport en saisie rapide, facture jointe
  await page.saisir("#numeroFournisseur", "BD-2026-0417");
  await page.saisir(cellule(0, "prixUnitaire"), "18,50");
  await page.cliquer('[data-achat="ajouter-montant"]');
  await page.attendre(`document.querySelector('[data-rapide="0"]')`);
  await page.saisir('input[aria-label="Libellé du montant 1"]', "Transport");
  await page.choisir('select[aria-label="Compte du montant 1"]', "6241");
  await page.saisir('input[aria-label="Montant HT 1"]', "25");
  await pause(300);
  verifier("total TTC calculé en direct : 474,00 €", espaces(await page.texte('[data-achat="total-ttc"]')) === "474,00 €", await page.texte('[data-achat="total-ttc"]'));
  await fichierChoisi(page, piece);
  await page.cliquer('[data-action="joindre_piece"]');
  await page.attendre(`document.querySelector('[data-achat="apercu-piece"]')`, { delai: 8000 }).then(
    () => verifier("facture du fournisseur jointe et affichée à côté de la saisie", true),
    async (e) => verifier("facture du fournisseur jointe et affichée à côté de la saisie", false, (await page.texte("app-notifications")) ?? e.message),
  );
  await capture("saisie");
  await enregistrerBrouillon(page, verifier, "facture en brouillon enregistrée");
  verifier("le prix payé est signalé face à la commande", espaces(await page.texte('[data-controle]')).startsWith("Prix de la commande : 18,00 €"), await page.texte('[data-controle]'));
  const facture = await page.js("Number(location.pathname.split('/')[2])");

  // 2. « Enregistrer la facture » : FF…, comptes figés ; prix d'achat à mettre à jour
  await enregistrerFacture(page, verifier, "facture enregistrée");
  const numero = espaces(await page.texte('[data-achat="numero"]'));
  verifier("numérotée FF…", numero.startsWith(`FF${annee}-`), numero);
  verifier("comptes figés : matières et transport", espaces(await page.textes('[data-compte]').then((t) => t.join(" | "))) === "Compte 601 | Compte 6241", (await page.textes("[data-compte]")).join(" | "));
  verifier("facture jointe sur la fiche", await page.js(`!!document.querySelector('[data-achat="piece"] [data-achat="apercu-piece"]')`));
  const ecart = espaces(await page.texte('[data-achat="ecarts-prix"]'));
  verifier("prix d'achat : 18,00 € → 18,50 €", ecart.includes("18,00 €") && ecart.includes("18,50 €") && ecart.includes("fournisseur principal"), ecart);
  await capture("enregistree");
  await page.cliquer('[data-action="mettre_a_jour_prix"]');
  await page.attendre(`!document.querySelector('[data-achat="ecarts-prix"]')`, { delai: 8000 }).then(
    () => verifier("« Mettre à jour le prix d'achat »", true),
    (e) => verifier("« Mettre à jour le prix d'achat »", false, e.message),
  );
  const article = (await invoquer(page, "lire_article", { id: d.article.id })).ok;
  verifier(
    "le prix du fournisseur et le prix d'achat de l'article suivent",
    article?.prixAchat === 185_000 && article?.fournisseurs?.[0]?.prixAchat === 185_000,
    JSON.stringify({ prixAchat: article?.prixAchat, fournisseur: article?.fournisseurs?.[0]?.prixAchat }),
  );

  // Doublon : même fournisseur, même numéro (écrit autrement), même année
  const doublon = await invoquer(page, "creer_document_achat", {
    saisie: {
      type: "facture_fournisseur",
      fournisseurId: d.scierie.id,
      date: iso(),
      numeroFournisseur: " bd-2026-0417 ",
      lignes: [{ type: "libre", designation: "Divers", montant: 1_000, tauxTvaId: d.t20 }],
    },
  });
  verifier("doublon refusé, avec la facture déjà saisie", doublon.erreur?.champ === "numeroFournisseur" && doublon.erreur.message.includes(numero), JSON.stringify(doublon.erreur ?? doublon.ok?.id));

  // 3. Facture de carburant en saisie rapide, la pièce choisie avant le premier enregistrement
  await page.aller("/factures-fournisseurs/nouveau");
  await page.attendre(`document.querySelector('[data-achat="fournisseur"] option[value]:not([disabled])')`, { delai: 8000 });
  await page.choisir('[data-achat="fournisseur"]', "Station des Vosges");
  await page.attendre(`document.querySelector('#dateEcheance')?.value`, { delai: 8000 }).then(
    () => verifier("échéance calculée au choix du fournisseur", true),
    (e) => verifier("échéance calculée au choix du fournisseur", false, e.message),
  );
  await page.saisir("#numeroFournisseur", "CARB-88");
  await page.cliquer('[data-achat="ajouter-montant"]');
  await page.attendre(`document.querySelector('[data-rapide="0"]')`);
  await page.saisir('input[aria-label="Libellé du montant 1"]', "Gazole");
  await page.saisir('input[aria-label="Montant HT 1"]', "60");
  await fichierChoisi(page, piece);
  await page.cliquer('[data-action="joindre_piece"]');
  await page.attendre(`document.querySelector('[data-achat="piece-en-attente"]')`, { delai: 5000 }).then(
    () => verifier("pièce choisie avant le premier enregistrement", true),
    (e) => verifier("pièce choisie avant le premier enregistrement", false, e.message),
  );
  await enregistrerBrouillon(page, verifier, "facture de carburant en brouillon");
  verifier("la pièce est jointe à l'enregistrement", await page.js(`!!document.querySelector('[data-achat="apercu-piece"]')`));
  await enregistrerFacture(page, verifier, "facture de carburant enregistrée");
  verifier("72,00 € TTC", espaces(await page.texte('[data-achat="totaux"]')).includes("72,00 €"), await page.texte('[data-achat="totaux"]'));
  verifier("échéance sur la fiche", !!(await page.texte('[data-achat="echeance"]')));

  // 4. Avoir sur la première facture : 2 planches rendues
  await page.aller(`/factures-fournisseurs/${facture}`);
  await page.attendre(`document.querySelector('[data-action="creer_avoir_fournisseur"]')`, { delai: 8000 });
  await page.cliquer('[data-action="creer_avoir_fournisseur"]');
  await page.attendre(`/^\\/avoirs-fournisseurs\\/\\d+\\/modifier$/.test(location.pathname) && document.querySelector(${JSON.stringify(cellule(0, "quantite"))})`, { delai: 8000 }).then(
    () => verifier("« Créer un avoir » reprend les lignes de la facture", true),
    (e) => verifier("« Créer un avoir » reprend les lignes de la facture", false, e.message),
  );
  await page.saisir("#numeroFournisseur", "AV-5");
  await page.saisir(cellule(0, "quantite"), "2");
  await page.cliquer('button[aria-label="Retirer le montant 1"]');
  await pause(200);
  await enregistrerBrouillon(page, verifier, "avoir en brouillon");
  await enregistrerFacture(page, verifier, "avoir enregistré");
  const numeroAvoir = espaces(await page.texte('[data-achat="numero"]'));
  verifier("avoir numéroté AF… : 2 × 18,50 = 37,00 € HT", numeroAvoir.startsWith(`AF${annee}-`) && espaces(await page.texte('[data-achat="totaux"]')).includes("37,00 €"), `${numeroAvoir} ${await page.texte('[data-achat="totaux"]')}`);
  await page.aller(`/factures-fournisseurs/${facture}`);
  await page.attendre(`document.querySelector('[data-achat="lignes"]')`, { delai: 8000 });
  verifier("la facture avec un avoir ne se rouvre plus", !(await page.js(`!!document.querySelector('[data-action="rouvrir"]')`)));

  // 5. Listes
  await page.aller("/factures-fournisseurs");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('BD-2026-0417') && document.querySelector('app-liste tbody').textContent.includes('CARB-88')`, { delai: 8000 }).then(
    () => verifier("liste des factures fournisseurs avec leur numéro chez le fournisseur", true),
    (e) => verifier("liste des factures fournisseurs avec leur numéro chez le fournisseur", false, e.message),
  );
  await capture("liste");
  await page.aller("/avoirs-fournisseurs");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('AV-5')`, { delai: 8000 }).then(
    () => verifier("liste des avoirs fournisseurs", true),
    (e) => verifier("liste des avoirs fournisseurs", false, e.message),
  );
}
