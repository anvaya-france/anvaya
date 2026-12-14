/** Documents d'achat (phase 7, docs/achats.md) : demandes de prix et commandes fournisseurs (7A),
 *  réceptions et reste à recevoir (7B), factures et avoirs fournisseurs (7C). */
import { DECIMALES, TypeLigne, depuisUnites } from "../calcul/calcul";
import { TypeDocument } from "../ventes/ventes.model";

export type TypeAchat = "demande_prix" | "commande_fournisseur" | "bon_reception" | "facture_fournisseur" | "avoir_fournisseur";
export type EtatAchat = "brouillon" | "envoyee" | "acceptee" | "refusee" | "cloturee" | "annulee" | "valide" | "enregistree";
export type ActionAchat =
  | "modifier"
  | "supprimer"
  | "dupliquer"
  | "marquer_envoyee"
  | "rouvrir"
  | "accepter"
  | "refuser"
  | "cloturer"
  | "annuler"
  | "envoyer_email"
  | "receptionner"
  | "valider"
  | "facturer"
  | "enregistrer"
  | "creer_avoir";
export type LieuLivraison = "entreprise" | "chantier" | "autre";
/** Avancement des réceptions d'une commande, calculé d'après les réceptions validées. */
export type EtatReception = "sans_objet" | "aucune" | "partielle" | "complete";

/** Suivi d'une ligne de commande (sur une réception : de la ligne de commande reçue). */
export interface SuiviLigneAchat {
  ligneId: number;
  commande: number;
  recu: number;
  enPreparation: number;
  reste: number;
  disponible: number;
  recevable: boolean;
  /** Facturé (factures fournisseurs, brouillons compris). */
  facture: number;
}

/** Ce qu'une ligne de facture dit d'anormal face à la commande (signal, pas refus). */
export interface ControleLigne {
  ligneId: number;
  message: string;
}

/** Prix payé différent du prix connu chez ce fournisseur (facture enregistrée). */
export interface EcartPrix {
  ligneId: number;
  articleId: number;
  code: string | null;
  designation: string;
  ancienPrix: number | null;
  ancienneRemise: number | null;
  ancienNet: number | null;
  nouveauPrix: number;
  nouvelleRemise: number;
  nouveauNet: number;
  principal: boolean;
}

/** Ligne de commande qui reste à recevoir. */
export interface ElementARecevoir {
  commandeId: number;
  numero: string | null;
  date: string;
  dateLivraison: string | null;
  enRetard: boolean;
  fournisseurId: number;
  fournisseurNom: string;
  objet: string | null;
  origineVente: string | null;
  ligneId: number;
  code: string | null;
  designation: string;
  unite: string | null;
  commande: number;
  recu: number;
  enPreparation: number;
  reste: number;
  montantHtRestant: number;
}

/** Achats d'une ligne de devis ou de commande client, par article. */
export interface SuiviAchatVente {
  ligneVenteId: number;
  articleId: number | null;
  code: string | null;
  designation: string;
  unite: string | null;
  commande: number;
  recu: number;
}

export interface LigneAchat {
  id: number;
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
  tauxTva: number;
  montant: number | null;
  totalHt: number | null;
  compteAchat: string | null;
  ligneSourceId: number | null;
  lignePiloteId: number | null;
  ligneVenteId: number | null;
}

export interface SaisieLigneAchat {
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
  montant: number | null;
  compteAchat: string | null;
}

export interface SaisieAchat {
  type: TypeAchat;
  fournisseurId: number | null;
  date: string;
  contactId: number | null;
  objet: string | null;
  referenceFournisseur: string | null;
  dateLivraison: string | null;
  lieuLivraison: LieuLivraison;
  adresseLivraison: string | null;
  introduction: string | null;
  notes: string | null;
  notesInternes: string | null;
  documentVenteId: number | null;
  numeroFournisseur?: string | null;
  dateReception?: string | null;
  dateEcheance?: string | null;
  lignes: SaisieLigneAchat[];
}

export interface TvaAchat {
  tauxTvaId: number | null;
  tauxTva: number;
  baseHt: number;
  tva: number;
}

export interface LienAchat {
  sens: "source" | "suite";
  type: TypeAchat;
  id: number;
  numero: string | null;
  date: string;
  etat: EtatAchat;
  totalHt: number;
}

export interface FichierAchat {
  id: number;
  version: number;
  origine: "envoi" | "piece_fournisseur" | "original_pdp" | "lisible_pdp";
  nomFichier: string;
  mime: string;
  taille: number;
  creeLe: string;
}

