/**
 * Factures reçues des fournisseurs par la plateforme (étape 7E, docs/facture-electronique.md
 * « Réception ») : la boîte « Factures reçues », la fiche, les réponses à la plateforme.
 */
import { selonNombre } from "../i18n/pluriel";
import { EvenementPdp } from "./pdp.model";

/** Où en est une facture reçue. */
export type EtatRecue = "a_traiter" | "enregistree" | "approuvee" | "en_litige" | "refusee" | "paiement_transmis";

export const INFO_ETAT_RECUE: Record<EtatRecue, { libelle: string; badge: string }> = {
  a_traiter: { libelle: $localize`:État d'une facture reçue:À traiter`, badge: "bg-amber-50 text-amber-900 ring-amber-200" },
  enregistree: { libelle: $localize`:accord avec « facture »|État d'une facture reçue:Enregistrée`, badge: "bg-sky-50 text-sky-800 ring-sky-200" },
  approuvee: { libelle: $localize`:accord avec « facture »|État d'une facture reçue:Approuvée`, badge: "bg-emerald-50 text-emerald-800 ring-emerald-200" },
  en_litige: { libelle: $localize`:État d'une facture reçue:En litige`, badge: "bg-orange-50 text-orange-800 ring-orange-200" },
  refusee: { libelle: $localize`:accord avec « facture »|État d'une facture reçue:Refusée`, badge: "bg-rose-50 text-rose-800 ring-rose-200" },
  paiement_transmis: { libelle: $localize`:État d'une facture reçue:Paiement transmis`, badge: "bg-emerald-50 text-emerald-800 ring-emerald-200" },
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
  { code: "MONTANT_ERR", libelle: $localize`:Motif de refus d'une facture reçue:Montant erroné` },
  { code: "MONTANTTOTAL_ERR", libelle: $localize`:Motif de refus d'une facture reçue:Montant total erroné` },
  { code: "CALCUL_ERR", libelle: $localize`:Motif de refus d'une facture reçue:Erreur de calcul` },
  { code: "TX_TVA_ERR", libelle: $localize`:Motif de refus d'une facture reçue:Taux de TVA erroné` },
  { code: "PU_ERR", libelle: $localize`:Motif de refus d'une facture reçue:Prix unitaire erroné` },
  { code: "REM_ERR", libelle: $localize`:Motif de refus d'une facture reçue:Remise erronée` },
  { code: "QTE_ERR", libelle: $localize`:Motif de refus d'une facture reçue:Quantité erronée` },
  { code: "ART_ERR", libelle: $localize`:Motif de refus d'une facture reçue:Article erroné` },
  { code: "LIVR_INCOMP", libelle: $localize`:Motif de refus d'une facture reçue:Livraison incomplète` },
  { code: "QUALITE_ERR", libelle: $localize`:Motif de refus d'une facture reçue:Qualité non conforme` },
  { code: "REF_ERR", libelle: $localize`:Motif de refus d'une facture reçue:Référence erronée` },
  { code: "REF_CT_ABSENT", libelle: $localize`:Motif de refus d'une facture reçue:Référence de contrat absente` },
  { code: "CONTRAT_TERM", libelle: $localize`:Motif de refus d'une facture reçue:Contrat terminé` },
  { code: "JUSTIF_ABS", libelle: $localize`:Motif de refus d'une facture reçue:Justificatif absent` },
  { code: "MODPAI_ERR", libelle: $localize`:Motif de refus d'une facture reçue:Mode de paiement erroné` },
  { code: "COORD_BANC_ERR", libelle: $localize`:Motif de refus d'une facture reçue:Coordonnées bancaires erronées` },
  { code: "ADR_ERR", libelle: $localize`:Motif de refus d'une facture reçue:Adresse erronée` },
  { code: "SIRET_ERR", libelle: $localize`:Motif de refus d'une facture reçue:SIRET erroné` },
  { code: "DEST_ERR", libelle: $localize`:Motif de refus d'une facture reçue:Destinataire erroné` },
  { code: "DEST_INC", libelle: $localize`:Motif de refus d'une facture reçue:Destinataire inconnu` },
  { code: "EMMET_INC", libelle: $localize`:Motif de refus d'une facture reçue:Émetteur inconnu` },
  { code: "TRANSAC_INC", libelle: $localize`:Motif de refus d'une facture reçue:Transaction inconnue` },
  { code: "DOUBLON", libelle: $localize`:Motif de refus d'une facture reçue:Facture en double` },
  { code: "NON_CONFORME", libelle: $localize`:Motif de refus d'une facture reçue:Facture non conforme` },
  { code: "AUTRE", libelle: $localize`:Motif de refus d'une facture reçue:Autre motif` },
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
export const TEXTES_REPONSE: Record<ReponseRecue, { bouton: string; titre: (numero: string) => string; succes: string; motif: boolean }> = {
  approuvee: {
    bouton: $localize`:Bouton, facture reçue:Approuver`,
    titre: (numero) => $localize`Approuver la facture ${numero}:numero:`,
    succes: $localize`Facture approuvée : le fournisseur en est informé.`,
    motif: false,
  },
  en_litige: {
    bouton: $localize`:Bouton, facture reçue:Mettre en litige…`,
    titre: (numero) => $localize`Mettre la facture en litige ${numero}:numero:`,
    succes: $localize`Litige signalé au fournisseur.`,
    motif: true,
  },
  refusee: {
    bouton: $localize`:Bouton, facture reçue:Refuser…`,
    titre: (numero) => $localize`Refuser la facture ${numero}:numero:`,
    succes: $localize`Facture refusée : le fournisseur doit émettre un avoir.`,
    motif: true,
  },
  paiement_transmis: {
    bouton: $localize`:Bouton, facture reçue:Paiement transmis`,
    titre: (numero) => $localize`Signaler le paiement ${numero}:numero:`,
    succes: $localize`Paiement signalé au fournisseur.`,
    motif: false,
  },
};

/** Message après une lecture des factures reçues (rien : `null`). */
export function messageReception(r: ReceptionPdp): string | null {
  if (r.nouvelles === 0) return null;
  return selonNombre(r.nouvelles, {
    one: $localize`Une nouvelle facture reçue par la plateforme.`,
    other: $localize`${r.nouvelles}:nombre: nouvelles factures reçues par la plateforme.`,
  });
}
