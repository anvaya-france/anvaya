/**
 * Documents de vente (devis, commandes, bons de livraison, factures, avoirs) :
 * miroir des types de src-tauri/src/ventes/model.rs.
 * Unités : quantités en millièmes, prix en 1/10 000 €, pourcentages en centièmes, montants en centimes.
 */
import { RemiseGlobale, TypeLigne } from "../calcul/calcul";
import { AssociationArticle, OriginePrix } from "../catalogue/catalogue.model";
import { TypeClient } from "../clients/client.model";
import { ConfigurationLigne, SaisieConfiguration } from "../configurateur/configurateur.model";
import type { AcompteRecu, CreditAvoir, PaiementDocument, PaiementResume } from "../reglements/reglements.model";

export type TypeDocument = "devis" | "commande_client" | "bon_livraison" | "facture" | "avoir";
export type Etat = "en_cours" | "en_attente" | "accepte" | "refuse" | "cloturee" | "annulee" | "brouillon" | "valide" | "emis";
/** État affiché : l'état enregistré, ou « expire » (devis en attente après sa date de validité). */
export type EtatAffiche = Etat | "expire";
export type NatureFacture = "standard" | "acompte" | "situation" | "solde";
export type Action =
  | "modifier"
  | "finaliser"
  | "accepter"
  | "refuser"
  | "reouvrir"
  | "supprimer"
  | "dupliquer"
  | "creer_commande"
  | "creer_livraison"
  | "valider"
  | "devalider"
  | "cloturer"
  | "annuler"
  | "emettre"
  | "facturer"
  | "facturer_acompte"
  | "facturer_situation"
  | "facturer_solde"
  | "creer_avoir"
  | "envoyer_email"
  | "envoyer_pdp"
  | "encaisser"
  | "encaisser_acompte";
export type NatureAvoir = "annulation" | "partiel";
/** Avancement des livraisons d'une commande. */
export type EtatLivraison = "aucune" | "partielle" | "complete" | "sans_objet";
/**
 * Circuit d'une facture ou d'un avoir dans la facturation électronique (phase 12,
 * docs/facture-electronique.md) : par la plateforme agréée (`b2b`, `b2g`), sinon e-reporting.
 */
export type CircuitFacture = "b2b" | "b2g" | "b2c" | "international";
/**
 * Où en est une facture émise auprès de la plateforme agréée. `avoir_interne` : avoir d'annulation
 * d'une facture refusée ou rejetée, qui ne se transmet pas (spécifications DGFiP v3.2, § 3.6.4).
 */
export type EtatPlateforme = "non_transmise" | "en_cours" | "rejetee" | "refusee" | "acceptee" | "encaissee" | "avoir_interne";

/**
 * Date à partir de laquelle une petite entreprise émet ses factures aux entreprises françaises par
 * une plateforme agréée (même date que `pdp::circuit::OBLIGATION_EMISSION`).
 */
export const OBLIGATION_EMISSION_PDP = "2027-09-01";

/** Transmission obligatoire : facture datée du 1er septembre 2027 ou après, ou au secteur public (depuis 2020). */
export const transmissionObligatoire = (circuit: CircuitFacture, date: string) => circuit === "b2g" || date >= OBLIGATION_EMISSION_PDP;
export type ZoneMention = "entete" | "totaux" | "pied" | "signature";

/**
 * Sous-ligne (étape C4b) : éco-contribution, unités offertes, article obligatoire ; article
 * ajouté par la configuration de la ligne (pose…, étape C7a).
 */
export type Rattachement = "eco_contribution" | "quantite_offerte" | "obligatoire" | "ajout_configuration";

export interface SaisieLigneVente {
  id: number | null;
  type: TypeLigne;
  articleId: number | null;
  code: string | null;
  designation: string;
  description: string | null;
  unite: string | null;
  nature: string | null;
  quantite: number;
  prixUnitaire: number;
  remise: number;
  tauxTvaId: number | null;
  coutUnitaire: number | null;
  /** Situation : avancement cumulé (centièmes de %). */
  avancement: number | null;
  /** Sous-ligne, et position de sa ligne dans les lignes envoyées. */
  rattachement?: Rattachement;
  rattacheeA?: number;
  /** Produit configuré (étape C7a) : copie de la configuration, jamais recalculée. */
  configuration?: ConfigurationLigne | null;
}

