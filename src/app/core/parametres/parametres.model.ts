/** Miroir des types Rust (src-tauri/src/parametres/*). */

import { Activite } from "./activite";
import { versDecimaleLocale } from "../i18n/nombres";

export type FormeJuridique = "EI" | "micro" | "EIRL" | "EURL" | "SARL" | "SASU" | "SAS" | "SA" | "SNC" | "SCOP" | "autre";

export interface Societe {
  formeJuridique: FormeJuridique;
  raisonSociale: string;
  nomCommercial: string | null;
  siret: string | null;
  tvaIntracom: string | null;
  codeApe: string | null;
  immatriculation: string | null;
  /** En centimes. */
  capital: number | null;
  adresseLigne1: string | null;
  adresseLigne2: string | null;
  codePostal: string | null;
  ville: string | null;
  pays: string | null;
  telephone: string | null;
  email: string | null;
  siteWeb: string | null;
  regimeTva: "normal" | "franchise";
  /** Activité (étape G2) : mentions des travaux et vocabulaire. */
  activite: Activite;
  /** Métier principal d'une entreprise de travaux (étape G3), code de `lister_metiers`. */
  metier: string | null;
  /** Autres métiers, sans le principal. */
  autresMetiers: string[];
  tvaSurDebits: boolean;
  assuranceNom: string | null;
  assuranceAdresse: string | null;
  assurancePolice: string | null;
  assuranceZone: string | null;
  mediateurNom: string | null;
  mediateurSite: string | null;
  /** Qualifications imprimées au pied des devis et des factures (étape G3). */
  qualifications: Qualification[];
  ics: string | null;
  configuree?: boolean;
  aUnLogo?: boolean;
}

/** Qualification professionnelle (RGE, Qualibat…) ; échue à la date d'un document, elle n'y est pas imprimée. */
export interface Qualification {
  nom: string;
  numero: string | null;
  domaine: string | null;
  /** Date ISO de fin de validité. */
  valideJusquAu: string | null;
}

/** Métier du bâtiment (src-tauri/src/parametres/metiers.rs). */
export interface Metier {
  code: string;
  libelle: string;
  /** Code APE suggéré. */
  codeApe: string | null;
  /** Catalogue de départ présélectionné dans l'assistant. */
  depart: string | null;
  /** Métier d'intervention : « adresse d'intervention » à l'écran. */
  adresseIntervention: boolean;
  /** Texte type de gestion des déchets. */
  dechets: string;
}

export interface MentionManquante {
  champ: string;
  libelle: string;
}

export interface EtatConfiguration {
  configuree: boolean;
  ignoree: boolean;
  nomLegal: string;
  mentionsManquantes: MentionManquante[];
  activite: Activite;
  /** Métier principal (étape G3). */
  metier: string | null;
  /** Métier d'intervention (électricité, plomberie…). */
  intervention: boolean;
  /** « Mes articles » est vide (une société créée avec le catalogue d'une autre l'a déjà, étape 14B). */
  catalogueVide?: boolean;
}

export interface Exercice {
  id: number;
  dateDebut: string;
  dateFin: string;
  cloture: boolean;
  dateCloture: string | null;
}

export interface TauxTva {
  id: number;
  libelle: string;
  /** Centièmes de pourcent. */
  taux: number;
  compteCollecte: string | null;
  compteDeductible: string | null;
  mention: string | null;
  parDefaut: boolean;
  actif: boolean;
  ordre: number;
  utilise: boolean;
  /** Catégorie de TVA de la facture électronique (S, Z, E, AE, K, G, O). */
  categorieTva: string;
  /** Motif d'exonération VATEX (taux à 0 %). */
  codeExoneration: string | null;
}

/** Catégories de TVA de la facture électronique (UNTDID 5305). */
export const CATEGORIES_TVA: Record<string, string> = {
  S: "Taux normal ou réduit",
  Z: "Taux zéro",
  E: "Exonération",
  AE: "Autoliquidation",
  K: "Livraison intracommunautaire",
  G: "Exportation hors UE",
  O: "Hors champ de la TVA",
};

/** Motifs d'exonération VATEX usuels. */
export const MOTIFS_EXONERATION: [string, string][] = [
  ["VATEX-FR-AE", "Autoliquidation (sous-traitance BTP, art. 283-2 nonies du CGI)"],
  ["VATEX-EU-AE", "Autoliquidation"],
  ["VATEX-EU-IC", "Livraison intracommunautaire"],
  ["VATEX-EU-G", "Exportation hors de l'Union européenne"],
  ["VATEX-EU-O", "Hors champ de la TVA"],
  ["VATEX-FR-FRANCHISE", "Franchise en base de TVA (art. 293 B du CGI)"],
  ["VATEX-EU-79-C", "Débours (remboursement de frais)"],
];

