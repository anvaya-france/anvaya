// Étape C7b : règles de validation des devis (avertir, bloquer la finalisation), réglage du
// dessin des produits configurés, réponse « Fichier » (question ajoutée à la fenêtre, fichier
// joint dans l'assistant, relu dans « Voir la configuration »). Après 87 (devis configurés) et
// 88 ; avant 90 (sauvegarde).
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pause } from "../cdp.mjs";

const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;
const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();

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

/** Règle de validation des devis créée dans l'onglet « Validation des devis ». */
async function regle(page, nom, action, condition, message, verifier) {
  await page.cliquer('[data-regle-validation="nouvelle"]');
  await page.attendre(`document.querySelector('#validation-nom')`);
  await page.saisir("#validation-nom", nom);
  await page.choisir("#validation-action", action);
  await page.saisir("#validation-message", message);
  await page.saisir('[data-cle="validation-condition"]', condition);
  await page.attendre(`document.querySelector('[data-regle-validation="formulaire"] [data-expression="valide"]')`, { delai: 5000 }).then(
    () => verifier(`« ${nom} » : condition acceptée (ligne.…)`, true),
    async () => verifier(`« ${nom} » : condition acceptée (ligne.…)`, false, await page.texte('[data-regle-validation="formulaire"]')),
  );
  await page.cliquerTexte('[data-regle-validation="formulaire"] button', "Enregistrer");
  await page.attendre(`!document.querySelector('[data-regle-validation="formulaire"]')`, { delai: 5000 }).then(
    () => verifier(`règle « ${nom} » enregistrée`, true),
    async () => verifier(`règle « ${nom} » enregistrée`, false, (await page.textes(".champ-erreur")).join(" | ")),
  );
}