export interface SaisieDocument {
  type: TypeDocument;
  clientId: number | null;
  date: string;
  adresseFacturationId: number | null;
  adresseChantierId: number | null;
  contactId: number | null;
  objet: string | null;
  referenceClient: string | null;
  commercialId: number | null;
  tarifId: number | null;
  conditionPaiementId: number | null;
  dateValidite: string | null;
  dateDebutTravaux: string | null;
  dureeTravaux: string | null;
  /** Commande : livraison prévue le. */
  dateLivraison: string | null;
  horsEtablissement: boolean;
  gestionDechets: string | null;
  acomptePourcent: number | null;
  remiseGlobale: RemiseGlobale;
  /** Retenue de garantie (centièmes de %, 5 % au plus). */
  retenuePourcent: number;
  dateEcheanceRetenue: string | null;
  /** Facture : biens, services ou mixte (sinon déduite des lignes). */
  categorieOperation: string | null;
  /** Facture d'acompte d'un montant TTC fixe (centimes). */
  acompteMontantTtc: number | null;
  introduction: string | null;
  pied: string | null;
  notesInternes: string | null;
  lignes: SaisieLigneVente[];
}

export interface LigneVente extends Omit<SaisieLigneVente, "id"> {
  id: number;
  /** Centièmes de %. */
  tauxTva: number;
  montant: number | null;
  tva: number | null;
  avancement: number | null;
  totalHt: number | null;
  ligneSourceId: number | null;
  lignePiloteId: number | null;
  documentDeduitId: number | null;
  compteVente: string | null;
  /** Sous-ligne et la ligne à laquelle elle se rattache. */
  rattachement?: Rattachement;
  ligneRattacheeId?: number;
}

export interface LigneTva {
  tauxTvaId: number | null;
  tauxTva: number;
  libelle: string | null;
  baseHt: number;
  remise: number;
  deductionHt: number;
  deductionTva: number;
  netHt: number;
  tva: number;
}

export interface Totaux {
  totalBrutHt: number;
  remiseHt: number;
  totalDeductionsHt: number;
  totalHt: number;
  totalTva: number;
  totalTtc: number;
  retenueGarantie: number;
  netAPayer: number;
  totalCout: number;
  marge: number;
  /** « dont éco-contribution » HT et TTC (centimes). */
  ecoContributionHt?: number;
  ecoContributionTtc?: number;
}

export interface Mention {
  code: string;
  zone: ZoneMention;
  texte: string;
}

export interface LienDocument {
  /** `source` : ce document en est issu ; `suite` : créé à partir de ce document. */
  sens: "source" | "suite";
  type: TypeDocument;
  id: number;
  numero: string | null;
  date: string;
  etat: Etat;
  totalTtc: number;
  annulee: boolean;
}

export interface DocumentResume {
  id: number;
  type: TypeDocument;
  nature: NatureFacture;
  numero: string | null;
  date: string;
  etat: Etat;
  etatAffiche: EtatAffiche;
  clientId: number;
  clientCode: string;
  clientNom: string;
  objet: string | null;
  commercial: string | null;
  dateValidite: string | null;
  dateEcheance: string | null;
  dateLivraison: string | null;
  totalHt: number;
  totalTtc: number;
  netAPayer: number;
  creeLe: string;
  livraison: EtatLivraison | null;
  /** Numéro du document d'origine (la commande d'un bon de livraison). */
  origine: string | null;
  situationNumero: number | null;
  natureAvoir: NatureAvoir | null;
  annulee: boolean;
  previsionnelle: boolean;
  /** Facture émise non annulée : réglé, reste, retard (phase 6). */
  paiement: PaiementResume | null;
  /** Facture, avoir : plateforme agréée ou e-reporting (phase 12). */
  circuit: CircuitFacture | null;
  /** Facture, avoir émis par la plateforme : où en est sa transmission. */
  plateforme: EtatPlateforme | null;
  modifiable: boolean;
  supprimable: boolean;
  dupliquable: boolean;
}

/** « Mon Tableau » : indicateurs des devis, derniers devis et activité récente (montants en centimes). */
export interface TableauDeBord {
  /** Devis acceptés dans les 30 derniers jours (date d'acceptation), total HT. */
  caSigne30j: number;
  /** Même total sur les 30 jours d'avant. */
  caSigne30jPrecedents: number;
  /** Devis en attente de réponse, validité non dépassée. */
  devisEnAttente: number;
  montantEnAttente: number;
  /** Devis en attente dont la validité est dépassée. */
  devisExpires: number;
  devisAcceptes: number;
  devisRefuses: number;
  /** Clients ayant un document de vente daté des 90 derniers jours. */
  clientsActifs: number;
  /** Clients non archivés. */
  clients: number;
  devisRecents: DevisRecent[];
  activite: EvenementVente[];
}

