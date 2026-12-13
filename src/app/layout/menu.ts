import type { IconName } from "../shared/icon.component";

/**
 * Arborescence du menu, reprise d'OpenConcerto
 * (`erp/config/DefaultMenuConfiguration.java`, libellés de `translation_fr.xml`).
 *
 * Un élément sans `route` n'est pas encore construit : il est masqué, comme les
 * sections et les groupes qui n'ont aucun élément visible. Le menu s'étoffe ainsi
 * phase après phase (voir plan.md), sans jamais mener à une page vide.
 */
export interface MenuElement {
  /** Identifiant OpenConcerto de l'entrée de menu. */
  id: string;
  libelle: string;
  route?: string;
}

export interface MenuSection {
  libelle?: string;
  elements: MenuElement[];
}

export interface MenuGroupe {
  id: string;
  libelle: string;
  icone: IconName;
  position: "haut" | "bas";
  /** Groupe réservé au développement (menu « En test » d'OpenConcerto). */
  developpement?: boolean;
  sections: MenuSection[];
}

const e = (id: string, libelle: string, route?: string): MenuElement => ({ id, libelle, route });

export const MENU: readonly MenuGroupe[] = [
  {
    id: "menu.create",
    libelle: "Saisie",
    icone: "pencil",
    position: "haut",
    sections: [
      {
        libelle: "Comptabilité",
        elements: [
          e("accounting.entry.create", "Ecritures comptables"),
          e("accounting.entry.ledger.create", "Saisie au journal"),
        ],
      },
      {
        libelle: "Clients",
        elements: [
          e("customer.quote.create", "Devis", "/devis/nouveau"),
          e("customer.delivery.create", "Bon de livraison", "/bons-livraison/nouveau"),
          e("customer.order.create", "Commande client", "/commandes/nouveau"),
          e("pos.sale.create", "Vente comptoir"),
          e("customer.invoice.create", "Facture", "/factures/nouveau"),
          e("customer.credit.create", "Facture d'avoir", "/avoirs/nouveau"),
        ],
      },
      {
        libelle: "Fournisseurs",
        elements: [
          e("supplier.order.create", "Commande fournisseur"),
          e("supplier.receipt.create", "Bon de réception"),
          e("supplier.purchase.create", "Achat fournisseur"),
          e("supplier.invoice.purchase.create", "Facture fournisseur"),
          e("supplier.credit.create", "Avoir fournisseur"),
        ],
      },
      {
        elements: [e("stock.io.create", "Mouvement de stock"), e("product.stock.transfert", "Transfert de stock")],
      },
    ],
  },
  {
    id: "menu.list",
    libelle: "Gestion",
    icone: "file-text",
    position: "haut",
    sections: [
      {
        libelle: "Clients",
        elements: [
          e("customer.list", "Liste des clients", "/clients"),
          e("customer.department.list", "Liste des services client"),
          e("contact.list", "Liste des contacts", "/contacts"),
          e("customer.history", "Historique des clients"),
          e("customer.quote.list", "Liste des devis", "/devis"),
          e("customer.order.list", "Liste des commandes", "/commandes"),
          e("customer.order.invoice.list", "Echéancier de commandes clients", "/echeancier-commandes"),
          e("customer.order.list.details", "Liste des articles commandés"),
          e("customer.delivery.list", "Liste des bons de livraison", "/bons-livraison"),
          e("customer.delivery.reliquat.list", "Liste des reliquats de BL"),
          e("customer.invoice.list", "Liste des factures", "/factures"),
          e("customer.invoice.future.list", "Liste des factures prévisionnelles", "/factures-previsionnelles"),
          e("customer.credit.list", "Liste des avoirs", "/avoirs"),
          e("sales.quote.element.list", "Liste des articles proposés"),
          e("customer.invoice.details.list", "Liste des articles facturés"),
          e("customer.deliver.details.list", "Liste des éléments de BL"),
        ],
      },
      {
        libelle: "Fournisseurs",
        elements: [
          e("supplier.list", "Liste des fournisseurs", "/fournisseurs"),
          e("supplier.contact.list", "Liste des contacts fournisseurs", "/contacts-fournisseurs"),
          e("supplier.history", "Historique des fournisseurs"),
          e("supplier.order.preview", "Demandes d'achat"),
          e("supplier.order.ask", "Demandes de prix"),
          e("supplier.order.list", "Liste des commandes fournisseurs"),
          e("supplier.order.items.list", "Liste des articles commandés fournisseurs"),
          e("supplier.receipt.list", "Liste des bons de réception"),
          e("supplier.receipt.reliquat.list", "Reliquats de BR"),
          e("supplier.purchase.list", "Liste des saisies d'achat"),
          e("supplier.invoice.purchase.list", "Liste des factures fournisseurs"),
          e("supplier.credit.list", "Liste des avoirs fournisseurs"),
        ],
      },
      {
        libelle: "Articles",
        elements: [
          e("product.list", "Liste des articles", "/bibliotheque"),
          e("product.price.list", "Tarifs et promotions", "/tarifs-promotions"),
          e("product.catalog.list", "Catalogues fournisseurs", "/catalogues-fournisseurs"),
          e("product.configurator.list", "Produits configurables", "/configurateur"),
          e("stock.depot.list", "Liste des dépôts de stocks"),
          e("stock.item.list", "Liste des stocks"),
          e("stock.io.list", "Mouvements de stock"),
          e("stock.io.state", "États de stock"),
          e("customer.order.waiting", "Liste des éléments en attente de livraison", "/elements-a-livrer"),
          e("supplier.order.waiting", "Liste des éléments en attente de réception"),
        ],
      },
    ],
  },
  {
    id: "menu.accounting",
    libelle: "Comptabilité",
    icone: "book-open",
    position: "haut",
    sections: [
      {
        elements: [
          e("accounting.balance", "Balance"),
          e("accounting.client.balance", "Balance âgée"),
          e("accounting.ledger", "Journaux"),
          e("accounting.general.ledger", "Grand livre"),
          e("accounting.entries.ledger", "Liste des écritures"),
          e("accounting.entries.list", "Liste des écritures par classe"),
        ],
      },
      {
        libelle: "Analytique",
        elements: [
          e("accounting.analytical.ledger", "Grand livre analytique par poste"),
          e("accounting.analytical.entries.ledger", "Liste des écritures analytiques"),
          e("accounting.analytical.ledger.global", "Balance analytique"),
          e("accounting.analytical.dpt", "Liste des postes analytiques"),
        ],
      },
      {
        libelle: "Import / export",
        elements: [
          e("accounting.import", "Import des écritures"),
          e("accounting.import.fec", "Import d'écritures FEC"),
          e("accounting.export", "Export des écritures"),
        ],
      },
      {
        libelle: "Clôture",
        elements: [e("accounting.validating", "Validation des écritures"), e("accounting.closing", "Assistant de clôture")],
      },
    ],
  },
  {
    id: "menu.report",
    libelle: "Déclaration",
    icone: "file-check",
    position: "haut",
    sections: [
      {
        elements: [
          e("accounting.vat.report", "Déclaration de TVA"),
          e("accounting.costs.report", "Etat des charges"),
          e("accounting.balance.report", "Compte de résultat et bilan"),
        ],
      },
    ],
  },
  {
    id: "menu.stats",
    libelle: "Statistiques",
    icone: "bar-chart",
    position: "haut",
    sections: [
      {
        elements: [
          e("sales.graph.devis", "Evolution des devis clients"),
          e("sales.graph.devis.transf", "Evolution des taux de transformation"),
          e("sales.graph", "Evolution du chiffre d'affaires"),
          e("sales.graph.cumulate", "Evolution du chiffre d'affaires cumulé"),
          e("sales.graph.cmd", "Evolution des commandes clients"),
          e("sales.graph.cmd.cumulate", "Evolution des commandes clients cumulées"),
          e("sales.margin.graph", "Evolution des marges"),
          e("sales.list.stock.report", "Etat du stock"),
          e("sales.list.reporting", "Reporting des factures"),
          e("order.list.reporting", "Reporting des commandes"),
          e("sales.list.report", "Journal des ventes"),
          e("sales.list.decade.report", "Reporting à la décade"),
          e("sales.list.salesman.report", "CA par commercial"),
          e("sales.list.salesman.supplier.report", "CA par commercial et fournisseur"),
          e("sales.product.graph", "Articles les plus vendus"),
          e("sales.product.margin.graph", "Articles les plus rentables"),
          e("sales.product.family.graph", "CA par famille d'articles"),
          e("sales.list.graph", "Etat des ventes"),
          e("sales.report.ecocontribution", "Reporting éco-contribution"),
          e("sales.report.taxesupp", "Reporting taxes complémentaires"),
        ],
      },
    ],
  },
  {
    id: "menu.payment",
    libelle: "Paiement",
    icone: "euro",
    position: "haut",
    sections: [
      {
        elements: [
          e("payment.checking.create", "Pointage manuel par compte"),
          e("payment.reconciliation.create", "Lettrage manuel par compte"),
        ],
      },
      {
        libelle: "Clients",
        elements: [
          e("customer.invoice.unpaid.list", "Factures clients non payées"),
          e("customer.payment.prelevement.list", "Prélèvements SEPA"),
          e("customer.payment.report", "Relevé client"),
          e("customer.dept.list", "Liste des débiteurs"),
          e("customer.payment.list", "Liste des encaissements"),
          e("customer.payment.followup.list", "Liste des relances"),
          e("customer.payment.check.pending.list", "Chèques des clients"),
          e("customer.payment.check.pending.create", "Chèques à encaisser"),
          e("customer.payment.check.deposit.list", "Liste des dépôts de chèques"),
          e("customer.credit.check.list", "Chèques d'avoir"),
          e("customer.credit.check.create", "Chèques d'avoir à décaisser"),
        ],
      },
      {
        libelle: "Fournisseurs",
        elements: [
          e("supplier.invoice.unpaid.list", "Factures fournisseurs non payées"),
          e("supplier.bill.list", "Liste des traites et virements aux fournisseurs"),
          e("supplier.payment.check.list", "Chèques aux fournisseurs"),
          e("supplier.payment.check.pending.list", "Chèques fournisseurs à décaisser"),
        ],
      },
    ],
  },
  {
    id: "menu.payroll",
    libelle: "Paye",
    icone: "users",
    position: "haut",
    sections: [
      {
        elements: [
          e("payroll.list.report.print", "Livre de paye"),
          e("payroll.profile.list", "Liste des profils de paye"),
          e("payroll.profile.employee.list", "Liste des profils salariés"),
          e("payroll.history", "Liste des fiches de paye"),
          e("payroll.infos.history", "Historique des informations de contrat"),
          e("payroll.create", "Edition des fiches de paye"),
          e("payroll.deposit.list", "Liste des acomptes"),
          e("employee.list", "Liste des salariés"),
          e("payroll.current", "Fiches de paye en cours"),
        ],
      },
      {
        libelle: "Configuration",
        elements: [
          e("payroll.section", "Liste des rubriques de paye"),
          e("payroll.variable", "Liste des variables et plafonds"),
          e("payroll.caisse", "Caisses de cotisations"),
          e("employee.contrat.prev.list", "Contrats prévoyance et mutuelles"),
        ],
      },
      {
        elements: [e("payroll.closing", "Clôture mensuelle"), e("payroll.aggregate.reset", "Gestion des cumuls")],
      },
    ],
  },
  {
    id: "menu.organization",
    libelle: "Structure",
    icone: "building-2",
    position: "haut",
    sections: [
      {
        libelle: "Comptabilité",
        elements: [
          e("accounting.chart", "Plan comptable de l'entreprise", "/structure/plan-comptable"),
          e("accounting.list", "Liste des comptes"),
          e("accounting.journal", "Gestion des journaux comptables", "/structure/journaux"),
          e("accounting.category.list", "Catégories comptables", "/structure/categories-comptables"),
          e("accounting.currency", "Devises"),
          e("accounting.currency.rates", "Taux de change"),
        ],
      },
      {
        libelle: "Administration",
        elements: [
          e("user.list", "Liste des utilisateurs"),
          e("user.right.list", "Gestion des droits"),
          e("user.task.right", "Autorisations liées aux tâches"),
        ],
      },
      {
        elements: [
          e("email.template.list", "Modèles d'email", "/structure/modeles-email"),
          e("product.ecotax", "Barème éco-contribution", "/structure/eco-contributions"),
          e("office.contact.list", "Contacts administratifs"),
          e("salesman.list", "Liste des commerciaux", "/structure/commerciaux"),
          e("price.list", "Liste des tarifs", "/structure/tarifs"),
          e("price.rule.list", "Règles de prix et de devis", "/structure/regles-prix"),
          e("product.family.list", "Familles d'articles", "/structure/familles-articles"),
          e("product.property.list", "Propriétés des articles", "/structure/proprietes"),
          e("product.configurator.question.list", "Questions du configurateur", "/structure/questions"),
          e("product.configurator.variable.list", "Variables du configurateur", "/structure/variables"),
          e("product.unit.list", "Unités de vente", "/structure/unites"),
        ],
      },
      {
        libelle: "Point de vente",
        elements: [e("pos.list", "Liste des caisses")],
      },
      {
        elements: [
          e("enterprise.list", "Liste des sociétés"),
          e("divison.bank.list", "Liste des banques", "/structure/banques"),
          e("enterprise.create", "Nouvelle société"),
        ],
      },
    ],
  },
  {
    id: "menu.test",
    libelle: "En test",
    icone: "flask-conical",
    position: "haut",
    developpement: true,
    sections: [{ elements: [e("dev.grille", "Grille de lignes", "/dev/grille")] }],
  },
  {
    id: "menu.file",
    libelle: "Fichier",
    icone: "folder",
    position: "bas",
    sections: [
      {
        elements: [
          e("backup", "Sauvegarde", "/sauvegarde"),
          e("modules", "Modules"),
          e("preferences", "Préférences", "/parametres"),
        ],
      },
    ],
  },
  {
    id: "menu.help",
    libelle: "Aide",
    icone: "info",
    position: "bas",
    sections: [
      {
        elements: [
          e("formulas", "Formules de calcul", "/aide/formules"),
          e("support", "Support", "/aide/support"),
          e("information", "Informations", "/a-propos"),
          e("tips", "Astuces"),
        ],
      },
    ],
  },
];

