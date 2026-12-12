export type TypeColonne = "texte" | "nombre" | "montant" | "date" | "statut";

/** Valeur brute d'une cellule : texte, nombre (montants en euros), date ISO ou vide. */
export type ValeurCellule = string | number | null | undefined;

export interface ColonneListe<T> {
  id: string;
  libelle: string;
  /** `texte` par défaut. */
  type?: TypeColonne;
  /** Valeur utilisée pour trier, filtrer, totaliser et exporter. */
  valeur: (ligne: T) => ValeurCellule;
  /** Texte affiché, cherché et exporté s'il diffère de la valeur (libellé d'un statut…). */
  texte?: (ligne: T) => string;
  /** Texte supplémentaire trouvé par la recherche (ex. contact affiché sous le nom). */
  recherche?: (ligne: T) => string | null | undefined;
  /** Affichée par défaut (vrai si absent). */
  visible?: boolean;
  /** Peut être masquée par l'utilisateur (vrai si absent). */
  masquable?: boolean;
  /** Total affiché en pied de liste (colonnes nombre / montant). */
  total?: boolean;
  /** Classe de largeur Tailwind, ex. `w-32`. */
  largeur?: string;
  /** Décimales maximales d'un montant (2 par défaut ; 4 pour un prix unitaire). */
  decimales?: number;
}

/** Onglet de filtre rapide au-dessus de la liste (ex. types de client). */
export interface FiltreRapide<T> {
  id: string;
  libelle: string;
  filtre: (ligne: T) => boolean;
}

export type Operateur = "contient" | "ne_contient_pas" | "egal" | "different" | "inf" | "sup" | "vide" | "non_vide";

/** Critère de recherche avancée : colonne + opérateur + valeur. */
export interface Critere {
  colonne: string;
  operateur: Operateur;
  valeur: string;
}

export type CodePeriode =
  | "toutes"
  | "mois"
  | "mois_dernier"
  | "trimestre"
  | "annee"
  | "annee_derniere"
  | "personnalisee";

export interface Periode {
  code: CodePeriode;
  /** Bornes incluses, `AAAA-MM-JJ` (période personnalisée). */
  du?: string;
  au?: string;
}

export interface Tri {
  colonne: string;
  sens: "asc" | "desc";
}

/** Réglages de la liste conservés dans les préférences. */
export interface PreferencesListe {
  masquees?: string[];
  affichees?: string[];
  tri?: Tri | null;
}
