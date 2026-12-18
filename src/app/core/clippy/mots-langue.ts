import { Langue, langueCourante } from "../i18n/langue";

/**
 * Mots que l'utilisateur tape dans sa langue (mots-clés des guides hors ligne, mots vides,
 * verbes de lieu ou de création), comparés à sa question après normalisation (minuscules,
 * sans accents). Ce ne sont pas des traductions : chaque langue a sa propre liste, écrite
 * pour elle (docs/i18n.md). Ils ne sont jamais affichés.
 *
 * Une liste vide (en-GB et es-ES tant que la phase 5 ne les a pas remplies) retombe sur le
 * français.
 */
export interface MotsParLangue {
  fr: readonly string[];
  "en-GB": readonly string[];
  "es-ES": readonly string[];
}

/**
 * Les mots de `langue` (par défaut, la langue de l'interface) ; ceux du français si cette
 * langue n'en a pas encore, et pour la pseudo-langue.
 */
export function motsDeLaLangue(mots: MotsParLangue, langue: Langue = langueCourante()): readonly string[] {
  const propres = langue === "en-GB" || langue === "es-ES" ? mots[langue] : mots.fr;
  return propres.length ? propres : mots.fr;
}

const motifs = new WeakMap<readonly string[], RegExp>();

/** Reconnaît, dans un texte normalisé, l'un des mots (ou expressions) en entier. */
export function motifDesMots(mots: readonly string[]): RegExp {
  let motif = motifs.get(mots);
  if (!motif) {
    const alternatives = mots.map((m) => m.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
    motif = new RegExp(`\\b(${alternatives.join("|")})\\b`);
    motifs.set(mots, motif);
  }
  return motif;
}
