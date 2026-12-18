import { describe, expect, it } from "vitest";

import { decouperErreur, formaterValeur, nombreExact } from "./expression.model";

describe("formules : affichage", () => {
  it("découpe la formule autour de la partie fautive (caractères, accents compris)", () => {
    expect(decouperErreur("largeur * 1,5", 11, 12)).toEqual({ avant: "largeur * 1", faute: ",", apres: "5" });
    expect(decouperErreur("épaisseur > 2", 0, 1)).toEqual({ avant: "", faute: "é", apres: "paisseur > 2" });
    // Erreur en fin de formule : une espace est soulignée.
    expect(decouperErreur("largeur +", 9, 9)).toEqual({ avant: "largeur +", faute: " ", apres: "" });
    // Positions hors du texte ramenées dans les bornes.
    expect(decouperErreur("ab", 5, 9)).toEqual({ avant: "ab", faute: " ", apres: "" });
  });

  it("écrit les nombres exacts dans la langue de l'interface (français par défaut)", () => {
    expect(nombreExact("137.7")).toBe("137,70");
    expect(nombreExact("1600")).toBe("1\u202f600");
    expect(nombreExact("0.3333")).toBe("0,3333");
    expect(nombreExact("-1234567.5")).toBe("-1\u202f234\u202f567,50");
  });

  it("formate chaque type de résultat", () => {
    expect(formaterValeur({ type: "vide" })).toBe("vide");
    expect(formaterValeur({ type: "booleen", valeur: true })).toBe("vrai");
    expect(formaterValeur({ type: "texte", valeur: "ob" })).toBe("« ob »");
    expect(formaterValeur({ type: "liste", valeur: ["cle", "laiton"] })).toBe("cle, laiton");
  });
});
