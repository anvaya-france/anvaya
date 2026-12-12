import { correspond, initiales, normaliser } from "./utils";

describe("utilitaires de recherche", () => {
  it("normalise sans accents ni majuscules", () => {
    expect(normaliser("  Évian-les-Bains ")).toBe("evian-les-bains");
    expect(normaliser("Œuvre")).toBe("œuvre");
  });

  it("trouve une valeur parmi plusieurs champs", () => {
    expect(correspond("evian", "Hôtel du Lac", "Évian-les-Bains")).toBe(true);
    expect(correspond("lyon", "Hôtel du Lac", null, undefined)).toBe(false);
    expect(correspond("", "quoi que ce soit")).toBe(true);
  });

  it("calcule les initiales", () => {
    expect(initiales("Hôtel du Lac")).toBe("HL");
    expect(initiales("Atelier du Chêne")).toBe("AC");
    expect(initiales("Martin")).toBe("M");
    expect(initiales("SCI Les Tilleuls")).toBe("ST");
    expect(initiales("Jean Martin EI")).toBe("JM");
    expect(initiales("Club de voile du Lac")).toBe("CV");
  });
});
