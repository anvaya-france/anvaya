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
}

export interface DemandeConfiguration {
  articleId: number;
  saisie: SaisieConfiguration;
  /** Millièmes. */
  quantite?: number | null;
  clientId?: number | null;
  tarifId?: number | null;
  date?: string | null;
}

export type TypeQuestion = "choix_unique" | "choix_multiple" | "texte" | "nombre" | "booleen" | "date" | "couleur" | "fichier";

export type Visuel =
  | { genre: "image"; mediaId: number }
  | { genre: "ouverture"; ouverture: string }
  | { genre: "vantaux"; nombre: number }
  | { genre: "couleur"; couleur: string };

export interface ReponseEtat {
  code: string;
  libelle: string;
  description: string | null;
  disponible: boolean;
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
  complet: boolean;
  configuration: ConfigurationLigne;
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
  modele: { id: number; code: string; nom: string; dessin: "aucun" | "menuiserie" };
  article: { id: number; code: string; designation: string; unite: string };
  date: string;
  saisie: SaisieConfiguration;
  reponses: ReponseCopie[];
  sousProduits: SousProduitCopie[];
  options: LigneOption[];
  composantsRetires: string[];
  ajouts: AjoutConfiguration[];
  eco: EcoDetail[];
  prixUnitaire: number;
  coutUnitaire: number;
  ecoContribution: number;
  delaiJours: number;
  texte: string;
  description: string[];
  nomenclature: LigneNomenclature[];
  dessin: Dessin | null;
  /** Fichiers joints aux réponses « Fichier » (étape C7b) ; absent des copies plus anciennes. */
  fichiers?: (FichierJoint & { question: string; libelle: string })[];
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
