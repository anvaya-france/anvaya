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
  /** Libellé français : le champ du formulaire. */
  libelle: string;
  /** Libellé dans la langue de l'interface (listes, choix) : sa traduction si elle existe. */
  libelleAffiche?: string;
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
  S: $localize`:Catégorie de TVA de la facture électronique:Taux normal ou réduit`,
  Z: $localize`:Catégorie de TVA de la facture électronique:Taux zéro`,
  E: $localize`:Catégorie de TVA de la facture électronique:Exonération`,
  AE: $localize`:Catégorie de TVA de la facture électronique:Autoliquidation`,
  K: $localize`:Catégorie de TVA de la facture électronique:Livraison intracommunautaire`,
  G: $localize`:Catégorie de TVA de la facture électronique:Exportation hors UE`,
  O: $localize`:Catégorie de TVA de la facture électronique:Hors champ de la TVA`,
};

/** Motifs d'exonération VATEX usuels. */
export const MOTIFS_EXONERATION: [string, string][] = [
  ["VATEX-FR-AE", $localize`:Motif d'exonération de TVA de la facture électronique:Autoliquidation (sous-traitance BTP, art. 283-2 nonies du CGI)`],
  ["VATEX-EU-AE", $localize`:Motif d'exonération de TVA de la facture électronique:Autoliquidation`],
  ["VATEX-EU-IC", $localize`:Motif d'exonération de TVA de la facture électronique:Livraison intracommunautaire`],
  ["VATEX-EU-G", $localize`:Motif d'exonération de TVA de la facture électronique:Exportation hors de l'Union européenne`],
  ["VATEX-EU-O", $localize`:Motif d'exonération de TVA de la facture électronique:Hors champ de la TVA`],
  ["VATEX-FR-FRANCHISE", $localize`:Motif d'exonération de TVA de la facture électronique:Franchise en base de TVA (art. 293 B du CGI)`],
  ["VATEX-EU-79-C", $localize`:Motif d'exonération de TVA de la facture électronique:Débours (remboursement de frais)`],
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
  /** Libellé français : le champ du formulaire. */
  libelle: string;
  /** Libellé dans la langue de l'interface (listes, choix) : sa traduction si elle existe. */
  libelleAffiche?: string;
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
  { valeur: "EI", libelle: $localize`:Forme juridique, le sigle entre parenthèses reste:Entreprise individuelle (EI)` },
  { valeur: "micro", libelle: $localize`:Forme juridique:Micro-entreprise` },
  { valeur: "EIRL", libelle: "EIRL" },
  { valeur: "EURL", libelle: "EURL" },
  { valeur: "SARL", libelle: "SARL" },
  { valeur: "SASU", libelle: "SASU" },
  { valeur: "SAS", libelle: "SAS" },
  { valeur: "SA", libelle: "SA" },
  { valeur: "SNC", libelle: "SNC" },
  { valeur: "SCOP", libelle: "SCOP" },
  { valeur: "autre", libelle: $localize`:Forme juridique:Autre` },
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
  devis: $localize`:forme au pluriel|Numérotation d'un type de document ou de code:Devis`,
  commande_client: $localize`:Numérotation d'un type de document ou de code:Commandes clients`,
  bon_livraison: $localize`:Numérotation d'un type de document ou de code:Bons de livraison`,
  facture: $localize`:Numérotation d'un type de document ou de code:Factures`,
  avoir: $localize`:avoir (document)|Numérotation d'un type de document ou de code:Avoirs`,
  reglement_client: $localize`:règlement client|Numérotation d'un type de document ou de code:Règlements clients`,
  remise_cheques: $localize`:remise bancaire|Numérotation d'un type de document ou de code:Remises de chèques`,
  remboursement_client: $localize`:Numérotation d'un type de document ou de code:Remboursements clients`,
  commande_fournisseur: $localize`:Numérotation d'un type de document ou de code:Commandes fournisseurs`,
  bon_reception: $localize`:Numérotation d'un type de document ou de code:Bons de réception`,
  demande_prix: $localize`:Numérotation d'un type de document ou de code:Demandes de prix`,
  facture_fournisseur: $localize`:Numérotation d'un type de document ou de code:Factures fournisseurs`,
  avoir_fournisseur: $localize`:avoir (document)|Numérotation d'un type de document ou de code:Avoirs fournisseurs`,
  paiement_fournisseur: $localize`:Numérotation d'un type de document ou de code:Paiements fournisseurs`,
  virement_sepa: $localize`:Numérotation d'un type de document ou de code:Virements SEPA`,
  relance: $localize`:Numérotation d'un type de document ou de code:Relances`,
  affaire: $localize`:Numérotation d'un type de document ou de code:Affaires`,
  client: $localize`:Numérotation d'un type de document ou de code:Codes clients`,
  fournisseur: $localize`:Numérotation d'un type de document ou de code:Codes fournisseurs`,
  article: $localize`:Numérotation d'un type de document ou de code:Codes articles`,
};

/** Codes de tiers et d'articles (comptes auxiliaires) : jamais remis à zéro. */
export const SEQUENCES_DE_CODES: readonly string[] = ["client", "fournisseur", "article"];

