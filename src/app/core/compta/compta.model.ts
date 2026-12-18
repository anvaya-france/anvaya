import { formaterDate } from "../i18n/dates";
import { localeCourante } from "../i18n/langue";
import { formaterNombre, versDecimaleLocale } from "../i18n/nombres";
/**
 * Comptabilité générale (phase 10, docs/comptabilite.md) : écritures automatiques déduites des
 * documents tant qu'elles ne sont pas validées.
 */

export type OrigineEcriture = "auto" | "manuelle" | "import" | "releve" | "ouverture";

export const LIBELLES_ORIGINE: Record<OrigineEcriture, string> = {
  auto: $localize`:accord avec « écriture »|Origine d'une écriture comptable:Automatique`,
  manuelle: $localize`:accord avec « écriture »|Origine d'une écriture comptable:Manuelle`,
  import: $localize`:accord avec « écriture »|Origine d'une écriture comptable:Importée`,
  releve: $localize`:Origine d'une écriture comptable, issue d'un relevé bancaire:Relevé bancaire`,
  ouverture: $localize`:Origine d'une écriture comptable, à-nouveaux de l'exercice:Ouverture`,
};

export interface LienSource {
  route: string;
  libelle: string;
}

export interface EcritureResume {
  id: number;
  journal: string;
  date: string;
  pieceRef: string;
  pieceDate: string;
  libelle: string;
  origine: OrigineEcriture;
  source: string | null;
  role: "normale" | "contrepassation";
  numero: string | null;
  validee: boolean;
  /** Total des débits (centimes). */
  total: number;
  lien: LienSource | null;
}

export interface LigneEcriture {
  id: number;
  compte: string;
  compteLibelle: string;
  clientId: number | null;
  fournisseurId: number | null;
  tiersCode: string | null;
  tiersNom: string | null;
  libelle: string;
  debit: number;
  credit: number;
  echeance: string | null;
  /** Code de lettrage (10D) ; partiel si son groupe ne se solde pas. */
  lettrage: string | null;
  lettragePartiel: boolean;
}

export interface Ecriture extends EcritureResume {
  /** « AAAA-MM-JJ|AAAA-MM-JJ » : début et fin de l'exercice. */
  exercice: string;
  contrepassationDe: number | null;
  valideeLe: string | null;
  creeLe: string;
  modifieLe: string;
  lignes: LigneEcriture[];
}

export interface Anomalie {
  source: string;
  gravite: "erreur" | "avertissement";
  message: string;
  lien: LienSource | null;
}

export interface Actualisation {
  creees: number;
  modifiees: number;
  supprimees: number;
  contrepassations: number;
  exercicesCrees: string[];
}

export interface TableauEcritures {
  ecritures: EcritureResume[];
  anomalies: Anomalie[];
  actualisation: Actualisation;
}

export interface ParametresCompta {
  debut: string;
  dateVerrouillage: string | null;
  journalVentes: string;
  journalAchats: string;
  journalBanque: string;
  journalCaisse: string;
  journalOd: string;
  journalOuverture: string;
  /** Une écriture est validée : le début ne change plus. */
  debutFige: boolean;
}

/** État d'une écriture, comme on l'affiche. */
export function etatEcriture(e: Pick<EcritureResume, "validee" | "role">): { libelle: string; badge: string } {
  if (e.role === "contrepassation") {
    return { libelle: e.validee
        ? $localize`:validation des écritures|État d'une écriture qui annule une autre:Contre-passation validée`
        : $localize`:État d'une écriture qui annule une autre:Contre-passation`, badge: "bg-violet-50 text-violet-800 ring-violet-200" };
  }
  return e.validee
    ? { libelle: $localize`:validation des écritures|État d'une écriture comptable, accord avec « écriture »:Validée`, badge: "bg-emerald-50 text-emerald-800 ring-emerald-200" }
    : { libelle: $localize`:État d'une écriture comptable non validée:Provisoire`, badge: "bg-zinc-100 text-zinc-700 ring-zinc-200" };
}

/** Message après une actualisation : les exercices créés (rien sinon). */
export function messageActualisation(a: Actualisation): string | null {
  if (!a.exercicesCrees.length) return null;
  if (a.exercicesCrees.length === 1) {
    return $localize`:La période suit, par exemple « du 01/01/2027 au 31/12/2027 »:Exercice comptable créé ${a.exercicesCrees[0]}:periode:.`;
  }
  return $localize`:Les périodes suivent, séparées par des virgules:Exercices comptables créés : ${a.exercicesCrees.join(", ")}:periodes:.`;
}

