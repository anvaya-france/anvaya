import { FormControl, FormGroup, ValidatorFn } from "@angular/forms";

import {
  DECIMALES,
  LigneCalcul,
  TypeLigne,
  aUnMontant,
  depuisUnites,
  diviserArrondi,
  ecoCreditee,
  pourcentageDe,
  totalLigne,
  versUnites,
} from "../../core/calcul/calcul";
import { ConfigurationLigne } from "../../core/configurateur/configurateur.model";
import { selonNombre } from "../../core/i18n/pluriel";

/**
 * Sous-ligne (étape C4b) : éco-contribution, unités offertes, article obligatoire ; article
 * ajouté par la configuration de la ligne (pose…, étape C7a).
 */
export type RattachementLigne = "eco_contribution" | "quantite_offerte" | "obligatoire" | "ajout_configuration";

/** Sous-ligne qui suit la quantité de sa ligne au prorata : article obligatoire, ou ajouté par la configuration. */
export const suitSaLigne = (r: RattachementLigne | null | undefined): boolean => r === "obligatoire" || r === "ajout_configuration";

/** Taux de TVA d'une ligne : identifiant du taux (vide hors TVA) et pourcentage en centièmes. */
export interface TvaLigne {
  id: number | null;
  taux: number;
}

/** Taux proposé dans la grille. */
export interface OptionTva extends TvaLigne {
  libelle: string;
}

/** Même taux : même identifiant (ou, sans identifiant, même pourcentage). */
export const memeTva = (a: TvaLigne | null, b: TvaLigne | null) =>
  !!a && !!b && a.id === b.id && (a.id !== null || a.taux === b.taux);

/** Données d'une ligne qui ne se saisissent pas dans la grille. */
export interface MetaLigne {
  /** Ligne enregistrée ; vide pour une nouvelle ligne. */
  id: number | null;
  articleId: number | null;
  /** Nature de l'article (catégorie de l'opération sur les factures). */
  nature: string | null;
  /** Coût unitaire en 1/10 000 € (marge). */
  coutUnitaire: number | null;
  /** Montant HT imposé en centimes (situation, acompte, déduction). */
  montant: number | null;
  /** TVA imposée en centimes (déduction). */
  tva: number | null;
  /** Clé stable de la ligne dans le formulaire (ses sous-lignes la désignent). */
  cle: string;
  /** Sous-ligne : son rôle et la clé de sa ligne. */
  rattachement: RattachementLigne | null;
  parent: string | null;
  /** Article obligatoire qui suit sa ligne : quantités de référence (lui, sa ligne) et dernière
   *  quantité vue de sa ligne ; il ne change que quand sa ligne change, au prorata. */
  lien: LienLigne | null;
  /** Produit configuré (étape C7a) : copie de la configuration (relue, rouverte, jamais recalculée). */
  configuration: ConfigurationLigne | null;
}

/** Quantités de référence d'un article obligatoire et de sa ligne (millièmes). */
export interface LienLigne {
  quantite: number;
  parent: number;
  vu: number;
}

/** Suivi d'une ligne d'avoir (ligne facturée) : de quoi recalculer l'éco-contribution reprise. */
export interface SuiviAvoir {
  reference: number;
  quantiteReference: number;
  montantMax: number;
  prixReference?: number;
  remiseReference?: number;
  forfait?: boolean;
}

export const META_VIDE: MetaLigne = {
  id: null,
  articleId: null,
  nature: null,
  coutUnitaire: null,
  montant: null,
  tva: null,
  cle: "",
  rattachement: null,
  parent: null,
  lien: null,
  configuration: null,
};

let compteurCles = 0;
/** Nouvelle clé de ligne (« n12 ») ; une ligne enregistrée a la clé « id:42 ». */
export const nouvelleCle = () => `n${++compteurCles}`;

/** Une ligne de document dans un formulaire. Les nombres restent du texte saisi (« 12,5 »). */
export type GroupeLigne = FormGroup<{
  type: FormControl<TypeLigne>;
  code: FormControl<string>;
  designation: FormControl<string>;
  description: FormControl<string>;
  quantite: FormControl<string>;
  unite: FormControl<string>;
  prixUnitaire: FormControl<string>;
  remise: FormControl<string>;
  tva: FormControl<TvaLigne>;
  /** Situation : avancement cumulé saisi (en %, texte) ; vide hors situation. */
  avancement: FormControl<string>;
  meta: FormControl<MetaLigne>;
}>;

