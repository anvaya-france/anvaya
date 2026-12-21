import { Injectable } from "@angular/core";

import { appeler, baseDisponible } from "../commande";
import { Apercu } from "./impression.service";

/** Réglages d'un modèle d'impression (`src-tauri/src/impression/modeles.rs`). */
export type PositionLogo = "dessus" | "cote";
export type TailleLogo = "petit" | "moyen" | "grand";
/** Fenêtre de l'enveloppe ; « face » : fenêtre à droite, l'entreprise en face sur la même ligne. */
export type CoteAdresse = "droite" | "gauche" | "face";
export type EnteteTableau = "plein" | "clair" | "filet";
export type Quadrillage = "lignes" | "complet" | "aucun";
export type TailleTexte = "petite" | "normale" | "grande";
export type Marges = "etroites" | "normales" | "larges";
/** Bloc de paiement des factures : filet d'origine ou encadré « Paiement ». */
export type StylePaiement = "filet" | "encadre";

export interface ColonnesModele {
  code: boolean;
  unite: boolean;
  /** Prix unitaire HT. */
  prix: boolean;
  remise: boolean;
  tva: boolean;
}

export type CleTitre = "code" | "designation" | "quantite" | "unite" | "prix" | "remise" | "tva" | "total";
/** Titres des colonnes ; vide : le titre d'origine. */
export type Titres = Partial<Record<CleTitre, string | null>>;

export interface ReglagesModele {
  /** Couleur propre au modèle ; `null` : celle de la charte. */
  couleur: string | null;
  logoPosition: PositionLogo;
  logoTaille: TailleLogo;
  nomEmetteur: boolean;
  titreCouleur: boolean;
  adresse: CoteAdresse;
  enteteTableau: EnteteTableau;
  zebre: boolean;
  quadrillage: Quadrillage;
  colonnes: ColonnesModele;
  titres: Titres;
  tailleTexte: TailleTexte;
  marges: Marges;
  references: boolean;
  signature: boolean;
  pagination: boolean;
  paiement: StylePaiement;
  /** QR code de paiement SEPA (virement) dans le bloc de paiement. */
  paiementQr: boolean;
  /** Échéance, pénalités, indemnité et escompte sous le bloc de paiement. */
  paiementMentions: boolean;
}

/** Les réglages du modèle « Standard » (la mise en page d'origine). */
export const REGLAGES_STANDARD: ReglagesModele = {
  couleur: null,
  logoPosition: "dessus",
  logoTaille: "moyen",
  nomEmetteur: true,
  titreCouleur: true,
  adresse: "droite",
  enteteTableau: "plein",
  zebre: false,
  quadrillage: "lignes",
  colonnes: { code: true, unite: true, prix: true, remise: true, tva: true },
  titres: {},
  tailleTexte: "normale",
  marges: "normales",
  references: true,
  signature: true,
  pagination: true,
  paiement: "filet",
  paiementQr: false,
  paiementMentions: false,
};

export const COULEUR_DEFAUT = "#d97706";

/** Titres d'origine des colonnes. */
export const TITRES_ORIGINE: Record<CleTitre, string> = {
  code: $localize`:Titre de colonne d'un document imprimé:Code`,
  designation: $localize`:Titre de colonne d'un document imprimé:Désignation`,
  quantite: $localize`:Titre de colonne d'un document imprimé, quantité abrégée:Qté`,
  unite: $localize`:Titre de colonne d'un document imprimé:Unité`,
  prix: $localize`:Titre de colonne d'un document imprimé, prix unitaire hors taxes:PU HT`,
  remise: $localize`:remise de prix|Titre de colonne d'un document imprimé, remise abrégée:Rem.`,
  tva: $localize`:Titre de colonne d'un document imprimé:TVA`,
  total: $localize`:Titre de colonne d'un document imprimé:Total HT`,
};

export type TypeDocumentModele =
  | "devis"
  | "commande_client"
  | "bon_livraison"
  | "facture"
  | "avoir"
  | "demande_prix"
  | "commande_fournisseur"
  | "bon_reception";

export const TYPES_MODELE: { type: TypeDocumentModele; libelle: string; pluriel: string; achat: boolean }[] = [
  {
    type: "devis",
    libelle: $localize`:Type de document:Devis`,
    pluriel: $localize`:Type de document, au pluriel et en minuscules, dans une liste:devis`,
    achat: false,
  },
  {
    type: "commande_client",
    libelle: $localize`:Type de document:Commande`,
    pluriel: $localize`:Type de document, au pluriel et en minuscules, dans une liste:commandes`,
    achat: false,
  },
  {
    type: "bon_livraison",
    libelle: $localize`:Type de document:Bon de livraison`,
    pluriel: $localize`:Type de document, au pluriel et en minuscules, dans une liste:bons de livraison`,
    achat: false,
  },
  {
    type: "facture",
    libelle: $localize`:Type de document:Facture`,
    pluriel: $localize`:Type de document, au pluriel et en minuscules, dans une liste:factures`,
    achat: false,
  },
  {
    type: "avoir",
    libelle: $localize`:avoir (document)|Type de document:Avoir`,
    pluriel: $localize`:avoir (document)|Type de document, au pluriel et en minuscules, dans une liste:avoirs`,
    achat: false,
  },
  {
    type: "demande_prix",
    libelle: $localize`:Type de document:Demande de prix`,
    pluriel: $localize`:Type de document, au pluriel et en minuscules, dans une liste:demandes de prix`,
    achat: true,
  },
  {
    type: "commande_fournisseur",
    libelle: $localize`:Type de document:Commande fournisseur`,
    pluriel: $localize`:Type de document, au pluriel et en minuscules, dans une liste:commandes fournisseurs`,
    achat: true,
  },
  {
    type: "bon_reception",
    libelle: $localize`:Type de document:Bon de réception`,
    pluriel: $localize`:Type de document, au pluriel et en minuscules, dans une liste:bons de réception`,
    achat: true,
  },
];

