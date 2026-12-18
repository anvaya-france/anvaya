/**
 * Calcul des montants d'un document, pour l'affichage en direct.
 *
 * Miroir exact de src-tauri/src/commun/calcul.rs (la référence, utilisée à
 * l'enregistrement) : mêmes unités entières, mêmes arrondis, vérifiés sur les
 * mêmes cas (fixtures/calcul/cas.json). Voir docs/calculs.md.
 *
 * Unités : quantités en millièmes, prix en dix-millièmes d'euro,
 * pourcentages en centièmes, montants en centimes.
 */
import { separateurDecimal, versPointDecimal } from "../i18n/nombres";

export const DECIMALES = { quantite: 3, prix: 4, pourcentage: 2, montant: 2 } as const;
const CENT_POUR_CENT = 10_000n;

export type TypeLigne = "article" | "libre" | "titre" | "sous_total" | "texte" | "deduction";

export interface LigneCalcul {
  type: TypeLigne;
  quantite?: number;
  prixUnitaire?: number;
  remise?: number;
  tauxTva?: number;
  /** Identifiant du taux : deux taux de même pourcentage restent séparés. */
  cleTva?: number | null;
  /** Montant HT imposé en centimes (situation, acompte, déduction). */
  montant?: number | null;
  /** TVA imposée en centimes (déduction). */
  tva?: number | null;
  /** Ligne hors remise (éco-contribution) : ni remise de ligne, ni part de la remise globale. */
  horsRemise?: boolean;
}

export type RemiseGlobale =
  | { type: "aucune" }
  | { type: "pourcentage"; valeur: number }
  | { type: "montant"; valeur: number };

export interface OptionsCalcul {
  remiseGlobale?: RemiseGlobale;
  /** Retenue de garantie, en centièmes de pourcent. */
  retenueGarantie?: number;
}

export interface TotalTaux {
  cleTva: number | null;
  tauxTva: number;
  baseHt: number;
  remise: number;
  deductionHt: number;
  deductionTva: number;
  netHt: number;
  tva: number;
}

export interface ResultatCalcul {
  totauxLignes: (number | null)[];
  taux: TotalTaux[];
  totalBrutHt: number;
  remiseGlobale: number;
  totalDeductionsHt: number;
  totalHt: number;
  totalTva: number;
  totalTtc: number;
  retenueGarantie: number;
  netAPayer: number;
  /** HT des lignes hors remise (éco-contribution), compris dans le brut. */
  totalHorsRemiseHt: number;
}

export const aUnMontant = (type: TypeLigne) => type === "article" || type === "libre";

/** Division entière arrondie au plus proche, la moitié s'éloignant de zéro. */
export function diviserArrondi(numerateur: bigint, diviseur: bigint): bigint {
  const demi = diviseur / 2n;
  return numerateur >= 0n ? (numerateur + demi) / diviseur : -((-numerateur + demi) / diviseur);
}

/** Pourcentage (centièmes) d'un montant en centimes, arrondi au centime. */
export function pourcentageDe(montant: number, pourcentage: number): number {
  return Number(diviserArrondi(BigInt(montant) * BigInt(pourcentage), CENT_POUR_CENT));
}

/** Total HT d'une ligne, en centimes. */
export function totalLigne(ligne: LigneCalcul): number {
  if (ligne.montant !== undefined && ligne.montant !== null) return ligne.montant;
  const remise = ligne.horsRemise ? 0 : (ligne.remise ?? 0);
  const produit = BigInt(ligne.quantite ?? 0) * BigInt(ligne.prixUnitaire ?? 0) * (CENT_POUR_CENT - BigInt(remise));
  return Number(diviserArrondi(produit, 1_000_000_000n));
}

/**
 * Éco-contribution reprise par un avoir partiel (docs/calculs.md, règle 14), comme en Rust :
 * elle suit les quantités reprises (unités offertes comprises), en équivalent d'unités pour une
 * ligne reprise en montant, au prorata du montant pour une situation ; plafonnée au reste.
 * Montants en centimes, prix en 1/10 000 €, quantités en millièmes, remises en centièmes de %.
 */
export interface EcoAvoir {
  quantite: number;
  prixUnitaire: number;
  remise: number;
  sourceQuantite: number;
  sourcePrix: number;
  sourceRemise: number;
  sourceTotal: number;
  offertes: number;
  ecoPrix: number;
  ecoTotal: number;
  ecoForfait: boolean;
  ecoRestant: number;
}

