/**
 * Documents de vente (devis, commandes, bons de livraison, factures, avoirs) :
 * miroir des types de src-tauri/src/ventes/model.rs.
 * Unités : quantités en millièmes, prix en 1/10 000 €, pourcentages en centièmes, montants en centimes.
 */
import { RemiseGlobale, TypeLigne } from "../calcul/calcul";
import { AssociationArticle, OriginePrix } from "../catalogue/catalogue.model";
import { TypeClient } from "../clients/client.model";
import type { LangueDocument } from "../i18n/langue";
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
  /** Langue du document (PDF, e-mails) : celle du client à la création. */
  langue: LangueDocument;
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
  /** Pays d'établissement du client (code ISO), figé ; absent sur les documents plus anciens. */
  clientPays: string | null;
  /** Numéro d'identification d'un client établi hors de France. */
  clientIdentifiant: string | null;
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
  /** Langue du document (PDF, e-mails), copiée du client à la création. */
  langue: LangueDocument;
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
  /** Langue des documents du client, proposée pour le document. */
  langue: LangueDocument;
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
  /** Langue du document : textes des lignes préparées (éco-contribution, unités offertes). Défaut : celle du client. */
  langue?: LangueDocument;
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
  pluriel: string;
  route: string;
  /** Le document porte des mentions légales. */
  mentions: boolean;
  /** États proposés en onglets dans la liste, dans l'ordre. */
  etats: Etat[];
  /**
   * Phrases entières accordées au type (docs/i18n.md) : l'accord en genre change d'une langue à
   * l'autre (une commande, un pedido ; un avoir, una factura rectificativa).
   */
  textes: TextesTypeDocument;
}

export interface TextesTypeDocument {
  /** « Aucun devis pour le moment » */
  aucunPourLeMoment: string;
  /** « Créer mon premier devis » */
  creerPremier: string;
  /** Onglet de la liste : « Tous », « Toutes ». */
  tous: string;
  /** « Devis D-1 enregistré. » */
  enregistre: (numero: string) => string;
  /** « Devis D-1 mis à jour. » */
  misAJour: (numero: string) => string;
  /** « Facture F-1 créée à partir de D-1. » */
  creeDepuis: (numero: string, source: string) => string;
  /** Copie : « D-2 créé à partir de D-1. » */
  copieCreee: (numero: string, source: string) => string;
  /** « D-1 a été supprimé. » */
  supprime: (numero: string) => string;
  /** « Facture émise. » */
  emis: string;
  /** « Finaliser le devis D-1 ? » */
  finaliser: (numero: string) => string;
}

