/**
 * Dates selon la langue de l'interface (docs/i18n.md). Les écrans demandent un format par son nom ;
 * chaque langue a son ordre et ses mots (« 18 de diciembre de 2026 », « 18 December 2026 at 14:30 »).
 */
import { Pipe, PipeTransform } from "@angular/core";
import { formatDate } from "@angular/common";

import { Langue, langueCourante, localeCourante } from "./langue";

export type FormatDate =
  /** 18/12/2026 */
  | "courte"
  /** 18/12/2026 14:30 */
  | "courteHeure"
  /** 18 déc. 2026 */
  | "moyenne"
  /** 18 déc. 2026, 14:30 */
  | "moyenneHeure"
  /** 18 décembre 2026 */
  | "longue"
  /** 18 décembre 2026 à 14:30 */
  | "longueHeure"
  /** vendredi 18 décembre 2026 */
  | "longueJour"
  /** vendredi 18 décembre 2026 à 14:30 */
  | "longueJourHeure";

const FORMATS: Record<Exclude<Langue, "qps">, Record<FormatDate, string>> = {
  fr: {
    courte: "dd/MM/y",
    courteHeure: "dd/MM/y HH:mm",
    moyenne: "d MMM y",
    moyenneHeure: "d MMM y, HH:mm",
    longue: "d MMMM y",
    longueHeure: "d MMMM y 'à' HH:mm",
    longueJour: "EEEE d MMMM y",
    longueJourHeure: "EEEE d MMMM y 'à' HH:mm",
  },
  "en-GB": {
    courte: "dd/MM/y",
    courteHeure: "dd/MM/y HH:mm",
    moyenne: "d MMM y",
    moyenneHeure: "d MMM y, HH:mm",
    longue: "d MMMM y",
    longueHeure: "d MMMM y 'at' HH:mm",
    longueJour: "EEEE d MMMM y",
    longueJourHeure: "EEEE d MMMM y 'at' HH:mm",
  },
  "es-ES": {
    courte: "dd/MM/y",
    courteHeure: "dd/MM/y HH:mm",
    moyenne: "d MMM y",
    moyenneHeure: "d MMM y, HH:mm",
    longue: "d 'de' MMMM 'de' y",
    longueHeure: "d 'de' MMMM 'de' y, 'a las' HH:mm",
    longueJour: "EEEE, d 'de' MMMM 'de' y",
    longueJourHeure: "EEEE, d 'de' MMMM 'de' y, 'a las' HH:mm",
  },
};

/** Le motif Angular (`formatDate`) d'un format, dans la langue de l'interface. */
export function motifDate(format: FormatDate): string {
  const langue = langueCourante();
  return FORMATS[langue === "qps" ? "fr" : langue][format];
}

/** Une date (objet, horodatage ou texte ISO) au format demandé ; vide si elle manque. */
export function formaterDate(date: Date | string | number | null | undefined, format: FormatDate = "courte"): string {
  if (date === null || date === undefined || date === "") return "";
  return formatDate(date, motifDate(format), localeCourante());
}

/**
 * `{{ d | dateApp: "longue" }}` : le pipe `date` d'Angular avec un format nommé, qui suit la
 * langue de l'interface. Une valeur absente donne `null`, comme le pipe `date`.
 */
@Pipe({ name: "dateApp" })
export class DateAppPipe implements PipeTransform {
  transform(date: Date | string | number | null | undefined, format: FormatDate = "courte"): string | null {
    return date === null || date === undefined || date === "" ? null : formaterDate(date, format);
  }
}
