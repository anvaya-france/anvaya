/** Modèles TypeScript pour l'intégration PDP / Plateforme Agréée (Super PDP). */

import { CircuitFacture, EtatPlateforme, TypeDocument } from "../ventes/ventes.model";
import { formaterEuros, formaterNombre, versDecimaleLocale } from "../i18n/nombres";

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

/** Ventes › Suivi › « Factures à transmettre » : un document émis pas encore accepté. */
export interface FactureATransmettre {
  documentId: number;
  type: TypeDocument;
  numero: string;
  date: string;
  clientId: number;
  clientNom: string;
  totalTtc: number;
  circuit: CircuitFacture;
  etat: EtatPlateforme;
  /** Transmission obligatoire pour ce document (sinon possible, pas encore due). */
  obligatoire: boolean;
  /** Jours depuis la date du document. */
  jours: number;
  statut: string | null;
  erreur: string | null;
  annulee: boolean;
}

export interface SuiviPlateforme {
  /** Date de l'obligation d'émettre par la plateforme (AAAA-MM-JJ). */
  obligation: string;
  obligatoire: boolean;
  factures: FactureATransmettre[];
}

export interface ChangementPdp {
  documentId: number;
  type: TypeDocument;
  numero: string | null;
  avant: EtatPlateforme;
  apres: EtatPlateforme;
  motif: string | null;
}

/** Résultat de « Actualiser les statuts ». */
export interface ActualisationPdp {
  evenements: number;
  changements: ChangementPdp[];
  /** Factures reçues lues parce qu'un événement en signalait une inconnue (7E). */
  recues: { nouvelles: number; misesAJour: number } | null;
}

/** Notification d'un changement d'état reçu de la plateforme. */
export function messageChangement(c: ChangementPdp): { type: "succes" | "erreur" | "info"; message: string } {
  const numero = c.numero ?? "";
  const motif = c.motif ?? "";
  // Sans numéro, le placeholder vide laisse deux espaces : on les ramène à une.
  const selon = (facture: string, avoir: string) => (c.type === "avoir" ? avoir : facture).replace(/ {2,}/g, " ").trim();
  switch (c.apres) {
    case "refusee":
      return {
        type: "erreur",
        message: motif
          ? selon(
              $localize`Facture ${numero}:numero: refusée par le client : ${motif}:motif:.`,
              $localize`Avoir ${numero}:numero: refusé par le client : ${motif}:motif:.`,
            )
          : selon($localize`Facture ${numero}:numero: refusée par le client.`, $localize`Avoir ${numero}:numero: refusé par le client.`),
      };
    case "rejetee":
      return {
        type: "erreur",
        message: motif
          ? selon(
              $localize`Facture ${numero}:numero: rejetée par la plateforme : ${motif}:motif:.`,
              $localize`Avoir ${numero}:numero: rejeté par la plateforme : ${motif}:motif:.`,
            )
          : selon($localize`Facture ${numero}:numero: rejetée par la plateforme.`, $localize`Avoir ${numero}:numero: rejeté par la plateforme.`),
      };
    case "acceptee":
      return {
        type: "succes",
        message: selon($localize`Facture ${numero}:numero: acceptée par la plateforme.`, $localize`Avoir ${numero}:numero: accepté par la plateforme.`),
      };
    case "encaissee":
      return {
        type: "succes",
        message: selon($localize`Facture ${numero}:numero: : encaissement déclaré.`, $localize`Avoir ${numero}:numero: : encaissement déclaré.`),
      };
    case "non_transmise":
      return {
        type: "info",
        message: selon($localize`Facture ${numero}:numero: : à transmettre.`, $localize`Avoir ${numero}:numero: : à transmettre.`),
      };
    case "en_cours":
      return { type: "info", message: selon($localize`Facture ${numero}:numero: : en cours.`, $localize`Avoir ${numero}:numero: : en cours.`) };
    case "avoir_interne":
      return {
        type: "info",
        message: selon($localize`Facture ${numero}:numero: : avoir interne.`, $localize`Avoir ${numero}:numero: : avoir interne.`),
      };
  }
}

// ---------------------------------------------------------------------------
// E-reporting et statut « Encaissée » (étape 12C)
// ---------------------------------------------------------------------------

