import { AbstractControl, FormArray, FormControl, FormGroup, ValidationErrors } from "@angular/forms";

import { depuisUnites, versUnites } from "../calcul/calcul";
import {
  BaremeDetail,
  ConditionGrille,
  FamilleArticle,
  LigneGrille,
  ModePrix,
  OperateurCondition,
  Palier,
  SaisieBareme,
  SorteBareme,
  TypeBareme,
} from "./catalogue.model";

/**
 * Barèmes dans le formulaire article (règles : docs/prix.md) et réglages hérités des
 * familles, miroir de src-tauri/src/catalogue/heritage.rs pour l'affichage en direct.
 */

export type CalculBareme = "prix" | "remise" | "paliers" | "grille";

export type ConditionForm = FormGroup<{
  operande: FormControl<string>;
  operateur: FormControl<OperateurCondition>;
  /** « dans » : valeurs séparées par « ; ». */
  valeur: FormControl<string>;
  valeurMax: FormControl<string>;
}>;

export type LigneGrilleForm = FormGroup<{
  resultat: FormControl<"prix" | "remise" | "formule">;
  /** Prix (€) ou remise (%) ; pour une formule, le prix lu en `prix_base` (facultatif). */
  valeur: FormControl<string>;
  formule: FormControl<string | null>;
  priorite: FormControl<string>;
  conditions: FormArray<ConditionForm>;
}>;

export type PalierForm = FormGroup<{
  quantiteMin: FormControl<string>;
  type: FormControl<"prix" | "remise">;
  valeur: FormControl<string>;
}>;

export type BaremeForm = FormGroup<{
  id: FormControl<number | null>;
  nom: FormControl<string>;
  sorte: FormControl<SorteBareme>;
  type: FormControl<TypeBareme>;
  calcul: FormControl<CalculBareme>;
  valeur: FormControl<string>;
  /** Quantité pour laquelle le prix est donné (vide : 1). */
  prixPour: FormControl<string>;
  prixMin: FormControl<string>;
  debut: FormControl<string>;
  fin: FormControl<string>;
  priorite: FormControl<string>;
  paliers: FormArray<PalierForm>;
  lignes: FormArray<LigneGrilleForm>;
  partage: FormControl<boolean>;
}>;

const texte = (s: string) => s.trim() || null;
const unites = (s: string, d: number) => (s.trim() ? versUnites(s, d) : null);
const lire = (v: number | null | undefined, d: number) => (v === null || v === undefined ? "" : depuisUnites(v, d));

/** Nombre saisi (vide permis) : une saisie illisible bloque l'enregistrement au lieu d'être
 *  ignorée en silence (audit : « 1OO » dans « Prix pour » devenait 1). */
const nombre =
  (decimales: number, positif = false) =>
  (c: AbstractControl<string>): ValidationErrors | null => {
    const t = String(c.value ?? "").trim();
    if (!t) return null;
    const v = versUnites(t, decimales);
    if (v === null) return { nombre: $localize`Nombre invalide (${decimales}:decimales: décimales au plus).` };
    return positif && v <= 0 ? { nombre: $localize`Doit être supérieur à 0.` } : null;
  };
const entier = (c: AbstractControl<string>): ValidationErrors | null =>
  !String(c.value ?? "").trim() || /^-?\d{1,9}$/.test(String(c.value).trim()) ? null : { nombre: $localize`Nombre entier attendu.` };

/** Valeur d'un prix (4 décimales) ou d'une remise (2 décimales, comme elle s'enregistre). */
const prixOuRemise =
  (champ: string) =>
  (c: AbstractControl<string>): ValidationErrors | null =>
    nombre(c.parent?.get(champ)?.value === "remise" ? 2 : 4)(c);

export function creerPalier(p: Partial<Palier> = {}): PalierForm {
  const remise = p.remise !== null && p.remise !== undefined;
  const form = new FormGroup({
    quantiteMin: new FormControl(lire(p.quantiteMin, 3), { nonNullable: true, validators: nombre(3) }),
    type: new FormControl<"prix" | "remise">(remise ? "remise" : "prix", { nonNullable: true }),
    valeur: new FormControl(remise ? lire(p.remise, 2) : lire(p.prix, 4), { nonNullable: true, validators: prixOuRemise("type") }),
  });
  form.controls.valeur.updateValueAndValidity();
  form.controls.type.valueChanges.subscribe(() => form.controls.valeur.updateValueAndValidity());
  return form;
}

