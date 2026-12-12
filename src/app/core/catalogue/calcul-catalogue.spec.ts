import cas from "../../../../fixtures/catalogue/cas.json";
import { EntreeEvaluation, evaluer, marge, montantLigne, prixNet } from "./calcul-catalogue";

describe("calculs du catalogue (cas partagés avec Rust)", () => {
  for (const c of cas.evaluations) {
    it(c.description, () => {
      expect(evaluer(c.entree as EntreeEvaluation)).toEqual(c.attendu);
    });
  }

  for (const c of cas.prixNets) {
    it(`prix net : ${c.description}`, () => {
      expect(prixNet(c.prix, c.remise)).toBe(c.attendu);
    });
  }

  it("arrondit au plus proche", () => {
    expect(montantLigne(3333, 1500)).toBe(5000);
    expect(marge(0, 10_000)).toEqual({ montant: 10_000, tauxMarge: null, tauxMarque: 10_000 });
  });
});
