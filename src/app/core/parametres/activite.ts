/**
 * Activité de l'entreprise (étape G2) : décide des mentions des travaux du bâtiment et du
 * vocabulaire des écrans. Miroir de `Societe.activite` (src-tauri/src/parametres/societe.rs) ;
 * règles dans docs/activite.md.
 */
export type Activite = "travaux" | "fabrication_vente" | "services";

export const ACTIVITES: { code: Activite; libelle: string; description: string }[] = [
  { code: "travaux", libelle: "Travaux du bâtiment", description: "Pose, rénovation, dépannage : mentions des devis de travaux, garantie décennale, chantier." },
  { code: "fabrication_vente", libelle: "Fabrication et vente de produits", description: "Atelier, boutique : produits livrés ou retirés, sans mentions de chantier." },
  { code: "services", libelle: "Prestations de services", description: "Installation, réparation, maintenance chez le client ou à l'atelier." },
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
        adresse: "Adresse de livraison",
        lieu: "Adresse de livraison",
        sectionClient: "Client et livraison",
        typeAdresseLivraison: "Livraison",
        assureur: "Assureur (RC Pro)",
        aideAssureur: "Facultatif : imprimé sur les devis s'il est renseigné.",
      };
    case "services":
      return {
        travaux: false,
        adresse: "Adresse d'intervention",
        lieu: "Adresse d'intervention",
        sectionClient: "Client et intervention",
        typeAdresseLivraison: "Intervention",
        assureur: "Assureur (RC Pro)",
        aideAssureur: "Facultatif : imprimé sur les devis s'il est renseigné.",
      };
    default:
      return {
        travaux: true,
        adresse: intervention ? "Adresse d'intervention" : "Adresse du chantier",
        lieu: intervention ? "Lieu d'intervention" : "Lieu des travaux",
        sectionClient: intervention ? "Client et intervention" : "Client et chantier",
        typeAdresseLivraison: intervention ? "Chantier / intervention" : "Livraison / chantier",
        assureur: "Assureur (décennale / RC Pro)",
        aideAssureur: "L'assurance décennale doit figurer sur les devis et factures du bâtiment.",
      };
  }
}