/** « du 01/01/2026 au 31/12/2026 » d'après « 2026-01-01|2026-12-31 ». */
export function texteExercice(exercice: string): string {
  const [debut, fin] = exercice.split("|").map((d) => formaterDate(d));
  return $localize`:Période d'un exercice comptable:du ${debut}:debut: au ${fin}:fin:`;
}

// ---------------------------------------------------------------------------
// Écritures saisies (étape 10C)
// ---------------------------------------------------------------------------

export interface SaisieLigneEcriture {
  compte: string;
  clientId: number | null;
  fournisseurId: number | null;
  /** Vide : le libellé de l'écriture. */
  libelle: string;
  /** Centimes : un débit ou un crédit. */
  debit: number;
  credit: number;
  echeance: string | null;
}

export interface SaisieEcriture {
  journal: string;
  date: string;
  pieceRef: string;
  libelle: string;
  lignes: SaisieLigneEcriture[];
}

export interface CompteRef {
  numero: string;
  libelle: string;
  actif: boolean;
  /** Compte collectif des clients ou des fournisseurs : le tiers y est obligatoire. */
  collectif: boolean;
}

export interface TiersRef {
  genre: "client" | "fournisseur";
  id: number;
  code: string;
  nom: string;
  collectif: string;
  archive: boolean;
}

export interface JournalRef {
  code: string;
  libelle: string;
  type: "achats" | "ventes" | "banque" | "caisse" | "od" | "an";
  actif: boolean;
}

export interface Referentiel {
  comptes: CompteRef[];
  tiers: TiersRef[];
  journaux: JournalRef[];
  debut: string;
  dateVerrouillage: string | null;
  /** Exercice en cours, « AAAA-MM-JJ|AAAA-MM-JJ ». */
  exercice: string | null;
  journalOd: string;
}

/** Genre de tiers qu'un compte accepte : client sur 41, fournisseur sur 40. */
export function genreTiers(compte: string): "client" | "fournisseur" | null {
  if (compte.startsWith("41")) return "client";
  if (compte.startsWith("40")) return "fournisseur";
  return null;
}

/** Centimes → montant à saisir, deux décimales : 123400 → « 1234,00 ». */
export const texteMontant = (centimes: number) => versDecimaleLocale((centimes / 100).toFixed(2));

/** « CLI0001 · Dupont » : ce qu'on tape et voit dans un champ tiers. */
export const texteTiers = (t: Pick<TiersRef, "code" | "nom">) => `${t.code} · ${t.nom}`;

/** Le tiers d'après ce qui est tapé : son code seul, ou « code · nom ». */
export function tiersSaisi(tiers: readonly TiersRef[], genre: "client" | "fournisseur" | null, texte: string): TiersRef | null {
  const code = texte.split("·")[0].trim().toUpperCase();
  if (!code) return null;
  return tiers.find((t) => (genre === null || t.genre === genre) && t.code.toUpperCase() === code) ?? null;
}

/** Totaux d'une écriture en saisie : débit, crédit, écart (débit − crédit). */
export function totauxSaisie(lignes: readonly Pick<SaisieLigneEcriture, "debit" | "credit">[]): { debit: number; credit: number; ecart: number } {
  const debit = lignes.reduce((t, l) => t + (l.debit || 0), 0);
  const credit = lignes.reduce((t, l) => t + (l.credit || 0), 0);
  return { debit, credit, ecart: debit - credit };
}

/**
 * Pièce suivante de la saisie au kilomètre : le nombre final augmenté en gardant ses zéros
 * (« OD-009 » → « OD-010 »), rien s'il n'y en a pas.
 */
export function pieceSuivante(piece: string): string {
  const m = /^(.*?)(\d+)$/.exec(piece.trim());
  if (!m) return "";
  const suivant = String(Number(m[2]) + 1).padStart(m[2].length, "0");
  return m[1] + suivant;
}

/** Ligne d'erreur d'une saisie : « lignes.2.compte » → 2 ; « pieces.1.lignes.0.debit » → [1, 0]. */
export function positionErreur(champ: string | undefined): { piece: number | null; ligne: number | null } {
  const m = /^(?:pieces\.(\d+)\.)?(?:lignes\.(\d+))?/.exec(champ ?? "");
  return { piece: m?.[1] != null ? Number(m[1]) : null, ligne: m?.[2] != null ? Number(m[2]) : null };
}

