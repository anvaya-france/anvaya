/** Minuscule et sans accents, pour une recherche tolérante ("Égl" trouve "eglise"). */
export function normaliser(texte: string): string {
  return texte
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase()
    .trim();
}

export function correspond(recherche: string, ...champs: (string | null | undefined)[]): boolean {
  const q = normaliser(recherche);
  if (!q) return true;
  return champs.some((c) => c != null && normaliser(c).includes(q));
}

/** Petits mots ignorés pour les initiales (« Atelier du Chêne » → « AC »). */
const MOTS_VIDES = new Set(["de", "du", "des", "la", "le", "les", "l", "d", "et", "en", "au", "aux", "sur", "ei"]);

export function initiales(nom: string): string {
  const mots = nom.split(/[\s''-]+/).filter((mot) => /^\p{L}/u.test(mot));
  const utiles = mots.filter((mot) => !MOTS_VIDES.has(mot.toLowerCase()));
  return (utiles.length ? utiles : mots)
    .slice(0, 2)
    .map((mot) => mot[0].toUpperCase())
    .join("");
}

export const JOUR_MS = 24 * 60 * 60 * 1000;

/** Date située `n` jours avant aujourd'hui (les données de démo restent ainsi récentes). */
export function ilYA(n: number): Date {
  const d = new Date();
  d.setHours(9, 0, 0, 0);
  d.setDate(d.getDate() - n);
  return d;
}

export function joursDepuis(date: Date): number {
  return Math.floor((Date.now() - date.getTime()) / JOUR_MS);
}
