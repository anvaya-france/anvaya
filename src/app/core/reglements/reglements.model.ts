/**
 * Règlements clients (phase 6) : miroir des types de src-tauri/src/reglements/model.rs.
 * Montants en centimes, dates ISO (AAAA-MM-JJ). Règles : docs/reglements.md.
 */
import type { InfoEtat } from "../ventes/ventes.model";

/** Où en est le paiement d'une facture émise (calculé). */
export type EtatPaiement = "non_payee" | "partielle" | "payee" | "retenue";
/** Échéance d'une facture : le net à payer, ou la retenue de garantie. */
export type NatureEcheance = "net" | "retenue";

export interface PaiementResume {
  regle: number;
  reste: number;
  etat: EtatPaiement;
  /** Jours de retard de la plus ancienne échéance non réglée (0 : rien d'échu). */
  joursRetard: number;
}

export interface EcheanceDocument {
  id: number;
  nature: NatureEcheance;
  dateEcheance: string;
  montant: number;
  regle: number;
  reste: number;
  /** Compté depuis la date convenue avec le client s'il y en a une. */
  joursRetard: number;
  /** Suivi (phase 6C). */
  dateReport: string | null;
  motifReport: string | null;
  litige: boolean;
  motifLitige: string | null;
  remarque: string | null;
}

/** Ce qui a réglé une facture : un encaissement, un avoir ou un écart. */
export interface AffectationDocument {
  id: number;
  date: string;
  origine: "reglement" | "avoir" | "ecart";
  pieceId: number | null;
  pieceNumero: string | null;
  moyen: string | null;
  nature: NatureEcheance;
  montant: number;
}

export interface PaiementDocument extends PaiementResume {
  echeances: EcheanceDocument[];
  affectations: AffectationDocument[];
}

export interface ImputationAvoir {
  id: number;
  date: string;
  echeanceId: number;
  factureId: number;
  factureNumero: string | null;
  nature: NatureEcheance;
  montant: number;
}

/** Avoir émis : imputations et crédit restant au client. */
export interface CreditAvoir {
  montant: number;
  impute: number;
  libre: number;
  imputations: ImputationAvoir[];
}

/** Acompte reçu sur un devis ou une commande, avant sa facture. */
export interface AcompteRecu {
  id: number;
  numero: string;
  date: string;
  montant: number;
  libre: number;
}

/** Échéance restant à payer. */
export interface EcheanceOuverte {
  id: number;
  documentId: number;
  numero: string | null;
  dateDocument: string;
  nature: NatureEcheance;
  dateEcheance: string;
  montant: number;
  regle: number;
  reste: number;
  joursRetard: number;
  moyenPrevu: string | null;
  clientId: number;
  clientCode: string;
  clientNom: string;
  objet: string | null;
  /** Suivi (phase 6C) : date convenue, litige, commentaire, dernière relance. */
  dateReport: string | null;
  litige: boolean;
  motifLitige: string | null;
  remarque: string | null;
  derniereRelanceNiveau: number | null;
  derniereRelanceDate: string | null;
}

/** Crédit encore libre du client : encaissement non affecté, avoir non imputé. */
export interface CreditLibre {
  type: "reglement" | "avoir";
  id: number;
  numero: string | null;
  date: string;
  montant: number;
  libre: number;
  clientId: number;
  clientCode: string;
  clientNom: string;
}

export interface SituationClient {
  clientId: number;
  echeances: EcheanceOuverte[];
  credits: CreditLibre[];
  totalDu: number;
  echu: number;
  creditLibre: number;
  solde: number;
  encoursMax: number | null;
  derniersReglements: ReglementResume[];
}

export interface SaisieAffectation {
  echeanceId: number;
  montant: number;
}

export interface SaisieReglement {
  clientId: number | null;
  date: string;
  moyen: string;
  montant: number;
  banqueId: number | null;
  reference: string | null;
  tireur: string | null;
  banqueEmettrice: string | null;
  deposerApresLe: string | null;
  documentLieId: number | null;
  remarque: string | null;
  affectations: SaisieAffectation[];
  /** Écarts qui soldent une échéance payée un peu moins (charge). */
  ecarts: SaisieAffectation[];
  /** Trop-perçu passé en produit. */
  ecartExcedent: number;
}

export interface ReglementResume {
  id: number;
  numero: string;
  date: string;
  clientId: number;
  clientCode: string;
  clientNom: string;
  moyen: string;
  moyenLibelle: string;
  montant: number;
  affecte: number;
  libre: number;
  banque: string | null;
  reference: string | null;
  documentLieNumero: string | null;
  factures: string[];
  /** Ne compte plus : rejeté (impayé) ou annulé (erreur de saisie). */
  rejete: boolean;
  /** Annulé pour une erreur de saisie : il n'a jamais compté. */
  annule: boolean;
  dateRejet: string | null;
  /** Chèque : tireur, banque du chèque, date avant laquelle il ne se remet pas en banque. */
  tireur: string | null;
  banqueEmettrice: string | null;
  deposerApresLe: string | null;
  /** Bordereau de remise du chèque (en préparation ou validé). */
  remiseId: number | null;
  remiseNumero: string | null;
  remiseValidee: boolean;
  dateRemise: string | null;
}

