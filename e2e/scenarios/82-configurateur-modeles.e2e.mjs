// Administration du configurateur (étape C6b) : questions du dictionnaire (prix par formule,
// dessin, aperçu de la vignette), renommage refusé d'une question utilisée, modèle « Volet
// battant bois » (étapes, règle, texte, dessin, erreur sous son champ), article lié par sa
// fiche, essai dans l'éditeur, suppression refusée tant qu'un article l'utilise.
import { pause } from "../cdp.mjs";

const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();

async function enregistrerQuestion(page) {
  const avant = await page.js("location.pathname");
  await page.cliquer('[data-question="enregistrer"]');
  await page.attendre(
    `document.querySelector('.champ-erreur, [data-erreur]') || (location.pathname !== ${JSON.stringify(avant)} && document.querySelector('#q-code')?.value)`,
    { delai: 8000 },
  );
  await pause(500);
}

async function onglet(page, id) {
  await page.cliquer(`[data-onglet-fiche="${id}"]`);
  await pause(200);
}

const prix = (page) => page.texte('[data-configurateur="prix-unitaire"]').then(espaces);

export default async function (page, { verifier, capture }) {
  // 1. Question « Type de lames » : pleines (panneau), persiennes 60 € le m² (formule)
  await page.aller("/structure/questions/nouvelle");
  await page.attendre(`document.querySelector('#q-libelle')`);
  await page.saisir("#q-libelle", "Type de lames");
  await page.saisir("#rep-libelle-0", "Lames pleines");
  await page.cliquer("#rep-defaut-0");
  await page.choisir("#rep-remplissage-0", "Panneau plein");
  await page.saisir("#rep-libelle-1", "Persiennes");
  await page.choisir("#rep-mode-1", "Formule");
  await page.attendre(`document.querySelector('[data-cle="rep-formule-1"]')`);
  await page.saisir('[data-cle="rep-formule-1"]', "60 * largeur * hauteur / 1000000");
  await page.choisir("#rep-remplissage-1", "Panneau plein");
  await page.saisir("#rep-croisillons-h-1", "4");
  await pause(300);
  verifier("aperçu de la vignette : persiennes avec formule", espaces(await page.texte('[data-reponse="1"] [data-apercu-vignette]')).includes("+ formule"));
  await capture("question");
  await enregistrerQuestion(page);
  verifier("question enregistrée", /^\/structure\/questions\/\d+$/.test(await page.js("location.pathname")), (await page.textes(".champ-erreur, [data-erreur]")).join(" | "));
  verifier("code construit à partir du libellé", (await page.js(`document.querySelector('#q-code').value`)) === "type_de_lames");
  verifier("codes des réponses construits", (await page.js(`document.querySelector('#rep-code-1').value`)) === "persiennes");

  // 2. Question « Battants » : un (paumelles à gauche) ou deux battants, dessinés
  await page.aller("/structure/questions/nouvelle");
  await page.attendre(`document.querySelector('#q-libelle')`);
  await page.saisir("#q-libelle", "Battants");
  await page.saisir("#q-code", "battants");
  await page.saisir("#rep-libelle-0", "Un battant");
  await page.saisir("#rep-code-0", "1");
  await page.saisir("#rep-vantaux-0", "1");
  await page.choisir("#rep-ouverture-0", "À la française, paumelles à gauche");
  await page.saisir("#rep-libelle-1", "Deux battants");
  await page.saisir("#rep-code-1", "2");
  await page.saisir("#rep-vantaux-1", "2");
  await page.cliquer("#rep-defaut-1");
  await pause(300);
  verifier("aperçu : deux vantaux dessinés", await page.js(`!!document.querySelector('[data-reponse="1"] [data-apercu-vignette] [data-visuel="vantaux"]')`));
  verifier("aperçu : pictogramme d'ouverture", await page.js(`!!document.querySelector('[data-reponse="0"] [data-apercu-vignette] [data-visuel="ouverture"]')`));
  await enregistrerQuestion(page);
  verifier("question « Battants » enregistrée", /^\/structure\/questions\/\d+$/.test(await page.js("location.pathname")));

  // 3. « largeur » est lue par des formules : son code ne change pas
  await page.aller("/structure/questions");
  await page.attendre(`document.querySelector('[data-question-lien="largeur"]')`, { delai: 8000 });
  await page.cliquer('[data-question-lien="largeur"]');
  await page.attendre(`document.querySelector('#q-code')?.value === 'largeur'`, { delai: 8000 });
  verifier("« Utilisée dans » : la fenêtre bois", espaces(await page.texte('[data-question="modeles"]')).includes("Fenêtre bois"));
  await page.saisir("#q-code", "largeur_mm");
  await enregistrerQuestion(page);
  const refus = (await page.textes(".champ-erreur")).join(" | ");
  verifier("renommage de « largeur » refusé (formules)", refus.includes("est utilisée par") && refus.includes("par exemple"), refus);

  // 4. Modèle « Volet battant bois » : étapes, règle (erreur puis corrigée), texte, dessin
  await page.aller("/configurateur");
  await page.attendre(`document.querySelector('[data-configurateur="nouveau-modele"]')`, { delai: 8000 });
  await page.cliquer('[data-configurateur="nouveau-modele"]');
  await page.attendre(`document.querySelector('#modele-nom') && document.querySelector('[data-ajouter-question="0"] option + option')`, { delai: 8000 });
  await page.saisir("#modele-nom", "Volet battant bois");
  await page.choisir('[data-ajouter-question="0"]', "(largeur)");
  await pause(150);
  await page.choisir('[data-ajouter-question="0"]', "(hauteur)");
  await page.cliquer('[data-modele="ajouter-etape"]');
  await pause(150);
  await page.saisir("#etape-libelle-1", "Volet");
  await page.choisir('[data-ajouter-question="1"]', "(battants)");
  await pause(150);
  await page.choisir('[data-ajouter-question="1"]', "(type_de_lames)");
  await pause(200);
  const placees = await page.js(`[...document.querySelectorAll('[data-question-placee]')].map(x => x.dataset.questionPlacee).join(',')`);
  verifier("questions placées dans les étapes", placees === "largeur,hauteur,battants,type_de_lames", placees);
  await capture("etapes");
  await onglet(page, "regles");
  await page.cliquer('[data-modele="ajouter-regle"]');
  await pause(200);
  await page.saisir("#regle-nom-0", "Grand volet");
  await page.saisir('[data-cle="regle-condition-0"]', "hauteur >");
  await page.saisir("#regle-message-0", "Volet de plus de 1,8 m : ferrure renforcée ({hauteur} mm).");
  await onglet(page, "texte");
  await page.saisir("#modele-texte", "Volet bois {label(type_de_lames)} {largeur} × {hauteur} mm");
  await page.choisir("#modele-dessin", "Menuiserie");
  await page.cliquer('[data-modele="enregistrer"]');
  await page.attendre(`document.querySelector('[data-erreur="regles.0.condition"]')`, { delai: 8000 }).then(
    () => verifier("condition fausse : erreur sous le champ, onglet Règles", true),
    async () => verifier("condition fausse : erreur sous le champ, onglet Règles", false, await page.texte("main")),
  );
  await page.saisir('[data-cle="regle-condition-0"]', "hauteur > 1800");
  await page.cliquer('[data-modele="enregistrer"]');
  await page.attendre(`/^\\/configurateur\\/modeles\\/\\d+$/.test(location.pathname)`, { delai: 8000 }).then(
    () => verifier("modèle enregistré", true),
    async () => verifier("modèle enregistré", false, (await page.textes("[data-erreur]")).join(" | ")),
  );
  const modele = await page.js("location.pathname");
  await page.attendre(`document.querySelector('#modele-code')?.value === 'VOLET_BATTANT_BOIS'`, { delai: 8000 });
  await onglet(page, "texte");
  const points = await page.js(`[...document.querySelectorAll('[data-point-dessin]')].map(x => x.dataset.pointDessin).join(',')`);
  verifier("contrôle du dessin : cotes, vantaux, ouverture ; couleurs à faire", points === "true,true,true,false", points);
  await onglet(page, "essayer");
  verifier("essai : aucun article encore", await page.js(`!!document.querySelector('[data-modele="essai-sans-article"]')`));

  // 5. Article « Volet battant bois » (180 €) lié au modèle par sa fiche
  await page.aller("/bibliotheque/nouveau");
  await page.attendre(`document.querySelector('#designation') && document.querySelector('#modeleConfigurationId option + option')`, { delai: 8000 });
  await page.saisir("#designation", "Volet battant bois");
  await page.choisir("#uniteId", "u — ");
  await page.choisir("#tauxTvaId", "TVA 20 %");
  await page.saisir("#modePrix", "fixe");
  await pause(200);
  await page.saisir("#prixAchat", "100");
  await page.saisir("#prixVente", "180");
  await page.choisir("#modeleConfigurationId", "Volet battant bois");
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`document.querySelector('[data-fiche="configurer"]')`, { delai: 8000 }).then(
    () => verifier("article lié au modèle : « Configurer (essai) »", true),
    async () => verifier("article lié au modèle : « Configurer (essai) »", false, (await page.textes(".champ-erreur, [role=alert]")).join(" | ")),
  );

  // 6. Essai dans l'éditeur : persiennes 60 € le m², deux battants pleins, avertissement
  await page.aller(modele);
  await page.attendre(`document.querySelector('[data-onglet-fiche="essayer"]')`, { delai: 8000 });
  await onglet(page, "essayer");
  await page.attendre(`document.querySelector('[data-configurateur="prix-unitaire"]') && document.querySelector('input[data-question="largeur"]')`, { delai: 8000 });
  await page.saisir('input[data-question="largeur"]', "1200");
  await page.saisir('input[data-question="hauteur"]', "1400");
  await pause(400);
  await page.cliquer('[data-etape="volet"]');
  await page.attendre(`document.querySelector('[data-question="type_de_lames"] [data-reponse="persiennes"]')`);
  await page.cliquer('[data-question="type_de_lames"] [data-reponse="persiennes"]');
  await page.attendre(`(document.querySelector('[data-configurateur="prix-unitaire"]')?.textContent ?? '').replace(/[\\s  ]+/g, ' ').trim() === '280,80 €'`, { delai: 5000 }).then(
    () => verifier("essai : 180 € + persiennes 100,80 €", true),
    async () => verifier("essai : 180 € + persiennes 100,80 €", false, await prix(page)),
  );
  verifier("dessin : deux battants", (await page.js(`document.querySelectorAll('[data-dessin-vantail]').length`)) === 2);
  await capture("essai");
  await page.cliquer('[data-etape="dimensions"]');
  await page.attendre(`document.querySelector('input[data-question="hauteur"]')`);
  await page.saisir('input[data-question="hauteur"]', "1900");
  await page.attendre(`document.querySelector('[data-configurateur="avertissements"]')`, { delai: 5000 }).then(
    async () => verifier("règle « Grand volet » : avertissement", espaces(await page.texte('[data-configurateur="avertissements"]')).includes("ferrure renforcée (1900 mm)")),
    () => verifier("règle « Grand volet » : avertissement", false),
  );

  // 7. Suppression du modèle refusée : un article l'utilise
  await page.aller("/configurateur");
  await page.attendre(`document.querySelector('[data-supprimer-modele="VOLET_BATTANT_BOIS"]')`, { delai: 8000 });
  await page.cliquer('[data-supprimer-modele="VOLET_BATTANT_BOIS"]');
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(800);
  verifier("suppression refusée : le modèle reste", await page.js(`!!document.querySelector('[data-modele="VOLET_BATTANT_BOIS"]')`));
}