export interface DevisRecent {
  id: number;
  numero: string | null;
  date: string;
  clientNom: string;
  objet: string | null;
  totalTtc: number;
  etatAffiche: EtatAffiche;
}

/** Événement du journal sur un document de vente. */
export interface EvenementVente {
  /** Horodatage UTC du journal. */
  date: string;
  typeDocument: TypeDocument;
  /** Absent si le document a été supprimé depuis. */
  documentId: number | null;
  numero: string | null;
  clientNom: string | null;
  /** `creation`, `suppression`, ou l'action d'état (`finaliser`, `accepter`, `emettre`…). */
  action: string;
}

/** Suivi d'une ligne de facture (contrat) ou d'avoir (facture créditée). Centimes, millièmes. */
export interface SuiviFacture {
  ligneId: number;
  reference: number;
  quantiteReference: number;
  montantDeja: number;
  quantiteDeja: number;
  avancementPrecedent: number | null;
  quantiteMax: number;
  montantMax: number;
  /** Avoir : prix unitaire et remise de la ligne facturée, montant imposé (situation). */
  prixReference?: number;
  remiseReference?: number;
  forfait?: boolean;
}

export interface DemandeFacture {
  nature: NatureFacture;
  acomptePourcent?: number | null;
  acompteMontantTtc?: number | null;
  avancement?: number | null;
  date?: string | null;
  conditionPaiementId?: number | null;
}

export interface BonAFacturer {
  id: number;
  numero: string | null;
  date: string;
  clientId: number;
  clientNom: string;
  commande: string | null;
  totalHt: number;
}

export interface ContratAFacturer {
  id: number;
  type: TypeDocument;
  numero: string | null;
  date: string;
  clientNom: string;
  objet: string | null;
  totalTtc: number;
  actions: Action[];
}

export interface AFacturer {
  bons: BonAFacturer[];
  contrats: ContratAFacturer[];
}

export interface Echeance {
  id: number | null;
  libelle: string;
  nature: NatureFacture;
  pourcent: number | null;
  montantTtc: number | null;
  datePrevue: string;
  conditionPaiementId: number | null;
  factureId: number | null;
  factureNumero: string | null;
  factureEtat: Etat | null;
}

export interface EcheanceListe extends Echeance {
  documentId: number;
  typeDocument: TypeDocument;
  documentNumero: string | null;
  clientNom: string;
}

/** Quantités livrées d'une ligne de commande (millièmes). */
export interface SuiviLigne {
  ligneId: number;
  commande: number;
  livre: number;
  enPreparation: number;
  reste: number;
  disponible: number;
  livrable: boolean;
  /** Commande : déjà facturée (sa configuration est figée). */
  facturee?: boolean;
}

export interface ElementALivrer {
  commandeId: number;
  numero: string | null;
  date: string;
  dateLivraison: string | null;
  clientId: number;
  clientNom: string;
  objet: string | null;
  ligneId: number;
  code: string | null;
  designation: string;
  unite: string | null;
  commande: number;
  livre: number;
  enPreparation: number;
  reste: number;
  disponible: number;
  montantHtRestant: number;
}

