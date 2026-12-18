import { enEuros } from "./calcul-catalogue";
import { ArticleResume } from "./catalogue.model";
import { CalculOperation, CiblesOperation, GenrePrix, LigneOperation, OperationPrix } from "./operations-prix.model";
import { localeCourante } from "../i18n/langue";
import { versDecimaleLocale } from "../i18n/nombres";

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
  return `${p >= 0 ? "+" : "−"} ${t} %`;
}

export const LIBELLES_GENRE: Record<GenrePrix, [string, string]> = {
  prix_vente: ["prix de vente", "prix de vente"],
  prix_achat: ["prix d'achat", "prix d'achat"],
  prix_fournisseur: ["prix fournisseur", "prix fournisseurs"],
  coefficient: ["coefficient", "coefficients"],
  bareme: ["barème", "barèmes"],
  grille: ["ligne de tableau", "lignes de tableau"],
  liste: ["prix de liste", "prix de listes"],
};

/** « 4 prix de vente, 1 barème ». */
export function resumeGenres(parGenre: [GenrePrix, number][]): string {
  return parGenre.map(([g, n]) => `${n} ${LIBELLES_GENRE[g][n > 1 ? 1 : 0]}`).join(", ");
}

/** Le calcul écrit pour la liste : « + 5 %, finir en ,90 », « formule round(prix * 1.04, 1) ». */
export function resumeCalcul(c: CalculOperation): string {
  const arrondi = { aucun: "", centime: "au centime", dixieme: "à 0,10 €", euro: "à l'euro", fin90: "finir en ,90" }[c.arrondi];
  const v = versDecimaleLocale((c.valeur ?? "").trim());
  const signe = v.startsWith("-") ? "−" : "+";
  const nombre = v.replace(/^[-+]/, "");
  const base = c.mode === "formule" ? `formule ${c.formule ?? ""}` : c.mode === "pourcent" ? `${signe} ${nombre} %` : `${signe} ${nombre} €`;
  return arrondi ? `${base}, ${arrondi}` : base;
}

/** Les prix visés, écrits : « vente, barèmes ». */
export function resumeCibles(c: CiblesOperation): string {
  const noms: [keyof CiblesOperation, string][] = [
    ["vente", "vente"],
    ["achat", "achat"],
    ["coefficient", "coefficients"],
    ["baremes", "barèmes et tableaux"],
    ["listes", "listes de prix"],
    ["reponses", "plus-values des réponses"],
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
  const jour = (d: string) => d.split("-").reverse().join("/");
  if (o.etat === "programmee" && o.bilan?.echec) return `Non appliquée le ${jour(o.bilan.echec.date)} : ${o.bilan.echec.motif}`;
  if (o.etat === "programmee") return `Programmée au ${jour(o.dateEffet)}`;
  return o.etat === "appliquee" ? "Appliquée" : "Annulée";
}
