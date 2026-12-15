/** Opérations sur les prix en masse (étape U6) : types échangés avec le serveur. */

export interface SelectionOperation {
  familleId: number | null;
  articleIds: number[];
  modeleId: number | null;
  condition: string | null;
}

export interface CiblesOperation {
  vente: boolean;
  achat: boolean;
  coefficient: boolean;
  baremes: boolean;
  listes: boolean;
  reponses: boolean;
}

export type ModeCalcul = "pourcent" | "montant" | "formule";
export type Arrondi = "aucun" | "centime" | "dixieme" | "euro" | "fin90";

export interface CalculOperation {
  mode: ModeCalcul;
  valeur: string | null;
  formule: string | null;
  arrondi: Arrondi;
}

export interface SaisieOperation {
  libelle: string;
  selection: SelectionOperation;
  cibles: CiblesOperation;
  calcul: CalculOperation;
  /** AAAA-MM-JJ ; vide : aujourd'hui. */
  dateEffet: string | null;
  publierModeles: boolean;
}

export type GenrePrix = "prix_vente" | "prix_achat" | "prix_fournisseur" | "coefficient" | "bareme" | "grille" | "liste";

export interface LigneOperation {
  genre: GenrePrix;
  objetId: number;
  articleId: number | null;
  libelle: string;
  /** 1/10 000 € HT ; millièmes pour un coefficient. */
  ancien: number;
  nouveau: number;
  etat: "appliquee" | "ignoree" | "annulee" | "gardee" | null;
  motif: string | null;
}

export interface Ecarte {
  libelle: string;
  motif: string;
}

export interface DocumentTouche {
  id: number;
  type: "devis" | "commande_client";
  numero: string | null;
  client: string;
  /** Centimes. */
  ecart: number;
}

export interface ApercuOperation {
  lignes: LigneOperation[];
  nombre: number;
  parGenre: [GenrePrix, number][];
  inchanges: number;
  ecartes: Ecarte[];
  documents: DocumentTouche[];
  modeles: string[];
}

export interface OperationPrix {
  id: number;
  libelle: string;
  selection: SelectionOperation;
  cibles: CiblesOperation;
  calcul: CalculOperation;
  dateEffet: string;
  publierModeles: boolean;
  etat: "programmee" | "appliquee" | "annulee";
  creeLe: string;
  appliqueeLe: string | null;
  annuleeLe: string | null;
  sauvegarde: string | null;
  bilan: {
    appliques?: number;
    ecartes?: number;
    inchanges?: number;
    modeles?: string[];
    publies?: string[];
    refusPublication?: string[];
    /** Opération programmée non appliquée à l'ouverture : quand et pourquoi. */
    echec?: { date: string; motif: string };
  } | null;
  lignes?: LigneOperation[];
}

export interface BilanAnnulation {
  supprimee: boolean;
  retablis: number;
  gardes: LigneOperation[];
  /** Modèles publiés par l'opération, revenus à leurs prix d'avant. */
  republies: string[];
  refus: string[];
}
