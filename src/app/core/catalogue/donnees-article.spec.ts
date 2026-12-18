import { registerLocaleData } from "@angular/common";
import localeFr from "@angular/common/locales/fr";
import { describe, expect, it } from "vitest";

import { FamilleArticle, Propriete } from "./catalogue.model";
import {
  creerEco,
  libelleValeur,
  proprietesAttendues,
  synchroniserProprietes,
  valeurFormulaire,
  valeurParDefaut,
  versSaisieAssociations,
  versSaisieEco,
  versSaisieProprietes,
  versSaisieReferences,
} from "./donnees-article";

// Dates des propriétés au format de la langue de l'interface (français ici).
registerLocaleData(localeFr);

const famille = (id: number, parentId: number | null, nom: string, proprietes: FamilleArticle["proprietes"] = []): FamilleArticle => ({
  id,
  parentId,
  code: null,
  nom,
  modePrix: null,
  compteVente: null,
  compteAchat: null,
  tauxTvaId: null,
  coefficient: null,
  actif: true,
  ordre: 0,
  articles: 0,
  enfants: 0,
  proprietes,
});

const propriete = (id: number, nom: string, autres: Partial<Propriete> = {}): Propriete => ({
  id,
  code: nom.toLowerCase(),
  nom,
  groupe: null,
  typeDonnee: "texte",
  uniteId: null,
  obligatoire: false,
  filtrable: false,
  valeurMin: null,
  valeurMax: null,
  regexValidation: null,
  valeurDefaut: null,
  ordre: 0,
  valeurs: [],
  unite: null,
  articles: 0,
  familles: 0,
  ...autres,
});

describe("données d'article", () => {
  const essence = propriete(1, "Essence", {
    typeDonnee: "liste",
    valeurs: [
      { id: 10, code: "chene", libelle: "Chêne", articles: 0 },
      { id: 11, code: "hetre", libelle: "Hêtre", articles: 0 },
    ],
    valeurDefaut: "hetre",
  });
  const classe = propriete(2, "Classe", { typeDonnee: "nombre", obligatoire: true, unite: "kg" });
  const finition = propriete(3, "Finition");
  const familles = [
    famille(1, null, "Bois massif", [{ proprieteId: 1, obligatoire: false }, { proprieteId: 2, obligatoire: false }]),
    famille(2, 1, "Chêne", [{ proprieteId: 1, obligatoire: true }, { proprieteId: 3, obligatoire: false }]),
  ];

  it("hérite des propriétés attendues des familles parentes, la plus proche d'abord", () => {
    const a = proprietesAttendues(familles, [essence, classe, finition], 2);
    expect(a.map((x) => [x.proprieteId, x.obligatoire, x.famille])).toEqual([
      [1, true, "Chêne"],
      [3, false, "Chêne"],
      [2, true, "Bois massif"], // drapeau « obligatoire dès qu'une famille l'attend »
    ]);
    expect(proprietesAttendues(familles, [essence, classe, finition], null)).toEqual([]);
  });

  it("convertit les valeurs entre le formulaire et Rust", () => {
    expect(valeurFormulaire(classe, "18.5", null)).toBe("18,5");
    expect(valeurFormulaire(essence, "chene", 10)).toBe("10");
    expect(valeurParDefaut(essence)).toBe("11");
    expect(
      versSaisieProprietes(
        [
          { proprieteId: 1, valeur: "10", ajoutee: false },
          { proprieteId: 2, valeur: " 3,5 ", ajoutee: false },
          { proprieteId: 3, valeur: "", ajoutee: true },
        ],
        [essence, classe, finition],
      ),
    ).toEqual([
      { proprieteId: 1, valeur: null, valeurId: 10 },
      // Un nombre part au point décimal, quelle que soit la langue de saisie (docs/i18n.md).
      { proprieteId: 2, valeur: "3.5", valeurId: null },
      { proprieteId: 3, valeur: null, valeurId: null },
    ]);
    expect(libelleValeur(essence, "chene")).toBe("Chêne");
    expect(libelleValeur(classe, "18.5")).toBe("18,5 kg");
    expect(libelleValeur({ typeDonnee: "booleen", valeurs: [], unite: null }, "false")).toBe("Non");
    expect(libelleValeur({ typeDonnee: "date", valeurs: [], unite: null }, "2026-12-11")).toBe("11/12/2026");
  });

  it("synchronise les lignes avec la famille : attendues ajoutées, vides non attendues retirées", () => {
    const attendues = proprietesAttendues(familles, [essence, classe, finition], 2);
    const lignes = synchroniserProprietes(
      [
        { proprieteId: 2, valeur: "3", ajoutee: false },
        { proprieteId: 4, valeur: "", ajoutee: false }, // vide, plus attendue
        { proprieteId: 5, valeur: "", ajoutee: true }, // ajoutée à la main
      ],
      attendues,
      [essence, classe, finition],
      true,
    );
    expect(lignes).toEqual([
      { proprieteId: 2, valeur: "3", ajoutee: false },
      { proprieteId: 5, valeur: "", ajoutee: true },
      { proprieteId: 1, valeur: "11", ajoutee: false }, // valeur par défaut (nouvel article)
      { proprieteId: 3, valeur: "", ajoutee: false },
    ]);
  });

  it("n'envoie que la source choisie de l'éco-contribution", () => {
    const e = creerEco({ filiere: "ameublement", ecoContributionId: 4, montant: null, expressionMontant: null });
    expect(e.controls.source.value).toBe("bareme");
    e.controls.montant.setValue("0,5");
    expect(versSaisieEco([e.getRawValue()])).toEqual([{ filiere: "ameublement", ecoContributionId: 4, montant: null, expressionMontant: null }]);
    e.controls.source.setValue("montant");
    expect(versSaisieEco([e.getRawValue()])).toEqual([{ filiere: "ameublement", ecoContributionId: null, montant: 5000, expressionMontant: null }]);
    expect(creerEco({ filiere: "deee", expressionMontant: "article.poids * 0.1" }).controls.source.value).toBe("formule");
  });

  it("convertit références et articles liés", () => {
    expect(versSaisieReferences([{ type: "fabricant", reference: " X-1 " }, { type: "autre", reference: "" }])).toEqual([
      { type: "fabricant", reference: "X-1" },
      { type: "autre", reference: null },
    ]);
    expect(versSaisieAssociations([{ articleId: 3, type: "accessoire", quantite: "2" }, { articleId: null, type: "associe", quantite: "" }])).toEqual([
      { articleId: 3, type: "accessoire", quantite: 2000 },
      { articleId: null, type: "associe", quantite: null },
    ]);
  });
});
