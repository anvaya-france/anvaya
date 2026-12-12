// Aide › Formules de calcul : essai d'une formule (exemple de grille au m², valeurs d'essai,
// valeur vide), erreurs expliquées et soulignées (virgule décimale, fonction en français),
// champs de valeurs créés pour les codes d'une formule tapée.
import { pause } from "../cdp.mjs";

const SAISIE = '[data-expression="saisie"]';
const resultat = (page) => page.js(`document.querySelector('[data-formule="valeur"]')?.textContent.trim() ?? null`);

async function attendreResultat(page, attendu, nom, verifier) {
  await page.attendre(`document.querySelector('[data-formule="valeur"]')?.textContent.trim() === ${JSON.stringify(attendu)}`, { delai: 5000 }).then(
    () => verifier(nom, true),
    async () => verifier(nom, false, `obtenu ${await resultat(page)}`),
  );
}

export default async function (page, { verifier, capture }) {
  await page.aller("/aide/formules");
  await page.attendre(`document.querySelector(${JSON.stringify(SAISIE)})`, { delai: 8000 });

  // 1. Exemple « prix au m² » : 85 € × 1,62 m²
  await page.cliquer('[data-exemple="0"]');
  await attendreResultat(page, "137,70", "prix au m² : 137,70", verifier);
  verifier("valeurs d'essai de l'exemple", (await page.js(`document.querySelector('[data-valeur="largeur"]').value`)) === "1200");
  await page.attendre(`document.querySelector('[data-expression="valide"]')`, { delai: 5000 }).then(
    () => verifier("formule contrôlée : correcte", true),
    (e) => verifier("formule contrôlée : correcte", false, e.message),
  );
  await capture("essai");

  // 2. Une valeur laissée vide : résultat vide
  await page.saisir('[data-valeur="hauteur"]', "");
  await attendreResultat(page, "vide", "valeur manquante : résultat vide", verifier);

  // 3. Virgule décimale : expliquée et soulignée
  await page.saisir(SAISIE, "largeur * 1,5");
  await page.attendre(`document.querySelector('[data-expression="erreur"]')?.textContent.includes('point')`, { delai: 5000 }).then(
    () => verifier("virgule décimale expliquée", true),
    (e) => verifier("virgule décimale expliquée", false, e.message),
  );
  verifier("virgule soulignée", (await page.texte('[data-expression="souligne"]'))?.trim() === ",");

  // 4. Fonction écrite en français : suggestion
  await page.saisir(SAISIE, "arrondi(largeur, 2)");
  await page.attendre(`document.querySelector('[data-expression="erreur"]')?.textContent.includes('Vouliez-vous dire round(')`, { delai: 5000 }).then(
    () => verifier("fonction inconnue : round proposé", true),
    async (e) => verifier("fonction inconnue : round proposé", false, (await page.texte('[data-expression="etat"]')) ?? e.message),
  );
  verifier("nom de fonction souligné", (await page.texte('[data-expression="souligne"]'))?.trim() === "arrondi");
  verifier("erreur affichée une seule fois", !(await page.js(`!!document.querySelector('[data-formule="erreur"]')`)));
  await capture("erreur");

  // 4 bis. Erreur au calcul seulement : division par zéro, dans le résultat
  await page.saisir(SAISIE, "largeur / (hauteur - 1350)");
  await page.attendre(`['largeur', 'hauteur'].every(c => document.querySelector('[data-valeur="' + c + '"]'))`, { delai: 5000 });
  await page.saisir('[data-valeur="hauteur"]', "1350");
  await page.attendre(`document.querySelector('[data-formule="erreur"]')?.textContent.includes('Division par zéro')`, { delai: 5000 }).then(
    () => verifier("division par zéro signalée au calcul", true),
    (e) => verifier("division par zéro signalée au calcul", false, e.message),
  );

  // 5. Formule tapée : un champ par code, oui/non et nombres
  await page.saisir(SAISIE, "if(pose, 2 * (largeur + hauteur) / 1000, 0)");
  await page.attendre(`['pose', 'largeur', 'hauteur'].every(c => document.querySelector('[data-valeur="' + c + '"]'))`, { delai: 5000 }).then(
    () => verifier("champs de valeurs pour pose, largeur, hauteur", true),
    (e) => verifier("champs de valeurs pour pose, largeur, hauteur", false, e.message),
  );
  await page.saisir('[data-valeur="pose"]', "oui");
  await page.saisir('[data-valeur="largeur"]', "1200");
  await page.saisir('[data-valeur="hauteur"]', "1350");
  await pause(100);
  await attendreResultat(page, "5,10", "joint de 5,10 m avec pose", verifier);
  await page.saisir('[data-valeur="pose"]', "non");
  await attendreResultat(page, "0", "sans pose : 0", verifier);
}