/**
 * Menu réellement affiché : seuls les éléments construits (avec une route),
 * sans les sections ni les groupes vides ; le groupe « En test » seulement en développement.
 */
export function menuVisible(menu: readonly MenuGroupe[], developpement: boolean): MenuGroupe[] {
  return menu
    .filter((g) => developpement || !g.developpement)
    .map((g) => ({
      ...g,
      sections: g.sections
        .map((s) => ({ ...s, elements: s.elements.filter((el) => !!el.route) }))
        .filter((s) => s.elements.length > 0),
    }))
    .filter((g) => g.sections.length > 0);
}

/** Le groupe contient-il la page affichée (`/clients/nouveau` est dans « Liste des clients ») ? */
export function groupeContient(groupe: MenuGroupe, url: string): boolean {
  const chemin = url.split(/[?#]/)[0];
  return groupe.sections.some((s) =>
    s.elements.some((el) => el.route && (chemin === el.route || chemin.startsWith(el.route + "/"))),
  );
}

/**
 * Élément du menu de la page affichée : la route la plus longue qui la contient
 * (`/devis/nouveau` → « Saisie › Devis » plutôt que « Liste des devis »).
 */
export function elementActif(groupes: readonly MenuGroupe[], url: string): string | null {
  const chemin = url.split(/[?#]/)[0];
  let meilleur: { id: string; longueur: number } | null = null;
  for (const g of groupes) {
    for (const s of g.sections) {
      for (const el of s.elements) {
        const route = el.route;
        if (route && (chemin === route || chemin.startsWith(route + "/")) && (!meilleur || route.length > meilleur.longueur)) {
          meilleur = { id: el.id, longueur: route.length };
        }
      }
    }
  }
  return meilleur?.id ?? null;
}

function normaliserTexte(texte: string): string {
  return texte
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();
}

/**
 * Filtre le menu visible selon une requête saisie par l'utilisateur (insensible à la casse
 * et aux accents). Retourne la liste inchangée lorsque la requête est vide.
 */
export function filtrerMenu(groupes: readonly MenuGroupe[], requete: string): readonly MenuGroupe[] {
  const terme = normaliserTexte(requete.trim());
  if (!terme) return groupes;

  const resultat: MenuGroupe[] = [];
  for (const g of groupes) {
    if (normaliserTexte(g.libelle).includes(terme)) {
      resultat.push(g);
      continue;
    }
    const sections: MenuSection[] = [];
    for (const s of g.sections) {
      if (s.libelle && normaliserTexte(s.libelle).includes(terme)) {
        sections.push(s);
        continue;
      }
      const elements = s.elements.filter((el) => normaliserTexte(el.libelle).includes(terme));
      if (elements.length > 0) sections.push({ ...s, elements });
    }
    if (sections.length > 0) resultat.push({ ...g, sections });
  }
  return resultat;
}
