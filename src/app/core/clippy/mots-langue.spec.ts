import { afterEach, describe, expect, it } from "vitest";

import { definirLangueCourante } from "../i18n/langue";
import { MotsParLangue, motifDesMots, motsDeLaLangue } from "./mots-langue";

describe("mots tapés par l'utilisateur, par langue", () => {
  afterEach(() => definirLangueCourante("fr"));

  const complets: MotsParLangue = { fr: ["facture"], "en-GB": ["invoice"], "es-ES": ["factura"] };
  const francaisSeul: MotsParLangue = { fr: ["facture"], "en-GB": [], "es-ES": [] };

  it("prend les mots de la langue demandée", () => {
    expect(motsDeLaLangue(complets, "fr")).toEqual(["facture"]);
    expect(motsDeLaLangue(complets, "en-GB")).toEqual(["invoice"]);
    expect(motsDeLaLangue(complets, "es-ES")).toEqual(["factura"]);
  });

  it("retombe sur le français quand la langue n'a pas encore de mots, et en pseudo-langue", () => {
    expect(motsDeLaLangue(francaisSeul, "en-GB")).toEqual(["facture"]);
    expect(motsDeLaLangue(francaisSeul, "es-ES")).toEqual(["facture"]);
    expect(motsDeLaLangue(complets, "qps")).toEqual(["facture"]);
  });

  it("suit par défaut la langue de l'interface", () => {
    definirLangueCourante("en-GB");
    expect(motsDeLaLangue(complets)).toEqual(["invoice"]);
    expect(motsDeLaLangue(francaisSeul)).toEqual(["facture"]);
    definirLangueCourante("es-ES");
    expect(motsDeLaLangue(complets)).toEqual(["factura"]);
  });

  it("reconnaît un mot ou une expression entiers", () => {
    const motif = motifDesMots(["ou", "faire un", "pain.001"]);
    expect(motif.test("ou est la balance")).toBe(true);
    expect(motif.test("je veux faire un devis")).toBe(true);
    expect(motif.test("fichier pain.001")).toBe(true);
    expect(motif.test("pain 001")).toBe(false);
    expect(motif.test("trouver")).toBe(false);
  });
});
