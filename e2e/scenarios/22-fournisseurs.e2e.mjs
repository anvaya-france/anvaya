// Fournisseurs : création (adresse d'enlèvement, contact), compte de charge contrôlé,
// SIRET partagé avec un client, fiche avec onglets, modification tracée, archivage ; un
// fournisseur allemand (numéro du registre à la place du SIRET), sans l'enregistrer.
import { pause } from "../cdp.mjs";

async function enregistrer(page) {
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await pause(1200);
  return {
    chemin: await page.js("location.pathname"),
    erreurs: await page.textes(".champ-erreur, [role=alert]"),
  };
}

export default async function (page, { verifier, capture }) {
  await page.aller("/fournisseurs/nouveau");
  await page.attendre(`document.querySelector('#raisonSociale')`);
  await page.saisir("#raisonSociale", "Scierie du Jura");
  // Même SIRET que le client « Hôtel du Lac » : permis entre un client et un fournisseur.
  await page.saisir("#siret", "732 829 320 00074");
  await page.saisir("#codePostal", "39400");
  await page.saisir("#ville", "Morez");
  await page.cliquer('[data-adresses="ajouter"]');
  await pause(200);
  verifier("nouvelle adresse : enlèvement proposé", (await page.js(`document.querySelector('#ad-type-0').value`)) === "enlevement");
  await page.saisir("#ad-libelle-0", "Dépôt");
  await page.saisir("#ad-ville-0", "Champagnole");
  await page.saisir("#ct-nom-0", "Girard");
  await page.saisir("#ct-fonction-0", "Commercial");

  // Un compte de tiers (411) n'est pas un compte de charge.
  await page.saisir('[data-compte="compte-charge"]', "411");
  let r = await enregistrer(page);
  verifier("compte de charge 411 refusé", r.chemin === "/fournisseurs/nouveau" && r.erreurs.some((e) => e.includes("classe 6")), r.erreurs.join(" | "));
  await page.saisir('[data-compte="compte-charge"]', "601");
  r = await enregistrer(page);
  verifier("fournisseur créé (SIRET d'un client accepté)", r.chemin === "/fournisseurs", r.erreurs.join(" | "));
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('FRS00001')`).then(
    () => verifier("code FRS00001 dans la liste", true),
    (e) => verifier("code FRS00001 dans la liste", false, e.message),
  );

  // Fiche
  await page.cliquerTexte("app-liste tbody a", "Scierie du Jura");
  await page.attendre(`document.querySelector('[data-fiche="code"]')?.textContent.trim() === 'FRS00001'`);
  verifier("compte auxiliaire 401 · FRS00001", (await page.texte('[data-fiche="compte"]')) === "401 · FRS00001");
  await page.cliquer('[data-onglet-fiche="adresses"]');
  await pause(200);
  verifier("adresse d'enlèvement affichée", (await page.texte('[data-carte-adresse="enlevement"]'))?.includes("Champagnole"));
  verifier("onglet gardé dans l'adresse", (await page.js("location.search")) === "?onglet=adresses");
  await capture("fiche-fournisseur");

  // Modification
  await page.cliquer('[data-fiche="modifier"]');
  await page.attendre(`document.querySelector('#raisonSociale')?.value === 'Scierie du Jura' && document.querySelector('#ad-ville-0')?.value === 'Champagnole'`);
  await page.saisir("#notreNumeroClient", "C-4521");
  r = await enregistrer(page);
  verifier("modification enregistrée", /^\/fournisseurs\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  await page.attendre(`document.querySelector('[data-fiche="notre-numero"]')?.textContent.trim() === 'C-4521'`).then(
    () => verifier("notre n° client affiché", true),
    (e) => verifier("notre n° client affiché", false, e.message),
  );
  await page.cliquer('[data-onglet-fiche="historique"]');
  await page.attendre(`document.querySelector('[data-historique]')`);
  verifier("historique : modification détaillée", (await page.texte("[data-historique]")).includes("Modification : Notre n° client"));

  // Archivage puis restauration depuis la fiche
  await page.cliquer('[data-fiche="archiver"]');
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await page.attendre(`document.querySelector('[data-fiche="archive"]')`).then(
    () => verifier("fournisseur archivé", true),
    (e) => verifier("fournisseur archivé", false, e.message),
  );
  await page.cliquer('[data-fiche="restaurer"]');
  await page.attendre(`!document.querySelector('[data-fiche="archive"]')`).then(
    () => verifier("fournisseur restauré", true),
    (e) => verifier("fournisseur restauré", false, e.message),
  );

  // Fournisseur allemand : pays tapé en entier, Handelsregisternummer à la place du SIRET.
  await page.aller("/fournisseurs/nouveau");
  await page.attendre(`document.querySelector('#raisonSociale')`);
  await page.saisir("#pays", "Allemagne");
  await pause(200);
  const allemand = await page.js(`(() => {
    const id = document.querySelector('#identifiantEntreprise');
    return {
      pays: document.querySelector('#pays').value,
      siret: !!document.querySelector('#siret'),
      aide: id?.closest('app-champ')?.querySelector('.champ-aide')?.textContent.trim() ?? null,
      forme: document.querySelector('#formeJuridique')?.tagName,
      adresse: document.querySelector('[data-pays-adresse]')?.textContent.trim(),
    };
  })()`);
  verifier(
    "Allemagne : numéro du registre à la place du SIRET",
    allemand.pays === "Allemagne" && !allemand.siret && allemand.aide?.includes("Handelsregisternummer") && allemand.forme === "INPUT" && allemand.adresse === "Allemagne",
    JSON.stringify(allemand),
  );
  await capture("fournisseur-allemand");
}