// ---------------------------------------------------------------------------
// États (étape 10C)
// ---------------------------------------------------------------------------

export type GenreEtat = "generale" | "clients" | "fournisseurs";

export interface FiltreEtat {
  du: string;
  au: string;
  /** Écritures validées seulement. */
  validees?: boolean;
  genre?: GenreEtat;
  compteDe?: string | null;
  compteA?: string | null;
  compte?: string | null;
  clientId?: number | null;
  fournisseurId?: number | null;
  journal?: string | null;
}

export interface MouvementCompte {
  ecritureId: number;
  date: string;
  journal: string;
  pieceRef: string;
  compte: string;
  tiersCode: string | null;
  libelle: string;
  debit: number;
  credit: number;
  /** Solde progressif (débit − crédit), report compris. */
  solde: number;
  echeance: string | null;
  validee: boolean;
  lettrage: string | null;
  lettragePartiel: boolean;
}

export interface CompteMouvemente {
  /** Numéro du compte, ou code du client ou du fournisseur. */
  numero: string;
  libelle: string;
  clientId: number | null;
  fournisseurId: number | null;
  /** Solde au début de la période (débit − crédit). */
  report: number;
  mouvements: MouvementCompte[];
  debit: number;
  credit: number;
  solde: number;
}

export interface GrandLivre {
  comptes: CompteMouvemente[];
  debit: number;
  credit: number;
}

export interface MontantsBalance {
  ouvertureDebit: number;
  ouvertureCredit: number;
  debit: number;
  credit: number;
  soldeDebit: number;
  soldeCredit: number;
}

export interface LigneBalance extends MontantsBalance {
  numero: string;
  libelle: string;
  clientId: number | null;
  fournisseurId: number | null;
}

export interface TotalClasse extends MontantsBalance {
  classe: string;
  libelle: string;
}

export interface Balance {
  genre: GenreEtat;
  lignes: LigneBalance[];
  classes: TotalClasse[];
  total: MontantsBalance;
}

export interface LigneCentralisateur {
  journal: string;
  journalLibelle: string;
  /** `AAAA-MM`. */
  mois: string;
  ecritures: number;
  debit: number;
  credit: number;
}

export interface Centralisateur {
  lignes: LigneCentralisateur[];
  ecritures: number;
  debit: number;
  credit: number;
}

export interface LigneJournal {
  ecritureId: number;
  date: string;
  pieceRef: string;
  numero: string | null;
  compte: string;
  compteLibelle: string;
  tiersCode: string | null;
  libelle: string;
  debit: number;
  credit: number;
  validee: boolean;
}

export interface DetailJournal {
  journal: string;
  libelle: string;
  lignes: LigneJournal[];
  debit: number;
  credit: number;
}

/** Solde avec son sens, en euros : « 1 234,56 D » / « C » ; « 0,00 » s'il est nul. */
export function texteSolde(centimes: number): string {
  const deuxDecimales = { minimumFractionDigits: 2, maximumFractionDigits: 2 };
  if (centimes === 0) return formaterNombre(0, deuxDecimales);
  const montant = formaterNombre(Math.abs(centimes) / 100, deuxDecimales);
  return centimes > 0
    ? $localize`:solde comptable|Solde débiteur, D abrège débit:${montant}:montant: D`
    : $localize`:solde comptable|Solde créditeur, C abrège crédit:${montant}:montant: C`;
}

/** « 2026-11 » → « novembre 2026 » (« November 2026 », « noviembre de 2026 »). */
export function texteMois(mois: string): string {
  const [a, m] = mois.split("-").map(Number);
  if (!(m >= 1 && m <= 12)) return mois;
  return new Intl.DateTimeFormat(localeCourante(), { month: "long", year: "numeric", timeZone: "UTC" }).format(new Date(Date.UTC(a, m - 1, 1)));
}

/** Premier et dernier jour d'un mois `AAAA-MM`. */
export function bornesMois(mois: string): { du: string; au: string } {
  const [a, m] = mois.split("-").map(Number);
  const dernier = new Date(Date.UTC(a, m, 0)).getUTCDate();
  return { du: `${mois}-01`, au: `${mois}-${String(dernier).padStart(2, "0")}` };
}

