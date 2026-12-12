/** Catalogues fournisseurs et import de leurs tarifs (src-tauri/src/catalogue/catalogues.rs, import/). */

import type { Marge, ModePrix } from "./catalogue.model";

export interface ImportCatalogue {
  id: number;
  date: string;
  fichier: string;
  format: FormatFichier;
  fabdis: string | null;
  partiel: boolean;
  lignes: number;
  crees: number;
  modifies: number;
  inchanges: number;
  reactives: number;
  archives: number;
  erreurs: number;
  famillesCreees: number;
  sauvegarde: string | null;
}

/** Famille du catalogue propre dont un article importé prend les réglages. */
export interface FamilleLiee {
  id: number;
  chemin: string;
  /** Famille du fournisseur qui porte le lien ; vide : le catalogue entier. */
  depuis: string | null;
}

export type OrigineRemise = { type: "famille"; id: number; chemin: string } | { type: "catalogue" } | { type: "aucune" };

export interface CatalogueFournisseur {
  id: number;
  code: string;
  nom: string;
  fournisseurId: number;
  fournisseurNom: string;
  actif: boolean;
  /** Remise du catalogue entier (centièmes de %). */
  remise: number | null;
  familleLiee: FamilleLiee | null;
  articles: number;
  archives: number;
  familles: number;
  dernierImport: ImportCatalogue | null;
  creeLe: string;
  modifieLe: string;
}

export interface SaisieCatalogue {
  id?: number | null;
  code?: string | null;
  nom: string;
  fournisseurId?: number | null;
  actif: boolean;
}

export interface FamilleCatalogue {
  id: number;
  parentId: number | null;
  code: string;
  nom: string;
  actif: boolean;
  articles: number;
  remise: number | null;
  remiseEffective: number;
  origineRemise: OrigineRemise;
  familleLieeId: number | null;
  familleLiee: FamilleLiee | null;
}

/** Réglage d'une famille, ou du catalogue entier (`familleId` vide). */
export interface ReglageFamille {
  familleId: number | null;
  remise: number | null;
  familleLieeId: number | null;
}

export interface PrixFournisseur {
  /** 1/10 000 € HT. */
  prixPublic: number | null;
  remise: number;
  origineRemise: OrigineRemise;
  cout: number;
  mode: ModePrix;
  coefficient: number | null;
  familleLiee: FamilleLiee | null;
  prixVente: number;
  surDemande: boolean;
  marge: Marge;
  tauxTvaId: number | null;
  origineTva: "famille_liee" | "fichier" | "aucune";
}

export type EtatArticleImporte = "actif" | "fin_de_vie" | "arrete";

export interface ArticleFournisseur {
  id: number;
  code: string;
  designation: string;
  familleId: number | null;
  famille: string | null;
  unite: string;
  marque: string | null;
  ean: string | null;
  etat: EtatArticleImporte;
  archive: boolean;
  prix: PrixFournisseur;
}

export interface PageArticles {
  articles: ArticleFournisseur[];
  total: number;
  page: number;
  taille: number;
}

export type TriArticles = "code" | "designation" | "prix_public";

export interface RechercheArticles {
  texte: string;
  familleId: number | null;
  sansFamille: boolean;
  inclureArchives: boolean;
  tri: TriArticles;
  decroissant: boolean;
  page: number;
  taille: number;
}

export interface FicheArticleFournisseur extends ArticleFournisseur {
  catalogueId: number;
  catalogue: string;
  fournisseurId: number;
  fournisseur: string;
  description: string | null;
  referenceFabricant: string | null;
  prixFichier: number | null;
  quantitePrix: number;
  datePrix: string | null;
  tauxTva: string | null;
  compteVente: string | null;
  compteAchat: string | null;
  origineComptes: string | null;
  modifieLe: string;
  /** Ouvrages de « Mes articles » qui l'utilisent (étape C5b). */
  utiliseDans: OuvrageUtilisateur[];
}