/** « dans » : tableau JSON en base, « a; b » à l'écran. */
export const listeVersTexte = (json: string) => {
  try {
    const liste = JSON.parse(json) as unknown[];
    return Array.isArray(liste) ? liste.map(String).join("; ") : json;
  } catch {
    return json;
  }
};
export const texteVersListe = (texte: string) =>
  JSON.stringify(
    texte
      .split(";")
      .map((v) => v.trim())
      .filter((v) => v),
  );

export function creerCondition(c: Partial<ConditionGrille> = {}): ConditionForm {
  const operateur = c.operateur ?? "egal";
  return new FormGroup({
    operande: new FormControl(c.operande ?? "", { nonNullable: true }),
    operateur: new FormControl<OperateurCondition>(operateur, { nonNullable: true }),
    valeur: new FormControl(operateur === "dans" && c.valeur ? listeVersTexte(c.valeur) : (c.valeur ?? ""), { nonNullable: true }),
    valeurMax: new FormControl(c.valeurMax ?? "", { nonNullable: true }),
  });
}

export function creerLigneGrille(l: Partial<LigneGrille> = {}): LigneGrilleForm {
  const resultat = l.formule ? "formule" : l.remise !== null && l.remise !== undefined ? "remise" : "prix";
  const form = new FormGroup({
    resultat: new FormControl<"prix" | "remise" | "formule">(resultat, { nonNullable: true }),
    valeur: new FormControl(resultat === "remise" ? lire(l.remise, 2) : lire(l.prix, 4), { nonNullable: true, validators: prixOuRemise("resultat") }),
    formule: new FormControl<string | null>(l.formule ?? null),
    priorite: new FormControl(l.priorite ? String(l.priorite) : "", { nonNullable: true, validators: entier }),
    conditions: new FormArray<ConditionForm>((l.conditions ?? []).map((c) => creerCondition(c))),
  });
  form.controls.valeur.updateValueAndValidity();
  form.controls.resultat.valueChanges.subscribe(() => form.controls.valeur.updateValueAndValidity());
  return form;
}

export function creerBareme(sorte: SorteBareme, b: Partial<BaremeDetail> = {}): BaremeForm {
  const form = formBareme(sorte, b);
  // Ce qui n'est pas affiché pour ce calcul (valeur, paliers, grille) ne bloque pas
  // l'enregistrement : la valeur n'est plus contrôlée, paliers et grille sont désactivés
  // (relecture du cinquième audit). `getRawValue()` les garde.
  const selonCalcul = () => {
    const c = form.controls.calcul.value;
    form.controls.valeur.updateValueAndValidity({ emitEvent: false });
    for (const [tableau, montre] of [
      [form.controls.paliers, c === "paliers"],
      [form.controls.lignes, c === "grille"],
    ] as const) {
      if (montre) tableau.enable({ emitEvent: false });
      else tableau.disable({ emitEvent: false });
    }
    form.updateValueAndValidity({ emitEvent: false });
  };
  selonCalcul();
  form.controls.calcul.valueChanges.subscribe(selonCalcul);
  return form;
}

