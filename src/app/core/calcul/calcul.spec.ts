import cas from "../../../../fixtures/calcul/cas.json";
import acomptes from "../../../../fixtures/calcul/acomptes.json";
import situations from "../../../../fixtures/calcul/situations.json";
import ecoAvoirs from "../../../../fixtures/calcul/eco-avoirs.json";
import {
  DECIMALES,
  LigneCalcul,
  RemiseGlobale,
  TypeLigne,
  calculer,
  depuisUnites,
  ecoCreditee,
  htsAcompte,
  montantSituation,
  pourcentageDe,
  repartirAuProrata,
  versUnites,
} from "./calcul";

/** Mêmes cas que les tests Rust `commun::calcul::tests::{cas_partages, situations_partagees}`. */
const nombre = (texte: string | undefined, decimales: number) => versUnites(texte ?? "0", decimales)!;
const centimes = (texte: string | null | undefined) => (texte === null || texte === undefined ? null : nombre(texte, 2));

type Brut = Record<string, string | number | null | undefined>;
const chaine = (v: Brut[string]) => (typeof v === "string" ? v : undefined);

describe("calcul des documents", () => {
  for (const c of cas) {
    it(c.description, () => {
      const entree = c.entree as { lignes: Brut[]; remiseGlobale: { type: string; valeur?: string }; retenueGarantie?: string };
      const lignes: LigneCalcul[] = entree.lignes.map((l) => ({
        type: l["type"] as TypeLigne,
        quantite: nombre(chaine(l["quantite"]), DECIMALES.quantite),
        prixUnitaire: nombre(chaine(l["prixUnitaire"]), DECIMALES.prix),
        remise: nombre(chaine(l["remise"]), DECIMALES.pourcentage),
        tauxTva: nombre(chaine(l["tauxTva"]), DECIMALES.pourcentage),
        cleTva: typeof l["cleTva"] === "number" ? l["cleTva"] : null,
        montant: centimes(chaine(l["montant"])),
        tva: centimes(chaine(l["tva"])),
        horsRemise: (l as Record<string, unknown>)["horsRemise"] === true,
      }));
      const r = entree.remiseGlobale;
      const remiseGlobale: RemiseGlobale =
        r.type === "aucune" ? { type: "aucune" } : { type: r.type as "pourcentage" | "montant", valeur: nombre(r.valeur, 2) };

      const resultat = calculer(lignes, { remiseGlobale, retenueGarantie: nombre(entree.retenueGarantie, 2) });
      const a = c.attendu as Record<string, unknown> & { lignes: (string | null)[]; taux: Brut[] };
      expect(resultat.totauxLignes).toEqual(a.lignes.map(centimes));
      expect(resultat.taux).toEqual(
        a.taux.map((t) => ({
          cleTva: typeof t["cleTva"] === "number" ? t["cleTva"] : null,
          tauxTva: nombre(chaine(t["tauxTva"]), 2),
          baseHt: centimes(chaine(t["baseHt"])),
          remise: centimes(chaine(t["remise"])),
          deductionHt: centimes(chaine(t["deductionHt"])) ?? 0,
          deductionTva: centimes(chaine(t["deductionTva"])) ?? 0,
          netHt: centimes(chaine(t["netHt"])),
          tva: centimes(chaine(t["tva"])),
        })),
      );
      const montant = (cle: string) => centimes(a[cle] as string | undefined);
      expect(resultat.totalBrutHt).toBe(montant("totalBrutHt"));
      expect(resultat.remiseGlobale).toBe(montant("remiseGlobale"));
      expect(resultat.totalDeductionsHt).toBe(montant("totalDeductionsHt") ?? 0);
      expect(resultat.totalHt).toBe(montant("totalHt"));
      expect(resultat.totalTva).toBe(montant("totalTva"));
      expect(resultat.totalTtc).toBe(montant("totalTtc"));
      expect(resultat.retenueGarantie).toBe(montant("retenueGarantie") ?? 0);
      expect(resultat.netAPayer).toBe(montant("netAPayer") ?? resultat.totalTtc);
      expect(resultat.totalHorsRemiseHt).toBe(montant("totalHorsRemiseHt") ?? 0);
    });
  }

  for (const s of situations) {
    it(`situation - ${s.description}`, () => {
      const marche = centimes(s.marche)!;
      let deja = 0;
      for (const etape of s.etapes) {
        const montant = montantSituation(marche, nombre(etape.avancement, 2), deja);
        expect(montant).toBe(centimes(etape.attendu));
        deja += montant;
      }
      expect(deja).toBe(pourcentageDe(marche, nombre(s.etapes[s.etapes.length - 1].avancement, 2)));
    });
  }

  for (const c of ecoAvoirs) {
    it(`éco d'un avoir - ${c.description}`, () => {
      const n = (v: string, d: number) => nombre(v, d);
      expect(
        ecoCreditee({
          quantite: n(c.ancre.quantite, 3),
          prixUnitaire: n(c.ancre.prix, 4),
          remise: n(c.ancre.remise, 2),
          sourceQuantite: n(c.source.quantite, 3),
          sourcePrix: n(c.source.prix, 4),
          sourceRemise: n(c.source.remise, 2),
          sourceTotal: n(c.source.total, 2),
          offertes: n(c.offertes, 3),
          ecoPrix: n(c.eco.prix, 4),
          ecoTotal: n(c.eco.total, 2),
          ecoForfait: c.eco.forfait,
          ecoRestant: n(c.eco.restant, 2),
        }),
      ).toEqual({ quantite: n(c.attendu.quantite, 3), prixUnitaire: n(c.attendu.prix, 4) });
    });
  }

  for (const a of acomptes) {
    it(`acompte - ${a.description}`, () => {
      const taux = a.taux.map((t) => ({ ttc: centimes(t.netHt)! + centimes(t.tva)!, taux: nombre(t.tauxTva, 2) }));
      expect(htsAcompte(centimes(a.montantTtc)!, taux)).toEqual(a.attendu.map((x) => centimes(x)));
    });
  }

  it("répartit au prorata sans perdre de centime, comme en Rust", () => {
    expect(repartirAuProrata(100, [1, 1, 1])).toEqual([34, 33, 33]);
    expect(repartirAuProrata(-100, [1, 1, 1])).toEqual([-34, -33, -33]);
    expect(repartirAuProrata(10, [0, 0])).toEqual([0, 0]);
    expect(repartirAuProrata(7, [200, 100])).toEqual([5, 2]);
  });

  it("convertit les nombres saisis comme en Rust", () => {
    expect(versUnites("12,5", 3)).toBe(12_500);
    expect(versUnites("1 234.56", 2)).toBe(123_456);
    expect(versUnites("-0.125", 4)).toBe(-1_250);
    expect(versUnites(".5", 2)).toBe(50);
    expect(versUnites("1,23456", 4)).toBeNull();
    expect(versUnites("abc", 2)).toBeNull();
    expect(versUnites("", 2)).toBeNull();
  });

  it("réécrit les unités en décimal français", () => {
    expect(depuisUnites(12_500, 3)).toBe("12,5");
    expect(depuisUnites(-1_250, 4)).toBe("-0,125");
    expect(depuisUnites(2_000, 2)).toBe("20");
  });
});
