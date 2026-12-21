import { localeCourante } from "../i18n/langue";
import { CODES_PAYS } from "./codes";

/**
 * Pays des clients, des fournisseurs et des adresses (docs/tiers.md). Un pays s'enregistre par son
 * code ISO 3166-1 alpha-2 ; son nom vient d'`Intl.DisplayNames` (données Unicode CLDR), dans la
 * langue de l'interface. Miroir de src-tauri/src/commun/pays.rs.
 */

export interface Pays {
  code: string;
  /** Nom dans la langue de l'interface. */
  nom: string;
  /** Clés de recherche : nom affiché, nom français et code, sans accents ni casse. */
  cles: string[];
}

/** Les 27 États membres de l'Union européenne. */
export const UE: ReadonlySet<string> = new Set(
  "AT BE BG CY CZ DE DK EE ES FI FR GR HR HU IE IT LT LU LV MT NL PL PT RO SE SI SK".split(" "),
);
/** Proposés juste après la France : l'Espace économique européen, la Suisse et le Royaume-Uni. */
const PROCHES: ReadonlySet<string> = new Set([...UE, "IS", "LI", "NO", "CH", "GB"]);

/** Texte en minuscules, sans accents ; apostrophes, tirets et ponctuation lus comme des espaces. */
export function cleRecherche(texte: string): string {
  return texte
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/[’'\-,.()]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

const noms = new Map<string, Intl.DisplayNames>();
function nommeur(locale: string): Intl.DisplayNames {
  let n = noms.get(locale);
  if (!n) {
    n = new Intl.DisplayNames([locale], { type: "region", fallback: "code" });
    noms.set(locale, n);
  }
  return n;
}

/** Le code est-il l'un des pays proposés ? */
export function paysConnu(code: string | null | undefined): boolean {
  return !!code && CODES_PAYS.includes(code);
}

/**
 * Nom d'un pays dans la langue de l'interface. Une valeur qui n'est pas un code connu (adresse
 * saisie avant les codes) est rendue telle quelle.
 */
export function nomPays(code: string | null | undefined, locale = localeCourante()): string {
  const c = (code ?? "").trim();
  if (!paysConnu(c.toUpperCase())) return c;
  return nommeur(locale).of(c.toUpperCase()) ?? c;
}

/** Le pays désigne-t-il la France (vide, « FR » ou « France ») ? */
export function estPaysFrance(pays: string | null | undefined): boolean {
  const p = (pays ?? "").trim().toLowerCase();
  return p === "" || p === "fr" || p === "france";
}

let cache: { locale: string; liste: Pays[] } | null = null;

/** Tous les pays proposés : la France, puis les pays proches (UE, EEE, Suisse, Royaume-Uni), puis les autres. */
export function listePays(locale = localeCourante()): Pays[] {
  if (cache?.locale === locale) return cache.liste;
  const local = nommeur(locale);
  const francais = nommeur("fr-FR");
  const tri = new Intl.Collator(locale);
  const pays = CODES_PAYS.map((code) => {
    const nom = local.of(code) ?? code;
    return { code, nom, cles: [...new Set([cleRecherche(nom), cleRecherche(francais.of(code) ?? code), code.toLowerCase()])] };
  });
  const rang = (p: Pays) => (p.code === "FR" ? 0 : PROCHES.has(p.code) ? 1 : 2);
  const liste = pays.sort((a, b) => rang(a) - rang(b) || tri.compare(a.nom, b.nom));
  cache = { locale, liste };
  return liste;
}

/**
 * Pays dont un nom ou le code commence par la saisie (un mot du nom suffit : « bas » trouve les
 * Pays-Bas), dans l'ordre de `listePays`. Saisie vide : tous.
 */
export function rechercherPays(saisie: string, locale = localeCourante()): Pays[] {
  const q = cleRecherche(saisie);
  const liste = listePays(locale);
  if (!q) return liste;
  const commence = (p: Pays) => p.cles.some((c) => c.startsWith(q));
  const mot = (p: Pays) => p.cles.some((c) => c.split(" ").some((m) => m.startsWith(q)));
  return [...liste.filter(commence), ...liste.filter((p) => !commence(p) && mot(p))];
}

/** Code d'un pays saisi en toutes lettres ou par son code (nom affiché ou français) ; `null` s'il n'est pas reconnu. */
export function codePays(saisie: string | null | undefined, locale = localeCourante()): string | null {
  const q = cleRecherche(saisie ?? "");
  if (!q) return null;
  return listePays(locale).find((p) => p.cles.includes(q))?.code ?? null;
}

/** Numéro d'identification des entreprises d'un pays : son nom local et un exemple. */
export interface IdentifiantNational {
  nom: string;
  exemple: string;
}

/**
 * Identifiants des registres d'entreprises en Europe (noms propres et sigles locaux, jamais
 * traduits). Un pays absent garde l'aide générique.
 */
export const IDENTIFIANTS_NATIONAUX: Readonly<Record<string, IdentifiantNational>> = {
  AT: { nom: "Firmenbuchnummer (FN)", exemple: "FN 123456a" }, // i18n-ignorer : sigle local
  BE: { nom: "KBO / BCE", exemple: "0123.456.789" }, // i18n-ignorer : sigle local
  BG: { nom: "ЕИК / EIK", exemple: "123456789" }, // i18n-ignorer : sigle local
  CH: { nom: "UID / IDE", exemple: "CHE-123.456.789" }, // i18n-ignorer : sigle local
  CY: { nom: "HE", exemple: "HE123456" }, // i18n-ignorer : sigle local
  CZ: { nom: "IČO", exemple: "12345678" }, // i18n-ignorer : sigle local
  DE: { nom: "Handelsregisternummer (HRB)", exemple: "HRB 12345" }, // i18n-ignorer : sigle local
  DK: { nom: "CVR-nummer", exemple: "12345678" }, // i18n-ignorer : sigle local
  EE: { nom: "Registrikood", exemple: "12345678" }, // i18n-ignorer : sigle local
  ES: { nom: "NIF", exemple: "B12345678" }, // i18n-ignorer : sigle local
  FI: { nom: "Y-tunnus", exemple: "1234567-8" }, // i18n-ignorer : sigle local
  GB: { nom: "Company number", exemple: "01234567" }, // i18n-ignorer : sigle local
  GR: { nom: "ΓΕΜΗ / GEMI", exemple: "123456789000" }, // i18n-ignorer : sigle local
  HR: { nom: "OIB", exemple: "12345678901" }, // i18n-ignorer : sigle local
  HU: { nom: "Cégjegyzékszám", exemple: "01-09-123456" }, // i18n-ignorer : sigle local
  IE: { nom: "CRO number", exemple: "123456" }, // i18n-ignorer : sigle local
  IS: { nom: "Kennitala", exemple: "123456-7890" }, // i18n-ignorer : sigle local
  IT: { nom: "Codice fiscale", exemple: "12345678901" }, // i18n-ignorer : sigle local
  LI: { nom: "Handelsregister (FL)", exemple: "FL-0001.234.567-8" }, // i18n-ignorer : sigle local
  LT: { nom: "Įmonės kodas", exemple: "123456789" }, // i18n-ignorer : sigle local
  LU: { nom: "RCS", exemple: "B123456" }, // i18n-ignorer : sigle local
  LV: { nom: "Reģistrācijas numurs", exemple: "40001234567" }, // i18n-ignorer : sigle local
  MT: { nom: "Company registration (C)", exemple: "C12345" }, // i18n-ignorer : sigle local
  NL: { nom: "KvK-nummer", exemple: "12345678" }, // i18n-ignorer : sigle local
  NO: { nom: "Organisasjonsnummer", exemple: "123456789" }, // i18n-ignorer : sigle local
  PL: { nom: "KRS", exemple: "0000123456" }, // i18n-ignorer : sigle local
  PT: { nom: "NIPC", exemple: "501234567" }, // i18n-ignorer : sigle local
  RO: { nom: "CUI", exemple: "12345678" }, // i18n-ignorer : sigle local
  SE: { nom: "Organisationsnummer", exemple: "556123-4567" }, // i18n-ignorer : sigle local
  SI: { nom: "Matična številka", exemple: "1234567000" }, // i18n-ignorer : sigle local
  SK: { nom: "IČO", exemple: "12345678" }, // i18n-ignorer : sigle local
};

/** Préfixe attendu du numéro de TVA d'un pays de l'Union européenne (la Grèce : EL). */
export function prefixeTva(code: string): string | null {
  if (!UE.has(code)) return null;
  return code === "GR" ? "EL" : code;
}

/**
 * Le numéro de TVA saisi est-il d'un autre pays de l'Union que celui du tiers ? Renvoie son
 * préfixe dans ce cas (avertissement non bloquant), sinon `null`.
 */
export function tvaDUnAutrePays(code: string, tva: string | null | undefined): string | null {
  const attendu = prefixeTva(code);
  const prefixe = (tva ?? "").replace(/\s/g, "").slice(0, 2).toUpperCase();
  if (!attendu || !/^[A-Z]{2}$/.test(prefixe)) return null;
  return prefixe === attendu ? null : prefixe;
}
