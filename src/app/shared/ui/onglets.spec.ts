import { ongletVoisin } from "./onglets";

describe("onglets au clavier", () => {
  const ids = ["informations", "adresses", "contacts", "historique"];

  it("flèches avec bouclage, Début et Fin", () => {
    expect(ongletVoisin(ids, "informations", "ArrowRight")).toBe("adresses");
    expect(ongletVoisin(ids, "historique", "ArrowRight")).toBe("informations");
    expect(ongletVoisin(ids, "informations", "ArrowLeft")).toBe("historique");
    expect(ongletVoisin(ids, "contacts", "Home")).toBe("informations");
    expect(ongletVoisin(ids, "adresses", "End")).toBe("historique");
  });

  it("ignore les autres touches", () => {
    expect(ongletVoisin(ids, "adresses", "Enter")).toBeNull();
    expect(ongletVoisin(ids, "inconnu", "ArrowRight")).toBeNull();
  });
});
