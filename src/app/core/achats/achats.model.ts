/** Documents d'achat (phase 7, docs/achats.md) : demandes de prix et commandes fournisseurs (7A),
 *  réceptions et reste à recevoir (7B), factures et avoirs fournisseurs (7C). */
import { DECIMALES, TypeLigne, depuisUnites } from "../calcul/calcul";
import { TypeDocument } from "../ventes/ventes.model";
import type { LangueDocument } from "../i18n/langue";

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
  /** Langue du document ; absente, celle du fournisseur (nouveau document) ou inchangée. */
  langue?: LangueDocument | null;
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
  /** Langue du document (PDF, e-mails), copiée du fournisseur à la création. */
  langue: LangueDocument;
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
  /**
   * Phrases entières accordées au type (docs/i18n.md) : l'accord en genre change d'une langue à
   * l'autre (une commande, un pedido ; un avoir, una factura rectificativa).
   */
  textes: TextesTypeAchat;
}

export interface TextesTypeAchat {
  /** « Aucune demande de prix pour le moment » */
  aucunPourLeMoment: string;
  /** Onglet de la liste : « Toutes », « Tous ». */
  tous: string;
  /** « Demande de prix DP-1 enregistrée. » */
  enregistre: (numero: string) => string;
  /** Copie : « DP-2 créée à partir de DP-1. » */
  copieCreee: (numero: string, source: string) => string;
  /** « DP-1 supprimée. » */
  supprime: (numero: string) => string;
  /** « Demande de prix envoyée au fournisseur. » */
  envoye: string;
  /** « Rouverte : elle se modifie de nouveau. » */
  rouvert: string;
  /**
   * Devant le numéro du document d'achat dont celui-ci est issu : « Issue de demande de prix ».
   * Seuls les enchaînements possibles (demande → commande → réception → facture → avoir).
   */
  issuDe: Partial<Record<TypeAchat, string>>;
}

