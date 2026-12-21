// Plusieurs sociétés, étapes 14A et 14B (docs/societes.md) : une base par société.
// - « Nouvelle société… » avec le catalogue et les réglages de la première, ouverte aussitôt ;
//   l'assistant demande son identité ;
// - le catalogue et les réglages sont repris ; ses clients, ses numéros sont à elle ; la barre du
//   haut montre son nom ;
// - le menu de la barre du haut ramène à la première, intacte ;
// - « Retirer… » met son dossier de côté sans rien supprimer.
// Joué après 90-sauvegarde : la première société a changé, sa sauvegarde de fermeture est faite au
// changement de société ; au retour rien ne change, la fermeture n'en fait donc pas d'autre.
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

import { pause } from "../cdp.mjs";

const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);

/** Attend le rechargement de l'application sur une autre société (`id`, ou toute autre que `pas`). */
async function attendreSociete(page, { id, pas }) {
  await pause(1500);
  for (let i = 0; i < 40; i++) {
    const s = await invoquer(page, "societe_ouverte").then((r) => r.ok, () => null);
    if (s && (id ? s.id === id : s.id !== pas)) {
      await page.attendre(`document.readyState === 'complete' && document.querySelector('app-shell main, app-assistant')`, { delai: 15000 });
      await pause(400);
      return s;
    }
    await pause(500);
  }
  throw new Error(`La société ${id ?? `autre que ${pas}`} ne s'est pas ouverte.`);
}

