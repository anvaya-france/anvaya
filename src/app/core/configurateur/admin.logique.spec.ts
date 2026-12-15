import { describe, expect, it } from "vitest";

import {
  champsDeLAction,
  deplacer,
  deplacerQuestion,
  dessinVide,
  ecrireValeursStandard,
  lireValeursStandard,
  partiesModele,
  visuelDeReponse,
} from "./admin.logique";
import { ElementModele } from "./admin.model";

describe("administration du configurateur", () => {
  it("donne le visuel de la vignette comme le serveur", () => {
    const d = dessinVide();
    expect(visuelDeReponse({ mediaId: 4, dessin: { ...d, ouverture: "fixe" } })).toEqual({ genre: "image", mediaId: 4 });
    expect(visuelDeReponse({ mediaId: null, dessin: { ...d, ouverture: "oscillo_g", couleur: "#ffffff" } })).toEqual({ genre: "ouverture", ouverture: "oscillo_g" });
    expect(visuelDeReponse({ mediaId: null, dessin: { ...d, vantaux: 2 } })).toEqual({ genre: "vantaux", nombre: 2 });
    expect(visuelDeReponse({ mediaId: null, dessin: { ...d, couleur: "#383e42" } })).toEqual({ genre: "couleur", couleur: "#383e42" });
    expect(visuelDeReponse({ mediaId: null, dessin: { ...d, couleur: "gris" } })).toBeNull();
  });

  it("montre les champs utiles à chaque action de règle", () => {
    expect(champsDeLAction("fixer_reponse")).toMatchObject({ cible: "question", valeur: "valeur", message: false });
    expect(champsDeLAction("visibilite")).toMatchObject({ cible: "question", valeur: "condition" });
    expect(champsDeLAction("ajouter_article")).toMatchObject({ cible: "article", valeur: "nombre" });
    expect(champsDeLAction("retirer_article")).toMatchObject({ cible: "article", valeur: null });
    expect(champsDeLAction("bloquer")).toMatchObject({ cible: null, valeur: null, message: true });
  });

  it("réordonne les étapes et déplace une question d'une étape à l'autre", () => {
    expect(deplacer(["a", "b", "c"], 0, 2)).toEqual(["b", "c", "a"]);
    const etape = (questions: number[]): ElementModele => ({ genre: "etape", id: null, code: null, libelle: "", description: null, facultative: false, questions });
    const emplacement: ElementModele = { genre: "sousProduit", id: null, code: "vantaux", libelle: "", modeleEnfantId: 1, articleId: null, nombreMin: 1, nombreMax: 3, expressionNombre: null };
    const elements = [etape([1, 2]), emplacement, etape([3])];
    const suite = deplacerQuestion(elements, 0, 1, 2, 0);
    expect(suite.map((e) => (e.genre === "etape" ? e.questions : "sp"))).toEqual([[1], "sp", [2, 3]]);
    expect(elements[0]).toEqual(etape([1, 2]));
    expect(deplacerQuestion(elements, 0, 0, 1, 0)).toEqual(elements);
  });

  it("sépare les formules du texte d'un modèle de ligne", () => {
    expect(partiesModele("Volet {label(lames)} {largeur} mm {{x}}")).toEqual([
      { texte: "Volet ", formule: false },
      { texte: "label(lames)", formule: true },
      { texte: " ", formule: false },
      { texte: "largeur", formule: true },
      { texte: " mm {x}", formule: false },
    ]);
  });
});

describe("valeurs standard (étape U3)", () => {
  it("lit une liste tapée à la française, triée et sans doublon", () => {
    expect(lireValeursStandard("1 200 ; 800 ;1800,5; 800")).toEqual([800, 1200, 1800.5]);
    expect(lireValeursStandard("  ")).toEqual([]);
    expect(lireValeursStandard("800 ; douze")).toBeNull();
    // Valeurs mal séparées : refusées, pas lues comme un seul nombre (audit).
    expect(lireValeursStandard("800 1200 1800")).toBeNull();
    expect(lireValeursStandard("800, 1200")).toBeNull();
    expect(lireValeursStandard("1 800,5 ; 2 400")).toEqual([1800.5, 2400]);
  });
  it("écrit une liste relisible", () => {
    expect(ecrireValeursStandard([800, 1200, 1800.5])).toBe("800 ; 1 200 ; 1 800,5");
    expect(ecrireValeursStandard(null)).toBe("");
    expect(lireValeursStandard(ecrireValeursStandard([64, 128, 12500]))).toEqual([64, 128, 12500]);
  });
});
