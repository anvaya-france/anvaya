import { Injectable } from "@angular/core";

import { appeler, baseDisponible } from "../commande";
import { Apercu } from "./impression.service";

/** Réglages d'un modèle d'impression (`src-tauri/src/impression/modeles.rs`). */
export type PositionLogo = "dessus" | "cote";
export type TailleLogo = "petit" | "moyen" | "grand";
export type CoteAdresse = "droite" | "gauche";
export type EnteteTableau = "plein" | "clair" | "filet";
export type Quadrillage = "lignes" | "complet" | "aucun";
export type TailleTexte = "petite" | "normale" | "grande";
export type Marges = "etroites" | "normales" | "larges";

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
};

export const COULEUR_DEFAUT = "#d97706";

/** Titres d'origine des colonnes. */
export const TITRES_ORIGINE: Record<CleTitre, string> = {
  code: "Code",
  designation: "Désignation",
  quantite: "Qté",
  unite: "Unité",
  prix: "PU HT",
  remise: "Rem.",
  tva: "TVA",
  total: "Total HT",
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
  { type: "devis", libelle: "Devis", pluriel: "devis", achat: false },
  { type: "commande_client", libelle: "Commande", pluriel: "commandes", achat: false },
  { type: "bon_livraison", libelle: "Bon de livraison", pluriel: "bons de livraison", achat: false },
  { type: "facture", libelle: "Facture", pluriel: "factures", achat: false },
  { type: "avoir", libelle: "Avoir", pluriel: "avoirs", achat: false },
  { type: "demande_prix", libelle: "Demande de prix", pluriel: "demandes de prix", achat: true },
  { type: "commande_fournisseur", libelle: "Commande fournisseur", pluriel: "commandes fournisseurs", achat: true },
  { type: "bon_reception", libelle: "Bon de réception", pluriel: "bons de réception", achat: true },
];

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
  const pluriel = TYPES_MODELE.find((t) => t.type === type)?.pluriel ?? "documents";
  switch (source) {
    case "document":
      return "choisi sur ce document";
    case "client":
      return "celui du client";
    case "fournisseur":
      return "celui du fournisseur";
    case "defaut":
      return `défaut des ${pluriel}`;
    default:
      return "aucun autre choisi";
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
