// Étape U3 : valeurs standard et règle « Ajuster le prix » sur le modèle « Fenêtre bois »
// (FEN-BOIS). Les limites du tableau de prix servent de valeurs standard ; une règle majore de
// 10 % ce qui n'est pas standard, sous son nom dans le détail du prix ; des valeurs exactes pour
// l'article refusent 1 250 mm et proposent les voisines ; tout est remis comme avant (le modèle
// publié en 89b reste celui des devis). Après 89b, avant 90.
import { pause } from "../cdp.mjs";

const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();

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

async function etape(page, code) {
  await page.cliquer(`[data-etape="${code}"]`);
  await page.attendre(`document.querySelector('[data-etape-active="${code}"]')`);
}

async function nombre(page, chemin, valeur) {
  await page.saisir(`input[data-question="${chemin}"]`, valeur);
  await pause(500);
}

/** Essai du brouillon : la largeur donnée, la hauteur standard. */
async function essayer(page, largeur) {
  await onglet(page, "essayer");
  await page.attendre(`document.querySelector('[data-etape="dimensions"]')`, { delai: 8000 });
  await etape(page, "dimensions");
  await nombre(page, "largeur", largeur);
  await nombre(page, "hauteur", "1400");
}

export default async function (page, { verifier, capture }) {
  await ouvrirModele(page, "FEN-BOIS");

  // 1. Valeurs standard : les limites du tableau de prix, en pastilles ; 1 250 mm est hors standard.
  await essayer(page, "1250");
  await page.attendre(`document.querySelector('[data-standards="largeur"]')`, { delai: 6000 }).then(
    async () => verifier("pastilles des valeurs standard", espaces(await page.texte('[data-standards="largeur"]')).startsWith("Standard : 800 1 200 1 800 2 400"), await page.texte('[data-standards="largeur"]')),
    () => verifier("pastilles des valeurs standard", false),
  );
  verifier("1 250 mm : hors standard", await page.js(`!!document.querySelector('[data-hors-standard="largeur"]')`));
  await page.cliquer('[data-standards="largeur"] [data-standard="1200"]');
  await page.attendre(`document.querySelector('input[data-question="largeur"]')?.value === '1200' && !document.querySelector('[data-hors-standard="largeur"]')`, { delai: 6000 }).then(
    () => verifier("pastille 1 200 : la valeur est prise, plus hors standard", true),
    async () => verifier("pastille 1 200 : la valeur est prise, plus hors standard", false, await page.js(`document.querySelector('input[data-question="largeur"]')?.value`)),
  );

  // 2. Règle « Ajuster le prix » : + 10 % hors standard.
  await onglet(page, "regles");
  await page.cliquer('[data-modele="ajouter-regle"]');
  await pause(300);
  const n = (await page.js(`document.querySelectorAll('[data-regle]').length`)) - 1;
  await page.saisir(`#regle-nom-${n}`, "Hors standard");
  await page.choisir(`#regle-action-${n}`, "Ajuster le prix");
  await pause(200);
  verifier("aide des références montant.…", await page.js(`!!document.querySelector('[data-regle="${n}"] [data-aide-montants]')`));
  await page.saisir(`[data-cle="regle-condition-${n}"]`, "NOT est_standard(largeur) OR NOT est_standard(hauteur)");
  await page.saisir(`[data-cle="regle-valeur-${n}"]`, "montant.base * 0.10");
  await page.saisir(`#regle-message-${n}`, "Hors standard : {largeur} × {hauteur} mm");
  await page.cliquer('[data-modele="enregistrer"]');
  await notification(page, "enregistré", verifier, "règle « Ajuster le prix » enregistrée");

  await essayer(page, "1200");
  const standard = espaces(await page.texte('[data-configurateur="prix-unitaire"]'));
  await nombre(page, "largeur", "1250");
  await page.attendre(`[...document.querySelectorAll('[data-option-prix]')].some(o => o.textContent.includes('Hors standard : 1250 × 1400 mm'))`, { delai: 6000 }).then(
    () => verifier("majoration nommée dans le détail du prix", true),
    async () => verifier("majoration nommée dans le détail du prix", false, espaces(await page.texte('[data-configurateur="lignes-prix"]'))),
  );
  const hors = espaces(await page.texte('[data-configurateur="prix-unitaire"]'));
  verifier("le prix hors standard est plus élevé", hors !== standard, `${standard} → ${hors}`);
  await capture("majoration");

  // 3. Valeurs exactes pour l'article : 1 250 mm refusé, 1 200 et 1 800 proposés.
  await onglet(page, "articles");
  await page.attendre(`document.querySelector('#reglage-exactes-largeur')`, { delai: 8000 });
  await page.choisir("#reglage-exactes-largeur", "Oui");
  await page.cliquer('[data-reglages="enregistrer"]');
  await notification(page, "enregistrés", verifier, "valeurs exactes enregistrées pour l'article");
  await essayer(page, "1250");
  await page.attendre(`(document.querySelector('[data-erreur="largeur"]')?.textContent ?? '').includes('Valeurs standard')`, { delai: 6000 }).then(
    async () => verifier("1 250 mm refusé : valeurs standard", espaces(await page.texte('[data-erreur="largeur"]')) === "Valeurs standard : 800, 1200, 1800 ou 2400 mm."),
    async () => verifier("1 250 mm refusé : valeurs standard", false, await page.texte('[data-erreur="largeur"]')),
  );
  const proposees = await page.js(`[...document.querySelectorAll('[data-propositions="largeur"] [data-proposition]')].map(b => b.textContent.trim()).join(' | ')`);
  verifier("valeurs voisines proposées", proposees === "1200 mm | 1800 mm", proposees);

  // 4. Tout remis comme avant : règle retirée, valeurs exactes comme le modèle.
  await onglet(page, "articles");
  await page.attendre(`document.querySelector('#reglage-exactes-largeur')`, { delai: 8000 });
  await page.choisir("#reglage-exactes-largeur", "Comme le modèle");
  await page.cliquer('[data-reglages="enregistrer"]');
  await pause(800);
  await onglet(page, "regles");
  await page.cliquer(`[aria-label="Retirer la règle ${n + 1}"]`);
  await page.cliquer('[data-modele="enregistrer"]');
  await pause(800);
  await onglet(page, "versions");
  await page.attendre(`(document.querySelector('[data-modele="publication"]')?.textContent ?? '').includes('Version 3 en vigueur')`, { delai: 8000 }).then(
    () => verifier("brouillon redevenu identique à la version 3", true),
    async () => verifier("brouillon redevenu identique à la version 3", false, await page.texte('[data-modele="publication"]')),
  );
}
