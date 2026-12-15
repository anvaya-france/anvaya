// Étape U5 : codes de configuration sur la fenêtre (FEN-BOIS). Un gabarit sans codes externes
// est refusé ; codes des essences ; gabarit « {essence}-{largeur}x{hauteur} » imprimé, publié
// (version 4) ; le code dans l'assistant et « Saisir un code… » ; un code tapé dans la cellule
// Code d'un devis ouvre l'assistant rempli ; une liste collée ajoute deux lignes et garde le
// code refusé ; le brouillon de devis est supprimé ; tout est remis comme avant (gabarit
// retiré, codes effacés, version 3 republiée en version 5). Après 89c, avant 90.
import { pause } from "../cdp.mjs";

const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;
const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();
const D = "dialog[open]";
const GABARIT = "{essence}-{largeur}x{hauteur}";

async function onglet(page, id) {
  await page.cliquer(`[data-onglet-fiche="${id}"]`);
  await pause(300);
}

async function ouvrirModele(page, code) {
  await page.aller("/configurateur");
  await page.attendre(`document.querySelector('tr[data-modele="${code}"] a')`, { delai: 8000 });
  await page.js(`document.querySelector('tr[data-modele="${code}"] a').click()`);
  await page.attendre(`document.querySelector('#modele-code')?.value === ${JSON.stringify(code)}`, { delai: 8000 });
}

async function notification(page, morceau, verifier, libelle) {
  await page.attendre(`(document.querySelector('app-notifications')?.textContent ?? '').includes(${JSON.stringify(morceau)})`, { delai: 8000 }).then(
    () => verifier(libelle, true),
    async () => verifier(libelle, false, espaces(await page.texte("app-notifications")) + " | " + (await page.textes(".champ-erreur, [data-erreur]")).join(" | ")),
  );
}

async function taper(page, selecteur, texte) {
  await page.js(`(() => { const el = document.querySelector(${JSON.stringify(selecteur)}); el.focus();
    el.value = ${JSON.stringify(texte)}; el.dispatchEvent(new Event('input', { bubbles: true })); })()`);
}

async function confirmer(page) {
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(600);
}

/** Codes externes des trois essences (vides : effacés). */
async function codesEssences(page, codes, verifier, libelle) {
  await page.aller("/structure/questions");
  await page.attendre(`document.querySelector('[data-question-lien="essence"]')`, { delai: 8000 });
  await page.cliquer('[data-question-lien="essence"]');
  await page.attendre(`document.querySelector('#q-code')?.value === 'essence' && document.querySelector('#rep-code-externe-2')`, { delai: 8000 });
  for (const [i, c] of codes.entries()) await page.saisir(`#rep-code-externe-${i}`, c);
  await page.cliquer('[data-question="enregistrer"]');
  await notification(page, "enregistrée", verifier, libelle);
}

/** Gabarit et impression du code, dans l'onglet « Texte et dessin » du modèle. */
async function gabarit(page, texte, imprimer) {
  await ouvrirModele(page, "FEN-BOIS");
  await onglet(page, "texte");
  await page.attendre(`document.querySelector('#modele-gabarit')`, { delai: 5000 });
  await page.saisir("#modele-gabarit", texte);
  const coche = await page.js(`document.querySelector('#modele-imprimer-code').checked`);
  if (coche !== imprimer) await page.cliquer("#modele-imprimer-code");
  await pause(200);
  await page.cliquer('[data-modele="enregistrer"]');
}

async function calcule(page) {
  await pause(350);
  await page.attendre(`!document.querySelector('${D} [data-configurateur="calcul"]')`, { delai: 6000 });
}

const lignes = (page) =>
  page.js(`[...document.querySelectorAll('app-grille-lignes tbody tr')].map(tr => ({
    r: tr.dataset.rattachement ?? null,
    code: tr.querySelector('[data-col="code"]')?.value ?? null,
    designation: tr.querySelector('[data-col="designation"]')?.value ?? null,
    quantite: tr.querySelector('[data-col="quantite"]')?.value ?? null,
  }))`);

