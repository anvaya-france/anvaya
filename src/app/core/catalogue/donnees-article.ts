import { FormControl, FormGroup } from "@angular/forms";

import { depuisUnites, versUnites } from "../calcul/calcul";
import {
  ArticleDetail,
  EcoArticle,
  FamilleArticle,
  Filiere,
  Propriete,
  SaisieAssociation,
  SaisieEcoArticle,
  SaisieProprieteArticle,
  SaisieReference,
  TypeAssociation,
  TypeReference,
} from "./catalogue.model";
import { formaterDate } from "../i18n/dates";
import { versDecimaleLocale, versPointDecimal } from "../i18n/nombres";

/**
 * Données d'article de l'étape C4a dans le formulaire : propriétés, références, articles
 * liés, éco-contribution. Toutes les lignes sont envoyées (une ligne vide est ignorée par
 * Rust) : les erreurs désignent la ligne du formulaire sans traduction d'indice.
 */

// --- Propriétés -----------------------------------------------------------------

/** Propriété attendue sur un article, et la famille la plus proche qui l'attend. */
export interface Attendue {
  proprieteId: number;
  obligatoire: boolean;
  familleId: number;
  famille: string;
}

/**
 * Propriétés attendues sur un article de la famille et de ses familles parentes (la plus
 * proche d'abord) ; obligatoire si une famille l'exige, ou si la propriété est « obligatoire
 * dès qu'une famille l'attend ». Miroir de heritage.rs.
 */
export function proprietesAttendues(familles: readonly FamilleArticle[], proprietes: readonly Propriete[], familleId: number | null): Attendue[] {
  const parId = new Map(familles.map((f) => [f.id, f]));
  const globales = new Map(proprietes.map((p) => [p.id, p.obligatoire]));
  const attendues: Attendue[] = [];
  let courante = familleId;
  for (let n = 0; courante !== null && n < 16; n++) {
    const f = parId.get(courante);
    if (!f) break;
    for (const a of f.proprietes ?? []) {
      const deja = attendues.find((x) => x.proprieteId === a.proprieteId);
      if (deja) deja.obligatoire ||= a.obligatoire;
      else attendues.push({ proprieteId: a.proprieteId, obligatoire: a.obligatoire || !!globales.get(a.proprieteId), familleId: f.id ?? 0, famille: f.nom });
    }
    courante = f.parentId;
  }
  return attendues;
}

export type ProprieteForm = FormGroup<{
  proprieteId: FormControl<number | null>;
  /** Texte saisi ; pour une liste, l'id de la valeur ; pour oui/non, true/false. */
  valeur: FormControl<string>;
  /** Ajoutée à la main (non attendue par la famille) : elle peut être retirée. */
  ajoutee: FormControl<boolean>;
}>;

/** Valeur stockée → texte du formulaire : 18.5 → « 18,5 », liste → id de la valeur. */
export function valeurFormulaire(def: Pick<Propriete, "typeDonnee">, valeur: string | null, valeurId: number | null): string {
  switch (def.typeDonnee) {
    case "nombre":
      return valeur ? versDecimaleLocale(valeur) : "";
    case "liste":
      return valeurId !== null ? String(valeurId) : "";
    default:
      return valeur ?? "";
  }
}

/** Valeur par défaut d'une propriété (code pour une liste) → texte du formulaire. */
export function valeurParDefaut(def: Propriete): string {
  if (!def.valeurDefaut) return "";
  if (def.typeDonnee === "liste") {
    const v = def.valeurs.find((x) => x.code?.toLowerCase() === def.valeurDefaut!.toLowerCase());
    return v?.id != null ? String(v.id) : "";
  }
  return valeurFormulaire(def, def.valeurDefaut, null);
}

export function creerPropriete(proprieteId: number, valeur = "", ajoutee = false): ProprieteForm {
  return new FormGroup({
    proprieteId: new FormControl<number | null>(proprieteId),
    valeur: new FormControl(valeur, { nonNullable: true }),
    ajoutee: new FormControl(ajoutee, { nonNullable: true }),
  });
}

export function versSaisieProprietes(lignes: ProprieteForm["value"][], definitions: readonly Propriete[]): SaisieProprieteArticle[] {
  return lignes.map((l) => {
    const def = definitions.find((d) => d.id === l.proprieteId);
    const t = (l.valeur ?? "").trim();
    if (!t) return { proprieteId: l.proprieteId ?? null, valeur: null, valeurId: null };
    if (def?.typeDonnee === "liste") return { proprieteId: l.proprieteId ?? null, valeur: null, valeurId: Number(t) };
    // Un nombre part en Rust au point décimal, quelle que soit la langue de saisie.
    return { proprieteId: l.proprieteId ?? null, valeur: def?.typeDonnee === "nombre" ? versPointDecimal(t) : t, valeurId: null };
  });
}

/**
 * Lignes de propriétés après un changement de famille : celles qui ont une valeur ou ont été
 * ajoutées restent ; les attendues manquantes s'ajoutent (avec leur valeur par défaut sur un
 * nouvel article) ; les vides qui ne sont plus attendues s'en vont.
 */