export interface OuvrageUtilisateur {
  id: number;
  code: string;
  designation: string;
  /** Millièmes. */
  quantite: number;
  statut: "actif" | "brouillon" | "archive";
}

/** Article d'un catalogue fournisseur proposé à la saisie d'une ligne ou d'un composant (étape C5b). */
export interface ArticleProposable {
  id: number;
  code: string;
  designation: string;
  unite: string;
  catalogueId: number;
  catalogue: string;
  /** 1/10 000 € HT. */
  prixVente: number;
  cout: number;
  surDemande: boolean;
  /** Centièmes de % (famille liée, sinon fichier) ; vide : selon la règle du document. */
  tauxTva: number | null;
  nature: "fourniture";
}

// --- Import --------------------------------------------------------------------------

export type FormatFichier = "csv" | "xlsx" | "xls";
export type Encodage = "utf8" | "utf16_le" | "utf16_be" | "windows1252";

export type Champ =
  | "reference"
  | "designation"
  | "description"
  | "prix"
  | "quantite_prix"
  | "unite"
  | "ean"
  | "tva"
  | "famille1"
  | "libelle_famille1"
  | "famille2"
  | "libelle_famille2"
  | "famille3"
  | "libelle_famille3"
  | "marque"
  | "reference_fabricant"
  | "date_prix"
  | "etat";

export interface Lecture {
  feuille?: string | null;
  encodage?: Encodage | null;
  separateur?: string | null;
  ligneEntete?: number | null;
  virguleDecimale?: boolean | null;
}

export interface ReglagesImport {
  lecture: Lecture;
  /** Champ → intitulés de colonnes (le premier renseigné l'emporte). */
  colonnes: Partial<Record<Champ, string[]>>;
  /** Unité du fichier (majuscules) → unité. */
  unites: Record<string, number>;
  /** Taux du fichier (centièmes, en texte) → taux, ou null : sans TVA. */
  tva: Record<string, number | null>;
  uniteDefaut: number | null;
}

export interface InfosFichier {
  nom: string;
  format: FormatFichier;
  fabdis: string | null;
  feuilles: string[];
  feuille: string | null;
  encodage: Encodage | null;
  separateur: string | null;
  virguleDecimale: boolean;
  ligneEntete: number;
  intitules: string[];
  apercu: string[][];
  exemples: Record<string, string[]>;
  reglages: ReglagesImport;
  memorisee: boolean;
}

export interface CompteursImport {
  lignes: number;
  crees: number;
  modifies: number;
  inchanges: number;
  reactives: number;
  archives: number;
  arretes: number;
  famillesCreees: number;
  sansPrix: number;
  prixArrondis: number;
  erreurs: number;
  avertissements: number;
  actifsAvant: number;
}

export interface ErreurLigne {
  ligne: number;
  colonne: string | null;
  valeur: string | null;
  message: string;
  bloquante: boolean;
}

export interface Inconnue {
  cle: string;
  valeur: string;
  lignes: number;
}

export interface ExempleImport {
  ligne: number;
  reference: string;
  designation: string;
  action: "creation" | "modification" | "reactivation" | "inchange" | "ignore";
  ancienPrix: number | null;
  nouveauPrix: number | null;
}

export interface ApercuImport {
  compteurs: CompteursImport;
  erreurs: ErreurLigne[];
  erreursTotal: number;
  unitesInconnues: Inconnue[];
  tvaInconnues: Inconnue[];
  exemples: ExempleImport[];
  /** Ouvrages de « Mes articles » dont un composant sera archivé. */
  ouvragesTouches: OuvrageTouche[];
  blocage: string | null;
  fabdis: string | null;
  signature: string;
}

export interface BilanImport {
  compteurs: CompteursImport;
  import: ImportCatalogue;
  ouvragesTouches: OuvrageTouche[];
}

/** Ouvrage dont un composant (article du catalogue) est archivé par l'import. */
export interface OuvrageTouche {
  ouvrageId: number;
  ouvrage: string;
  designation: string;
  /** Code du composant. */
  composant: string;
}
