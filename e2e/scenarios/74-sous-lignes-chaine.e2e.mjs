// Sous-lignes dans la chaîne des ventes (étape C4b-2), sur la commande de 72 (Club de voile du
// Lac) : l'offre revient, deux bons de livraison (unité offerte d'abord gardée, puis livrée seule ;
// l'éco-contribution suit le livré ; l'article obligatoire se saisit), facture des deux bons,
// avoir partiel (retour d'1 m² : l'éco suit ; geste sur le sapin : son éco retirée). Supprime la
// règle « 1 boîte offerte par 10 » de 72 à la fin.
import { pause } from "../cdp.mjs";

const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;
const annee = String(new Date().getFullYear());
const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);

async function confirmer(page) {
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(600);
}

async function agir(page, action) {
  await page.attendre(`document.querySelector('[data-action="${action}"]')`, { delai: 8000 });
  await page.cliquer(`[data-action="${action}"]`);
  await confirmer(page);
}

async function enregistrer(page) {
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await pause(1300);
  return { chemin: await page.js("location.pathname"), erreurs: await page.textes(".champ-erreur, [role=alert]") };
}

const numero = (page) => page.texte('[data-document="numero"]');
const idDe = (chemin) => Number(chemin.split("/")[2]);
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

/** Lignes de la grille : rattachement, code, désignation, quantité, quantité saisissable. */
const lignes = (page) =>
  page.js(`[...document.querySelectorAll('app-grille-lignes tbody tr')].map(tr => ({
    r: tr.dataset.rattachement ?? null,
    code: tr.querySelector('[data-col="code"]')?.value ?? null,
    designation: tr.querySelector('[data-col="designation"]')?.value ?? null,
    quantite: tr.querySelector('[data-col="quantite"]')?.value ?? null,
    figee: tr.querySelector('[data-col="quantite"]')?.readOnly ?? null,
  }))`);
const resume = async (page) => JSON.stringify(await lignes(page));

/** Position de la première ligne qui répond à `condition` (sur { r, code, designation, quantite }). */
async function position(page, condition) {
  return (await lignes(page)).findIndex(condition);
}

/** Supprime une ligne de la grille (et ses sous-lignes) par sa position. */
async function supprimer(page, i) {
  await page.cliquer(`button[aria-label="Supprimer la ligne ${i + 1}"]`);
  await pause(250);
}

/** Retire toutes les lignes de premier niveau (avec leurs sous-lignes) sauf la première tablette et le sapin. */
async function garderTabletteEtSapin(page) {
  for (let n = 0; n < 20; n++) {
    const l = await lignes(page);
    const premiere = l.findIndex((x) => x.code === "TAB-CHE-SM");
    const i = l.findIndex((x, k) => !x.r && k !== premiere && x.code !== "SAP-RAB-27");
    if (i < 0) return;
    await supprimer(page, i);
  }
}