export interface DocumentDetail {
  id: number;
  type: TypeDocument;
  nature: NatureFacture;
  numero: string | null;
  date: string;
  etat: Etat;
  etatAffiche: EtatAffiche;
  clientId: number;
  clientCode: string;
  clientNom: string;
  clientType: TypeClient;
  clientSiret: string | null;
  clientTva: string | null;
  adresseFacturationId: number | null;
  adresseFacturation: string | null;
  adresseChantierId: number | null;
  adresseChantier: string | null;
  contactId: number | null;
  contact: string | null;
  objet: string | null;
  referenceClient: string | null;
  commercialId: number | null;
  tarifId: number | null;
  categorieComptableId: number | null;
  tauxTvaDefautId: number | null;
  conditionPaiementId: number | null;
  conditionPaiement: string | null;
  dateEcheance: string | null;
  dateValidite: string | null;
  dateDebutTravaux: string | null;
  dureeTravaux: string | null;
  dateLivraison: string | null;
  horsEtablissement: boolean;
  gestionDechets: string | null;
  acomptePourcent: number | null;
  dateAcceptation: string | null;
  motifRefus: string | null;
  remiseGlobale: RemiseGlobale;
  retenuePourcent: number;
  dateEcheanceRetenue: string | null;
  categorieOperation: string | null;
  acompteMontantTtc: number | null;
  situationNumero: number | null;
  contratId: number | null;
  factureOrigineId: number | null;
  natureAvoir: NatureAvoir | null;
  annulee: boolean;
  introduction: string | null;
  pied: string | null;
  notesInternes: string | null;
  lignes: LigneVente[];
  tva: LigneTva[];
  totaux: Totaux;
  mentions: Mention[];
  mentionsFigees: boolean;
  avertissements: string[];
  /** Règles de validation des devis qui bloquent la finalisation (étape C7b). */
  blocages?: string[];
  actions: Action[];
  liens: LienDocument[];
  suivi: SuiviLigne[];
  livraison: EtatLivraison | null;
  facturation: SuiviFacture[];
  libelles: { commercial: string | null; tarif: string | null; categorieComptable: string | null };
  /** Facture émise non annulée : échéances et règlements (phase 6). */
  paiement: PaiementDocument | null;
  /** Avoir émis : imputations et crédit restant au client. */
  credit: CreditAvoir | null;
  /** Devis ou commande : acomptes reçus avant facture. */
  acomptesRecus: AcompteRecu[];
  /** Facture, avoir : plateforme agréée ou e-reporting (phase 12). */
  circuit: CircuitFacture | null;
  /** Facture, avoir émis par la plateforme (`b2b`, `b2g`) : où en est sa transmission. */
  plateforme: EtatPlateforme | null;
  emisLe: string | null;
  creeLe: string;
  modifieLe: string;
}

export interface AdresseDocument {
  id: number;
  type: "principale" | "facturation" | "livraison" | "autre";
  libelle: string | null;
  texte: string;
}

export interface InfosClientDocument {
  id: number;
  code: string;
  nom: string;
  type: TypeClient;
  bloque: boolean;
  motifBlocage: string | null;
  alerte: string | null;
  archive: boolean;
  adresses: AdresseDocument[];
  contacts: { id: number; nom: string; principal: boolean }[];
  adresseFacturationId: number | null;
  adresseChantierId: number | null;
  contactId: number | null;
  commercialId: number | null;
  tarifId: number | null;
  conditionPaiementId: number | null;
  categorieComptableId: number | null;
  categorieComptable: string | null;
  /** Taux d'une ligne libre (catégorie, client ou défaut). */
  tauxTvaId: number | null;
  /** Taux par défaut du client, appliqué à toutes les lignes. */
  tauxClientId: number | null;
  /** Taux imposé par la catégorie comptable : TVA verrouillée. */
  tauxImposeId: number | null;
  franchise: boolean;
}

export interface LignePreparee {
  ligne: SaisieLigneVente;
  tauxTva: number;
  originePrix: OriginePrix;
  libellePrix: string;
  /** « Prix sur demande » : le prix de la ligne est à saisir. */
  surDemande?: boolean;
  /** Sous-lignes à insérer après la ligne (un article obligatoire porte la sienne). */
  sousLignes?: LignePreparee[];
  /** Autres articles liés, proposés. */
  suggestions?: AssociationArticle[];
  avertissements?: string[];
}

export interface ContexteLignes {
  clientId: number | null;
  tarifId: number | null;
  date: string | null;
}

/** Une ligne d'une liste de codes de configuration collée (étape U5) ; quantité en millièmes. */
export interface CodeColle {
  texte: string;
  quantite: number | null;
  /** La ligne telle que collée quand une quantité en a été détachée : essayée d'abord comme code. */
  brut?: string;
}

/** Ce que donne un code collé : la ligne préparée, ou pourquoi elle ne l'est pas. */
export interface LigneDeCode {
  texte: string;
  ligne: LignePreparee | null;
  erreur: string | null;
}

/** Article à préparer ; un article configurable porte les réponses de l'assistant (étape C7a). */
export interface DemandeLigne {
  articleId: number;
  /** Millièmes ; 1 par défaut. */
  quantite: number | null;
  configuration?: SaisieConfiguration | null;
}

// --- Libellés --------------------------------------------------------------------