export const INFO_TYPE_ACHAT: Record<TypeAchat, InfoTypeAchat> = {
  demande_prix: {
    libelle: $localize`:Type de document d'achat:Demande de prix`,
    pluriel: $localize`:Type de document d'achat, au pluriel:Demandes de prix`,
    route: "/demandes-prix",
    nouveau: $localize`Nouvelle demande de prix`,
    textes: {
      aucunPourLeMoment: $localize`Aucune demande de prix pour le moment`,
      tous: $localize`:accord avec « demande de prix »|Onglet de liste qui montre toutes les demandes de prix:Toutes`,
      enregistre: (n) => $localize`Demande de prix ${n}:numero: enregistrée.`,
      copieCreee: (n, source) => $localize`:accord avec « demande de prix »|Copie d'une demande de prix:${n}:numero: créée à partir de ${source}:source:.`,
      supprime: (n) => $localize`:accord avec « demande de prix »|Demande de prix supprimée:${n}:numero: supprimée.`,
      envoye: $localize`Demande de prix envoyée au fournisseur.`,
      rouvert: $localize`:accord avec « demande de prix »|Demande de prix rouverte:Rouverte : elle se modifie de nouveau.`,
      issuDe: {},
    },
  },
  commande_fournisseur: {
    libelle: $localize`:Type de document d'achat:Commande fournisseur`,
    pluriel: $localize`:Type de document d'achat, au pluriel:Commandes fournisseurs`,
    route: "/commandes-fournisseurs",
    nouveau: $localize`Nouvelle commande`,
    textes: {
      aucunPourLeMoment: $localize`Aucune commande fournisseur pour le moment`,
      tous: $localize`:accord avec « commande fournisseur »|Onglet de liste qui montre toutes les commandes fournisseurs:Toutes`,
      enregistre: (n) => $localize`Commande fournisseur ${n}:numero: enregistrée.`,
      copieCreee: (n, source) => $localize`:accord avec « commande fournisseur »|Copie d'une commande fournisseur:${n}:numero: créée à partir de ${source}:source:.`,
      supprime: (n) => $localize`:accord avec « commande fournisseur »|Commande fournisseur supprimée:${n}:numero: supprimée.`,
      envoye: $localize`Commande fournisseur envoyée au fournisseur.`,
      rouvert: $localize`:accord avec « commande fournisseur »|Commande fournisseur rouverte:Rouverte : elle se modifie de nouveau.`,
      issuDe: {
        demande_prix: $localize`:accord avec « commande fournisseur »|Devant le numéro de la demande de prix d'origine:Issue de demande de prix`,
      },
    },
  },
  bon_reception: {
    libelle: $localize`:Type de document d'achat:Bon de réception`,
    pluriel: $localize`:Type de document d'achat, au pluriel:Réceptions`,
    route: "/receptions",
    nouveau: $localize`Nouvelle réception`,
    textes: {
      aucunPourLeMoment: $localize`Aucune réception pour le moment`,
      tous: $localize`:accord avec « réception »|Onglet de liste qui montre toutes les réceptions:Toutes`,
      enregistre: (n) => $localize`Bon de réception ${n}:numero: enregistré.`,
      copieCreee: (n, source) => $localize`:accord avec « bon de réception »|Copie d'un bon de réception:${n}:numero: créé à partir de ${source}:source:.`,
      supprime: (n) => $localize`:accord avec « bon de réception »|Bon de réception supprimé:${n}:numero: supprimé.`,
      envoye: $localize`Bon de réception envoyé au fournisseur.`,
      rouvert: $localize`:accord avec « bon de réception »|Bon de réception rouvert:Rouvert : il se modifie de nouveau.`,
      issuDe: {
        commande_fournisseur: $localize`:accord avec « bon de réception »|Devant le numéro de la commande fournisseur d'origine:Issu de commande fournisseur`,
      },
    },
  },
  facture_fournisseur: {
    libelle: $localize`:Type de document d'achat:Facture fournisseur`,
    pluriel: $localize`:Type de document d'achat, au pluriel:Factures fournisseurs`,
    route: "/factures-fournisseurs",
    nouveau: $localize`Nouvelle facture`,
    textes: {
      aucunPourLeMoment: $localize`Aucune facture fournisseur pour le moment`,
      tous: $localize`:accord avec « facture fournisseur »|Onglet de liste qui montre toutes les factures fournisseurs:Toutes`,
      enregistre: (n) => $localize`Facture fournisseur ${n}:numero: enregistrée.`,
      copieCreee: (n, source) => $localize`:accord avec « facture fournisseur »|Copie d'une facture fournisseur:${n}:numero: créée à partir de ${source}:source:.`,
      supprime: (n) => $localize`:accord avec « facture fournisseur »|Facture fournisseur supprimée:${n}:numero: supprimée.`,
      envoye: $localize`Facture fournisseur envoyée au fournisseur.`,
      rouvert: $localize`:accord avec « facture fournisseur »|Facture fournisseur rouverte:Rouverte : elle se modifie de nouveau.`,
      issuDe: {
        commande_fournisseur: $localize`:accord avec « facture fournisseur »|Devant le numéro de la commande fournisseur d'origine:Issue de commande fournisseur`,
        bon_reception: $localize`:accord avec « facture fournisseur »|Devant le numéro de la réception d'origine:Issue de réception`,
      },
    },
  },
  avoir_fournisseur: {
    libelle: $localize`:avoir (document)|Type de document d'achat:Avoir fournisseur`,
    pluriel: $localize`:avoir (document)|Type de document d'achat, au pluriel:Avoirs fournisseurs`,
    route: "/avoirs-fournisseurs",
    nouveau: $localize`Nouvel avoir`,
    textes: {
      aucunPourLeMoment: $localize`Aucun avoir fournisseur pour le moment`,
      tous: $localize`:accord avec « avoir fournisseur »|Onglet de liste qui montre tous les avoirs fournisseurs:Tous`,
      enregistre: (n) => $localize`Avoir fournisseur ${n}:numero: enregistré.`,
      copieCreee: (n, source) => $localize`:accord avec « avoir fournisseur »|Copie d'un avoir fournisseur:${n}:numero: créé à partir de ${source}:source:.`,
      supprime: (n) => $localize`:accord avec « avoir fournisseur »|Avoir fournisseur supprimé:${n}:numero: supprimé.`,
      envoye: $localize`Avoir fournisseur envoyé au fournisseur.`,
      rouvert: $localize`:accord avec « avoir fournisseur »|Avoir fournisseur rouvert:Rouvert : il se modifie de nouveau.`,
      issuDe: {
        facture_fournisseur: $localize`:accord avec « avoir fournisseur »|Devant le numéro de la facture fournisseur d'origine:Issu de facture fournisseur`,
      },
    },
  },
};

/**
 * Devant le numéro d'un document d'achat lié : « Issue de demande de prix » (`source`) ou
 * « Suite : réception » (`suite`), accordé au document affiché (`courant`).
 */
export function texteLienAchat(courant: TypeAchat, sens: LienAchat["sens"], lie: TypeAchat): string {
  if (sens === "source") return INFO_TYPE_ACHAT[courant].textes.issuDe[lie] ?? INFO_TYPE_ACHAT[lie].libelle;
  switch (lie) {
    case "demande_prix":
      return $localize`:Devant le numéro du document d'achat qui suit celui-ci:Suite : demande de prix`;
    case "commande_fournisseur":
      return $localize`:Devant le numéro du document d'achat qui suit celui-ci:Suite : commande fournisseur`;
    case "bon_reception":
      return $localize`:Devant le numéro du document d'achat qui suit celui-ci:Suite : réception`;
    case "facture_fournisseur":
      return $localize`:Devant le numéro du document d'achat qui suit celui-ci:Suite : facture fournisseur`;
    case "avoir_fournisseur":
      return $localize`:Devant le numéro du document d'achat qui suit celui-ci:Suite : avoir fournisseur`;
  }
}

