import { SaisieConfiguration, TypeQuestion } from "./configurateur.model";

/** Administration du configurateur (étape C6b) : miroir de src-tauri/src/configurateur/{questions,variables,modeles}.rs. */

/** « article » : le prix de vente de l'article de la réponse (étape G1). */
export type ModePrixReponse = "aucun" | "fixe" | "formule" | "article";
export type CibleCouleur = "teinte" | "interieure" | "exterieure" | "les_deux" | "differentes";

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
  /** Couleur extérieure quand elle diffère de l'intérieure (`cibleCouleur` = « differentes »). */
  couleurExterieure?: string | null;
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
  /** Code de la réponse dans un code de configuration (étape U5), unique dans la question. */
  codeExterne?: string | null;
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
  /** Valeurs standard d'une question nombre (étape U3) ; vide : les limites du tableau de prix. */
  valeursStandard: number[];
  /** Seules les valeurs standard sont acceptées. */
  valeursExactes: boolean;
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

export type ActionRegle = "fixer_reponse" | "visibilite" | "ajouter_article" | "retirer_article" | "bloquer" | "avertir" | "ajuster_prix";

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
  /** Gabarit du code de configuration (étape U5) ; vide : pas de code. */
  gabaritCode?: string | null;
  /** Le code s'imprime sous la ligne des devis et des commandes. */
  imprimerCode?: boolean;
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
  choix_unique: $localize`:Type de question du configurateur:Choix unique`,
  choix_multiple: $localize`:Type de question du configurateur:Choix multiple`,
  nombre: $localize`:Type de question du configurateur:Nombre`,
  texte: $localize`:Type de question du configurateur:Texte`,
  booleen: $localize`:Type de question du configurateur:Oui / non`,
  date: $localize`:Type de question du configurateur:Date`,
  couleur: $localize`:Type de question du configurateur:Couleur`,
  fichier: $localize`:Type de question du configurateur:Fichier`,
};

export const LIBELLES_ACTION: Record<ActionRegle, string> = {
  fixer_reponse: $localize`:Action d'une règle du configurateur:Fixer la réponse`,
  visibilite: $localize`:Action d'une règle du configurateur:Afficher / masquer une question`,
  ajouter_article: $localize`:Action d'une règle du configurateur:Ajouter un article`,
  retirer_article: $localize`:Action d'une règle du configurateur:Retirer un article`,
  bloquer: $localize`:Action d'une règle du configurateur:Bloquer (message)`,
  avertir: $localize`:Action d'une règle du configurateur:Avertir (message)`,
  ajuster_prix: $localize`:Action d'une règle du configurateur:Ajuster le prix`,
};

/** Ouvertures du dessin (g / d : paumelles à gauche / à droite, vu de l'intérieur). */
export const OUVERTURES: { code: string; libelle: string }[] = [
  { code: "fixe", libelle: $localize`:accord avec « ouvrant »|Ouverture d'une fenêtre dans le dessin, châssis qui ne s'ouvre pas:Fixe` },
  { code: "francaise_g", libelle: $localize`:Ouverture d'une fenêtre dans le dessin ; paumelles = charnières, vues de l'intérieur:À la française, paumelles à gauche` },
  { code: "francaise_d", libelle: $localize`:Ouverture d'une fenêtre dans le dessin ; paumelles = charnières, vues de l'intérieur:À la française, paumelles à droite` },
  { code: "oscillo_g", libelle: $localize`:Ouverture d'une fenêtre dans le dessin ; paumelles = charnières, vues de l'intérieur:Oscillo-battant, paumelles à gauche` },
  { code: "oscillo_d", libelle: $localize`:Ouverture d'une fenêtre dans le dessin ; paumelles = charnières, vues de l'intérieur:Oscillo-battant, paumelles à droite` },
  { code: "soufflet", libelle: $localize`:Ouverture d'une fenêtre dans le dessin ; paumelles = charnières, vues de l'intérieur:À soufflet` },
  { code: "basculant", libelle: $localize`:Ouverture d'une fenêtre dans le dessin ; paumelles = charnières, vues de l'intérieur:Basculant` },
  { code: "coulissant_g", libelle: $localize`:Ouverture d'une fenêtre dans le dessin ; paumelles = charnières, vues de l'intérieur:Coulissant vers la droite` },
  { code: "coulissant_d", libelle: $localize`:Ouverture d'une fenêtre dans le dessin ; paumelles = charnières, vues de l'intérieur:Coulissant vers la gauche` },
];

export const REMPLISSAGES: { code: string; libelle: string }[] = [
  { code: "vitrage", libelle: $localize`:Remplissage d'un vantail dans le dessin d'une fenêtre:Vitrage clair` },
  { code: "depoli", libelle: $localize`:Remplissage d'un vantail dans le dessin d'une fenêtre:Vitrage dépoli` },
  { code: "panneau", libelle: $localize`:Remplissage d'un vantail dans le dessin d'une fenêtre:Panneau plein` },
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
  /** Lecture seule : valeurs standard du modèle (la question, sinon le tableau de prix), étape U3. */
  standardsModele: number[];
  exactesModele: boolean;
  /** Propres à l'article ; `null` : celles du modèle. */
  valeursStandard: number[] | null;
  valeursExactes: boolean | null;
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
  /** Lecture du tableau (étape U3) : cote supérieure (« jusqu'à »), inférieure (« à partir de ») ou valeurs exactes. */
  lecture?: LectureGrille;
}

export type LectureGrille = "superieure" | "inferieure" | "exacte";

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
  /** Ce qui diffère entre le fichier et ce qui a été repris de la base (le modèle suit la base). */
  differences: string[];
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

// --- Brouillon, cas de test, publication (étape U2) ----------------------------------------

export type EtatVersion = "en_vigueur" | "programmee" | "ancienne";

/** Version publiée d'un modèle. */
export interface VersionModele {
  id: number;
  numero: number;
  /** AAAA-MM-JJ. */
  dateEffet: string;
  publieLe: string;
  note: string | null;
  /** Republication : la version reprise. */
  sourceNumero: number | null;
  articles: number;
  etat: EtatVersion;
}

export interface PublicationArticle {
  articleId: number;
  code: string;
  designation: string;
  /** Version en vigueur aujourd'hui ; `null` : jamais publié (les devis suivent le brouillon). */
  version: number | null;
  /** Le brouillon diffère de la version en vigueur. */
  modifie: boolean;
}

export interface EtatPublication {
  aujourdhui: string;
  versions: VersionModele[];
  articles: PublicationArticle[];
}

/** Configuration de référence d'un modèle et son prix attendu. */
export interface CasTest {
  id: number;
  articleId: number;
  articleCode: string;
  articleDesignation: string;
  nom: string;
  saisie: SaisieConfiguration;
  /** Millièmes. */
  quantite: number;
  /** Prix catalogue HT unitaire attendu (1/10 000 €). */
  prixAttendu: number;
  modifieLe: string;
}

export interface SaisieCasTest {
  articleId: number;
  nom: string;
  saisie: SaisieConfiguration;
  quantite?: number | null;
}

export type StatutCas = "ok" | "ecart" | "incomplet" | "erreur" | "hors_modele";

export interface ResultatCas {
  casId: number;
  nom: string;
  articleDesignation: string;
  prixAttendu: number;
  prixObtenu: number | null;
  statut: StatutCas;
  message: string | null;
}