export const INFO_TYPE_DOCUMENT: Record<TypeDocument, InfoTypeDocument> = {
  devis: {
    libelle: $localize`:forme au singulier|Type de document:Devis`,
    nouveau: $localize`Nouveau devis`,
    modifier: $localize`Modifier le devis`,
    aucun: $localize`Aucun devis`,
    pluriel: $localize`:forme au pluriel|Type de document, au pluriel:Devis`,
    route: "/devis",
    mentions: true,
    etats: ["en_cours", "en_attente", "accepte", "refuse"],
    textes: {
      aucunPourLeMoment: $localize`Aucun devis pour le moment`,
      creerPremier: $localize`Créer mon premier devis`,
      tous: $localize`:accord avec « devis »|Onglet de liste qui montre tous les devis:Tous`,
      enregistre: (n) => $localize`Devis ${n}:numero: enregistré.`,
      misAJour: (n) => $localize`Devis ${n}:numero: mis à jour.`,
      creeDepuis: (n, source) => $localize`Devis ${n}:numero: créé à partir de ${source}:source:.`,
      copieCreee: (n, source) => $localize`:accord avec « devis »|Copie d'un devis:${n}:numero: créé à partir de ${source}:source:.`,
      supprime: (n) => $localize`:accord avec « devis »|Devis supprimé:${n}:numero: a été supprimé.`,
      emis: $localize`Devis émis.`,
      finaliser: (n) => $localize`Finaliser le devis ${n}:numero: ?`,
    },
  },
  commande_client: {
    libelle: $localize`:Type de document:Commande`,
    nouveau: $localize`Nouvelle commande`,
    modifier: $localize`Modifier la commande`,
    aucun: $localize`Aucune commande`,
    pluriel: $localize`:Type de document, au pluriel:Commandes`,
    route: "/commandes",
    mentions: false,
    etats: ["en_cours", "cloturee", "annulee"],
    textes: {
      aucunPourLeMoment: $localize`Aucune commande pour le moment`,
      creerPremier: $localize`Créer ma première commande`,
      tous: $localize`:accord avec « commande »|Onglet de liste qui montre toutes les commandes:Toutes`,
      enregistre: (n) => $localize`Commande ${n}:numero: enregistrée.`,
      misAJour: (n) => $localize`Commande ${n}:numero: mise à jour.`,
      creeDepuis: (n, source) => $localize`Commande ${n}:numero: créée à partir de ${source}:source:.`,
      copieCreee: (n, source) => $localize`:accord avec « commande »|Copie d'une commande:${n}:numero: créée à partir de ${source}:source:.`,
      supprime: (n) => $localize`:accord avec « commande »|Commande supprimée:${n}:numero: a été supprimée.`,
      emis: $localize`Commande émise.`,
      finaliser: (n) => $localize`Finaliser la commande ${n}:numero: ?`,
    },
  },
  bon_livraison: {
    libelle: $localize`:Type de document:Bon de livraison`,
    nouveau: $localize`Nouveau bon de livraison`,
    modifier: $localize`Modifier le bon de livraison`,
    aucun: $localize`Aucun bon de livraison`,
    pluriel: $localize`:Type de document, au pluriel:Bons de livraison`,
    route: "/bons-livraison",
    mentions: false,
    etats: ["brouillon", "valide"],
    textes: {
      aucunPourLeMoment: $localize`Aucun bon de livraison pour le moment`,
      creerPremier: $localize`Créer mon premier bon de livraison`,
      tous: $localize`:accord avec « bon de livraison »|Onglet de liste qui montre tous les bons de livraison:Tous`,
      enregistre: (n) => $localize`Bon de livraison ${n}:numero: enregistré.`,
      misAJour: (n) => $localize`Bon de livraison ${n}:numero: mis à jour.`,
      creeDepuis: (n, source) => $localize`Bon de livraison ${n}:numero: créé à partir de ${source}:source:.`,
      copieCreee: (n, source) => $localize`:accord avec « bon de livraison »|Copie d'un bon de livraison:${n}:numero: créé à partir de ${source}:source:.`,
      supprime: (n) => $localize`:accord avec « bon de livraison »|Bon de livraison supprimé:${n}:numero: a été supprimé.`,
      emis: $localize`Bon de livraison émis.`,
      finaliser: (n) => $localize`Finaliser le bon de livraison ${n}:numero: ?`,
    },
  },
  facture: {
    libelle: $localize`:Type de document:Facture`,
    nouveau: $localize`Nouvelle facture`,
    modifier: $localize`Modifier la facture`,
    aucun: $localize`Aucune facture`,
    pluriel: $localize`:Type de document, au pluriel:Factures`,
    route: "/factures",
    mentions: true,
    etats: ["brouillon", "emis"],
    textes: {
      aucunPourLeMoment: $localize`Aucune facture pour le moment`,
      creerPremier: $localize`Créer ma première facture`,
      tous: $localize`:accord avec « facture »|Onglet de liste qui montre toutes les factures:Toutes`,
      enregistre: (n) => $localize`Facture ${n}:numero: enregistrée.`,
      misAJour: (n) => $localize`Facture ${n}:numero: mise à jour.`,
      creeDepuis: (n, source) => $localize`Facture ${n}:numero: créée à partir de ${source}:source:.`,
      copieCreee: (n, source) => $localize`:accord avec « facture »|Copie d'une facture:${n}:numero: créée à partir de ${source}:source:.`,
      supprime: (n) => $localize`:accord avec « facture »|Facture supprimée:${n}:numero: a été supprimée.`,
      emis: $localize`Facture émise.`,
      finaliser: (n) => $localize`Finaliser la facture ${n}:numero: ?`,
    },
  },
  avoir: {
    libelle: $localize`:avoir (document)|Type de document:Avoir`,
    nouveau: $localize`Nouvel avoir`,
    modifier: $localize`Modifier l'avoir`,
    aucun: $localize`Aucun avoir`,
    pluriel: $localize`:avoir (document)|Type de document, au pluriel:Avoirs`,
    route: "/avoirs",
    mentions: true,
    etats: ["brouillon", "emis"],
    textes: {
      aucunPourLeMoment: $localize`Aucun avoir pour le moment`,
      creerPremier: $localize`Créer mon premier avoir`,
      tous: $localize`:accord avec « avoir »|Onglet de liste qui montre tous les avoirs:Tous`,
      enregistre: (n) => $localize`Avoir ${n}:numero: enregistré.`,
      misAJour: (n) => $localize`Avoir ${n}:numero: mis à jour.`,
      creeDepuis: (n, source) => $localize`Avoir ${n}:numero: créé à partir de ${source}:source:.`,
      copieCreee: (n, source) => $localize`:accord avec « avoir »|Copie d'un avoir:${n}:numero: créé à partir de ${source}:source:.`,
      supprime: (n) => $localize`:accord avec « avoir »|Avoir supprimé:${n}:numero: a été supprimé.`,
      emis: $localize`Avoir émis.`,
      finaliser: (n) => $localize`Finaliser l'avoir ${n}:numero: ?`,
    },
  },
};

