import type { IconName } from "../shared/icon.component";

/**
 * Menu latéral d'anvaya, organisé par domaine : Ventes, Clients, Trésorerie, Achats,
 * Bibliothèque, Stock, Chantiers, Comptabilité, Statistiques ; Paramètres et Aide en bas.
 * Pas de groupe « Saisie » : chaque liste a son bouton « Nouveau », et le bouton « + Nouveau »
 * en tête du menu (`CREATIONS`) crée depuis n'importe où.
 *
 * Un élément sans `route` n'est pas encore construit : il est masqué, comme les sections et
 * les groupes qui n'ont aucun élément visible. Les écrans des phases à venir (plan.md) sont
 * déclarés ici à leur place, avec la phase en commentaire : une phase remplit des routes,
 * elle ne crée pas de groupe. Règles : docs/menu.md.
 *
 * Les écrans couvrent ceux d'OpenConcerto (`erp/config/DefaultMenuConfiguration.java`), mais
 * l'arborescence et les identifiants sont ceux d'anvaya.
 */
export interface MenuElement {
  /** Identifiant stable (`groupe.ecran`), attribut `data-menu` pour les tests et l'assistant. */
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
  /** Groupe réservé au développement. */
  developpement?: boolean;
  sections: MenuSection[];
}

const e = (id: string, libelle: string, route?: string): MenuElement => ({ id, libelle, route });

/** Bouton « + Nouveau » : ce qu'on peut créer depuis n'importe quel écran. */
export const CREATIONS: readonly MenuSection[] = [
  {
    elements: [
      e("nouveau.devis", "Devis", "/devis/nouveau"),
      e("nouveau.commande", "Commande", "/commandes/nouveau"),
      e("nouveau.bon-livraison", "Bon de livraison", "/bons-livraison/nouveau"),
      e("nouveau.facture", "Facture", "/factures/nouveau"),
      e("nouveau.avoir", "Avoir", "/avoirs/nouveau"),
    ],
  },
  {
    libelle: "Trésorerie",
    elements: [
      e("nouveau.reglement", "Règlement reçu", "/encaissements/nouveau"),
      e("nouveau.remise-cheques", "Remise de chèques", "/remises-cheques/nouvelle"),
      e("nouveau.ecriture", "Écriture comptable", "/ecritures/nouvelle"),
    ],
  },
  {
    libelle: "Fiches",
    elements: [
      e("nouveau.client", "Client", "/clients/nouveau"),
      e("nouveau.fournisseur", "Fournisseur", "/fournisseurs/nouveau"),
      e("nouveau.article", "Article", "/bibliotheque/nouveau"),
      e("nouveau.commande-fournisseur", "Commande fournisseur", "/commandes-fournisseurs/nouveau"),
      e("nouveau.facture-fournisseur", "Facture fournisseur", "/factures-fournisseurs/nouveau"),
      e("nouveau.mouvement-stock", "Mouvement de stock"), // phase 8
      e("nouveau.affaire", "Affaire"), // phase 9
    ],
  },
];