export interface InfoTypeDocument {
  libelle: string;
  /** « Nouveau devis », « Nouvelle commande »… */
  nouveau: string;
  /** « Modifier le devis », « Modifier la commande »… */
  modifier: string;
  /** « Aucun devis », « Aucune commande »… */
  aucun: string;
  /** « mon premier devis », « ma première commande »… */
  premier: string;
  pluriel: string;
  route: string;
  /** Accord des participes : « enregistrée », « supprimée »… */
  feminin: boolean;
  /** Le document porte des mentions légales. */
  mentions: boolean;
  /** États proposés en onglets dans la liste, dans l'ordre. */
  etats: Etat[];
}

export const INFO_TYPE_DOCUMENT: Record<TypeDocument, InfoTypeDocument> = {
  devis: {
    libelle: "Devis",
    nouveau: "Nouveau devis",
    modifier: "Modifier le devis",
    aucun: "Aucun devis",
    premier: "mon premier devis",
    pluriel: "Devis",
    route: "/devis",
    feminin: false,
    mentions: true,
    etats: ["en_cours", "en_attente", "accepte", "refuse"],
  },
  commande_client: {
    libelle: "Commande",
    nouveau: "Nouvelle commande",
    modifier: "Modifier la commande",
    aucun: "Aucune commande",
    premier: "ma première commande",
    pluriel: "Commandes",
    route: "/commandes",
    feminin: true,
    mentions: false,
    etats: ["en_cours", "cloturee", "annulee"],
  },
  bon_livraison: {
    libelle: "Bon de livraison",
    nouveau: "Nouveau bon de livraison",
    modifier: "Modifier le bon de livraison",
    aucun: "Aucun bon de livraison",
    premier: "mon premier bon de livraison",
    pluriel: "Bons de livraison",
    route: "/bons-livraison",
    feminin: false,
    mentions: false,
    etats: ["brouillon", "valide"],
  },
  facture: {
    libelle: "Facture",
    nouveau: "Nouvelle facture",
    modifier: "Modifier la facture",
    aucun: "Aucune facture",
    premier: "ma première facture",
    pluriel: "Factures",
    route: "/factures",
    feminin: true,
    mentions: true,
    etats: ["brouillon", "emis"],
  },
  avoir: {
    libelle: "Avoir",
    nouveau: "Nouvel avoir",
    modifier: "Modifier l'avoir",
    aucun: "Aucun avoir",
    premier: "mon premier avoir",
    pluriel: "Avoirs",
    route: "/avoirs",
    feminin: false,
    mentions: true,
    etats: ["brouillon", "emis"],
  },
};

/** Accorde un participe avec le type de document : « enregistré » → « enregistrée ». */
export const accorder = (type: TypeDocument, participe: string) => (INFO_TYPE_DOCUMENT[type].feminin ? `${participe}e` : participe);

export interface InfoEtat {
  libelle: string;
  /** Classes de la pastille et du point. */
  badge: string;
  point: string;
}

const gris = { badge: "bg-zinc-100 text-zinc-700 ring-zinc-500/20", point: "bg-zinc-400" };
const bleu = { badge: "bg-sky-50 text-sky-800 ring-sky-600/20", point: "bg-sky-500" };
const vert = { badge: "bg-emerald-50 text-emerald-800 ring-emerald-600/20", point: "bg-emerald-500" };
const rouge = { badge: "bg-rose-50 text-rose-800 ring-rose-600/20", point: "bg-rose-500" };
const ambre = { badge: "bg-amber-50 text-amber-800 ring-amber-600/20", point: "bg-amber-500" };

export const INFO_ETAT: Record<EtatAffiche, InfoEtat> = {
  en_cours: { libelle: "En cours", ...gris },
  en_attente: { libelle: "En attente", ...bleu },
  expire: { libelle: "Expiré", ...ambre },
  accepte: { libelle: "Accepté", ...vert },
  refuse: { libelle: "Refusé", ...rouge },
  cloturee: { libelle: "Clôturée", ...vert },
  annulee: { libelle: "Annulée", ...rouge },
  brouillon: { libelle: "Brouillon", ...gris },
  valide: { libelle: "Validé", ...vert },
  emis: { libelle: "Émis", ...vert },
};

export const INFO_LIVRAISON: Record<EtatLivraison, InfoEtat> = {
  aucune: { libelle: "Non livrée", ...gris },
  partielle: { libelle: "Livraison partielle", ...ambre },
  complete: { libelle: "Livrée", ...vert },
  sans_objet: { libelle: "Sans livraison", ...gris },
};