export interface SaisieTaux {
  id: number | null;
  libelle: string;
  taux: number;
  compteCollecte: string | null;
  compteDeductible: string | null;
  mention: string | null;
  actif: boolean;
  /** Vide : S pour un taux positif, E pour un taux nul. */
  categorieTva: string | null;
  codeExoneration: string | null;
}

export interface MoyenPaiement {
  code: string;
  libelle: string;
  compte: string | null;
  actif: boolean;
  ordre: number;
}

export interface ConditionPaiement {
  id: number | null;
  libelle: string;
  jours: number;
  finDeMois: boolean;
  jourDuMois: number | null;
  moyen: string | null;
  actif: boolean;
  ordre?: number;
}

export interface Banque {
  id: number | null;
  nom: string;
  domiciliation: string | null;
  iban: string | null;
  bic: string | null;
  compte: string | null;
  journal: string | null;
  parDefaut: boolean;
  actif: boolean;
  /** Format des fichiers de virement SEPA (phase 7D). */
  formatSepa?: "pain.001.001.09" | "pain.001.001.03";
}

export interface Compte {
  numero: string;
  libelle: string;
  classe: number;
  origine: "pcg" | "utilisateur";
  actif: boolean;
  utilise: boolean;
}

export type TypeJournal = "achats" | "ventes" | "banque" | "caisse" | "od" | "an";

export interface Journal {
  code: string;
  libelle: string;
  type: TypeJournal;
  actif: boolean;
}

export interface CompteDefaut {
  cle: string;
  compte: string;
}

export interface ParametresDocuments {
  validiteDevisJours: number;
  /** Centièmes de pourcent. */
  acomptePourcent: number;
  retenueGarantieActive: boolean;
  /** Centièmes de pourcent (5 % au plus). */
  retenueGarantiePourcent: number;
  penalitesRetard: string;
  indemniteRecouvrement: boolean;
  escompte: string;
  mentionsDevis: string;
  mentionsFacture: string;
  conditionsGenerales: string;
  /** Gestion des déchets de chantier, proposée sur chaque nouveau devis. */
  mentionDechets: string;
  conditionClients: number | null;
  conditionFournisseurs: number | null;
  /** Conditions générales imprimées à la fin des devis, commandes, factures. */
  cgvDevis: boolean;
  cgvCommande: boolean;
  cgvFacture: boolean;
  /** Coordonnées bancaires (banque par défaut) sur les factures. */
  ribSurFactures: boolean;
  /** Dessin des produits configurés sous leur ligne, sur les devis et les commandes (étape C7b). */
  dessinConfigures: boolean;
  /** Écart de prix d'achat (centièmes de %) au-delà duquel une facture fournisseur propose la mise à jour ; 0 : toute différence. */
  tolerancePrixAchat: number;
}

export interface Sequence {
  cle: string;
  format: string;
  remiseAZero: "jamais" | "annuelle" | "mensuelle";
  prochain: number;
  periode: string | null;
}

// --- Libellés -------------------------------------------------------------------

export const FORMES_JURIDIQUES: readonly { valeur: FormeJuridique; libelle: string }[] = [
  { valeur: "EI", libelle: "Entreprise individuelle (EI)" },
  { valeur: "micro", libelle: "Micro-entreprise" },
  { valeur: "EIRL", libelle: "EIRL" },
  { valeur: "EURL", libelle: "EURL" },
  { valeur: "SARL", libelle: "SARL" },
  { valeur: "SASU", libelle: "SASU" },
  { valeur: "SAS", libelle: "SAS" },
  { valeur: "SA", libelle: "SA" },
  { valeur: "SNC", libelle: "SNC" },
  { valeur: "SCOP", libelle: "SCOP" },
  { valeur: "autre", libelle: "Autre" },
];

/** Formes de société avec un capital social (miroir de societe.rs). */
export const FORMES_AVEC_CAPITAL: readonly FormeJuridique[] = ["EURL", "SARL", "SASU", "SAS", "SA", "SNC", "SCOP"];

export const estIndividuelle = (forme: FormeJuridique) => forme === "EI" || forme === "micro";