export const MENU: readonly MenuGroupe[] = [
  {
    id: "ventes",
    libelle: $localize`:Groupe du menu:Ventes`,
    icone: "file-text",
    position: "haut",
    sections: [
      {
        elements: [
          e("ventes.devis", "Devis", "/devis"),
          e("ventes.commandes", "Commandes", "/commandes"),
          e("ventes.bons-livraison", "Bons de livraison", "/bons-livraison"),
          e("ventes.factures", "Factures", "/factures"),
          e("ventes.avoirs", "Avoirs", "/avoirs"),
          e("ventes.abonnements", "Abonnements"), // phase 15
        ],
      },
      {
        libelle: "Suivi",
        elements: [
          e("ventes.a-livrer", "Éléments à livrer", "/elements-a-livrer"),
          e("ventes.echeancier", "Échéancier de facturation", "/echeancier-commandes"),
          e("ventes.previsionnelles", "Factures prévisionnelles", "/factures-previsionnelles"),
          e("ventes.a-transmettre", "Factures à transmettre", "/factures-a-transmettre"),
        ],
      },
    ],
  },
  {
    id: "clients",
    libelle: "Clients",
    icone: "users",
    position: "haut",
    sections: [
      {
        elements: [
          e("clients.liste", "Clients", "/clients"),
          e("clients.contacts", "Contacts", "/contacts"),
          e("clients.prospects", "Prospects"), // phase 15
          e("clients.historique", "Historique"), // phase 13
        ],
      },
    ],
  },
  {
    id: "tresorerie",
    libelle: "Trésorerie",
    icone: "euro",
    position: "haut",
    sections: [
      {
        libelle: "Clients",
        elements: [
          e("tresorerie.non-payees", "Factures non payées", "/factures-non-payees"),
          e("tresorerie.encaissements", "Encaissements", "/encaissements"),
          e("tresorerie.relances-a-faire", "Relances à faire", "/relances/a-faire"),
          e("tresorerie.relances", "Relances envoyées", "/relances"),
          e("tresorerie.debiteurs", "Débiteurs", "/debiteurs"),
          e("tresorerie.releve", "Relevé de compte", "/releve-client"),
          e("tresorerie.prelevements", "Prélèvements SEPA"), // phase 15
        ],
      },
      {
        libelle: "Banque",
        elements: [
          e("tresorerie.cheques", "Chèques reçus", "/cheques"),
          e("tresorerie.remises", "Remises de chèques", "/remises-cheques"),
          e("tresorerie.remboursements", "Remboursements", "/remboursements"),
          e("tresorerie.banques", "Banques", "/structure/banques"),
          e("tresorerie.rapprochement", "Rapprochement bancaire", "/rapprochement"),
        ],
      },
      {
        libelle: "Fournisseurs",
        elements: [
          e("tresorerie.fournisseurs-a-payer", "Factures fournisseurs à payer", "/factures-fournisseurs-a-payer"),
          e("tresorerie.paiements-fournisseurs", "Paiements fournisseurs", "/paiements-fournisseurs"),
          e("tresorerie.virements", "Virements SEPA", "/virements-sepa"),
        ],
      },
    ],
  },
  {
    id: "achats",
    libelle: "Achats",
    icone: "truck",
    position: "haut",
    sections: [
      {
        libelle: "Fournisseurs",
        elements: [
          e("achats.fournisseurs", "Fournisseurs", "/fournisseurs"),
          e("achats.contacts", "Contacts fournisseurs", "/contacts-fournisseurs"),
        ],
      },
      {
        libelle: "Documents",
        elements: [
          e("achats.demandes-prix", "Demandes de prix", "/demandes-prix"),
          e("achats.commandes", "Commandes fournisseurs", "/commandes-fournisseurs"),
          e("achats.receptions", "Réceptions", "/receptions"),
          e("achats.factures", "Factures fournisseurs", "/factures-fournisseurs"),
          e("achats.avoirs", "Avoirs fournisseurs", "/avoirs-fournisseurs"),
          e("achats.factures-recues", "Factures reçues", "/factures-recues"),
          e("achats.a-recevoir", "Éléments à recevoir", "/elements-a-recevoir"),
        ],
      },
    ],
  },
  {
    id: "bibliotheque",
    libelle: "Bibliothèque",
    icone: "library",
    position: "haut",
    sections: [
      {
        elements: [
          e("bibliotheque.articles", "Articles", "/bibliotheque"),
          e("bibliotheque.tarifs-promotions", "Tarifs et promotions", "/tarifs-promotions"),
          e("bibliotheque.operations-prix", "Opérations sur les prix", "/operations-prix"),
          e("bibliotheque.catalogues-fournisseurs", "Catalogues fournisseurs", "/catalogues-fournisseurs"),
        ],
      },
      {
        libelle: "Configurateur",
        elements: [
          e("bibliotheque.configurables", "Produits configurables", "/configurateur"),
          e("bibliotheque.questions", "Questions", "/structure/questions"),
          e("bibliotheque.variables", "Variables", "/structure/variables"),
        ],
      },
      {
        libelle: "Référentiel",
        elements: [
          e("bibliotheque.familles", "Familles d'articles", "/structure/familles-articles"),
          e("bibliotheque.proprietes", "Propriétés des articles", "/structure/proprietes"),
          e("bibliotheque.unites", "Unités de vente", "/structure/unites"),
          e("bibliotheque.listes-tarifs", "Listes de tarifs", "/structure/tarifs"),
          e("bibliotheque.regles-prix", "Règles de prix et de devis", "/structure/regles-prix"),
          e("bibliotheque.eco-contribution", "Barème éco-contribution", "/structure/eco-contributions"),
        ],
      },
    ],
  },
  {
    id: "stock",
    libelle: "Stock",
    icone: "archive",
    position: "haut",
    sections: [
      {
        elements: [
          e("stock.etat", "Stocks"), // phase 8
          e("stock.mouvements", "Mouvements"), // phase 8
          e("stock.inventaire", "Inventaire"), // phase 8
          e("stock.depots", "Dépôts"), // phase 8
        ],
      },
    ],
  },
  {
    id: "chantiers",
    libelle: "Chantiers",
    icone: "home",
    position: "haut",
    sections: [
      {
        elements: [
          e("chantiers.affaires", "Affaires"), // phase 9
          e("chantiers.interventions", "Interventions"), // phase 9
          e("chantiers.temps", "Temps passé"), // phase 9
        ],
      },
    ],
  },
  {
    id: "comptabilite",
    libelle: "Comptabilité",
    icone: "book-open",
    position: "haut",
    sections: [
      {
        libelle: "Saisie",
        elements: [
          e("comptabilite.ecriture", "Écriture comptable", "/ecritures/nouvelle"),
          e("comptabilite.saisie-kilometre", "Saisie au kilomètre", "/ecritures/saisie"),
        ],
      },
      {
        libelle: "Contrôle",
        elements: [
          e("comptabilite.lettrage", "Lettrage", "/lettrage"),
          e("comptabilite.validation", "Validation", "/validation-ecritures"),
        ],
      },
      {
        libelle: "Échanges",
        elements: [e("comptabilite.echanges", "Exports et imports", "/exports-comptables")],
      },
      {
        libelle: "États",
        elements: [
          e("comptabilite.balance-agee", "Balance âgée", "/balance-agee"),
          e("comptabilite.e-reporting", "E-reporting", "/e-reporting"),
          e("comptabilite.ecritures", "Écritures", "/ecritures"),
          e("comptabilite.consultation", "Consultation de compte", "/consultation-compte"),
          e("comptabilite.grand-livre", "Grand livre", "/grand-livre"),
          e("comptabilite.balance", "Balance", "/balance"),
          e("comptabilite.journaux-etat", "Journaux", "/journaux-comptables"),
          e("comptabilite.tva", "Déclaration de TVA"), // phase 11
          e("comptabilite.bilan", "Bilan et compte de résultat"), // phase 11
          e("comptabilite.cloture", "Clôture"), // phase 11
        ],
      },
      {
        libelle: "Paramétrage",
        elements: [
          e("comptabilite.plan-comptable", "Plan comptable", "/structure/plan-comptable"),
          e("comptabilite.journaux", "Journaux", "/structure/journaux"),
          e("comptabilite.categories", "Catégories comptables", "/structure/categories-comptables"),
        ],
      },
    ],
  },
  {
    id: "statistiques",
    libelle: "Statistiques",
    icone: "bar-chart",
    position: "haut",
    sections: [
      {
        elements: [
          e("statistiques.ca", "Chiffre d'affaires"), // phase 13
          e("statistiques.marges", "Marges"), // phase 13
          e("statistiques.devis", "Devis transformés"), // phase 13
          e("statistiques.articles", "Articles"), // phase 13
          e("statistiques.commerciaux", "Commerciaux"), // phase 13
        ],
      },
    ],
  },
  {
    id: "test",
    libelle: "En test",
    icone: "flask-conical",
    position: "haut",
    developpement: true,
    sections: [{ elements: [e("test.grille", "Grille de lignes", "/dev/grille")] }],
  },
  {
    id: "parametres",
    libelle: "Paramètres",
    icone: "settings",
    position: "bas",
    sections: [
      {
        elements: [
          e("parametres.preferences", "Préférences", "/parametres"),
          e("parametres.modeles-impression", "Modèles d'impression", "/structure/modeles-impression"),
          e("parametres.modeles-email", "Modèles d'email", "/structure/modeles-email"),
          e("parametres.commerciaux", "Commerciaux", "/structure/commerciaux"),
          e("parametres.sauvegarde", "Sauvegarde", "/sauvegarde"),
          e("parametres.utilisateurs", "Utilisateurs et droits"), // phase 14
          e("parametres.modeles-courrier", "Modèles de courrier"), // phase 14
          e("parametres.societes", "Sociétés", "/societes"),
          e("parametres.devises", "Devises"), // phase 15
        ],
      },
    ],
  },
  {
    id: "aide",
    libelle: "Aide",
    icone: "info",
    position: "bas",
    sections: [
      {
        elements: [
          e("aide.formules", "Formules de calcul", "/aide/formules"),
          e("aide.support", "Support", "/aide/support"),
          e("aide.a-propos", "Informations", "/a-propos"),
        ],
      },
    ],
  },
];