export default async function (page, { verifier, capture }) {
  const commandes = (await invoquer(page, "lister_documents_vente", { typeDocument: "commande_client" })).ok ?? [];
  const commande = commandes.reduce((a, b) => (b.id > (a?.id ?? 0) ? b : a), null);
  verifier("commande de 72 retrouvée", commande?.clientNom === "Club de voile du Lac", JSON.stringify(commande));

  // 1. Commande modifiée : 12 boîtes de vis, l'offre revient (nouvelle saisie)
  await page.aller(`/commandes/${commande.id}/modifier`);
  await page.attendre(`document.querySelector('${cellule(0, "quantite")}')`, { delai: 8000 });
  await page.saisir(cellule(0, "quantite"), "12");
  await page.attendre(`document.querySelector('app-grille-lignes tr[data-rattachement="quantite_offerte"]')`, { delai: 6000 }).then(
    () => verifier("commande : « dont 1 offert » revenu à 12 boîtes", true),
    async () => verifier("commande : « dont 1 offert » revenu à 12 boîtes", false, await resume(page)),
  );
  let r = await enregistrer(page);
  verifier("commande enregistrée", r.chemin === `/commandes/${commande.id}`, r.erreurs.join(" | "));

  // 2. Premier bon : groupes repris ; l'unité offerte gardée pour plus tard, 2 m², 5 lambourdes
  await agir(page, "creer_livraison");
  await page.attendre(`/^\\/bons-livraison\\/\\d+\\/modifier$/.test(location.pathname) && document.querySelector('${cellule(1, "quantite")}')`, { delai: 8000 });
  const bl1 = idDe(await page.js("location.pathname"));
  let l = await lignes(page);
  verifier("bon : unité offerte, éco et lambourde en sous-lignes", ["quantite_offerte", "eco_contribution", "obligatoire"].every((x) => l.some((y) => y.r === x)), await resume(page));
  const offert = l.findIndex((x) => x.r === "quantite_offerte");
  const lam = l.findIndex((x) => x.code === "LAM-MEL-45");
  verifier("bon : quantités des sous-lignes saisissables, pas l'éco", !l[offert].figee && !l[lam].figee && l.filter((x) => x.r === "eco_contribution").every((x) => x.figee), await resume(page));
  await supprimer(page, offert);
  const tab = await position(page, (x) => x.code === "TAB-CHE-SM");
  await page.saisir(cellule(tab, "quantite"), "2");
  await page.saisir(cellule(await position(page, (x) => x.code === "LAM-MEL-45"), "quantite"), "5");
  await pause(300);
  l = await lignes(page);
  verifier("bon : l'éco de la tablette suit (2)", l[tab + 1]?.r === "eco_contribution" && l[tab + 1].quantite === "2", await resume(page));
  r = await enregistrer(page);
  verifier("premier bon enregistré", r.chemin === `/bons-livraison/${bl1}`, r.erreurs.join(" | "));
  const numeroBl1 = await numero(page);
  await capture("bon-1");
  await agir(page, "valider");
  await page.attendre(`document.querySelector('app-badge-etat [data-etat="valide"]')`);

  // 3. Second bon : l'unité offerte part seule (détachée), la tablette restante et son éco, 3 lambourdes
  await ouvrir(page, `/commandes/${commande.id}`);
  verifier("commande : livraison partielle", await page.js(`!!document.querySelector('[data-livraison="partielle"]')`));
  await agir(page, "creer_livraison");
  await page.attendre(`/^\\/bons-livraison\\/\\d+\\/modifier$/.test(location.pathname) && document.querySelector('${cellule(0, "quantite")}')`, { delai: 8000 });
  const bl2 = idDe(await page.js("location.pathname"));
  l = await lignes(page);
  verifier("second bon : « … — 1 offert » sur sa propre ligne", !l[0].r && l[0].designation.endsWith("— 1 offert"), await resume(page));
  verifier("second bon : tablette 1 et son éco 1", l.some((x, i) => x.code === "TAB-CHE-SM" && x.quantite === "1" && l[i + 1]?.r === "eco_contribution" && l[i + 1].quantite === "1"), await resume(page));
  verifier("second bon : 3 lambourdes, détachées", l.some((x) => x.code === "LAM-MEL-45" && !x.r && x.quantite === "3"), await resume(page));
  r = await enregistrer(page);
  verifier("second bon enregistré", r.chemin === `/bons-livraison/${bl2}`, r.erreurs.join(" | "));
  const numeroBl2 = await numero(page);
  await agir(page, "valider");
  await page.attendre(`document.querySelector('app-badge-etat [data-etat="valide"]')`);
  await ouvrir(page, `/commandes/${commande.id}`);
  verifier("commande : livrée", await page.js(`!!document.querySelector('[data-livraison="complete"]')`));

  // 4. Facture des deux bons : les groupes et les éco-contributions ; émise, catégorie « biens »
  await page.aller("/factures/nouveau");
  await page.attendre(`document.querySelector('[data-bon="${numeroBl1}"]') && document.querySelector('[data-bon="${numeroBl2}"]')`, { delai: 8000 });
  await page.cliquer(`[data-bon="${numeroBl1}"] input[type=checkbox]`);
  await pause(150);
  await page.cliquer(`[data-bon="${numeroBl2}"] input[type=checkbox]`);
  await pause(150);
  await page.cliquer('[data-action="facturer-bons"]');
  await page.attendre(`/^\\/factures\\/\\d+$/.test(location.pathname) && document.querySelector('[data-document="numero"]')`, { delai: 8000 });
  const facture = idDe(await page.js("location.pathname"));
  const ecos = await page.js(`document.querySelectorAll('tr[data-rattachement="eco_contribution"]').length`);
  verifier("facture : 3 éco-contributions (tablette ×2, sapin)", ecos === 3, String(ecos));
  verifier("facture : « dont éco-contribution »", !!(await page.texte('[data-total="eco"]')));
  const refus = await emettre(page);
  verifier("facture émise", refus === null, refus);
  const lue = (await invoquer(page, "lire_document_vente", { id: facture })).ok;
  verifier("catégorie « biens » (l'éco ne fait pas une prestation)", lue?.categorieOperation === "biens", lue?.categorieOperation);
  verifier("commande entièrement facturée", !(await invoquer(page, "lire_document_vente", { id: commande.id })).ok?.actions.includes("facturer"));
  await capture("facture");

  // 5. Avoir partiel : 1 m² de tablette rendu (l'éco suit) ; geste sur le sapin (son éco retirée)
  await ouvrir(page, `/factures/${facture}`);
  await page.cliquer('[data-action="creer_avoir"]');
  await page.attendre(`document.querySelector('[data-transition="avoir"]')`);
  await page.cliquer('[data-transition="avoir"] input[value="partiel"]');
  await pause(150);
  await page.cliquerTexte('[data-transition="avoir"] button[type=submit]', "Créer");
  await page.attendre(`/^\\/avoirs\\/\\d+\\/modifier$/.test(location.pathname) && document.querySelector('${cellule(0, "quantite")}')`, { delai: 8000 });
  const avoir = idDe(await page.js("location.pathname"));
  verifier("avoir : les groupes passent", (await lignes(page)).filter((x) => x.r === "eco_contribution").length === 3, await resume(page));
  // Garder la première tablette (et son éco) et le sapin ; retirer le reste.
  await garderTabletteEtSapin(page);
  l = await lignes(page);
  verifier("avoir : tablette, son éco, sapin, son éco", JSON.stringify(l.map((x) => x.r ?? x.code)) === JSON.stringify(["TAB-CHE-SM", "eco_contribution", "SAP-RAB-27", "eco_contribution"]), await resume(page));
  await page.saisir(cellule(0, "quantite"), "1");
  await pause(300);
  l = await lignes(page);
  verifier("avoir : l'éco suit le retour (1 m²)", l[1].quantite === "1", await resume(page));
  const prixSapin = await page.js(`document.querySelector('${cellule(2, "prixUnitaire")}').value`);
  await page.saisir(cellule(2, "prixUnitaire"), String(Math.max(1, Math.floor(Number(prixSapin.replace(",", ".")) / 2))).replace(".", ","));
  verifier("avoir : l'éco d'un geste se retire", await page.js(`!!document.querySelector('button[aria-label="Supprimer la ligne 4"]')`));
  await supprimer(page, 3);
  r = await enregistrer(page);
  verifier("avoir partiel enregistré", r.chemin === `/avoirs/${avoir}`, r.erreurs.join(" | "));
  // Seule l'éco du m² rendu reste : « dont éco-contribution » = le total de cette ligne.
  const ecoRestantes = await page.js(`[...document.querySelectorAll('tr[data-rattachement="eco_contribution"]')].map(tr => tr.querySelector('td:last-child').textContent.trim())`);
  const totalEco = await page.texte('[data-total="eco"]');
  const montant = (t) => (/(\d[\d\s\u202f\u00a0]*,\d{2})\s*€/.exec(t ?? "")?.[1] ?? "").replace(/[\s\u202f\u00a0]/g, "");
  verifier(
    "avoir : seule l'éco du m² rendu (« dont éco-contribution » = sa ligne)",
    ecoRestantes.length === 1 && montant(ecoRestantes[0]) !== "" && montant(ecoRestantes[0]) === montant(totalEco),
    `${ecoRestantes.join(" | ")} / ${totalEco}`,
  );
  const refusAvoir = await emettre(page);
  verifier("avoir émis", refusAvoir === null, refusAvoir);
  verifier(`numéro d'avoir AV${annee}-…`, (await numero(page))?.startsWith(`AV${annee}`), await numero(page));
  await capture("avoir");

  // 6. La règle d'essai de 72 est supprimée (les scénarios suivants gardent leurs prix)
  await page.aller("/structure/regles-prix");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('1 boîte offerte')`, { delai: 5000 });
  await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find(tr => tr.textContent.includes('1 boîte offerte'))
    .querySelector('button[aria-label^="Actions pour"]').click()`);
  await page.attendre(`document.querySelector('[data-action="supprimer"]')`);
  await page.cliquer('[data-action="supprimer"]');
  await confirmer(page);
  await page.attendre(`!document.querySelector('app-liste tbody')?.textContent.includes('1 boîte offerte')`, { delai: 5000 }).then(
    () => verifier("règle d'essai supprimée", true),
    () => verifier("règle d'essai supprimée", false),
  );
}
