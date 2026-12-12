/**
 * Date d'échéance d'une facture (aperçu dans Préférences › Règlements).
 * Miroir exact de `date_echeance` (src-tauri/src/parametres/reglements.rs) ;
 * mêmes cas de test : fixtures/echeances/cas.json. Règles : docs/echeances.md.
 */

/** `AAAA-MM-JJ` → date UTC (sans décalage horaire). */
function lire(dateIso: string): Date {
  const [a, m, j] = dateIso.split("-").map(Number);
  return new Date(Date.UTC(a, m - 1, j));
}

function ecrire(d: Date): string {
  return d.toISOString().slice(0, 10);
}

function dernierJourDuMois(annee: number, mois0: number): number {
  return new Date(Date.UTC(annee, mois0 + 1, 0)).getUTCDate();
}

function jourDansLeMois(annee: number, mois0: number, jour: number): Date {
  return new Date(Date.UTC(annee, mois0, Math.min(jour, dernierJourDuMois(annee, mois0))));
}

/**
 * 1. date + `jours` ;
 * 2. puis fin de ce mois si `finDeMois` ;
 * 3. ou prochain jour `jourDuMois` (ramené au dernier jour du mois si besoin).
 */
export function dateEcheance(dateIso: string, jours: number, finDeMois: boolean, jourDuMois: number | null): string {
  const base = lire(dateIso);
  base.setUTCDate(base.getUTCDate() + jours);
  const annee = base.getUTCFullYear();
  const mois = base.getUTCMonth();
  if (finDeMois) {
    return ecrire(new Date(Date.UTC(annee, mois, dernierJourDuMois(annee, mois))));
  }
  if (jourDuMois) {
    const candidat = jourDansLeMois(annee, mois, jourDuMois);
    if (candidat >= base) return ecrire(candidat);
    return mois === 11 ? ecrire(jourDansLeMois(annee + 1, 0, jourDuMois)) : ecrire(jourDansLeMois(annee, mois + 1, jourDuMois));
  }
  return ecrire(base);
}
