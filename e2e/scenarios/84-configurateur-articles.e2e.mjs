// Configurateur, étape C6b-2 : réglages de l'article « Fenêtre bois sur mesure » (pin retiré,
// largeur bornée, poignée à clé à 20 €) vus dans l'essai ; tableau de prix largeur × hauteur
// (bloc collé depuis un tableur) ; copie d'un modèle ; export du « Volet battant bois » (82),
// import sous d'autres codes (questions reprises, règle renommée), import refusé en double.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { pause } from "../cdp.mjs";

const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();
const prix = (page) => page.texte('[data-configurateur="prix-unitaire"]').then(espaces);

async function onglet(page, id) {
  await page.cliquer(`[data-onglet-fiche="${id}"]`);
  await pause(250);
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
    async () => verifier(libelle, false, espaces(await page.texte("app-notifications")) + " | " + (await page.textes(".champ-erreur")).join(" | ")),
  );
}

async function attendrePrix(page, attendu, verifier, libelle) {
  await page
    .attendre(`(document.querySelector('[data-configurateur="prix-unitaire"]')?.textContent ?? '').replace(/[\\s  ]+/g, ' ').trim() === ${JSON.stringify(attendu)}`, { delai: 6000 })
    .then(
      () => verifier(libelle, true),
      async () => verifier(libelle, false, await prix(page)),
    );
}

async function etape(page, code) {
  await page.cliquer(`[data-etape="${code}"]`);
  await page.attendre(`document.querySelector('[data-etape-active="${code}"]')`);
}

