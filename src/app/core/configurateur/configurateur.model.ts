import { DetailPrix, Marge, StatutArticle } from "../catalogue/catalogue.model";

/** Configurateur (étape C6) : miroir des types de src-tauri/src/configurateur. */

/** Réponse à une question « Fichier » (étape C7b) : le fichier joint, rangé par le serveur. */
export interface FichierReponse {
  fichier: number;
  nom: string;
}

export type ValeurReponse = string | number | boolean | string[] | FichierReponse | null;

/** Fichier joint rangé (réponse « Fichier »). */
export interface FichierJoint {
  fichier: number;
  nom: string;
  typeMime: string;
  /** Octets. */
  taille: number;
}

/** Réponses saisies, par code de question ; sous-produits par emplacement, dans l'ordre. */
export interface SaisieConfiguration {
  reponses: Record<string, ValeurReponse>;
  sousProduits: Record<string, SaisieConfiguration[]>;
  /** Variantes proposées au client (étape U4), sur le produit seulement. */
  variantes?: VarianteSaisie[];
}

/** Au plus cinq variantes par configuration (étape U4). */
export const VARIANTES_MAX = 5;

/** Variante d'une configuration (étape U4) : d'autres réponses, chiffrées à part, hors du total. */
export interface VarianteSaisie {
  nom: string;
  /** Réponses qui changent, par chemin de question (« vitrage », « vantaux[2].ouverture »). */
  reponses: Record<string, ValeurReponse>;
}

/** Une variante chiffrée par le serveur ; montants en 1/10 000 € HT, pour une unité. */
export interface VarianteEtat {
  nom: string;
  /** « Vitrage : Triple vitrage », dans l'ordre de l'assistant. */
  changements: string[];
  /** Vides si la variante ou la configuration retenue est « sur demande ». */
  prixUnitaire: number | null;
  ecartCatalogue: number | null;
  /** Prix net pour le client et son écart ; `null` si l'un est sur demande. */
  prixClient: number | null;
  ecartClient: number | null;
  delaiJours: number;
  ecartDelai: number;
  possible: boolean;
  motif: string | null;
}

export interface DemandeConfiguration {
  articleId: number;
  saisie: SaisieConfiguration;
  /** Millièmes. */
  quantite?: number | null;
  clientId?: number | null;
  tarifId?: number | null;
  date?: string | null;
  /** Le brouillon au lieu de la version publiée (onglet « Essayer » de l'éditeur, étape U2). */
  brouillon?: boolean;
}

/** Version publiée du modèle utilisée par une évaluation (étape U2). */
export interface VersionEtat {
  numero: number;
  dateEffet: string;
}

export type TypeQuestion = "choix_unique" | "choix_multiple" | "texte" | "nombre" | "booleen" | "date" | "couleur" | "fichier";

export type Visuel =
  | { genre: "image"; mediaId: number }
  | { genre: "ouverture"; ouverture: string }
  | { genre: "vantaux"; nombre: number }
  | { genre: "couleur"; couleur: string };

/** Une raison pour laquelle une réponse est grisée (étape U1). */
export interface Motif {
  texte: string;
  /** Formule citée telle quelle : masquée en mode client. */
  technique: boolean;
}

export interface Indisponibilite {
  motifs: Motif[];
}

/** Valeur acceptée proposée sous un nombre refusé (« 64 Go »). */
export interface ValeurProposee {
  valeur: number;
  texte: string;
}

/** Un changement qui rend une réponse possible, ou une valeur acceptée (étape U1). */
export interface Deblocage {
  /** Question à changer. */
  chemin: string;
  valeur: ValeurReponse;
  /** « Largeur : 700 mm ». */
  texte: string;
}

export interface ResultatDeblocage {
  propositions: Deblocage[];
  /** Faux : la recherche s'est arrêtée à sa limite d'essais ou de temps. */
  complet: boolean;
}