/** Configure la fenêtre de l'exemple sur la ligne `i` (1 200 × 1 450 mm) et l'applique. */
async function configurerFenetre(page, i, avantAppliquer = async () => {}) {
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(i, "code"))})`);
  await taper(page, cellule(i, "code"), "FEN-BOIS-SM");
  await page.attendre(`document.querySelector('[data-option-article="FEN-BOIS-SM"]')`);
  await page.js(`document.querySelector('[data-option-article="FEN-BOIS-SM"]').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))`);
  await page.attendre(`document.querySelector('dialog[open] [data-configurateur="prix-unitaire"]')`, { delai: 8000 });
  await page.cliquer('dialog[open] [data-etape="dimensions"]');
  await page.attendre(`document.querySelector('dialog[open] input[data-question="largeur"]')`);
  await page.saisir('dialog[open] input[data-question="largeur"]', "1200");
  await pause(400);
  await page.saisir('dialog[open] input[data-question="hauteur"]', "1450");
  await pause(600);
  await avantAppliquer();
  await page.attendre(`!document.querySelector('[data-configuration-ligne="appliquer"]')?.disabled`, { delai: 6000 });
  await page.cliquer('[data-configuration-ligne="appliquer"]');
  await page.attendre(`!document.querySelector('dialog[open][data-configuration-ligne]') && document.querySelector(${JSON.stringify(cellule(i, "prixUnitaire"))})?.value`, { delai: 8000 });
}

async function enregistrer(page, verifier, nom) {
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`/^\\/devis\\/\\d+$/.test(location.pathname)`, { delai: 8000 }).then(
    () => verifier(nom, true),
    async () => verifier(nom, false, (await page.textes(".champ-erreur, [role=alert], app-notifications")).join(" | ")),
  );
}

export default async function (page, { verifier, capture, dossierDonnees }) {
  // 1. Structure › Règles de prix et de devis › Validation des devis
  await page.aller("/structure/regles-prix");
  await page.attendre(`document.querySelector('[data-onglet-fiche="validation"]')`, { delai: 8000 });
  verifier("onglets « Prix » et « Validation des devis »", await page.js(`!!document.querySelector('[data-onglet-fiche="prix"]')`));
  await page.cliquer('[data-onglet-fiche="validation"]');
  await page.attendre(`document.querySelector('[data-regle-validation="nouvelle"]')`);
  await regle(page, "Remise à vérifier", "Avertir", "ligne.remise > 20", "Remise de {ligne.remise} % : à faire valider.", verifier);
  await regle(page, "Remise excessive", "Bloquer la finalisation", "ligne.remise > 50", "Remise de {ligne.remise} % : trop forte.", verifier);
  await capture("regles");

  // 2. Devis d'une fenêtre configurée à 30 % : un point d'attention
  await page.aller("/devis/nouveau");
  await choisirClient(page, "Club de voile du Lac");
  await configurerFenetre(page, 0);
  await page.saisir(cellule(0, "remise"), "30");
  await pause(300);
  await enregistrer(page, verifier, "devis à 30 % enregistré");
  await page.attendre(`document.querySelector('[data-document="avertissements"]')`, { delai: 5000 });
  verifier("point d'attention de la règle", espaces(await page.texte('[data-document="avertissements"]')).includes("Ligne 1 : Remise de 30 % : à faire valider."), await page.texte('[data-document="avertissements"]'));
  const devis = await page.js("location.pathname");

  // 3. À 60 % : bloquant ; « Finaliser » refusé avec le message
  await page.cliquer('[data-action="modifier"]');
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(0, "remise"))})`, { delai: 8000 });
  await page.saisir(cellule(0, "remise"), "60");
  await pause(300);
  await enregistrer(page, verifier, "devis à 60 % enregistré");
  await page.attendre(`document.querySelector('[data-document="blocages"]')`, { delai: 5000 }).then(
    async () => verifier("bloquant affiché", espaces(await page.texte('[data-document="blocages"]')).includes("Remise de 60 % : trop forte.")),
    () => verifier("bloquant affiché", false),
  );
  await capture("bloquant");
  await page.cliquer('[data-action="finaliser"]');
  await pause(600);
  verifier("finalisation refusée sans confirmation", !(await page.js(`!!document.querySelector('dialog[open] [data-confirmation="confirmer"]')`)));
  verifier("message du blocage", (await page.texte("app-notifications")).includes("ne peut pas être finalisé"), await page.texte("app-notifications"));

  // 4. Revenu à 10 % : finalisé ; l'aperçu PDF s'ouvre
  await page.cliquer('[data-action="modifier"]');
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(0, "remise"))})`, { delai: 8000 });
  await page.saisir(cellule(0, "remise"), "10");
  await pause(300);
  await enregistrer(page, verifier, "devis à 10 % enregistré");
  verifier("plus de bloquant", !(await page.js(`!!document.querySelector('[data-document="blocages"]')`)));
  await page.cliquer('[data-action="finaliser"]');
  await confirmer(page);
  await page.attendre(`!!document.querySelector('[data-action="accepter"]')`, { delai: 8000 }).then(
    () => verifier("devis finalisé", true),
    () => verifier("devis finalisé", false),
  );
  await page.cliquer('[data-action="apercu"]');
  await page.attendre(`document.querySelector('dialog[open] [data-apercu="cadre"]')`, { delai: 10000 }).then(
    async () => verifier("aperçu PDF (avec le dessin)", !(await page.js(`!!document.querySelector('dialog[open] [role=note]')`)), "avertissement d'impression"),
    async () => verifier("aperçu PDF (avec le dessin)", false, await page.texte("dialog[open]")),
  );
  await page.cliquer('[data-apercu="fermer"]');
  await pause(300);

  // 5. Préférences › Documents : le réglage du dessin, coché par défaut
  await page.aller("/parametres/documents");
  await page.attendre(`document.querySelector('[data-parametre="dessin-configures"]')`, { delai: 8000 }).then(
    async () => verifier("réglage « dessin des produits configurés » coché", await page.js(`document.querySelector('[data-parametre="dessin-configures"]').checked`)),
    () => verifier("réglage « dessin des produits configurés » coché", false),
  );

  // 6. Question « Plan de pose » (fichier), ajoutée à l'étape de la pose de la fenêtre
  await page.aller("/structure/questions/nouvelle");
  await page.attendre(`document.querySelector('#q-libelle')`);
  await page.saisir("#q-libelle", "Plan de pose");
  await page.choisir("#q-type", "Fichier");
  await pause(300);
  await page.cliquer('[data-question="enregistrer"]');
  await page.attendre(`/^\\/structure\\/questions\\/\\d+$/.test(location.pathname) || document.querySelector('.champ-erreur')`, { delai: 8000 });
  verifier("question « Fichier » enregistrée", /^\/structure\/questions\/\d+$/.test(await page.js("location.pathname")), (await page.textes(".champ-erreur")).join(" | "));
  await page.aller("/configurateur");
  await page.attendre(`document.querySelector('[data-modele="FEN-BOIS"] a')`, { delai: 8000 });
  await page.cliquer('[data-modele="FEN-BOIS"] a');
  await page.attendre(`document.querySelector('[data-question-placee="pose"]')`, { delai: 8000 });
  const etape = await page.js(`[...document.querySelectorAll('[data-etape-questions]')].find(el => el.querySelector('[data-question-placee="pose"]'))?.dataset.etapeQuestions`);
  await page.choisir(`[data-ajouter-question="${etape}"]`, "(plan_de_pose)");
  await pause(300);
  await page.cliquer('[data-modele="enregistrer"]');
  await page.attendre(`document.querySelector('[data-question-placee="plan_de_pose"]') && !document.querySelector('[data-modele="enregistrer"]')?.disabled`, { delai: 8000 });
  await pause(800);
  verifier("question placée dans le modèle", await page.js(`!!document.querySelector('[data-question-placee="plan_de_pose"]')`), (await page.textes(".champ-erreur, [data-erreur]")).join(" | "));

  // 7. Devis : le plan joint dans l'assistant, relu dans « Voir la configuration »
  const dossier = join(dossierDonnees, "e2e-fichiers");
  mkdirSync(dossier, { recursive: true });
  const plan = join(dossier, "plan-de-pose.pdf");
  writeFileSync(plan, "%PDF-1.4\n% plan de pose e2e\n");
  await page.aller("/devis/nouveau");
  await choisirClient(page, "Club de voile du Lac");
  await configurerFenetre(page, 0, async () => {
    await page.cliquer('dialog[open] [data-etape="pose"]');
    await page.attendre(`document.querySelector('dialog[open] [data-joindre="plan_de_pose"]')`, { delai: 5000 });
    await page.js(`window.__e2eDialogues = { ouvrir: () => ${JSON.stringify(plan)} }`);
    await page.cliquer('dialog[open] [data-joindre="plan_de_pose"]');
    await page.attendre(`document.querySelector('dialog[open] [data-fichier-joint="plan_de_pose"]')`, { delai: 8000 }).then(
      async () => verifier("fichier joint dans l'assistant", espaces(await page.texte('dialog[open] [data-fichier-joint="plan_de_pose"]')).includes("plan-de-pose.pdf")),
      async () => verifier("fichier joint dans l'assistant", false, await page.texte("dialog[open] [role=alert]")),
    );
    await page.js(`delete window.__e2eDialogues`);
    await capture("fichier");
  });
  verifier("le nom du plan dans la description", (await page.js(`document.querySelector('${cellule(0, "description")}')?.value ?? ''`)).includes("Plan de pose : plan-de-pose.pdf"));
  await enregistrer(page, verifier, "devis avec plan enregistré");
  await page.cliquer("[data-voir-configuration]");
  await page.attendre(`document.querySelector('dialog[open] [data-recapitulatif-fichier="plan_de_pose"]')`, { delai: 5000 }).then(
    async () => verifier("« Voir la configuration » : le plan, avec « Ouvrir »", espaces(await page.texte('dialog[open] [data-recapitulatif-fichier="plan_de_pose"]')).includes("plan-de-pose.pdf") && (await page.js(`!!document.querySelector('dialog[open] [data-ouvrir-fichier="plan_de_pose"]')`))),
    async () => verifier("« Voir la configuration » : le plan, avec « Ouvrir »", false, await page.texte("dialog[open]")),
  );
  await page.cliquer('[data-configuration-ligne="fermer"]');
  await pause(200);
  verifier("devis d'origine toujours là", !!devis);
}
