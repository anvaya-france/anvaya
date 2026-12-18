/**
 * Relances (phase 6C) : miroir des types de src-tauri/src/relances/model.rs.
 * Montants en centimes, taux en centièmes de pourcent, dates ISO. Règles : docs/relances.md.
 */
import type { NatureEcheance } from "../reglements/reglements.model";

export type CanalRelance = "lettre" | "email" | "telephone";

export interface ParametresRelances {
  tauxPenalites: number;
  indemnite: boolean;
  delaiPaiementJours: number;
  montantMinimum: number;
  intervalleMinJours: number;
  objetReleve: string;
  corpsReleve: string;
}

export interface NiveauRelance {
  niveau: number;
  libelle: string;
  delaiJours: number;
  canal: "email" | "lettre";
  objetLettre: string;
  corpsLettre: string;
  objetEmail: string;
  corpsEmail: string;
  joindreFactures: boolean;
  penalites: boolean;
  recommande: boolean;
}

export interface ReglagesRelances {
  parametres: ParametresRelances;
  niveaux: NiveauRelance[];
}

export interface VariableRelance {
  nom: string;
  description: string;
}

export interface EcheanceRelancee {
  echeanceId: number;
  documentId: number;
  numero: string | null;
  dateDocument: string;
  nature: NatureEcheance;
  dateEcheance: string;
  montant: number;
  regle: number;
  reste: number;
  joursRetard: number;
  niveauPrecedent: number;
  penalites: number;
  indemnite: number;
}

export interface DerniereRelance {
  id: number;
  numero: string;
  date: string;
  niveau: number;
  canal: CanalRelance;
}

export interface Proposition {
  clientId: number;
  clientCode: string;
  clientNom: string;
  professionnel: boolean;
  email: string | null;
  niveau: number;
  libelleNiveau: string;
  canal: "email" | "lettre";
  echeances: EcheanceRelancee[];
  totalDu: number;
  penalites: number;
  indemnites: number;
  totalReclame: number;
  dateLimite: string;
  derniereRelance: DerniereRelance | null;
  aFaire: boolean;
  avertissements: string[];
}

export interface DemandeRelance {
  clientId: number;
  niveau: number;
  canal: CanalRelance;
  note: string | null;
}

export interface RelanceResume {
  id: number;
  numero: string;
  date: string;
  clientId: number;
  clientCode: string;
  clientNom: string;
  niveau: number;
  libelleNiveau: string;
  canal: CanalRelance;
  destinataire: string | null;
  totalDu: number;
  penalites: number;
  indemnites: number;
  totalReclame: number;
  statutEnvoi: "a_envoyer" | "envoye" | "echec" | null;
  erreurEnvoi: string | null;
  factures: string[];
}

export interface ResultatRelance {
  clientId: number;
  clientNom: string;
  relance: RelanceResume | null;
  erreur: string | null;
}

export interface SaisieSuiviEcheance {
  litige: boolean;
  motifLitige: string | null;
  dateReport: string | null;
  motifReport: string | null;
  remarque: string | null;
}

export interface SuspensionClient {
  suspendues: boolean;
  motif: string | null;
}

export const LIBELLES_CANAL: Record<CanalRelance, string> = {
  lettre: $localize`:Canal d'une relance:Lettre`,
  email: $localize`:Canal d'une relance:Email`,
  telephone: $localize`:Canal d'une relance:Téléphone`,
};

export const LIBELLES_STATUT_ENVOI: Record<NonNullable<RelanceResume["statutEnvoi"]>, string> = {
  a_envoyer: $localize`:État de l'envoi d'une relance:À envoyer`,
  envoye: $localize`:accord avec « envoi »|État de l'envoi d'une relance:Envoyé`,
  echec: $localize`:État de l'envoi d'une relance:Échec de l'envoi`,
};