/**
 * La facture du fournisseur à afficher : la pièce jointe, sinon le rendu PDF (ou l'original, s'il
 * est en PDF) d'une facture reçue par la plateforme (7E).
 */
export function pieceAffichee(fichiers: FichierAchat[]): FichierAchat | null {
  return (
    fichiers.find((f) => f.origine === "piece_fournisseur") ??
    fichiers.find((f) => f.origine === "lisible_pdp") ??
    fichiers.find((f) => f.origine === "original_pdp" && f.mime === "application/pdf") ??
    null
  );
}

export interface DocumentAchat {
  id: number;
  type: TypeAchat;
  numero: string | null;
  date: string;
  etat: EtatAchat;
  fournisseurId: number;
  fournisseurCode: string;
  fournisseurNom: string;
  fournisseurSiret: string | null;
  fournisseurTva: string | null;
  fournisseurAdresse: string | null;
  notreNumeroClient: string | null;
  contactId: number | null;
  contact: string | null;
  objet: string | null;
  referenceFournisseur: string | null;
  dateLivraison: string | null;
  lieuLivraison: LieuLivraison;
  adresseLivraison: string | null;
  categorieComptableId: number | null;
  conditionPaiementId: number | null;
  conditionPaiement: string | null;
  documentVenteId: number | null;
  origineVente: { id: number; type: TypeDocument; numero: string | null; clientNom: string } | null;
  numeroFournisseur: string | null;
  dateReception: string | null;
  dateEcheance: string | null;
  enregistreLe: string | null;
  controles: ControleLigne[];
  ecartsPrix: EcartPrix[];
  reglement: ReglementAchat | null;
  motif: string | null;
  introduction: string | null;
  notes: string | null;
  notesInternes: string | null;
  totalHt: number;
  totalTva: number;
  totalTtc: number;
  tva: TvaAchat[];
  lignes: LigneAchat[];
  suivi: SuiviLigneAchat[];
  reception: EtatReception | null;
  liens: LienAchat[];
  fichiers: FichierAchat[];
  actions: ActionAchat[];
  envoyeLe: string | null;
  creeLe: string;
  modifieLe: string;
}

export interface DocumentAchatResume {
  id: number;
  type: TypeAchat;
  numero: string | null;
  date: string;
  etat: EtatAchat;
  fournisseurId: number;
  fournisseurCode: string;
  fournisseurNom: string;
  objet: string | null;
  referenceFournisseur: string | null;
  dateLivraison: string | null;
  totalHt: number;
  totalTtc: number;
  origineVente: string | null;
  sourceNumero: string | null;
  numeroFournisseur: string | null;
  dateEcheance: string | null;
  /** Facture ou avoir enregistré : reste à payer (à imputer). */
  reste: number | null;
  reception: EtatReception | null;
  modifiable: boolean;
  supprimable: boolean;
  /** Réception validée pas encore facturée. */
  facturable: boolean;
}

/** Article choisi sur une ligne d'achat : ce que le fournisseur en dit. */
export interface LigneAchatPreparee {
  articleId: number;
  code: string | null;
  designation: string;
  description: string | null;
  unite: string | null;
  nature: string | null;
  prixUnitaire: number;
  remise: number;
  tauxTvaId: number | null;
  tauxTva: number;
  compteAchat: string | null;
  conditionnement: number | null;
  prixDuFournisseur: boolean;
}

export interface FournisseurPropose {
  fournisseurId: number;
  nom: string;
  reference: string | null;
  prixNet: number;
  conditionnement: number | null;
  principal: boolean;
}

export interface LigneACommander {
  ligneVenteId: number;
  articleId: number;
  code: string;
  designation: string;
  unite: string | null;
  quantiteVendue: number;
  quantiteCommandee: number;
  quantiteProposee: number;
  fournisseurId: number | null;
  fournisseurs: FournisseurPropose[];
  ouvrage: string | null;
}

export interface PropositionCommandes {
  documentVenteId: number;
  numero: string | null;
  clientNom: string;
  adresseChantier: string | null;
  lignes: LigneACommander[];
  avertissements: string[];
}

export interface DemandeCommandes {
  documentVenteId: number;
  lieuLivraison: LieuLivraison;
  dateLivraison: string | null;
  lignes: { ligneVenteId: number; articleId: number; fournisseurId: number; quantite: number }[];
}

export interface InfoTypeAchat {
  libelle: string;
  pluriel: string;
  route: string;
  nouveau: string;
  aucun: string;
  feminin: boolean;
}

