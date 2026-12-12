// Produits configurés sur les devis (étape C7a) : la fenêtre de l'exemple choisie dans la grille
// ouvre l'assistant ; « Appliquer » remplit la ligne (texte, réponses, prix) et ajoute la pose en
// sous-ligne, qui suit la quantité ; « Configurer » rouvre l'assistant sur le récapitulatif ;
// « Annuler » rend une ligne vide ; la copie se relit sur la fiche et sur la commande.
// Après les exemples du configurateur (80-86), avant 88 et 90.
import { pause } from "../cdp.mjs";

const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;
const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();
/** « 1 234,56 € », « + 8,00 € » → centimes. */
const centimes = (t) => Math.round(Number(String(t).replace(/[^\d,-]/g, "").replace(",", ".")) * 100);
/** Centimes → prix d'une cellule de la grille (« 900 », « 900,5 »). */
const cellulePrix = (c) => (c % 100 === 0 ? String(c / 100) : (c / 100).toFixed(2).replace(/0$/, "").replace(".", ","));
const prixAffiche = (page) => page.texte('dialog[open] [data-configurateur="prix-unitaire"]');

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

/** Nouvelle ligne, article cherché dans la cellule Code (sans saisir de quantité). */
async function choisirArticle(page, i, code) {
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(i, "code"))})`);
  await taper(page, cellule(i, "code"), code);
  await page.attendre(`document.querySelector('[data-option-article="${code}"]')`);
  await page.js(`document.querySelector('[data-option-article="${code}"]').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))`);
}

/** Lignes de la grille : rattachement, code, désignation, quantité, prix. */
const lignes = (page) =>
  page.js(`[...document.querySelectorAll('app-grille-lignes tbody tr')].map(tr => ({
    r: tr.dataset.rattachement ?? null,
    type: tr.dataset.type ?? null,
    code: tr.querySelector('[data-col="code"]')?.value ?? null,
    designation: tr.querySelector('[data-col="designation"]')?.value ?? null,
    quantite: tr.querySelector('[data-col="quantite"]')?.value ?? null,
    prix: tr.querySelector('[data-col="prixUnitaire"]')?.value ?? null,
  }))`);

async function attendreLignes(page, condition, nom, verifier, delai = 6000) {
  await page
    .attendre(`(() => { const l = [...document.querySelectorAll('app-grille-lignes tbody tr')].map(tr => ({ r: tr.dataset.rattachement ?? null,
      type: tr.dataset.type ?? null, code: tr.querySelector('[data-col="code"]')?.value ?? null,
      designation: tr.querySelector('[data-col="designation"]')?.value ?? null, quantite: tr.querySelector('[data-col="quantite"]')?.value ?? null,
      prix: tr.querySelector('[data-col="prixUnitaire"]')?.value ?? null })); return ${condition}; })()`, { delai })
    .then(
      () => verifier(nom, true),
      async () => verifier(nom, false, JSON.stringify(await lignes(page))),
    );
}

/** Attend le prix affiché par l'assistant. */
async function attendrePrix(page, attendu, verifier, libelle) {
  await page
    .attendre(`(document.querySelector('dialog[open] [data-configurateur="prix-unitaire"]')?.textContent ?? '').replace(/[\\s  ]+/g, ' ').trim() === ${JSON.stringify(attendu)}`, { delai: 6000 })
    .then(
      () => verifier(libelle, true),
      async () => verifier(libelle, false, await page.texte('dialog[open] [data-configurateur="prix-unitaire"]')),
    );
}

async function etape(page, code) {
  await page.cliquer(`dialog[open] [data-etape="${code}"]`);
  await page.attendre(`document.querySelector('dialog[open] [data-etape-active="${code}"]')`);
}

async function nombre(page, chemin, valeur) {
  await page.saisir(`dialog[open] input[data-question="${chemin}"]`, valeur);
  await pause(400);
}

async function appliquer(page, verifier, libelle) {
  await page.attendre(`!document.querySelector('[data-configuration-ligne="appliquer"]')?.disabled`, { delai: 6000 });
  await page.cliquer('[data-configuration-ligne="appliquer"]');
  await page.attendre(`!document.querySelector('dialog[open][data-configuration-ligne]')`, { delai: 6000 }).then(
    () => verifier(libelle, true),
    async () => verifier(libelle, false, await page.texte("dialog[open]")),
  );
}

export default async function (page, { verifier, capture }) {
  // 1. Devis : la fenêtre choisie dans la grille ouvre l'assistant, sans prix catalogue
  await page.aller("/devis/nouveau");
  await choisirClient(page, "Club de voile du Lac");
  await choisirArticle(page, 0, "FEN-BOIS-SM");
  await page.attendre(`document.querySelector('dialog[open][data-configuration-ligne] [data-configurateur="prix-unitaire"]')`, { delai: 8000 }).then(
    () => verifier("l'assistant s'ouvre sur la ligne", true),
    async () => verifier("l'assistant s'ouvre sur la ligne", false, await page.texte("main")),
  );
  verifier("« Appliquer » proposé", await page.js(`!!document.querySelector('[data-configuration-ligne="appliquer"]')`));

  // 2. 1 200 × 1 450 mm, avec pose : la pose est à part du prix du produit (prix de la grille de
  // cette fenêtre, réglée par le scénario 84)
  await etape(page, "dimensions");
  await nombre(page, "largeur", "1200");
  await nombre(page, "hauteur", "1450");
  await page.attendre(`document.querySelector('dialog[open] [data-configurateur="texte"], dialog[open] [data-question="largeur"]') && !document.querySelector('dialog[open] [data-configurateur="calcul"]')`, { delai: 6000 });
  await pause(500);
  const produit = espaces(await prixAffiche(page));
  verifier("assistant : un prix pour ces dimensions", /^\d[\d ]*,\d{2} €$/.test(produit), produit);
  await etape(page, "pose");
  await page.cliquer('dialog[open] [data-question="pose"]');
  await page.attendre(`document.querySelector('dialog[open] [data-ajout="MO-POSE"]')`, { delai: 6000 }).then(
    () => verifier("pose : ajoutée en ligne séparée", true),
    () => verifier("pose : ajoutée en ligne séparée", false),
  );
  await attendrePrix(page, produit, verifier, "le prix du produit ne compte pas la pose");
  await capture("assistant");
  await appliquer(page, verifier, "configuration appliquée");

  // 3. La ligne : texte, prix configuré, la pose en sous-ligne (4 h)
  await attendreLignes(
    page,
    `l[0].code === 'FEN-BOIS-SM' && l[0].designation === 'Fenêtre bois Chêne Deux vantaux, 1200 × 1450 mm' && l[0].prix === '${cellulePrix(centimes(produit))}'` +
      ` && l.some(x => x.r === 'ajout_configuration' && x.code === 'MO-POSE' && x.quantite === '4')`,
    `ligne configurée : texte, ${produit} et pose 4 h`,
    verifier,
  );
  verifier("réponses dans la description", (await page.js(`document.querySelector('${cellule(0, "description")}')?.value ?? ''`)).includes("Largeur : 1200 mm"));
  verifier("badge « Configuré »", await page.js(`!!document.querySelector('[data-ligne-configuree="0"]')`));

  // 4. Quantité 2 : la pose suit (8 h)
  await page.saisir(cellule(0, "quantite"), "2");
  await attendreLignes(page, `l.some(x => x.r === 'ajout_configuration' && x.quantite === '8')`, "quantité 2 : pose 8 h", verifier);

  // 5. « Configurer » : rouvert sur le récapitulatif ; poignée à clé, sa plus-value en plus
  await page.cliquer('[data-configurer="0"]');
  await page.attendre(`document.querySelector('dialog[open] [data-configurateur="recapitulatif"]')`, { delai: 8000 }).then(
    () => verifier("rouvert sur le récapitulatif", true),
    () => verifier("rouvert sur le récapitulatif", false),
  );
  await etape(page, "quincaillerie");
  const surcout = centimes(await page.texte('dialog[open] [data-surcout="cle"]'));
  verifier("poignée à clé : une plus-value", surcout > 0, String(surcout));
  await page.cliquer('dialog[open] [data-question="poignee"] [data-reponse="cle"]');
  const avecCle = centimes(produit) + surcout;
  await page
    .attendre(`(() => { const t = document.querySelector('dialog[open] [data-configurateur="prix-unitaire"]')?.textContent ?? '';
      return Math.round(Number(t.replace(/[^\\d,-]/g, '').replace(',', '.')) * 100) === ${avecCle}; })()`, { delai: 6000 })
    .then(
      () => verifier("poignée à clé : prix + sa plus-value", true),
      async () => verifier("poignée à clé : prix + sa plus-value", false, await prixAffiche(page)),
    );
  await appliquer(page, verifier, "nouvelle configuration appliquée");
  await attendreLignes(page, `l[0].prix === '${cellulePrix(avecCle)}' && l.some(x => x.r === 'ajout_configuration' && x.quantite === '8')`, "ligne : nouveau prix, pose 8 h", verifier);
  await capture("grille");

  // 6. Un article configurable puis « Annuler » : la ligne redevient vide
  const n = (await lignes(page)).length;
  await choisirArticle(page, n, "FEN-BOIS-SM");
  await page.attendre(`document.querySelector('[data-configuration-ligne="annuler"]')`, { delai: 8000 });
  await page.cliquer('[data-configuration-ligne="annuler"]');
  await attendreLignes(page, `l[${n}].type === 'libre' && l[${n}].code === '' && l[${n}].designation === ''`, "« Annuler » : ligne vide", verifier);
  await page.js(`document.querySelectorAll('app-grille-lignes tbody tr')[${n}].querySelector('button[aria-label^="Supprimer"]').click()`);
  await pause(200);

  // 7. Enregistré : « Voir la configuration » sur la fiche
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`/^\\/devis\\/\\d+$/.test(location.pathname)`, { delai: 8000 }).then(
    () => verifier("devis configuré enregistré", true),
    async () => verifier("devis configuré enregistré", false, (await page.textes(".champ-erreur, [role=alert], app-notifications")).join(" | ")),
  );
  await page.attendre(`document.querySelector('[data-voir-configuration]')`, { delai: 5000 });
  await page.cliquer("[data-voir-configuration]");
  await page.attendre(`document.querySelector('dialog[open] [data-recapitulatif="texte"]')`, { delai: 5000 }).then(
    async () =>
      verifier(
        "fiche : configuration relue",
        espaces(await page.texte('dialog[open] [data-recapitulatif="texte"]')) === "Fenêtre bois Chêne Deux vantaux, 1200 × 1450 mm" &&
          (await page.js(`!!document.querySelector('dialog[open] [data-recapitulatif-ajout="MO-POSE"]')`)),
        await page.texte("dialog[open]"),
      ),
    () => verifier("fiche : configuration relue", false),
  );
  verifier("fiche : lecture seule (pas d'« Appliquer »)", !(await page.js(`!!document.querySelector('[data-configuration-ligne="appliquer"]')`)));
  await capture("configuration");
  await page.cliquer('[data-configuration-ligne="fermer"]');
  await pause(200);

  // 8. Finalisé (PDF), puis commande : la copie et la pose suivent
  await agir(page, "finaliser");
  await page.cliquer('[data-action="apercu"]');
  await page.attendre(`document.querySelector('dialog[open] [data-apercu="cadre"]')`, { delai: 10000 }).then(
    () => verifier("aperçu PDF du devis configuré", true),
    async () => verifier("aperçu PDF du devis configuré", false, await page.texte("dialog[open]")),
  );
  await page.cliquer('[data-apercu="fermer"]');
  await pause(300);
  await agir(page, "creer_commande");
  await page.attendre(`/^\\/commandes\\/\\d+$/.test(location.pathname) && !!document.querySelector('[data-voir-configuration]')`, { delai: 8000 }).then(
    () => verifier("commande : ligne configurée reprise", true),
    async () => verifier("commande : ligne configurée reprise", false, await page.js("location.pathname")),
  );
  verifier("commande : pose reprise", await page.js(`!!document.querySelector('tr[data-rattachement="ajout_configuration"]')`));
}