/** Régime de TVA déclaré : il fixe le calendrier de l'e-reporting (DGFiP, tableau 13). */
export type RegimeDeclaration = "reel_mensuel" | "reel_trimestriel" | "simplifie" | "franchise";

export const LIBELLES_REGIME: Record<RegimeDeclaration, string> = {
  reel_mensuel: $localize`:Régime de TVA:Réel normal, déclaration mensuelle`,
  reel_trimestriel: $localize`:Régime de TVA:Réel normal, déclaration trimestrielle`,
  simplifie: $localize`:Régime de TVA:Réel simplifié`,
  franchise: $localize`:Régime de TVA:Franchise en base de TVA`,
};

export type NatureDeclaration =
  | "encaissee"
  | "b2c_transaction"
  | "b2c_paiement"
  | "b2bint_facture"
  | "b2bint_paiement"
  | "b2bint_facture_achat"
  | "b2bint_paiement_achat";

export const LIBELLES_NATURE_DECLARATION: Record<NatureDeclaration, string> = {
  encaissee: $localize`:Nature d'une déclaration d'e-reporting:Statut « Encaissée »`,
  b2c_transaction: $localize`:Nature d'une déclaration d'e-reporting:Vente à un particulier`,
  b2c_paiement: $localize`:Nature d'une déclaration d'e-reporting:Paiement d'un particulier`,
  b2bint_facture: $localize`:Nature d'une déclaration d'e-reporting:Facture internationale`,
  b2bint_paiement: $localize`:Nature d'une déclaration d'e-reporting:Paiement international`,
  b2bint_facture_achat: $localize`:Nature d'une déclaration d'e-reporting:Achat à l'étranger`,
  b2bint_paiement_achat: $localize`:Nature d'une déclaration d'e-reporting:Paiement d'un achat à l'étranger`,
};

export type EtatDeclaration = "a_transmettre" | "en_attente" | "transmise" | "erreur" | "a_regulariser";

export const INFO_ETAT_DECLARATION: Record<EtatDeclaration, { libelle: string; badge: string }> = {
  a_transmettre: { libelle: $localize`:État d'une déclaration d'e-reporting:À transmettre`, badge: "bg-amber-50 text-amber-900 ring-amber-200" },
  en_attente: { libelle: $localize`:État d'une déclaration d'e-reporting:En attente`, badge: "bg-zinc-100 text-zinc-700 ring-zinc-200" },
  transmise: { libelle: $localize`:accord avec « déclaration »|État d'une déclaration d'e-reporting:Transmise`, badge: "bg-emerald-50 text-emerald-800 ring-emerald-200" },
  erreur: { libelle: $localize`:accord avec « déclaration »|État d'une déclaration d'e-reporting:Refusée, à renvoyer`, badge: "bg-rose-50 text-rose-800 ring-rose-200" },
  a_regulariser: { libelle: $localize`:État d'une déclaration d'e-reporting:À régulariser`, badge: "bg-rose-50 text-rose-800 ring-rose-200" },
};

/** Catégories des ventes aux particuliers (spécifications DGFiP, règle G1.68). */
export const LIBELLES_CATEGORIE_TRANSACTION: Record<string, string> = {
  TLB1: $localize`:Catégorie de vente à un particulier:Biens`,
  TPS1: $localize`:Catégorie de vente à un particulier:Services`,
  TNT1: $localize`:Catégorie de vente à un particulier:Non soumis à la TVA en France`,
  TMA1: $localize`:Catégorie de vente à un particulier:Régime de la marge`,
};

export interface PeriodeDeclaration {
  debut: string;
  fin: string;
  /** Date limite de dépôt à la plateforme. */
  limite: string;
}

export interface MontantTaux {
  /** Centièmes de pourcent. */
  taux: number;
  baseHt: number;
  tva: number;
  ttc: number;
}

export interface ElementEreporting {
  cle: string;
  nature: NatureDeclaration;
  /** Document de vente ; facture ou avoir fournisseur pour un achat (`achat`). */
  documentId: number;
  typeDocument: TypeDocument;
  achat: boolean;
  numero: string;
  circuit: CircuitFacture;
  affectationId: number | null;
  reglement: string | null;
  date: string;
  periode: PeriodeDeclaration | null;
  categorie: string | null;
  montants: MontantTaux[];
  totalHt: number;
  totalTva: number;
  totalTtc: number;
  regularisation: boolean;
  etat: EtatDeclaration;
  motif: string | null;
  transmisLe: string | null;
  donnees: unknown;
}