export interface AffectationReglement {
  id: number;
  echeanceId: number | null;
  documentId: number | null;
  numero: string | null;
  nature: NatureEcheance | null;
  date: string;
  montant: number;
  ecart: boolean;
}

export interface ReglementDetail extends ReglementResume {
  banqueId: number | null;
  documentLieId: number | null;
  remarque: string | null;
  affectations: AffectationReglement[];
  /** Motif du rejet ou de l'annulation. */
  motifRejet: string | null;
  /** Quand le rejet ou l'annulation a été saisi (UTC). */
  rejetEnregistreLe: string | null;
  /** Règlement annulé que celui-ci corrige. */
  remplaceId: number | null;
  remplaceNumero: string | null;
  /** Règlement qui corrige celui-ci (annulé). */
  remplaceParId: number | null;
  remplaceParNumero: string | null;
  /** Peut encore être corrigé ou annulé (pas rejeté, pas remis en banque, exercice ouvert). */
  modifiable: boolean;
  /** Sa répartition sur les factures peut changer, même remis en banque. */
  affectable: boolean;
  /** Chèque remis en banque (bordereau validé). */
  depose: boolean;
  /** Crédit de ce règlement remboursé au client. */
  rembourse: number;
  avertissements: string[];
  creeLe: string;
  modifieLe: string;
}

export interface ParametresReglements {
  /** Écart de règlement toléré, en centimes. */
  ecartMax: number;
}

const gris = { badge: "bg-zinc-100 text-zinc-700 ring-zinc-500/20", point: "bg-zinc-400" };
const bleu = { badge: "bg-sky-50 text-sky-800 ring-sky-600/20", point: "bg-sky-500" };
const vert = { badge: "bg-emerald-50 text-emerald-800 ring-emerald-600/20", point: "bg-emerald-500" };
const ambre = { badge: "bg-amber-50 text-amber-800 ring-amber-600/20", point: "bg-amber-500" };
const rouge = { badge: "bg-rose-50 text-rose-800 ring-rose-600/20", point: "bg-rose-500" };

export const INFO_PAIEMENT: Record<EtatPaiement, InfoEtat> = {
  non_payee: { libelle: $localize`:accord avec « facture »|État du paiement d'une facture:Non payée`, ...gris },
  partielle: { libelle: $localize`:accord avec « facture »|État du paiement d'une facture:Partiellement payée`, ...ambre },
  payee: { libelle: $localize`:accord avec « facture »|État du paiement d'une facture:Payée`, ...vert },
  retenue: { libelle: $localize`:accord avec « facture »|État du paiement, payée sauf la retenue de garantie:Payée, retenue à libérer`, ...bleu },
};

/** Pastille « En retard », prioritaire sur l'état du paiement. */
export const INFO_RETARD: InfoEtat = { libelle: $localize`:Pastille d'une facture dont l'échéance est dépassée:En retard`, ...rouge };

export const LIBELLES_NATURE_ECHEANCE: Record<NatureEcheance, string> = {
  net: $localize`:Nature d'une échéance:Net à payer`,
  retenue: $localize`:Nature d'une échéance:Retenue de garantie`,
};

/** Bordereau de remise de chèques. */
export interface RemiseResume {
  id: number;
  /** Attribué à la validation. */
  numero: string | null;
  date: string;
  banqueId: number;
  banque: string;
  etat: "brouillon" | "validee";
  nombre: number;
  total: number;
  valideLe: string | null;
}

export interface RemiseDetail extends RemiseResume {
  remarque: string | null;
  cheques: ReglementResume[];
  avertissements: string[];
}

export interface SaisieRemise {
  date: string;
  banqueId: number | null;
  remarque: string | null;
  cheques: number[];
}

export interface SaisieCredit {
  type: "reglement" | "avoir";
  id: number;
  montant: number;
}

export interface SaisieRemboursement {
  clientId: number | null;
  date: string;
  moyen: string;
  montant: number;
  banqueId: number | null;
  reference: string | null;
  remarque: string | null;
  credits: SaisieCredit[];
}

/** Remboursement fait au client (chèque d'avoir, virement, espèces). */
export interface RemboursementResume {
  id: number;
  numero: string;
  date: string;
  clientId: number;
  clientCode: string;
  clientNom: string;
  moyen: string;
  moyenLibelle: string;
  montant: number;
  banque: string | null;
  reference: string | null;
  credits: string[];
  remarque: string | null;
  /** Annulé (erreur de saisie) : le crédit est redevenu libre. */
  annule: boolean;
  motifAnnulation: string | null;
  /** Peut encore être annulé. */
  modifiable: boolean;
}

