// Sauvegarde manuelle, restauration (avec copie de sécurité) et sauvegarde automatique à la fermeture.
// Ce scénario remplace la base par une sauvegarde faite juste avant : rien n'est perdu pour la suite.
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";

import { pause } from "../cdp.mjs";

const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)})`);

const nomsClients = async (page) => (await invoquer(page, "lister_clients", { inclureArchives: true })).map((c) => c.nomAffiche);

const automatiques = (dossierDonnees) => {
  const dossier = join(dossierDonnees, "Sauvegardes");
  return existsSync(dossier) ? readdirSync(dossier).filter((f) => f.startsWith("auto-")) : [];
};

let automatiquesAvantFermeture = 0;

export default async function (page, { verifier, capture, dossierDonnees }) {
  await page.aller("/sauvegarde");
  await page.attendre(`document.querySelector('[data-sauvegarde="version"]')?.textContent.trim() === '53'`).then(
    () => verifier("informations de la base (schéma v53)", true),
    (e) => verifier("informations de la base (schéma v53)", false, e.message),
  );

  // Sauvegarde manuelle vers un fichier choisi
  const fichier = join(dossierDonnees, "manuelle.sqlite");
  await page.js(`window.__e2eDialogues = { enregistrer: () => ${JSON.stringify(fichier)}, ouvrir: () => ${JSON.stringify(fichier)} }`);
  await page.cliquer('[data-sauvegarde="enregistrer"]');
  await pause(800);
  verifier("sauvegarde manuelle créée", existsSync(fichier));
  const avant = await nomsClients(page);

  // Modification après la sauvegarde, puis restauration
  await invoquer(page, "creer_client", { client: { type: "particulier", nom: "Créé après la sauvegarde" } });
  verifier("client ajouté après la sauvegarde", (await nomsClients(page)).length === avant.length + 1);
  await page.cliquer('[data-sauvegarde="restaurer"]');
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  verifier("confirmation forte avant restauration", (await page.texte("dialog[open]")).includes("remplacées"));
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(2500); // rechargement de l'application
  await page.attendre(`document.querySelector('app-notifications')?.textContent.includes('Sauvegarde restaurée')`, { delai: 10000 }).then(
    () => verifier("application rechargée après restauration", true),
    (e) => verifier("application rechargée après restauration", false, e.message),
  );
  const apres = await nomsClients(page);
  verifier("données revenues à l'état sauvegardé", JSON.stringify(apres) === JSON.stringify(avant), apres.join(", "));
  await page.attendre(`document.querySelector('app-sauvegarde app-liste tbody')?.textContent.includes('Avant restauration')`).then(
    () => verifier("copie de sécurité listée", true),
    (e) => verifier("copie de sécurité listée", false, e.message),
  );

  // Sauvegarde automatique à la demande
  await page.cliquer('[data-sauvegarde="maintenant"]');
  await page.attendre(`document.querySelector('app-sauvegarde app-liste tbody')?.textContent.includes('Automatique')`).then(
    () => verifier("sauvegarde automatique à la demande", true),
    (e) => verifier("sauvegarde automatique à la demande", false, e.message),
  );
  await capture("sauvegarde");

  // Destination hors site SFTP fictive : ajoutée sans test de connexion (aucun réseau), sa carte
  // dit que l'empreinte du serveur reste à confirmer, puis elle est retirée.
  await page.cliquer('[data-action="ajouter-destination"]');
  await page.attendre(`document.querySelector('[data-destination="dialogue"]')?.open`).then(
    () => verifier("dialogue « Ajouter un serveur »", true),
    (e) => verifier("dialogue « Ajouter un serveur »", false, e.message),
  );
  verifier(
    "sans phrase secrète, les sauvegardes ne partent pas vers un serveur",
    await page.js(`document.querySelector('[data-destination="sauvegardes"]').disabled`),
  );
  await page.saisir('[data-destination="nom"]', "Cabinet fictif");
  await page.saisir('[data-destination="hote"]', "sftp.exemple.invalid");
  await page.saisir('[data-destination="utilisateur"]', "atelier");
  await page.saisir('[data-destination="mot-de-passe"]', "secret-fictif");
  await page.cliquer('[data-action="enregistrer-destination"]');
  await page.attendre(`document.querySelector('[data-sauvegarde="destinations"]')?.textContent.includes('Cabinet fictif')`).then(
    () => verifier("destination SFTP enregistrée", true),
    (e) => verifier("destination SFTP enregistrée", false, e.message),
  );
  verifier("empreinte du serveur à confirmer", !!(await page.js(`document.querySelector('[data-destination="empreinte-a-confirmer"]')`)));
  await capture("destination-sftp");
  await page.cliquer('[data-action="supprimer-destination"]');
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await page.attendre(`!document.querySelector('[data-sauvegarde="destinations"]')?.textContent.includes('Cabinet fictif')`).then(
    () => verifier("destination retirée", true),
    (e) => verifier("destination retirée", false, e.message),
  );

  // Une modification : la fermeture doit déclencher une sauvegarde automatique
  await invoquer(page, "creer_client", { client: { type: "particulier", nom: "Avant fermeture" } });
  await pause(300);
  automatiquesAvantFermeture = automatiques(dossierDonnees).length;
}

export async function apresArret({ verifier, dossierDonnees }) {
  const apres = automatiques(dossierDonnees).length;
  // Au moins une : les scénarios suivants (changement de société, conformité) peuvent en ajouter.
  verifier("sauvegarde automatique à la fermeture", apres > automatiquesAvantFermeture, `${automatiquesAvantFermeture} → ${apres}`);
}