export function synchroniserProprietes(
  lignes: ProprieteForm["value"][],
  attendues: readonly Attendue[],
  definitions: readonly Propriete[],
  nouvelArticle: boolean,
): { proprieteId: number; valeur: string; ajoutee: boolean }[] {
  const attenduesIds = new Set(attendues.map((a) => a.proprieteId));
  const gardees = lignes
    .filter((l) => l.proprieteId != null && ((l.valeur ?? "").trim() || l.ajoutee || attenduesIds.has(l.proprieteId)))
    .map((l) => ({ proprieteId: l.proprieteId!, valeur: l.valeur ?? "", ajoutee: !attenduesIds.has(l.proprieteId!) }));
  for (const a of attendues) {
    if (gardees.some((g) => g.proprieteId === a.proprieteId)) continue;
    const def = definitions.find((d) => d.id === a.proprieteId);
    gardees.push({ proprieteId: a.proprieteId, valeur: nouvelArticle && def ? valeurParDefaut(def) : "", ajoutee: false });
  }
  return gardees;
}

/** Valeur lisible : liste → libellé, oui/non, nombre à la française avec l'unité, date jj/mm/aaaa. */
export function libelleValeur(def: Pick<Propriete, "typeDonnee" | "valeurs" | "unite"> | undefined, canonique: string | null | undefined): string {
  if (canonique === null || canonique === undefined || canonique === "") return "";
  switch (def?.typeDonnee) {
    case "liste":
      return def.valeurs.find((v) => v.code === canonique)?.libelle ?? canonique;
    case "booleen":
      return canonique === "true" ? $localize`Oui` : $localize`Non`;
    case "nombre":
      return `${versDecimaleLocale(canonique)}${def.unite ? ` ${def.unite}` : ""}`;
    case "date": {
      return /^\d{4}-\d{2}-\d{2}$/.test(canonique) ? formaterDate(canonique, "courte") : canonique;
    }
    default:
      return canonique;
  }
}

// --- Références -----------------------------------------------------------------

export type ReferenceForm = FormGroup<{ type: FormControl<TypeReference>; reference: FormControl<string> }>;

export function creerReference(r: Partial<SaisieReference> = {}): ReferenceForm {
  return new FormGroup({
    type: new FormControl<TypeReference>(r.type ?? "fabricant", { nonNullable: true }),
    reference: new FormControl(r.reference ?? "", { nonNullable: true }),
  });
}

export const versSaisieReferences = (lignes: ReferenceForm["value"][]): SaisieReference[] =>
  lignes.map((l) => ({ type: l.type ?? "fabricant", reference: (l.reference ?? "").trim() || null }));

// --- Articles liés ----------------------------------------------------------------

export type AssociationForm = FormGroup<{
  articleId: FormControl<number | null>;
  type: FormControl<TypeAssociation>;
  quantite: FormControl<string>;
}>;

export function creerAssociation(a: Partial<SaisieAssociation> = {}): AssociationForm {
  return new FormGroup({
    articleId: new FormControl<number | null>(a.articleId ?? null),
    type: new FormControl<TypeAssociation>(a.type ?? "associe", { nonNullable: true }),
    quantite: new FormControl(a.quantite ? depuisUnites(a.quantite, 3) : "1", { nonNullable: true }),
  });
}

export const versSaisieAssociations = (lignes: AssociationForm["value"][]): SaisieAssociation[] =>
  lignes.map((l) => ({ articleId: l.articleId ?? null, type: l.type ?? "associe", quantite: (l.quantite ?? "").trim() ? versUnites(l.quantite!, 3) : null }));

// --- Éco-contribution -----------------------------------------------------------

export type SourceEco = "bareme" | "montant" | "formule";

export type EcoForm = FormGroup<{
  filiere: FormControl<Filiere | null>;
  source: FormControl<SourceEco>;
  ecoContributionId: FormControl<number | null>;
  /** En euros (4 décimales). */
  montant: FormControl<string>;
  expressionMontant: FormControl<string | null>;
}>;

export function creerEco(e: Partial<EcoArticle> = {}): EcoForm {
  const source: SourceEco = e.expressionMontant ? "formule" : e.montant !== null && e.montant !== undefined ? "montant" : "bareme";
  return new FormGroup({
    filiere: new FormControl<Filiere | null>(e.filiere ?? null),
    source: new FormControl<SourceEco>(source, { nonNullable: true }),
    ecoContributionId: new FormControl<number | null>(e.ecoContributionId ?? null),
    montant: new FormControl(e.montant !== null && e.montant !== undefined ? depuisUnites(e.montant, 4) : "", { nonNullable: true }),
    expressionMontant: new FormControl<string | null>(e.expressionMontant ?? null),
  });
}

/** Seul le champ de la source choisie est envoyé. */
export const versSaisieEco = (lignes: EcoForm["value"][]): SaisieEcoArticle[] =>
  lignes.map((l) => ({
    filiere: l.filiere ?? null,
    ecoContributionId: l.source === "bareme" ? (l.ecoContributionId ?? null) : null,
    montant: l.source === "montant" && (l.montant ?? "").trim() ? versUnites(l.montant!, 4) : null,
    expressionMontant: l.source === "formule" ? (l.expressionMontant ?? "").trim() || null : null,
  }));

/** Lignes du formulaire d'une fiche (modification ou copie « Dupliquer »). */
export function donneesDeLaFiche(d: ArticleDetail, copie: boolean) {
  return {
    proprietes: d.proprietes.map((p) => ({ proprieteId: p.proprieteId, valeur: valeurFormulaire(p, p.valeur, p.valeurId) })),
    // Une copie ne reprend ni les références ni les médias.
    references: copie ? [] : d.references.map((r) => creerReference(r)),
    associations: d.associations.map((a) => creerAssociation(a)),
    eco: d.ecoContributions.map((e) => creerEco(e)),
  };
}
