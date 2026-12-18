import type { Evaluation, Marge, ModePrix } from "./catalogue.model";
import { localeCourante } from "../i18n/langue";

/**
 * Miroir TypeScript de src-tauri/src/catalogue/calcul.rs (règles : docs/catalogue.md),
 * pour afficher les totaux d'une composition pendant la saisie. Les cas de
 * fixtures/catalogue/cas.json vérifient les deux implémentations.
 *
 * Unités : prix en 1/10 000 €, quantités et coefficients en millièmes, pourcentages en centièmes.
 */

const CENT_POUR_CENT = 10_000n;
const COEFFICIENT_UN = 1_000n;

export interface LigneComposition {
  cout: number;
  prix: number;
  quantite: number;
  perte?: number;
  /** Prix du composant inconnu (« Prix sur demande ») : `prix` vaut 0. */
  surDemande?: boolean;
}

export interface EntreeEvaluation {
  prixAchat: number | null;
  mode: ModePrix;
  coefficient: number | null;
  prixVente: number | null;
  composants: LigneComposition[];
}

/** Division arrondie au plus proche, moitié en s'éloignant de zéro. */
export function diviserArrondi(numerateur: bigint, diviseur: bigint): bigint {
  const demi = diviseur / 2n;
  return numerateur >= 0n ? (numerateur + demi) / diviseur : -((-numerateur + demi) / diviseur);
}

export function montantLigne(prix: number, quantite: number, perte = 0): number {
  return Number(
    diviserArrondi(BigInt(prix) * BigInt(quantite) * (CENT_POUR_CENT + BigInt(perte)), COEFFICIENT_UN * CENT_POUR_CENT),
  );
}

export function prixCoefficient(cout: number, coefficient: number): number {
  return Number(diviserArrondi(BigInt(cout) * BigInt(coefficient), COEFFICIENT_UN));
}

export function prixNet(prix: number, remise: number): number {
  return Number(diviserArrondi(BigInt(prix) * (CENT_POUR_CENT - BigInt(remise)), CENT_POUR_CENT));
}

export function marge(cout: number, prix: number): Marge {
  const montant = prix - cout;
  const taux = (base: number) => (base > 0 ? Number(diviserArrondi(BigInt(montant) * CENT_POUR_CENT, BigInt(base))) : null);
  return { montant, tauxMarge: taux(cout), tauxMarque: taux(prix) };
}

export function evaluer(e: EntreeEvaluation): Evaluation {
  const coutsLignes = e.composants.map((l) => montantLigne(l.cout, l.quantite, l.perte ?? 0));
  const prixLignes = e.composants.map((l) => montantLigne(l.prix, l.quantite, l.perte ?? 0));
  const prixComposants = prixLignes.reduce((s, v) => s + v, 0);
  const cout = e.prixAchat ?? coutsLignes.reduce((s, v) => s + v, 0);
  // « Prix sur demande » : prix fixe absent, ou un composant sans prix (somme des composants).
  const surDemande =
    e.mode === "fixe" ? e.prixVente === null : e.mode === "composants" ? e.composants.some((l) => !!l.surDemande) : false;
  const prixVente = surDemande
    ? 0
    : e.mode === "fixe"
      ? (e.prixVente ?? 0)
      : e.mode === "coefficient"
        ? prixCoefficient(cout, e.coefficient ?? 1000)
        : prixComposants;
  const resultat: Evaluation = {
    coutsLignes,
    prixLignes,
    cout,
    prixComposants,
    prixVente,
    marge: surDemande ? { montant: 0, tauxMarge: null, tauxMarque: null } : marge(cout, prixVente),
  };
  if (surDemande) resultat.surDemande = true;
  return resultat;
}

/** Prix en 1/10 000 € → nombre d'euros (pour l'affichage avec `currency`). */
export const enEuros = (prix: number) => prix / 10_000;

/** Pourcentage en centièmes → « 42,01 % ». */
export function pourcent(centiemes: number | null): string {
  if (centiemes === null) return "-";
  return `${(centiemes / 100).toLocaleString(localeCourante(), { maximumFractionDigits: 2 })} %`;
}

/** Coefficient en millièmes → « 1,35 ». */
export const coefficientLisible = (c: number | null) =>
  c === null ? "-" : (c / 1000).toLocaleString(localeCourante(), { minimumFractionDigits: 2, maximumFractionDigits: 3 });
