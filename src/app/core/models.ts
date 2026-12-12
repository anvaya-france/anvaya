export type ClientType = "Particulier" | "Professionnel";

export interface Client {
  id: string;
  nom: string;
  /** Personne à contacter (pour les clients professionnels). */
  contact?: string;
  type: ClientType;
  email: string;
  telephone: string;
  ville: string;
}

export type DevisStatut = "brouillon" | "envoye" | "accepte" | "refuse";

export const DEVIS_STATUTS: readonly DevisStatut[] = [
  "brouillon",
  "envoye",
  "accepte",
  "refuse",
];

export const STATUT_LABELS: Record<DevisStatut, string> = {
  brouillon: "Brouillon",
  envoye: "Envoyé",
  accepte: "Accepté",
  refuse: "Refusé",
};

export interface Devis {
  id: string;
  numero: string;
  clientId: string;
  objet: string;
  date: Date;
  montantHT: number;
  /** Taux de TVA en pourcentage (20, 10, 5.5). */
  tauxTVA: number;
  statut: DevisStatut;
}

/** Devis enrichi du client et du montant TTC, prêt à afficher. */
export interface DevisDetail extends Devis {
  client: Client;
  montantTTC: number;
}