/** Moyens d'un remboursement. */
export const MOYENS_REMBOURSEMENT: readonly { code: string; libelle: string }[] = [
  { code: "cheque", libelle: $localize`:Moyen de paiement:Chèque` },
  { code: "virement", libelle: $localize`:Moyen de paiement:Virement` },
  { code: "especes", libelle: $localize`:Moyen de paiement:Espèces` },
];

/** État d'un chèque reçu. */
export type EtatCheque = "a_remettre" | "differe" | "en_preparation" | "remis" | "rejete" | "annule";

export const INFO_CHEQUE: Record<EtatCheque, InfoEtat> = {
  a_remettre: { libelle: $localize`:accord avec « chèque »|État d'un chèque reçu, pas encore remis en banque:À remettre`, ...ambre },
  differe: { libelle: $localize`:État d'un chèque reçu à encaisser plus tard:Encaissement différé`, ...gris },
  en_preparation: { libelle: $localize`:État d'un chèque reçu:Sur un bordereau en préparation`, ...bleu },
  remis: { libelle: $localize`:accord avec « chèque »|État d'un chèque reçu:Remis en banque`, ...vert },
  rejete: { libelle: $localize`:accord avec « chèque »|État d'un chèque reçu, refusé par la banque:Rejeté`, ...rouge },
  annule: { libelle: $localize`:accord avec « chèque »|État d'un chèque saisi par erreur, annulé:Annulé`, ...gris },
};

/** État d'un encaissement dans la liste : en vigueur, rejeté (impayé), annulé (erreur de saisie). */
export type EtatReglement = "valable" | "rejete" | "annule";

export function etatReglement(r: Pick<ReglementResume, "rejete" | "annule">): EtatReglement {
  return r.annule ? "annule" : r.rejete ? "rejete" : "valable";
}

export const INFO_REGLEMENT: Record<EtatReglement, InfoEtat> = {
  valable: { libelle: $localize`:accord avec « règlement »|État d'un règlement en vigueur:Enregistré`, ...vert },
  rejete: { libelle: $localize`:accord avec « règlement »|État d'un règlement impayé:Rejeté`, ...rouge },
  annule: { libelle: $localize`:accord avec « règlement »|État d'un règlement saisi par erreur:Annulé`, ...gris },
};

// --- États (étape 6D) : relevé, situation, balance âgée, débiteurs, à une date ----------------

export type NatureMouvement = "facture" | "avoir" | "reglement" | "rejet" | "remboursement" | "ecart" | "ecart_annule";

/** Une ligne du relevé de compte ; `solde` : après ce mouvement (positif : le client doit). */
export interface MouvementReleve {
  date: string;
  nature: NatureMouvement;
  pieceId: number | null;
  numero: string | null;
  libelle: string;
  echeance: string | null;
  debit: number;
  credit: number;
  solde: number;
}

export interface ReleveClient {
  clientId: number;
  clientCode: string;
  clientNom: string;
  du: string;
  au: string;
  soldeInitial: number;
  mouvements: MouvementReleve[];
  totalDebit: number;
  totalCredit: number;
  soldeFinal: number;
}

/** Élément ouvert du compte à une date : échéance due, ou crédit libre (reste en négatif). */
export interface ElementSituation {
  typeElement: "echeance" | "avoir" | "reglement";
  id: number;
  documentId: number | null;
  numero: string | null;
  date: string;
  nature: NatureEcheance | null;
  dateEcheance: string | null;
  montant: number;
  reste: number;
  joursRetard: number;
  litige: boolean;
}

export interface SituationCompte {
  clientId: number;
  clientCode: string;
  clientNom: string;
  au: string;
  elements: ElementSituation[];
  echu: number;
  aEchoir: number;
  credits: number;
  solde: number;
}

export interface LigneBalanceAgee {
  clientId: number;
  clientCode: string;
  clientNom: string;
  nonEchu: number;
  de1a30: number;
  de31a60: number;
  de61a90: number;
  plus90: number;
  du: number;
  credits: number;
  solde: number;
}

export interface BalanceAgee {
  au: string;
  lignes: LigneBalanceAgee[];
  total: LigneBalanceAgee;
}

export interface Debiteur {
  clientId: number;
  clientCode: string;
  clientNom: string;
  telephone: string | null;
  email: string | null;
  du: number;
  echu: number;
  credits: number;
  solde: number;
  nombreFactures: number;
  plusAncienneEcheance: string | null;
  retardMax: number;
  /** Jours entre la facture et son règlement, 12 derniers mois, pondérés par les montants. */
  delaiMoyen: number | null;
  dernierReglement: string | null;
  derniereRelanceNiveau: number | null;
  derniereRelanceDate: string | null;
  encoursMax: number | null;
  relancesSuspendues: boolean;
  litige: boolean;
}

/** Relevé (mouvements d'une période) ou situation (éléments ouverts à une date). */
export type ModeReleve = "releve" | "situation";