export type ValeursLigne = ReturnType<GroupeLigne["getRawValue"]>;

/** Nombre décimal avec au plus `decimales` chiffres après la virgule, éventuellement borné. */
export function nombreValidator(decimales: number, min?: number, max?: number): ValidatorFn {
  return (c) => {
    const texte = String(c.value ?? "").trim();
    if (!texte) return null;
    const unites = versUnites(texte, decimales);
    if (unites === null) {
      return {
        nombre: selonNombre(decimales, {
          one: $localize`Nombre invalide (${decimales}:decimales: décimale au plus).`,
          other: $localize`Nombre invalide (${decimales}:decimales: décimales au plus).`,
        }),
      };
    }
    const valeur = unites / 10 ** decimales;
    if ((min !== undefined && valeur < min) || (max !== undefined && valeur > max)) {
      return { nombre: $localize`Valeur attendue entre ${min}:minimum: et ${max}:maximum:.` };
    }
    return null;
  };
}

export type ValeursInitiales = Partial<Omit<ValeursLigne, "type" | "meta">> & { meta?: Partial<MetaLigne> };

export function creerLigne(type: TypeLigne, tvaParDefaut: TvaLigne = { id: null, taux: 2000 }, valeurs: ValeursInitiales = {}): GroupeLigne {
  const texte = (v: string | undefined, validateurs: ValidatorFn[] = []) =>
    new FormControl(v ?? "", { nonNullable: true, validators: validateurs });
  return new FormGroup({
    type: new FormControl<TypeLigne>(type, { nonNullable: true }),
    code: texte(valeurs.code),
    designation: texte(valeurs.designation),
    description: texte(valeurs.description),
    quantite: texte(valeurs.quantite ?? (aUnMontant(type) ? "1" : ""), [nombreValidator(DECIMALES.quantite)]),
    unite: texte(valeurs.unite),
    prixUnitaire: texte(valeurs.prixUnitaire, [nombreValidator(DECIMALES.prix)]),
    remise: texte(valeurs.remise, [nombreValidator(DECIMALES.pourcentage, 0, 100)]),
    tva: new FormControl<TvaLigne>(valeurs.tva ?? tvaParDefaut, { nonNullable: true }),
    avancement: texte(valeurs.avancement, [nombreValidator(DECIMALES.pourcentage, 0, 100)]),
    meta: new FormControl<MetaLigne>({ ...META_VIDE, ...valeurs.meta, cle: valeurs.meta?.cle || nouvelleCle() }, { nonNullable: true }),
  });
}

/** Valeurs saisies → lignes en unités entières pour le calcul (saisie invalide = 0). */
export function versLignesCalcul(valeurs: ValeursLigne[]): LigneCalcul[] {
  return valeurs.map((v) => ({
    type: v.type,
    quantite: versUnites(v.quantite, DECIMALES.quantite) ?? 0,
    prixUnitaire: versUnites(v.prixUnitaire, DECIMALES.prix) ?? 0,
    remise: versUnites(v.remise || "0", DECIMALES.pourcentage) ?? 0,
    tauxTva: v.tva.taux,
    cleTva: v.tva.id,
    montant: v.meta.montant,
    tva: v.meta.tva,
    // L'éco-contribution n'est jamais remisée (ni remise de ligne, ni remise globale).
    horsRemise: v.meta.rattachement === "eco_contribution",
  }));
}

// --- Groupes : une ligne et ses sous-lignes (étape C4b) ------------------------------

/** La ligne `i` descend-elle de la ligne de clé `cle` (sous-ligne, ou sous-ligne d'une sous-ligne) ? */
function descendDe(valeurs: { meta: MetaLigne }[], i: number, cle: string): boolean {
  let parent = valeurs[i].meta.parent;
  for (let n = 0; parent && n < 3; n++) {
    if (parent === cle) return true;
    parent = valeurs.find((v) => v.meta.cle === parent)?.meta.parent ?? null;
  }
  return false;
}

