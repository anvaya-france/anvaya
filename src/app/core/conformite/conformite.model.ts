/** Journal scellé et conformité anti-fraude (commandes Rust de src-tauri/src/conformite). */

export interface Operateur {
  /** Nom choisi dans anvaya (par défaut, le compte Windows). */
  nom: string;
  compte: string;
  poste: string;
  /** Le nom a été choisi dans anvaya (sinon, c'est le compte Windows : anvaya le demande). */
  choisi: boolean;
}

export interface Totaux {
  ventes: number;
  ventesAbsolu: number;
  encaissements: number;
  encaissementsAbsolu: number;
}

export type Gravite = "erreur" | "avertissement";

export interface Anomalie {
  gravite: Gravite;
  code: string;
  numero: number | null;
  message: string;
}

export interface Rapport {
  ok: boolean;
  complete: boolean;
  enregistrements: number;
  premier: string | null;
  dernier: string | null;
  tete: string | null;
  totaux: Totaux;
  cles: number;
  anomalies: Anomalie[];
}

export interface EtatConformite {
  operateur: Operateur;
  cle: string | null;
  erreurCle: string | null;
  version: string;
  build: string;
  /** Commit d'un build officiel. */
  commit: string | null;
  /** Société d'essai (« mode école ») : ses enregistrements portent la marque d'essai. */
  essai: boolean;
  /** Version majeure installée depuis la dernière attestation : une nouvelle attestation est à demander. */
  nouvelleAttestation: string | null;
  /** Empreinte SHA-256 de l'attestation signée par l'éditeur, intégrée à cette version ; `null` : pas encore. */
  attestationSignee: string | null;
  /** Horodatage du journal chez un tiers. */
  horodatage: EtatHorodatage;
  rapport: Rapport;
}

export interface LigneJournal {
  numero: number;
  horodatage: string;
  type: string;
  entite: string | null;
  entiteId: number | null;
  piece: string | null;
  contenu: unknown;
  operateur: string;
  compte: string;
  poste: string;
  version: string;
  build: string;
  totaux: Totaux;
  empreinte: string;
}

export interface TotalTaux {
  taux: number;
  ht: number;
  tva: number;
  ttc: number;
}

export interface TotalMoyen {
  moyen: string;
  montant: number;
}

/** Totaux d'une période, par date des pièces ou par date d'enregistrement au journal scellé. */
export interface TotauxPeriode {
  du: string;
  au: string;
  base: "piece" | "enregistrement";
  factures: number;
  avoirs: number;
  ventesHt: number;
  ventesTva: number;
  ventesTtc: number;
  parTaux: TotalTaux[];
  encaisse: number;
  rembourse: number;
  rejete: number;
  annulations: number;
  encaissementsNets: number;
  parMoyen: TotalMoyen[];
  totalPerpetuel: Totaux;
}

export interface ArchiveFiscale {
  id: number;
  du: string;
  au: string;
  fichier: string;
  chemin: string;
  sha256: string;
  enregistrements: number;
  creeeLe: string;
}

export interface RapportArchive {
  ok: boolean;
  du: string | null;
  au: string | null;
  societe: string | null;
  enregistrements: number;
  fichiers: number;
  anomalies: string[];
}

const TYPES: Record<string, string> = {
  mise_en_service: $localize`:Type d'enregistrement du journal scellé:Mise en service`,
  facture: $localize`:Type d'enregistrement du journal scellé:Facture émise`,
  avoir: $localize`:avoir (document)|Type d'enregistrement du journal scellé:Avoir émis`,
  encaissement: $localize`:règlement client|Type d'enregistrement du journal scellé:Règlement reçu`,
  remboursement: $localize`:Type d'enregistrement du journal scellé:Remboursement`,
  annulation: $localize`:Type d'enregistrement du journal scellé, erreur de saisie:Annulation`,
  rejet: $localize`:Type d'enregistrement du journal scellé, règlement impayé:Rejet (impayé)`,
  repartition: $localize`:Type d'enregistrement du journal scellé:Nouvelle répartition`,
  imputation: $localize`:avoir (document)|Type d'enregistrement du journal scellé:Imputation d'un avoir`,
  brouillon_supprime: $localize`:Type d'enregistrement du journal scellé:Brouillon supprimé`,
  reglage: $localize`:Type d'enregistrement du journal scellé:Réglage modifié`,
  version: $localize`:Type d'enregistrement du journal scellé:Nouvelle version d'anvaya`,
  cle: $localize`:Type d'enregistrement du journal scellé:Nouvelle clé de signature`,
  horloge_en_recul: $localize`:Type d'enregistrement du journal scellé:Horloge revenue en arrière`,
  declencheurs_reposes: $localize`:Type d'enregistrement du journal scellé:Protections de la base remises`,
  anomalie: $localize`:Type d'enregistrement du journal scellé:Anomalie constatée`,
  regression_detectee: $localize`:Type d'enregistrement du journal scellé, base remplacée par une copie plus ancienne:Base en retard sur son témoin`,
  restauration: $localize`:Type d'enregistrement du journal scellé:Sauvegarde restaurée`,
  base_ajoutee: $localize`:Type d'enregistrement du journal scellé, société ajoutée depuis une sauvegarde:Base ajoutée depuis une sauvegarde`,
  retrait: $localize`:Type d'enregistrement du journal scellé:Société retirée`,
  cloture: $localize`:clôture d'une période|Type d'enregistrement du journal scellé, mois ou exercice clôturé:Clôture`,
  archive: $localize`:Type d'enregistrement du journal scellé:Archive fiscale générée`,
  societe_essai: $localize`:Type d'enregistrement du journal scellé:Déclarée société d'essai`,
  horodatage: $localize`:Type d'enregistrement du journal scellé, jeton reçu d'un tiers qui prouve une date:Horodatage reçu`,
};

/** Horodatage du journal chez un tiers (option, étape F7). */
export interface LigneHorodatage {
  id: number;
  /** Enregistrement du journal horodaté. */
  numero: number;
  service: "rfc3161" | "opentimestamps";
  url: string;
  etat: "en_attente" | "provisoire" | "confirme" | "echec";
  demandeLe: string;
  dateAttestee: string | null;
  tentatives: number;
  derniereErreur: string | null;
  detail: { autorite?: string | null; hauteur?: number; calendriers?: string[] } | null;
}

export interface EtatHorodatage {
  actif: boolean;
  origine: "defaut" | "creation" | "assistant" | "reglage";
  autorite: string | null;
  /** L'utilisateur a vu ce choix. */
  informe: boolean;
  enAttente: number;
  echecs: number;
  /** Date attestée du dernier horodatage confirmé. */
  dernier: string | null;
  /** Faux dans un build de développement : rien n'est envoyé. */
  reseau: boolean;
  lignes?: LigneHorodatage[];
}

export interface BilanHorodatage {
  envoye: boolean;
  obtenus: number;
  enAttente: number;
}

/** Libellé d'un type d'enregistrement ; une reprise (mise en service) suit la pièce reprise. */
export function libelleType(type: string): string {
  const repris = type.startsWith("reprise_") ? type.slice("reprise_".length) : null;
  if (repris) {
    const piece = TYPES[repris] ?? repris;
    return $localize`:Type d'enregistrement du journal scellé, pièce existant avant la mise en service:Reprise, ${piece}:piece:`;
  }
  return TYPES[type] ?? type;
}
