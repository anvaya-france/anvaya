import { IDENTIFIANTS_NATIONAUX, estPaysFrance, nomPays, tvaDUnAutrePays } from "../../core/pays/pays";

/**
 * Aides des champs d'identité qui dépendent du pays d'établissement d'un client ou d'un
 * fournisseur (docs/tiers.md) : communes aux deux fiches.
 */

/** Aide du numéro d'identification : le nom local du registre et un exemple, s'ils sont connus. */
export function aideIdentifiantNational(pays: string): string {
  const id = IDENTIFIANTS_NATIONAUX[pays];
  return id
    ? $localize`:aide du numéro d'identification d'une entreprise étrangère:${nomPays(pays)}:pays: : ${id.nom}:nom:, par exemple ${id.exemple}:exemple:.`
    : $localize`Le numéro du registre des entreprises de son pays.`;
}

/** Exemple de numéro d'identification du pays, en texte indicatif. */
export function exempleIdentifiantNational(pays: string): string {
  return IDENTIFIANTS_NATIONAUX[pays]?.exemple ?? "";
}

/** Avertissement non bloquant : le numéro de TVA est d'un autre pays de l'Union. */
export function avertissementTvaAutrePays(pays: string, tva: string | null | undefined): string | null {
  if (estPaysFrance(pays)) return null;
  const autre = tvaDUnAutrePays(pays, tva);
  return autre ? $localize`Attention : ce numéro de TVA est d'un autre pays (${autre}:prefixe:).` : null;
}

/** Exemples de formes juridiques étrangères, saisies en toutes lettres. */
export const EXEMPLE_FORME_ETRANGERE = $localize`:formes juridiques étrangères en exemple:Ex. SRL, GmbH, S.L.`;
