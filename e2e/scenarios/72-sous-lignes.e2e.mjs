// Sous-lignes des devis et commandes (étape C4b-1) : éco-contribution qui suit sa ligne et
// n'est jamais remisée, unités offertes par une règle (recalculées, refusables), article
// obligatoire, article lié proposé, groupe déplacé d'un bloc, totaux « dont éco-contribution »,
// devis → commande. La suite (livraisons, facture, avoir) est dans 74, qui supprime la règle.
// Après 70 : les numéros de documents vérifiés par 60-70 ne bougent pas.
import { pause } from "../cdp.mjs";

const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;

async function taper(page, selecteur, texte) {
  await page.js(`(() => { const el = document.querySelector(${JSON.stringify(selecteur)}); el.focus();
    el.value = ${JSON.stringify(texte)}; el.dispatchEvent(new Event('input', { bubbles: true })); })()`);
}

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
  await pause(800);
  if (quantite) await page.saisir(cellule(i, "quantite"), quantite);
  await pause(200);
}

/** Lignes de la grille : rattachement, code, désignation, quantité. */
const lignes = (page) =>
  page.js(`[...document.querySelectorAll('app-grille-lignes tbody tr')].map(tr => ({
    r: tr.dataset.rattachement ?? null,
    code: tr.querySelector('[data-col="code"]')?.value ?? null,
    designation: tr.querySelector('[data-col="designation"]')?.value ?? null,
    quantite: tr.querySelector('[data-col="quantite"]')?.value ?? null,
  }))`);

const resume = async (page) => JSON.stringify(await lignes(page));

/** Montant affiché « 1 234,56 € » → centimes. */
const centimes = (t) => Math.round(Number(String(t).replace(/[^\d,-]/g, "").replace(",", ".")) * 100);

async function attendreLignes(page, condition, nom, verifier, delai = 5000) {
  await page
    .attendre(`(() => { const l = [...document.querySelectorAll('app-grille-lignes tbody tr')].map(tr => ({ r: tr.dataset.rattachement ?? null,
      code: tr.querySelector('[data-col="code"]')?.value ?? null, designation: tr.querySelector('[data-col="designation"]')?.value ?? null,
      quantite: tr.querySelector('[data-col="quantite"]')?.value ?? null })); return ${condition}; })()`, { delai })
    .then(
      () => verifier(nom, true),
      async () => verifier(nom, false, await resume(page)),
    );
}

