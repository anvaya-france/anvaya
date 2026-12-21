/**
 * Règles de saisie des règlements, côté écran (le serveur refait tous les contrôles) :
 * répartition d'un montant sur les échéances, écarts, pastille du paiement.
 */
import { selonNombre } from "../i18n/pluriel";
import type { InfoEtat } from "../ventes/ventes.model";
import { EtatCheque, INFO_PAIEMENT, INFO_RETARD, PaiementResume, ReglementResume } from "./reglements.model";

/** Paiement en espèces au-delà duquel la loi l'interdit à un résident (art. L112-6 du CMF), en centimes. */
export const PLAFOND_ESPECES = 100_000;

/**
 * Répartit `montant` sur les échéances dans l'ordre donné (les plus anciennes d'abord) :
 * chacune reçoit au plus son reste dû. Ce qui dépasse reste au crédit du client.
 */
export function repartirSurEcheances(echeances: readonly { id: number; reste: number }[], montant: number): Map<number, number> {
  const parts = new Map<number, number>();
  let disponible = Math.max(0, montant);
  for (const e of echeances) {
    if (disponible <= 0) break;
    const part = Math.min(disponible, e.reste);
    if (part > 0) {
      parts.set(e.id, part);
      disponible -= part;
    }
  }
  return parts;
}

/** Affecté et laissé au crédit du client, pour un règlement saisi. */
export function bilanSaisie(montant: number, affectations: readonly number[], ecartExcedent = 0): { affecte: number; libre: number } {
  const affecte = affectations.reduce((s, m) => s + m, 0) + ecartExcedent;
  return { affecte, libre: montant - affecte };
}

/** Écart qui solderait une échéance (petite différence restante), ou 0 si hors tolérance. */
export function ecartPossible(reste: number, affecte: number, ecartMax: number): number {
  const ecart = reste - affecte;
  return affecte > 0 && ecart > 0 && ecart <= ecartMax ? ecart : 0;
}

/** Pastille du paiement d'une facture : « En retard » prime sur l'état. */
export function infoPaiement(p: PaiementResume): InfoEtat {
  return p.joursRetard > 0 && p.reste > 0 ? INFO_RETARD : INFO_PAIEMENT[p.etat];
}

/** Libellé du retard (« 12 jours de retard »). */
export function libelleRetard(jours: number): string {
  if (jours <= 0) return "";
  return selonNombre(jours, {
    one: $localize`${jours}:jours: jour de retard`,
    other: $localize`${jours}:jours: jours de retard`,
  });
}

/** État d'un chèque reçu, à la date `jour` (AAAA-MM-JJ). */
export function etatCheque(c: Pick<ReglementResume, "rejete" | "annule" | "remiseId" | "remiseValidee" | "deposerApresLe">, jour: string): EtatCheque {
  if (c.annule) return "annule";
  if (c.rejete) return "rejete";
  if (c.remiseValidee) return "remis";
  if (c.remiseId !== null) return "en_preparation";
  return c.deposerApresLe && c.deposerApresLe > jour ? "differe" : "a_remettre";
}

/** Date du jour (ou de `d`) au format AAAA-MM-JJ, en heure locale. */
export function jourIso(d: Date = new Date()): string {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/** `iso` (AAAA-MM-JJ) décalé de `jours` jours. */
export function plusJours(iso: string, jours: number): string {
  const [a, m, j] = iso.split("-").map(Number);
  return jourIso(new Date(a, m - 1, j + jours));
}

/** Premier jour de l'année de `iso`. */
export function debutAnnee(iso: string): string {
  return `${iso.slice(0, 4)}-01-01`;
}
