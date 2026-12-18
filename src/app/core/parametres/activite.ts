/**
 * Activité de l'entreprise (étape G2) : décide des mentions des travaux du bâtiment et du
 * vocabulaire des écrans. Miroir de `Societe.activite` (src-tauri/src/parametres/societe.rs) ;
 * règles dans docs/activite.md.
 */
export type Activite = "travaux" | "fabrication_vente" | "services";

export const ACTIVITES: { code: Activite; libelle: string; description: string }[] = [
  {
    code: "travaux",
    libelle: $localize`:Activité de la société:Travaux du bâtiment`,
    description: $localize`Pose, rénovation, dépannage : mentions des devis de travaux, garantie décennale, chantier.`,
  },
  {
    code: "fabrication_vente",
    libelle: $localize`:Activité de la société:Fabrication et vente de produits`,
    description: $localize`Atelier, boutique : produits livrés ou retirés, sans mentions de chantier.`,
  },
  {
    code: "services",
    libelle: $localize`:Activité de la société:Prestations de services`,
    description: $localize`Installation, réparation, maintenance chez le client ou à l'atelier.`,
  },
];

/** Libellés et champs qui suivent l'activité. */
export interface Vocabulaire {
  /** Début et durée des travaux, gestion des déchets, retenue de garantie. */
  travaux: boolean;
  /** Adresse du document : chantier, livraison ou intervention. */
  adresse: string;
  /** Libellé du lieu dans l'éditeur et la fiche d'un document. */
  lieu: string;
  /** Section client du document. */
  sectionClient: string;
  /** Type d'adresse « livraison » d'un client. */
  typeAdresseLivraison: string;
  assureur: string;
  aideAssureur: string;
}

/**
 * `intervention` : métier du bâtiment d'intervention (électricité, plomberie, chauffage,
 * multi-services - étape G3) : l'adresse est celle de l'intervention à l'écran ; la mention
 * imprimée reste « Lieu d'exécution des travaux ».
 */
export function vocabulaire(activite: Activite | string | null | undefined, intervention = false): Vocabulaire {
  switch (activite) {
    case "fabrication_vente":
      return {
        travaux: false,
        adresse: $localize`Adresse de livraison`,
        lieu: $localize`Adresse de livraison`,
        sectionClient: $localize`Client et livraison`,
        typeAdresseLivraison: $localize`:Type d'adresse d'un client:Livraison`,
        assureur: $localize`Assureur (RC Pro)`,
        aideAssureur: $localize`Facultatif : imprimé sur les devis s'il est renseigné.`,
      };
    case "services":
      return {
        travaux: false,
        adresse: $localize`Adresse d'intervention`,
        lieu: $localize`Adresse d'intervention`,
        sectionClient: $localize`Client et intervention`,
        typeAdresseLivraison: $localize`:Type d'adresse d'un client:Intervention`,
        assureur: $localize`Assureur (RC Pro)`,
        aideAssureur: $localize`Facultatif : imprimé sur les devis s'il est renseigné.`,
      };
    default:
      return {
        travaux: true,
        adresse: intervention ? $localize`Adresse d'intervention` : $localize`Adresse du chantier`,
        lieu: intervention ? $localize`Lieu d'intervention` : $localize`Lieu des travaux`,
        sectionClient: intervention ? $localize`Client et intervention` : $localize`Client et chantier`,
        typeAdresseLivraison: intervention
          ? $localize`:Type d'adresse d'un client:Chantier / intervention`
          : $localize`:Type d'adresse d'un client:Livraison / chantier`,
        assureur: $localize`Assureur (décennale / RC Pro)`,
        aideAssureur: $localize`L'assurance décennale doit figurer sur les devis et factures du bâtiment.`,
      };
  }
}
