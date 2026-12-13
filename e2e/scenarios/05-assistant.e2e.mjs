// Assistant de démarrage : une base neuve l'ouvre ; activité et métiers (code APE suggéré, étape
// G3), erreurs de saisie, TVA déduite du SIRET, logo, catalogues de départ cochés d'après les
// métiers (menuiserie seule gardée pour les scénarios suivants), puis « Terminer » mène à Mon
// Tableau avec le nom de l'entreprise dans le menu.
import { writeFileSync } from "node:fs";
import { join } from "node:path";

import { pause } from "../cdp.mjs";

/** PNG 1×1 transparent. */
const PNG = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

const etape = (page) => page.js(`Number(document.querySelector('[data-assistant="etape"]')?.dataset.etape)`);

async function suivant(page) {
  await page.cliquer('[data-assistant="suivant"]');
  await pause(300);
}

export default async function (page, { verifier, capture, dossierDonnees }) {
  await page.attendre(`location.pathname === '/assistant'`, { delai: 10000 }).then(
    () => verifier("une base neuve ouvre l'assistant", true),
    (e) => verifier("une base neuve ouvre l'assistant", false, e.message),
  );
  await page.attendre(`document.querySelector('#raisonSociale')`);

  // Étape 1 : activité et identité
  await page.choisir("#activite", "Travaux du bâtiment");
  await page.attendre(`document.querySelector('#metier option + option')`, { delai: 8000 });
  const ape = () => page.js(`document.querySelector('#codeApe').value`);
  await page.choisir("#metier", "Électricité");
  await pause(200);
  verifier("code APE suggéré par le métier (43.21A)", (await ape()) === "43.21A", await ape());
  await page.choisir("#metier", "Menuiserie");
  await pause(200);
  verifier("le code suggéré suit le métier (43.32A)", (await ape()) === "43.32A", await ape());
  verifier("autres métiers proposés, sans le principal", await page.js(`!!document.querySelector('[data-autre-metier="plomberie"]') && !document.querySelector('[data-autre-metier="menuiserie"]')`));
  await page.cliquer('[data-autre-metier="plomberie"]');
  await page.saisir("#formeJuridique", "SARL");
  await page.saisir("#raisonSociale", "Atelier du Chêne");
  await page.saisir("#siret", "73282932000075");
  await suivant(page);
  const erreurs = await page.textes(".champ-erreur");
  verifier("SIRET invalide bloque l'étape", (await etape(page)) === 1 && erreurs.some((e) => e.includes("clé de contrôle")), erreurs.join(" | "));
  await page.saisir("#siret", "732 829 320 00074");
  await pause(200);
  verifier("TVA proposée depuis le SIRET", (await page.texte("#tvaIntracom ~ .champ-aide button")) === "utiliser FR44732829320");
  await page.cliquer("#tvaIntracom ~ .champ-aide button");
  await page.saisir("#codeApe", "16.23Z");
  await page.saisir("#immatriculation", "RCS Lyon 732 829 320");
  await page.saisir("#capital", "10000");
  await capture("identite");
  await suivant(page);
  verifier("étape 2 atteinte", (await etape(page)) === 2);

  // Étape 2 : coordonnées, assurance, logo
  await page.saisir("#adresseLigne1", "14 rue des Artisans");
  await page.saisir("#codePostal", "69007");
  await page.saisir("#ville", "Lyon");
  await page.saisir("#email", "contact@atelierduchene.exemple.fr");
  await page.saisir("#assuranceNom", "Assurances du Bâtiment");
  await page.saisir("#assurancePolice", "DEC-2026-123456");
  await page.saisir("#assuranceZone", "France métropolitaine");
  await page.saisir("#mediateurNom", "Médiateur de la consommation CM2C");
  const logo = join(dossierDonnees, "logo.png");
  writeFileSync(logo, Buffer.from(PNG, "base64"));
  await page.js(`window.__e2eDialogues = { ouvrir: () => ${JSON.stringify(logo)} }`);
  await page.cliquer('[data-assistant="logo"]');
  // L'aperçu du logo choisi (l'en-tête de l'assistant a aussi une image : le logo d'anvaya).
  await page.attendre(`document.querySelector('[data-assistant="apercu-logo"]')?.src.startsWith('data:image/png')`, { delai: 8000 }).then(
    () => verifier("logo ajouté", true),
    async (e) => verifier("logo ajouté", false, `${e.message} | notifications : ${await page.texte("app-notifications")}`),
  );
  await suivant(page);
  verifier("étape 3 atteinte", (await etape(page)) === 3);

  // Étape 3 : TVA, exercice, banque
  const annee = new Date().getFullYear();
  verifier("exercice proposé : année civile", (await page.js(`document.querySelector('#dateDebut').value`)) === `${annee}-01-01`);
  await page.saisir("#banqueNom", "Crédit Agricole");
  await page.saisir("#iban", "FR76 3000 6000 0112 3456 7890 188");
  await suivant(page);
  verifier("IBAN invalide signalé", (await page.textes(".champ-erreur")).some((e) => e.includes("IBAN")));
  await page.saisir("#iban", "FR76 3000 6000 0112 3456 7890 189");
  await page.saisir("#bic", "AGRIFRPP");
  await capture("fiscalite");
  await suivant(page);
  verifier("étape 4 atteinte", (await etape(page)) === 4);

  // Étape 4 : catalogues de départ cochés d'après les métiers (menuiserie et plomberie)
  const coche = (code) => page.js(`document.querySelector('[data-depart="${code}"]')?.getAttribute('aria-checked')`);
  verifier("menuiserie et plomberie cochées", (await coche("menuiserie")) === "true" && (await coche("plomberie")) === "true");
  verifier("électricité non cochée", (await coche("electricite")) === "false");
  await capture("catalogue");
  // Les scénarios suivants partent du seul catalogue de menuiserie.
  await page.cliquer('[data-depart="plomberie"]');
  verifier("plomberie décochée", (await coche("plomberie")) === "false");
  await page.cliquer('[data-assistant="terminer"]');

  await page.attendre(`location.pathname === '/tableau'`, { delai: 10000 }).then(
    () => verifier("« Terminer » mène à Mon Tableau", true),
    (e) => verifier("« Terminer » mène à Mon Tableau", false, e.message),
  );
  await page.attendre(`document.querySelector('[data-sidebar="nom"]')?.textContent.includes('Atelier du Chêne')`).then(
    () => verifier("le menu affiche l'entreprise", true),
    (e) => verifier("le menu affiche l'entreprise", false, e.message),
  );
  verifier("toutes les mentions obligatoires renseignées", !(await page.js(`!!document.querySelector('[data-tableau="mentions"]')`)));
  verifier("catalogue de menuiserie installé", (await page.texte("app-notifications"))?.includes("Catalogue « Menuiserie » installé"), await page.texte("app-notifications"));
  await capture("tableau");

  // Au redémarrage de la page, l'assistant ne revient pas.
  await page.aller("/tableau");
  verifier("l'assistant ne revient pas", (await page.js("location.pathname")) === "/tableau");
}