export default async function (page, { verifier, capture, dossierDonnees }) {
  // 1. Onglet « Articles » : pin retiré, largeur 2 000 mm au plus, poignée à clé à 20 €
  await ouvrirModele(page, "FEN-BOIS");
  await onglet(page, "articles");
  await page.attendre(`document.querySelector('#reglage-liste-essence')`, { delai: 8000 });
  verifier("réglages : le chêne est de série", await page.js(`document.querySelector('#reglage-serie-essence-chene').checked`));
  verifier("réglages : questions du vantail comprises", espaces(await page.texte('[data-modele="reglages"]')).includes("Vantail › Ouverture"));
  await page.cliquer("#reglage-liste-essence");
  await page.attendre(`!document.querySelector('#reglage-proposee-essence-pin').disabled`);
  await page.cliquer("#reglage-proposee-essence-pin");
  await page.saisir("#reglage-max-largeur", "2000");
  await page.choisir("#reglage-mode-poignee-cle", "Prix fixe pour cet article");
  await page.attendre(`document.querySelector('#reglage-prix-poignee-cle')`);
  await page.saisir("#reglage-prix-poignee-cle", "20");
  await pause(200);
  await capture("reglages");
  await page.cliquer('[data-reglages="enregistrer"]');
  await notification(page, "Réglages de « Fenêtre bois sur mesure » enregistrés", verifier, "réglages enregistrés");
  verifier("pin non proposé après relecture", !(await page.js(`document.querySelector('#reglage-proposee-essence-pin').checked`)));

  // 2. « Essayer » : pas de pin, poignée à clé + 8 € (20 € face aux 12 € de série), 2 100 mm refusé
  await onglet(page, "essayer");
  await page.attendre(`document.querySelector('[data-configurateur="prix-unitaire"]') && document.querySelector('[data-question="essence"] [data-reponse]')`, { delai: 8000 });
  const essences = await page.js(`[...document.querySelectorAll('[data-question="essence"] [data-reponse]')].map(x => x.dataset.reponse).join(',')`);
  verifier("essai : chêne et mélèze seulement", essences === "chene,meleze", essences);
  await etape(page, "quincaillerie");
  const cle = espaces(await page.texte('[data-question="poignee"] [data-surcout="cle"]'));
  verifier("essai : poignée à clé « + 8,00 € »", cle === "+ 8,00 €", cle);
  await etape(page, "dimensions");
  await page.saisir('input[data-question="largeur"]', "2100");
  await page.attendre(`document.querySelector('[data-erreur="largeur"]')`, { delai: 5000 }).then(
    async () => verifier("essai : 2 100 mm refusé", espaces(await page.texte('[data-erreur="largeur"]')) === "Au plus 2000 mm."),
    () => verifier("essai : 2 100 mm refusé", false),
  );

  // 3. Onglet « Prix » : le tableau de l'exemple, un bloc collé depuis un tableur
  await onglet(page, "prix");
  await page.attendre(`document.querySelector('[data-case="2-1"]')`, { delai: 8000 });
  verifier("tableau 4 × 4 de l'exemple", (await page.js(`document.querySelectorAll('[data-case]').length`)) === 16);
  verifier("limites « jusqu'à » de l'exemple", (await page.js(`[...document.querySelectorAll('[id^="grille-largeur-"]')].map(x => x.value).join(',')`)) === "800,1200,1800,2400");
  verifier("case ≤ 1 200 × ≤ 1 800 : 750 €", (await page.js(`document.querySelector('[data-case="2-1"]').value`)) === "750");
  await page.js(`(() => {
    const el = document.querySelector('[data-case="2-1"]');
    el.focus();
    const dt = new DataTransfer();
    dt.setData('text/plain', '780\\t990');
    el.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true }));
  })()`);
  await pause(250);
  const colles = await page.js(`['2-1', '2-2'].map(c => document.querySelector('[data-case="' + c + '"]').value).join(',')`);
  verifier("bloc collé : 780 et 990", colles === "780,990", colles);
  await capture("grille");
  await page.cliquer('[data-grille="enregistrer"]');
  await notification(page, "Grille de prix enregistrée", verifier, "grille enregistrée");
  await onglet(page, "essayer");
  await page.attendre(`document.querySelector('[data-etape="dimensions"]')`, { delai: 8000 });
  await etape(page, "dimensions");
  await page.saisir('input[data-question="largeur"]', "1200");
  await page.saisir('input[data-question="hauteur"]', "1450");
  await attendrePrix(page, "900,00 €", verifier, "essai 1 200 × 1 450 : 780 € + deux vantaux 120 €");

  // 4. Copie du modèle « Fenêtre bois »
  await page.aller("/configurateur");
  await page.attendre(`document.querySelector('[data-dupliquer="FEN-BOIS"]')`, { delai: 8000 });
  await page.cliquer('[data-dupliquer="FEN-BOIS"]');
  await page.attendre(`document.querySelector('tr[data-modele="FEN-BOIS_COPIE"]')`, { delai: 8000 }).then(
    async () => verifier("copie listée : « Fenêtre bois (copie) »", espaces(await page.texte('tr[data-modele="FEN-BOIS_COPIE"] a')) === "Fenêtre bois (copie)"),
    async () => verifier("copie listée : « Fenêtre bois (copie) »", false, espaces(await page.texte("app-notifications"))),
  );

  // 5. Export du « Volet battant bois », import sous d'autres codes, import en double refusé
  const dossier = join(dossierDonnees, "modeles");
  mkdirSync(dossier, { recursive: true });
  await page.js(`window.__e2eDialogues = { enregistrer: (nom) => ${JSON.stringify(dossier + "\\")} + nom }`);
  await page.cliquer('[data-exporter="VOLET_BATTANT_BOIS"]');
  await notification(page, "exporté dans VOLET_BATTANT_BOIS.json", verifier, "volet exporté");
  const original = join(dossier, "VOLET_BATTANT_BOIS.json");
  const fichier = JSON.parse(readFileSync(original, "utf8"));
  verifier(
    "fichier : le modèle, ses 4 questions, son article",
    fichier.format === "anvaya-configurateur" && fichier.modele === "VOLET_BATTANT_BOIS" && fichier.questions.length === 4 && fichier.produits.length === 1,
    JSON.stringify({ modele: fichier.modele, questions: fichier.questions?.length, produits: fichier.produits?.length }),
  );
  const copie = structuredClone(fichier);
  copie.modele = "VOLET_IMPORTE";
  Object.assign(copie.modeles.at(-1), { code: "VOLET_IMPORTE", nom: "Volet importé" });
  Object.assign(copie.produits[0], { code: "VOLET-IMPORTE", designation: "Volet importé", modele: "VOLET_IMPORTE" });
  const renomme = join(dossier, "volet-importe.json");
  writeFileSync(renomme, JSON.stringify(copie, null, 2));
  await page.js(`window.__e2eDialogues = { ouvrir: () => ${JSON.stringify(renomme)} }`);
  await page.cliquer('[data-configurateur="importer"]');
  await page.attendre(`document.querySelector('#modele-code')?.value === 'VOLET_IMPORTE'`, { delai: 8000 }).then(
    () => verifier("import : le modèle s'ouvre", true),
    async () => verifier("import : le modèle s'ouvre", false, espaces(await page.texte("[role=alert]")) + " " + espaces(await page.texte("app-notifications"))),
  );
  const message = espaces(await page.texte("app-notifications"));
  verifier("import : rien de nouveau dans le dictionnaire, règle renommée", message.includes("0 question créée") && message.includes("Grand volet (2)"), message);
  verifier("import : l'article importé chiffre le modèle", espaces(await page.texte('[data-modele="articles"]')).includes("Volet importé"));
  await page.aller("/configurateur");
  await page.attendre(`document.querySelector('[data-essayer="VOLET-IMPORTE"]')`, { delai: 8000 });
  await page.cliquer('[data-essayer="VOLET-IMPORTE"]');
  await page.attendre(`document.querySelector('[data-configurateur="prix-unitaire"]')`, { delai: 8000 });
  await attendrePrix(page, "180,00 €", verifier, "volet importé : 180 € (lames pleines)");
  await page.aller("/configurateur");
  await page.attendre(`document.querySelector('[data-configurateur="importer"]')`, { delai: 8000 });
  await page.js(`window.__e2eDialogues = { ouvrir: () => ${JSON.stringify(original)} }`);
  await page.cliquer('[data-configurateur="importer"]');
  await page.attendre(`(document.querySelector('[role=alert]')?.textContent ?? '').includes('existe déjà')`, { delai: 8000 }).then(
    async () => verifier("même fichier une seconde fois : refusé", espaces(await page.texte("[role=alert]")).includes("le modèle « VOLET_BATTANT_BOIS » existe déjà")),
    async () => verifier("même fichier une seconde fois : refusé", false, espaces(await page.texte("main"))),
  );
  await capture("import-refuse");
}
