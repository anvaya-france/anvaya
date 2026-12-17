// Activité de l'entreprise (étape G2) : en « Fabrication et vente », le devis parle de
// livraison, sans champs ni mentions de travaux du bâtiment (début, déchets, décennale) ; les
// préférences cachent la retenue de garantie et les déchets. Puis retour aux travaux du
// bâtiment pour les scénarios suivants. Étape G3 : métier d'intervention (électricité) et
// qualification RGE dans Paramètres › Société ; le devis parle d'intervention et imprime la
// qualification ; texte type des déchets du métier ; catalogue de départ ajouté depuis la
// Bibliothèque, refusé la deuxième fois.
import { pause } from "../cdp.mjs";

const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();
const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;

async function activite(page, libelle) {
  await page.aller("/parametres/societe");
  await page.attendre(`document.querySelector('#activite option + option') && document.querySelector('#raisonSociale')?.value`, { delai: 8000 });
  await page.choisir("#activite", libelle);
  await pause(200);
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`(document.querySelector('app-notifications')?.textContent ?? '').includes('enregistr')`, { delai: 8000 });
  await pause(300);
}

async function taper(page, selecteur, texte) {
  await page.js(`(() => { const el = document.querySelector(${JSON.stringify(selecteur)}); el.focus();
    el.value = ${JSON.stringify(texte)}; el.dispatchEvent(new Event('input', { bubbles: true })); })()`);
}