export const INFO_TYPE_ACHAT: Record<TypeAchat, InfoTypeAchat> = {
  demande_prix: { libelle: "Demande de prix", pluriel: "Demandes de prix", route: "/demandes-prix", nouveau: "Nouvelle demande de prix", aucun: "Aucune demande de prix", feminin: true },
  commande_fournisseur: {
    libelle: "Commande fournisseur",
    pluriel: "Commandes fournisseurs",
    route: "/commandes-fournisseurs",
    nouveau: "Nouvelle commande",
    aucun: "Aucune commande fournisseur",
    feminin: true,
  },
  bon_reception: { libelle: "Bon de réception", pluriel: "Réceptions", route: "/receptions", nouveau: "Nouvelle réception", aucun: "Aucune réception", feminin: false },
  facture_fournisseur: {
    libelle: "Facture fournisseur",
    pluriel: "Factures fournisseurs",
    route: "/factures-fournisseurs",
    nouveau: "Nouvelle facture",
    aucun: "Aucune facture fournisseur",
    feminin: true,
  },
  avoir_fournisseur: { libelle: "Avoir fournisseur", pluriel: "Avoirs fournisseurs", route: "/avoirs-fournisseurs", nouveau: "Nouvel avoir", aucun: "Aucun avoir fournisseur", feminin: false },
};

const gris = "bg-zinc-100 text-zinc-700 ring-zinc-500/20";
const bleu = "bg-sky-50 text-sky-800 ring-sky-600/20";
const vert = "bg-emerald-50 text-emerald-800 ring-emerald-600/20";
const rouge = "bg-rose-50 text-rose-800 ring-rose-600/20";
const ambre = "bg-amber-50 text-amber-800 ring-amber-600/20";

export const INFO_ETAT_ACHAT: Record<EtatAchat, { libelle: string; badge: string }> = {
  brouillon: { libelle: "Brouillon", badge: gris },
  envoyee: { libelle: "Envoyée", badge: bleu },
  acceptee: { libelle: "Acceptée", badge: vert },
  refusee: { libelle: "Refusée", badge: rouge },
  cloturee: { libelle: "Clôturée", badge: gris },
  annulee: { libelle: "Annulée", badge: rouge },
  valide: { libelle: "Validé", badge: vert },
  enregistree: { libelle: "Enregistrée", badge: vert },
};

export const LIBELLES_LIEU_LIVRAISON: Record<LieuLivraison, string> = {
  entreprise: "À l'entreprise",
  chantier: "Sur le chantier",
  autre: "Autre adresse",
};

export const INFO_RECEPTION: Record<EtatReception, { libelle: string; badge: string }> = {
  aucune: { libelle: "Non reçue", badge: gris },
  partielle: { libelle: "Partiellement reçue", badge: ambre },
  complete: { libelle: "Reçue", badge: vert },
  sans_objet: { libelle: "Rien à recevoir", badge: gris },
};

/** « Cdé 4 · reçu 2 · reste 2 » sous une ligne de commande ; sur une réception, ce qui est déjà
 *  reçu par ailleurs (hors cette réception si elle est validée). */
export function texteSuiviAchat(s: SuiviLigneAchat, quantiteLigne: number, reception: boolean, valide: boolean): string {
  const q = (x: number) => depuisUnites(x, DECIMALES.quantite);
  if (reception) {
    const autres = Math.max(s.recu - (valide ? quantiteLigne : 0), 0);
    return `Cdé ${q(s.commande)} · déjà reçu ${q(autres)} · reste ${q(Math.max(s.commande - autres, 0))}`;
  }
  const parties = [`Cdé ${q(s.commande)}`, `reçu ${q(s.recu)}`];
  if (s.enPreparation) parties.push(`en préparation ${q(s.enPreparation)}`);
  parties.push(`reste ${q(s.reste)}`);
  return parties.join(" · ");
}

/** Libellé de l'état, accordé : « Envoyé » pour un bon de réception. */
export const libelleEtatAchat = (etat: EtatAchat, type: TypeAchat) => {
  const l = INFO_ETAT_ACHAT[etat].libelle;
  return INFO_TYPE_ACHAT[type].feminin || !l.endsWith("e") || etat === "valide" ? l : l.slice(0, -1);
};

/** Quantité arrondie au multiple supérieur du conditionnement (millièmes). */
export const arrondirAuConditionnement = (quantite: number, conditionnement: number | null) =>
  conditionnement && conditionnement > 0 ? Math.ceil(quantite / conditionnement) * conditionnement : quantite;

// ---------------------------------------------------------------------------
// Paiements fournisseurs et virements SEPA (7D)
// ---------------------------------------------------------------------------