export interface TableauEreporting {
  regime: RegimeDeclaration | null;
  tvaSurDebits: boolean;
  environnement: string;
  elements: ElementEreporting[];
}

export interface ResultatDeclaration {
  cle: string;
  ok: boolean;
  message: string;
}

export interface ResultatRegime {
  regime: RegimeDeclaration | null;
  synchronise: boolean;
  message: string | null;
}

export type OngletEreporting = "encaissee" | "b2c_transactions" | "b2c_paiements" | "international" | "achats_etranger";

export const ONGLETS_EREPORTING: { id: OngletEreporting; libelle: string; natures: NatureDeclaration[] }[] = [
  { id: "encaissee", libelle: $localize`:Onglet de l'e-reporting:Encaissements (212)`, natures: ["encaissee"] },
  { id: "b2c_transactions", libelle: $localize`:Onglet de l'e-reporting:Ventes aux particuliers`, natures: ["b2c_transaction"] },
  { id: "b2c_paiements", libelle: $localize`:Onglet de l'e-reporting:Paiements de particuliers`, natures: ["b2c_paiement"] },
  { id: "international", libelle: $localize`:Onglet de l'e-reporting:International`, natures: ["b2bint_facture", "b2bint_paiement"] },
  { id: "achats_etranger", libelle: $localize`:Onglet de l'e-reporting:Achats à l'étranger`, natures: ["b2bint_facture_achat", "b2bint_paiement_achat"] },
];

/** Peut partir : jamais transmis, ou après un refus de la plateforme. */
export const transmissible = (e: ElementEreporting) => e.etat === "a_transmettre" || e.etat === "erreur";

/** Taux en pourcent (« 20 % », « 5,5 % ») selon la langue de l'interface. */
export const tauxFr = (centiemes: number) => formaterNombre(centiemes / 10000, { style: "percent", maximumFractionDigits: 2 });

/** Montants par taux en une ligne : « 10 % : 330,00 € · 20 % : 600,00 € ». */
export function texteMontants(montants: MontantTaux[], champ: "ttc" | "baseHt" = "ttc"): string {
  return montants
    .map((m) => {
      const taux = tauxFr(m.taux);
      const montant = formaterEuros(m[champ] / 100);
      return $localize`:Montant pour un taux de TVA:${taux}:taux: : ${montant}:montant:`;
    })
    .join(" · ");
}

/** À transmettre, en retard (date limite passée), prochaine date limite, transmis. */
export function resumeEreporting(elements: ElementEreporting[], aujourdHui: string) {
  const restants = elements.filter(transmissible);
  const limites = restants.map((e) => e.periode?.limite).filter((l): l is string => !!l).sort();
  return {
    aTransmettre: restants.length,
    enRetard: restants.filter((e) => e.periode && e.periode.limite < aujourdHui).length,
    prochaineLimite: limites.find((l) => l >= aujourdHui) ?? null,
    transmises: elements.filter((e) => e.etat === "transmise").length,
    aRegulariser: elements.filter((e) => e.etat === "a_regulariser").length,
  };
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
  return env === "production"
    ? $localize`:Environnement de la plateforme:Production`
    : $localize`:Environnement de test de la plateforme:Bac à sable`;
}

/** Classes Tailwind du badge d'environnement Super PDP. */
export function classesBadgeEnvironnementPdp(env: string | null | undefined): string {
  return env === "production"
    ? "bg-emerald-50 text-emerald-800 ring-emerald-200"
    : "bg-amber-50 text-amber-900 ring-amber-200";
}

/** Taille de fichier formatée lisiblement. */
export function tailleFichier(octets: number): string {
  if (octets < 1024) return $localize`:Taille en octets:${octets}:taille: o`;
  if (octets < 1024 * 1024) {
    const taille = versDecimaleLocale((octets / 1024).toFixed(1));
    return $localize`:Taille en kilo-octets:${taille}:taille: Ko`;
  }
  const taille = versDecimaleLocale((octets / (1024 * 1024)).toFixed(2));
  return $localize`:Taille en mégaoctets:${taille}:taille: Mo`;
}