/** Événements du journal d'un document montrés dans « Activité récente » (Mon Tableau). */
export type EvenementDocument =
  | "creation"
  | "finaliser"
  | "accepter"
  | "refuser"
  | "reouvrir"
  | "valider"
  | "devalider"
  | "cloturer"
  | "annuler"
  | "emettre"
  | "envoyer_email"
  | "suppression";

/**
 * Participe d'un événement, accordé au type de document : « Devis D-1 créé », « Facture F-1
 * créée ». Chaque type a les siens : le genre d'un même document change d'une langue à l'autre.
 */
export const PARTICIPES_EVENEMENT: Record<TypeDocument, Record<EvenementDocument, string>> = {
  devis: {
    creation: $localize`:accord avec « devis »|Activité, « Devis D-1 créé »:créé`,
    finaliser: $localize`:accord avec « devis »|Activité, « Devis D-1 finalisé »:finalisé`,
    accepter: $localize`:accord avec « devis »|Activité, « Devis D-1 accepté »:accepté`,
    refuser: $localize`:accord avec « devis »|Activité, « Devis D-1 refusé »:refusé`,
    reouvrir: $localize`:accord avec « devis »|Activité, « Devis D-1 rouvert »:rouvert`,
    valider: $localize`:accord avec « devis »|Activité, « Devis D-1 validé »:validé`,
    devalider: $localize`:accord avec « devis »|Activité, « Devis D-1 dévalidé »:dévalidé`,
    cloturer: $localize`:accord avec « devis »|Activité, « Devis D-1 clôturé »:clôturé`,
    annuler: $localize`:accord avec « devis »|Activité, « Devis D-1 annulé »:annulé`,
    emettre: $localize`:accord avec « devis »|Activité, « Devis D-1 émis »:émis`,
    envoyer_email: $localize`:accord avec « devis »|Activité, « Devis D-1 envoyé par e-mail »:envoyé par e-mail`,
    suppression: $localize`:accord avec « devis »|Activité, « Devis D-1 supprimé »:supprimé`,
  },
  commande_client: {
    creation: $localize`:accord avec « commande »|Activité, « Commande C-1 créée »:créée`,
    finaliser: $localize`:accord avec « commande »|Activité, « Commande C-1 finalisée »:finalisée`,
    accepter: $localize`:accord avec « commande »|Activité, « Commande C-1 acceptée »:acceptée`,
    refuser: $localize`:accord avec « commande »|Activité, « Commande C-1 refusée »:refusée`,
    reouvrir: $localize`:accord avec « commande »|Activité, « Commande C-1 rouverte »:rouverte`,
    valider: $localize`:accord avec « commande »|Activité, « Commande C-1 validée »:validée`,
    devalider: $localize`:accord avec « commande »|Activité, « Commande C-1 dévalidée »:dévalidée`,
    cloturer: $localize`:accord avec « commande »|Activité, « Commande C-1 clôturée »:clôturée`,
    annuler: $localize`:accord avec « commande »|Activité, « Commande C-1 annulée »:annulée`,
    emettre: $localize`:accord avec « commande »|Activité, « Commande C-1 émise »:émise`,
    envoyer_email: $localize`:accord avec « commande »|Activité, « Commande C-1 envoyée par e-mail »:envoyée par e-mail`,
    suppression: $localize`:accord avec « commande »|Activité, « Commande C-1 supprimée »:supprimée`,
  },
  bon_livraison: {
    creation: $localize`:accord avec « bon de livraison »|Activité, « Bon de livraison BL-1 créé »:créé`,
    finaliser: $localize`:accord avec « bon de livraison »|Activité, « Bon de livraison BL-1 finalisé »:finalisé`,
    accepter: $localize`:accord avec « bon de livraison »|Activité, « Bon de livraison BL-1 accepté »:accepté`,
    refuser: $localize`:accord avec « bon de livraison »|Activité, « Bon de livraison BL-1 refusé »:refusé`,
    reouvrir: $localize`:accord avec « bon de livraison »|Activité, « Bon de livraison BL-1 rouvert »:rouvert`,
    valider: $localize`:accord avec « bon de livraison »|Activité, « Bon de livraison BL-1 validé »:validé`,
    devalider: $localize`:accord avec « bon de livraison »|Activité, « Bon de livraison BL-1 dévalidé »:dévalidé`,
    cloturer: $localize`:accord avec « bon de livraison »|Activité, « Bon de livraison BL-1 clôturé »:clôturé`,
    annuler: $localize`:accord avec « bon de livraison »|Activité, « Bon de livraison BL-1 annulé »:annulé`,
    emettre: $localize`:accord avec « bon de livraison »|Activité, « Bon de livraison BL-1 émis »:émis`,
    envoyer_email: $localize`:accord avec « bon de livraison »|Activité, « Bon de livraison BL-1 envoyé par e-mail »:envoyé par e-mail`,
    suppression: $localize`:accord avec « bon de livraison »|Activité, « Bon de livraison BL-1 supprimé »:supprimé`,
  },
  facture: {
    creation: $localize`:accord avec « facture »|Activité, « Facture F-1 créée »:créée`,
    finaliser: $localize`:accord avec « facture »|Activité, « Facture F-1 finalisée »:finalisée`,
    accepter: $localize`:accord avec « facture »|Activité, « Facture F-1 acceptée »:acceptée`,
    refuser: $localize`:accord avec « facture »|Activité, « Facture F-1 refusée »:refusée`,
    reouvrir: $localize`:accord avec « facture »|Activité, « Facture F-1 rouverte »:rouverte`,
    valider: $localize`:accord avec « facture »|Activité, « Facture F-1 validée »:validée`,
    devalider: $localize`:accord avec « facture »|Activité, « Facture F-1 dévalidée »:dévalidée`,
    cloturer: $localize`:accord avec « facture »|Activité, « Facture F-1 clôturée »:clôturée`,
    annuler: $localize`:accord avec « facture »|Activité, « Facture F-1 annulée »:annulée`,
    emettre: $localize`:accord avec « facture »|Activité, « Facture F-1 émise »:émise`,
    envoyer_email: $localize`:accord avec « facture »|Activité, « Facture F-1 envoyée par e-mail »:envoyée par e-mail`,
    suppression: $localize`:accord avec « facture »|Activité, « Facture F-1 supprimée »:supprimée`,
  },
  avoir: {
    creation: $localize`:accord avec « avoir »|Activité, « Avoir AV-1 créé »:créé`,
    finaliser: $localize`:accord avec « avoir »|Activité, « Avoir AV-1 finalisé »:finalisé`,
    accepter: $localize`:accord avec « avoir »|Activité, « Avoir AV-1 accepté »:accepté`,
    refuser: $localize`:accord avec « avoir »|Activité, « Avoir AV-1 refusé »:refusé`,
    reouvrir: $localize`:accord avec « avoir »|Activité, « Avoir AV-1 rouvert »:rouvert`,
    valider: $localize`:accord avec « avoir »|Activité, « Avoir AV-1 validé »:validé`,
    devalider: $localize`:accord avec « avoir »|Activité, « Avoir AV-1 dévalidé »:dévalidé`,
    cloturer: $localize`:accord avec « avoir »|Activité, « Avoir AV-1 clôturé »:clôturé`,
    annuler: $localize`:accord avec « avoir »|Activité, « Avoir AV-1 annulé »:annulé`,
    emettre: $localize`:accord avec « avoir »|Activité, « Avoir AV-1 émis »:émis`,
    envoyer_email: $localize`:accord avec « avoir »|Activité, « Avoir AV-1 envoyé par e-mail »:envoyé par e-mail`,
    suppression: $localize`:accord avec « avoir »|Activité, « Avoir AV-1 supprimé »:supprimé`,
  },
};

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
  en_cours: { libelle: $localize`:État d'un document:En cours`, ...gris },
  en_attente: { libelle: $localize`:État d'un devis:En attente`, ...bleu },
  expire: { libelle: $localize`:accord avec « devis »|État d'un devis:Expiré`, ...ambre },
  accepte: { libelle: $localize`:accord avec « devis »|État d'un devis:Accepté`, ...vert },
  refuse: { libelle: $localize`:accord avec « devis »|État d'un devis:Refusé`, ...rouge },
  cloturee: { libelle: $localize`:accord avec « commande »|État d'une commande:Clôturée`, ...vert },
  annulee: { libelle: $localize`:accord avec « commande »|État d'une commande:Annulée`, ...rouge },
  brouillon: { libelle: $localize`:État d'un document:Brouillon`, ...gris },
  valide: { libelle: $localize`:accord avec « bon de livraison »|État d'un bon de livraison:Validé`, ...vert },
  emis: { libelle: $localize`:accord avec « avoir »|État d'un avoir:Émis`, ...vert },
};