export default async function (page, { verifier, capture }) {
  // 1. Règle « 1 boîte offerte par 10 » sur la vis inox
  await page.aller("/structure/regles-prix");
  await page.cliquer('[data-regle="nouvelle"]');
  await page.attendre(`document.querySelector('#regle-nom')`);
  await page.saisir("#regle-nom", "1 boîte offerte par 10");
  await page.choisir("#regle-action", "Quantité offerte");
  await page.saisir('[data-cle="regle-condition"]', "article.code = 'VIS-INOX-550'");
  await page.saisir('[data-cle="regle-expression"]', "floor(quantite / 10)");
  await page.attendre(`document.querySelectorAll('[data-regle="formulaire"] [data-expression="valide"]').length === 2`, { delai: 5000 });
  await page.cliquerTexte('[data-regle="formulaire"] button', "Enregistrer");
  await page.attendre(`!document.querySelector('[data-regle="formulaire"]')`, { delai: 5000 }).then(
    () => verifier("règle « quantité offerte » enregistrée", true),
    async () => verifier("règle « quantité offerte » enregistrée", false, (await page.textes(".champ-erreur")).join(" | ")),
  );

  // 2. Devis : la tablette et son éco-contribution, qui suit la quantité
  await page.aller("/devis/nouveau");
  await choisirClient(page, "Club de voile du Lac");
  await ajouterArticle(page, 0, "TAB-CHE-SM", "2");
  await attendreLignes(page, `l.length === 2 && l[1].r === 'eco_contribution' && l[1].quantite === '2'`, "éco-contribution sous la tablette (2 m²)", verifier);
  verifier("désignation de l'éco-contribution", (await lignes(page))[1].designation === "dont éco-contribution ameublement");
  await page.saisir(cellule(0, "quantite"), "3");
  await attendreLignes(page, `l[1].quantite === '3'`, "éco-contribution : suit la quantité (3 m²)", verifier, 2000);
  verifier("éco-contribution : pas de bouton « Supprimer »", !(await page.js(`!!document.querySelector('tr[data-rattachement="eco_contribution"] button[aria-label^="Supprimer"]')`)));

  // 3. Vis : unités offertes recalculées (12 → 1, 25 → 2, 9 → aucune)
  await ajouterArticle(page, 2, "VIS-INOX-550", "12");
  await attendreLignes(page, `l[3]?.r === 'quantite_offerte' && l[3].designation === 'dont 1 offert' && l[3].quantite === '1'`, "12 boîtes : 1 offerte", verifier);
  await page.saisir(cellule(2, "quantite"), "25");
  await attendreLignes(page, `l[3]?.designation === 'dont 2 offerts'`, "25 boîtes : 2 offertes", verifier);
  await page.saisir(cellule(2, "quantite"), "9");
  await attendreLignes(page, `!l.some(x => x.r === 'quantite_offerte')`, "9 boîtes : plus d'unité offerte", verifier);

  // 4. Lame de terrasse : la lambourde obligatoire (× 0,4) suit la quantité
  await ajouterArticle(page, 3, "MEL-TER-27", "10");
  await attendreLignes(page, `l[4]?.r === 'obligatoire' && l[4].code === 'LAM-MEL-45' && l[4].quantite === '4'`, "lambourde obligatoire : 10 × 0,4", verifier);
  await page.saisir(cellule(3, "quantite"), "20");
  await attendreLignes(page, `l[4].quantite === '8'`, "lambourde : suit la quantité (8)", verifier, 3000);

  // 5. Sapin raboté : son éco-contribution, et la vis proposée (article lié « accessoire »)
  await ajouterArticle(page, 5, "SAP-RAB-27", "");
  await attendreLignes(page, `l[6]?.r === 'eco_contribution'`, "sapin : son éco-contribution", verifier);
  await page.attendre(`document.querySelector('[data-suggestion-ajouter="VIS-INOX-550"]')`, { delai: 3000 }).then(
    () => verifier("article lié proposé", true),
    (e) => verifier("article lié proposé", false, e.message),
  );
  await capture("suggestions");
  await page.cliquer('[data-suggestion-ajouter="VIS-INOX-550"]');
  await attendreLignes(page, `l.length === 8 && l[7].code === 'VIS-INOX-550' && l[7].r === null && l[7].quantite === '2'`, "article proposé ajouté (ligne ordinaire, × 2)", verifier);

  // 6. Unités offertes refusées : elles ne reviennent pas pendant la saisie
  await page.saisir(cellule(2, "quantite"), "12");
  await attendreLignes(page, `l[3]?.r === 'quantite_offerte'`, "12 boîtes : l'offre revient", verifier);
  await page.js(`document.querySelector('tr[data-rattachement="quantite_offerte"] button[aria-label^="Supprimer"]').click()`);
  await pause(300);
  await page.saisir(cellule(2, "quantite"), "13");
  await pause(1500);
  verifier("offre refusée : pas reproposée", !(await lignes(page)).some((x) => x.r === "quantite_offerte"), await resume(page));

  // 7. Alt+↓ : la tablette descend avec son éco-contribution, sous la vis
  await page.js(`document.querySelector('${cellule(0, "designation")}').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', altKey: true, bubbles: true }))`);
  await pause(300);
  const ordre = (await lignes(page)).slice(0, 3).map((x) => x.code);
  verifier("groupe déplacé d'un bloc", JSON.stringify(ordre) === JSON.stringify(["VIS-INOX-550", "TAB-CHE-SM", "EA-RANG"]), JSON.stringify(ordre));
  await capture("grille");

  // 8. Remise globale de 10 % : hors éco-contribution
  await page.choisir("#remiseType", "En pourcentage");
  await pause(150);
  await page.saisir("#remiseValeur", "10");
  await pause(400);
  const totaux = await page.js(`(() => { const t = document.querySelector('[data-grille="totaux"]'); return {
    brut: t.querySelector('dd').textContent, remise: t.querySelector('[data-total="remise"]').textContent,
    eco: t.querySelector('[data-total="eco"]')?.textContent.replace(/\\s+/g, ' ').trim() ?? '' }; })()`);
  // « dont éco-contribution 1,85 € HT (2,22 € TTC) » : le montant avant « HT ».
  const eco = centimes(/([\d\s\u202f\u00a0]+,\d{2})\s*€\s*HT/.exec(totaux.eco)?.[1] ?? "0");
  verifier("« dont éco-contribution » HT et TTC", eco > 0 && totaux.eco.includes("HT") && totaux.eco.includes("TTC"), totaux.eco);
  verifier("remise de 10 % hors éco-contribution", centimes(totaux.remise) === Math.round((centimes(totaux.brut) - eco) / 10), JSON.stringify(totaux));
  verifier("libellé « Remise (hors éco-contribution) »", (await page.texte('[data-grille="totaux"]')).includes("Remise (hors éco-contribution)"));

  // 9. Enregistré, relu ; finalisé, puis commande : les groupes suivent
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`/^\\/devis\\/\\d+$/.test(location.pathname)`, { delai: 8000 }).then(
    () => verifier("devis avec sous-lignes enregistré", true),
    async () => verifier("devis avec sous-lignes enregistré", false, (await page.textes(".champ-erreur, [role=alert], app-notifications")).join(" | ")),
  );
  // Éco de la tablette, lambourde obligatoire, éco du sapin (l'offre refusée n'est pas enregistrée).
  await page.attendre(`document.querySelectorAll('tr[data-rattachement]').length === 3`, { delai: 5000 }).then(
    () => verifier("fiche : 3 sous-lignes en retrait", true),
    async () => verifier("fiche : 3 sous-lignes en retrait", false, String(await page.js(`document.querySelectorAll('tr[data-rattachement]').length`))),
  );
  verifier("fiche : « dont éco-contribution »", !!(await page.texte('[data-total="eco"]')));
  await capture("devis");
  await agir(page, "finaliser");
  await agir(page, "creer_commande");
  await page.attendre(`/^\\/commandes\\/\\d+$/.test(location.pathname) && document.querySelectorAll('tr[data-rattachement]').length === 3`, { delai: 8000 }).then(
    () => verifier("commande : sous-lignes reprises", true),
    async () => verifier("commande : sous-lignes reprises", false, await page.js("location.pathname")),
  );
  await capture("commande");
  verifier("commande : « Créer le bon de livraison » proposé", await page.js(`!!document.querySelector('[data-action="creer_livraison"]')`));
}
