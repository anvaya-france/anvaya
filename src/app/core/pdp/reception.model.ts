/**
 * Factures reçues des fournisseurs par la plateforme (étape 7E, docs/facture-electronique.md
 * « Réception ») : la boîte « Factures reçues », la fiche, les réponses à la plateforme.
 */
import { EvenementPdp } from "./pdp.model";

/** Où en est une facture reçue. */
export type EtatRecue = "a_traiter" | "enregistree" | "approuvee" | "en_litige" | "refusee" | "paiement_transmis";

export const INFO_ETAT_RECUE: Record<EtatRecue, { libelle: string; badge: string }> = {
  a_traiter: { libelle: "À traiter", badge: "bg-amber-50 text-amber-900 ring-amber-200" },
  enregistree: { libelle: "Enregistrée", badge: "bg-sky-50 text-sky-800 ring-sky-200" },
  approuvee: { libelle: "Approuvée", badge: "bg-emerald-50 text-emerald-800 ring-emerald-200" },
  en_litige: { libelle: "En litige", badge: "bg-orange-50 text-orange-800 ring-orange-200" },
  refusee: { libelle: "Refusée", badge: "bg-rose-50 text-rose-800 ring-rose-200" },
  paiement_transmis: { libelle: "Paiement transmis", badge: "bg-emerald-50 text-emerald-800 ring-emerald-200" },
};

export type ActionRecue = "creer_fournisseur" | "enregistrer" | "approuver" | "mettre_en_litige" | "refuser" | "paiement_transmis";

/** Réponse de l'acheteur envoyée à la plateforme. */
export type ReponseRecue = "approuvee" | "en_litige" | "refusee" | "paiement_transmis";

export interface SaisieReponseRecue {
  reponse: ReponseRecue;
  motif: string | null;
  commentaire: string | null;
}

/**
 * Motifs de refus et de litige (norme XP Z12-012, annexe 7 des spécifications externes DGFiP) :
 * ceux qui servent entre entreprises. Même liste que `pdp/reception.rs`.
 */
export const MOTIFS_REPONSE: { code: string; libelle: string }[] = [
  { code: "MONTANT_ERR", libelle: "Montant erroné" },
  { code: "MONTANTTOTAL_ERR", libelle: "Montant total erroné" },
  { code: "CALCUL_ERR", libelle: "Erreur de calcul" },
  { code: "TX_TVA_ERR", libelle: "Taux de TVA erroné" },
  { code: "PU_ERR", libelle: "Prix unitaire erroné" },
  { code: "REM_ERR", libelle: "Remise erronée" },
  { code: "QTE_ERR", libelle: "Quantité erronée" },
  { code: "ART_ERR", libelle: "Article erroné" },
  { code: "LIVR_INCOMP", libelle: "Livraison incomplète" },
  { code: "QUALITE_ERR", libelle: "Qualité non conforme" },
  { code: "REF_ERR", libelle: "Référence erronée" },
  { code: "REF_CT_ABSENT", libelle: "Référence de contrat absente" },
  { code: "CONTRAT_TERM", libelle: "Contrat terminé" },
  { code: "JUSTIF_ABS", libelle: "Justificatif absent" },
  { code: "MODPAI_ERR", libelle: "Mode de paiement erroné" },
  { code: "COORD_BANC_ERR", libelle: "Coordonnées bancaires erronées" },
  { code: "ADR_ERR", libelle: "Adresse erronée" },
  { code: "SIRET_ERR", libelle: "SIRET erroné" },
  { code: "DEST_ERR", libelle: "Destinataire erroné" },
  { code: "DEST_INC", libelle: "Destinataire inconnu" },
  { code: "EMMET_INC", libelle: "Émetteur inconnu" },
  { code: "TRANSAC_INC", libelle: "Transaction inconnue" },
  { code: "DOUBLON", libelle: "Facture en double" },
  { code: "NON_CONFORME", libelle: "Facture non conforme" },
  { code: "AUTRE", libelle: "Autre motif" },
];

export interface FactureRecueResume {
  id: number;
  identifiantPdp: string;
  environnement: string;
  avoir: boolean;
  typeCode: string | null;
  numero: string;
  dateEmission: string;
  dateEcheance: string | null;
  fournisseurNom: string;
  fournisseurSiren: string | null;
  fournisseurId: number | null;
  devise: string;
  totalHt: number;
  totalTva: number;
  totalTtc: number;
  aPayer: number;
  referenceCommande: string | null;
  documentAchatId: number | null;
  documentNumero: string | null;
  documentEnregistre: boolean;
  etat: EtatRecue;
  statut: string | null;
  recueLe: string;
}

/** Ligne lue (quantité en millièmes, prix en 1/10 000 €, montants en centimes, taux en centièmes). */
export interface LigneRecue {
  reference: string | null;
  designation: string;
  description: string | null;
  quantite: number;
  unite: string | null;
  prixUnitaire: number | null;
  totalHt: number;
  tauxTva: number;
  categorieTva: string | null;
}

export interface TvaRecue {
  categorie: string | null;
  taux: number;
  baseHt: number;
  tva: number;
  motifExoneration: string | null;
}

export interface FichierRecu {
  id: number;
  format: "original" | "lisible";
  nomFichier: string;
  mime: string;
  taille: number;
}

export interface FactureRecue extends FactureRecueResume {
  fournisseurTva: string | null;
  fournisseurPays: string | null;
  fournisseurAdresse: string | null;
  fournisseurCode: string | null;
  fournisseurRaisonSociale: string | null;
  iban: string | null;
  conditionsPaiement: string | null;
  commandeId: number | null;
  commandeNumero: string | null;
  notes: string[];
  lignes: LigneRecue[];
  tva: TvaRecue[];
  evenements: EvenementPdp[];
  fichiers: FichierRecu[];
  pdfId: number | null;
  payee: boolean;
  actions: ActionRecue[];
}

/** Fiche fournisseur préremplie d'après une facture reçue. */
export interface FournisseurPropose {
  raisonSociale: string;
  siret: string | null;
  tvaIntracom: string | null;
  email: string | null;
  telephone: string | null;
  adresse: { ligne1: string | null; ligne2: string | null; codePostal: string | null; ville: string | null; pays: string };
  iban: string | null;
  bic: string | null;
}

/** Résultat d'une lecture des factures reçues. */
export interface ReceptionPdp {
  nouvelles: number;
  misesAJour: number;
}

/** Les réponses, comme on les écrit sur les boutons et dans les confirmations. */
export const TEXTES_REPONSE: Record<ReponseRecue, { bouton: string; titre: string; succes: string; motif: boolean }> = {
  approuvee: { bouton: "Approuver", titre: "Approuver la facture", succes: "Facture approuvée : le fournisseur en est informé.", motif: false },
  en_litige: { bouton: "Mettre en litige…", titre: "Mettre la facture en litige", succes: "Litige signalé au fournisseur.", motif: true },
  refusee: { bouton: "Refuser…", titre: "Refuser la facture", succes: "Facture refusée : le fournisseur doit émettre un avoir.", motif: true },
  paiement_transmis: { bouton: "Paiement transmis", titre: "Signaler le paiement", succes: "Paiement signalé au fournisseur.", motif: false },
};

/** Message après une lecture des factures reçues (rien : `null`). */
export function messageReception(r: ReceptionPdp): string | null {
  if (r.nouvelles === 0) return null;
  return r.nouvelles === 1 ? "Une nouvelle facture reçue par la plateforme." : `${r.nouvelles} nouvelles factures reçues par la plateforme.`;
}