export const INFO_LIVRAISON: Record<EtatLivraison, InfoEtat> = {
  aucune: { libelle: $localize`:accord avec « commande »|Livraison d'une commande:Non livrée`, ...gris },
  partielle: { libelle: $localize`:Livraison d'une commande:Livraison partielle`, ...ambre },
  complete: { libelle: $localize`:accord avec « commande »|Livraison d'une commande:Livrée`, ...vert },
  sans_objet: { libelle: $localize`:Livraison d'une commande:Sans livraison`, ...gris },
};

export const INFO_CIRCUIT: Record<CircuitFacture, { libelle: string; aide: string; icone: "file-check" | "landmark" }> = {
  b2b: {
    libelle: $localize`Facture électronique`,
    aide: $localize`Facture à une entreprise française : elle se transmet par la plateforme agréée (obligatoire à partir du 1er septembre 2027).`,
    icone: "file-check",
  },
  b2g: {
    libelle: $localize`Facture électronique`,
    aide: $localize`Facture à un organisme public : elle est obligatoirement électronique (Chorus Pro) et se transmet par la plateforme agréée.`,
    icone: "file-check",
  },
  b2c: {
    libelle: $localize`E-reporting`,
    aide: $localize`Vente à un particulier : pas de facture électronique, la vente est déclarée à l'administration (e-reporting, à partir du 1er septembre 2027).`,
    icone: "landmark",
  },
  international: {
    libelle: $localize`E-reporting`,
    aide: $localize`Client établi hors de France : pas de facture électronique, la vente est déclarée à l'administration (e-reporting, à partir du 1er septembre 2027).`,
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
    return { ...info, libelle: $localize`Avoir interne`, aide: $localize`Avoir d'annulation d'une facture refusée par le client ou rejetée par la plateforme : il ne se transmet pas à la plateforme.`, ...gris };
  }
  if (plateforme === "non_transmise") {
    const libelle = circuit === "b2b" || circuit === "b2g" ? $localize`Facture électronique à transmettre` : $localize`E-reporting à transmettre`;
    return { ...info, libelle, ...(transmissionObligatoire(circuit, date) ? ambre : bleu) };
  }
  return { ...info, ...(circuit === "b2b" || circuit === "b2g" ? bleu : gris) };
}