/** Sections sans leurs éléments non construits, et sans les sections devenues vides. */
export function sectionsVisibles(sections: readonly MenuSection[]): MenuSection[] {
  return sections
    .map((s) => ({ ...s, elements: s.elements.filter((el) => !!el.route) }))
    .filter((s) => s.elements.length > 0);
}

/**
 * Menu réellement affiché : seuls les éléments construits (avec une route),
 * sans les sections ni les groupes vides ; le groupe « En test » seulement en développement.
 */
export function menuVisible(menu: readonly MenuGroupe[], developpement: boolean): MenuGroupe[] {
  return menu
    .filter((g) => developpement || !g.developpement)
    .map((g) => ({ ...g, sections: sectionsVisibles(g.sections) }))
    .filter((g) => g.sections.length > 0);
}

/** Le groupe contient-il la page affichée (`/clients/nouveau` est dans « Clients ») ? */
export function groupeContient(groupe: MenuGroupe, url: string): boolean {
  const chemin = url.split(/[?#]/)[0];
  return groupe.sections.some((s) =>
    s.elements.some((el) => el.route && (chemin === el.route || chemin.startsWith(el.route + "/"))),
  );
}

/**
 * Élément du menu de la page affichée : la route la plus longue qui la contient
 * (`/relances/a-faire` → « Relances à faire » plutôt que « Relances envoyées »).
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
    .replace(/[̀-ͯ]/g, "")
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