export function ecoCreditee(e: EcoAvoir): { quantite: number; prixUnitaire: number } {
  const totalAncre = totalLigne({ type: "libre", quantite: e.quantite, prixUnitaire: e.prixUnitaire, remise: e.remise, tauxTva: 0 });
  let quantite: number;
  let prix: number;
  if (e.ecoForfait) {
    const m = e.sourceTotal !== 0 ? Number(diviserArrondi(BigInt(e.ecoTotal) * BigInt(totalAncre), BigInt(e.sourceTotal))) : 0;
    [quantite, prix] = [1000, m * 100];
  } else {
    const memePrix = e.prixUnitaire === e.sourcePrix && e.remise === e.sourceRemise;
    const unites =
      memePrix || e.sourceTotal === 0
        ? e.quantite
        : Number(diviserArrondi(BigInt(e.sourceQuantite) * BigInt(totalAncre), BigInt(e.sourceTotal)));
    [quantite, prix] = [unites + e.offertes, e.ecoPrix];
  }
  const total = totalLigne({ type: "libre", quantite, prixUnitaire: prix, remise: 0, tauxTva: 0 });
  return total > e.ecoRestant ? { quantite: 1000, prixUnitaire: Math.max(e.ecoRestant, 0) * 100 } : { quantite, prixUnitaire: prix };
}

/** Montant HT d'une situation : avancement cumulé × marché − déjà facturé. */
export function montantSituation(marche: number, avancement: number, dejaFacture: number): number {
  return pourcentageDe(marche, avancement) - dejaFacture;
}

interface Groupe {
  cle: number | null;
  taux: number;
  base: number;
  /** Base sans les lignes hors remise : la remise globale se répartit sur elle. */
  baseRemisable: number;
  deductionHt: number;
  deductionTva: number;
}

/** Ordre du récapitulatif : taux décroissant, puis identifiant (sans identifiant d'abord). */
function comparerGroupes(a: Groupe, b: Groupe): number {
  if (a.taux !== b.taux) return b.taux - a.taux;
  if (a.cle === b.cle) return 0;
  if (a.cle === null) return -1;
  if (b.cle === null) return 1;
  return a.cle - b.cle;
}

/** Ne lève jamais d'erreur : le calcul de référence (Rust) valide à l'enregistrement. */
export function calculer(lignes: LigneCalcul[], options: OptionsCalcul = {}): ResultatCalcul {
  const totauxLignes: (number | null)[] = [];
  const groupes: Groupe[] = [];
  let section = 0;
  let totalHorsRemiseHt = 0;
  const groupe = (ligne: LigneCalcul) => {
    const cle = ligne.cleTva ?? null;
    const taux = ligne.tauxTva ?? 0;
    let g = groupes.find((x) => x.cle === cle && x.taux === taux);
    if (!g) {
      g = { cle, taux, base: 0, baseRemisable: 0, deductionHt: 0, deductionTva: 0 };
      groupes.push(g);
    }
    return g;
  };

  for (const ligne of lignes) {
    if (aUnMontant(ligne.type)) {
      const total = totalLigne(ligne);
      section += total;
      const g = groupe(ligne);
      g.base += total;
      if (ligne.horsRemise) totalHorsRemiseHt += total;
      else g.baseRemisable += total;
      totauxLignes.push(total);
    } else if (ligne.type === "deduction") {
      const g = groupe(ligne);
      g.deductionHt += ligne.montant ?? 0;
      g.deductionTva += ligne.tva ?? 0;
      totauxLignes.push(ligne.montant ?? 0);
    } else if (ligne.type === "sous_total") {
      totauxLignes.push(section);
      section = 0;
    } else {
      if (ligne.type === "titre") section = 0;
      totauxLignes.push(null);
    }
  }

  groupes.sort(comparerGroupes);
  const totalBrutHt = groupes.reduce((s, g) => s + g.base, 0);
  // La remise globale ne porte que sur les lignes remisables (pas l'éco-contribution).
  const remisables = groupes.map((g) => g.baseRemisable);
  const remises = repartirRemise(remisables, remisables.reduce((s, b) => s + b, 0), options.remiseGlobale ?? { type: "aucune" });

  let ttcTravaux = 0;
  const taux: TotalTaux[] = groupes.map((g, i) => {
    const netTravaux = g.base - remises[i];
    const tvaTravaux = pourcentageDe(netTravaux, g.taux);
    ttcTravaux += netTravaux + tvaTravaux;
    return {
      cleTva: g.cle,
      tauxTva: g.taux,
      baseHt: g.base,
      remise: remises[i],
      deductionHt: g.deductionHt,
      deductionTva: g.deductionTva,
      netHt: netTravaux + g.deductionHt,
      tva: tvaTravaux + g.deductionTva,
    };
  });

  const totalHt = taux.reduce((s, t) => s + t.netHt, 0);
  const totalTva = taux.reduce((s, t) => s + t.tva, 0);
  const totalTtc = totalHt + totalTva;
  const retenue = Math.min(Math.max(options.retenueGarantie ?? 0, 0), Number(CENT_POUR_CENT));
  const retenueGarantie = pourcentageDe(ttcTravaux, retenue);
  return {
    totauxLignes,
    taux,
    totalBrutHt,
    remiseGlobale: taux.reduce((s, t) => s + t.remise, 0),
    totalDeductionsHt: taux.reduce((s, t) => s + t.deductionHt, 0),
    totalHt,
    totalTva,
    totalTtc,
    retenueGarantie,
    netAPayer: totalTtc - retenueGarantie,
    totalHorsRemiseHt,
  };
}

