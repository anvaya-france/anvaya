// Listes des contacts clients et fournisseurs : société affichée, recherche, ouverture de la fiche.
import { pause } from "../cdp.mjs";

const lignes = (page) => page.js(`document.querySelectorAll('app-liste tbody tr').length`);

export default async function (page, { verifier, capture }) {
  await page.aller("/contacts");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 5`, { delai: 8000 }).then(
    () => verifier("5 contacts clients", true),
    async (e) => verifier("5 contacts clients", false, `${await lignes(page)} lignes`),
  );
  await page.saisir('[data-liste="recherche"]', "roux");
  await pause(250);
  verifier("recherche", (await lignes(page)) === 1 && (await page.texte("app-liste tbody")).includes("Hôtel du Lac"));
  await capture("contacts");

  await page.js(`document.querySelector('app-liste tbody tr').dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))`);
  await page.attendre(`location.search === '?onglet=contacts' && document.querySelectorAll('[data-carte-contact]').length === 3`).then(
    () => verifier("fiche ouverte sur l'onglet Contacts", true),
    (e) => verifier("fiche ouverte sur l'onglet Contacts", false, e.message),
  );
  verifier("onglet Contacts sélectionné", (await page.js(`document.querySelector('[data-onglet-fiche="contacts"]').getAttribute('aria-selected')`)) === "true");

  await page.aller("/contacts-fournisseurs");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 1`).then(
    () => verifier("contact fournisseur listé", true),
    (e) => verifier("contact fournisseur listé", false, e.message),
  );
  const texte = await page.texte("app-liste tbody");
  verifier("contact et fournisseur", texte.includes("Girard") && texte.includes("Scierie du Jura"), texte);
}
