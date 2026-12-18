import { localeCourante } from "./langue";

/** Formes d'un texte selon un nombre (catégories CLDR) ; `other` sert quand la forme manque. */
export interface Formes {
  zero?: string;
  one?: string;
  two?: string;
  few?: string;
  many?: string;
  other: string;
}

const regles = new Map<string, Intl.PluralRules>();

/**
 * Le pluriel dans le code TS, où `$localize` ne connaît pas ICU (dans un gabarit : ICU `plural`).
 * Chaque forme est un message entier, traduit à part :
 *
 * ```ts
 * selonNombre(n, {
 *   one: $localize`${n}:nombre: écriture à valider`,
 *   other: $localize`${n}:nombre: écritures à valider`,
 * });
 * ```
 * En français, `one` couvre 0 et 1 ; en anglais et en espagnol, 1 seulement.
 */
export function selonNombre(n: number, formes: Formes): string {
  const locale = localeCourante();
  let regle = regles.get(locale);
  if (!regle) {
    regle = new Intl.PluralRules(locale);
    regles.set(locale, regle);
  }
  return formes[regle.select(n)] ?? formes.other;
}