export const INFO_CIRCUIT: Record<CircuitFacture, { libelle: string; aide: string; icone: "file-check" | "landmark" }> = {
  b2b: {
    libelle: "Facture électronique",
    aide: "Facture à une entreprise française : elle se transmet par la plateforme agréée (obligatoire à partir du 1er septembre 2027).",
    icone: "file-check",
  },
  b2g: {
    libelle: "Facture électronique",
    aide: "Facture à un organisme public : elle est obligatoirement électronique (Chorus Pro) et se transmet par la plateforme agréée.",
    icone: "file-check",
  },
  b2c: {
    libelle: "E-reporting",
    aide: "Vente à un particulier : pas de facture électronique, la vente est déclarée à l'administration (e-reporting, à partir du 1er septembre 2027).",
    icone: "landmark",
  },
  international: {
    libelle: "E-reporting",
    aide: "Client établi hors de France : pas de facture électronique, la vente est déclarée à l'administration (e-reporting, à partir du 1er septembre 2027).",
    icone: "landmark",
  },
};

/**
 * Pastille du circuit d'une facture ou d'un avoir : « à transmettre » tant qu'un document émis
 * n'est pas transmis (ambre quand c'est obligatoire) ; « Avoir interne » gris.
 */
export function badgeCircuit(circuit: CircuitFacture | null, plateforme: EtatPlateforme | null, date = "") {
  if (!circuit) return null;
  const info = INFO_CIRCUIT[circuit];
  if (plateforme === "avoir_interne") {
    return { ...info, libelle: "Avoir interne", aide: "Avoir d'annulation d'une facture refusée ou rejetée : il ne se transmet pas à la plateforme.", ...gris };
  }
  if (plateforme === "non_transmise") {
    return { ...info, libelle: `${info.libelle} à transmettre`, ...(transmissionObligatoire(circuit, date) ? ambre : bleu) };
  }
  return { ...info, ...(circuit === "b2b" || circuit === "b2g" ? bleu : gris) };
}

export const INFO_ETAT_PLATEFORME: Record<EtatPlateforme, InfoEtat> = {
  non_transmise: { libelle: "À transmettre", ...ambre },
  en_cours: { libelle: "En cours", ...bleu },
  rejetee: { libelle: "Rejetée", ...rouge },
  refusee: { libelle: "Refusée par le client", ...rouge },
  acceptee: { libelle: "Acceptée", ...vert },
  encaissee: { libelle: "Encaissée", ...vert },
  avoir_interne: { libelle: "Avoir interne", ...gris },
};

/** Bandeau d'une facture ou d'un avoir émis à transmettre, refusé ou rejeté (étape 12B). */
export interface RappelPlateforme {
  ton: "info" | "ambre" | "rose" | "gris";
  texte: string;
  /** Transmettre par la plateforme ; annuler par un avoir interne ; établir la facture corrigée. */
  actions: ("transmettre" | "avoir" | "refacturer")[];
}

/** Ce que la fiche rappelle d'un document émis à une entreprise ou à un organisme public. */
export function rappelPlateforme(d: {
  type: TypeDocument;
  circuit: CircuitFacture | null;
  plateforme: EtatPlateforme | null;
  annulee: boolean;
  date: string;
}): RappelPlateforme | null {
  if (!d.circuit || !d.plateforme) return null;
  const avoir = d.type === "avoir";
  switch (d.plateforme) {
    case "avoir_interne":
      return {
        ton: "gris",
        texte: "Avoir interne : il annule dans vos comptes une facture refusée ou rejetée par la plateforme. Il ne se transmet pas.",
        actions: [],
      };
    case "refusee":
    case "rejetee": {
      const quoi = d.plateforme === "refusee" ? `${avoir ? "refusé" : "refusée"} par le client` : `${avoir ? "rejeté" : "rejetée"} par la plateforme`;
      if (avoir) return { ton: "rose", texte: `Avoir ${quoi}. Établissez un nouvel avoir depuis la facture.`, actions: [] };
      if (d.annulee) {
        return {
          ton: "rose",
          texte: `Facture ${quoi}, annulée par un avoir interne : établissez la facture corrigée, depuis le document d'origine ou en nouvelle facture.`,
          actions: ["refacturer"],
        };
      }
      return {
        ton: "rose",
        texte: `Facture ${quoi}. Une facture émise ne se modifie pas : annulez-la par un avoir d'annulation (avoir interne, qui ne se transmet pas), puis établissez la facture corrigée.`,
        actions: ["avoir"],
      };
    }
    case "non_transmise": {
      const ce = avoir ? "Cet avoir" : "Cette facture";
      if (d.circuit === "b2g") {
        return {
          ton: "ambre",
          texte: `${ce} à un organisme public est obligatoirement électronique : ${avoir ? "transmettez-le" : "transmettez-la"} par la plateforme agréée.`,
          actions: ["transmettre"],
        };
      }
      if (transmissionObligatoire(d.circuit, d.date)) {
        return { ton: "ambre", texte: `À transmettre par la plateforme agréée : c'est obligatoire pour ${avoir ? "un avoir" : "une facture"} à une entreprise française.`, actions: ["transmettre"] };
      }
      return {
        ton: "info",
        texte: `À partir du 1er septembre 2027, les factures et avoirs aux entreprises françaises se transmettent par la plateforme agréée. ${ce} peut déjà l'être.`,
        actions: ["transmettre"],
      };
    }
    default:
      return null;
  }
}

