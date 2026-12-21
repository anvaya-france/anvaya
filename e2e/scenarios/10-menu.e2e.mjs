// Menu par domaine (docs/menu.md) : seuls les écrans construits sont visibles, chaque entrée
// ouvre sa page, « + Nouveau » crée depuis n'importe où, l'état des groupes est mémorisé ;
// garde de saisie non enregistrée.
import { pause } from "../cdp.mjs";

const PAGES = {
  "ventes.devis": ["/devis", "Devis"],
  "ventes.commandes": ["/commandes", "Commandes"],
  "ventes.bons-livraison": ["/bons-livraison", "Bons de livraison"],
  "ventes.factures": ["/factures", "Factures"],
  "ventes.avoirs": ["/avoirs", "Avoirs"],
  "ventes.a-livrer": ["/elements-a-livrer", "Éléments en attente de livraison"],
  "ventes.echeancier": ["/echeancier-commandes", "Échéancier de facturation"],
  "ventes.previsionnelles": ["/factures-previsionnelles", "Factures prévisionnelles"],
  "ventes.a-transmettre": ["/factures-a-transmettre", "Factures à transmettre"],
  "comptabilite.e-reporting": ["/e-reporting", "E-reporting"],
  "comptabilite.ecritures": ["/ecritures", "Écritures comptables"],
  "comptabilite.ecriture": ["/ecritures/nouvelle", "Nouvelle écriture comptable"],
  "comptabilite.saisie-kilometre": ["/ecritures/saisie", "Saisie au kilomètre"],
  "comptabilite.lettrage": ["/lettrage", "Lettrage"],
  "comptabilite.echanges": ["/exports-comptables", "Exports et imports comptables"],
  "tresorerie.rapprochement": ["/rapprochement", "Rapprochement bancaire"],
  "comptabilite.validation": ["/validation-ecritures", "Validation des écritures"],
  "comptabilite.consultation": ["/consultation-compte", "Consultation de compte"],
  "comptabilite.grand-livre": ["/grand-livre", "Grand livre"],
  "comptabilite.balance": ["/balance", "Balance générale"],
  "comptabilite.journaux-etat": ["/journaux-comptables", "Journaux"],
  "clients.liste": ["/clients", "Clients"],
  "clients.contacts": ["/contacts", "Contacts"],
  "tresorerie.non-payees": ["/factures-non-payees", "Factures non payées"],
  "tresorerie.encaissements": ["/encaissements", "Encaissements"],
  "tresorerie.relances-a-faire": ["/relances/a-faire", "Relances à faire"],
  "tresorerie.relances": ["/relances", "Relances"],
  "tresorerie.debiteurs": ["/debiteurs", "Débiteurs"],
  "tresorerie.releve": ["/releve-client", "Relevé de compte client"],
  "tresorerie.cheques": ["/cheques", "Chèques des clients"],
  "tresorerie.remises": ["/remises-cheques", "Remises de chèques"],
  "tresorerie.remboursements": ["/remboursements", "Remboursements"],
  "tresorerie.banques": ["/structure/banques", "Banques"],
  "tresorerie.fournisseurs-a-payer": ["/factures-fournisseurs-a-payer", "Factures fournisseurs à payer"],
  "tresorerie.paiements-fournisseurs": ["/paiements-fournisseurs", "Paiements fournisseurs"],
  "tresorerie.virements": ["/virements-sepa", "Virements SEPA"],
  "achats.fournisseurs": ["/fournisseurs", "Fournisseurs"],
  "achats.contacts": ["/contacts-fournisseurs", "Contacts fournisseurs"],
  "achats.demandes-prix": ["/demandes-prix", "Demandes de prix"],
  "achats.commandes": ["/commandes-fournisseurs", "Commandes fournisseurs"],
  "achats.receptions": ["/receptions", "Réceptions"],
  "achats.factures": ["/factures-fournisseurs", "Factures fournisseurs"],
  "achats.avoirs": ["/avoirs-fournisseurs", "Avoirs fournisseurs"],
  "achats.factures-recues": ["/factures-recues", "Factures reçues"],
  "achats.a-recevoir": ["/elements-a-recevoir", "Éléments à recevoir"],
  "bibliotheque.articles": ["/bibliotheque", "Bibliothèque"],
  "bibliotheque.tarifs-promotions": ["/tarifs-promotions", "Tarifs et promotions"],
  "bibliotheque.operations-prix": ["/operations-prix", "Opérations sur les prix"],
  "bibliotheque.catalogues-fournisseurs": ["/catalogues-fournisseurs", "Catalogues fournisseurs"],
  "bibliotheque.configurables": ["/configurateur", "Produits configurables"],
  "bibliotheque.questions": ["/structure/questions", "Questions du configurateur"],
  "bibliotheque.variables": ["/structure/variables", "Variables du configurateur"],
  "bibliotheque.familles": ["/structure/familles-articles", "Familles d'articles"],
  "bibliotheque.proprietes": ["/structure/proprietes", "Propriétés des articles"],
  "bibliotheque.unites": ["/structure/unites", "Unités de vente"],
  "bibliotheque.listes-tarifs": ["/structure/tarifs", "Tarifs"],
  "bibliotheque.regles-prix": ["/structure/regles-prix", "Règles de prix et de devis"],
  "bibliotheque.eco-contribution": ["/structure/eco-contributions", "Barème éco-contribution"],
  "comptabilite.balance-agee": ["/balance-agee", "Balance âgée"],
  "comptabilite.plan-comptable": ["/structure/plan-comptable", "Plan comptable"],
  "comptabilite.journaux": ["/structure/journaux", "Journaux comptables"],
  "comptabilite.categories": ["/structure/categories-comptables", "Catégories comptables"],
  "test.grille": ["/dev/grille", "Grille de lignes"],
  "parametres.preferences": ["/parametres/societe", "Préférences"],
  "parametres.modeles-impression": ["/structure/modeles-impression", "Modèles d'impression"],
  "parametres.modeles-email": ["/structure/modeles-email", "Modèles d'email"],
  "parametres.commerciaux": ["/structure/commerciaux", "Commerciaux"],
  "parametres.sauvegarde": ["/sauvegarde", "Sauvegarde"],
  "parametres.societes": ["/societes", "Sociétés"],
  "aide.formules": ["/aide/formules", "Formules de calcul"],
  "aide.support": ["/aide/support", "Support"],
  "aide.a-propos": ["/a-propos", "Informations"],
  "aide.conformite": ["/conformite", "Conformité"],
};

