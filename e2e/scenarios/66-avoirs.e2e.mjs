// Avoirs : Saisie › Facture d'avoir part d'une facture émise ; annulation complète (facture
// « Annulée », bons de nouveau à facturer) ; avoir partiel (geste commercial), plafond du
// restant à créditer ; avoir émis ni modifiable ni supprimable.
import { pause } from "../cdp.mjs";

const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;
const annee = String(new Date().getFullYear());
const sansEspaces = (t) => (t ?? "").replace(/\s/g, "").replace(/−/g, "-");
const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);

async function confirmer(page) {
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(700);
}

async function enregistrer(page) {
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await pause(1300);
  return { chemin: await page.js("location.pathname"), erreurs: await page.textes(".champ-erreur, [role=alert]") };
}

const numero = (page) => page.texte('[data-document="numero"]');
const idDe = (chemin) => Number(chemin.split("/")[2]);
const total = async (page, cle) => sansEspaces(await page.texte(`[data-total="${cle}"]`));

async function ouvrir(page, chemin) {
  await page.aller(chemin);
  await page.attendre(`document.querySelector('[data-document="numero"]')`, { delai: 8000 });
}

const viderNotifications = (page) => page.js(`document.querySelectorAll('app-notifications button[aria-label="Fermer"]').forEach((b) => b.click())`);

async function emettre(page) {
  await viderNotifications(page);
  await page.attendre(`document.querySelector('[data-action="emettre"]')`, { delai: 8000 });
  await page.cliquer('[data-action="emettre"]');
  await page.attendre(`document.querySelector('[data-transition="emettre"]')`);
  await page.cliquerTexte('[data-transition="emettre"] button[type=submit]', "Émettre");
  await page.attendre(`document.querySelector('app-badge-etat [data-etat="emis"]') || document.querySelector('app-notifications [data-type="erreur"]')`, { delai: 8000 });
  return (await page.js(`!!document.querySelector('app-badge-etat [data-etat="emis"]')`)) ? null : await page.texte("app-notifications");
}

/** Avoir partiel depuis la fiche d'une facture : ouvre sa saisie. */
async function avoirPartiel(page, facture) {
  await ouvrir(page, `/factures/${facture}`);
  await page.cliquer('[data-action="creer_avoir"]');
  await page.attendre(`document.querySelector('[data-transition="avoir"]')`);
  await page.cliquer('[data-transition="avoir"] input[value="partiel"]');
  await pause(150);
  await page.cliquerTexte('[data-transition="avoir"] button[type=submit]', "Créer");
  await page.attendre(`/^\\/avoirs\\/\\d+\\/modifier$/.test(location.pathname) && document.querySelector('${cellule(0, "quantite")}')`, { delai: 8000 });
  return idDe(await page.js("location.pathname"));
}

