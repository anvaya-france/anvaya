/**
 * Nombres selon la langue de l'interface (docs/i18n.md) : jamais de `toLocaleString("fr-FR")` ni
 * de `replace(".", ",")` écrits à la main.
 */
import { localeCourante } from "./langue";

/** « , » en français et en espagnol, « . » en anglais. */
export const separateurDecimal = (): "," | "." => (localeCourante() === "en-GB" ? "." : ",");

/**
 * Un nombre tapé, ramené au point décimal pour `Number()` ou une expression régulière ; les espaces
 * restent à la charge de l'appelant (leurs règles varient d'un écran à l'autre).
 *
 * - Avec « , » et « . » à la fois, le dernier des deux est la marque décimale, l'autre sépare les
 *   milliers : « 1.234,5 » et « 1,234.5 » valent 1234,5 dans toutes les langues.
 * - En anglais, « 1,234 » ou « 12,345,678 » (groupes de trois chiffres) sont des milliers.
 * - Sinon, la première virgule est la marque décimale, comme avant : « 12,5 » vaut 12,5 partout.
 */
export function versPointDecimal(texte: string): string {
  const virgule = texte.lastIndexOf(",");
  const point = texte.lastIndexOf(".");
  if (virgule >= 0 && point >= 0) {
    // Les milliers doivent former des groupes de trois chiffres : « 1.5,3 » n'est pas un nombre.
    const [milliers, marque] = virgule > point ? [".", ","] : [",", "."];
    const entiere = texte.slice(0, Math.max(virgule, point)).trim();
    const groupes = new RegExp(`^[-+−]?[1-9]\\d{0,2}(\\${milliers}\\d{3})+$`);
    if (!groupes.test(entiere) || texte.indexOf(marque) !== Math.max(virgule, point)) return texte.replace(",", ".");
    return texte.split(milliers).join("").replace(",", ".");
  }
  if (virgule >= 0 && separateurDecimal() === "." && /^[-+−]?[1-9]\d{0,2}(,\d{3})+$/.test(texte.trim())) {
    return texte.replace(/,/g, "");
  }
  return texte.replace(",", ".");
}

/** Un nombre écrit avec le point (`String(12.5)`) → marque décimale de la langue : « 12,5 » en français. */
export const versDecimaleLocale = (texte: string): string => texte.replace(".", separateurDecimal());

const formatsNombre = new Map<string, Intl.NumberFormat>();

/** `Intl.NumberFormat` de la langue de l'interface (mis en cache par options). */
export function formatNombre(options: Intl.NumberFormatOptions = {}): Intl.NumberFormat {
  const cle = `${localeCourante()}|${JSON.stringify(options)}`;
  let format = formatsNombre.get(cle);
  if (!format) {
    format = new Intl.NumberFormat(localeCourante(), options);
    formatsNombre.set(cle, format);
  }
  return format;
}

/** Un nombre écrit dans la langue de l'interface (« 1 234,5 » en français, « 1,234.5 » en anglais). */
export const formaterNombre = (n: number, options?: Intl.NumberFormatOptions): string => formatNombre(options).format(n);

/** Un montant en euros (nombre d'euros, pas de centimes) : « 1 234,50 € », « €1,234.50 », « 1234,50 € ». */
export const formaterEuros = (euros: number, options?: Intl.NumberFormatOptions): string =>
  formatNombre({ style: "currency", currency: "EUR", ...options }).format(euros);
