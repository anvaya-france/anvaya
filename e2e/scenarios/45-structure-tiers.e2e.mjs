// Structure : catégories comptables, tarifs et commerciaux ; attribution à un client,
// suppression refusée tant qu'un tarif est utilisé, désactivation.
import { pause } from "../cdp.mjs";

async function menuLigne(page, texte, action) {
  await page.js(`[...document.querySelectorAll('app-liste tbody tr')]
    .find(tr => tr.textContent.includes(${JSON.stringify(texte)}))
    .querySelector('button[aria-label^="Actions pour"]').click()`);
  await page.attendre(`document.querySelector('[data-action="${action}"]')`);
  await page.cliquer(`[data-action="${action}"]`);
}

const contient = (page, texte) => page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes(${JSON.stringify(texte)})`);

export default async function (page, { verifier, capture }) {
  await page.aller("/structure/categories-comptables");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 3`).then(
    () => verifier("catégories initiales", true),
    (e) => verifier("catégories initiales", false, e.message),
  );
  const categories = await page.texte("app-liste tbody");
  verifier(
    "autoliquidation, UE, export",
    ["Sous-traitance BTP", "Union européenne", "Export hors UE", "262 I du CGI"].every((t) => categories.includes(t)),
    categories,
  );

  // Tarif et commercial
  await page.aller("/structure/tarifs");
  await page.cliquer('[data-tarif="nouveau"]');
  await page.saisir("#tarif-nom", "Professionnels");
  await page.cliquerTexte('[data-tarif="formulaire"] button', "Enregistrer");
  await contient(page, "Professionnels").then(() => verifier("tarif créé", true), (e) => verifier("tarif créé", false, e.message));

  await page.aller("/structure/commerciaux");
  await page.cliquer('[data-commercial="nouveau"]');
  await page.saisir("#commercial-prenom", "Julie");
  await page.saisir("#commercial-nom", "Morel");
  await page.saisir("#commercial-email", "julie@atelier-du-chene.fr");
  await page.cliquerTexte('[data-commercial="formulaire"] button', "Enregistrer");
  await contient(page, "Julie Morel").then(() => verifier("commercial créé", true), (e) => verifier("commercial créé", false, e.message));

  // Attribution au client « Club de voile du Lac »
  await page.aller("/clients");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 5`, { delai: 8000 });
  await menuLigne(page, "Club de voile du Lac", "modifier");
  await page.attendre(`document.querySelector('#raisonSociale')?.value === 'Club de voile du Lac' && document.querySelector('#tarifId')`);
  await page.choisir("#tarifId", "Professionnels");
  await page.choisir("#commercialId", "Julie Morel");
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`document.querySelector('[data-fiche="tarif"]')?.textContent.trim() === 'Professionnels'`).then(
    () => verifier("tarif affiché sur la fiche", true),
    (e) => verifier("tarif affiché sur la fiche", false, e.message),
  );
  verifier("commercial affiché sur la fiche", (await page.texte('[data-fiche="commercial"]')) === "Julie Morel");
  await capture("fiche-tarif");

  // Tarif utilisé : suppression refusée, désactivation possible
  await page.aller("/structure/tarifs");
  await contient(page, "Professionnels");
  await menuLigne(page, "Professionnels", "supprimer");
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(500);
  verifier("suppression d'un tarif utilisé refusée", (await page.texte("app-notifications")).includes("attribué à 1 client"));
  await menuLigne(page, "Professionnels", "modifier");
  await page.attendre(`document.querySelector('[data-tarif="formulaire"]')`);
  await page.cliquer('[data-tarif="formulaire"] input[type=checkbox]');
  await page.cliquerTexte('[data-tarif="formulaire"] button', "Enregistrer");
  await contient(page, "Inactif").then(() => verifier("tarif désactivé", true), (e) => verifier("tarif désactivé", false, e.message));
}