/** Fin (exclue) du groupe de la ligne `i` : la ligne et toutes ses sous-lignes. */
export function finDeGroupe(valeurs: { meta: MetaLigne }[], i: number): number {
  let fin = i + 1;
  while (fin < valeurs.length && descendDe(valeurs, fin, valeurs[i].meta.cle)) fin++;
  return fin;
}

/** Début du groupe de premier niveau qui contient la ligne `i`. */
export function debutDeGroupe(valeurs: { meta: MetaLigne }[], i: number): number {
  let debut = i;
  while (debut > 0 && valeurs[debut].meta.parent) debut--;
  return debut;
}

/**
 * Déplacement d'un groupe (ligne de premier niveau et ses sous-lignes) de `de` vers `vers` :
 * nouvel ordre des positions. `vers` est ramené au bord d'un groupe : une ligne ne s'insère
 * jamais entre une ligne et ses sous-lignes.
 */
export function nouvelOrdre(valeurs: { meta: MetaLigne }[], de: number, vers: number): number[] {
  const debut = debutDeGroupe(valeurs, de);
  const fin = finDeGroupe(valeurs, debut);
  const groupe = Array.from({ length: fin - debut }, (_, k) => debut + k);
  const reste = valeurs.map((_, k) => k).filter((k) => k < debut || k >= fin);
  // Position cible dans le reste, au début d'un groupe.
  let cible = vers > de ? vers - groupe.length + 1 : vers;
  cible = Math.max(0, Math.min(cible, reste.length));
  while (cible > 0 && cible < reste.length && valeurs[reste[cible]].meta.parent) cible++;
  return [...reste.slice(0, cible), ...groupe, ...reste.slice(cible)];
}

/** « dont 1 offert », « dont 2 offerts », « dont 0,5 offert » (comme le serveur). */
export function designationOfferte(quantite: number): string {
  return `dont ${depuisUnites(quantite, DECIMALES.quantite)} offert${quantite > 1000 ? "s" : ""}`;
}

const unites = (texte: string, decimales: number) => versUnites(texte || "0", decimales) ?? 0;

/**
 * Sous-lignes alignées sur leur ligne (comme le serveur) : l'éco-contribution prend la quantité
 * de la ligne et de ses unités offertes, sa TVA et son avancement (sur un avoir, ce que l'avoir
 * reprend : `avoir`, suivi des lignes d'avoir par identifiant) ; les unités offertes nomment leur
 * quantité ; un article obligatoire qui suit sa ligne (`lien`) change quand elle change, au
 * prorata des quantités de référence. Renvoie les changements à appliquer, par position.
 */
