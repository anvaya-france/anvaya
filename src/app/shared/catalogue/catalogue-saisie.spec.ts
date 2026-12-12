import { FormArray } from "@angular/forms";

import { ArticleResume } from "../../core/catalogue/catalogue.model";
import { filtrerArticles } from "./choix-article";
import { creerComposant, versComposants } from "./composition";
import { creerRemise, traduireRemise, versRemises } from "./editeur-remises";

const article = (id: number, code: string, designation: string, extra: Partial<ArticleResume> = {}): ArticleResume => ({
  id,
  code,
  designation,
  nature: "fourniture",
  familleId: null,
  famille: null,
  unite: "u",
  tauxTva: 2000,
  cout: 0,
  prixVente: 0,
  marge: { montant: 0, tauxMarge: null, tauxMarque: null },
  modePrix: "fixe",
  fournisseurPrincipal: null,
  codeBarre: null,
  statut: "actif",
  creeLe: "",
  ...extra,
});

describe("saisie du catalogue", () => {
  const articles = [
    article(1, "MO-POSE", "Main-d'œuvre de pose", { nature: "main_oeuvre" }),
    article(2, "PAR-CHE-14", "Parquet chêne massif"),
    article(3, "CHE-PLA-27", "Chêne massif, plateau"),
    article(4, "OUV-PARQ", "Pose de parquet chêne", { nature: "ouvrage" }),
    article(5, "VIEUX", "Article archivé chêne", { statut: "archive" }),
  ];

  it("filtre les articles : code exact d'abord, sans les archivés ni les exclus", () => {
    expect(filtrerArticles(articles, "chene").map((a) => a.code)).toEqual(["CHE-PLA-27", "OUV-PARQ", "PAR-CHE-14"]);
    expect(filtrerArticles(articles, "par-che-14").map((a) => a.id)).toEqual([2]);
    expect(filtrerArticles(articles, "", { exclure: [4], natures: ["fourniture", "ouvrage"] }).map((a) => a.id)).toEqual([3, 2]);
  });

  it("trouve un article par son code-barres ou une de ses références, l'exact d'abord", () => {
    const liste = [
      article(1, "SER-ENC", "Serrure encastrable", { references: ["SE-4050-CL"] }),
      article(2, "SAP-RAB-27", "Sapin raboté", { codeBarre: "3760000000017" }),
      article(3, "SE-4050", "Article au code proche"),
    ];
    expect(filtrerArticles(liste, "SE-4050-CL").map((a) => a.code)).toEqual(["SER-ENC"]);
    expect(filtrerArticles(liste, "se-4050").map((a) => a.code)).toEqual(["SE-4050", "SER-ENC"]);
    expect(filtrerArticles(liste, "3760000000017").map((a) => a.code)).toEqual(["SAP-RAB-27"]);
    expect(filtrerArticles(liste, "37").map((a) => a.code)).toEqual([]); // au moins 3 caractères pour une référence
  });

  it("convertit la composition saisie (lignes sans article ignorées)", () => {
    const tableau = new FormArray([
      creerComposant({ articleId: 2, quantite: 1050, perte: 800 }),
      creerComposant(),
      creerComposant({ articleId: 1, quantite: 450 }),
    ]);
    expect(tableau.at(0).getRawValue()).toEqual({ articleId: 2, quantite: "1,05", perte: "8" });
    expect(versComposants(tableau.getRawValue())).toEqual([
      { articleId: 2, quantite: 1050, perte: 800 },
      { articleId: 1, quantite: 450, perte: 0 },
    ]);
  });

  it("convertit les remises client et retrouve la ligne en erreur", () => {
    const valeurs = [creerRemise(), creerRemise({ familleId: 7, remise: 1000 }), creerRemise({ articleId: 3, remise: 250 })].map((r) =>
      r.getRawValue(),
    );
    const { remises, index } = versRemises(valeurs);
    expect(remises).toEqual([
      { articleId: null, familleId: 7, remise: 1000 },
      { articleId: 3, familleId: null, remise: 250 },
    ]);
    expect(index).toEqual([1, 2]);
    expect(traduireRemise("remises.1.cible", index, valeurs)).toBe("remises.2.articleId");
    expect(traduireRemise("remises.0.remise", index, valeurs)).toBe("remises.1.remise");
    expect(traduireRemise("contacts.0.nom", index, valeurs)).toBeNull();
  });
});