export interface ReponseEtat {
  code: string;
  libelle: string;
  description: string | null;
  disponible: boolean;
  /** Pourquoi elle est grisée ; `null` si elle est disponible. */
  indisponibilite: Indisponibilite | null;
  deSerie: boolean;
  /** Plus-value face à la série, 1/10 000 € HT ; vide : pas de prix. */
  surcout: number | null;
  visuel: Visuel | null;
  /** Quantité de la réponse (formule) ; vide : 1. */
  quantite: number | null;
}

export interface QuestionEtat {
  chemin: string;
  code: string;
  type: TypeQuestion;
  libelle: string;
  aide: string | null;
  exemple: string | null;
  obligatoire: boolean;
  valeur: ValeurReponse;
  fixeePar: string | null;
  unite: string | null;
  min: number | null;
  max: number | null;
  pas: number | null;
  choixMin: number | null;
  choixMax: number | null;
  reponses: ReponseEtat[];
  erreur: string | null;
  /** Nombre refusé par ses bornes ou son pas : les valeurs acceptées les plus proches. */
  propositions: ValeurProposee[];
  /** Valeurs standard d'une question nombre, croissantes (étape U3). */
  standards: number[];
  /** Seules les valeurs standard sont acceptées. */
  exactes: boolean;
  /** La valeur retenue n'est pas une valeur standard. */
  horsStandard: boolean;
}

export interface InstanceEtat {
  chemin: string;
  libelle: string;
  questions: QuestionEtat[];
}

export interface EtapeEtat {
  code: string;
  libelle: string;
  description: string | null;
  facultative: boolean;
  complete: boolean;
  questions: QuestionEtat[];
  emplacement: { code: string; nombre: number; instances: InstanceEtat[] } | null;
}

export interface LigneOption {
  libelle: string;
  montant: number;
}

export interface LigneNomenclature {
  articleId: number;
  code: string;
  designation: string;
  unite: string;
  /** Millièmes. */
  quantite: number;
  origine: string;
}

export interface Zone {
  hauteur: number;
  ouverture: string;
  remplissage: string;
}

export interface Vantail {
  largeur: number;
  ouverture: string;
  remplissage: string;
  croisillonsH: number;
  croisillonsV: number;
  chemin: string | null;
}

export interface Dessin {
  largeur: number;
  hauteur: number;
  couleurInterieure: string;
  couleurExterieure: string;
  imposte: Zone | null;
  allege: Zone | null;
  vantaux: Vantail[];
  poignee: string;
}

/** Éco-contribution par filière, pour une unité du produit (1/10 000 € HT). */
export interface EcoDetail {
  filiere: string;
  code: string | null;
  libelle: string | null;
  montant: number;
}

/** Article ajouté par une règle (pose…) : hors du prix, une sous-ligne du devis (étape C7a). */
export interface AjoutConfiguration {
  articleId: number;
  code: string;
  designation: string;
  unite: string;
  /** Millièmes, pour une unité du produit. */
  quantite: number;
  /** Prix catalogue HT unitaire (1/10 000 €). */
  prixUnitaire: number;
  regles: string[];
}

export interface PrixConfiguration {
  base: number | null;
  options: LigneOption[];
  prixUnitaire: number;
  surDemande: boolean;
  coutUnitaire: number;
  marge: Marge;
  ecoContribution: number;
  eco: EcoDetail[];
  ajouts: AjoutConfiguration[];
}