function formBareme(sorte: SorteBareme, b: Partial<BaremeDetail>): BaremeForm {
  const calcul: CalculBareme = b.lignes?.length
    ? "grille"
    : b.paliers?.length
      ? "paliers"
      : b.remise !== null && b.remise !== undefined
        ? "remise"
        : "prix";
  return new FormGroup({
    id: new FormControl<number | null>(b.id ?? null),
    nom: new FormControl(b.nom ?? "", { nonNullable: true }),
    sorte: new FormControl<SorteBareme>(sorte, { nonNullable: true }),
    type: new FormControl<TypeBareme>(b.type ?? "public", { nonNullable: true }),
    calcul: new FormControl<CalculBareme>(calcul, { nonNullable: true }),
    // Contrôlée seulement quand elle est affichée (prix ou remise) : cachée, elle ne bloque rien.
    valeur: new FormControl(calcul === "remise" ? lire(b.remise, 2) : lire(b.prix, 4), {
      nonNullable: true,
      validators: (c: AbstractControl<string>) => {
        const calcul = c.parent?.get("calcul")?.value;
        return calcul === "prix" ? nombre(4)(c) : calcul === "remise" ? nombre(2)(c) : null;
      },
    }),
    prixPour: new FormControl(b.prixPour && b.prixPour !== 1000 ? depuisUnites(b.prixPour, 3) : "", {
      nonNullable: true,
      validators: nombre(3, true),
    }),
    prixMin: new FormControl(lire(b.prixMin, 4), { nonNullable: true, validators: nombre(4) }),
    debut: new FormControl(b.debut ?? "", { nonNullable: true }),
    fin: new FormControl(b.fin ?? "", { nonNullable: true }),
    priorite: new FormControl(b.priorite ? String(b.priorite) : "", { nonNullable: true, validators: entier }),
    paliers: new FormArray<PalierForm>((b.paliers ?? []).map((p) => creerPalier(p))),
    lignes: new FormArray<LigneGrilleForm>((b.lignes ?? []).map((l) => creerLigneGrille(l))),
    partage: new FormControl(!!b.partage, { nonNullable: true }),
  });
}

/** Barème saisi → ce qu'attend Rust (nombres en unités de stockage). */
export function versSaisieBareme(v: ReturnType<BaremeForm["getRawValue"]>): SaisieBareme {
  const paliers = v.calcul === "paliers";
  const grille = v.calcul === "grille";
  return {
    id: v.id,
    nom: texte(v.nom),
    sorte: v.sorte,
    type: v.type,
    prix: v.calcul === "prix" ? unites(v.valeur, 4) : null,
    remise: v.calcul === "remise" ? unites(v.valeur, 2) : null,
    prixPour: unites(v.prixPour, 3),
    prixMin: unites(v.prixMin, 4),
    debut: texte(v.debut),
    fin: texte(v.fin),
    priorite: Number.parseInt(v.priorite, 10) || 0,
    paliers: paliers
      ? v.paliers.map((p) => ({
          quantiteMin: unites(p.quantiteMin, 3) ?? 0,
          prix: p.type === "prix" ? unites(p.valeur, 4) : null,
          remise: p.type === "remise" ? unites(p.valeur, 2) : null,
        }))
      : [],
    lignes: grille
      ? v.lignes.map((l) => ({
          prix: l.resultat === "remise" ? null : unites(l.valeur, 4),
          remise: l.resultat === "remise" ? unites(l.valeur, 2) : null,
          formule: l.resultat === "formule" ? texte(l.formule ?? "") : null,
          priorite: Number.parseInt(l.priorite, 10) || 0,
          conditions: l.conditions.map((c) => ({
            // Le champ « formule » met null quand il est vidé.
            operande: String(c.operande ?? "").trim(),
            operateur: c.operateur,
            valeur: c.operateur === "dans" ? texteVersListe(c.valeur) : c.valeur.trim(),
            valeurMax: c.operateur === "entre" ? texte(c.valeurMax) : null,
          })),
        }))
      : [],
  };
}

/** Réglages trouvés en remontant les familles (la plus proche l'emporte). */
export interface ReglagesFamille {
  mode: ModePrix | null;
  coefficient: number | null;
  tauxTvaId: number | null;
}

export function reglagesFamille(familles: readonly FamilleArticle[], familleId: number | null): ReglagesFamille {
  const r: ReglagesFamille = { mode: null, coefficient: null, tauxTvaId: null };
  const vues = new Set<number>();
  let courante = familles.find((f) => f.id === familleId);
  while (courante && courante.id !== null && !vues.has(courante.id)) {
    vues.add(courante.id);
    r.mode ??= courante.modePrix;
    r.coefficient ??= courante.coefficient;
    r.tauxTvaId ??= courante.tauxTvaId;
    courante = familles.find((f) => f.id === courante!.parentId);
  }
  return r;
}

/** Mode et coefficient effectifs : ceux de l'article, sinon ceux de la famille. */
export function modeEffectif(
  famille: ReglagesFamille,
  mode: ModePrix | null,
  coefficient: number | null,
): { mode: ModePrix; coefficient: number | null } {
  const effectif = mode ?? famille.mode ?? "fixe";
  return { mode: effectif, coefficient: effectif === "coefficient" ? (coefficient ?? famille.coefficient) : null };
}
