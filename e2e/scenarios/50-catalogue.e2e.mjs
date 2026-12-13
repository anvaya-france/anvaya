// Catalogue : exemple installé dans la base neuve, familles, ouvrages (prix calculés et
// modifiés), nouvel article (fournisseur principal, coefficient), doublon, composition
// circulaire, listes de prix, remises client, promotions, simulateur, garde-fous.
import { pause } from "../cdp.mjs";

const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);

const lignes = (page) => page.js(`document.querySelectorAll('app-liste tbody tr').length`);

async function enregistrer(page) {
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await pause(1300);
  return { chemin: await page.js("location.pathname"), erreurs: await page.textes(".champ-erreur, [role=alert]") };
}

/** Saisie dans le champ article (sans quitter le champ), puis choix de l'option. */
async function choisirArticle(page, cle, code) {
  await page.js(`(() => { const el = document.querySelector('[data-choix-article="${cle}"]'); el.focus();
    el.value = ${JSON.stringify(code)}; el.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  await page.attendre(`document.querySelector('[data-option-article="${code}"]')`);
  await page.js(`document.querySelector('[data-option-article="${code}"]').dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))`);
  await pause(200);
}

async function ouvrirArticle(page, designation) {
  await page.aller("/bibliotheque");
  await page.attendre(`[...document.querySelectorAll('a[data-article-lien]')].some(a => a.textContent.trim() === ${JSON.stringify(designation)})`, { delai: 8000 });
  await page.js(`[...document.querySelectorAll('a[data-article-lien]')].find(a => a.textContent.trim() === ${JSON.stringify(designation)}).click()`);
  await page.attendre(`document.querySelector('[data-fiche="nom"]')?.textContent.trim() === ${JSON.stringify(designation)}`);
}

async function menuLigne(page, texte, action) {
  await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find(tr => tr.textContent.includes(${JSON.stringify(texte)}))
    .querySelector('button[aria-label^="Actions pour"]').click()`);
  await page.attendre(`document.querySelector('[data-action="${action}"]')`);
  await page.cliquer(`[data-action="${action}"]`);
}

async function confirmer(page) {
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  const texte = await page.texte("dialog[open]");
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(500);
  return texte;
}

