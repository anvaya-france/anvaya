import { describe, expect, it } from "vitest";

import { ReglagesArticle } from "./admin.model";
import { parEtape, prixDeLaReponse, reglagesVersSaisie, saisieVersReglages } from "./reglages.logique";

describe("prix repris d'une réponse au prix de son article", () => {
  it("le dit, au lieu de « sans prix » (audit)", () => {
    const sansPrix = { mode: "aucun" as const, prix: null, formule: null };
    const r = { reponseId: 1, code: "cle", libelle: "À clé", proposee: true, deSerie: false, prix: sansPrix, prixReponse: { mode: "article" as const, prix: null, formule: null } };
    expect(prixDeLaReponse(r)).toBe("prix de la réponse (celui de son article)");
  });
});

function reglages(): ReglagesArticle {
  const sansPrix = { mode: "aucun" as const, prix: null, formule: null };
  return {
    articleId: 7,
    designation: "Fenêtre",
    questions: [
      {
        questionId: 1,
        code: "largeur",
        libelle: "Largeur",
        type: "nombre",
        etape: "Dimensions",
        unite: "mm",
        minQuestion: 400,
        maxQuestion: 2400,
        defautQuestion: "1000",
        min: null,
        max: 2000.5,
        defaut: null,
        standardsModele: [800, 1200, 1800],
        exactesModele: false,
        valeursStandard: null,
        valeursExactes: null,
        liste: false,
        reponses: [],
      },
      {
        questionId: 2,
        code: "poignee",
        libelle: "Poignée",
        type: "choix_unique",
        etape: "Vantail › Quincaillerie",
        unite: null,
        minQuestion: null,
        maxQuestion: null,
        defautQuestion: null,
        min: null,
        max: null,
        defaut: null,
        standardsModele: [],
        exactesModele: false,
        valeursStandard: null,
        valeursExactes: null,
        liste: false,
        reponses: [
          { reponseId: 10, code: "standard", libelle: "Standard", proposee: true, deSerie: true, prix: sansPrix, prixReponse: { mode: "fixe", prix: 120_000, formule: null } },
          { reponseId: 11, code: "cle", libelle: "À clé", proposee: true, deSerie: false, prix: { mode: "fixe", prix: 200_000, formule: null }, prixReponse: sansPrix },
        ],
      },
    ],
    variables: [{ variableId: 3, code: "coef", type: "nombre", dessin: false, defaut: null, valeur: " 2 " }],
  };
}

describe("réglages d'un article", () => {
  it("garde nombres et prix en texte, puis les reconvertit", () => {
    const s = reglagesVersSaisie(reglages());
    expect(s.questions[0].maxTexte).toBe("2000,5");
    expect(s.questions[1].reponses[1].prixTexte).toBe("20");
    s.questions[0].minTexte = "500";
    const { reglages: r, erreurs } = saisieVersReglages(s);
    expect(erreurs).toEqual({});
    expect([r.questions[0].min, r.questions[0].max]).toEqual([500, 2000.5]);
    expect(r.questions[1].reponses[1].prix).toEqual({ mode: "fixe", prix: 200_000, formule: null });
    expect(r.variables[0].valeur).toBe("2");
  });

  it("signale ce qui ne se lit pas, à sa place", () => {
    const s = reglagesVersSaisie(reglages());
    s.questions[0].minTexte = "abc";
    s.questions[1].reponses[1].prixTexte = "";
    expect(saisieVersReglages(s).erreurs).toEqual({ "questions.0.min": "Nombre attendu.", "questions.1.reponses.1.prix": "Indiquez le prix (0 ou plus)." });
  });

  it("garde les valeurs standard de l'article, vides pour suivre le modèle (étape U3)", () => {
    const s = reglagesVersSaisie(reglages());
    expect(s.questions[0].standardsTexte).toBe("");
    expect(saisieVersReglages(s).reglages.questions[0].valeursStandard).toBeNull();
    s.questions[0].standardsTexte = "1 200 ; 900";
    s.questions[0].valeursExactes = true;
    const { reglages: r, erreurs } = saisieVersReglages(s);
    expect(erreurs).toEqual({});
    expect([r.questions[0].valeursStandard, r.questions[0].valeursExactes]).toEqual([[900, 1200], true]);
    s.questions[0].standardsTexte = "900 ; neuf cents";
    expect(saisieVersReglages(s).erreurs).toEqual({ "questions.0.valeursStandard": "Une valeur n'est pas un nombre : séparez-les par des points-virgules." });
  });

  it("range les questions par étape et lit le prix de la réponse", () => {
    const groupes = parEtape(reglagesVersSaisie(reglages()).questions);
    expect(groupes.map((g) => [g.etape, g.questions.map((x) => x.i)])).toEqual([
      ["Dimensions", [0]],
      ["Vantail › Quincaillerie", [1]],
    ]);
    const [standard, cle] = reglages().questions[1].reponses;
    expect(prixDeLaReponse(standard)).toMatch(/^prix de la réponse \(\+ 12,00\s€\)$/);
    expect(prixDeLaReponse(cle)).toBe("sans prix");
  });
});