export interface EtatConfiguration {
  article: { id: number; code: string; designation: string; unite: string };
  modele: { id: number; code: string; nom: string; dessin: "aucun" | "menuiserie" };
  etapes: EtapeEtat[];
  erreurs: { chemin: string; message: string }[];
  blocages: string[];
  avertissements: string[];
  notices: string[];
  anomalies: string[];
  prix: PrixConfiguration;
  propose: DetailPrix | null;
  delaiJours: number;
  texte: string;
  description: string[];
  nomenclature: LigneNomenclature[];
  dessin: Dessin | null;
  dessinAbsent: string | null;
  /** Modèle sans dessin : la photo principale de l'article (média), s'il en a une. */
  photo: number | null;
  complet: boolean;
  configuration: ConfigurationLigne;
  /** Version publiée utilisée ; `null` : ce qui est enregistré (brouillon, ou jamais publié). */
  version: VersionEtat | null;
  brouillon: boolean;
  /** Variantes de la saisie, chiffrées (étape U4), dans le même ordre. */
  variantes: VarianteEtat[];
  /** Code de configuration écrit par le gabarit du modèle (étape U5) ; `null` sans gabarit, ou
   *  quand il ne s'écrit pas (`codeAbsent` dit pourquoi). */
  code: string | null;
  codeAbsent: string | null;
}

/** Un code de configuration relu (étape U5) : l'article et ses réponses. */
export interface CodeLu {
  articleId: number;
  code: string;
  designation: string;
  saisie: SaisieConfiguration;
}

export interface ReponseCopie {
  question: string;
  libelle: string;
  valeur: ValeurReponse;
  texte: string | null;
}

export interface SousProduitCopie {
  code: string;
  libelle: string;
  instances: { libelle: string; reponses: ReponseCopie[]; sousProduits: SousProduitCopie[] }[];
}

/**
 * Copie de la configuration gardée par une ligne de document (étape C7a, version 1) : de quoi
 * la relire sans le modèle et rouvrir l'assistant (`saisie`). Jamais recalculée.
 */
export interface ConfigurationLigne {
  version: 1;
  /** `version` : la version publiée du modèle (étape U2) ; absente des copies plus anciennes. */
  modele: { id: number; code: string; nom: string; dessin: "aucun" | "menuiserie"; version?: VersionEtat | null };
  article: { id: number; code: string; designation: string; unite: string };
  date: string;
  saisie: SaisieConfiguration;
  reponses: ReponseCopie[];
  sousProduits: SousProduitCopie[];
  options: LigneOption[];
  composantsRetires: string[];
  ajouts: AjoutConfiguration[];
  /** Prix proposé pour la ligne quand elle a été configurée (1/10 000 €, centièmes de %) ;
   *  absent des copies plus anciennes. */
  prixLigne?: { prixUnitaire: number; remise: number };
  eco: EcoDetail[];
  prixUnitaire: number;
  coutUnitaire: number;
  ecoContribution: number;
  delaiJours: number;
  texte: string;
  description: string[];
  nomenclature: LigneNomenclature[];
  dessin: Dessin | null;
  /** Photo de l'article (modèle sans dessin) ; absente des copies plus anciennes. */
  photo?: number | null;
  /** Fichiers joints aux réponses « Fichier » (étape C7b) ; absent des copies plus anciennes. */
  fichiers?: (FichierJoint & { question: string; libelle: string })[];
  /** Variantes proposées (étape U4) ; absentes des copies plus anciennes. */
  variantes?: VarianteEtat[];
  /** « Sur demande » : `prixUnitaire` ne vaut rien (absent des copies plus anciennes). */
  surDemande?: boolean;
  /** Code de configuration (étape U5), et s'il s'imprime ; absents des copies plus anciennes. */
  code?: string | null;
  codeImprime?: boolean;
}

export interface ProduitConfigurable {
  articleId: number;
  code: string;
  designation: string;
  statut: StatutArticle;
  modeleId: number;
  modeleCode: string;
  modeleNom: string;
  modeleActif: boolean;
  etapes: number;
  questions: number;
  /** Version publiée en vigueur ; `null` : jamais publié (étape U2). */
  version: number | null;
}

export interface BilanExemple {
  articleId: number;
  articlesCrees: number;
  questions: number;
  modeles: number;
}

/** Exemples installables (étape G1). */
export type Exemple = "fenetre" | "pc" | "velo";

export interface ExempleDisponible {
  exemple: Exemple;
  nom: string;
  installe: boolean;
}