/** Modèle par défaut d'un type de document, entre parenthèses après son nom : « (défaut des devis) ». */
const DEFAUT_DES: Record<TypeDocumentModele, string> = {
  devis: $localize`:Origine du modèle d'impression:défaut des devis`,
  commande_client: $localize`:Origine du modèle d'impression:défaut des commandes`,
  bon_livraison: $localize`:Origine du modèle d'impression:défaut des bons de livraison`,
  facture: $localize`:Origine du modèle d'impression:défaut des factures`,
  avoir: $localize`:avoir (document)|Origine du modèle d'impression:défaut des avoirs`,
  demande_prix: $localize`:Origine du modèle d'impression:défaut des demandes de prix`,
  commande_fournisseur: $localize`:Origine du modèle d'impression:défaut des commandes fournisseurs`,
  bon_reception: $localize`:Origine du modèle d'impression:défaut des bons de réception`,
};

/** Facture et avoir : quantité, prix unitaire, remise et TVA de chaque ligne sont des mentions
 *  obligatoires (CGI, annexe II, art. 242 nonies A) : leurs colonnes restent imprimées. */
export const colonnesImposees = (type: string | null | undefined) => type === "facture" || type === "avoir";

export interface ModeleResume {
  id: number;
  nom: string;
  archive: boolean;
  standard: boolean;
  /** Types de document dont c'est le modèle par défaut. */
  defauts: TypeDocumentModele[];
  /** Documents qui l'ont choisi. */
  documents: number;
}

export interface ModeleImpression extends ModeleResume {
  reglages: ReglagesModele;
}

export interface SaisieModele {
  nom: string;
  reglages: ReglagesModele;
  defauts: TypeDocumentModele[];
}

export interface Label {
  id: number;
  nom: string;
  /** Image affichable (`data:`). */
  image: string;
}

export interface Charte {
  couleur: string;
  textePied: string | null;
  labels: Label[];
}

export interface SaisieCharte {
  couleur: string;
  textePied: string | null;
}

/** Document de vente ou d'achat, client ou fournisseur. */
export type CibleModele = "vente" | "achat" | "client" | "fournisseur";
export type SourceModele = "document" | "client" | "fournisseur" | "defaut" | "standard";

export interface ModeleEffectif {
  id: number;
  nom: string;
  source: SourceModele;
}

export interface ChoixModele {
  /** Modèle choisi ici ; `null` : selon le type de document. */
  choisi: number | null;
  /** Document : le modèle qui s'imprimera, et d'où il vient. */
  effectif: ModeleEffectif | null;
  /** Facture ou avoir émis : son PDF est figé. */
  fige: boolean;
}

export interface DocumentApercu {
  id: number;
  libelle: string;
}

/** « (choisi sur ce document) », « (celui du client) », « (défaut des devis) », « (Standard) ». */
export function origineModele(source: SourceModele, type: string | null): string {
  switch (source) {
    case "document":
      return $localize`:Origine du modèle d'impression:choisi sur ce document`;
    case "client":
      return $localize`:Origine du modèle d'impression:celui du client`;
    case "fournisseur":
      return $localize`:Origine du modèle d'impression:celui du fournisseur`;
    case "defaut":
      return (type && DEFAUT_DES[type as TypeDocumentModele]) || $localize`:Origine du modèle d'impression:défaut des documents`;
    default:
      return $localize`:Origine du modèle d'impression:aucun autre choisi`;
  }
}

/** Accès aux modèles d'impression et à la charte (commandes Rust de `impression::modeles`). */
@Injectable({ providedIn: "root" })
export class ModelesImpressionService {
  readonly disponible = baseDisponible;

  lister = () => appeler<ModeleResume[]>("lister_modeles_impression");
  lire = (id: number) => appeler<ModeleImpression>("lire_modele_impression", { id });
  creer = (nom: string, depuis: number | null = null) => appeler<ModeleImpression>("creer_modele_impression", { nom, depuis });
  enregistrer = (id: number, modele: SaisieModele) => appeler<ModeleImpression>("enregistrer_modele_impression", { id, modele });
  archiver = (id: number, archive: boolean) => appeler<ModeleImpression>("archiver_modele_impression", { id, archive });
  supprimer = (id: number) => appeler<void>("supprimer_modele_impression", { id });

  lireCharte = () => appeler<Charte>("lire_charte_impression");
  enregistrerCharte = (charte: SaisieCharte) => appeler<Charte>("enregistrer_charte_impression", { charte });
  ajouterLabel = (chemin: string) => appeler<Charte>("ajouter_label_charte", { chemin });
  retirerLabel = (id: number) => appeler<Charte>("retirer_label_charte", { id });

  /** Aperçu des réglages en cours d'édition, sur un document (`documentId`) ou sur un exemple. */
  apercu = (reglages: ReglagesModele, charte: SaisieCharte, typeDocument: TypeDocumentModele, documentId: number | null) =>
    appeler<Apercu>("apercu_modele_impression", { reglages, charte, exemple: { typeDocument, documentId } });
  documentsApercu = (typeDocument: TypeDocumentModele) => appeler<DocumentApercu[]>("documents_apercu_modele", { typeDocument });

  lireChoix = (cible: CibleModele, id: number) => appeler<ChoixModele>("lire_choix_modele_impression", { cible, id });
  choisir = (cible: CibleModele, id: number, modele: number | null) => appeler<ChoixModele>("choisir_modele_impression", { cible, id, modele });
}
