// Règles de prix et grilles à conditions : règle d'exemple listée, nouvelle règle de remise
// (valeur mal écrite soulignée, pourcentage hors limites refusé), prix expliqué par le
// simulateur (« Pourquoi ce prix ? »), grille sur la liste de prix du client et ligne à
// formule, référence inconnue soulignée ; la règle est désactivée à la fin.
import { pause } from "../cdp.mjs";

const lignes = (page) => page.js(`document.querySelectorAll('app-liste tbody tr').length`);
const net = (page) => page.texte('[data-simulateur="net"]');

async function menuLigne(page, texte, action) {
  await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find(tr => tr.textContent.includes(${JSON.stringify(texte)}))
    .querySelector('button[aria-label^="Actions pour"]').click()`);
  await page.attendre(`document.querySelector('[data-action="${action}"]')`);
  await page.cliquer(`[data-action="${action}"]`);
}

async function ouvrirArticle(page, designation) {
  await page.aller("/bibliotheque");
  await page.attendre(`[...document.querySelectorAll('a[data-article-lien]')].some(a => a.textContent.trim() === ${JSON.stringify(designation)})`, { delai: 8000 });
  await page.js(`[...document.querySelectorAll('a[data-article-lien]')].find(a => a.textContent.trim() === ${JSON.stringify(designation)}).click()`);
  await page.attendre(`document.querySelector('[data-fiche="nom"]')?.textContent.trim() === ${JSON.stringify(designation)}`);
}

/** Simulateur de l'onglet Prix : client et quantité, puis attente du prix net attendu. */
async function simuler(page, client, quantite, attendu, nom, verifier) {
  if (!(await page.js(`!!document.querySelector('#simu-client')`))) await page.cliquer('[data-onglet-fiche="prix"]');
  await page.attendre(`[...(document.querySelector('#simu-client')?.options ?? [])].some(o => o.textContent.includes(${JSON.stringify(client)}))`, { delai: 8000 });
  await page.choisir("#simu-client", client);
  await page.saisir("#simu-qte", quantite);
  await page.attendre(`document.querySelector('[data-simulateur="net"]')?.textContent.replace(/\\s+/g, ' ').trim() === ${JSON.stringify(attendu)}`).then(
    () => verifier(nom, true),
    async () => verifier(nom, false, `${await net(page)} (${await page.texte('[data-simulateur="origine"]')})`),
  );
  return page.texte('[data-simulateur="origine"]');
}

const REGLE = "Lasure −15 % dès 3 l";

export default async function (page, { verifier, capture }) {
  // 1. La règle d'exemple est listée
  await page.aller("/structure/regles-prix");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('Vis inox')`, { delai: 8000 }).then(
    () => verifier("règle d'exemple listée", true),
    (e) => verifier("règle d'exemple listée", false, e.message),
  );

  // 2. Nouvelle règle : valeur avec une virgule décimale soulignée, puis pourcentage hors limites refusé
  await page.cliquer('[data-regle="nouvelle"]');
  await page.attendre(`document.querySelector('#regle-nom')`);
  await page.saisir("#regle-nom", REGLE);
  await page.choisir("#regle-action", "Remise (%)");
  await page.saisir('[data-cle="regle-condition"]', "article.code = 'LAS-EXT' AND quantite >= 3");
  await page.saisir('[data-cle="regle-expression"]', "15,5");
  await page.attendre(`document.querySelector('[data-regle="formulaire"] [data-expression="souligne"]')?.textContent.trim() === ','`, { delai: 5000 }).then(
    () => verifier("valeur : virgule décimale soulignée", true),
    async (e) => verifier("valeur : virgule décimale soulignée", false, (await page.texte('[data-regle="formulaire"] [data-expression="etat"]')) ?? e.message),
  );
  await page.saisir('[data-cle="regle-expression"]', "150");
  await page.attendre(`document.querySelector('[data-regle="formulaire"] [data-expression="valide"]')`, { delai: 5000 });
  await page.cliquerTexte('[data-regle="formulaire"] button', "Enregistrer");
  await page.attendre(`[...document.querySelectorAll('.champ-erreur')].some(e => e.textContent.includes('de 0 à 100'))`, { delai: 5000 }).then(
    () => verifier("pourcentage hors limites refusé", true),
    async (e) => verifier("pourcentage hors limites refusé", false, (await page.textes(".champ-erreur, app-notifications")).join(" | ") || e.message),
  );
  await page.saisir('[data-cle="regle-expression"]', "15");
  await page.attendre(`document.querySelector('[data-regle="formulaire"] [data-cle="regle-expression"]')?.closest('app-champ-expression')?.querySelector('[data-expression="valide"]')`, { delai: 5000 });
  await capture("formulaire");
  await page.cliquerTexte('[data-regle="formulaire"] button', "Enregistrer");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 2 && !document.querySelector('[data-regle="formulaire"]')`, { delai: 5000 }).then(
    () => verifier("règle enregistrée : 2 règles", true),
    async () => verifier("règle enregistrée : 2 règles", false, `${await lignes(page)} lignes ; ${(await page.textes(".champ-erreur")).join(" | ")}`),
  );
  await capture("liste");

  // 3. Le simulateur : la promotion jusqu'à 2 l, la règle dès 3 l, expliquée
  await ouvrirArticle(page, "Lasure extérieure");
  let origine = await simuler(page, "M. et Mme Dupont", "1", "25,65 €", "lasure, 1 l : promotion de lancement", verifier);
  verifier("1 l : origine promotion", origine === "Promotion de lancement", origine);
  origine = await simuler(page, "M. et Mme Dupont", "3", "24,225 €", "lasure, 3 l : règle de prix (28,50 € − 15 %)", verifier);
  verifier("3 l : origine la règle", origine === `Règle « ${REGLE} »`, origine);
  await page.attendre(`document.querySelector('[data-simulateur="pourquoi"]')`).then(
    () => verifier("« Pourquoi ce prix ? » affiché", true),
    (e) => verifier("« Pourquoi ce prix ? » affiché", false, e.message),
  );
  await page.js(`(() => { const d = document.querySelector('[data-simulateur="pourquoi"]'); d.open = true; d.scrollIntoView({ block: 'center' }); })()`);
  const retenu = await page.texte('[data-simulateur="pourquoi"] [data-candidat="retenu"]');
  const autres = await page.textes('[data-simulateur="pourquoi"] [data-candidat="autre"]');
  verifier("candidat retenu : la règle", retenu?.includes(REGLE) && retenu.includes("24,225"), retenu);
  verifier("candidats écartés : prix de base et promotion", autres.some((t) => t.includes("Promotion de lancement")) && autres.length >= 2, autres.join(" | "));
  verifier("règles appliquées citées", (await page.texte('[data-simulateur="regles"]'))?.includes(REGLE));
  await capture("pourquoi");

  // 4. Grille à conditions sur la tablette : prix pour la liste « Collectivités »,
  //    ligne à formule dès 10 m² ; une référence inconnue est soulignée.
  await ouvrirArticle(page, "Tablette chêne massif sur mesure");
  await page.cliquer('[data-fiche="modifier"]');
  await page.attendre(`document.querySelector('[data-baremes="bar"]')`, { delai: 8000 });
  await page.cliquer('[data-baremes="bar"]');
  await pause(150);
  await page.saisir("#bar-nom-1", "Grille chantiers");
  await page.choisir("#bar-calcul-1", "Grille à conditions");
  await pause(150);
  await page.cliquer('[data-lignes-grille="bar-1"]');
  await pause(150);
  await page.cliquer('[data-conditions="bar-1-l0"]');
  await pause(150);
  await page.saisir('[data-cle="bar-1-l0-c0-ref"]', "client.liste");
  await page.attendre(`document.querySelector('[data-condition="0"] [data-expression="souligne"]')?.textContent.trim() === 'client.liste'`, { delai: 5000 }).then(
    () => verifier("référence inconnue soulignée", true),
    async (e) => verifier("référence inconnue soulignée", false, (await page.texte('[data-ligne-grille="0"] [data-expression="etat"]')) ?? e.message),
  );
  await page.saisir('[data-cle="bar-1-l0-c0-ref"]', "client.tarif");
  await page.saisir("#bar-1-l0-c0-val", "Collectivités");
  await page.saisir("#bar-1-l0-val", "150");
  await page.cliquer('[data-lignes-grille="bar-1"]');
  await pause(150);
  await page.cliquer('[data-conditions="bar-1-l1"]');
  await pause(150);
  await page.saisir('[data-cle="bar-1-l1-c0-ref"]', "quantite");
  await page.choisir("#bar-1-l1-c0-op", "≥");
  await page.saisir("#bar-1-l1-c0-val", "10");
  await page.choisir("#bar-1-l1-res", "Formule");
  await pause(150);
  await page.saisir('[data-cle="bar-1-l1-formule"]', "prix_base * 0.8");
  await page.saisir("#bar-1-l1-val", "180");
  await pause(600);
  await capture("grille");
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await pause(1300);
  const chemin = await page.js("location.pathname");
  verifier("grille à conditions enregistrée", /^\/bibliotheque\/\d+$/.test(chemin), (await page.textes(".champ-erreur, [role=alert]")).join(" | "));

  origine = await simuler(page, "Mairie de Saint-Genis-Laval", "1", "150,00 €", "grille : 150 € pour la liste Collectivités", verifier);
  const tableau = await page.texte('[data-fiche="baremes-vente"]');
  verifier(
    "grille lisible sur la fiche",
    tableau?.includes("Grille chantiers") && tableau.includes("client.tarif égal à Collectivités") && tableau.includes("quantite ≥ 10") && tableau.includes("prix_base * 0.8"),
    tableau,
  );
  verifier("mairie : origine la grille", origine === "Grille chantiers", origine);
  await simuler(page, "M. et Mme Dupont", "1", "180,00 €", "grille : rien pour un particulier à 1 m²", verifier);
  origine = await simuler(page, "M. et Mme Dupont", "10", "144,00 €", "grille : formule 180 × 0,8 dès 10 m²", verifier);
  verifier("10 m² : la formule bat le palier à 155 €", origine === "Grille chantiers", origine);

  // 5. La règle de l'essai est désactivée : la lasure retrouve sa promotion
  await page.aller("/structure/regles-prix");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes(${JSON.stringify(REGLE)})`, { delai: 8000 });
  await menuLigne(page, REGLE, "basculer");
  await page.attendre(`[...document.querySelectorAll('app-liste tbody tr')].find(tr => tr.textContent.includes(${JSON.stringify(REGLE)}))?.textContent.includes('Inactive')`, { delai: 5000 }).then(
    () => verifier("règle désactivée", true),
    (e) => verifier("règle désactivée", false, e.message),
  );
  await ouvrirArticle(page, "Lasure extérieure");
  await simuler(page, "M. et Mme Dupont", "3", "25,65 €", "règle désactivée : promotion à 3 l", verifier);
}