export default async function (page, { verifier, capture, dossierDonnees }) {
  const premiere = (await invoquer(page, "societe_ouverte")).ok;
  verifier("une seule société au départ (la principale)", premiere?.id === "principale" && premiere?.nombre === 1, JSON.stringify(premiere));
  // Joué seul, la première société a au moins un client.
  if (!((await invoquer(page, "lister_clients", { inclureArchives: true })).ok ?? []).length) {
    await invoquer(page, "creer_client", { client: { type: "particulier", nom: "Client de la première" } });
  }
  const clientsAvant = ((await invoquer(page, "lister_clients", { inclureArchives: true })).ok ?? []).length;
  const nomPremiere = premiere?.nom ?? "";
  /** Ce que la copie doit reprendre : le nombre d'articles, de catalogues fournisseurs, de taux de TVA, de modèles d'email. */
  const reglages = async () =>
    Promise.all(
      [["lister_articles", { inclureArchives: true }], ["lister_catalogues_fournisseurs"], ["lister_taux_tva"], ["lister_modeles_email"]].map(
        async ([commande, args]) => ((await invoquer(page, commande, args)).ok ?? []).length,
      ),
    );
  const reglagesAvant = await reglages();

  // --- Nouvelle société, ouverte aussitôt -------------------------------------------------------
  await page.aller("/societes");
  await page.attendre(`document.querySelectorAll('[data-societe-ligne]').length === 1`, { delai: 8000 }).then(
    () => verifier("Paramètres › Sociétés : la société ouverte", true),
    (e) => verifier("Paramètres › Sociétés : la société ouverte", false, e.message),
  );
  await capture("societes");
  await page.cliquer('[data-societes="creer"]');
  await page.attendre(`document.querySelector('[data-societes="dialogue"]')?.open`);
  await page.cliquer('[data-societes="valider"]');
  await page.attendre(`document.querySelector('[data-societes="dialogue"] [role="alert"]')?.textContent.includes('nom')`).then(
    () => verifier("un nom est demandé", true),
    (e) => verifier("un nom est demandé", false, e.message),
  );
  await page.saisir("#nouvelle-societe-nom", "Société Deux");
  // Horodatage chez un tiers : coché par défaut, caché pour une société d'essai (conformité, F7).
  await page.attendre(`document.querySelector('[data-societes="dialogue"] [data-societes="horodatage"]')?.checked === true`).then(
    () => verifier("« Horodater le journal chez un tiers » est coché par défaut", true),
    (e) => verifier("« Horodater le journal chez un tiers » est coché par défaut", false, e.message),
  );
  await page.cliquer('[data-societes="essai"]');
  await page.attendre(`!document.querySelector('[data-societes="dialogue"] [data-societes="horodatage"]')`).then(
    () => verifier("la case d'horodatage disparaît pour une société d'essai", true),
    (e) => verifier("la case d'horodatage disparaît pour une société d'essai", false, e.message),
  );
  await page.cliquer('[data-societes="essai"]');
  await page.cliquer('[data-depart-societe="catalogue"]');
  await capture("nouvelle-societe");
  await page.cliquer('[data-societes="valider"]');
  const deux = await attendreSociete(page, { pas: "principale" }).catch(() => null);
  verifier("la nouvelle société est ouverte", deux?.nom === "Société Deux" && deux?.nombre === 2, JSON.stringify(deux));
  await page.attendre(`location.pathname === '/assistant'`, { delai: 10000 }).then(
    () => verifier("l'assistant de démarrage demande son identité", true),
    (e) => verifier("l'assistant de démarrage demande son identité", false, e.message),
  );
  await page.attendre(`document.querySelector('app-notifications')?.textContent.includes('réglages repris')`, { delai: 8000 }).then(
    () => verifier("« … est ouverte. N articles … et les réglages repris. »", true),
    async (e) => verifier("« … est ouverte. N articles … et les réglages repris. »", false, (await page.texte("app-notifications")) ?? e.message),
  );
  const reglagesApres = await reglages();
  verifier(
    "catalogue, catalogues fournisseurs, TVA et modèles d'email repris",
    JSON.stringify(reglagesApres) === JSON.stringify(reglagesAvant) && reglagesAvant[0] > 0,
    `${reglagesAvant} → ${reglagesApres}`,
  );
  verifier("l'assistant ne propose pas de catalogue de départ d'office", (await invoquer(page, "etat_configuration")).ok?.catalogueVide === false);
  const fiche = (await invoquer(page, "lire_societe")).ok;
  verifier("le nom saisi pré-rempli dans sa fiche", fiche?.raisonSociale === "Société Deux", fiche?.raisonSociale);
  verifier("aucun client", ((await invoquer(page, "lister_clients", { inclureArchives: true })).ok ?? []).length === 0);
  const facture = ((await invoquer(page, "lister_sequences")).ok ?? []).find((s) => s.cle === "facture");
  verifier("la numérotation des factures repart de 1", facture?.prochain === 1, JSON.stringify(facture));
  const registre = JSON.parse(readFileSync(join(dossierDonnees, "societes.json"), "utf8"));
  verifier("registre : deux sociétés, la dernière ouverte", registre.societes.length === 2 && registre.derniere === deux?.id, JSON.stringify(registre));
  verifier("sa base dans son dossier", existsSync(join(dossierDonnees, "Societes", deux?.id ?? "-", "anvaya.db")));

  // L'assistant passé : la barre du haut montre la société.
  await page.cliquer('[data-assistant="passer"]');
  await page.attendre(`document.querySelector('[data-societes="nom"]')?.textContent.trim() === 'Société Deux'`, { delai: 10000 }).then(
    () => verifier("la barre du haut montre la nouvelle société", true),
    async (e) => verifier("la barre du haut montre la nouvelle société", false, (await page.texte('[data-societes="nom"]')) ?? e.message),
  );

  // Société sans données : « Mon Tableau » ne montre aucun devis (ni les devis d'exemple d'autrefois).
  await page.aller("/tableau");
  await page.attendre(`document.querySelector('[data-tableau="vide"]') && document.querySelector('[data-tableau="activite-vide"]')`, { delai: 8000 }).then(
    () => verifier("Mon Tableau d'une société vide : aucun devis, aucune activité", true),
    async (e) => verifier("Mon Tableau d'une société vide : aucun devis, aucune activité", false, (await page.texte("app-tableau")) ?? e.message),
  );
  const tableauVide = (await page.texte("app-tableau")) ?? "";
  verifier("aucun devis d'exemple sur le tableau", !/Antoine Mercier|Boulangerie Lefèvre|Hôtel du Lac|SCI Les Tilleuls/.test(tableauVide));
  // Espaces insécables du format monétaire ramenées à des espaces simples.
  const indicateurs = await page.js(`[...document.querySelectorAll('[data-kpi-valeur]')].map((e) => e.textContent.replace(/\\s+/g, ' ').trim()).join('|')`);
  verifier("indicateurs à zéro", indicateurs === "0 €|0|—|0", indicateurs);
  await capture("tableau-vide");

  // --- Retour à la première par le menu de la barre du haut --------------------------------------
  await page.cliquer('[data-societes="menu"]');
  await page.attendre(`document.querySelector('#menu-societes [data-societe="principale"]')`).then(
    () => verifier("le menu propose l'autre société", true),
    (e) => verifier("le menu propose l'autre société", false, e.message),
  );
  await capture("menu-societes");
  await page.cliquer('#menu-societes [data-societe="principale"]');
  await attendreSociete(page, { id: "principale" }).then(
    () => verifier("retour à la première société", true),
    (e) => verifier("retour à la première société", false, e.message),
  );
  const clientsApres = ((await invoquer(page, "lister_clients", { inclureArchives: true })).ok ?? []).length;
  verifier("ses données intactes", clientsApres === clientsAvant && clientsAvant > 0, `${clientsAvant} → ${clientsApres}`);
  await page.attendre(`document.querySelector('app-notifications')?.textContent.includes('est ouverte')`, { delai: 8000 }).then(
    () => verifier("« … est ouverte » après le rechargement", true),
    (e) => verifier("« … est ouverte » après le rechargement", false, e.message),
  );
  const nomBarre = (await page.texte('[data-societes="nom"]'))?.trim();
  verifier("la barre du haut montre la première société", !!nomBarre && nomBarre === nomPremiere, `${nomBarre} (${nomPremiere})`);

  // --- Retirer la deuxième ------------------------------------------------------------------------
  await page.aller("/societes");
  await page.attendre(`document.querySelectorAll('[data-societe-ligne]').length === 2`, { delai: 8000 });
  await page.cliquer(`[data-retirer="${deux?.id}"]`);
  await page.attendre(`document.querySelector('dialog[open]')?.textContent.includes('rien n')`);
  await page.cliquer('[data-confirmation="confirmer"]');
  await page.attendre(`document.querySelectorAll('[data-societe-ligne]').length === 1`, { delai: 8000 }).then(
    () => verifier("la société retirée quitte la liste", true),
    (e) => verifier("la société retirée quitte la liste", false, e.message),
  );
  const retirees = join(dossierDonnees, "Societes", "Retirees");
  const misDeCote = existsSync(retirees) ? readdirSync(retirees).filter((d) => d.startsWith(`${deux?.id}-`)) : [];
  verifier(
    "son dossier mis de côté, rien de supprimé",
    misDeCote.length === 1 && existsSync(join(retirees, misDeCote[0], "anvaya.db")) && !existsSync(join(dossierDonnees, "Societes", deux?.id ?? "-")),
    misDeCote.join(", "),
  );
  await capture("societe-retiree");
  // Rien n'a changé dans la première depuis le retour : pas de sauvegarde de plus à la fermeture
  // (vérifié par 90-sauvegarde après l'arrêt).
}
