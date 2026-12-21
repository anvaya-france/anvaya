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
      e("nouveau.devis", $localize`:forme au singulier|Entrée du menu, créer un devis:Devis`, "/devis/nouveau"),
      e("nouveau.commande", $localize`:Entrée du menu:Commande`, "/commandes/nouveau"),
      e("nouveau.bon-livraison", $localize`:Entrée du menu:Bon de livraison`, "/bons-livraison/nouveau"),
      e("nouveau.facture", $localize`:Entrée du menu:Facture`, "/factures/nouveau"),
      e("nouveau.avoir", $localize`:Entrée du menu:Avoir`, "/avoirs/nouveau"),
    ],
  },
  {
    libelle: $localize`:Groupe du menu:Trésorerie`,
    elements: [
      e("nouveau.reglement", $localize`:Entrée du menu:Règlement reçu`, "/encaissements/nouveau"),
      e("nouveau.remise-cheques", $localize`:Entrée du menu:Remise de chèques`, "/remises-cheques/nouvelle"),
      e("nouveau.ecriture", $localize`:Entrée du menu:Écriture comptable`, "/ecritures/nouvelle"),
    ],
  },
  {
    libelle: $localize`:Groupe du menu:Fiches`,
    elements: [
      e("nouveau.client", $localize`:Entrée du menu:Client`, "/clients/nouveau"),
      e("nouveau.fournisseur", $localize`:Entrée du menu:Fournisseur`, "/fournisseurs/nouveau"),
      e("nouveau.article", $localize`:Entrée du menu:Article`, "/bibliotheque/nouveau"),
      e("nouveau.commande-fournisseur", $localize`:Entrée du menu:Commande fournisseur`, "/commandes-fournisseurs/nouveau"),
      e("nouveau.facture-fournisseur", $localize`:Entrée du menu:Facture fournisseur`, "/factures-fournisseurs/nouveau"),
      e("nouveau.mouvement-stock", $localize`:Entrée du menu:Mouvement de stock`), // phase 8
      e("nouveau.affaire", $localize`:Entrée du menu:Affaire`), // phase 9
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
          e("ventes.devis", $localize`:forme au pluriel|Entrée du menu, liste des devis:Devis`, "/devis"),
          e("ventes.commandes", $localize`:Entrée du menu:Commandes`, "/commandes"),
          e("ventes.bons-livraison", $localize`:Entrée du menu:Bons de livraison`, "/bons-livraison"),
          e("ventes.factures", $localize`:Entrée du menu:Factures`, "/factures"),
          e("ventes.avoirs", $localize`:Entrée du menu:Avoirs`, "/avoirs"),
          e("ventes.abonnements", $localize`:Entrée du menu:Abonnements`), // phase 15
        ],
      },
      {
        libelle: $localize`:Groupe du menu:Suivi`,
        elements: [
          e("ventes.a-livrer", $localize`:Entrée du menu:Éléments à livrer`, "/elements-a-livrer"),
          e("ventes.echeancier", $localize`:Entrée du menu:Échéancier de facturation`, "/echeancier-commandes"),
          e("ventes.previsionnelles", $localize`:Entrée du menu:Factures prévisionnelles`, "/factures-previsionnelles"),
          e("ventes.a-transmettre", $localize`:Entrée du menu:Factures à transmettre`, "/factures-a-transmettre"),
        ],
      },
    ],
  },
  {
    id: "clients",
    libelle: $localize`:Groupe du menu:Clients`,
    icone: "users",
    position: "haut",
    sections: [
      {
        elements: [
          e("clients.liste", $localize`:Entrée du menu:Clients`, "/clients"),
          e("clients.contacts", $localize`:Entrée du menu:Contacts`, "/contacts"),
          e("clients.prospects", $localize`:Entrée du menu:Prospects`), // phase 15
          e("clients.historique", $localize`:Entrée du menu:Historique`), // phase 13
        ],
      },
    ],
  },
  {
    id: "tresorerie",
    libelle: $localize`:Groupe du menu:Trésorerie`,
    icone: "euro",
    position: "haut",
    sections: [
      {
        libelle: $localize`:Groupe du menu:Clients`,
        elements: [
          e("tresorerie.non-payees", $localize`:Entrée du menu:Factures non payées`, "/factures-non-payees"),
          e("tresorerie.encaissements", $localize`:Entrée du menu:Encaissements`, "/encaissements"),
          e("tresorerie.relances-a-faire", $localize`:Entrée du menu:Relances à faire`, "/relances/a-faire"),
          e("tresorerie.relances", $localize`:Entrée du menu:Relances envoyées`, "/relances"),
          e("tresorerie.debiteurs", $localize`:Entrée du menu:Débiteurs`, "/debiteurs"),
          e("tresorerie.releve", $localize`:Entrée du menu:Relevé de compte`, "/releve-client"),
          e("tresorerie.prelevements", $localize`:Entrée du menu:Prélèvements SEPA`), // phase 15
        ],
      },
      {
        libelle: $localize`:Groupe du menu:Banque`,
        elements: [
          e("tresorerie.cheques", $localize`:Entrée du menu:Chèques reçus`, "/cheques"),
          e("tresorerie.remises", $localize`:Entrée du menu:Remises de chèques`, "/remises-cheques"),
          e("tresorerie.remboursements", $localize`:Entrée du menu:Remboursements`, "/remboursements"),
          e("tresorerie.banques", $localize`:Entrée du menu:Banques`, "/structure/banques"),
          e("tresorerie.rapprochement", $localize`:Entrée du menu:Rapprochement bancaire`, "/rapprochement"),
        ],
      },
      {
        libelle: $localize`:Groupe du menu:Fournisseurs`,
        elements: [
          e("tresorerie.fournisseurs-a-payer", $localize`:Entrée du menu:Factures fournisseurs à payer`, "/factures-fournisseurs-a-payer"),
          e("tresorerie.paiements-fournisseurs", $localize`:Entrée du menu:Paiements fournisseurs`, "/paiements-fournisseurs"),
          e("tresorerie.virements", $localize`:Entrée du menu:Virements SEPA`, "/virements-sepa"),
        ],
      },
    ],
  },
  {
    id: "achats",
    libelle: $localize`:Groupe du menu:Achats`,
    icone: "truck",
    position: "haut",
    sections: [
      {
        libelle: $localize`:Groupe du menu:Fournisseurs`,
        elements: [
          e("achats.fournisseurs", $localize`:Entrée du menu:Fournisseurs`, "/fournisseurs"),
          e("achats.contacts", $localize`:Entrée du menu:Contacts fournisseurs`, "/contacts-fournisseurs"),
        ],
      },
      {
        libelle: $localize`:Groupe du menu:Documents`,
        elements: [
          e("achats.demandes-prix", $localize`:Entrée du menu:Demandes de prix`, "/demandes-prix"),
          e("achats.commandes", $localize`:Entrée du menu:Commandes fournisseurs`, "/commandes-fournisseurs"),
          e("achats.receptions", $localize`:Entrée du menu:Réceptions`, "/receptions"),
          e("achats.factures", $localize`:Entrée du menu:Factures fournisseurs`, "/factures-fournisseurs"),
          e("achats.avoirs", $localize`:Entrée du menu:Avoirs fournisseurs`, "/avoirs-fournisseurs"),
          e("achats.factures-recues", $localize`:Entrée du menu:Factures reçues`, "/factures-recues"),
          e("achats.a-recevoir", $localize`:Entrée du menu:Éléments à recevoir`, "/elements-a-recevoir"),
        ],
      },
    ],
  },
  {
    id: "bibliotheque",
    libelle: $localize`:Groupe du menu:Bibliothèque`,
    icone: "library",
    position: "haut",
    sections: [
      {
        elements: [
          e("bibliotheque.articles", $localize`:Entrée du menu:Articles`, "/bibliotheque"),
          e("bibliotheque.tarifs-promotions", $localize`:Entrée du menu:Tarifs et promotions`, "/tarifs-promotions"),
          e("bibliotheque.operations-prix", $localize`:Entrée du menu:Opérations sur les prix`, "/operations-prix"),
          e("bibliotheque.catalogues-fournisseurs", $localize`:Entrée du menu:Catalogues fournisseurs`, "/catalogues-fournisseurs"),
        ],
      },
      {
        libelle: $localize`:Groupe du menu:Configurateur`,
        elements: [
          e("bibliotheque.configurables", $localize`:Entrée du menu:Produits configurables`, "/configurateur"),
          e("bibliotheque.questions", $localize`:Entrée du menu:Questions`, "/structure/questions"),
          e("bibliotheque.variables", $localize`:Entrée du menu:Variables`, "/structure/variables"),
        ],
      },
      {
        libelle: $localize`:Groupe du menu:Référentiel`,
        elements: [
          e("bibliotheque.familles", $localize`:Entrée du menu:Familles d'articles`, "/structure/familles-articles"),
          e("bibliotheque.proprietes", $localize`:Entrée du menu:Propriétés des articles`, "/structure/proprietes"),
          e("bibliotheque.unites", $localize`:Entrée du menu:Unités de vente`, "/structure/unites"),
          e("bibliotheque.listes-tarifs", $localize`:Entrée du menu:Listes de tarifs`, "/structure/tarifs"),
          e("bibliotheque.regles-prix", $localize`:Entrée du menu:Règles de prix et de devis`, "/structure/regles-prix"),
          e("bibliotheque.eco-contribution", $localize`:Entrée du menu:Barème éco-contribution`, "/structure/eco-contributions"),
        ],
      },
    ],
  },
  {
    id: "stock",
    libelle: $localize`:Groupe du menu:Stock`,
    icone: "archive",
    position: "haut",
    sections: [
      {
        elements: [
          e("stock.etat", $localize`:Entrée du menu:Stocks`), // phase 8
          e("stock.mouvements", $localize`:Entrée du menu:Mouvements`), // phase 8
          e("stock.inventaire", $localize`:Entrée du menu:Inventaire`), // phase 8
          e("stock.depots", $localize`:Entrée du menu:Dépôts`), // phase 8
        ],
      },
    ],
  },
  {
    id: "chantiers",
    libelle: $localize`:Groupe du menu:Chantiers`,
    icone: "home",
    position: "haut",
    sections: [
      {
        elements: [
          e("chantiers.affaires", $localize`:Entrée du menu:Affaires`), // phase 9
          e("chantiers.interventions", $localize`:Entrée du menu:Interventions`), // phase 9
          e("chantiers.temps", $localize`:Entrée du menu:Temps passé`), // phase 9
        ],
      },
    ],
  },
  {
    id: "comptabilite",
    libelle: $localize`:Groupe du menu:Comptabilité`,
    icone: "book-open",
    position: "haut",
    sections: [
      {
        libelle: $localize`:Groupe du menu:Saisie`,
        elements: [
          e("comptabilite.ecriture", $localize`:écriture comptable|Entrée du menu:Écriture comptable`, "/ecritures/nouvelle"),
          e("comptabilite.saisie-kilometre", $localize`:Entrée du menu:Saisie au kilomètre`, "/ecritures/saisie"),
        ],
      },
      {
        libelle: $localize`:Groupe du menu:Contrôle`,
        elements: [
          e("comptabilite.lettrage", $localize`:Entrée du menu:Lettrage`, "/lettrage"),
          e("comptabilite.validation", $localize`:validation des écritures|Entrée du menu:Validation`, "/validation-ecritures"),
        ],
      },
      {
        libelle: $localize`:Groupe du menu:Échanges`,
        elements: [e("comptabilite.echanges", $localize`:Entrée du menu:Exports et imports`, "/exports-comptables")],
      },
      {
        libelle: $localize`:Groupe du menu:États`,
        elements: [
          e("comptabilite.balance-agee", $localize`:Entrée du menu:Balance âgée`, "/balance-agee"),
          e("comptabilite.e-reporting", $localize`:Entrée du menu:E-reporting`, "/e-reporting"),
          e("comptabilite.ecritures", $localize`:écriture comptable|Entrée du menu:Écritures`, "/ecritures"),
          e("comptabilite.consultation", $localize`:Entrée du menu:Consultation de compte`, "/consultation-compte"),
          e("comptabilite.grand-livre", $localize`:Entrée du menu:Grand livre`, "/grand-livre"),
          e("comptabilite.balance", $localize`:balance comptable|Entrée du menu:Balance`, "/balance"),
          e("comptabilite.journaux-etat", $localize`:journal comptable|Entrée du menu:Journaux`, "/journaux-comptables"),
          e("comptabilite.tva", $localize`:Entrée du menu:Déclaration de TVA`), // phase 11
          e("comptabilite.bilan", $localize`:Entrée du menu:Bilan et compte de résultat`), // phase 11
          e("comptabilite.cloture", $localize`:clôture de l'exercice|Entrée du menu:Clôture`), // phase 11
        ],
      },
      {
        libelle: $localize`:Groupe du menu:Paramétrage`,
        elements: [
          e("comptabilite.plan-comptable", $localize`:Entrée du menu:Plan comptable`, "/structure/plan-comptable"),
          e("comptabilite.journaux", $localize`:journal comptable|Entrée du menu:Journaux`, "/structure/journaux"),
          e("comptabilite.categories", $localize`:Entrée du menu:Catégories comptables`, "/structure/categories-comptables"),
        ],
      },
    ],
  },
  {
    id: "statistiques",
    libelle: $localize`:Groupe du menu:Statistiques`,
    icone: "bar-chart",
    position: "haut",
    sections: [
      {
        elements: [
          e("statistiques.ca", $localize`:Entrée du menu:Chiffre d'affaires`), // phase 13
          e("statistiques.marges", $localize`:Entrée du menu:Marges`), // phase 13
          e("statistiques.devis", $localize`:Entrée du menu:Devis transformés`), // phase 13
          e("statistiques.articles", $localize`:Entrée du menu:Articles`), // phase 13
          e("statistiques.commerciaux", $localize`:Entrée du menu:Commerciaux`), // phase 13
        ],
      },
    ],
  },
  {
    id: "test",
    libelle: $localize`:Groupe du menu:En test`,
    icone: "flask-conical",
    position: "haut",
    developpement: true,
    sections: [{ elements: [e("test.grille", $localize`:Entrée du menu:Grille de lignes`, "/dev/grille")] }],
  },
  {
    id: "parametres",
    libelle: $localize`:Groupe du menu:Paramètres`,
    icone: "settings",
    position: "bas",
    sections: [
      {
        elements: [
          e("parametres.preferences", $localize`:Entrée du menu:Préférences`, "/parametres"),
          e("parametres.modeles-impression", $localize`:Entrée du menu:Modèles d'impression`, "/structure/modeles-impression"),
          e("parametres.modeles-email", $localize`:Entrée du menu:Modèles d'email`, "/structure/modeles-email"),
          e("parametres.commerciaux", $localize`:Entrée du menu:Commerciaux`, "/structure/commerciaux"),
          e("parametres.sauvegarde", $localize`:Entrée du menu:Sauvegarde`, "/sauvegarde"),
          e("parametres.utilisateurs", $localize`:Entrée du menu:Utilisateurs et droits`), // phase 14
          e("parametres.modeles-courrier", $localize`:Entrée du menu:Modèles de courrier`), // phase 14
          e("parametres.societes", $localize`:Entrée du menu:Sociétés`, "/societes"),
          e("parametres.devises", $localize`:Entrée du menu:Devises`), // phase 15
        ],
      },
    ],
  },
  {
    id: "aide",
    libelle: $localize`:Groupe du menu:Aide`,
    icone: "info",
    position: "bas",
    sections: [
      {
        elements: [
          e("aide.formules", $localize`:Entrée du menu:Formules de calcul`, "/aide/formules"),
          e("aide.support", $localize`:Entrée du menu:Support`, "/aide/support"),
          e("aide.a-propos", $localize`:Entrée du menu:Informations`, "/a-propos"),
          e("aide.conformite", $localize`:Entrée du menu, journal scellé de la loi anti-fraude:Conformité`, "/conformite"),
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