export default async function (page, { verifier, capture }) {
  // 1. Fabrication et vente : l'assureur devient la RC Pro
  await activite(page, "Fabrication et vente");
  verifier("assureur : RC Pro, sans décennale", espaces(await page.js(`document.querySelector('#assuranceNom')?.closest('app-champ')?.textContent`)).includes("Assureur (RC Pro)"));

  // 2. Un devis : livraison, pas de champs de travaux ni de déchets
  await page.aller("/devis/nouveau");
  await page.attendre(`document.querySelector('[data-choix-client]')`, { delai: 8000 });
  await taper(page, "[data-choix-client]", "M. et Mme Dupont");
  await page.attendre(`document.querySelector('[data-option-client="M. et Mme Dupont"]')`);
  await page.js(`document.querySelector('[data-option-client="M. et Mme Dupont"]').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))`);
  await page.attendre(`document.querySelector('#adresseChantierId')`);
  await pause(300);
  const formulaire = espaces(await page.texte("form"));
  verifier("section « Client et livraison »", formulaire.includes("Client et livraison"));
  verifier("« Adresse de livraison »", espaces(await page.js(`document.querySelector('#adresseChantierId').closest('app-champ').textContent`)).includes("Adresse de livraison"));
  verifier("ni début des travaux ni déchets", !(await page.js(`!!document.querySelector('#dateDebutTravaux') || !!document.querySelector('#gestionDechets')`)));
  verifier("pas d'avertissement de travaux", !espaces(await page.texte('[data-editeur="avertissements"]')).match(/travaux|déchets/));
  await capture("devis");
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await pause(200);
  await page.saisir(cellule(0, "designation"), "PC de bureau assemblé");
  await page.saisir(cellule(0, "prixUnitaire"), "900");
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`/^\\/devis\\/\\d+$/.test(location.pathname) && document.querySelector('[data-document="numero"]')`, { delai: 8000 });
  verifier("devis : aucun avertissement de chantier", !espaces(await page.texte('[data-document="avertissements"]')).match(/chantier|travaux|déchets/));
  await page.cliquer('[data-onglet-fiche="mentions"]');
  await pause(300);
  const mentions = espaces(await page.texte('[data-document="mentions"]'));
  verifier("assurance sans « décennale »", mentions.includes("Assurance professionnelle : Assurances du Bâtiment") && !mentions.includes("décennale"), mentions);
  verifier("pas d'attestation de TVA réduite", !mentions.includes("Je soussigné(e)"));

  // 3. Préférences › Documents : ni retenue de garantie ni déchets
  await page.aller("/parametres/documents");
  await page.attendre(`document.querySelector('#validiteDevisJours')`, { delai: 8000 });
  verifier("retenue et déchets cachés", !(await page.js(`!!document.querySelector('[data-documents="retenue"]') || !!document.querySelector('[data-documents="dechets"]')`)));

  // 4. Retour aux travaux du bâtiment
  await activite(page, "Travaux du bâtiment");
  await page.aller("/parametres/documents");
  await page.attendre(`document.querySelector('#validiteDevisJours')`, { delai: 8000 });
  verifier("travaux : retenue et déchets de retour", await page.js(`!!document.querySelector('[data-documents="retenue"]') && !!document.querySelector('[data-documents="dechets"]')`));

  // 5. Métier et qualification (étape G3) ; hors travaux, le métier de l'assistant a été retiré
  await page.aller("/parametres/societe");
  await page.attendre(`document.querySelector('#metier option + option') && document.querySelector('#raisonSociale')?.value`, { delai: 8000 });
  verifier("hors travaux, le métier a été retiré", (await page.js(`document.querySelector('#metier').value`)) === "");
  await page.choisir("#metier", "Électricité");
  await pause(200);
  verifier("code APE saisi gardé", (await page.js(`document.querySelector('#codeApe').value`)) === "16.23Z");
  await page.cliquer('[data-autre-metier="plomberie"]');
  await page.cliquer('[data-societe="ajouter-qualification"]');
  await pause(200);
  await page.saisir("#qualification-nom-0", "RGE Qualifelec");
  await page.saisir("#qualification-numero-0", "E-12345");
  await page.saisir("#qualification-domaine-0", "photovoltaïque");
  await page.saisir("#qualification-date-0", "2030-12-31");
  await capture("metier");
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`(document.querySelector('app-notifications')?.textContent ?? '').includes('enregistr')`, { delai: 8000 });
  await page.aller("/parametres/societe");
  await page.attendre(`document.querySelector('#metier')?.value === 'electricite'`, { delai: 8000 }).then(
    () => verifier("métier enregistré", true),
    (e) => verifier("métier enregistré", false, e.message),
  );
  verifier(
    "autre métier et qualification relus",
    await page.js(`document.querySelector('[data-autre-metier="plomberie"]')?.checked && document.querySelector('#qualification-nom-0')?.value === 'RGE Qualifelec'`),
  );

  // 6. Un devis : intervention à l'écran, qualification au pied
  await page.aller("/devis/nouveau");
  await page.attendre(`document.querySelector('[data-choix-client]')`, { delai: 8000 });
  await taper(page, "[data-choix-client]", "M. et Mme Dupont");
  await page.attendre(`document.querySelector('[data-option-client="M. et Mme Dupont"]')`);
  await page.js(`document.querySelector('[data-option-client="M. et Mme Dupont"]').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))`);
  await page.attendre(`document.querySelector('#adresseChantierId')`);
  await pause(300);
  verifier("section « Client et intervention »", espaces(await page.texte("form")).includes("Client et intervention"));
  verifier("« Lieu d'intervention »", espaces(await page.js(`document.querySelector('#adresseChantierId').closest('app-champ').textContent`)).includes("Lieu d'intervention"));
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await pause(200);
  await page.saisir(cellule(0, "designation"), "Remplacement du tableau électrique");
  await page.saisir(cellule(0, "prixUnitaire"), "1200");
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`/^\\/devis\\/\\d+$/.test(location.pathname) && document.querySelector('[data-document="numero"]')`, { delai: 8000 });
  await page.cliquer('[data-onglet-fiche="mentions"]');
  await pause(300);
  const pied = espaces(await page.texte('[data-document="mentions"]'));
  verifier(
    "qualification au pied du devis",
    pied.includes("Qualification : RGE Qualifelec n° E-12345 (photovoltaïque, valable jusqu'au 31/12/2030)."),
    pied,
  );
  await capture("qualification");

  // 7. Préférences › Documents : texte type des déchets du métier
  await page.aller("/parametres/documents");
  await page.attendre(`document.querySelector('[data-documents="texte-metier"]')`, { delai: 8000 }).then(
    () => verifier("« Texte type de mon métier » proposé", true),
    (e) => verifier("« Texte type de mon métier » proposé", false, e.message),
  );
  await page.cliquer('[data-documents="texte-metier"]');
  await pause(200);
  verifier("texte des déchets de l'électricien (DEEE)", (await page.js(`document.querySelector('#mentionDechets').value`)).includes("DEEE"));
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`(document.querySelector('app-notifications')?.textContent ?? '').includes('enregistr')`, { delai: 8000 });

  // 8. Bibliothèque : un catalogue de départ à côté des articles, refusé la deuxième fois
  for (const essai of [1, 2]) {
    await page.aller("/bibliotheque");
    await page.attendre(`document.querySelector('[data-bibliotheque="ajouter-depart"]')`, { delai: 8000 });
    await page.cliquer('[data-bibliotheque="ajouter-depart"]');
    await page.attendre(`document.querySelector('[data-depart="platrerie_peinture"]')`);
    await page.cliquer('[data-depart="platrerie_peinture"]');
    // Rien n'est enregistré avant la confirmation.
    await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
    if (essai === 1) {
      await page.cliquer('dialog[open] [data-confirmation="annuler"]');
      await pause(300);
      verifier(
        "annuler n'ajoute pas le catalogue",
        !(await page.js(`(document.querySelector('app-arbre-familles')?.textContent ?? '').includes('Plâtrerie, isolation, peinture')`)),
      );
      await page.cliquer('[data-bibliotheque="ajouter-depart"]');
      await page.attendre(`document.querySelector('[data-depart="platrerie_peinture"]')`);
      await page.cliquer('[data-depart="platrerie_peinture"]');
      await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
    }
    await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
    const attendu = essai === 1 ? "Catalogue « Plâtrerie, peinture » ajouté" : "déjà installé";
    const libelle = essai === 1 ? "catalogue Plâtrerie, peinture ajouté" : "deuxième ajout refusé";
    const vu = await page.attendre(`(document.querySelector('app-notifications')?.textContent ?? '').includes(${JSON.stringify(attendu)})`, { delai: 10000 }).then(
      () => true,
      () => false,
    );
    verifier(libelle, vu, espaces(await page.texte("app-notifications")));
  }
  verifier(
    "sa famille dans la bibliothèque",
    await page.attendre(`(document.querySelector('app-arbre-familles')?.textContent ?? '').includes('Plâtrerie, isolation, peinture')`, { delai: 8000 }).then(() => true, () => false),
  );
}
