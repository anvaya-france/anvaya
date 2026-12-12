// Données d'articles (étape C4a) : propriétés (Structure, famille, article, Bibliothèque,
// règle de prix), références (recherche, ligne de devis), articles liés, médias (image
// servie par le protocole « media », PDF, retrait) et barème d'éco-contribution.
// Ne crée ni article ni document ; la règle d'essai est supprimée à la fin.
import { writeFileSync } from "node:fs";
import { join } from "node:path";

import { pause } from "../cdp.mjs";

const PNG = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
const lignes = (page) => page.js(`document.querySelectorAll('app-liste tbody tr').length`);

async function menuLigne(page, texte, action, conteneur = "app-liste tbody tr") {
  await page.js(`[...document.querySelectorAll(${JSON.stringify(conteneur)})].find(tr => tr.textContent.includes(${JSON.stringify(texte)}))
    .querySelector('button[aria-label^="Actions pour"]').click()`);
  await page.attendre(`document.querySelector('[data-action="${action}"]')`);
  await page.cliquer(`[data-action="${action}"]`);
}

async function confirmer(page) {
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(500);
}

async function ouvrirArticle(page, designation) {
  await page.aller("/bibliotheque");
  await page.attendre(`[...document.querySelectorAll('a[data-article-lien]')].some(a => a.textContent.trim() === ${JSON.stringify(designation)})`, { delai: 8000 });
  await page.js(`[...document.querySelectorAll('a[data-article-lien]')].find(a => a.textContent.trim() === ${JSON.stringify(designation)}).click()`);
  await page.attendre(`document.querySelector('[data-fiche="nom"]')?.textContent.trim() === ${JSON.stringify(designation)}`);
}

async function onglet(page, id) {
  await page.cliquer(`[data-onglet-fiche="${id}"]`);
  await pause(250);
}

async function taper(page, selecteur, texte) {
  await page.js(`(() => { const el = document.querySelector(${JSON.stringify(selecteur)}); el.focus();
    el.value = ${JSON.stringify(texte)}; el.dispatchEvent(new Event('input', { bubbles: true })); })()`);
}

async function enregistrerArticle(page) {
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await pause(1300);
  return { chemin: await page.js("location.pathname"), erreurs: await page.textes(".champ-erreur, [role=alert]") };
}

const texteDe = (page, sel) => page.js(`document.querySelector(${JSON.stringify(sel)})?.textContent.replace(/\\s+/g, ' ').trim() ?? null`);