/** Ordre d'affichage des numérotations. */
export const ORDRE_SEQUENCES = Object.keys(LIBELLES_SEQUENCES);

export const GROUPES_COMPTES_DEFAUT: readonly { titre: string; comptes: { cle: string; libelle: string }[] }[] = [
  {
    titre: $localize`:Groupe des comptes par défaut:Ventes`,
    comptes: [
      { cle: "clients", libelle: $localize`:Compte comptable par défaut:Clients` },
      { cle: "vente_produits", libelle: $localize`:Compte comptable par défaut:Ventes de produits finis (fabrication)` },
      { cle: "travaux", libelle: $localize`:Compte comptable par défaut:Travaux (pose)` },
      { cle: "vente_services", libelle: $localize`:Compte comptable par défaut:Prestations de services` },
      { cle: "vente_marchandises", libelle: $localize`:Compte comptable par défaut:Ventes de marchandises` },
      { cle: "port_vente", libelle: $localize`:Compte comptable par défaut:Ports et frais facturés` },
      { cle: "avances_clients", libelle: $localize`:Compte comptable par défaut:Acomptes reçus des clients` },
      { cle: "retenues_garantie", libelle: $localize`:Compte comptable par défaut:Retenues de garantie` },
    ],
  },
  {
    titre: $localize`:Groupe des comptes par défaut:Achats`,
    comptes: [
      { cle: "fournisseurs", libelle: $localize`:Compte comptable par défaut:Fournisseurs` },
      { cle: "effets_a_payer", libelle: $localize`:Compte comptable par défaut, traites et LCR à payer aux fournisseurs:Effets à payer` },
      { cle: "achats_matieres", libelle: $localize`:Compte comptable par défaut:Achats de matières premières` },
      { cle: "achats_marchandises", libelle: $localize`:Compte comptable par défaut:Achats de marchandises` },
      { cle: "sous_traitance", libelle: $localize`:Compte comptable par défaut:Sous-traitance` },
      { cle: "port_achat", libelle: $localize`:Compte comptable par défaut:Transports sur achats` },
    ],
  },
  {
    titre: $localize`:Groupe des comptes par défaut:TVA`,
    comptes: [
      { cle: "tva_collectee", libelle: $localize`:Compte comptable par défaut:TVA collectée` },
      { cle: "tva_collectee_attente", libelle: $localize`:Compte comptable par défaut:TVA collectée en attente d'encaissement (services)` },
      { cle: "tva_deductible", libelle: $localize`:Compte comptable par défaut:TVA déductible (biens et services)` },
      { cle: "tva_deductible_attente", libelle: $localize`:Compte comptable par défaut:TVA déductible en attente de paiement (services)` },
      { cle: "tva_immobilisations", libelle: $localize`:Compte comptable par défaut:TVA déductible sur immobilisations` },
      { cle: "tva_intracom", libelle: $localize`:Compte comptable par défaut:TVA due intracommunautaire` },
      { cle: "tva_autoliquidee", libelle: $localize`:Compte comptable par défaut, TVA due sur les achats en autoliquidation:TVA autoliquidée` },
    ],
  },
  {
    titre: $localize`:Groupe des comptes par défaut:Trésorerie`,
    comptes: [
      { cle: "banque", libelle: $localize`:Compte comptable par défaut:Banque` },
      { cle: "caisse", libelle: $localize`:Compte comptable par défaut:Caisse` },
      { cle: "cheques_a_encaisser", libelle: $localize`:Compte comptable par défaut:Chèques à encaisser` },
      { cle: "ecarts_reglement_charge", libelle: $localize`:Compte comptable par défaut:Écarts de règlement (charge)` },
      { cle: "ecarts_reglement_produit", libelle: $localize`:Compte comptable par défaut:Écarts de règlement (produit)` },
    ],
  },
  {
    titre: $localize`:clôture de l'exercice|Groupe des comptes par défaut:Clôture`,
    comptes: [
      { cle: "resultat_benefice", libelle: $localize`:Compte comptable par défaut:Résultat (bénéfice)` },
      { cle: "resultat_perte", libelle: $localize`:Compte comptable par défaut:Résultat (perte)` },
      { cle: "bilan_ouverture", libelle: $localize`:Compte comptable par défaut:Bilan d'ouverture` },
      { cle: "bilan_cloture", libelle: $localize`:clôture de l'exercice|Compte comptable par défaut:Bilan de clôture` },
    ],
  },
];

export const LIBELLES_TYPES_JOURNAL: Record<TypeJournal, string> = {
  achats: $localize`:Type de journal comptable:Achats`,
  ventes: $localize`:Type de journal comptable:Ventes`,
  banque: $localize`:Type de journal comptable:Banque`,
  caisse: $localize`:Type de journal comptable:Caisse`,
  od: $localize`:Type de journal comptable:Opérations diverses`,
  an: $localize`:Type de journal comptable:À-nouveaux`,
};

/** Taux en centièmes → « 5,5 % ». */
export const libelleTaux = (taux: number) => $localize`:Taux de TVA en pourcentage:${versDecimaleLocale(String(taux / 100))}:taux: %`;
