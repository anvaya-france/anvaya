import { formatNombre } from "../i18n/nombres";

/**
 * Langage des formules du catalogue (docs/expressions.md) : contrôle et essai, faits par
 * Rust (commandes verifier_expression et essayer_expression).
 */

/** Ce que le champ attend de la formule. */
export type UsageExpression = "formule_grille" | "nombre" | "condition" | "valeur" | "operande";

export type TypeExpression = "nombre" | "texte" | "booleen" | "date" | "liste" | "inconnu";

/** Type du résultat d'une formule, en minuscules (« résultat : nombre »). */
export const LIBELLES_TYPE: Record<TypeExpression, string> = {
  nombre: $localize`:Type du résultat d'une formule:nombre`,
  texte: $localize`:Type du résultat d'une formule:texte`,
  booleen: $localize`:Type du résultat d'une formule:oui/non`,
  date: $localize`:Type du résultat d'une formule:date`,
  liste: $localize`:Type du résultat d'une formule:liste`,
  inconnu: $localize`:Type du résultat d'une formule, quand il n'est pas connu:valeur`,
};

/** Partie fautive en caractères (comme Rust : un caractère = un point de code). */
export interface ErreurExpression {
  debut: number;
  fin: number;
  message: string;
}

export interface VerificationExpression {
  valide: boolean;
  typeResultat: TypeExpression | null;
  erreur: ErreurExpression | null;
  /** Références utilisées : « largeur », « article.essence », « vantaux[].ouverture »… */
  references: string[];
}

export type ValeurAffichee =
  | { type: "vide" }
  | { type: "nombre"; valeur: string }
  | { type: "texte"; valeur: string }
  | { type: "booleen"; valeur: boolean }
  | { type: "liste"; valeur: string[] };

export interface EssaiExpression {
  valide: boolean;
  typeResultat: TypeExpression | null;
  resultat: ValeurAffichee | null;
  erreur: ErreurExpression | null;
  references: string[];
}

/** Texte découpé autour de la partie fautive ; une erreur en fin de formule souligne une espace. */
export function decouperErreur(texte: string, debut: number, fin: number): { avant: string; faute: string; apres: string } {
  const caracteres = Array.from(texte);
  const d = Math.min(Math.max(debut, 0), caracteres.length);
  const f = Math.min(Math.max(fin, d), caracteres.length);
  const faute = caracteres.slice(d, f).join("");
  return { avant: caracteres.slice(0, d).join(""), faute: faute || " ", apres: caracteres.slice(f).join("") };
}

/**
 * Nombre exact (« 1234.5 ») écrit dans la langue de l'interface : « 1 234,50 » en français,
 * « 1,234.50 » en anglais (2 décimales au moins s'il n'est pas entier, toutes les décimales gardées).
 */
export function nombreExact(exact: string): string {
  const decimales = exact.includes(".");
  // `Intl` lit le texte sans passer par un `number` : aucune décimale n'est arrondie.
  return formatNombre({ minimumFractionDigits: decimales ? 2 : 0, maximumFractionDigits: 100 }).format(exact as unknown as number);
}

export function formaterValeur(v: ValeurAffichee): string {
  switch (v.type) {
    case "vide":
      return $localize`:accord avec « résultat »|Résultat d'une formule sans valeur:vide`;
    case "nombre":
      return nombreExact(v.valeur);
    case "texte":
      return $localize`:Résultat texte d'une formule, entre guillemets:« ${v.valeur}:texte: »`;
    case "booleen":
      return v.valeur ? $localize`:Résultat oui / non d'une formule:vrai` : $localize`:Résultat oui / non d'une formule:faux`;
    case "liste":
      return v.valeur.length ? v.valeur.join(", ") : $localize`:Résultat d'une formule:liste vide`;
  }
}
