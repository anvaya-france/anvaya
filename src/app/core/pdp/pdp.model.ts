/** Modèles TypeScript pour l'intégration PDP / Plateforme Agréée (Super PDP). */

export type CategorieStatutPdp = "en_cours" | "succes" | "avertissement" | "erreur";

export interface InfosSocietePdp {
  id: number;
  nomLegal: string;
  nomCommercial: string | null;
  siren: string;
  referentiel: string;
  environnement: "sandbox" | "production" | string;
  pays: string;
  verifieLe: string;
}

export interface ParametresPdp {
  fournisseur: string;
  clientId: string | null;
  secretEnregistre: boolean;
  configure: boolean;
  desactiverPrecontrole: boolean;
  societe: InfosSocietePdp | null;
  sirenLocal: string | null;
}

export interface SaisieParametresPdp {
  clientId: string | null;
  /** `null` conserve le secret existant dans le coffre Windows. */
  clientSecret: string | null;
  desactiverPrecontrole: boolean;
}

export interface ResultatTestPdp {
  societe: InfosSocietePdp;
  sirenLocal: string | null;
  sirenConcordant: boolean;
  avertissement: string | null;
}

export interface EntreeAnnuairePdp {
  identifiant: string;
  actif: boolean;
  raisonSociale: string | null;
  codePostal: string | null;
  ville: string | null;
}

export interface ResultatAnnuairePdp {
  siren: string;
  adresseAttendue: string;
  trouve: boolean;
  actif: boolean;
  entrees: EntreeAnnuairePdp[];
}

export interface AnomalieValidationPdp {
  validateur: string;
  code: string | null;
  message: string;
  emplacement: string | null;
}

export interface RapportValidationPdp {
  valide: boolean;
  format: string;
  profil: string;
  dureeMs: number;
  controlesEffectues: number;
  erreur: string | null;
  anomalies: AnomalieValidationPdp[];
}

export interface EvenementPdp {
  id: number;
  code: string;
  libelle: string;
  categorie: CategorieStatutPdp | string;
  texteBrut: string;
  date: string;
  motif: string | null;
  notes: string[];
}

export interface TransmissionPdp {
  id: number;
  documentId: number;
  fichierId: number | null;
  fournisseur: string;
  environnement: "sandbox" | "production" | string;
  identifiantPdp: string | null;
  referenceExterne: string | null;
  regleTraitement: string | null;
  statutCode: string;
  statutLibelle: string;
  statutCategorie: CategorieStatutPdp | string;
  evenements: EvenementPdp[];
  erreur: string | null;
  envoyeLe: string;
  misAJourLe: string;
}

export interface PreparationEnvoiPdp {
  documentId: number;
  numero: string;
  clientNom: string;
  clientSiret: string | null;
  clientSiren: string | null;
  adresseAcheteur: string | null;
  vendeurSiren: string | null;
  fichierNom: string;
  fichierTaille: number;
  facturxPresent: boolean;
  configure: boolean;
  environnement: string | null;
  societePdp: string | null;
  desactiverPrecontrole: boolean;
  dejaTransmis: boolean;
  derniereTransmission: TransmissionPdp | null;
  avertissements: string[];
}

/** Classes Tailwind du badge de statut PDP selon sa catégorie. */
export function classesBadgeStatutPdp(categorie: string): string {
  switch (categorie) {
    case "succes":
      return "bg-emerald-50 text-emerald-800 ring-emerald-200";
    case "avertissement":
      return "bg-amber-50 text-amber-900 ring-amber-200";
    case "erreur":
      return "bg-rose-50 text-rose-800 ring-rose-200";
    default:
      return "bg-sky-50 text-sky-800 ring-sky-200";
  }
}

/** Libellé lisible de l'environnement Super PDP. */
export function libelleEnvironnementPdp(env: string | null | undefined): string {
  return env === "production" ? "Production" : "Bac à sable";
}

/** Classes Tailwind du badge d'environnement Super PDP. */
export function classesBadgeEnvironnementPdp(env: string | null | undefined): string {
  return env === "production"
    ? "bg-emerald-50 text-emerald-800 ring-emerald-200"
    : "bg-amber-50 text-amber-900 ring-amber-200";
}

/** Taille de fichier formatée lisiblement. */
export function tailleFichier(octets: number): string {
  if (octets < 1024) return `${octets} o`;
  if (octets < 1024 * 1024) return `${(octets / 1024).toFixed(1).replace(".", ",")} Ko`;
  return `${(octets / (1024 * 1024)).toFixed(2).replace(".", ",")} Mo`;
}