export interface EcheanceFournisseur {
  id: number;
  documentId: number;
  numero: string | null;
  numeroFournisseur: string | null;
  fournisseurId: number;
  fournisseurNom: string;
  dateFacture: string;
  dateEcheance: string;
  montant: number;
  reste: number;
  moyenPrevu: string | null;
  enRetard: boolean;
  /** Le fournisseur a un IBAN valide (virement SEPA possible). */
  iban: boolean;
}

export interface AvoirDisponible {
  id: number;
  numero: string | null;
  numeroFournisseur: string | null;
  date: string;
  montant: number;
  libre: number;
}

export interface SaisiePaiement {
  fournisseurId: number | null;
  date: string;
  moyen: string;
  montant: number;
  banqueId: number | null;
  reference: string | null;
  dateDebit: string | null;
  remarque: string | null;
  affectations: { echeanceId: number; montant: number }[];
  avoirs: { avoirId: number; echeanceId: number; montant: number }[];
}

export interface SaisieRemboursement {
  avoirId: number;
  date: string;
  moyen: string;
  montant: number;
  banqueId: number | null;
  reference: string | null;
}

export interface PaiementResume {
  id: number;
  numero: string;
  sens: "paiement" | "remboursement";
  fournisseurId: number;
  fournisseurNom: string;
  date: string;
  moyen: string;
  moyenLibelle: string;
  montant: number;
  affecte: number;
  banque: string | null;
  reference: string | null;
  dateDebit: string | null;
  virementId: number | null;
  virementNumero: string | null;
  aDebiter: boolean;
}

export interface AffectationFournisseur {
  id: number;
  creditType: "paiement" | "avoir";
  paiementId: number | null;
  paiementNumero: string | null;
  avoirId: number | null;
  avoirNumero: string | null;
  documentId: number | null;
  factureNumero: string | null;
  numeroFournisseur: string | null;
  montant: number;
  date: string;
}

export interface PaiementDetail extends PaiementResume {
  banqueId: number | null;
  remarque: string | null;
  affectations: AffectationFournisseur[];
  supprimable: boolean;
  virementExporte: boolean;
}

export interface ResultatPaiement {
  paiement: PaiementDetail | null;
  avoirsImputes: number;
}

export interface ReglementAchat {
  montant: number;
  regle: number;
  reste: number;
  dateEcheance: string | null;
  affectations: AffectationFournisseur[];
}

export interface SaisieVirement {
  banqueId: number | null;
  dateExecution: string;
  echeances: { echeanceId: number; montant: number }[];
}

export interface VirementSepa {
  id: number;
  numero: string;
  banqueId: number;
  banqueNom: string;
  dateExecution: string;
  format: string;
  etat: "prepare" | "exporte";
  nombre: number;
  total: number;
  nomFichier: string;
  creeLe: string;
  exporteLe: string | null;
  paiements: PaiementResume[];
}

export interface MouvementFournisseur {
  date: string;
  type: "facture" | "avoir" | "paiement" | "remboursement";
  id: number;
  numero: string | null;
  libelle: string;
  du: number;
  regle: number;
  solde: number;
}

export interface CompteFournisseur {
  fournisseurId: number;
  au: string;
  aPayer: number;
  enRetard: number;
  avoirs: number;
  solde: number;
  mouvements: MouvementFournisseur[];
}

/**
 * Répartition d'un paiement : les avoirs (dans l'ordre) s'imputent d'abord sur les factures
 * choisies (dans l'ordre), le paiement solde le reste. `aRegler` : montant à régler par échéance.
 */
export function repartirPaiement(
  aRegler: { echeanceId: number; montant: number }[],
  avoirs: { avoirId: number; libre: number }[],
): { avoirs: { avoirId: number; echeanceId: number; montant: number }[]; affectations: { echeanceId: number; montant: number }[]; montant: number } {
  const restes = aRegler.map((a) => ({ ...a }));
  const imputations: { avoirId: number; echeanceId: number; montant: number }[] = [];
  for (const avoir of avoirs) {
    let libre = avoir.libre;
    for (const r of restes) {
      if (libre <= 0) break;
      const part = Math.min(libre, r.montant);
      if (part <= 0) continue;
      imputations.push({ avoirId: avoir.avoirId, echeanceId: r.echeanceId, montant: part });
      r.montant -= part;
      libre -= part;
    }
  }
  const affectations = restes.filter((r) => r.montant > 0);
  return { avoirs: imputations, affectations, montant: affectations.reduce((t, a) => t + a.montant, 0) };
}