export default async function (page, { verifier, capture }) {
  // 1. Un gabarit dont les réponses n'ont pas de code externe est refusé, sous son champ.
  await gabarit(page, GABARIT, true);
  await page.attendre(`document.querySelector('[data-erreur="gabaritCode"]')`, { delai: 8000 }).then(
    async () => verifier("gabarit refusé : codes externes manquants", espaces(await page.texte('[data-erreur="gabaritCode"]')).includes("donnez un code externe aux réponses de « Essence de bois »"), await page.texte('[data-erreur="gabaritCode"]')),
    async () => verifier("gabarit refusé : codes externes manquants", false, espaces(await page.texte("app-notifications"))),
  );

  // 2. Codes externes des essences, puis le gabarit s'enregistre.
  await codesEssences(page, ["CH", "PI", "ME"], verifier, "codes externes des essences");
  await gabarit(page, GABARIT, true);
  await notification(page, "Modèle « Fenêtre bois", verifier, "gabarit enregistré");
  await onglet(page, "essayer");
  await page.attendre(`document.querySelector('[data-etape="dimensions"]')`, { delai: 8000 });
  await page.cliquer('[data-etape="dimensions"]');
  await page.saisir('input[data-question="largeur"]', "1200");
  await pause(400);
  await page.saisir('input[data-question="hauteur"]', "1450");
  await page.attendre(`document.querySelector('[data-code-configuration]')?.textContent.trim() === 'CH-1200x1450'`, { delai: 6000 }).then(
    () => verifier("essai : code CH-1200x1450", true),
    async () => verifier("essai : code CH-1200x1450", false, await page.texte('[data-configurateur="code"]')),
  );

  // 3. Publié (version 4) : les devis l'utilisent.
  await onglet(page, "versions");
  await page.attendre(`document.querySelector('[data-versions="publier"]')`, { delai: 8000 });
  await page.cliquer('[data-versions="publier"]');
  await page.attendre(`document.querySelector('[data-test-publication], [data-versions="sans-tests"]')`, { delai: 8000 });
  await page.cliquer('[data-action="publier-modele"]');
  await notification(page, "Version 4 publiée", verifier, "gabarit publié en version 4");

  // 4. Devis : un code tapé dans la cellule Code ouvre l'assistant rempli.
  await page.aller("/devis/nouveau");
  await page.attendre(`document.querySelector('[data-choix-client]')`, { delai: 8000 });
  await taper(page, "[data-choix-client]", "Club de voile du Lac");
  await page.attendre(`document.querySelector('[data-option-client="Club de voile du Lac"]')`);
  await page.js(`document.querySelector('[data-option-client="Club de voile du Lac"]').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))`);
  await page.attendre(`document.querySelector('#adresseFacturationId')`);
  await pause(300);
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(0, "code"))})`);
  await taper(page, cellule(0, "code"), "me-1000x1250");
  await page.attendre(`document.querySelector('[data-option-code]')`, { delai: 5000 }).then(
    async () => verifier("cellule Code : « Lire comme code de configuration »", espaces(await page.texte("[data-option-code]")).startsWith("Lire « me-1000x1250 »")),
    () => verifier("cellule Code : « Lire comme code de configuration »", false),
  );
  await page.js(`document.querySelector('[data-option-code]').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))`);
  await page.attendre(`document.querySelector('${D}[data-configuration-ligne] [data-configurateur="recapitulatif"]')`, { delai: 8000 }).then(
    () => verifier("l'assistant s'ouvre rempli, sur le récapitulatif", true),
    async () => verifier("l'assistant s'ouvre rempli, sur le récapitulatif", false, espaces(await page.texte("app-notifications"))),
  );
  await calcule(page);
  await page.attendre(`document.querySelector('${D} [data-code-configuration]')?.textContent.trim() === 'ME-1000x1250'`, { delai: 6000 }).then(
    () => verifier("assistant : le code relu", true),
    async () => verifier("assistant : le code relu", false, await page.texte(`${D} [data-configurateur="code"]`)),
  );

  // 5. « Saisir un code… » : un code faux dit pourquoi (les codes des essences proposées pour
  // cet article : le pin est retiré depuis 84), un bon remplit tout.
  await page.cliquer(`${D} [data-action="saisir-code"]`);
  await page.attendre(`document.querySelector('${D} [data-code-saisi]')`);
  await page.saisir(`${D} [data-code-saisi]`, "XX-1");
  await page.cliquer(`${D} [data-action="lire-code"]`);
  await page.attendre(`document.querySelector('${D} [data-code-erreur]')`, { delai: 5000 }).then(
    async () => verifier("code faux : la raison", espaces(await page.texte(`${D} [data-code-erreur]`)).startsWith("« XX » n'est pas un code de « Essence de bois » : CH, ME"), await page.texte(`${D} [data-code-erreur]`)),
    () => verifier("code faux : la raison", false),
  );
  await page.saisir(`${D} [data-code-saisi]`, "CH-800x1200");
  await page.cliquer(`${D} [data-action="lire-code"]`);
  await calcule(page);
  await page.attendre(`document.querySelector('${D} [data-code-configuration]')?.textContent.trim() === 'CH-800x1200'`, { delai: 6000 }).then(
    () => verifier("code lu : toute la configuration remplie", true),
    async () => verifier("code lu : toute la configuration remplie", false, await page.texte(`${D} [data-configurateur="code"]`)),
  );
  await capture("code");
  await page.attendre(`!document.querySelector('[data-configuration-ligne="appliquer"]')?.disabled`, { delai: 6000 });
  await page.cliquer('[data-configuration-ligne="appliquer"]');
  await page.attendre(`!document.querySelector('dialog[open][data-configuration-ligne]')`, { delai: 6000 });
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(0, "designation"))})?.value.includes('Chêne')`, { delai: 6000 }).then(
    () => verifier("ligne : la fenêtre en chêne", true),
    async () => verifier("ligne : la fenêtre en chêne", false, JSON.stringify(await lignes(page))),
  );

  // 5b. « Annuler » après la lecture d'un code (audit) : la ligne redevient ce qu'elle était.
  const n = (await lignes(page)).length;
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(n, "designation"))})`);
  await page.saisir(cellule(n, "designation"), "Ma ligne");
  await taper(page, cellule(n, "code"), "ch-800x1200");
  await page.attendre(`document.querySelector('[data-option-code]')`, { delai: 5000 });
  await page.js(`document.querySelector('[data-option-code]').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))`);
  await page.attendre(`document.querySelector('[data-configuration-ligne="annuler"]')`, { delai: 8000 });
  await page.cliquer('[data-configuration-ligne="annuler"]');
  await page.attendre(`!document.querySelector('dialog[open][data-configuration-ligne]')`, { delai: 5000 });
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(n, "designation"))})?.value === 'Ma ligne'`, { delai: 3000 }).then(
    () => verifier("« Annuler » après la lecture d'un code : la ligne est rendue", true),
    async () => verifier("« Annuler » après la lecture d'un code : la ligne est rendue", false, JSON.stringify(await lignes(page))),
  );
  await page.js(`document.querySelectorAll('app-grille-lignes tbody tr')[${n}].querySelector('button[aria-label^="Supprimer"]').click()`);
  await pause(300);

  // 6. Liste collée : deux lignes configurées, le code faux reste avec sa raison.
  await page.cliquer('[data-action="coller-codes"]');
  await page.attendre(`document.querySelector('[data-collage-texte]')`);
  await taper(page, "[data-collage-texte]", "2 × CH-1200x1450\nZZ-1\nME-1000x1250;3");
  await page.cliquer('[data-action="ajouter-codes"]');
  await page.attendre(`document.querySelectorAll('[data-ligne-configuree]').length === 3`, { delai: 8000 }).then(
    () => verifier("liste collée : deux lignes configurées ajoutées", true),
    async () => verifier("liste collée : deux lignes configurées ajoutées", false, JSON.stringify(await lignes(page))),
  );
  const l = await lignes(page);
  verifier("quantités reprises (2 et 3)", l.some((x) => x.designation?.includes("Chêne") && x.quantite === "2") && l.some((x) => x.designation?.includes("Mélèze") && x.quantite === "3"), JSON.stringify(l));
  await page.attendre(`document.querySelector('[data-collage-refus]')`, { delai: 3000 }).then(
    async () => verifier("code refusé : sa raison, gardé dans le champ", espaces(await page.texte("[data-collage-refus]")).startsWith("ZZ-1 :") && (await page.js(`document.querySelector('[data-collage-texte]').value`)) === "ZZ-1"),
    () => verifier("code refusé : sa raison, gardé dans le champ", false),
  );
  await page.cliquer("[data-collage-fermer]");
  await capture("liste");

  // 7. Enregistré : aperçu PDF (code imprimé) ; le brouillon est supprimé.
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`/^\\/devis\\/\\d+$/.test(location.pathname)`, { delai: 8000 }).then(
    () => verifier("devis par codes enregistré", true),
    async () => verifier("devis par codes enregistré", false, (await page.textes(".champ-erreur, [role=alert], app-notifications")).join(" | ")),
  );
  await page.cliquer('[data-action="apercu"]');
  await page.attendre(`document.querySelector('dialog[open] [data-apercu="cadre"]')`, { delai: 10000 }).then(
    () => verifier("aperçu PDF du devis", true),
    async () => verifier("aperçu PDF du devis", false, await page.texte("dialog[open]")),
  );
  await page.cliquer('[data-apercu="fermer"]');
  await pause(300);
  await page.cliquer('[data-action="supprimer"]');
  await confirmer(page);
  await page.attendre(`location.pathname === '/devis'`, { delai: 6000 });

  // 8. Remis comme avant : gabarit retiré, codes effacés, version 3 republiée (version 5).
  await gabarit(page, "", false);
  await notification(page, "Modèle « Fenêtre bois", verifier, "gabarit retiré");
  await codesEssences(page, ["", "", ""], verifier, "codes externes effacés");
  await ouvrirModele(page, "FEN-BOIS");
  await onglet(page, "versions");
  await page.attendre(`document.querySelector('[data-version="3"] [data-versions="republier"]')`, { delai: 8000 });
  await page.cliquer('[data-version="3"] [data-versions="republier"]');
  await page.attendre(`document.querySelector('[data-action="republier-version"]')`);
  await page.cliquer('[data-action="republier-version"]');
  await notification(page, "Version 5 publiée", verifier, "version 3 republiée en version 5");
  await page.attendre(`(document.querySelector('[data-modele="publication"]')?.textContent ?? '').includes('Version 5 en vigueur')`, { delai: 8000 }).then(
    () => verifier("bandeau : brouillon identique à la version 5", true),
    async () => verifier("bandeau : brouillon identique à la version 5", false, await page.texte('[data-modele="publication"]')),
  );
}
