import { TypeQuestion } from "./configurateur.model";

/** Administration du configurateur (étape C6b) : miroir de src-tauri/src/configurateur/{questions,variables,modeles}.rs. */

/** « article » : le prix de vente de l'article de la réponse (étape G1). */
export type ModePrixReponse = "aucun" | "fixe" | "formule" | "article";
export type CibleCouleur = "teinte" | "interieure" | "exterieure" | "les_deux";

export interface PrixReponse {
  mode: ModePrixReponse;
  /** 1/10 000 € HT. */
  prix: number | null;
  /** En euros (largeur, hauteur… en mm). */
  formule: string | null;
}

export interface DessinReponse {
  ouverture: string | null;
  vantaux: number | null;
  couleur: string | null;
  cibleCouleur: CibleCouleur | null;
  remplissage: string | null;
  poignee: string | null;
  croisillonsH: number | null;
  croisillonsV: number | null;
  imposteOuverture: string | null;
}

export interface VariableReponse {
  variableId: number;
  valeur: string;
  code?: string;
}

export interface SaisieReponse {
  id: number | null;
  code: string | null;
  libelle: string;
  description: string | null;
  parDefaut: boolean;
  disponibleSi: string | null;
  articleId: number | null;
  delai: number;
  mediaId: number | null;
  prix: PrixReponse;
  dessin: DessinReponse;
  variables: VariableReponse[];
  /** Quantité (formule, ex. nombre_barrettes) ; vide : 1. */
  quantite: string | null;
  articlesRegles?: number;
}

export interface SaisieQuestion {
  id: number | null;
  code: string | null;
  type: TypeQuestion;
  libelle: string;
  aide: string | null;
  exemple: string | null;
  obligatoire: boolean;
  obligatoireSi: string | null;
  visibleSi: string | null;
  validation: string | null;
  choixMin: number | null;
  choixMax: number | null;
  uniteId: number | null;
  valeurMin: number | null;
  valeurMax: number | null;
  pas: number | null;
  valeurDefaut: string | null;
  imprimerDevis: boolean;
  libelleDevis: string | null;
  /** « Réponses proposées si » : condition lue pour chaque réponse (reponse.<propriété>). */
  reponsesSi: string | null;
  /** Réponses tirées de cette famille du catalogue. */
  familleId: number | null;
  reponses: SaisieReponse[];
}

export interface ModeleUtilisateur {
  id: number;
  code: string;
  nom: string;
}

export interface QuestionDetail extends SaisieQuestion {
  modeles: ModeleUtilisateur[];
  remarques: string[];
}

export interface QuestionResume {
  id: number;
  code: string;
  type: TypeQuestion;
  libelle: string;
  unite: string | null;
  reponses: number;
  modeles: string[];
  /** Famille d'où viennent les réponses. */
  famille: string | null;
}

export interface VariableConfigurateur {
  id: number | null;
  code: string;
  type: "nombre" | "texte" | "booleen" | "date";
  uniteId: number | null;
  valeurDefaut: string | null;
  expression: string | null;
  description: string | null;
  dessin?: boolean;
  reponses?: number;
  articles?: number;
  formules?: number;
}

export interface SaisieEtape {
  genre: "etape";
  id: number | null;
  code: string | null;
  libelle: string;
  description: string | null;
  facultative: boolean;
  questions: number[];
}

export interface SaisieSousProduit {
  genre: "sousProduit";
  id: number | null;
  code: string;
  libelle: string;
  modeleEnfantId: number | null;
  articleId: number | null;
  nombreMin: number;
  nombreMax: number | null;
  expressionNombre: string | null;
}

export type ElementModele = SaisieEtape | SaisieSousProduit;

export type ActionRegle = "fixer_reponse" | "visibilite" | "ajouter_article" | "retirer_article" | "bloquer" | "avertir";

export interface SaisieRegle {
  id: number | null;
  nom: string;
  action: ActionRegle;
  condition: string | null;
  cible: string | null;
  expression: string | null;
  message: string | null;
  actif: boolean;
}

export interface SaisieModele {
  id: number | null;
  code: string | null;
  nom: string;
  texteDevis: string | null;
  dessin: "aucun" | "menuiserie";
  actif: boolean;
  elements: ElementModele[];
  regles: SaisieRegle[];
}

export interface QuestionPlacee {
  id: number;
  code: string;
  libelle: string;
  type: TypeQuestion;
}

export interface ArticleLie {
  id: number;
  code: string;
  designation: string;
}

export interface ModeleDetail extends SaisieModele {
  questions: QuestionPlacee[];
  articles: ArticleLie[];
  parents: ModeleUtilisateur[];
  controleDessin: { libelle: string; ok: boolean }[];
}

