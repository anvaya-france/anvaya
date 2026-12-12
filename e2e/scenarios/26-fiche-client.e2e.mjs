// Fiche client : code et compte auxiliaire, modification (adresse de chantier, contact),
// doublon de SIRET refusé, onglets, historique, client bloqué.
import { pause } from "../cdp.mjs";

async function enregistrer(page) {
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await pause(1200);
  return {
    chemin: await page.js("location.pathname"),
    erreurs: await page.textes(".champ-erreur, [role=alert]"),
  };
}

async function ouvrirFiche(page, nom) {
  await page.aller("/clients");
  await page.attendre(`[...document.querySelectorAll('app-liste tbody a[data-client-lien]')].some(a => a.textContent.trim() === ${JSON.stringify(nom)})`, { delai: 8000 });
  await page.js(`[...document.querySelectorAll('app-liste tbody a[data-client-lien]')].find(a => a.textContent.trim() === ${JSON.stringify(nom)}).click()`);
  await page.attendre(`document.querySelector('[data-fiche="nom"]')?.textContent.trim() === ${JSON.stringify(nom)}`);
}

export default async function (page, { verifier, capture }) {
  await ouvrirFiche(page, "Hôtel du Lac");
  const code = await page.texte('[data-fiche="code"]');
  verifier("code client attribué", /^CLI\d{5}$/.test(code), code);
  verifier("compte collectif et auxiliaire", (await page.texte('[data-fiche="compte"]')) === `411 · ${code}`);
  verifier("catégorie d'autoliquidation", (await page.texte('[data-fiche="conditions"]')).includes("Sous-traitance BTP"));
  await capture("fiche-client");

  // Modification : formulaire prérempli
  await page.cliquer('[data-fiche="modifier"]');
  await page.attendre(`document.querySelector('#raisonSociale')?.value === 'Hôtel du Lac'`);
  const prerempli = await page.js(`({
    contact: document.querySelector('#ct-nom-1')?.value,
    principal: document.querySelectorAll('input[name=contactPrincipal]')[1]?.checked,
    code: document.querySelector('[data-formulaire="code"]')?.textContent.trim(),
  })`);
  verifier("formulaire prérempli (contacts, code)", prerempli.contact === "Roux" && prerempli.principal && prerempli.code === code, JSON.stringify(prerempli));

  await page.cliquer('[data-adresses="ajouter"]');
  await pause(200);
  await page.saisir("#ad-libelle-0", "Chantier rénovation");
  await page.saisir("#ad-ligne1-0", "12 quai Baron de Blonay");
  await page.saisir("#ad-cp-0", "74500");
  await page.saisir("#ad-ville-0", "Évian-les-Bains");
  await page.cliquer('[data-contacts="ajouter"]');
  await pause(200);
  await page.saisir("#ct-prenom-2", "Sophie");
  await page.saisir("#ct-nom-2", "Petit");
  await page.saisir("#ct-email-2", "s.petit@hotel-du-lac.fr");

  // Le SIRET d'un autre client est refusé, l'erreur est placée sous le champ.
  await page.saisir("#tvaIntracom", "");
  await page.saisir("#siret", "44306184100047");
  let r = await enregistrer(page);
  verifier("SIRET d'un autre client refusé", r.erreurs.some((e) => e.includes("« Mairie de Saint-Genis-Laval »")), r.erreurs.join(" | "));
  await page.saisir("#siret", "73282932000074");
  await page.saisir("#tvaIntracom", "FR44732829320");
  r = await enregistrer(page);
  verifier("modification enregistrée", /^\/clients\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  await page.attendre(`document.querySelector('[data-fiche="code"]')?.textContent.trim() === ${JSON.stringify(code)}`).then(
    () => verifier("le code ne change pas", true),
    (e) => verifier("le code ne change pas", false, e.message),
  );

  await page.cliquer('[data-onglet-fiche="adresses"]');
  await pause(200);
  verifier("adresse de chantier", (await page.texte('[data-carte-adresse="livraison"]'))?.includes("Chantier rénovation"));
  verifier("facturation : adresse principale", !!(await page.js(`document.querySelector('[data-fiche="facturation-identique"]')`)));
  await page.cliquer('[data-onglet-fiche="contacts"]');
  await pause(200);
  verifier("3 contacts", (await page.js(`document.querySelectorAll('[data-carte-contact]').length`)) === 3);
  await page.cliquer('[data-onglet-fiche="historique"]');
  await page.attendre(`document.querySelector('[data-historique]')`);
  const historique = await page.texte("[data-historique]");
  verifier("historique : Adresses et Contacts modifiés", historique.includes("Modification : Adresses, Contacts") && historique.includes("Création"), historique);

  // Client bloqué : badge sur la fiche et dans la liste
  await ouvrirFiche(page, "Mairie de Saint-Genis-Laval");
  await page.cliquer('[data-fiche="modifier"]');
  await page.attendre(`document.querySelector('#raisonSociale')?.value === 'Mairie de Saint-Genis-Laval'`);
  await page.cliquer("#bloque");
  await pause(150);
  await page.saisir("#motifBlocage", "Litige en cours");
  r = await enregistrer(page);
  verifier("client bloqué enregistré", /^\/clients\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  await page.attendre(`document.querySelector('[data-fiche="bloque"]')`).then(
    () => verifier("badge « Bloqué » sur la fiche", true),
    (e) => verifier("badge « Bloqué » sur la fiche", false, e.message),
  );
  verifier("motif affiché", (await page.texte('[data-fiche="bandeau-bloque"]')).includes("Litige en cours"));
  await page.aller("/clients");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 5`, { delai: 8000 });
  const ligne = await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find(tr => tr.textContent.includes('Mairie'))?.querySelector('[data-badge="bloque"]')?.textContent.trim()`);
  verifier("badge « Bloqué » dans la liste", ligne === "Bloqué", ligne);
}
