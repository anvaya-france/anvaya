/**
 * Logique pure des listes : recherche, critères, période, tri, totaux.
 * Sans dépendance à Angular, couverte par liste.logique.spec.ts.
 */
import { normaliser } from "../../core/utils";
import {
  CodePeriode,
  ColonneListe,
  Critere,
  Operateur,
  Periode,
  Tri,
  TypeColonne,
  ValeurCellule,
} from "./liste.types";
import { localeCourante } from "../../core/i18n/langue";
import { versPointDecimal } from "../../core/i18n/nombres";

export const typeDe = <T>(c: ColonneListe<T>): TypeColonne => c.type ?? "texte";

export const estNumerique = (t: TypeColonne) => t === "nombre" || t === "montant";

/** Date locale `AAAA-MM-JJ`. */
export function dateLocale(d: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

/** Ramène une date ISO (éventuellement avec heure UTC) au jour local `AAAA-MM-JJ`. */
export function jourLocal(valeur: string): string {
  return valeur.length <= 10 ? valeur : dateLocale(new Date(valeur));
}

/** Texte d'une cellule tel qu'affiché, cherché et exporté. */
export function texteCellule<T>(colonne: ColonneListe<T>, ligne: T): string {
  if (colonne.texte) return colonne.texte(ligne);
  const v = colonne.valeur(ligne);
  return v === null || v === undefined ? "" : String(v);
}

/** Recherche rapide : chaque mot doit apparaître dans au moins une colonne. */
export function filtrerParRecherche<T>(lignes: readonly T[], colonnes: ColonneListe<T>[], recherche: string): T[] {
  const mots = normaliser(recherche).split(/\s+/).filter(Boolean);
  if (mots.length === 0) return [...lignes];
  return lignes.filter((ligne) => {
    const texte = normaliser(
      colonnes.map((c) => `${texteCellule(c, ligne)} ${c.recherche?.(ligne) ?? ""}`).join(" "),
    );
    return mots.every((mot) => texte.includes(mot));
  });
}

/** Opérateurs proposés selon le type de colonne. */
export function operateursPour(type: TypeColonne): { code: Operateur; libelle: string }[] {
  if (estNumerique(type) || type === "date") {
    return [
      { code: "egal", libelle: $localize`:Filtre sur un nombre ou une date:égal à` },
      { code: "inf", libelle: type === "date" ? $localize`:Filtre sur une date:avant le` : $localize`:Filtre sur un nombre:inférieur à` },
      { code: "sup", libelle: type === "date" ? $localize`:Filtre sur une date:après le` : $localize`:Filtre sur un nombre:supérieur à` },
      { code: "vide", libelle: $localize`:Filtre:est vide` },
      { code: "non_vide", libelle: $localize`:Filtre:n'est pas vide` },
    ];
  }
  return [
    { code: "contient", libelle: $localize`:Filtre sur un texte:contient` },
    { code: "ne_contient_pas", libelle: $localize`:Filtre sur un texte:ne contient pas` },
    { code: "egal", libelle: $localize`:Filtre sur un texte:est égal à` },
    { code: "different", libelle: $localize`:Filtre sur un texte:est différent de` },
    { code: "vide", libelle: $localize`:Filtre:est vide` },
    { code: "non_vide", libelle: $localize`:Filtre:n'est pas vide` },
  ];
}

function estVide(v: ValeurCellule): boolean {
  return v === null || v === undefined || v === "";
}

function verifierCritere<T>(ligne: T, colonne: ColonneListe<T>, critere: Critere): boolean {
  const type = typeDe(colonne);
  const brute = colonne.valeur(ligne);
  if (critere.operateur === "vide") return estVide(brute);
  if (critere.operateur === "non_vide") return !estVide(brute);
  if (critere.valeur.trim() === "") return true; // critère incomplet : ignoré

  if (estNumerique(type)) {
    const attendu = Number(versPointDecimal(critere.valeur.replace(/[\s\u00a0\u202f]/g, "")));
    if (Number.isNaN(attendu) || typeof brute !== "number") return false;
    if (critere.operateur === "egal") return brute === attendu;
    if (critere.operateur === "inf") return brute < attendu;
    if (critere.operateur === "sup") return brute > attendu;
    return true;
  }
  if (type === "date") {
    if (estVide(brute)) return false;
    const jour = jourLocal(String(brute));
    if (critere.operateur === "egal") return jour === critere.valeur;
    if (critere.operateur === "inf") return jour < critere.valeur;
    if (critere.operateur === "sup") return jour > critere.valeur;
    return true;
  }
  const texte = normaliser(texteCellule(colonne, ligne));
  const attendu = normaliser(critere.valeur);
  switch (critere.operateur) {
    case "contient":
      return texte.includes(attendu);
    case "ne_contient_pas":
      return !texte.includes(attendu);
    case "egal":
      return texte === attendu;
    case "different":
      return texte !== attendu;
    default:
      return true;
  }
}

/** Toutes les conditions doivent être remplies. */
export function appliquerCriteres<T>(lignes: readonly T[], colonnes: ColonneListe<T>[], criteres: Critere[]): T[] {
  const actifs = criteres
    .map((c) => ({ critere: c, colonne: colonnes.find((col) => col.id === c.colonne) }))
    .filter((x): x is { critere: Critere; colonne: ColonneListe<T> } => !!x.colonne);
  if (actifs.length === 0) return [...lignes];
  return lignes.filter((l) => actifs.every(({ critere, colonne }) => verifierCritere(l, colonne, critere)));
}

export const LIBELLES_PERIODE: Record<CodePeriode, string> = {
  toutes: $localize`:Période d'une liste:Toutes les dates`,
  mois: $localize`:Période d'une liste:Ce mois-ci`,
  mois_dernier: $localize`:Période d'une liste:Le mois dernier`,
  trimestre: $localize`:Période d'une liste:Ce trimestre`,
  annee: $localize`:Période d'une liste:Cette année`,
  annee_derniere: $localize`:Période d'une liste:L'année dernière`,
  personnalisee: $localize`:Période d'une liste:Période personnalisée…`,
};

/** Bornes incluses `[du, au]` d'une période, relativement à `aujourdHui`. */
export function bornesPeriode(periode: Periode, aujourdHui: Date): [string | null, string | null] {
  const a = aujourdHui.getFullYear();
  const m = aujourdHui.getMonth();
  const jour = (annee: number, mois: number, j: number) => dateLocale(new Date(annee, mois, j));
  switch (periode.code) {
    case "toutes":
      return [null, null];
    case "mois":
      return [jour(a, m, 1), jour(a, m + 1, 0)];
    case "mois_dernier":
      return [jour(a, m - 1, 1), jour(a, m, 0)];
    case "trimestre": {
      const debut = m - (m % 3);
      return [jour(a, debut, 1), jour(a, debut + 3, 0)];
    }
    case "annee":
      return [`${a}-01-01`, `${a}-12-31`];
    case "annee_derniere":
      return [`${a - 1}-01-01`, `${a - 1}-12-31`];
    case "personnalisee":
      return [periode.du || null, periode.au || null];
  }
}

export function filtrerParPeriode<T>(
  lignes: readonly T[],
  colonne: ColonneListe<T> | undefined,
  periode: Periode,
  aujourdHui: Date,
): T[] {
  const [du, au] = bornesPeriode(periode, aujourdHui);
  if (!colonne || (!du && !au)) return [...lignes];
  return lignes.filter((l) => {
    const v = colonne.valeur(l);
    if (estVide(v)) return false;
    const j = jourLocal(String(v));
    return (!du || j >= du) && (!au || j <= au);
  });
}

const comparateurTexte = new Intl.Collator(localeCourante(), { sensitivity: "base", numeric: true });

/** Tri stable ; les cellules vides vont toujours à la fin. */
export function trier<T>(lignes: readonly T[], colonne: ColonneListe<T> | undefined, sens: Tri["sens"]): T[] {
  if (!colonne) return [...lignes];
  const type = typeDe(colonne);
  const facteur = sens === "asc" ? 1 : -1;
  return [...lignes]
    .map((ligne, index) => ({ ligne, index }))
    .sort((x, y) => {
      const a = colonne.valeur(x.ligne);
      const b = colonne.valeur(y.ligne);
      if (estVide(a) || estVide(b)) {
        return estVide(a) === estVide(b) ? x.index - y.index : estVide(a) ? 1 : -1;
      }
      let ordre: number;
      if (estNumerique(type)) ordre = Number(a) - Number(b);
      else if (type === "date") ordre = String(a) < String(b) ? -1 : String(a) > String(b) ? 1 : 0;
      else ordre = comparateurTexte.compare(texteCellule(colonne, x.ligne), texteCellule(colonne, y.ligne));
      return ordre * facteur || x.index - y.index;
    })
    .map((x) => x.ligne);
}

/** Totaux des colonnes marquées `total`, arrondis au centime. */
export function calculerTotaux<T>(lignes: readonly T[], colonnes: ColonneListe<T>[]): Record<string, number> {
  const totaux: Record<string, number> = {};
  for (const c of colonnes) {
    if (!c.total) continue;
    const somme = lignes.reduce((s, l) => {
      const v = c.valeur(l);
      return typeof v === "number" ? s + v : s;
    }, 0);
    totaux[c.id] = Math.round(somme * 100) / 100;
  }
  return totaux;
}

/** Valeur exportée : nombre pour les colonnes numériques, date locale, sinon texte. */
export function valeurExport<T>(colonne: ColonneListe<T>, ligne: T): string | number | null {
  const type = typeDe(colonne);
  const v = colonne.valeur(ligne);
  if (estNumerique(type)) return typeof v === "number" ? v : null;
  if (type === "date") return estVide(v) ? null : jourLocal(String(v));
  const texte = texteCellule(colonne, ligne);
  return texte === "" ? null : texte;
}
