// Menu organisé comme OpenConcerto : seuls les écrans construits sont visibles,
// chaque entrée ouvre sa page, l'état des groupes est mémorisé ; garde de saisie non enregistrée.
import { pause } from "../cdp.mjs";

const PAGES = {
  "customer.quote.create": ["/devis/nouveau", "Nouveau devis"],
  "customer.order.create": ["/commandes/nouveau", "Nouvelle commande"],
  "customer.delivery.create": ["/bons-livraison/nouveau", "Nouveau bon de livraison"],
  "customer.order.list": ["/commandes", "Commandes"],
  "customer.delivery.list": ["/bons-livraison", "Bons de livraison"],
  "customer.order.waiting": ["/elements-a-livrer", "Éléments en attente de livraison"],
  "customer.invoice.create": ["/factures/nouveau", "Nouvelle facture"],
  "customer.credit.create": ["/avoirs/nouveau", "Nouvel avoir"],
  "customer.invoice.list": ["/factures", "Factures"],
  "customer.invoice.future.list": ["/factures-previsionnelles", "Factures prévisionnelles"],
  "customer.order.invoice.list": ["/echeancier-commandes", "Échéancier de facturation"],
  "customer.credit.list": ["/avoirs", "Avoirs"],
  "customer.list": ["/clients", "Clients"],
  "contact.list": ["/contacts", "Contacts"],
  "customer.quote.list": ["/devis", "Devis"],
  "supplier.list": ["/fournisseurs", "Fournisseurs"],
  "supplier.contact.list": ["/contacts-fournisseurs", "Contacts fournisseurs"],
  "accounting.category.list": ["/structure/categories-comptables", "Catégories comptables"],
  "email.template.list": ["/structure/modeles-email", "Modèles d'email"],
  "product.ecotax": ["/structure/eco-contributions", "Barème éco-contribution"],
  "salesman.list": ["/structure/commerciaux", "Commerciaux"],
  "price.list": ["/structure/tarifs", "Tarifs"],
  "price.rule.list": ["/structure/regles-prix", "Règles de prix et de devis"],
  "product.list": ["/bibliotheque", "Bibliothèque"],
  "product.price.list": ["/tarifs-promotions", "Tarifs et promotions"],
  "product.catalog.list": ["/catalogues-fournisseurs", "Catalogues fournisseurs"],
  "product.configurator.list": ["/configurateur", "Produits configurables"],
  "product.family.list": ["/structure/familles-articles", "Familles d'articles"],
  "product.property.list": ["/structure/proprietes", "Propriétés des articles"],
  "product.configurator.question.list": ["/structure/questions", "Questions du configurateur"],
  "product.configurator.variable.list": ["/structure/variables", "Variables du configurateur"],
  "product.unit.list": ["/structure/unites", "Unités de vente"],
  "accounting.chart": ["/structure/plan-comptable", "Plan comptable"],
  "accounting.journal": ["/structure/journaux", "Journaux comptables"],
  "divison.bank.list": ["/structure/banques", "Banques"],
  "dev.grille": ["/dev/grille", "Grille de lignes"],
  backup: ["/sauvegarde", "Sauvegarde"],
  preferences: ["/parametres/societe", "Préférences"],
  formulas: ["/aide/formules", "Formules de calcul"],
  support: ["/aide/support", "Support"],
  information: ["/a-propos", "Informations"],
};

const estOuvert = (page, groupe) =>
  page.js(`document.querySelector('[data-groupe="${groupe}"]').getAttribute('aria-expanded') === 'true'`);

async function ouvrirGroupe(page, groupe) {
  if (!(await estOuvert(page, groupe))) {
    await page.cliquer(`[data-groupe="${groupe}"]`);
    await pause(150);
  }
}

export default async function (page, { verifier, capture }) {
  const groupes = await page.textes("[data-groupe]");
  verifier("groupes visibles", JSON.stringify(groupes) === JSON.stringify(["Saisie", "Gestion", "Structure", "En test", "Fichier", "Aide"]), groupes.join(", "));

  const tousLesGroupes = ["menu.create", "menu.list", "menu.organization", "menu.test", "menu.file", "menu.help"];
  for (const g of tousLesGroupes) await ouvrirGroupe(page, g);
  const elements = await page.js(`[...document.querySelectorAll('a[data-menu]')].map(a => a.dataset.menu).filter(m => m !== 'tableau')`);
  verifier("seuls les écrans construits", JSON.stringify([...elements].sort()) === JSON.stringify(Object.keys(PAGES).sort()), elements.join(", "));
  const sections = await page.textes("#menu-menu\\.list > p");
  verifier("sections d'OpenConcerto", JSON.stringify(sections) === JSON.stringify(["Clients", "Fournisseurs", "Articles"]), sections.join(", "));
  await capture("menu");

  for (const [id, [chemin, titre]] of Object.entries(PAGES)) {
    // Un groupe peut se refermer quand l'état mémorisé du menu arrive : il est rouvert.
    if (!(await page.js(`!!document.querySelector('a[data-menu="${id}"]')`))) for (const g of tousLesGroupes) await ouvrirGroupe(page, g);
    await page.cliquer(`a[data-menu="${id}"]`);
    await page.attendre(`location.pathname === ${JSON.stringify(chemin)} && document.querySelector('app-page-header h1')?.textContent.trim() === ${JSON.stringify(titre)}`, {
      message: `${id} → ${chemin}`,
    }).then(
      () => verifier(`« ${titre} » s'ouvre`, true),
      (e) => verifier(`« ${titre} » s'ouvre`, false, e.message),
    );
  }

  const aPropos = await page.texte("app-a-propos");
  verifier("Informations : GPL v3 et crédit OpenConcerto", aPropos.includes("GPL-3.0-only") && aPropos.includes("OpenConcerto"));

  // État des groupes mémorisé (la page affichée n'est pas dans « Gestion »)
  if (await estOuvert(page, "menu.list")) await page.cliquer('[data-groupe="menu.list"]');
  await pause(300);
  await page.aller("/a-propos");
  verifier("groupe fermé conservé après rechargement", !(await estOuvert(page, "menu.list")));
  await page.cliquer('[data-groupe="menu.list"]');
  await pause(300);
  await page.aller("/a-propos");
  verifier("groupe ouvert conservé après rechargement", await estOuvert(page, "menu.list"));
  verifier("le groupe de la page affichée s'ouvre seul", await estOuvert(page, "menu.help"));

  // Saisie non enregistrée : confirmation avant de quitter
  await page.aller("/clients/nouveau");
  await page.saisir("#nom", "Saisie en cours");
  await page.cliquer('a[data-menu="customer.list"]');
  await page.attendre(`document.querySelector('dialog[open]')`);
  verifier("confirmation avant de quitter", (await page.texte("dialog[open]")).includes("Quitter sans enregistrer"));
  await page.cliquer('dialog[open] [data-confirmation="annuler"]');
  await pause(300);
  verifier("« Continuer la saisie » reste sur le formulaire", (await page.js("location.pathname")) === "/clients/nouveau");
  // Le premier dialogue doit être refermé avant de cliquer de nouveau.
  await page.attendre(`!document.querySelector('dialog[open]')`);
  await page.cliquer('a[data-menu="customer.list"]');
  await page.attendre(`document.querySelector('dialog[open]')`, { delai: 8000 });
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await page.attendre(`location.pathname === '/clients'`).then(
    () => verifier("« Quitter sans enregistrer » quitte la page", true),
    (e) => verifier("« Quitter sans enregistrer » quitte la page", false, e.message),
  );
}