export const INFO_ETAT_PLATEFORME: Record<EtatPlateforme, InfoEtat> = {
  non_transmise: { libelle: $localize`:État d'une facture électronique:À transmettre`, ...ambre },
  en_cours: { libelle: $localize`:État d'un document:En cours`, ...bleu },
  rejetee: { libelle: $localize`:accord avec « facture »|État d'une facture électronique:Rejetée`, ...rouge },
  refusee: { libelle: $localize`:accord avec « facture »|État d'une facture électronique:Refusée par le client`, ...rouge },
  acceptee: { libelle: $localize`:accord avec « facture »|État d'une facture électronique:Acceptée`, ...vert },
  encaissee: { libelle: $localize`:accord avec « facture »|État d'une facture électronique:Encaissée`, ...vert },
  avoir_interne: { libelle: $localize`Avoir interne`, ...gris },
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
        texte: $localize`Avoir interne : il annule dans vos comptes une facture refusée par le client ou rejetée par la plateforme. Il ne se transmet pas.`,
        actions: [],
      };
    case "refusee":
    case "rejetee": {
      const refusee = d.plateforme === "refusee";
      if (avoir) {
        return {
          ton: "rose",
          texte: refusee
            ? $localize`Avoir refusé par le client. Établissez un nouvel avoir depuis la facture.`
            : $localize`Avoir rejeté par la plateforme. Établissez un nouvel avoir depuis la facture.`,
          actions: [],
        };
      }
      if (d.annulee) {
        return {
          ton: "rose",
          texte: refusee
            ? $localize`Facture refusée par le client, annulée par un avoir interne : établissez la facture corrigée, depuis le document d'origine ou en nouvelle facture.`
            : $localize`Facture rejetée par la plateforme, annulée par un avoir interne : établissez la facture corrigée, depuis le document d'origine ou en nouvelle facture.`,
          actions: ["refacturer"],
        };
      }
      return {
        ton: "rose",
        texte: refusee
          ? $localize`Facture refusée par le client. Une facture émise ne se modifie pas : annulez-la par un avoir d'annulation (avoir interne, qui ne se transmet pas), puis établissez la facture corrigée.`
          : $localize`Facture rejetée par la plateforme. Une facture émise ne se modifie pas : annulez-la par un avoir d'annulation (avoir interne, qui ne se transmet pas), puis établissez la facture corrigée.`,
        actions: ["avoir"],
      };
    }
    case "non_transmise": {
      if (d.circuit === "b2g") {
        return {
          ton: "ambre",
          texte: avoir
            ? $localize`Cet avoir à un organisme public est obligatoirement électronique : transmettez-le par la plateforme agréée.`
            : $localize`Cette facture à un organisme public est obligatoirement électronique : transmettez-la par la plateforme agréée.`,
          actions: ["transmettre"],
        };
      }
      if (transmissionObligatoire(d.circuit, d.date)) {
        return {
          ton: "ambre",
          texte: avoir
            ? $localize`À transmettre par la plateforme agréée : c'est obligatoire pour un avoir à une entreprise française.`
            : $localize`À transmettre par la plateforme agréée : c'est obligatoire pour une facture à une entreprise française.`,
          actions: ["transmettre"],
        };
      }
      return {
        ton: "info",
        texte: avoir
          ? $localize`À partir du 1er septembre 2027, les factures et avoirs aux entreprises françaises se transmettent par la plateforme agréée. Cet avoir peut déjà l'être.`
          : $localize`À partir du 1er septembre 2027, les factures et avoirs aux entreprises françaises se transmettent par la plateforme agréée. Cette facture peut déjà l'être.`,
        actions: ["transmettre"],
      };
    }
    default:
      return null;
  }
}

