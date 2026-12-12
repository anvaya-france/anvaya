import { describe, expect, it } from "vitest";

import type { Metier } from "../parametres/parametres.model";
import { DEPARTS, departsProposes } from "./departs";

const metier = (code: string, depart: string | null): Metier => ({
  code,
  libelle: code,
  codeApe: null,
  depart,
  adresseIntervention: false,
  dechets: "",
});

const METIERS = [
  metier("electricite", "electricite"),
  metier("plomberie", "plomberie"),
  metier("platrerie", "platrerie_peinture"),
  metier("peinture", "platrerie_peinture"),
  metier("charpente", null),
];

describe("catalogues de départ proposés par l'assistant (étape G3)", () => {
  it("suit le métier principal puis les autres, sans doublon", () => {
    expect(departsProposes("travaux", "electricite", ["plomberie"], METIERS)).toEqual(["electricite", "plomberie"]);
    expect(departsProposes("travaux", "platrerie", ["peinture", "charpente"], METIERS)).toEqual(["platrerie_peinture"]);
  });

  it("propose la menuiserie sans métier, rien pour un métier sans catalogue ni hors travaux", () => {
    expect(departsProposes("travaux", null, [], METIERS)).toEqual(["menuiserie"]);
    expect(departsProposes("travaux", "charpente", [], METIERS)).toEqual([]);
    expect(departsProposes("services", "electricite", [], METIERS)).toEqual([]);
  });

  it("liste huit catalogues, dont six du bâtiment", () => {
    expect(DEPARTS.length).toBe(8);
    expect(DEPARTS.filter((d) => d.batiment).map((d) => d.code)).toEqual([
      "menuiserie",
      "electricite",
      "plomberie",
      "chauffage",
      "maconnerie",
      "platrerie_peinture",
    ]);
  });
});