/** Période par défaut des états : l'exercice en cours, sinon l'année civile. */
export function periodeParDefaut(exercice: string | null, aujourdhui: string): { du: string; au: string } {
  if (exercice) {
    const [du, au] = exercice.split("|");
    return { du, au };
  }
  const annee = aujourdhui.slice(0, 4);
  return { du: `${annee}-01-01`, au: `${annee}-12-31` };
}

// ---------------------------------------------------------------------------
// Lettrage (étape 10D)
// ---------------------------------------------------------------------------

/** Code de lettrage affiché : en minuscules s'il est partiel (usage des logiciels comptables). */
export function codeLettrage(code: string | null, partiel: boolean): string {
  if (!code) return "";
  return partiel ? code.toLowerCase() : code;
}

export type VueLettrage = "a_lettrer" | "toutes";

export interface FiltreLettrage {
  compte: string;
  clientId?: number | null;
  fournisseurId?: number | null;
  vue?: VueLettrage;
}

export interface LigneLettrage {
  id: number;
  ecritureId: number;
  date: string;
  journal: string;
  pieceRef: string;
  libelle: string;
  clientId: number | null;
  fournisseurId: number | null;
  tiersCode: string | null;
  debit: number;
  credit: number;
  echeance: string | null;
  lettrage: string | null;
  partiel: boolean;
  /** Lettrée par l'utilisateur (sinon d'après les affectations). */
  manuel: boolean;
  dateLettrage: string | null;
  validee: boolean;
}

export interface TableauLettrage {
  compte: string;
  compteLibelle: string;
  lignes: LigneLettrage[];
  /** Solde (débit − crédit) des lignes non lettrées. */
  soldeNonLettre: number;
}

export interface ResultatLettrage {
  code: string;
  partiel: boolean;
  lignes: number;
}

/** Ce que permet une sélection de lignes : lettrer, délettrer, ou pourquoi pas. */
export function actionsSelection(lignes: readonly LigneLettrage[]): { lettrer: boolean; delettrer: boolean; raison: string | null } {
  if (!lignes.length) return { lettrer: false, delettrer: false, raison: null };
  const tiers = new Set(lignes.map((l) => `${l.clientId ?? ""}|${l.fournisseurId ?? ""}`));
  const auto = lignes.some((l) => l.lettrage && !l.manuel);
  if (auto) return { lettrer: false, delettrer: false, raison: $localize`:accord avec « ligne »|Lignes lettrées automatiquement, qu'on ne peut pas délettrer ici:Lettrée d'après les affectations : corrigez l'affectation depuis la fiche de la pièce.` };
  if (tiers.size > 1) return { lettrer: false, delettrer: false, raison: $localize`:Pourquoi on ne peut pas lettrer la sélection:Les lignes d'un même client ou fournisseur seulement.` };
  const lettrees = lignes.some((l) => l.lettrage);
  return { lettrer: lignes.length >= 2 || lettrees, delettrer: lettrees, raison: null };
}

// ---------------------------------------------------------------------------
// Validation et concordance (étape 10D)
// ---------------------------------------------------------------------------

export interface EcartTiers {
  id: number;
  code: string;
  nom: string;
  /** Solde en comptabilité, débiteur positif. */
  comptabilite: number;
  /** Ce que disent factures non payées, avoirs et règlements libres, débiteur positif. */
  gestion: number;
}

export interface Concordance {
  clients: EcartTiers[];
  fournisseurs: EcartTiers[];
  clientsComptabilite: number;
  clientsGestion: number;
  fournisseursComptabilite: number;
  fournisseursGestion: number;
}

export interface ValidationJournal {
  journal: string;
  libelle: string;
  ecritures: number;
  debit: number;
}

export interface ApercuValidation {
  jusquAu: string;
  dateVerrouillage: string | null;
  aValider: number;
  journaux: ValidationJournal[];
  bloquantes: Anomalie[];
  avertissements: Anomalie[];
  concordance: Concordance;
  /** Écritures pas encore validées, plus anciennes que le mois précédent. */
  enRetard: number;
  /** Banques avec des relevés : écart de rapprochement, opérations à pointer (10E). */
  banques: RapprochementBanque[];
}

export interface RapprochementBanque {
  banqueId: number;
  nom: string;
  au: string;
  ecart: number | null;
  aPointer: number;
}

export interface NumerotationExercice {
  exercice: string;
  premier: string;
  dernier: string;
  ecritures: number;
}

