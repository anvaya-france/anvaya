// Étape U4 : variantes d'une ligne configurée. Sur un devis, la fenêtre de l'exemple reçoit
// deux variantes préparées dans l'assistant (triple vitrage ; mélèze et RAL, renommée) ; leur écart
// s'affiche, la configuration retenue et son prix ne bougent pas ; « Comparer » les met côte à
// côte ; la ligne porte « 2 variantes » ; « Retenir » échange deux fois sans rien perdre ; la
// fiche relit les variantes, l'aperçu PDF s'ouvre. Le brouillon est supprimé à la fin (les
// scénarios suivants comptent les devis). Après 87, avant 88.
import { pause } from "../cdp.mjs";

const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;
const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();
const D = "dialog[open]";

async function taper(page, selecteur, texte) {
  await page.js(`(() => { const el = document.querySelector(${JSON.stringify(selecteur)}); el.focus();
    el.value = ${JSON.stringify(texte)}; el.dispatchEvent(new Event('input', { bubbles: true })); })()`);
}

async function confirmer(page) {
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(600);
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

async function choisirArticle(page, i, code) {
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(i, "code"))})`);
  await taper(page, cellule(i, "code"), code);
  await page.attendre(`document.querySelector('[data-option-article="${code}"]')`);
  await page.js(`document.querySelector('[data-option-article="${code}"]').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))`);
}

/** Attend la fin du calcul de l'assistant. */
async function calcule(page) {
  await pause(350);
  await page.attendre(`!document.querySelector('${D} [data-configurateur="calcul"]')`, { delai: 6000 });
}

async function etape(page, code) {
  await page.cliquer(`${D} [data-etape="${code}"]`);
  await page.attendre(`document.querySelector('${D} [data-etape-active="${code}"]')`);
}

async function nombre(page, chemin, valeur) {
  await page.saisir(`${D} input[data-question="${chemin}"]`, valeur);
  await calcule(page);
}

async function reponse(page, question, code) {
  await page.cliquer(`${D} [data-question="${question}"] [data-reponse="${code}"]`);
  await calcule(page);
}

const prix = async (page) => espaces(await page.texte(`${D} [data-configurateur="prix-unitaire"]`));
const variantes = (page) =>
  page.js(`[...document.querySelectorAll('${D} [data-variante]')].map(v => ({
    nom: v.querySelector('[data-variante-nom]')?.textContent.trim() ?? null,
    ecart: (v.querySelector('[data-variante-ecart]')?.textContent ?? '').replace(/[\\s\\u00a0\\u202f]+/g, ' ').trim(),
    changements: (v.querySelector('[data-variante-changements]')?.textContent ?? '').replace(/[\\s\\u00a0\\u202f]+/g, ' ').trim(),
  }))`);

async function attendreVariantes(page, condition, libelle, verifier) {
  await page
    .attendre(`(() => { const l = [...document.querySelectorAll('${D} [data-variante]')].map(v => ({
      nom: v.querySelector('[data-variante-nom]')?.textContent.trim() ?? null,
      ecart: (v.querySelector('[data-variante-ecart]')?.textContent ?? '').replace(/[\\s\\u00a0\\u202f]+/g, ' ').trim() }));
      return ${condition}; })()`, { delai: 6000 })
    .then(
      () => verifier(libelle, true),
      async () => verifier(libelle, false, JSON.stringify(await variantes(page))),
    );
}

/** « Garder comme variante » attend l'évaluation en cours (audit : jamais sur un état ancien). */
async function garder(page) {
  await page.attendre(`!document.querySelector('${D} [data-action="garder-variante"]')?.disabled`, { delai: 6000 });
  await page.cliquer(`${D} [data-action="garder-variante"]`);
}

/** Prépare une variante : `changer` fait les changements, puis « Garder comme variante ». */
async function preparer(page, changer, nom) {
  await page.cliquer(`${D} [data-action="preparer-variante"]`);
  await page.attendre(`document.querySelector('${D} [data-configurateur="variante-en-cours"]')`, { delai: 4000 });
  await changer();
  if (nom) await page.saisir(`${D} [data-nom-variante]`, nom);
  await garder(page);
  await page.attendre(`!document.querySelector('${D} [data-configurateur="variante-en-cours"]')`, { delai: 4000 });
  await calcule(page);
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
  // 1. Devis : la fenêtre 1 200 × 1 450 mm ; pas encore de variante
  await page.aller("/devis/nouveau");
  await choisirClient(page, "Club de voile du Lac");
  await choisirArticle(page, 0, "FEN-BOIS-SM");
  await page.attendre(`document.querySelector('dialog[open][data-configuration-ligne] [data-configurateur="prix-unitaire"]')`, { delai: 8000 });
  await etape(page, "dimensions");
  await nombre(page, "largeur", "1200");
  await nombre(page, "hauteur", "1450");
  const retenu = await prix(page);
  verifier("panneau « Variantes » vide, avec son aide", await page.js(`!document.querySelector('${D} [data-variante]') && !!document.querySelector('${D} [data-configurateur="variantes"]')`));

  // 2. Première variante : triple vitrage. Pendant la préparation, « Appliquer » attend, l'écart
  // s'affiche et le nom est proposé ; après, le prix retenu revient.
  await page.cliquer(`${D} [data-action="preparer-variante"]`);
  await page.attendre(`document.querySelector('${D} [data-configurateur="variante-en-cours"]')`, { delai: 4000 });
  verifier("préparation : « Appliquer » attend", await page.js(`document.querySelector('[data-configuration-ligne="appliquer"]').disabled && !!document.querySelector('[data-configuration-ligne="variante-en-cours"]')`));
  await garder(page);
  await page.attendre(`document.querySelector('${D} [data-variante-message]')`, { delai: 3000 }).then(
    () => verifier("rien de changé : la variante n'est pas gardée", true),
    () => verifier("rien de changé : la variante n'est pas gardée", false),
  );
  await etape(page, "vitrage");
  await reponse(page, "vitrage", "tv");
  const ecartPrepare = espaces(await page.texte(`${D} [data-variante-ecart]`));
  verifier("préparation : écart affiché", /^Écart : \+ [\d ]+,\d{2} € HT$/.test(ecartPrepare), ecartPrepare);
  verifier("préparation : nom proposé", (await page.js(`document.querySelector('${D} [data-nom-variante]').placeholder`)) === "Triple vitrage 4/12/4/12/4");
  await garder(page);
  await calcule(page);
  await attendreVariantes(page, `l.length === 1 && l[0].nom === 'Triple vitrage 4/12/4/12/4' && /^\\+ [\\d ]+,\\d{2} €$/.test(l[0].ecart)`, "variante « Triple vitrage » gardée, son écart", verifier);
  verifier("le prix retenu n'a pas bougé", (await prix(page)) === retenu, await prix(page));
  verifier("vitrage retenu : toujours le double", await page.js(`document.querySelector('${D} [data-question="vitrage"] [data-reponse="dv"]')?.getAttribute('aria-checked') === 'true'`));
  const ecartTriple = (await variantes(page))[0].ecart;

  // 3. Deuxième variante de deux changements, nommée ; une troisième annulée
  await preparer(
    page,
    async () => {
      await etape(page, "bois");
      await reponse(page, "essence", "meleze");
      await etape(page, "couleurs");
      await reponse(page, "couleur_ext", "ral7016");
    },
    "Mélèze et RAL",
  );
  await attendreVariantes(page, `l.length === 2 && l[1].nom === 'Mélèze et RAL'`, "deuxième variante, nommée", verifier);
  verifier(
    "changements lisibles, dans l'ordre de l'assistant",
    /^Essence de bois : Mélèze, Couleur extérieure : Gris anthracite RAL 7016 · délai \+ /.test((await variantes(page))[1].changements),
    (await variantes(page))[1].changements,
  );
  await page.cliquer(`${D} [data-action="preparer-variante"]`);
  await page.attendre(`document.querySelector('${D} [data-configurateur="variante-en-cours"]')`, { delai: 4000 });
  await etape(page, "quincaillerie");
  await reponse(page, "poignee", "cle");
  await page.cliquer(`${D} [data-action="annuler-variante"]`);
  await calcule(page);
  verifier("variante annulée : prix et variantes comme avant", (await prix(page)) === retenu && (await variantes(page)).length === 2, await prix(page));

  // 4. Renommer ; « Comparer » : la retenue et les deux variantes côte à côte
  await page.cliquer(`${D} [data-renommer-variante="1"]`);
  await page.attendre(`document.querySelector('${D} [data-variante-renommer="1"]')`);
  await page.js(`(() => { const el = document.querySelector('${D} [data-variante-renommer="1"]'); el.value = 'Mélèze teinté';
    el.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); })()`);
  await calcule(page);
  await attendreVariantes(page, `l[1]?.nom === 'Mélèze teinté'`, "variante renommée", verifier);
  await page.cliquer(`${D} [data-action="comparer-variantes"]`);
  await page.attendre(`document.querySelectorAll('${D} [data-configurateur="comparaison"] tbody tr').length === 3`, { delai: 4000 }).then(
    () => verifier("comparaison : retenue et deux variantes", true),
    async () => verifier("comparaison : retenue et deux variantes", false, await page.texte(`${D} [data-configurateur="recapitulatif"]`)),
  );
  await capture("variantes");

  // 5. Appliquer : le prix de la ligne est celui de la configuration retenue, « 2 variantes »
  await appliquer(page, verifier, "configuration et variantes appliquées");
  await page.attendre(`document.querySelector('[data-ligne-variantes="0"]')`, { delai: 4000 }).then(
    async () => verifier("ligne : « 2 variantes »", espaces(await page.texte('[data-ligne-variantes="0"]')) === "2 variantes", await page.texte('[data-ligne-variantes="0"]')),
    () => verifier("ligne : « 2 variantes »", false),
  );

  // 6. « Retenir » échange : le triple vitrage devient la configuration retenue, le double une
  // variante d'écart opposé ; retenu de nouveau, tout revient.
  await page.cliquer('[data-configurer="0"]');
  await page.attendre(`document.querySelector('${D} [data-variante="0"]')`, { delai: 8000 });
  await calcule(page);
  await page.cliquer(`${D} [data-retenir-variante="0"]`);
  await calcule(page);
  const oppose = ecartTriple.replace(/^\+/, "−");
  await attendreVariantes(page, `l[0]?.nom === 'Double vitrage 4/16/4 argon' && l[0].ecart === ${JSON.stringify(oppose)} && l[1]?.nom === 'Mélèze teinté'`, "retenir : le double vitrage devient une variante", verifier);
  verifier("retenir : le prix change", (await prix(page)) !== retenu, await prix(page));
  await page.cliquer(`${D} [data-retenir-variante="0"]`);
  await calcule(page);
  await attendreVariantes(page, `l[0]?.nom === 'Triple vitrage 4/12/4/12/4' && l[0].ecart === ${JSON.stringify(ecartTriple)}`, "retenir de nouveau : retour au départ", verifier);
  verifier("retour au départ : même prix", (await prix(page)) === retenu, await prix(page));
  // Double-clic sur « Retirer » (audit) : une seule variante part, jamais sa voisine.
  await preparer(
    page,
    async () => {
      await etape(page, "quincaillerie");
      await reponse(page, "poignee", "cle");
    },
    "Temporaire",
  );
  await attendreVariantes(page, `l.length === 3`, "troisième variante gardée", verifier);
  await page.js(`(() => { const b = document.querySelector('${D} [data-retirer-variante="2"]'); b.click(); b.click(); })()`);
  await calcule(page);
  await pause(400);
  await attendreVariantes(page, `l.length === 2 && l[0].nom === 'Triple vitrage 4/12/4/12/4' && l[1].nom === 'Mélèze teinté'`, "double-clic sur « Retirer » : une seule variante retirée", verifier);
  await appliquer(page, verifier, "configuration réappliquée");

  // 7. Enregistré : la fiche relit les variantes ; aperçu PDF
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`/^\\/devis\\/\\d+$/.test(location.pathname)`, { delai: 8000 }).then(
    () => verifier("devis avec variantes enregistré", true),
    async () => verifier("devis avec variantes enregistré", false, (await page.textes(".champ-erreur, [role=alert], app-notifications")).join(" | ")),
  );
  await page.attendre(`document.querySelector('[data-voir-configuration]')`, { delai: 5000 });
  await page.cliquer("[data-voir-configuration]");
  await page.attendre(`document.querySelectorAll('dialog[open] [data-recapitulatif-variante]').length === 2`, { delai: 5000 }).then(
    async () => verifier("fiche : variantes relues", espaces(await page.texte('dialog[open] [data-recapitulatif-variante="1"]')).startsWith("Mélèze teinté : Essence de bois : Mélèze"), await page.texte('dialog[open] [data-recapitulatif="variantes"]')),
    async () => verifier("fiche : variantes relues", false, await page.texte("dialog[open]")),
  );
  await page.cliquer('[data-configuration-ligne="fermer"]');
  await pause(200);
  await page.cliquer('[data-action="apercu"]');
  await page.attendre(`document.querySelector('dialog[open] [data-apercu="cadre"]')`, { delai: 10000 }).then(
    () => verifier("aperçu PDF du devis avec variantes", true),
    async () => verifier("aperçu PDF du devis avec variantes", false, await page.texte("dialog[open]")),
  );
  await page.cliquer('[data-apercu="fermer"]');
  await pause(300);

  // 8. Le brouillon est supprimé
  await page.cliquer('[data-action="supprimer"]');
  await confirmer(page);
  await page.attendre(`location.pathname === '/devis'`, { delai: 6000 }).then(
    () => verifier("brouillon supprimé", true),
    async () => verifier("brouillon supprimé", false, await page.js("location.pathname")),
  );
}
