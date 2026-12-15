import { describe, expect, it } from "vitest";

import {
  ajouterColonne,
  ajouterLigne,
  bornesCroissantes,
  collerBloc,
  estUnBloc,
  GrilleSaisie,
  grilleVersSaisie,
  libelleBande,
  retirerColonne,
  retirerLigne,
  saisieVersGrille,
  symboleLecture,
} from "./grille.logique";

function grille(): GrilleSaisie {
  return grilleVersSaisie({
    questionLargeur: "largeur",
    questionHauteur: "hauteur",
    largeurs: [800, 1200],
    hauteurs: [900, 1400.5],
    prix: [
      [4_200_000, null],
      [5_200_000, 6_405_000],
    ],
    formuleCout: null,
  });
}

describe("tableau de prix largeur × hauteur", () => {
  it("passe des nombres aux textes français et revient", () => {
    const s = grille();
    expect(s.hauteurs).toEqual(["900", "1400,5"]);
    expect(s.prix).toEqual([
      ["420", ""],
      ["520", "640,5"],
    ]);
    const { grille: g, erreurs } = saisieVersGrille({ ...s, formuleCout: "  " });
    expect(erreurs).toEqual({});
    expect(g.prix).toEqual([
      [4_200_000, null],
      [5_200_000, 6_405_000],
    ]);
    expect(g.formuleCout).toBeNull();
  });

  it("signale les limites et les prix illisibles à leur place", () => {
    const s = grille();
    s.largeurs[1] = "700";
    s.hauteurs[0] = "";
    s.prix[1][0] = "abc";
    const { erreurs } = saisieVersGrille(s);
    expect(erreurs).toEqual({ "largeurs.1": "Les limites vont en croissant.", "hauteurs.0": "Indiquez la limite.", "prix.1.0": "Prix en euros attendu (0 ou plus)." });
  });

  it("contrôle l'ordre des limites", () => {
    expect(bornesCroissantes([800, 1200, 1800])).toBeNull();
    expect(bornesCroissantes([800, 800])).toBe(1);
    expect(bornesCroissantes([0, 800])).toBe(0);
  });

  it("ajoute et retire des bandes", () => {
    let s = ajouterColonne(grille());
    expect(s.largeurs).toEqual(["800", "1200", "1600"]);
    expect(s.prix.map((l) => l.length)).toEqual([3, 3]);
    s = ajouterLigne(s);
    expect(s.hauteurs.at(-1)).toBe("1901");
    expect(s.prix.at(-1)).toEqual(["", "", ""]);
    s = retirerColonne(retirerLigne(s, 0), 0);
    expect(s.largeurs).toEqual(["1200", "1600"]);
    expect(s.prix).toEqual([
      ["640,5", ""],
      ["", ""],
    ]);
  });

  it("colle un bloc de tableur, le tableau grandit au besoin", () => {
    expect(estUnBloc("780\t990")).toBe(true);
    expect(estUnBloc("780\n")).toBe(false);
    const s = collerBloc(grille(), 1, 1, "780\t990\r\n1 000,5\t\t1200\r\n");
    expect(s.largeurs).toEqual(["800", "1200", "1600", "2000"]);
    expect(s.hauteurs).toEqual(["900", "1400,5", "1901"]);
    expect(s.prix).toEqual([
      ["420", "", "", ""],
      ["520", "780", "990", ""],
      ["", "1 000,5", "", "1200"],
    ]);
    expect(saisieVersGrille(s).grille.prix[2][1]).toBe(10_005_000);
  });

  it("nomme les bandes", () => {
    const l = ["800", "1200"];
    expect(libelleBande(l, 0, "mm")).toBe("jusqu'à 800 mm");
    expect(libelleBande(l, 1, null)).toBe("de 800 à 1200");
  });

  it("nomme les bandes selon la lecture du tableau (étape U3)", () => {
    const l = ["800", "1200"];
    expect([libelleBande(l, 0, "mm", "inferieure"), libelleBande(l, 1, "mm", "inferieure")]).toEqual(["de 800 à moins de 1200 mm", "à partir de 1200 mm"]);
    expect(libelleBande(l, 1, null, "exacte")).toBe("= 1200");
    expect([symboleLecture("superieure"), symboleLecture("inferieure"), symboleLecture("exacte")]).toEqual(["≤", "≥", "="]);
  });

  it("garde la lecture du tableau à l'aller et au retour", () => {
    const s = grille();
    expect(s.lecture).toBe("superieure");
    expect(saisieVersGrille({ ...s, lecture: "exacte" }).grille.lecture).toBe("exacte");
  });
});
