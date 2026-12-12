// Commandes et bons de livraison : devis → commande (une seule), commande saisie directement,
// livraison partielle, reliquats, brouillon qui réserve puis libère, quantité trop forte refusée,
// commande livrée, garde-fous de la commande, bon sans commande, annulation et clôture.
import { pause } from "../cdp.mjs";

const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;
const annee = String(new Date().getFullYear());
const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);

const iso = (decalage) => {
  const d = new Date();
  d.setDate(d.getDate() + decalage);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

async function confirmer(page) {
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(700);
}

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

async function ajouterArticle(page, i, code, quantite) {
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(i, "code"))})`);
  await taper(page, cellule(i, "code"), code);
  await page.attendre(`document.querySelector('[data-option-article="${code}"]')`);
  await page.js(`document.querySelector('[data-option-article="${code}"]').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))`);
  await pause(700);
  if (quantite) await page.saisir(cellule(i, "quantite"), quantite);
  await pause(200);
}

async function enregistrer(page) {
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await pause(1300);
  return { chemin: await page.js("location.pathname"), erreurs: await page.textes(".champ-erreur, [role=alert]") };
}

/** Action d'un document en lecture, avec sa confirmation. */
async function agir(page, action) {
  await page.attendre(`document.querySelector('[data-action="${action}"]')`, { delai: 8000 });
  await page.cliquer(`[data-action="${action}"]`);
  await confirmer(page);
}

const numero = (page) => page.texte('[data-document="numero"]');
const idDe = (chemin) => Number(chemin.split("/")[2]);
const lignesListe = (page) => page.textes("app-liste tbody tr");

async function ouvrir(page, chemin) {
  await page.aller(chemin);
  await page.attendre(`document.querySelector('[data-document="numero"]')`, { delai: 8000 });
}

export default async function (page, { verifier, capture }) {
  // 1. Devis accepté D…-0001 → commande C…-0001 ; une seule commande par devis
  await page.aller("/devis");
  await page.attendre(`[...document.querySelectorAll('a[data-document-lien]')].some(a => a.textContent.trim() === 'D${annee}-0001')`, { delai: 8000 });
  await page.js(`[...document.querySelectorAll('a[data-document-lien]')].find(a => a.textContent.trim() === 'D${annee}-0001').click()`);
  await page.attendre(`document.querySelector('[data-document="numero"]')?.textContent.trim() === 'D${annee}-0001'`);
  const devisId = idDe(await page.js("location.pathname"));
  await agir(page, "creer_commande");
  await page.attendre(`/^\\/commandes\\/\\d+$/.test(location.pathname) && document.querySelector('[data-document="numero"]')`, { delai: 8000 }).then(
    () => verifier("devis → commande", true),
    (e) => verifier("devis → commande", false, e.message),
  );
  verifier(`numéro C${annee}-0001`, (await numero(page)) === `C${annee}-0001`, await numero(page));
  const commande1 = idDe(await page.js("location.pathname"));
  verifier("commande issue du devis", (await page.texte('[data-document="liens"]'))?.includes(`Issu de Devis D${annee}-0001`));
  verifier("serrures à livrer (main-d'œuvre non suivie)", await page.js(`!!document.querySelector('[data-livraison="aucune"]')`));
  await ouvrir(page, `/devis/${devisId}`);
  verifier("le devis ne propose plus de commande", !(await page.js(`!!document.querySelector('[data-action="creer_commande"]')`)));
  verifier("le devis indique sa commande", (await page.texte('[data-document="liens"]'))?.includes(`Repris dans Commande C${annee}-0001`));
  const refus = await invoquer(page, "transformer_document_vente", { id: devisId, vers: "commande_client" });
  verifier("seconde commande refusée", refus.erreur?.message?.includes("a déjà une commande"), JSON.stringify(refus));

  // 2. Saisie › Commande client : portes, paumelles et pose
  await page.aller("/tableau");
  if (!(await page.js(`document.querySelector('[data-groupe="menu.create"]').getAttribute('aria-expanded') === 'true'`))) {
    await page.cliquer('[data-groupe="menu.create"]');
    await pause(200);
  }
  await page.cliquer('a[data-menu="customer.order.create"]');
  await page.attendre(`location.pathname === '/commandes/nouveau' && document.querySelector('[data-formulaire="document"]')`, { delai: 8000 });
  await choisirClient(page, "Club de voile du Lac");
  await page.saisir("#objet", "Portes du club-house");
  await page.saisir("#dateLivraison", iso(7));
  await ajouterArticle(page, 0, "POR-ALV-83", "3");
  await ajouterArticle(page, 1, "PAU-140", "6");
  await ajouterArticle(page, 2, "MO-POSE", "4");
  let r = await enregistrer(page);
  verifier("commande saisie", /^\/commandes\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  verifier(`numéro C${annee}-0002`, (await numero(page)) === `C${annee}-0002`, await numero(page));
  const commande2 = idDe(r.chemin);
  verifier("livraison prévue affichée", !!(await page.texte('[data-document="livraison-prevue"]')));

  // 3. Bon de livraison prérempli, réduit à 2 portes, validé : livraison partielle
  await agir(page, "creer_livraison");
  await page.attendre(`/^\\/bons-livraison\\/\\d+\\/modifier$/.test(location.pathname) && document.querySelector('${cellule(1, "quantite")}')`, { delai: 8000 }).then(
    () => verifier("bon de livraison préparé", true),
    (e) => verifier("bon de livraison préparé", false, e.message),
  );
  const bl1 = idDe(await page.js("location.pathname"));
  const codes = await page.js(`[...document.querySelectorAll('[data-col="code"]')].map(i => i.value)`);
  verifier("marchandises seulement (pas la pose)", JSON.stringify(codes) === JSON.stringify(["POR-ALV-83", "PAU-140"]), codes.join(", "));
  verifier("suivi sous la ligne", (await page.texte('[data-ligne-suivi="0"]')) === "Cdé 3 · déjà livré 0 · maximum 3", await page.texte('[data-ligne-suivi="0"]'));
  verifier("article figé", await page.js(`document.querySelector('${cellule(0, "code")}').readOnly`));
  await capture("bon-livraison");
  await page.saisir(cellule(0, "quantite"), "2");
  r = await enregistrer(page);
  verifier("bon enregistré", r.chemin === `/bons-livraison/${bl1}`, r.erreurs.join(" | "));
  verifier(`numéro BL${annee}-0001`, (await numero(page)) === `BL${annee}-0001`);
  await agir(page, "valider");
  await page.attendre(`document.querySelector('app-badge-etat [data-etat="valide"]')`).then(
    () => verifier("bon validé", true),
    (e) => verifier("bon validé", false, e.message),
  );
  await ouvrir(page, `/commandes/${commande2}`);
  verifier("commande « Livraison partielle »", await page.js(`!!document.querySelector('[data-livraison="partielle"]')`));
  const restes = await page.textes('[data-document="lignes"] [data-colonne="reste"]');
  verifier("reste par ligne : 1 porte, 0 paumelle, pose non suivie", JSON.stringify(restes) === JSON.stringify(["1", "0", "—"]), restes.join(", "));

  // 4. Éléments en attente de livraison : 1 porte pour C…-0002
  await page.aller("/elements-a-livrer");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length >= 1`, { delai: 8000 });
  let attente = (await lignesListe(page)).filter((t) => t.includes(`C${annee}-0002`));
  verifier("reliquat : 1 porte", attente.length === 1 && attente[0].includes("Porte intérieure"), attente.join(" | "));
  verifier("reliquat de la commande issue du devis (serrures)", (await lignesListe(page)).some((t) => t.includes(`C${annee}-0001`) && t.includes("Serrure")));
  await capture("elements-a-livrer");

  // 5. Un brouillon réserve, sa suppression libère ; trop livrer est refusé ; commande livrée
  await ouvrir(page, `/commandes/${commande2}`);
  await agir(page, "creer_livraison");
  await page.attendre(`/^\\/bons-livraison\\/\\d+\\/modifier$/.test(location.pathname) && document.querySelector('${cellule(0, "quantite")}')`, { delai: 8000 });
  const bl2 = idDe(await page.js("location.pathname"));
  await ouvrir(page, `/commandes/${commande2}`);
  verifier("tout est réservé : plus de « Créer le bon »", !(await page.js(`!!document.querySelector('[data-action="creer_livraison"]')`)));
  await ouvrir(page, `/bons-livraison/${bl2}`);
  await agir(page, "supprimer");
  await page.attendre(`location.pathname === '/bons-livraison'`).then(
    () => verifier("brouillon supprimé", true),
    (e) => verifier("brouillon supprimé", false, e.message),
  );
  await ouvrir(page, `/commandes/${commande2}`);
  await agir(page, "creer_livraison");
  await page.attendre(`/^\\/bons-livraison\\/\\d+\\/modifier$/.test(location.pathname) && document.querySelector('${cellule(0, "quantite")}')?.value === '1'`, { delai: 8000 }).then(
    () => verifier("nouveau bon : 1 porte", true),
    (e) => verifier("nouveau bon : 1 porte", false, e.message),
  );
  const bl3 = idDe(await page.js("location.pathname"));
  await page.saisir(cellule(0, "quantite"), "2");
  r = await enregistrer(page);
  verifier("livrer trop est refusé", r.erreurs.some((e) => e.includes("1 au plus")), r.erreurs.join(" | "));
  await page.saisir(cellule(0, "quantite"), "1");
  r = await enregistrer(page);
  verifier("bon de la dernière porte", r.chemin === `/bons-livraison/${bl3}`, r.erreurs.join(" | "));
  verifier(`numéro BL${annee}-0003 (le brouillon supprimé garde le sien)`, (await numero(page)) === `BL${annee}-0003`);
  await agir(page, "valider");
  await agir(page, "devalider");
  await page.attendre(`document.querySelector('app-badge-etat [data-etat="brouillon"]')`).then(
    () => verifier("dévalidé", true),
    (e) => verifier("dévalidé", false, e.message),
  );
  await agir(page, "valider");
  await ouvrir(page, `/commandes/${commande2}`);
  verifier("commande « Livrée »", await page.js(`!!document.querySelector('[data-livraison="complete"]')`));
  await capture("commande-livree");

  // 6. Commande livrée : quantité minimale, ligne non supprimable
  await page.aller(`/commandes/${commande2}/modifier`);
  await page.attendre(`document.querySelector('${cellule(0, "quantite")}')?.value === '3'`, { delai: 8000 });
  verifier("suivi dans la commande", (await page.texte('[data-ligne-suivi="0"]')) === "Cdé 3 · livré 3 · reste 0", await page.texte('[data-ligne-suivi="0"]'));
  verifier("ligne livrée non supprimable", !(await page.js(`!!document.querySelector('[aria-label="Supprimer la ligne 1"]')`)));
  verifier("pose supprimable", await page.js(`!!document.querySelector('[aria-label="Supprimer la ligne 3"]')`));
  await page.saisir(cellule(0, "quantite"), "2");
  r = await enregistrer(page);
  verifier("quantité sous le livré refusée", r.erreurs.some((e) => e.includes("3 au moins")), r.erreurs.join(" | "));

  // 7. Bon de livraison sans commande
  await page.aller("/bons-livraison/nouveau");
  await page.attendre(`document.querySelector('[data-livraison="libre"]')`, { delai: 8000 });
  verifier("C…-0001 proposée à la livraison", !!(await page.js(`document.querySelector('[data-commande="C${annee}-0001"]')`)));
  verifier("C…-0002 (livrée) absente", !(await page.js(`document.querySelector('[data-commande="C${annee}-0002"]')`)));
  await page.cliquer('[data-livraison="libre"]');
  await page.attendre(`location.pathname === '/bons-livraison/nouveau/libre'`);
  await choisirClient(page, "M. et Mme Dupont");
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await pause(200);
  await page.saisir(cellule(0, "designation"), "Étagère en chêne");
  await page.saisir(cellule(0, "unite"), "u");
  await page.saisir(cellule(0, "prixUnitaire"), "180");
  r = await enregistrer(page);
  verifier("bon sans commande enregistré", /^\/bons-livraison\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  await agir(page, "valider");
  await page.attendre(`document.querySelector('app-badge-etat [data-etat="valide"]')`).then(
    () => verifier("bon sans commande validé", true),
    (e) => verifier("bon sans commande validé", false, e.message),
  );

  // 8. Annuler une commande sans livraison ; clôturer puis rouvrir C…-0001
  await page.aller("/commandes/nouveau");
  await choisirClient(page, "Résidence Les Tilleuls");
  await ajouterArticle(page, 0, "PAU-140", "4");
  r = await enregistrer(page);
  verifier("commande des Tilleuls", /^\/commandes\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  await agir(page, "annuler");
  verifier("commande annulée", await page.js(`!!document.querySelector('app-badge-etat [data-etat="annulee"]')`));
  await ouvrir(page, `/commandes/${commande1}`);
  await agir(page, "cloturer");
  verifier("C…-0001 clôturée", await page.js(`!!document.querySelector('app-badge-etat [data-etat="cloturee"]')`));
  await page.aller("/elements-a-livrer");
  await pause(800);
  verifier("reliquat abandonné", !(await lignesListe(page)).some((t) => t.includes(`C${annee}-0001`)));
  await ouvrir(page, `/commandes/${commande1}`);
  await agir(page, "reouvrir");
  await page.aller("/elements-a-livrer");
  await page.attendre(`[...document.querySelectorAll('app-liste tbody tr')].some(tr => tr.textContent.includes('C${annee}-0001'))`, { delai: 8000 }).then(
    () => verifier("rouverte : de nouveau attendue", true),
    (e) => verifier("rouverte : de nouveau attendue", false, e.message),
  );

  // 9. Listes
  await page.aller("/commandes");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 3`, { delai: 8000 });
  verifier("onglet « À livrer » : 1", (await page.texte('[data-onglet="a_livrer"]')).endsWith("1"), await page.texte('[data-onglet="a_livrer"]'));
  await page.aller("/bons-livraison");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 3`, { delai: 8000 });
  verifier("bons liés à leur commande", (await lignesListe(page)).filter((t) => t.includes(`C${annee}-0002`)).length === 2);
  await capture("liste-bons");
}