/** Libellé d'un état, accordé au type (« Émise » pour une facture). */
export const libelleEtat = (etat: EtatAffiche, type?: TypeDocument) =>
  etat === "emis" && type === "facture" ? "Émise" : INFO_ETAT[etat].libelle;

/** Nature d'une facture (« Acompte », « Situation n° 2 », « Solde »), vide pour une facture simple. */
export function libelleNature(nature: NatureFacture, situation: number | null = null): string {
  switch (nature) {
    case "acompte":
      return "Acompte";
    case "situation":
      return situation ? `Situation n° ${situation}` : "Situation";
    case "solde":
      return "Solde";
    default:
      return "";
  }
}

export const LIBELLES_OPERATION: Record<string, string> = {
  biens: "Livraison de biens",
  services: "Prestation de services",
  mixte: "Biens et services",
};

export const LIBELLES_ZONE: Record<ZoneMention, string> = {
  entete: "En-tête",
  totaux: "Sous les totaux",
  pied: "Pied de page",
  signature: "Zone de signature",
};

/** Noms des champs d'un document, pour l'historique (« Modification : Lignes, Objet »). */
export const LIBELLES_CHAMPS_DOCUMENT: Record<string, string> = {
  clientId: "Client",
  clientCode: "Code client",
  clientNom: "Nom du client",
  clientType: "Type de client",
  clientSiret: "SIRET du client",
  clientTva: "N° de TVA du client",
  date: "Date",
  adresseFacturationId: "Adresse de facturation",
  adresseFacturation: "Adresse de facturation",
  adresseChantierId: "Adresse du chantier",
  adresseChantier: "Adresse du chantier",
  contactId: "Contact",
  contact: "Contact",
  objet: "Objet",
  referenceClient: "Référence client",
  commercialId: "Commercial",
  tarifId: "Tarif",
  categorieComptableId: "Catégorie comptable",
  tauxTvaDefautId: "Taux de TVA par défaut",
  conditionPaiementId: "Conditions de paiement",
  dateValidite: "Date de validité",
  dateDebutTravaux: "Début des travaux",
  dureeTravaux: "Durée des travaux",
  dateLivraison: "Livraison prévue",
  horsEtablissement: "Signé hors établissement",
  gestionDechets: "Gestion des déchets",
  acomptePourcent: "Acompte",
  remiseGlobale: "Remise globale",
  retenuePourcent: "Retenue de garantie",
  dateEcheanceRetenue: "Libération de la retenue",
  categorieOperation: "Catégorie de l'opération",
  acompteMontantTtc: "Montant de l'acompte",
  introduction: "Introduction",
  pied: "Pied de page",
  notesInternes: "Notes internes",
  lignes: "Lignes",
};

/** Libellés des changements d'état dans l'historique. */
export const LIBELLES_TRANSITION: Record<string, string> = {
  finaliser: "Finalisé",
  accepter: "Accepté",
  refuser: "Refusé",
  reouvrir: "Rouvert",
  cloturer: "Clôture",
  annuler: "Annulation",
  valider: "Validation",
  devalider: "Dévalidation",
  emettre: "Émission",
  exporter_pdf: "PDF enregistré",
  envoyer_email: "Envoyé par email",
};