/** Libellé d'un état, accordé au type (« Émise » pour une facture). */
export const libelleEtat = (etat: EtatAffiche, type?: TypeDocument) =>
  etat === "emis" && type === "facture" ? $localize`:accord avec « facture »|État d'une facture:Émise` : INFO_ETAT[etat].libelle;

/** Nature d'une facture (« Acompte », « Situation n° 2 », « Solde »), vide pour une facture simple. */
export function libelleNature(nature: NatureFacture, situation: number | null = null): string {
  switch (nature) {
    case "acompte":
      return $localize`:Nature d'une facture:Acompte`;
    case "situation":
      return situation ? $localize`:Nature d'une facture:Situation n° ${situation}:numero:` : $localize`:Nature d'une facture:Situation`;
    case "solde":
      return $localize`:facture de solde|Nature d'une facture:Solde`;
    default:
      return "";
  }
}

export const LIBELLES_OPERATION: Record<string, string> = {
  biens: $localize`:Catégorie de l'opération:Livraison de biens`,
  services: $localize`:Catégorie de l'opération:Prestation de services`,
  mixte: $localize`:Catégorie de l'opération:Biens et services`,
};

export const LIBELLES_ZONE: Record<ZoneMention, string> = {
  entete: $localize`:Zone d'un document imprimé:En-tête`,
  totaux: $localize`:Zone d'un document imprimé:Sous les totaux`,
  pied: $localize`:Zone d'un document imprimé:Pied de page`,
  signature: $localize`:Zone d'un document imprimé:Zone de signature`,
};