export default async function (page, { verifier, capture, dossierDonnees }) {
  // 1. Structure › Propriétés des articles
  await page.aller("/structure/proprietes");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 3`, { delai: 8000 }).then(
    () => verifier("propriétés d'exemple : 3", true),
    async () => verifier("propriétés d'exemple : 3", false, `${await lignes(page)} lignes`),
  );
  await page.cliquer('[data-propriete="nouvelle"]');
  await page.attendre(`document.querySelector('#prop-nom')`);
  await page.saisir("#prop-nom", "Désignation bis");
  await page.saisir("#prop-code", "designation");
  await page.cliquerTexte('[data-propriete="formulaire"] button', "Enregistrer");
  await page.attendre(`[...document.querySelectorAll('.champ-erreur')].some(e => e.textContent.includes('article.designation'))`, { delai: 5000 }).then(
    () => verifier("code « designation » refusé", true),
    async () => verifier("code « designation » refusé", false, (await page.textes(".champ-erreur, app-notifications")).join(" | ")),
  );
  await page.saisir("#prop-nom", "Finition");
  await page.saisir("#prop-code", "");
  await page.choisir("#prop-type", "Liste de valeurs");
  await pause(200);
  for (const [j, libelle] of ["Brut", "Raboté", "Poncé"].entries()) {
    await page.cliquer('[data-propriete="ajouter-valeur"]');
    await pause(100);
    await page.saisir(`#prop-valeur-${j}`, libelle);
  }
  await capture("propriete");
  await page.cliquerTexte('[data-propriete="formulaire"] button', "Enregistrer");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 4 && !document.querySelector('[data-propriete="formulaire"]')`, { delai: 5000 }).then(
    () => verifier("propriété « Finition » créée (code construit)", true),
    async () => verifier("propriété « Finition » créée (code construit)", false, (await page.textes(".champ-erreur")).join(" | ")),
  );
  verifier("valeurs de la liste", (await page.texte("app-liste tbody"))?.includes("Brut, Raboté, Poncé"));
  await menuLigne(page, "Essence", "supprimer");
  await confirmer(page);
  verifier("propriété utilisée : suppression refusée", (await page.texte("app-notifications"))?.includes("article(s)"), await page.texte("app-notifications"));

  // 2. Familles › Résineux : propriétés héritées, « Finition » obligatoire
  await page.aller("/structure/familles-articles");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('Résineux')`, { delai: 8000 });
  await menuLigne(page, "Résineux", "modifier");
  await page.attendre(`document.querySelector('[data-famille="heritees"]')`);
  const heritees = await texteDe(page, '[data-famille="heritees"]');
  verifier("propriétés héritées de « Bois massif »", heritees?.includes("Essence") && heritees.includes("Bois massif"), heritees);
  await page.cliquer('[data-famille="ajouter-propriete"]');
  await pause(150);
  await page.choisir("#famille-prop-0", "Finition");
  await page.js(`document.querySelector('#famille-prop-oblig-0').click()`);
  await page.cliquerTexte('[data-famille-action="formulaire"] button', "Enregistrer");
  await page.attendre(`!document.querySelector('[data-famille-action="formulaire"]')`, { delai: 5000 }).then(
    () => verifier("famille enregistrée avec « Finition » obligatoire", true),
    async () => verifier("famille enregistrée avec « Finition » obligatoire", false, (await page.textes(".champ-erreur, app-notifications")).join(" | ")),
  );

  // 3. Sapin raboté : propriétés obligatoire et bornée, code-barres, référence, article lié, éco-contribution
  await ouvrirArticle(page, "Sapin raboté 27 × 200 mm");
  await page.cliquer('[data-fiche="modifier"]');
  await page.attendre(`document.querySelector('#prop-finition')`, { delai: 8000 });
  verifier("propriétés attendues dans le formulaire", await page.js(`!!document.querySelector('#prop-essence') && !!document.querySelector('#prop-classe_emploi')`));
  let r = await enregistrerArticle(page);
  verifier("« Finition » obligatoire", r.erreurs.some((e) => e.includes("obligatoire")) && r.chemin.endsWith("/modifier"), `${r.chemin} : ${r.erreurs.join(" | ")}`);
  await page.choisir("#prop-finition", "Raboté");
  await page.saisir("#prop-classe_emploi", "7");
  r = await enregistrerArticle(page);
  verifier("classe d'emploi bornée (1 à 5)", r.erreurs.some((e) => e.includes("entre 1 et 5")), `${r.chemin} : ${r.erreurs.join(" | ")}`);
  await page.saisir("#prop-classe_emploi", "2");
  await page.saisir("#codeBarre", "3760000000017");
  await page.cliquer('[data-references="ajouter"]');
  await pause(100);
  await page.saisir("#ref-0", "SR-27-AT");
  await page.cliquer('[data-associations="ajouter"]');
  await pause(100);
  await page.choisir("#lie-type-0", "Accessoire");
  await taper(page, '[data-choix-article="lie-0"]', "VIS-INOX");
  await page.attendre(`document.querySelector('[data-option-article="VIS-INOX-550"]')`);
  await page.js(`document.querySelector('[data-option-article="VIS-INOX-550"]').dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))`);
  await page.saisir("#lie-qte-0", "2");
  await page.cliquer('[data-eco="ajouter"]');
  await pause(100);
  await page.choisir("#eco-filiere-0", "Autre");
  await page.choisir("#eco-source-0", "Montant");
  await pause(100);
  await page.saisir("#eco-montant-0", "0,05");
  await capture("formulaire");
  r = await enregistrerArticle(page);
  verifier("article enregistré", /^\/bibliotheque\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  verifier("fiche : finition « Raboté »", (await texteDe(page, '[data-propriete-valeur="finition"]')) === "Raboté");
  verifier("fiche : essence « Sapin »", (await texteDe(page, '[data-propriete-valeur="essence"]')) === "Sapin");
  verifier("fiche : référence", (await page.textes('[data-fiche="reference"]')).includes("SR-27-AT"));
  verifier("fiche : éco-contribution sous le prix", (await texteDe(page, '[data-fiche="eco"]'))?.includes("0,05"), await texteDe(page, '[data-fiche="eco"]'));
  await capture("fiche");
  await onglet(page, "lies");
  verifier("articles liés : la vis, accessoire × 2", (await texteDe(page, '[data-fiche="associations"]'))?.includes("Accessoire · 2"), await texteDe(page, '[data-fiche="associations"]'));
  await onglet(page, "historique");
  const historique = await texteDe(page, "[data-historique]");
  verifier(
    "historique des données d'article",
    ["Propriétés", "Références", "Articles liés", "Éco-contribution", "Code-barres"].every((c) => historique?.includes(c)),
    historique,
  );
  const fiche = await page.js("location.pathname");

  // 4. Médias : image (servie par le protocole « media »), doublon refusé, PDF retiré
  const png = join(dossierDonnees, "sapin.png");
  const pdf = join(dossierDonnees, "notice-sapin.pdf");
  writeFileSync(png, Buffer.from(PNG, "base64"));
  writeFileSync(pdf, "%PDF-1.4\n% notice d'essai\n");
  await onglet(page, "medias");
  await page.js(`window.__e2eDialogues = { ouvrir: () => ${JSON.stringify(png)} }`);
  await page.cliquer('[data-medias="fichier"]');
  await page.attendre(`(() => { const i = document.querySelector('[data-medias="images"] img'); return i && i.complete && i.naturalWidth > 0; })()`, { delai: 8000 }).then(
    () => verifier("image affichée (protocole « media »)", true),
    async () => verifier("image affichée (protocole « media »)", false, await page.texte("app-notifications")),
  );
  verifier("image principale dans l'en-tête", await page.js(`!!document.querySelector('[data-fiche="image"]')`));
  verifier("rôle : image principale", await page.js(`!!document.querySelector('[data-media-role="principal"]')`));
  await page.cliquer('[data-medias="fichier"]');
  await page.attendre(`document.querySelector('app-notifications')?.textContent.includes('déjà')`, { delai: 5000 }).then(
    () => verifier("même fichier : refusé", true),
    async () => verifier("même fichier : refusé", false, await page.texte("app-notifications")),
  );
  await page.js(`window.__e2eDialogues = { ouvrir: () => ${JSON.stringify(pdf)} }`);
  await page.cliquer('[data-medias="fichier"]');
  await page.attendre(`document.querySelector('[data-medias="documents"]')?.textContent.includes('Fiche technique')`, { delai: 5000 }).then(
    () => verifier("PDF : fiche technique", true),
    async () => verifier("PDF : fiche technique", false, await texteDe(page, '[data-medias="documents"]')),
  );
  await capture("medias");
  await menuLigne(page, "notice-sapin.pdf", "retirer", '[data-medias="documents"] tr');
  await confirmer(page);
  await page.attendre(`!document.querySelector('[data-media="notice-sapin.pdf"]')`, { delai: 5000 }).then(
    () => verifier("PDF retiré", true),
    (e) => verifier("PDF retiré", false, e.message),
  );
  await page.js(`delete window.__e2eDialogues`);
  await onglet(page, "historique");
  await pause(300);
  verifier("historique : médias", (await texteDe(page, "[data-historique]"))?.includes("Médias"));

  // 5. Lié depuis
  await ouvrirArticle(page, "Vis inox A2 5 × 50 (boîte de 200)");
  await onglet(page, "lies");
  verifier("« Lié depuis » le sapin", (await texteDe(page, '[data-fiche="liees-depuis"]'))?.includes("Sapin raboté"));

  // 6. Bibliothèque : filtre sur l'essence, recherche par référence, vignette
  await page.aller("/bibliotheque");
  await page.attendre(`document.querySelector('[data-filtre-propriete="essence"]')`, { delai: 8000 });
  await page.choisir('[data-filtre-propriete="essence"]', "Chêne");
  await pause(300);
  verifier("filtre « Chêne » : 6 articles", (await lignes(page)) === 6, `${await lignes(page)} lignes`);
  await page.cliquer('[data-famille="Bois massif"]');
  await pause(300);
  verifier("chêne dans « Bois massif » : 3", (await lignes(page)) === 3, `${await lignes(page)} lignes`);
  await page.cliquer('[data-famille="toutes"]');
  await page.choisir('[data-filtre-propriete="essence"]', "tous");
  await page.saisir('[data-liste="recherche"]', "SE-4050");
  await pause(400);
  verifier("recherche par référence fabricant", (await texteDe(page, "app-liste tbody"))?.includes("Serrure encastrable"), `${await lignes(page)} lignes`);
  await page.saisir('[data-liste="recherche"]', "");
  await pause(300);
  verifier("vignette du sapin dans la liste", await page.js(`!!document.querySelector('[data-vignette]')`));

  // 7. Règle de prix sur une propriété : la plinthe en chêne, pas le sapin
  await page.aller("/structure/regles-prix");
  await page.cliquer('[data-regle="nouvelle"]');
  await page.attendre(`document.querySelector('#regle-nom')`);
  await page.saisir("#regle-nom", "Chêne −5 %");
  await page.saisir('[data-cle="regle-condition"]', "article.esence = 'chene'");
  await page.attendre(`document.querySelector('[data-regle="formulaire"] [data-expression="erreur"]')?.textContent.includes('Vouliez-vous dire')`, { delai: 5000 }).then(
    () => verifier("propriété mal écrite : « Vouliez-vous dire »", true),
    async (e) => verifier("propriété mal écrite : « Vouliez-vous dire »", false, (await texteDe(page, '[data-regle="formulaire"] [data-expression="etat"]')) ?? e.message),
  );
  await page.saisir('[data-cle="regle-condition"]', "article.essence = 'chene'");
  await page.saisir('[data-cle="regle-expression"]', "5");
  await page.attendre(`document.querySelectorAll('[data-regle="formulaire"] [data-expression="valide"]').length === 2`, { delai: 5000 });
  await page.cliquerTexte('[data-regle="formulaire"] button', "Enregistrer");
  await page.attendre(`!document.querySelector('[data-regle="formulaire"]')`, { delai: 5000 });
  await ouvrirArticle(page, "Plinthe chêne massif 70 × 10 mm");
  await onglet(page, "prix");
  await page.attendre(`[...(document.querySelector('#simu-client')?.options ?? [])].some(o => o.textContent.includes('Dupont'))`, { delai: 8000 });
  await page.choisir("#simu-client", "M. et Mme Dupont");
  await page.attendre(`document.querySelector('[data-simulateur="origine"]')?.textContent.includes('Chêne −5 %')`, { delai: 5000 }).then(
    () => verifier("règle sur l'essence : appliquée au chêne", true),
    async () => verifier("règle sur l'essence : appliquée au chêne", false, await texteDe(page, '[data-simulateur="origine"]')),
  );
  await page.aller(fiche);
  await page.attendre(`document.querySelector('[data-fiche="nom"]')`);
  await onglet(page, "prix");
  await page.attendre(`[...(document.querySelector('#simu-client')?.options ?? [])].some(o => o.textContent.includes('Dupont'))`, { delai: 8000 });
  await page.choisir("#simu-client", "M. et Mme Dupont");
  await pause(700);
  verifier("règle sur l'essence : pas pour le sapin", !(await texteDe(page, '[data-simulateur="origine"]'))?.includes("Chêne"), await texteDe(page, '[data-simulateur="origine"]'));
  await page.aller("/structure/regles-prix");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('Chêne −5 %')`, { delai: 5000 });
  await menuLigne(page, "Chêne −5 %", "supprimer");
  await confirmer(page);
  await page.attendre(`!document.querySelector('app-liste tbody')?.textContent.includes('Chêne −5 %')`, { delai: 5000 }).then(
    () => verifier("règle d'essai supprimée", true),
    (e) => verifier("règle d'essai supprimée", false, e.message),
  );

  // 8. Ligne de devis : la référence et le code-barres trouvent leur article (sans enregistrer)
  await page.aller("/devis/nouveau");
  await page.attendre(`document.querySelector('[data-grille="ajouter"] button')`, { delai: 8000 });
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await page.attendre(`document.querySelector('[data-ligne="0"][data-col="code"]')`);
  await taper(page, '[data-ligne="0"][data-col="code"]', "SE-4050");
  await page.attendre(`document.querySelector('[data-option-article="SER-ENC"]')`, { delai: 3000 }).then(
    () => verifier("ligne de devis : trouvée par sa référence", true),
    (e) => verifier("ligne de devis : trouvée par sa référence", false, e.message),
  );
  await taper(page, '[data-ligne="0"][data-col="code"]', "3760000000017");
  await page.attendre(`document.querySelector('[data-option-article="SAP-RAB-27"]')`, { delai: 3000 }).then(
    () => verifier("ligne de devis : trouvée par son code-barres", true),
    (e) => verifier("ligne de devis : trouvée par son code-barres", false, e.message),
  );
  await page.aller("/structure/eco-contributions", { strict: false });
  if (await page.js(`!!document.querySelector('dialog[open] [data-confirmation="confirmer"]')`)) await confirmer(page);

  // 9. Barème éco-contribution : la tablette suit la ligne du barème ; ligne utilisée gardée
  await page.attendre(`location.pathname === '/structure/eco-contributions' && document.querySelectorAll('app-liste tbody tr').length === 3`, { delai: 8000 }).then(
    () => verifier("barème d'exemple : 3 lignes", true),
    async () => verifier("barème d'exemple : 3 lignes", false, `${await lignes(page)} lignes`),
  );
  await menuLigne(page, "EA-RANG", "modifier");
  await page.attendre(`document.querySelector('#eco-montant')`);
  await page.saisir("#eco-montant", "0,60");
  await page.cliquerTexte('[data-eco-bareme="formulaire"] button', "Enregistrer");
  await page.attendre(`!document.querySelector('[data-eco-bareme="formulaire"]')`, { delai: 5000 });
  await ouvrirArticle(page, "Tablette chêne massif sur mesure");
  verifier("tablette : éco-contribution 0,60 €", (await texteDe(page, '[data-fiche="eco"]'))?.includes("0,60"), await texteDe(page, '[data-fiche="eco"]'));
  await onglet(page, "prix");
  await page.attendre(`[...(document.querySelector('#simu-client')?.options ?? [])].some(o => o.textContent.includes('Dupont'))`, { delai: 8000 });
  await page.choisir("#simu-client", "M. et Mme Dupont");
  await page.attendre(`document.querySelector('[data-simulateur="eco"]')?.textContent.includes('0,60')`, { delai: 5000 }).then(
    () => verifier("simulateur : + éco-contribution 0,60 €", true),
    async () => verifier("simulateur : + éco-contribution 0,60 €", false, await texteDe(page, '[data-simulateur="eco"]')),
  );
  verifier("prix net inchangé (180 €)", (await texteDe(page, '[data-simulateur="net"]')) === "180,00 €", await texteDe(page, '[data-simulateur="net"]'));
  await capture("simulateur-eco");
  await page.aller("/structure/eco-contributions");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 3`, { delai: 8000 });
  await menuLigne(page, "EA-RANG", "supprimer");
  await confirmer(page);
  verifier("ligne utilisée : suppression refusée", (await page.texte("app-notifications"))?.includes("désactivez-la"), await page.texte("app-notifications"));
  await menuLigne(page, "EA-RANG", "basculer");
  await page.attendre(`[...document.querySelectorAll('app-liste tbody tr')].find(tr => tr.textContent.includes('EA-RANG'))?.textContent.includes('Inactive')`, { delai: 5000 });
  await ouvrirArticle(page, "Tablette chêne massif sur mesure");
  verifier("ligne désactivée : gardée par l'article", (await texteDe(page, '[data-fiche="eco"]'))?.includes("0,60"));
  await page.aller("/structure/eco-contributions");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 3`, { delai: 8000 });
  await menuLigne(page, "EA-RANG", "basculer");
  await page.attendre(`[...document.querySelectorAll('app-liste tbody tr')].find(tr => tr.textContent.includes('EA-RANG'))?.textContent.includes('Active')`, { delai: 5000 }).then(
    () => verifier("ligne réactivée", true),
    (e) => verifier("ligne réactivée", false, e.message),
  );
}