export interface BilanValidation {
  validees: number;
  numeros: NumerotationExercice[];
  dateVerrouillage: string | null;
  sauvegarde: string | null;
}

export interface ExerciceCompta {
  id: number;
  dateDebut: string;
  dateFin: string;
  cloture: boolean;
  ecritures: number;
  validees: number;
  dernierNumero: string | null;
}

/**
 * Date proposée pour « Valider jusqu'au » : le dernier jour du mois précédent ; aujourd'hui si
 * c'est déjà verrouillé jusque-là.
 */
export function jusquAuPropose(aujourdhui: string, verrou: string | null): string {
  const [a, m] = aujourdhui.split("-").map(Number);
  const fin = new Date(Date.UTC(a, m - 1, 0));
  const finMois = `${fin.getUTCFullYear()}-${String(fin.getUTCMonth() + 1).padStart(2, "0")}-${String(fin.getUTCDate()).padStart(2, "0")}`;
  return verrou && verrou >= finMois ? aujourdhui : finMois;
}

// ---------------------------------------------------------------------------
// Relevés bancaires et rapprochement (étape 10E)
// ---------------------------------------------------------------------------

export type FormatReleve = "ofx" | "camt053" | "cfonb120" | "csv";

export const LIBELLES_FORMAT_RELEVE: Record<FormatReleve, string> = {
  ofx: "OFX",
  camt053: "CAMT.053",
  cfonb120: "CFONB 120",
  csv: "CSV",
};

/** Colonnes d'un relevé CSV (numérotées à partir de 0). */
export interface CorrespondanceCsv {
  separateur: string;
  lignesEntete: number;
  colonneDate: number;
  formatDate: string;
  colonneLibelle: number;
  colonneLibelle2: number | null;
  colonneMontant: number | null;
  colonneDebit: number | null;
  colonneCredit: number | null;
  colonneReference: number | null;
  colonneDateValeur: number | null;
}

export interface AnalyseReleve {
  format: FormatReleve;
  fichier: string;
  csv: { entetes: string[]; lignes: string[][]; correspondance: CorrespondanceCsv } | null;
}

export interface BilanImport {
  releves: number;
  operations: number;
  doublons: number;
  pointees: number;
  dateDebut: string | null;
  dateFin: string | null;
  avertissements: string[];
}

export interface LigneReleve {
  id: number;
  releveId: number;
  date: string;
  dateValeur: string | null;
  /** Positif : entrée d'argent. */
  montant: number;
  libelle: string;
  reference: string | null;
  pointageId: number | null;
  /** Compte retenu pour ce libellé. */
  contrepartie: string | null;
}

export interface LigneBanque {
  id: number;
  ecritureId: number;
  date: string;
  journal: string;
  pieceRef: string;
  libelle: string;
  /** Débit moins crédit : positif pour une entrée d'argent. */
  montant: number;
  origine: OrigineEcriture;
  pointageId: number | null;
  validee: boolean;
}

export interface Pointage {
  id: number;
  mode: "auto" | "manuel" | "anterieur";
  releve: LigneReleve[];
  ecritures: LigneBanque[];
}

export interface TableauRapprochement {
  banqueId: number;
  banque: string;
  compte: string;
  releve: LigneReleve[];
  ecritures: LigneBanque[];
  pointages: Pointage[];
  anterieures: number;
  premierReleve: string | null;
}

export interface ReleveResume {
  id: number;
  format: FormatReleve;
  fichier: string;
  dateDebut: string;
  dateFin: string;
  soldeDebut: number | null;
  soldeFin: number | null;
  operations: number;
  pointees: number;
  importeLe: string;
}

export interface EtatRapprochement {
  banqueId: number;
  banque: string;
  compte: string;
  au: string;
  soldeReleve: number | null;
  soldeComptable: number;
  ecritures: LigneBanque[];
  releve: LigneReleve[];
  soldeRapproche: number;
  ecart: number | null;
}

export interface SuggestionReleve {
  compte: string | null;
  clientId: number | null;
  echeances: number[];
  fournisseurId: number | null;
  factures: number[];
}

export interface SaisieDepuisReleve {
  ligneId: number;
  compte: string;
  libelle: string;
  clientId: number | null;
  fournisseurId: number | null;
  retenir: boolean;
}

