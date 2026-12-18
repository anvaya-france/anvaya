import { enEuros } from "./calcul-catalogue";
import { ArticleResume } from "./catalogue.model";
import { CalculOperation, CiblesOperation, GenrePrix, LigneOperation, OperationPrix } from "./operations-prix.model";
import { localeCourante } from "../i18n/langue";
import { formaterDate } from "../i18n/dates";
import { versDecimaleLocale } from "../i18n/nombres";
import { selonNombre } from "../i18n/pluriel";

const euros = new Intl.NumberFormat(localeCourante(), { style: "currency", currency: "EUR", minimumFractionDigits: 2, maximumFractionDigits: 4 });

/** Un prix (1/10 000 €) ou un coefficient (millièmes), écrit pour l'écran. */
export function valeurLisible(genre: GenrePrix, v: number): string {
  if (genre === "coefficient") return (v / 1000).toLocaleString(localeCourante(), { minimumFractionDigits: 2, maximumFractionDigits: 3 });
  return euros.format(enEuros(v));
}

/** « + 5,6 % », « − 2 % ». */
export function ecartPourcent(l: Pick<LigneOperation, "ancien" | "nouveau">): string {
  if (l.ancien === 0) return "";
  const p = ((l.nouveau - l.ancien) / l.ancien) * 100;
  const t = Math.abs(p).toLocaleString(localeCourante(), { maximumFractionDigits: 1 });
  return p >= 0 ? $localize`:Hausse d'un prix en pourcentage:+ ${t}:pourcentage: %` : $localize`:Baisse d'un prix en pourcentage:− ${t}:pourcentage: %`;
}

/** « 4 prix de vente », « 1 barème » : le nombre de prix d'un genre touchés par une opération. */
export function nombreDeGenre(genre: GenrePrix, n: number): string {
  switch (genre) {
    case "prix_vente":
      return selonNombre(n, {
        one: $localize`:forme au singulier|Prix touchés par une opération:${n}:nombre: prix de vente`,
        other: $localize`:forme au pluriel|Prix touchés par une opération:${n}:nombre: prix de vente`,
      });
    case "prix_achat":
      return selonNombre(n, {
        one: $localize`:forme au singulier|Prix touchés par une opération:${n}:nombre: prix d'achat`,
        other: $localize`:forme au pluriel|Prix touchés par une opération:${n}:nombre: prix d'achat`,
      });
    case "prix_fournisseur":
      return selonNombre(n, { one: $localize`${n}:nombre: prix fournisseur`, other: $localize`${n}:nombre: prix fournisseurs` });
    case "coefficient":
      return selonNombre(n, { one: $localize`${n}:nombre: coefficient`, other: $localize`${n}:nombre: coefficients` });
    case "bareme":
      return selonNombre(n, { one: $localize`${n}:nombre: barème`, other: $localize`${n}:nombre: barèmes` });
    case "grille":
      return selonNombre(n, { one: $localize`${n}:nombre: ligne de tableau`, other: $localize`${n}:nombre: lignes de tableau` });
    case "liste":
      return selonNombre(n, { one: $localize`${n}:nombre: prix de liste`, other: $localize`${n}:nombre: prix de listes` });
  }
}

/** « 4 prix de vente, 1 barème ». */
export function resumeGenres(parGenre: [GenrePrix, number][]): string {
  return parGenre.map(([g, n]) => nombreDeGenre(g, n)).join(", ");
}

/** Le calcul écrit pour la liste : « + 5 %, finir en ,90 », « formule round(prix * 1.04, 1) ». */
export function resumeCalcul(c: CalculOperation): string {
  const v = versDecimaleLocale((c.valeur ?? "").trim());
  const nombre = v.replace(/^[-+]/, "");
  const baisse = v.startsWith("-");
  let calcul: string;
  if (c.mode === "formule") calcul = $localize`:Calcul d'une opération sur les prix:formule ${c.formule ?? ""}:formule:`;
  else if (c.mode === "pourcent")
    calcul = baisse ? $localize`:Calcul d'une opération sur les prix, baisse:− ${nombre}:valeur: %` : $localize`:Calcul d'une opération sur les prix, hausse:+ ${nombre}:valeur: %`;
  else calcul = baisse ? $localize`:Calcul d'une opération sur les prix, baisse:− ${nombre}:valeur: €` : $localize`:Calcul d'une opération sur les prix, hausse:+ ${nombre}:valeur: €`;
  switch (c.arrondi) {
    case "centime":
      return $localize`:Calcul d'une opération sur les prix, suivi de l'arrondi:${calcul}:calcul:, au centime`;
    case "dixieme":
      return $localize`:Calcul d'une opération sur les prix, suivi de l'arrondi:${calcul}:calcul:, à 0,10 €`;
    case "euro":
      return $localize`:Calcul d'une opération sur les prix, suivi de l'arrondi:${calcul}:calcul:, à l'euro`;
    case "fin90":
      return $localize`:Calcul d'une opération sur les prix, suivi de l'arrondi, prix finissant par 90 centimes:${calcul}:calcul:, finir en ,90`;
    default:
      return calcul;
  }
}

/** Les prix visés, écrits : « vente, barèmes ». */
export function resumeCibles(c: CiblesOperation): string {
  const noms: [keyof CiblesOperation, string][] = [
    ["vente", $localize`:Prix visés par une opération sur les prix:vente`],
    ["achat", $localize`:Prix visés par une opération sur les prix:achat`],
    ["coefficient", $localize`:Prix visés par une opération sur les prix:coefficients`],
    ["baremes", $localize`:Prix visés par une opération sur les prix:barèmes et tableaux`],
    ["listes", $localize`:Prix visés par une opération sur les prix:listes de prix`],
    ["reponses", $localize`:Prix visés par une opération sur les prix, configurateur:plus-values des réponses`],
  ];
  return noms.filter(([k]) => c[k]).map(([, l]) => l).join(", ");
}

/**
 * Codes d'articles tapés ou collés (séparés par des espaces, virgules, points-virgules ou
 * retours à la ligne) : les identifiants trouvés et les codes inconnus.
 */
export function articlesDesCodes(texte: string, articles: readonly ArticleResume[]): { ids: number[]; inconnus: string[] } {
  const parCode = new Map(articles.map((a) => [a.code.toLowerCase(), a.id]));
  const ids: number[] = [];
  const inconnus: string[] = [];
  for (const code of texte.split(/[\s,;]+/).filter((c) => c)) {
    const id = parCode.get(code.toLowerCase());
    if (id === undefined) inconnus.push(code);
    else if (!ids.includes(id)) ids.push(id);
  }
  return { ids, inconnus };
}

/** État d'une opération pour la liste. */
export function etatLisible(o: Pick<OperationPrix, "etat" | "dateEffet"> & { bilan?: OperationPrix["bilan"] }): string {
  if (o.etat === "programmee" && o.bilan?.echec)
    return $localize`:État d'une opération sur les prix:Non appliquée le ${formaterDate(o.bilan.echec.date, "courte")}:date: : ${o.bilan.echec.motif}:motif:`;
  if (o.etat === "programmee") return $localize`:État d'une opération sur les prix:Programmée au ${formaterDate(o.dateEffet, "courte")}:date:`;
  return o.etat === "appliquee"
    ? $localize`:accord avec « opération »|État d'une opération sur les prix:Appliquée`
    : $localize`:accord avec « opération »|État d'une opération sur les prix:Annulée`;
}
