import { registerLocaleData } from "@angular/common";
import localeFr from "@angular/common/locales/fr";
import { describe, expect, it } from "vitest";

import { ArticleResume } from "./catalogue.model";
import { articlesDesCodes, ecartPourcent, etatLisible, resumeCalcul, resumeCibles, resumeGenres, valeurLisible } from "./operations-prix.logique";

// Dates au format de la langue de l'interface (français ici).
registerLocaleData(localeFr);

describe("opérations sur les prix (étape U6)", () => {
  it("écrit les prix, les coefficients et les écarts", () => {
    expect(valeurLisible("prix_vente", 549_000)).toMatch(/^54,90\s€$/);
    expect(valeurLisible("grille", 1_234_567)).toMatch(/^123,4567\s€$/);
    expect(valeurLisible("coefficient", 1485)).toBe("1,485");
    expect(valeurLisible("coefficient", 1350)).toBe("1,35");
    expect(ecartPourcent({ ancien: 520_000, nouveau: 549_000 })).toBe("+ 5,6 %");
    expect(ecartPourcent({ ancien: 100, nouveau: 98 })).toBe("− 2 %");
    expect(ecartPourcent({ ancien: 0, nouveau: 10 })).toBe("");
  });

  it("résume les genres, le calcul et les prix visés", () => {
    expect(resumeGenres([["prix_vente", 4], ["bareme", 1], ["grille", 2]])).toBe("4 prix de vente, 1 barème, 2 lignes de tableau");
    expect(resumeCalcul({ mode: "pourcent", valeur: "5", formule: null, arrondi: "fin90" })).toBe("+ 5 %, finir en ,90");
    expect(resumeCalcul({ mode: "pourcent", valeur: "-2.5", formule: null, arrondi: "aucun" })).toBe("− 2,5 %");
    expect(resumeCalcul({ mode: "montant", valeur: "3", formule: null, arrondi: "euro" })).toBe("+ 3 €, à l'euro");
    expect(resumeCalcul({ mode: "formule", valeur: null, formule: "prix * 1.04", arrondi: "aucun" })).toBe("formule prix * 1.04");
    expect(resumeCibles({ vente: true, achat: false, coefficient: false, baremes: true, listes: false, reponses: true })).toBe("vente, barèmes et tableaux, plus-values des réponses");
  });

  it("trouve les articles des codes collés", () => {
    const articles = [{ id: 1, code: "MO-POSE" }, { id: 2, code: "PAR-CHE-14" }] as ArticleResume[];
    expect(articlesDesCodes("mo-pose, PAR-CHE-14\nXX ; MO-POSE", articles)).toEqual({ ids: [1, 2], inconnus: ["XX"] });
    expect(articlesDesCodes("  ", articles)).toEqual({ ids: [], inconnus: [] });
  });

  it("écrit l'état d'une opération", () => {
    expect(etatLisible({ etat: "programmee", dateEffet: "2027-01-01" })).toBe("Programmée au 01/01/2027");
    expect(etatLisible({ etat: "appliquee", dateEffet: "2026-12-15" })).toBe("Appliquée");
    expect(etatLisible({ etat: "programmee", dateEffet: "2027-01-01", bilan: { echec: { date: "2027-01-02", motif: "copie impossible" } } })).toBe(
      "Non appliquée le 02/01/2027 : copie impossible",
    );
  });
});