/** Noms des champs d'un document, pour l'historique (« Modification : Lignes, Objet »). */
export const LIBELLES_CHAMPS_DOCUMENT: Record<string, string> = {
  clientId: $localize`:Champ d'un document, dans l'historique:Client`,
  clientCode: $localize`:Champ d'un document, dans l'historique:Code client`,
  clientNom: $localize`:Champ d'un document, dans l'historique:Nom du client`,
  clientType: $localize`:Champ d'un document, dans l'historique:Type de client`,
  clientSiret: $localize`:Champ d'un document, dans l'historique:SIRET du client`,
  clientTva: $localize`:Champ d'un document, dans l'historique:N° de TVA du client`,
  clientPays: $localize`:Champ d'un document, dans l'historique:Pays du client`,
  clientIdentifiant: $localize`:Champ d'un document, dans l'historique:N° d'identification du client`,
  date: $localize`:Champ d'un document, dans l'historique:Date`,
  adresseFacturationId: $localize`:Champ d'un document, dans l'historique:Adresse de facturation`,
  adresseFacturation: $localize`:Champ d'un document, dans l'historique:Adresse de facturation`,
  adresseChantierId: $localize`:Champ d'un document, dans l'historique:Adresse du chantier`,
  adresseChantier: $localize`:Champ d'un document, dans l'historique:Adresse du chantier`,
  contactId: $localize`:Champ d'un document, dans l'historique:Contact`,
  contact: $localize`:Champ d'un document, dans l'historique:Contact`,
  objet: $localize`:Champ d'un document, dans l'historique:Objet`,
  referenceClient: $localize`:Champ d'un document, dans l'historique:Référence client`,
  commercialId: $localize`:Champ d'un document, dans l'historique:Commercial`,
  tarifId: $localize`:Champ d'un document, dans l'historique:Tarif`,
  categorieComptableId: $localize`:Champ d'un document, dans l'historique:Catégorie comptable`,
  tauxTvaDefautId: $localize`:Champ d'un document, dans l'historique:Taux de TVA par défaut`,
  conditionPaiementId: $localize`:Champ d'un document, dans l'historique:Conditions de paiement`,
  dateValidite: $localize`:Champ d'un document, dans l'historique:Date de validité`,
  dateDebutTravaux: $localize`:Champ d'un document, dans l'historique:Début des travaux`,
  dureeTravaux: $localize`:Champ d'un document, dans l'historique:Durée des travaux`,
  dateLivraison: $localize`:Champ d'un document, dans l'historique:Livraison prévue`,
  horsEtablissement: $localize`:Champ d'un document, dans l'historique:Signé hors établissement`,
  gestionDechets: $localize`:Champ d'un document, dans l'historique:Gestion des déchets`,
  acomptePourcent: $localize`:Champ d'un document, dans l'historique:Acompte`,
  remiseGlobale: $localize`:Champ d'un document, dans l'historique:Remise globale`,
  retenuePourcent: $localize`:Champ d'un document, dans l'historique:Retenue de garantie`,
  dateEcheanceRetenue: $localize`:Champ d'un document, dans l'historique:Libération de la retenue`,
  categorieOperation: $localize`:Champ d'un document, dans l'historique:Catégorie de l'opération`,
  acompteMontantTtc: $localize`:Champ d'un document, dans l'historique:Montant de l'acompte`,
  introduction: $localize`:Champ d'un document, dans l'historique:Introduction`,
  pied: $localize`:Champ d'un document, dans l'historique:Pied de page`,
  notesInternes: $localize`:Champ d'un document, dans l'historique:Notes internes`,
  langue: $localize`:Champ d'un document, dans l'historique:Langue`,
  lignes: $localize`:Champ d'un document, dans l'historique:Lignes`,
};

/** Libellés des changements d'état dans l'historique. */
export const LIBELLES_TRANSITION: Record<string, string> = {
  finaliser: $localize`:Changement d'état, dans l'historique:Finalisé`,
  accepter: $localize`:Changement d'état, dans l'historique:Accepté`,
  refuser: $localize`:Changement d'état, dans l'historique:Refusé`,
  reouvrir: $localize`:Changement d'état, dans l'historique:Rouvert`,
  cloturer: $localize`:clôture d'une commande|Changement d'état, dans l'historique:Clôture`,
  annuler: $localize`:Changement d'état, dans l'historique:Annulation`,
  valider: $localize`:Changement d'état, dans l'historique:Validation`,
  devalider: $localize`:Changement d'état, dans l'historique:Dévalidation`,
  emettre: $localize`:Changement d'état, dans l'historique:Émission`,
  exporter_pdf: $localize`:Changement d'état, dans l'historique:PDF enregistré`,
  envoyer_email: $localize`:Changement d'état, dans l'historique:Envoyé par email`,
};
