// Devis : client à 10 %, articles de la bibliothèque (meilleur prix, promotion), deux taux,
// numérotation, mentions légales, finalisation, acceptation, modification, historique ;
// autoliquidation (TVA verrouillée), client bloqué refusé, brouillon supprimé.
import { pause } from "../cdp.mjs";

const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;
const annee = String(new Date().getFullYear());

async function menuLigne(page, texte, action) {
  await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find(tr => tr.textContent.includes(${JSON.stringify(texte)}))
    .querySelector('button[aria-label^="Actions pour"]').click()`);
  await page.attendre(`document.querySelector('[data-action="${action}"]')`);
  await page.cliquer(`[data-action="${action}"]`);
}

async function confirmer(page) {
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(600);
}

/** Saisie dans un champ sans le quitter (la liste de suggestions reste ouverte). */
async function taper(page, selecteur, texte) {
  await page.js(`(() => { const el = document.querySelector(${JSON.stringify(selecteur)}); el.focus();
    el.value = ${JSON.stringify(texte)}; el.dispatchEvent(new Event('input', { bubbles: true })); })()`);
}

async function choisirClient(page, nom) {
  await page.attendre(`document.querySelector('[data-choix-client]')`, { delai: 8000 });
  await taper(page, "[data-choix-client]", nom);
  const option = `[data-option-client="${nom}"]`;
  await page.attendre(`document.querySelector(${JSON.stringify(option)})`);
  await page.js(`document.querySelector(${JSON.stringify(option)}).dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))`);
  await page.attendre(`document.querySelector('#adresseFacturationId')`);
  await pause(300);
}

/** Nouvelle ligne, article cherché dans la cellule Code, quantité. */
async function ajouterArticle(page, i, code, quantite) {
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(i, "code"))})`);
  await taper(page, cellule(i, "code"), code);
  await page.attendre(`document.querySelector('[data-option-article="${code}"]')`);
  await page.js(`document.querySelector('[data-option-article="${code}"]').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))`);
  await pause(700); // meilleur prix et TVA du client
  if (quantite) await page.saisir(cellule(i, "quantite"), quantite);
  await pause(200);
}

const tvaDesLignes = (page) =>
  page.js(`[...document.querySelectorAll('[data-col="tauxTva"]')].map(s => s.selectedOptions[0]?.textContent.trim())`);

async function enregistrer(page) {
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await pause(1300);
  return { chemin: await page.js("location.pathname"), erreurs: await page.textes(".champ-erreur, [role=alert]") };
}