/** Les totaux d'une sélection des deux côtés : se pointent-ils ? */
export function totauxPointage(releve: readonly { montant: number }[], ecritures: readonly { montant: number }[]): { releve: number; ecritures: number; ecart: number; pret: boolean } {
  const r = releve.reduce((t, l) => t + l.montant, 0);
  const e = ecritures.reduce((t, l) => t + l.montant, 0);
  return { releve: r, ecritures: e, ecart: r - e, pret: releve.length > 0 && ecritures.length > 0 && r === e };
}

/** Adresse du formulaire prérempli depuis une opération : encaissement (entrée) ou paiement fournisseur (sortie). */
export function lienDepuisOperation(l: LigneReleve, banqueId: number, s: SuggestionReleve): { route: string; queryParams: Record<string, string | number> } {
  const commun: Record<string, string | number> = { date: l.date, banque: banqueId, releve: l.id };
  if (l.reference) commun["reference"] = l.reference;
  if (l.montant > 0) {
    const q: Record<string, string | number> = { ...commun, montant: l.montant, moyen: "virement" };
    if (s.clientId) q["client"] = s.clientId;
    if (s.echeances.length) q["echeances"] = s.echeances.join(",");
    return { route: "/encaissements/nouveau", queryParams: q };
  }
  const q: Record<string, string | number> = { ...commun };
  if (s.fournisseurId) q["fournisseur"] = s.fournisseurId;
  if (s.factures.length) q["factures"] = s.factures.join(",");
  return { route: "/paiements-fournisseurs/nouveau", queryParams: q };
}

// ---------------------------------------------------------------------------
// Exports et imports (étape 10F)
// ---------------------------------------------------------------------------

export type FormatExportCompta = "fec" | "fec_provisoire" | "ebp_pivot" | "sage_ximport" | "quadratus" | "cegid_ccmx";

export const FORMATS_EXPORT: { id: FormatExportCompta; libelle: string; fec: boolean }[] = [
  { id: "fec", libelle: $localize`:Format d'export comptable:FEC de l'exercice (écritures validées)`, fec: true },
  { id: "fec_provisoire", libelle: $localize`:Format d'export comptable:FEC provisoire (toutes les écritures)`, fec: true },
  { id: "ebp_pivot", libelle: $localize`:Format d'export comptable, Pivot est un nom propre:EBP (format Pivot)`, fec: false },
  { id: "sage_ximport", libelle: "Sage (Ximport)", fec: false },
  { id: "quadratus", libelle: "Quadratus (QuadraCompta)", fec: false },
  { id: "cegid_ccmx", libelle: "Cegid (CCMX)", fec: false },
];

export type ComptesTiers = "collectif" | "auxiliaire";

export interface DemandeExportCompta {
  format: FormatExportCompta;
  exerciceId: number | null;
  du: string | null;
  au: string | null;
  journal: string | null;
  nouvellesSeulement: boolean;
  comptesTiers: ComptesTiers;
}

export interface ApercuExport {
  ecritures: number;
  lignes: number;
  nonValidees: number;
  du: string;
  au: string;
  nomFichier: string;
  erreurs: string[];
}

export interface BilanExport {
  ecritures: number;
  lignes: number;
  fichier: string;
}

export type ModeImport = "ecritures" | "a_nouveaux";

export interface JournalImport {
  code: string;
  libelle: string;
  ecritures: number;
  propose: string;
}

export interface AnalyseImport {
  format: "fec" | "tableur";
  fichier: string;
  ecritures: number;
  lignes: number;
  du: string | null;
  au: string | null;
  journaux: JournalImport[];
  comptesACreer: { numero: string; libelle: string }[];
  tiersInconnus: string[];
  erreurs: string[];
  debut: string;
  avantDebut: number;
}

export interface BilanImportCompta {
  ecritures: number;
  lignes: number;
  comptesCrees: number;
  echangeId: number;
}

export interface EchangeComptable {
  id: number;
  sens: "export" | "import";
  format: string;
  du: string | null;
  au: string | null;
  fichier: string;
  ecritures: number;
  lignes: number;
  annuleLe: string | null;
  creeLe: string;
  annulable: boolean;
}

/** Libellé d'un format de l'historique. */
export function libelleFormatEchange(format: string): string {
  const exports: Record<string, string> = Object.fromEntries(FORMATS_EXPORT.map((f) => [f.id, f.libelle]));
  return exports[format] ?? (format === "fec" ? "FEC" : format === "tableur" ? $localize`:Format d'export:Tableau CSV ou Excel` : format);
}