/** Nom à faire figurer sur les documents (miroir de `nom_legal`). */
export function nomLegal(raisonSociale: string, forme: FormeJuridique): string {
  const nom = raisonSociale.trim();
  const deja = nom.split(/\s+/).includes("EI") || nom.includes("entrepreneur individuel");
  return estIndividuelle(forme) && nom && !deja ? `${nom} EI` : nom;
}

export const LIBELLES_SEQUENCES: Record<string, string> = {
  devis: "Devis",
  commande_client: "Commandes clients",
  bon_livraison: "Bons de livraison",
  facture: "Factures",
  avoir: "Avoirs",
  reglement_client: "Règlements clients",
  remise_cheques: "Remises de chèques",
  remboursement_client: "Remboursements clients",
  commande_fournisseur: "Commandes fournisseurs",
  bon_reception: "Bons de réception",
  demande_prix: "Demandes de prix",
  facture_fournisseur: "Factures fournisseurs",
  avoir_fournisseur: "Avoirs fournisseurs",
  paiement_fournisseur: "Paiements fournisseurs",
  virement_sepa: "Virements SEPA",
  relance: "Relances",
  affaire: "Affaires",
  client: "Codes clients",
  fournisseur: "Codes fournisseurs",
  article: "Codes articles",
};

/** Codes de tiers et d'articles (comptes auxiliaires) : jamais remis à zéro. */
export const SEQUENCES_DE_CODES: readonly string[] = ["client", "fournisseur", "article"];

/** Ordre d'affichage des numérotations. */
export const ORDRE_SEQUENCES = Object.keys(LIBELLES_SEQUENCES);

export const GROUPES_COMPTES_DEFAUT: readonly { titre: string; comptes: { cle: string; libelle: string }[] }[] = [
  {
    titre: "Ventes",
    comptes: [
      { cle: "clients", libelle: "Clients" },
      { cle: "vente_produits", libelle: "Ventes de produits finis (fabrication)" },
      { cle: "travaux", libelle: "Travaux (pose)" },
      { cle: "vente_services", libelle: "Prestations de services" },
      { cle: "vente_marchandises", libelle: "Ventes de marchandises" },
      { cle: "port_vente", libelle: "Ports et frais facturés" },
      { cle: "avances_clients", libelle: "Acomptes reçus des clients" },
      { cle: "retenues_garantie", libelle: "Retenues de garantie" },
    ],
  },
  {
    titre: "Achats",
    comptes: [
      { cle: "fournisseurs", libelle: "Fournisseurs" },
      { cle: "achats_matieres", libelle: "Achats de matières premières" },
      { cle: "achats_marchandises", libelle: "Achats de marchandises" },
      { cle: "sous_traitance", libelle: "Sous-traitance" },
      { cle: "port_achat", libelle: "Transports sur achats" },
    ],
  },
  {
    titre: "TVA",
    comptes: [
      { cle: "tva_collectee", libelle: "TVA collectée" },
      { cle: "tva_collectee_attente", libelle: "TVA collectée en attente d'encaissement (services)" },
      { cle: "tva_deductible", libelle: "TVA déductible (biens et services)" },
      { cle: "tva_deductible_attente", libelle: "TVA déductible en attente de paiement (services)" },
      { cle: "tva_immobilisations", libelle: "TVA déductible sur immobilisations" },
      { cle: "tva_intracom", libelle: "TVA due intracommunautaire" },
    ],
  },
  {
    titre: "Trésorerie",
    comptes: [
      { cle: "banque", libelle: "Banque" },
      { cle: "caisse", libelle: "Caisse" },
      { cle: "cheques_a_encaisser", libelle: "Chèques à encaisser" },
      { cle: "ecarts_reglement_charge", libelle: "Écarts de règlement (charge)" },
      { cle: "ecarts_reglement_produit", libelle: "Écarts de règlement (produit)" },
    ],
  },
  {
    titre: "Clôture",
    comptes: [
      { cle: "resultat_benefice", libelle: "Résultat (bénéfice)" },
      { cle: "resultat_perte", libelle: "Résultat (perte)" },
      { cle: "bilan_ouverture", libelle: "Bilan d'ouverture" },
      { cle: "bilan_cloture", libelle: "Bilan de clôture" },
    ],
  },
];

export const LIBELLES_TYPES_JOURNAL: Record<TypeJournal, string> = {
  achats: "Achats",
  ventes: "Ventes",
  banque: "Banque",
  caisse: "Caisse",
  od: "Opérations diverses",
  an: "À-nouveaux",
};

/** Taux en centièmes → « 5,5 % ». */
export const libelleTaux = (taux: number) => `${versDecimaleLocale(String(taux / 100))} %`;