/** Ce que propose « + Nouveau », dans l'ordre. */
const CREATIONS = [
  "nouveau.devis",
  "nouveau.commande",
  "nouveau.bon-livraison",
  "nouveau.facture",
  "nouveau.avoir",
  "nouveau.reglement",
  "nouveau.remise-cheques",
  "nouveau.ecriture",
  "nouveau.client",
  "nouveau.fournisseur",
  "nouveau.article",
  "nouveau.commande-fournisseur",
  "nouveau.facture-fournisseur",
];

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
  verifier(
    "groupes par domaine",
    JSON.stringify(groupes) === JSON.stringify(["Ventes", "Clients", "Trésorerie", "Achats", "Bibliothèque", "Comptabilité", "En test", "Paramètres", "Aide"]),
    groupes.join(", "),
  );

  const tousLesGroupes = ["ventes", "clients", "tresorerie", "achats", "bibliotheque", "comptabilite", "test", "parametres", "aide"];
  for (const g of tousLesGroupes) await ouvrirGroupe(page, g);
  const elements = await page.js(`[...document.querySelectorAll('aside a[data-menu]')].map(a => a.dataset.menu).filter(m => m !== 'tableau')`);
  verifier("seuls les écrans construits", JSON.stringify([...elements].sort()) === JSON.stringify(Object.keys(PAGES).sort()), elements.join(", "));
  const sections = await page.textes("#menu-tresorerie > p");
  verifier("sections de la trésorerie", JSON.stringify(sections) === JSON.stringify(["Clients", "Banque", "Fournisseurs"]), sections.join(", "));
  await capture("menu");

  // « + Nouveau » : ce qui se crée, depuis n'importe quel écran.
  await page.cliquer('[data-menu="nouveau"]');
  await page.attendre(`document.querySelector('#menu-nouveau')`).then(
    () => verifier("« + Nouveau » s'ouvre", true),
    (e) => verifier("« + Nouveau » s'ouvre", false, e.message),
  );
  const creations = await page.js(`[...document.querySelectorAll('#menu-nouveau a[data-menu]')].map(a => a.dataset.menu)`);
  verifier("« + Nouveau » : devis, commande, BL, facture, avoir, règlement, remise, écriture, client, fournisseur, article, commande fournisseur, facture fournisseur", JSON.stringify(creations) === JSON.stringify(CREATIONS), creations.join(", "));
  await page.attendre(`document.activeElement?.dataset.menu === 'nouveau.devis'`).then(
    () => verifier("premier choix prêt au clavier", true),
    (e) => verifier("premier choix prêt au clavier", false, e.message),
  );
  await capture("nouveau");
  await page.js(`document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))`);
  await pause(200);
  verifier("Échap referme « + Nouveau »", !(await page.js(`!!document.querySelector('#menu-nouveau')`)));
  await page.cliquer('[data-menu="nouveau"]');
  await page.attendre(`document.querySelector('#menu-nouveau')`);
  await page.js(`document.querySelector('main').click()`);
  await pause(200);
  verifier("un clic ailleurs referme « + Nouveau »", !(await page.js(`!!document.querySelector('#menu-nouveau')`)));
  await page.cliquer('[data-menu="nouveau"]');
  await page.attendre(`document.querySelector('a[data-menu="nouveau.client"]')`);
  await page.cliquer('a[data-menu="nouveau.client"]');
  await page.attendre(`location.pathname === '/clients/nouveau' && !document.querySelector('#menu-nouveau')`).then(
    () => verifier("« + Nouveau › Client » ouvre le formulaire et se referme", true),
    (e) => verifier("« + Nouveau › Client » ouvre le formulaire et se referme", false, e.message),
  );
  verifier("la page ouverte est repérée dans son groupe", await page.js(`document.querySelector('a[data-menu="clients.liste"]')?.getAttribute('aria-current') === 'page'`));

  for (const [id, [chemin, titre]] of Object.entries(PAGES)) {
    // Un groupe peut se refermer quand l'état mémorisé du menu arrive : il est rouvert.
    if (!(await page.js(`!!document.querySelector('a[data-menu="${id}"]')`))) for (const g of tousLesGroupes) await ouvrirGroupe(page, g);
    await page.cliquer(`a[data-menu="${id}"]`);
    // Le titre est celui de l'en-tête de page ; un écran plein (Modèles d'impression) a son propre h1.
    await page.attendre(`location.pathname === ${JSON.stringify(chemin)} && (document.querySelector('app-page-header h1') ?? document.querySelector('app-shell main h1'))?.textContent.trim() === ${JSON.stringify(titre)}`, {
      message: `${id} → ${chemin}`,
    }).then(
      () => verifier(`« ${titre} » s'ouvre`, true),
      (e) => verifier(`« ${titre} » s'ouvre`, false, e.message),
    );
  }

  // « Conformité » est la dernière entrée : on revient sur « Informations ».
  await page.aller("/a-propos");
  await page.attendre(`document.querySelector('app-a-propos')`);
  const aPropos = await page.texte("app-a-propos");
  verifier("Informations : GPL v3 et crédit OpenConcerto", aPropos.includes("GPL-3.0-only") && aPropos.includes("OpenConcerto"));

  // État des groupes mémorisé (la page affichée n'est pas dans « Clients »)
  if (await estOuvert(page, "clients")) await page.cliquer('[data-groupe="clients"]');
  await pause(300);
  await page.aller("/a-propos");
  verifier("groupe fermé conservé après rechargement", !(await estOuvert(page, "clients")));
  await page.cliquer('[data-groupe="clients"]');
  await pause(300);
  await page.aller("/a-propos");
  verifier("groupe ouvert conservé après rechargement", await estOuvert(page, "clients"));
  verifier("le groupe de la page affichée s'ouvre seul", await estOuvert(page, "aide"));

  // Saisie non enregistrée : confirmation avant de quitter
  await page.aller("/clients/nouveau");
  await page.saisir("#nom", "Saisie en cours");
  await page.cliquer('a[data-menu="clients.liste"]');
  await page.attendre(`document.querySelector('dialog[open]')`);
  verifier("confirmation avant de quitter", (await page.texte("dialog[open]")).includes("Quitter sans enregistrer"));
  await page.cliquer('dialog[open] [data-confirmation="annuler"]');
  await pause(300);
  verifier("« Continuer la saisie » reste sur le formulaire", (await page.js("location.pathname")) === "/clients/nouveau");
  // Le premier dialogue doit être refermé avant de cliquer de nouveau.
  await page.attendre(`!document.querySelector('dialog[open]')`);
  await page.cliquer('a[data-menu="clients.liste"]');
  await page.attendre(`document.querySelector('dialog[open]')`, { delai: 8000 });
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await page.attendre(`location.pathname === '/clients'`).then(
    () => verifier("« Quitter sans enregistrer » quitte la page", true),
    (e) => verifier("« Quitter sans enregistrer » quitte la page", false, e.message),
  );
}
