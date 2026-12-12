/**
 * Langage des formules du catalogue (docs/expressions.md) : contrôle et essai, faits par
 * Rust (commandes verifier_expression et essayer_expression).
 */

/** Ce que le champ attend de la formule. */
export type UsageExpression = "formule_grille" | "nombre" | "condition" | "valeur" | "operande";

export type TypeExpression = "nombre" | "texte" | "booleen" | "date" | "liste" | "inconnu";

export const LIBELLES_TYPE: Record<TypeExpression, string> = {
  nombre: "nombre",
  texte: "texte",
  booleen: "oui/non",
  date: "date",
  liste: "liste",
  inconnu: "valeur",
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

const ESPACE_MILLIERS = "\u202f";

/** Nombre exact (« 1234.5 ») écrit à la française : « 1 234,50 » (2 décimales au moins s'il n'est pas entier). */
export function nombreFrancais(exact: string): string {
  const negatif = exact.startsWith("-");
  const [entier, decimales = ""] = (negatif ? exact.slice(1) : exact).split(".");
  const groupe = entier.replace(/\B(?=(\d{3})+(?!\d))/g, ESPACE_MILLIERS);
  const partie = decimales ? "," + decimales.padEnd(2, "0") : "";
  return `${negatif ? "-" : ""}${groupe}${partie}`;
}

export function formaterValeur(v: ValeurAffichee): string {
  switch (v.type) {
    case "vide":
      return "vide";
    case "nombre":
      return nombreFrancais(v.valeur);
    case "texte":
      return `« ${v.valeur} »`;
    case "booleen":
      return v.valeur ? "vrai" : "faux";
    case "liste":
      return v.valeur.length ? v.valeur.join(", ") : "liste vide";
  }
}