const gris = "bg-zinc-100 text-zinc-700 ring-zinc-500/20";
const bleu = "bg-sky-50 text-sky-800 ring-sky-600/20";
const vert = "bg-emerald-50 text-emerald-800 ring-emerald-600/20";
const rouge = "bg-rose-50 text-rose-800 ring-rose-600/20";
const ambre = "bg-amber-50 text-amber-800 ring-amber-600/20";

/** États d'un document d'achat ; `libelle` sert aux onglets de liste (accordé au document : `libelleEtatAchat`). */
export const INFO_ETAT_ACHAT: Record<EtatAchat, { libelle: string; badge: string }> = {
  brouillon: { libelle: $localize`:État d'un document:Brouillon`, badge: gris },
  envoyee: { libelle: $localize`:accord avec « demande de prix »|État d'une demande de prix ou d'une commande fournisseur:Envoyée`, badge: bleu },
  acceptee: { libelle: $localize`:accord avec « demande de prix »|État d'une demande de prix:Acceptée`, badge: vert },
  refusee: { libelle: $localize`:accord avec « demande de prix »|État d'une demande de prix:Refusée`, badge: rouge },
  cloturee: { libelle: $localize`:accord avec « commande fournisseur »|État d'une commande fournisseur:Clôturée`, badge: gris },
  annulee: { libelle: $localize`:accord avec « commande fournisseur »|État d'une commande fournisseur:Annulée`, badge: rouge },
  valide: { libelle: $localize`:accord avec « bon de réception »|État d'un bon de réception:Validé`, badge: vert },
  enregistree: { libelle: $localize`:accord avec « facture fournisseur »|État d'une facture fournisseur:Enregistrée`, badge: vert },
};

/**
 * État accordé au type de document, quand il diffère de `INFO_ETAT_ACHAT` (« Envoyée » pour une
 * commande fournisseur, « Enregistré » pour un avoir fournisseur) : chaque type a les siens.
 */
const ETATS_ACCORDES: Record<TypeAchat, Partial<Record<EtatAchat, string>>> = {
  demande_prix: {},
  commande_fournisseur: {
    envoyee: $localize`:accord avec « commande fournisseur »|État d'une commande fournisseur:Envoyée`,
  },
  bon_reception: {},
  facture_fournisseur: {},
  avoir_fournisseur: {
    enregistree: $localize`:accord avec « avoir fournisseur »|État d'un avoir fournisseur:Enregistré`,
  },
};

export const LIBELLES_LIEU_LIVRAISON: Record<LieuLivraison, string> = {
  entreprise: $localize`:Lieu de livraison:À l'entreprise`,
  chantier: $localize`:Lieu de livraison:Sur le chantier`,
  autre: $localize`:Lieu de livraison:Autre adresse`,
};

export const INFO_RECEPTION: Record<EtatReception, { libelle: string; badge: string }> = {
  aucune: { libelle: $localize`:accord avec « commande fournisseur »|Réception d'une commande fournisseur:Non reçue`, badge: gris },
  partielle: { libelle: $localize`:accord avec « commande fournisseur »|Réception d'une commande fournisseur:Partiellement reçue`, badge: ambre },
  complete: { libelle: $localize`:accord avec « commande fournisseur »|Réception d'une commande fournisseur:Reçue`, badge: vert },
  sans_objet: { libelle: $localize`:Réception d'une commande fournisseur:Rien à recevoir`, badge: gris },
};

/** « Cdé 4 · reçu 2 · reste 2 » sous une ligne de commande ; sur une réception, ce qui est déjà
 *  reçu par ailleurs (hors cette réception si elle est validée). */
export function texteSuiviAchat(s: SuiviLigneAchat, quantiteLigne: number, reception: boolean, valide: boolean): string {
  const q = (x: number) => depuisUnites(x, DECIMALES.quantite);
  if (reception) {
    const autres = Math.max(s.recu - (valide ? quantiteLigne : 0), 0);
    return $localize`:Suivi d'une ligne de réception, Cdé = commandé:Cdé ${q(s.commande)}:commande: · déjà reçu ${q(autres)}:dejaRecu: · reste ${q(Math.max(s.commande - autres, 0))}:reste:`;
  }
  if (s.enPreparation) {
    return $localize`:Suivi d'une ligne de commande fournisseur, Cdé = commandé:Cdé ${q(s.commande)}:commande: · reçu ${q(s.recu)}:recu: · en préparation ${q(s.enPreparation)}:enPreparation: · reste ${q(s.reste)}:reste:`;
  }
  return $localize`:Suivi d'une ligne de commande fournisseur, Cdé = commandé:Cdé ${q(s.commande)}:commande: · reçu ${q(s.recu)}:recu: · reste ${q(s.reste)}:reste:`;
}

/** Libellé de l'état, accordé au type de document : « Enregistré » pour un avoir fournisseur. */
export const libelleEtatAchat = (etat: EtatAchat, type: TypeAchat) => ETATS_ACCORDES[type][etat] ?? INFO_ETAT_ACHAT[etat].libelle;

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