export function synchroniserSousLignes(
  valeurs: ValeursLigne[],
  options: { avoir?: ReadonlyMap<number, SuiviAvoir> } = {},
): Map<number, Partial<ValeursLigne>> {
  const changements = new Map<number, Partial<ValeursLigne>>();
  const parCle = new Map(valeurs.map((v, i) => [v.meta.cle, i]));
  valeurs.forEach((v, i) => {
    if (!v.meta.rattachement || !v.meta.parent) return;
    const p = parCle.get(v.meta.parent);
    if (p === undefined) return;
    const parent = valeurs[p];
    const q = unites(parent.quantite, DECIMALES.quantite);
    const voulu: Partial<ValeursLigne> = {};
    if (v.meta.rattachement === "eco_contribution") {
      const offertes = valeurs
        .filter((x) => x.meta.parent === v.meta.parent && x.meta.rattachement === "quantite_offerte")
        .reduce((s, x) => s + unites(x.quantite, DECIMALES.quantite), 0);
      const sE = v.meta.id === null ? undefined : options.avoir?.get(v.meta.id);
      const sA = parent.meta.id === null ? undefined : options.avoir?.get(parent.meta.id);
      if (sE && sA) {
        const r = ecoCreditee({
          quantite: q,
          prixUnitaire: unites(parent.prixUnitaire, DECIMALES.prix),
          remise: unites(parent.remise, DECIMALES.pourcentage),
          sourceQuantite: sA.quantiteReference,
          sourcePrix: sA.prixReference ?? 0,
          sourceRemise: sA.remiseReference ?? 0,
          sourceTotal: sA.reference,
          offertes,
          ecoPrix: sE.prixReference ?? 0,
          ecoTotal: sE.reference,
          ecoForfait: !!sE.forfait,
          ecoRestant: sE.montantMax,
        });
        voulu.quantite = depuisUnites(r.quantite, DECIMALES.quantite);
        const prix = depuisUnites(r.prixUnitaire, DECIMALES.prix);
        if (prix !== v.prixUnitaire) voulu.prixUnitaire = prix;
      } else {
        voulu.quantite = depuisUnites(q + offertes, DECIMALES.quantite);
      }
      if (v.tva.id !== parent.tva.id || v.tva.taux !== parent.tva.taux) voulu.tva = parent.tva;
      if (v.avancement !== parent.avancement) voulu.avancement = parent.avancement;
      if (v.remise) voulu.remise = "";
    } else if (v.meta.rattachement === "quantite_offerte") {
      const designation = designationOfferte(unites(v.quantite, DECIMALES.quantite));
      if (designation !== v.designation) voulu.designation = designation;
    } else if (suitSaLigne(v.meta.rattachement) && v.meta.lien && q !== v.meta.lien.vu) {
      const { quantite, parent: reference } = v.meta.lien;
      const nouvelle = q === reference || reference <= 0 ? quantite : Math.round((q * quantite) / reference);
      voulu.quantite = depuisUnites(nouvelle, DECIMALES.quantite);
      voulu.meta = { ...v.meta, lien: { ...v.meta.lien, vu: q } };
    }
    if (voulu.quantite === v.quantite) delete voulu.quantite;
    if (Object.keys(voulu).length) changements.set(i, voulu);
  });
  return changements;
}

/** « dont éco-contribution » : HT des lignes d'éco-contribution, TTC avec la TVA de chaque taux. */
export function totauxEco(valeurs: ValeursLigne[], totaux: readonly (number | null)[]): { ecoContributionHt: number; ecoContributionTtc: number } {
  const parTaux = new Map<number, number>();
  valeurs.forEach((v, i) => {
    if (v.meta.rattachement === "eco_contribution") parTaux.set(v.tva.taux, (parTaux.get(v.tva.taux) ?? 0) + (totaux[i] ?? 0));
  });
  const ht = [...parTaux.values()].reduce((s, x) => s + x, 0);
  const tva = [...parTaux.entries()].reduce((s, [taux, x]) => s + pourcentageDe(x, taux), 0);
  return { ecoContributionHt: ht, ecoContributionTtc: ht + tva };
}

/** La ligne `i` ou l'une de ses sous-lignes est-elle protégée (déjà livrée, en préparation…) ? */
export function groupeProtege<T extends { meta: MetaLigne }>(valeurs: T[], i: number, protegee: (v: T) => boolean): boolean {
  const fin = finDeGroupe(valeurs, i);
  for (let k = i; k < fin; k++) if (protegee(valeurs[k])) return true;
  return false;
}

/** Coût total des lignes chiffrées qui ont un coût, en centimes. Une ligne au montant imposé
 *  (situation) au prorata de ce montant sur le total de la ligne, comme en Rust (`cout_ligne`). */
export function coutTotal(valeurs: ValeursLigne[]): number {
  const lignes = versLignesCalcul(valeurs);
  return valeurs.reduce((total, v, i) => {
    if (!aUnMontant(v.type) || v.meta.coutUnitaire === null) return total;
    const quantite = versUnites(v.quantite, DECIMALES.quantite) ?? 0;
    // millièmes × 1/10 000 € → centimes : ÷ 100 000, arrondi comme en Rust.
    const plein = diviserArrondi(BigInt(quantite) * BigInt(v.meta.coutUnitaire), 100_000n);
    const montant = lignes[i].montant;
    if (montant === null || montant === undefined) return total + Number(plein);
    const base = totalLigne({ ...lignes[i], montant: null });
    return base <= 0 ? total : total + Number(diviserArrondi(plein * BigInt(montant), BigInt(base)));
  }, 0);
}