export interface ModeleResume {
  id: number;
  code: string;
  nom: string;
  actif: boolean;
  dessin: "aucun" | "menuiserie";
  etapes: number;
  questions: number;
  regles: number;
  articles: ArticleLie[];
  parents: string[];
}

export const LIBELLES_TYPE_QUESTION: Record<TypeQuestion, string> = {
  choix_unique: "Choix unique",
  choix_multiple: "Choix multiple",
  nombre: "Nombre",
  texte: "Texte",
  booleen: "Oui / non",
  date: "Date",
  couleur: "Couleur",
  fichier: "Fichier",
};

export const LIBELLES_ACTION: Record<ActionRegle, string> = {
  fixer_reponse: "Fixer la réponse",
  visibilite: "Afficher / masquer une question",
  ajouter_article: "Ajouter un article",
  retirer_article: "Retirer un article",
  bloquer: "Bloquer (message)",
  avertir: "Avertir (message)",
};

/** Ouvertures du dessin (g / d : paumelles à gauche / à droite, vu de l'intérieur). */
export const OUVERTURES: { code: string; libelle: string }[] = [
  { code: "fixe", libelle: "Fixe" },
  { code: "francaise_g", libelle: "À la française, paumelles à gauche" },
  { code: "francaise_d", libelle: "À la française, paumelles à droite" },
  { code: "oscillo_g", libelle: "Oscillo-battant, paumelles à gauche" },
  { code: "oscillo_d", libelle: "Oscillo-battant, paumelles à droite" },
  { code: "soufflet", libelle: "À soufflet" },
  { code: "basculant", libelle: "Basculant" },
  { code: "coulissant_g", libelle: "Coulissant vers la droite" },
  { code: "coulissant_d", libelle: "Coulissant vers la gauche" },
];

export const REMPLISSAGES: { code: string; libelle: string }[] = [
  { code: "vitrage", libelle: "Vitrage clair" },
  { code: "depoli", libelle: "Vitrage dépoli" },
  { code: "panneau", libelle: "Panneau plein" },
];

// --- Réglages par article, tableau de prix, partage (étape C6b-2) ------------------------
// Miroir de src-tauri/src/configurateur/{reglages,grille,partage}.rs.

export interface ReglageReponse {
  reponseId: number;
  code: string;
  libelle: string;
  /** Proposée quand la liste est limitée. */
  proposee: boolean;
  deSerie: boolean;
  /** Prix propre à l'article ; « aucun » : le prix de la réponse. */
  prix: PrixReponse;
  /** Lecture seule : le prix de la réponse elle-même. */
  prixReponse: PrixReponse;
}

export interface ReglageQuestion {
  questionId: number;
  code: string;
  libelle: string;
  type: TypeQuestion;
  /** « Ouverture », « Vantail › Ouverture » pour un sous-produit. */
  etape: string;
  unite: string | null;
  minQuestion: number | null;
  maxQuestion: number | null;
  defautQuestion: string | null;
  min: number | null;
  max: number | null;
  defaut: string | null;
  liste: boolean;
  reponses: ReglageReponse[];
}

export interface ValeurVariable {
  variableId: number;
  code: string;
  type: string;
  dessin: boolean;
  defaut: string | null;
  valeur: string | null;
}

export interface ReglagesArticle {
  articleId: number;
  designation: string;
  questions: ReglageQuestion[];
  variables: ValeurVariable[];
}

export interface GrilleDimensions {
  questionLargeur: string;
  questionHauteur: string;
  /** Limites « jusqu'à », croissantes. */
  largeurs: number[];
  hauteurs: number[];
  /** Une ligne par hauteur, une colonne par largeur ; 1/10 000 € HT ; vide : sur demande. */
  prix: (number | null)[][];
  formuleCout: string | null;
}

export interface QuestionNombre {
  code: string;
  libelle: string;
  unite: string | null;
}

export interface EtatGrille {
  articleId: number;
  grille: GrilleDimensions;
  existe: boolean;
  questions: QuestionNombre[];
  /** La grille de vente a d'autres conditions : à modifier dans la fiche article. */
  autreGrille: string | null;
}

export interface BilanImportModele {
  modeleId: number;
  modele: string;
  produitIds: number[];
  produits: string[];
  crees: string[];
  repris: string[];
  renommes: string[];
  articlesCrees: number;
  questionsCreees: number;
  modelesCrees: number;
}

export interface BilanExport {
  fichier: string;
  modeles: number;
  questions: number;
  produits: number;
  images: number;
}
