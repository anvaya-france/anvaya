// Grille de lignes (En test) : totaux identiques au cas partagé, saisie au clavier, déplacement.
import { pause } from "../cdp.mjs";

const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;

async function touche(page, selecteur, key, options = {}) {
  await page.js(`(() => {
    const el = document.querySelector(${JSON.stringify(selecteur)});
    el.focus();
    el.dispatchEvent(new KeyboardEvent('keydown', { key: ${JSON.stringify(key)}, bubbles: true, cancelable: true, ...${JSON.stringify(options)} }));
  })()`);
  await pause(200);
}

const focus = (page) => page.js(`(() => { const a = document.activeElement; return a?.dataset.ligne + '/' + a?.dataset.col; })()`);
const lignes = (page) => page.js(`document.querySelectorAll('app-grille-lignes tbody tr[data-type]').length`);
const designation = (page, i) => page.js(`document.querySelector('${cellule(i, "designation")}')?.value`);
const ttc = (page) => page.texte('[data-total="ttc"]');

export default async function (page, { verifier, capture }) {
  await page.aller("/dev/grille");
  await page.attendre(`document.querySelector('[data-total="ttc"]')`);

  // Les lignes de démonstration reprennent le cas « trois taux » de fixtures/calcul/cas.json
  verifier("totaux = cas partagé (270,94 €)", (await ttc(page)).includes("270,94"), await ttc(page));
  const sousTotal = await page.js(`document.querySelector('tr[data-type="sous_total"] [data-total]').textContent`);
  verifier("sous-total de section", sousTotal.includes("216,50"), sousTotal);

  // Entrée : même colonne, ligne suivante
  await touche(page, cellule(1, "quantite"), "Enter");
  verifier("Entrée → ligne suivante", (await focus(page)) === "2/quantite", await focus(page));
  await touche(page, cellule(2, "quantite"), "ArrowUp");
  verifier("↑ → ligne précédente", (await focus(page)) === "1/quantite", await focus(page));

  // Alt+↓ : déplacer la ligne
  await touche(page, cellule(1, "designation"), "ArrowDown", { altKey: true });
  verifier("Alt+↓ déplace la ligne", (await designation(page, 2)) === "Pose de fenêtre en chêne" && (await focus(page)) === "2/designation");
  await touche(page, cellule(2, "designation"), "ArrowUp", { altKey: true });
  verifier("Alt+↑ la remet en place", (await designation(page, 1)) === "Pose de fenêtre en chêne");

  // Entrée sur la dernière ligne : nouvelle ligne ; Ctrl+Suppr la retire
  const avant = await lignes(page);
  await touche(page, cellule(avant - 1, "prixUnitaire"), "Enter");
  verifier("Entrée en fin de grille ajoute une ligne", (await lignes(page)) === avant + 1 && (await focus(page)) === `${avant}/prixUnitaire`);
  await touche(page, cellule(avant, "prixUnitaire"), "Delete", { ctrlKey: true });
  verifier("Ctrl+Suppr supprime la ligne", (await lignes(page)) === avant);

  // Saisie : recalcul en direct, saisie invalide signalée
  await page.saisir(cellule(1, "quantite"), "4");
  await pause(200);
  verifier("recalcul en direct (320,99 €)", (await ttc(page)).includes("320,99"), await ttc(page));
  await page.saisir(cellule(2, "prixUnitaire"), "abc");
  await pause(200);
  verifier("prix invalide signalé", (await page.js(`document.querySelector('${cellule(2, "prixUnitaire")}').getAttribute('aria-invalid')`)) === "true");
  await page.saisir(cellule(2, "prixUnitaire"), "80");

  await page.saisir('[data-demo="remise"]', "5pc");
  await pause(200);
  verifier("remise globale affichée", (await page.texte('[data-grille="totaux"]')).includes("Remise"));
  await capture("grille");
}