const iso = (decalage) => {
  const d = new Date();
  d.setDate(d.getDate() + decalage);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

async function simuler(page, client) {
  await page.cliquer('[data-onglet-fiche="prix"]');
  await page.attendre(`[...(document.querySelector('#simu-client')?.options ?? [])].some(o => o.textContent.includes(${JSON.stringify(client)}))`, { delai: 8000 });
  await page.choisir("#simu-client", client);
  await pause(600);
  return { origine: await page.texte('[data-simulateur="origine"]'), net: await page.texte('[data-simulateur="net"]') };
}

export default async function (page, { verifier, capture }) {
  // 1. Catalogue d'exemple : 35 articles dont 4 ouvrages, plus la fenêtre configurable et ses
  //    deux poignées (exemple du configurateur, étape C6)
  await page.aller("/bibliotheque");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 38`, { delai: 8000 }).then(
    () => verifier("catalogue d'exemple : 38 articles", true),
    async (e) => verifier("catalogue d'exemple : 38 articles", false, `${await lignes(page)} lignes`),
  );
  verifier("onglet Ouvrages : 4", (await page.texte('[data-onglet="ouvrage"]')).endsWith("4"));
  const largeur = await page.js(`(() => { const m = document.querySelector('app-shell main'); return m.scrollWidth - m.clientWidth; })()`);
  verifier("pas de défilement horizontal de la page", largeur <= 0, `${largeur} px de trop`);
  await capture("bibliotheque");

  // 2. Famille « Bois massif » : ses sous-familles comprises
  await page.cliquer('[data-famille="Bois massif"]');
  await pause(300);
  verifier("famille avec sous-familles (7 articles)", (await lignes(page)) === 7, `${await lignes(page)} lignes`);
  await page.cliquer('[data-famille="toutes"]');

  // 3. Ouvrage « Pose de parquet » : déboursé, prix et marge calculés
  await ouvrirArticle(page, "Pose de parquet chêne massif collé");
  verifier("déboursé sec 63,54 €", (await page.texte('[data-fiche="cout"]')) === "63,54 €", await page.texte('[data-fiche="cout"]'));
  verifier("prix de vente 90,234 €", (await page.texte('[data-fiche="prix"]')) === "90,234 €", await page.texte('[data-fiche="prix"]'));
  verifier("taux de marge 42,01 %", (await page.texte('[data-fiche="taux-marge"]')).includes("42,01 %"));
  await capture("ouvrage");

  // 4. Main-d'œuvre 0,45 → 0,5 h : totaux en direct, puis prix enregistré et historique
  await page.cliquer('[data-fiche="modifier"]');
  await page.attendre(`document.querySelector('#comp-qte-2')?.value === '0,45'`);
  await page.saisir("#comp-qte-2", "0,5");
  await page.attendre(`document.querySelector('[data-composition="prix"]')?.textContent.replace(/\\s+/g, ' ').trim() === '92,984 €'`).then(
    () => verifier("total de la composition en direct", true),
    (e) => verifier("total de la composition en direct", false, e.message),
  );
  let r = await enregistrer(page);
  verifier("ouvrage enregistré", /^\/bibliotheque\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  await page.attendre(`document.querySelector('[data-fiche="prix"]')?.textContent.replace(/\\s+/g, ' ').trim() === '92,984 €'`);
  await page.cliquer('[data-onglet-fiche="historique"]');
  await page.attendre(`document.querySelector('[data-historique]')`);
  verifier("historique : Modification : Composition", (await page.texte("[data-historique]")).includes("Modification : Composition"));

  // 5. Nouvel article : coefficient de la famille, fournisseur principal, code automatique
  await page.aller("/bibliotheque/nouveau");
  await page.attendre(`document.querySelector('#designation')`);
  verifier("code automatique proposé", (await page.js(`document.querySelector('#code').placeholder`)) === "Automatique");
  await page.saisir("#designation", "Tasseau sapin 27 × 40");
  await page.choisir("#uniteId", "ml -");
  await page.choisir("#familleId", "Résineux");
  await pause(200);
  // La famille donne son mode et son coefficient (hérités) : le champ reste vide, la valeur de la famille s'affiche.
  verifier("mode hérité de la famille", (await page.js(`document.querySelector('#modePrix')?.value`)) === "herite");
  verifier(
    "coefficient de la famille affiché",
    (await page.js(`document.querySelector('#coefficient')?.placeholder ?? ''`)).includes("1,35"),
    await page.js(`document.querySelector('#coefficient')?.placeholder ?? ''`),
  );
  verifier("TVA héritée de la famille", (await page.js(`document.querySelector('#tauxTvaId').selectedOptions[0]?.textContent ?? ''`)).startsWith("Héritée de la famille"));
  await page.cliquer('[data-fournisseurs="ajouter"]');
  await pause(200);
  await page.choisir("#four-0", "Scierie du Jura");
  await page.saisir("#four-prix-0", "2,4567");
  await page.saisir("#four-remise-0", "10");
  await pause(300);
  verifier("prix d'achat verrouillé par le fournisseur principal", await page.js(`document.querySelector('#prixAchat').disabled`));
  verifier("prix de vente à 4 décimales", (await page.texte('[data-prix="vente"]')) === "2,9849 €", await page.texte('[data-prix="vente"]'));
  r = await enregistrer(page);
  verifier("article créé", /^\/bibliotheque\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  await page.attendre(`document.querySelector('[data-fiche="code"]')?.textContent.trim() === 'ART00001'`).then(
    () => verifier("premier code : ART00001", true),
    (e) => verifier("premier code : ART00001", false, e.message),
  );
  verifier("fiche : coefficient hérité de la famille", (await page.texte('[data-fiche="mode"]'))?.includes("(famille)"), await page.texte('[data-fiche="mode"]'));

  // 6. Code en double refusé
  await page.aller("/bibliotheque/nouveau");
  await page.attendre(`document.querySelector('#designation')`);
  await page.saisir("#code", "art00001");
  await page.saisir("#designation", "Doublon");
  await page.saisir("#prixVente", "1");
  r = await enregistrer(page);
  verifier("code en double refusé", r.erreurs.some((e) => e.includes("« Tasseau sapin 27 × 40 »")), r.erreurs.join(" | "));

  // 7. Composition circulaire : la porte dans son propre kit
  await ouvrirArticle(page, "Kit quincaillerie de porte intérieure");
  await page.cliquer('[data-fiche="modifier"]');
  await page.attendre(`document.querySelector('[data-composant="2"]')`);
  await page.cliquer('[data-composition="ajouter"]');
  await pause(200);
  await choisirArticle(page, "comp-3", "OUV-BLOC");
  r = await enregistrer(page);
  verifier("composition circulaire refusée", r.erreurs.some((e) => e.includes("Composition circulaire")), r.erreurs.join(" | "));

  // 8. Le tarif « Professionnels » (désactivé en 45) n'est plus proposé et est refusé par la base
  const tarifs = (await invoquer(page, "lister_tarifs")).ok;
  const pros = tarifs.find((t) => t.nom === "Professionnels");
  const refus = await invoquer(page, "creer_article", {
    article: { designation: "Essai", nature: "fourniture", uniteId: 1, tauxTvaId: 1, prixAchat: 0, modePrix: "fixe", prixVente: 1,
      prixParticuliers: [{ tarifId: pros.id, quantiteMin: 0, prix: 1 }] },
  });
  verifier("prix sur un tarif désactivé refusé", refus.erreur?.champ === "prixParticuliers.0.tarifId", JSON.stringify(refus));

  // 9. Tarifs « Collectivités » et « Revendeurs », remise de la mairie, prix et promotion
  for (const nom of ["Collectivités", "Revendeurs"]) {
    await page.aller("/structure/tarifs");
    await page.cliquer('[data-tarif="nouveau"]');
    await page.saisir("#tarif-nom", nom);
    await page.cliquerTexte('[data-tarif="formulaire"] button', "Enregistrer");
    await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes(${JSON.stringify(nom)})`);
  }
  await page.aller("/clients");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 5`, { delai: 8000 });
  await menuLigne(page, "Mairie de Saint-Genis-Laval", "modifier");
  await page.attendre(`document.querySelector('#raisonSociale')?.value === 'Mairie de Saint-Genis-Laval'`);
  await page.choisir("#tarifId", "Collectivités");
  await page.cliquer('[data-remises="ajouter"]');
  await pause(200);
  await page.choisir("#rem-famille-0", "Finitions");
  await page.saisir("#rem-valeur-0", "10");
  r = await enregistrer(page);
  verifier("tarif et remise de la mairie enregistrés", /^\/clients\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  await page.cliquer('[data-onglet-fiche="tarifs"]');
  await pause(200);
  verifier("onglet Tarifs et remises", (await page.texte('[data-fiche="tarif-onglet"]')) === "Collectivités" && (await page.texte('[data-fiche="remises"]')).includes("Finitions"));

  await ouvrirArticle(page, "Serrure encastrable à clé");
  await page.cliquer('[data-fiche="modifier"]');
  await page.attendre(`document.querySelector('#designation')?.value === 'Serrure encastrable à clé'`);
  const ajouterPrix = async (i, tarif, valeur, { type = "prix", debut, fin, libelle } = {}) => {
    await page.cliquer('[data-prix-particuliers="ajouter"]');
    await pause(150);
    await page.choisir(`#prix-tarif-${i}`, tarif);
    if (type === "remise") await page.saisir(`#prix-type-${i}`, "remise");
    await page.saisir(`#prix-valeur-${i}`, valeur);
    if (debut) await page.saisir(`#prix-debut-${i}`, debut);
    if (fin) await page.saisir(`#prix-fin-${i}`, fin);
    if (libelle) await page.saisir(`#prix-libelle-${i}`, libelle);
  };
  await page.cliquer('[data-prix-particuliers="ajouter"]');
  await pause(150);
  const listes = await page.js(`[...document.querySelector('#prix-tarif-0').options].map(o => o.textContent.trim())`);
  verifier("tarif désactivé non proposé", !listes.some((o) => o.includes("Professionnels")), listes.join(", "));
  await page.choisir("#prix-tarif-0", "Tarif Collectivités");
  await page.saisir("#prix-valeur-0", "26");
  await ajouterPrix(1, "Tarif Revendeurs", "25");
  // Promotion pour tous les clients : un barème de vente daté (−5 %).
  const listes2 = await page.js(`[...document.querySelector('#prix-tarif-1').options].map(o => o.textContent.trim())`);
  verifier("listes de prix : plus de « Tous les clients »", !listes2.some((o) => o.includes("Tous les clients")), listes2.join(", "));
  await page.cliquer('[data-baremes="bar"]');
  await pause(150);
  await page.saisir("#bar-nom-0", "Promo printemps");
  await page.choisir("#bar-type-0", "Promotion");
  await page.choisir("#bar-calcul-0", "Remise sur le prix de base (%)");
  await page.saisir("#bar-valeur-0", "5");
  await page.saisir("#bar-debut-0", iso(-1));
  await page.saisir("#bar-fin-0", iso(30));
  r = await enregistrer(page);
  verifier("prix particuliers enregistrés", /^\/bibliotheque\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  let s = await simuler(page, "Mairie de Saint-Genis-Laval");
  verifier("mairie : tarif Collectivités", s.origine === "Tarif Collectivités" && s.net === "26,00 €", JSON.stringify(s));
  s = await simuler(page, "M. et Mme Dupont");
  verifier("particulier : promotion", s.origine === "Promo printemps" && s.net === "28,728 €", JSON.stringify(s));
  await capture("simulateur");
  await ouvrirArticle(page, "Vernis polyuréthane incolore");
  s = await simuler(page, "Mairie de Saint-Genis-Laval");
  verifier("mairie : remise client sur la famille", s.origine.includes("Finitions") && s.net === "32,40 €", JSON.stringify(s));

  // Vue d'ensemble : 2 prix de listes + la promotion de la serrure + les barèmes d'exemple
  // (promotion de la lasure, 2 paliers de la tablette).
  await page.aller("/tarifs-promotions");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 6`).then(
    () => verifier("Tarifs et promotions : 6 prix", true),
    async (e) => verifier("Tarifs et promotions : 6 prix", false, `${await lignes(page)} lignes`),
  );
  await page.cliquer('[data-onglet="promotions"]');
  await pause(200);
  verifier("filtre Promotions : 2", (await lignes(page)) === 2, `${await lignes(page)} lignes`);
  await page.cliquer('[data-onglet="quantites"]');
  await pause(200);
  verifier("filtre Par quantité : les paliers de la tablette", (await lignes(page)) === 2, `${await lignes(page)} lignes`);

  // Prix par quantité : la tablette au m² à 165 € à partir de 2 m², jamais sous 155 €
  await ouvrirArticle(page, "Tablette chêne massif sur mesure");
  await simuler(page, "M. et Mme Dupont");
  await page.saisir("#simu-qte", "2");
  await page.attendre(`document.querySelector('[data-simulateur="net"]')?.textContent.replace(/\\s+/g, ' ').trim() === '165,00 €'`).then(
    () => verifier("palier : 165 € à partir de 2 m²", true),
    async () => verifier("palier : 165 € à partir de 2 m²", false, await page.texte('[data-simulateur="net"]')),
  );
  await page.saisir("#simu-qte", "6");
  await page.attendre(`document.querySelector('[data-simulateur="net"]')?.textContent.replace(/\\s+/g, ' ').trim() === '155,00 €'`).then(
    () => verifier("prix minimum : 155 €", true),
    async () => verifier("prix minimum : 155 €", false, await page.texte('[data-simulateur="net"]')),
  );
  verifier("barèmes affichés dans l'onglet Prix", (await page.texte('[data-fiche="baremes-vente"]'))?.includes("Prix par quantité"));

  // Coût donné par un barème d'achat (MDF : 10,90 € au lieu de 11,50 €)
  await ouvrirArticle(page, "MDF standard 19 mm");
  verifier("coût du barème d'achat", (await page.texte('[data-fiche="cout"]'))?.trim() === "10,90 €", await page.texte('[data-fiche="cout"]'));
  verifier("source du coût affichée", (await page.texte('[data-fiche="source-cout"]'))?.includes("barème d'achat"));

  // Article sans prix : « Sur demande » (fiche, liste, ligne de devis)
  await page.aller("/bibliotheque/nouveau");
  await page.attendre(`document.querySelector('#designation')`);
  await page.saisir("#designation", "Escalier sur mesure");
  await page.choisir("#familleId", "Menuiseries");
  await pause(200);
  await page.choisir("#modePrix", "Prix fixé");
  r = await enregistrer(page);
  verifier("article sans prix créé", /^\/bibliotheque\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  await page.attendre(`document.querySelector('[data-fiche="prix"]')?.textContent.trim() === 'Sur demande'`).then(
    () => verifier("fiche : prix sur demande", true),
    async () => verifier("fiche : prix sur demande", false, await page.texte('[data-fiche="prix"]')),
  );
  const escalier = Number(r.chemin.split("/").pop());
  const preparee = (await invoquer(page, "preparer_lignes_vente", { contexte: {}, demandes: [{ articleId: escalier, quantite: 1000 }] })).ok;
  verifier("ligne de devis : prix sur demande", preparee?.[0]?.surDemande === true && preparee[0].ligne.prixUnitaire === 0, JSON.stringify(preparee?.[0]?.ligne?.prixUnitaire));
  await page.aller("/bibliotheque");
  await page.attendre(`document.querySelector('[data-prix="sur-demande"]')`, { delai: 8000 }).then(
    () => verifier("liste : « Sur demande »", true),
    (e) => verifier("liste : « Sur demande »", false, e.message),
  );

  // 10. Un tarif qui contient des prix ne se supprime pas
  await page.aller("/structure/tarifs");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('Revendeurs')`);
  await menuLigne(page, "Revendeurs", "supprimer");
  await confirmer(page);
  verifier("tarif avec des prix non supprimé", (await page.texte("app-notifications")).includes("prix d'articles"));

  // 11. Archiver un composant d'ouvrage : avertissement, puis restauration
  await ouvrirArticle(page, "Paumelle 140 mm, finition laiton");
  await page.cliquer('[data-fiche="archiver"]');
  const message = await confirmer(page);
  verifier("archivage : ouvrages concernés signalés", message.includes("Kit quincaillerie de porte intérieure"), message);
  await page.attendre(`document.querySelector('[data-fiche="archive"]')`);
  const fichePaumelle = await page.js("location.pathname");

  // 11 bis. Un article archivé n'est plus proposé sur une ligne de devis (un autre, si)
  await page.aller("/devis/nouveau");
  await page.attendre(`document.querySelector('[data-grille="ajouter"] button')`, { delai: 8000 });
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  const codeLigne = '[data-ligne="0"][data-col="code"]';
  await page.attendre(`document.querySelector(${JSON.stringify(codeLigne)})`);
  const chercher = (texte) =>
    page.js(`(() => { const el = document.querySelector(${JSON.stringify(codeLigne)}); el.focus();
      el.value = ${JSON.stringify(texte)}; el.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  await chercher("CHA-INV");
  const proposeActif = await page.attendre(`document.querySelector('[data-option-article="CHA-INV-35"]')`).then(() => true, () => false);
  await chercher("PAU-140");
  await pause(500);
  const proposeArchive = await page.js(`!!document.querySelector('[data-option-article="PAU-140"]')`);
  verifier("article archivé non proposé sur une ligne", proposeActif && !proposeArchive, `actif ${proposeActif}, archivé ${proposeArchive}`);
  // Un article archivé n'est plus dans la liste de la Bibliothèque : retour direct à sa fiche.
  await page.aller(fichePaumelle);
  await page.attendre(`document.querySelector('[data-fiche="archive"]')`, { delai: 8000 });
  await page.cliquer('[data-fiche="restaurer"]');
  await page.attendre(`!document.querySelector('[data-fiche="archive"]')`).then(
    () => verifier("article archivé puis restauré", true),
    (e) => verifier("article archivé puis restauré", false, e.message),
  );

  // 12. Fiche fournisseur : onglet Articles
  await page.aller("/fournisseurs");
  await page.attendre(`document.querySelector('app-liste tbody a')`);
  await page.cliquerTexte("app-liste tbody a", "Scierie du Jura");
  await page.attendre(`document.querySelector('[data-onglet-fiche="articles"]')`);
  await page.cliquer('[data-onglet-fiche="articles"]');
  await pause(200);
  verifier("fournisseur : onglet Articles", (await page.texte('[data-fiche="articles"]'))?.includes("Tasseau sapin 27 × 40"));

  // 13. Une famille qui contient des articles ne se supprime pas
  await page.aller("/structure/familles-articles");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('Parquets')`);
  await menuLigne(page, "Parquets", "supprimer");
  await confirmer(page);
  verifier("famille non vide non supprimée", (await page.texte("app-notifications")).includes("article(s)"));

  // 14. Codes des familles : ceux du catalogue d'exemple, puis construit à partir du nom
  const ligneParquets = await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find(tr => tr.textContent.includes('Parquets'))?.textContent ?? ''`);
  verifier("famille : code affiché", ligneParquets.includes("PARQUETS"), ligneParquets);
  await page.cliquerTexte("button", "Nouvelle famille");
  await page.attendre(`document.querySelector('#famille-nom')`);
  await page.saisir("#famille-nom", "Bois d'œuvre exotique");
  await page.cliquerTexte('[data-famille-action="formulaire"] button[type=submit]', "Enregistrer");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('BOIS_D_OEUVRE_EXOTIQ')`).then(
    () => verifier("famille : code construit à partir du nom", true),
    (e) => verifier("famille : code construit à partir du nom", false, e.message),
  );
}
