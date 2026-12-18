/**
 * Langues de l'interface (docs/i18n.md). Le français est la langue source ; l'anglais (en-GB) et
 * l'espagnol (es-ES) sont des traductions. Miroir de `Langue` (src-tauri/src/i18n/mod.rs).
 *
 * Ce fichier ne contient aucun `$localize` : il est lu avant le chargement des traductions.
 */
export type Langue = "fr" | "en-GB" | "es-ES" | "qps";

/**
 * Langue d'un document (devis, facture, relance, e-mail), d'un client ou d'un fournisseur : la
 * pseudo-langue est réservée à l'interface de développement. Les choix sont `LANGUES`.
 */
export type LangueDocument = Exclude<Langue, "qps">;

export interface InfoLangue {
  code: Langue;
  /** Nom de la langue dans cette langue (jamais traduit). */
  nom: string;
  /** Locale des formats (`Intl`, `LOCALE_ID` d'Angular). */
  locale: string;
}

export const LANGUES: readonly (InfoLangue & { code: LangueDocument })[] = [
  { code: "fr", nom: "Français", locale: "fr-FR" },
  { code: "en-GB", nom: "English (United Kingdom)", locale: "en-GB" },
  { code: "es-ES", nom: "Español (España)", locale: "es-ES" },
];

/** Pseudo-langue de test (développement) : textes traduits encadrés de `⟦…⟧`, formats français. */
export const PSEUDO_LANGUE: InfoLangue = { code: "qps", nom: "⟦Pseudo-langue⟧", locale: "fr-FR" };

let courante: Langue = "fr";

/** Langue de l'interface, fixée au démarrage (`src/main.ts`) avant l'import de l'application. */
export const langueCourante = (): Langue => courante;

export function definirLangueCourante(langue: Langue): void {
  courante = langue;
}

/** Locale des formats de la langue courante : `fr-FR`, `en-GB` ou `es-ES`. */
export const localeCourante = (): string => (courante === "qps" ? PSEUDO_LANGUE : infoLangue(courante)).locale;

export function infoLangue(code: Langue): InfoLangue {
  return LANGUES.find((l) => l.code === code) ?? (code === "qps" ? PSEUDO_LANGUE : LANGUES[0]);
}

/**
 * Une langue depuis un code : `fr`, `en-GB`, `es-ES`, ou une variante courante (`fr-FR`, `en`,
 * `en-US`, `es`, `es-MX`…) ramenée à la langue la plus proche ; `qps` si `pseudo` est permis.
 */
export function versLangue(code: string | null | undefined, pseudo = false): Langue | null {
  const principale = (code ?? "").trim().toLowerCase().replace("_", "-").split("-")[0];
  switch (principale) {
    case "fr":
      return "fr";
    case "en":
      return "en-GB";
    case "es":
      return "es-ES";
    case "qps":
      return pseudo ? "qps" : null;
    default:
      return null;
  }
}