export default async function (page, { verifier, capture }) {
  // 1. Le client Dupont fait rénover son logement : TVA à 10 % par défaut.
  await page.aller("/clients");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length >= 5`, { delai: 8000 });
  await menuLigne(page, "Dupont", "modifier");
  await page.attendre(`document.querySelector('#tauxTvaId')`);
  await page.choisir("#tauxTvaId", "TVA 10 %");
  let r = await enregistrer(page);
  verifier("Dupont à 10 % par défaut", /^\/clients\/\d+$/.test(r.chemin), r.erreurs.join(" | "));

  // 2. « + Nouveau › Devis » : client, trois articles de la bibliothèque
  await page.aller("/tableau");
  await page.cliquer('[data-menu="nouveau"]');
  await page.attendre(`document.querySelector('a[data-menu="nouveau.devis"]')`);
  await page.cliquer('a[data-menu="nouveau.devis"]');
  await page.attendre(`location.pathname === '/devis/nouveau' && document.querySelector('[data-formulaire="document"]')`, { delai: 8000 });
  const validite = await page.js(`document.querySelector('#dateValidite').value`);
  verifier("validité proposée (30 jours)", /^\d{4}-\d{2}-\d{2}$/.test(validite), validite);
  await choisirClient(page, "M. et Mme Dupont");
  await page.saisir("#objet", "Pose de portes intérieures");
  await page.saisir("#dateDebutTravaux", `${annee}-12-28`);
  await ajouterArticle(page, 0, "MO-POSE", "8");
  await ajouterArticle(page, 1, "DEP-FOR");
  await ajouterArticle(page, 2, "SER-ENC", "2");
  const prixSerrure = await page.js(`document.querySelector('${cellule(2, "prixUnitaire")}').value + ' / ' + document.querySelector('${cellule(2, "remise")}').value`);
  verifier("serrure au prix de la promotion (−5 %)", prixSerrure === "30,24 / 5", prixSerrure);
  await capture("saisie");
  const tva = await tvaDesLignes(page);
  verifier("toutes les lignes au taux du client (10 %)", tva.length === 3 && tva.every((t) => t === "TVA 10 %"), tva.join(", "));
  await page.choisir(cellule(1, "tauxTva"), "TVA 20 %");
  await pause(300);
  const lignesTva = await page.textes('[data-total="tva"]');
  verifier("deux lignes de TVA (10 % et 20 %)", lignesTva.length === 2, lignesTva.join(" | "));
  verifier("total TTC en direct (601,21 €)", (await page.texte('[data-total="ttc"]')).includes("601,21"), await page.texte('[data-total="ttc"]'));

  r = await enregistrer(page);
  verifier("devis enregistré", /^\/devis\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  const urlDevis = r.chemin;
  await page.attendre(`document.querySelector('[data-document="numero"]')`);
  verifier(`numéro D${annee}-0001`, (await page.texte('[data-document="numero"]')) === `D${annee}-0001`, await page.texte('[data-document="numero"]'));
  verifier("état « En cours »", (await page.texte("app-badge-etat")) === "En cours");
  verifier("TTC enregistré = calcul en direct", (await page.texte('[data-document="ttc"]')).includes("601,21"), await page.texte('[data-document="ttc"]'));
  const tvaLue = await page.textes('[data-document="lignes"] [data-colonne="tva"]');
  verifier("TVA relue par ligne", JSON.stringify(tvaLue) === JSON.stringify(["10 %", "20 %", "10 %"]), tvaLue.join(", "));

  // 3. Mentions légales du devis
  await page.cliquer('[data-onglet-fiche="mentions"]');
  await pause(300);
  const mentions = await page.texte('[data-document="mentions"]');
  verifier("certification de TVA réduite (« Je soussigné(e) »)", mentions.includes("Je soussigné(e)"));
  verifier("date de validité", mentions.includes("Devis valable jusqu'au"));
  verifier("assureur (garantie décennale)", mentions.includes("Assurances du Bâtiment"));
  verifier("médiateur de la consommation", mentions.includes("CM2C"));
  await capture("mentions");

  // 4. Modification : une quantité ; l'historique le dit
  await page.cliquer('[data-onglet-fiche="document"]');
  await page.cliquer('[data-action="modifier"]');
  await page.attendre(`location.pathname.endsWith('/modifier') && document.querySelector('${cellule(0, "quantite")}')?.value === '8'`, { delai: 8000 });
  verifier("lignes relues dans la grille", (await tvaDesLignes(page)).join(",") === "TVA 10 %,TVA 20 %,TVA 10 %");
  await page.saisir(cellule(0, "quantite"), "9");
  r = await enregistrer(page);
  verifier("modification enregistrée", r.chemin === urlDevis, r.erreurs.join(" | "));
  await page.attendre(`document.querySelector('[data-document="ttc"]')?.textContent.includes('661,71')`).then(
    () => verifier("nouveau total (661,71 €)", true),
    async () => verifier("nouveau total (661,71 €)", false, await page.texte('[data-document="ttc"]')),
  );

  // 5. Finaliser, puis accepter : plus modifiable
  await page.cliquer('[data-action="finaliser"]');
  await confirmer(page);
  await page.attendre(`document.querySelector('app-badge-etat [data-etat="en_attente"]')`).then(
    () => verifier("finalisé : « En attente »", true),
    (e) => verifier("finalisé : « En attente »", false, e.message),
  );
  await page.cliquer('[data-action="accepter"]');
  await page.attendre(`document.querySelector('[data-transition="accepter"]')`);
  await page.cliquerTexte('[data-transition="accepter"] button[type=submit]', "Confirmer");
  await page.attendre(`document.querySelector('app-badge-etat [data-etat="accepte"]')`).then(
    () => verifier("accepté", true),
    (e) => verifier("accepté", false, e.message),
  );
  verifier("plus de « Modifier » après acceptation", !(await page.js(`!!document.querySelector('[data-action="modifier"]')`)));
  await page.cliquer('[data-onglet-fiche="historique"]');
  await page.attendre(`document.querySelectorAll('[data-historique] li').length >= 4`);
  const historique = await page.texte("[data-historique]");
  verifier(
    "historique : création, modification des lignes, finalisation, acceptation",
    ["Création", "Modification : Lignes", "Finalisé", "Accepté"].every((t) => historique.includes(t)),
    historique,
  );
  await capture("devis-accepte");

  // « Mon Tableau » lit la base : ce devis, son acceptation, et aucun devis d'exemple.
  await page.aller("/tableau");
  await page.attendre(`document.querySelector('[data-tableau="devis-recents"]')?.textContent.includes('D${annee}-0001')`, { delai: 8000 }).then(
    () => verifier("Mon Tableau : le devis dans « Devis récents »", true),
    async (e) => verifier("Mon Tableau : le devis dans « Devis récents »", false, (await page.texte("app-tableau")) ?? e.message),
  );
  const activite = (await page.texte('[data-tableau="activite"]')) ?? "";
  verifier("Mon Tableau : « Devis … accepté » dans l'activité", activite.includes(`Devis D${annee}-0001 accepté`), activite);
  verifier("Mon Tableau : taux d'acceptation de 100 %", ((await page.texte('[data-kpi="acceptation"] [data-kpi-valeur]')) ?? "").includes("100"));
  verifier("Mon Tableau : aucun devis d'exemple", !/Antoine Mercier|Boulangerie Lefèvre|SCI Les Tilleuls/.test((await page.texte("app-tableau")) ?? ""));

  // 6. Hôtel du Lac (autoliquidation) : TVA imposée et verrouillée, mention légale
  await page.aller("/devis/nouveau");
  await choisirClient(page, "Hôtel du Lac");
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await pause(200);
  verifier("TVA verrouillée pour ce client", await page.js(`!!document.querySelector('[data-col-verrouillee="tauxTva"]') && !document.querySelector('[data-col="tauxTva"]')`));
  verifier("taux imposé : autoliquidation", (await page.texte('[data-col-verrouillee="tauxTva"]')).includes("Autoliquidation"));
  await page.saisir(cellule(0, "designation"), "Pose de cloisons de chambres");
  await page.saisir(cellule(0, "prixUnitaire"), "1000");
  r = await enregistrer(page);
  verifier("devis en autoliquidation enregistré", /^\/devis\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  await page.attendre(`document.querySelector('[data-document="numero"]')`);
  verifier(`numéro suivant D${annee}-0002`, (await page.texte('[data-document="numero"]')) === `D${annee}-0002`);
  await page.cliquer('[data-onglet-fiche="mentions"]');
  await pause(300);
  verifier("mention « 283-2 nonies »", (await page.texte('[data-document="mentions"]')).includes("283-2 nonies"));

  // 7. Mairie (client bloqué) : bandeau, enregistrement refusé
  await page.aller("/devis/nouveau");
  await choisirClient(page, "Mairie de Saint-Genis-Laval");
  verifier("bandeau « Client bloqué »", (await page.texte('[data-editeur="bloque"]'))?.includes("Litige en cours"));
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await pause(200);
  await page.saisir(cellule(0, "designation"), "Rayonnages");
  await page.saisir(cellule(0, "prixUnitaire"), "500");
  r = await enregistrer(page);
  verifier("client bloqué refusé", r.chemin === "/devis/nouveau" && r.erreurs.some((e) => e.includes("bloqué")), r.erreurs.join(" | "));
  await capture("client-bloque");
  // Quitter sans enregistrer (confirmation)
  await page.js(`location.href = '/devis'`);
  await pause(800);

  // 8. Brouillon supprimé depuis la liste
  await page.aller("/devis/nouveau");
  await choisirClient(page, "Club de voile du Lac");
  await page.cliquerTexte('[data-grille="ajouter"] button', "Titre");
  await pause(200);
  await page.saisir(cellule(0, "designation"), "Brouillon à supprimer");
  r = await enregistrer(page);
  verifier("brouillon enregistré", /^\/devis\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  await page.aller("/devis");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 3`, { delai: 8000 });
  verifier("onglet « Accepté » : 1", (await page.texte('[data-onglet="accepte"]')).endsWith("1"), await page.texte('[data-onglet="accepte"]'));
  await menuLigne(page, "Club de voile", "supprimer");
  await confirmer(page);
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 2`).then(
    () => verifier("brouillon supprimé", true),
    (e) => verifier("brouillon supprimé", false, e.message),
  );
  await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find(tr => tr.textContent.includes('D${annee}-0001'))
    .querySelector('button[aria-label^="Actions pour"]').click()`);
  await page.attendre(`document.querySelector('[data-action="dupliquer"]')`);
  verifier("devis accepté : pas de « Supprimer »", !(await page.js(`!!document.querySelector('[data-action="supprimer"]')`)));
  await page.js(`document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))`);
  await capture("liste");
}