export default async function (page, { verifier, capture }) {
  const factures = (await invoquer(page, "lister_documents_vente", { typeDocument: "facture" })).ok;
  const parNumero = (n) => factures.find((f) => f.numero === `FA${annee}-${n}`);
  const f1 = parNumero("0001");
  const f2 = parNumero("0002");

  // 1. Saisie › Facture d'avoir : on part d'une facture émise ; annulation de F…-00001
  await page.aller("/tableau");
  if (!(await page.js(`document.querySelector('[data-groupe="menu.create"]').getAttribute('aria-expanded') === 'true'`))) {
    await page.cliquer('[data-groupe="menu.create"]');
    await pause(200);
  }
  await page.cliquer('a[data-menu="customer.credit.create"]');
  await page.attendre(`location.pathname === '/avoirs/nouveau' && document.querySelector('[data-facture="FA${annee}-0001"]')`, { delai: 8000 }).then(
    () => verifier("choix de la facture à créditer", true),
    (e) => verifier("choix de la facture à créditer", false, e.message),
  );
  verifier("5 factures émises proposées (pas les brouillons)", (await page.js(`document.querySelectorAll('[data-avoir="factures"] [data-facture]').length`)) === 5);
  verifier("pas d'avoir partiel sur un acompte", !(await page.js(`!!document.querySelector('[data-facture="FA${annee}-0003"] [data-action="partiel"]')`)));
  await capture("choix-facture");
  await page.cliquer(`[data-facture="FA${annee}-0001"] [data-action="annulation"]`);
  await page.attendre(`/^\\/avoirs\\/\\d+$/.test(location.pathname) && document.querySelector('[data-document="numero"]')`, { delai: 8000 }).then(
    () => verifier("avoir d'annulation créé", true),
    (e) => verifier("avoir d'annulation créé", false, e.message),
  );
  verifier("avoir : même TTC que la facture", (await invoquer(page, "lire_document_vente", { id: idDe(await page.js("location.pathname")) })).ok?.totaux.totalTtc === f1.totalTtc);
  verifier("issu de F…-00001", (await page.texte('[data-document="liens"]'))?.includes(`FA${annee}-0001`));
  const av1 = idDe(await page.js("location.pathname"));
  await page.cliquer('[data-action="modifier"]');
  await page.attendre(`document.querySelector('[data-editeur="annulation"]')`, { delai: 8000 }).then(
    () => verifier("annulation : lignes figées, textes modifiables", true),
    (e) => verifier("annulation : lignes figées, textes modifiables", false, e.message),
  );
  verifier("pas de grille de lignes", !(await page.js(`!!document.querySelector('[data-col="quantite"]')`)));
  await page.saisir("#pied", "Annulation : portes facturées sur la mauvaise adresse.");
  let r = await enregistrer(page);
  verifier("texte de l'avoir enregistré", r.chemin === `/avoirs/${av1}`, r.erreurs.join(" | "));
  let refus = await emettre(page);
  verifier(`avoir émis : AV${annee}-0001`, refus === null && (await numero(page)) === `AV${annee}-0001`, refus ?? (await numero(page)));
  verifier("avoir émis non supprimable (écran)", !(await page.js(`!!document.querySelector('[data-action="supprimer"]')`)));
  await page.cliquer('[data-onglet-fiche="mentions"]');
  await page.attendre(`document.querySelector('[data-document="mentions"]')`);
  verifier("mention : avoir sur facture", (await page.texte('[data-document="mentions"]')).includes(`facture n° FA${annee}-0001`));

  // La facture est « Annulée », ses bons redeviennent facturables
  await ouvrir(page, `/factures/${f1.id}`);
  verifier("bandeau « Annulée »", await page.js(`!!document.querySelector('[data-document="facture-annulee"]')`));
  verifier("état « Annulée »", await page.js(`!!document.querySelector('app-badge-etat [data-etat="annulee"]')`));
  verifier("plus d'avoir possible", !(await page.js(`!!document.querySelector('[data-action="creer_avoir"]')`)));
  await capture("facture-annulee");
  await page.aller("/factures/nouveau");
  await page.attendre(`document.querySelector('[data-bon="BL${annee}-0001"]') && document.querySelector('[data-bon="BL${annee}-0003"]')`, { delai: 8000 }).then(
    () => verifier("bons de nouveau à facturer", true),
    (e) => verifier("bons de nouveau à facturer", false, e.message),
  );

  // 2. Avoir partiel sur F…-00002 (2 h à 55 €, TVA 10 %) : trop créditer est refusé
  const av2 = await avoirPartiel(page, f2.id);
  await page.saisir(cellule(0, "quantite"), "3");
  r = await enregistrer(page);
  verifier("plus que la facture refusé", r.erreurs.some((e) => e.includes("110,00 € HT au plus")), r.erreurs.join(" | "));
  await page.saisir(cellule(0, "quantite"), "1");
  await page.saisir(cellule(0, "prixUnitaire"), "20");
  r = await enregistrer(page);
  verifier("geste commercial enregistré", r.chemin === `/avoirs/${av2}`, r.erreurs.join(" | "));
  verifier("avoir partiel : 22,00 TTC", (await total(page, "ttc")) === "22,00€", await total(page, "ttc"));
  refus = await emettre(page);
  verifier(`avoir partiel émis : AV${annee}-0002`, refus === null && (await numero(page)) === `AV${annee}-0002`, refus ?? (await numero(page)));
  const suppression = await invoquer(page, "supprimer_document_vente", { id: av2 });
  verifier("avoir émis non supprimable (base)", !!suppression.erreur, JSON.stringify(suppression));

  // Un second avoir ne peut créditer que le reste (90,00 € HT) ; son brouillon se supprime
  await ouvrir(page, `/factures/${f2.id}`);
  verifier("facture partiellement créditée : pas « Annulée »", !(await page.js(`!!document.querySelector('[data-document="facture-annulee"]')`)));
  const av3 = await avoirPartiel(page, f2.id);
  verifier("le reste est proposé (1 × 90 €)", (await page.js(`document.querySelector('${cellule(0, "quantite")}').value`)) === "1");
  await page.saisir(cellule(0, "quantite"), "2");
  await page.saisir(cellule(0, "prixUnitaire"), "55");
  r = await enregistrer(page);
  verifier("au-delà du reste refusé", r.erreurs.some((e) => e.includes("90,00 € HT au plus")), r.erreurs.join(" | "));
  await ouvrir(page, `/avoirs/${av3}`);
  await page.cliquer('[data-action="supprimer"]');
  await confirmer(page);
  await page.attendre(`location.pathname === '/avoirs'`, { delai: 8000 }).then(
    () => verifier("brouillon d'avoir supprimé", true),
    (e) => verifier("brouillon d'avoir supprimé", false, e.message),
  );

  // 3. Listes
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 2`, { delai: 8000 }).then(
    () => verifier("2 avoirs listés", true),
    async (e) => verifier("2 avoirs listés", false, (await page.textes("app-liste tbody tr")).join(" | ") || e.message),
  );
  const lignes = await page.textes("app-liste tbody tr");
  verifier("facture d'origine affichée", lignes.some((t) => t.includes(`FA${annee}-0001`)) && lignes.some((t) => t.includes(`FA${annee}-0002`)), lignes.join(" | "));
  await capture("liste-avoirs");
  await page.aller("/factures");
  await page.attendre(`document.querySelector('[data-onglet="annulee"]')`, { delai: 8000 });
  verifier("onglet « Annulées » : 1", (await page.texte('[data-onglet="annulee"]'))?.endsWith("1"), await page.texte('[data-onglet="annulee"]'));
}