function repartirRemise(bases: number[], total: number, remise: RemiseGlobale): number[] {
  if (remise.type === "aucune") return bases.map(() => 0);
  if (remise.type === "pourcentage") return bases.map((base) => pourcentageDe(base, remise.valeur));
  if (remise.valeur <= 0) return bases.map(() => 0);
  return repartirAuProrata(Math.min(remise.valeur, total), bases);
}

/**
 * Répartit `total` (centimes) au prorata de `poids` sans perdre de centime :
 * parts tronquées, puis les centimes restants aux plus forts restes (à égalité, au premier).
 */
export function repartirAuProrata(total: number, poids: number[]): number[] {
  const somme = poids.reduce((s, p) => s + BigInt(p), 0n);
  if (somme <= 0n || total === 0) return poids.map(() => 0);
  const signe = total < 0 ? -1 : 1;
  const absolu = BigInt(Math.abs(total));
  const parts = poids.map((p, i) => {
    const exact = absolu * BigInt(p);
    return { i, part: Number(exact / somme), reste: exact % somme };
  });
  let reste = Number(absolu) - parts.reduce((s, p) => s + p.part, 0);
  const ordre = [...parts].sort((a, b) => (b.reste > a.reste ? 1 : b.reste < a.reste ? -1 : a.i - b.i));
  for (const p of ordre) {
    if (reste <= 0) break;
    parts[p.i].part += 1;
    reste -= 1;
  }
  return parts.map((p) => p.part * signe);
}

/** HT dont le TTC (HT + TVA arrondie) vaut `ttc`, au centime près si aucun ne tombe juste. */
export function htPourTtc(ttc: number, taux: number): number {
  const approche = Number(diviserArrondi(BigInt(ttc) * CENT_POUR_CENT, CENT_POUR_CENT + BigInt(taux)));
  return [approche, approche - 1, approche + 1].find((ht) => ht + pourcentageDe(ht, taux) === ttc) ?? approche;
}

/** Acompte d'un montant TTC fixe : réparti au prorata du TTC de chaque taux, puis HT retrouvé (règle 11). */
export function htsAcompte(montantTtc: number, taux: { ttc: number; taux: number }[]): number[] {
  const ttcs = repartirAuProrata(montantTtc, taux.map((t) => t.ttc));
  return ttcs.map((ttc, i) => htPourTtc(ttc, taux[i].taux));
}

/**
 * Convertit un nombre saisi (« 12,5 », « 1 234.56 », « -3 » ; « 1,234.5 » en anglais) en unités entières.
 * `null` si ce n'est pas un nombre ou s'il a trop de décimales.
 */
export function versUnites(texte: string | null | undefined, decimales: number): number | null {
  const propre = versPointDecimal((texte ?? "").replace(/\s/g, ""));
  const m = /^(-?)(\d*)(?:\.(\d*))?$/.exec(propre);
  if (!m || (m[2] === "" && !m[3]) || (m[3] ?? "").length > decimales) return null;
  const valeur = Number(m[2] || "0") * 10 ** decimales + Number((m[3] ?? "").padEnd(decimales, "0") || "0");
  return m[1] ? -valeur : valeur;
}

/** Unités entières → texte décimal dans la langue de l'interface, sans zéros inutiles (`12500`, 3 → « 12,5 » ; « 12.5 » en anglais). */
export function depuisUnites(valeur: number, decimales: number): string {
  const signe = valeur < 0 ? "-" : "";
  const absolu = Math.abs(valeur);
  const entiere = Math.floor(absolu / 10 ** decimales);
  const fraction = String(absolu % 10 ** decimales).padStart(decimales, "0").replace(/0+$/, "");
  return `${signe}${entiere}${fraction ? separateurDecimal() + fraction : ""}`;
}

/** Centimes → euros (nombre), pour les pipes d'affichage. */
export const euros = (centimes: number) => centimes / 100;
