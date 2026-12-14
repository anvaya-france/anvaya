import { describe, expect, it } from "vitest";

import { chercherEcran, ecranDeRoute, lignesCarte } from "./carte";

describe("carte des écrans pour Clippy", () => {
  it("décrit chaque écran par sa place dans le menu", () => {
    const lignes = lignesCarte();
    expect(lignes).toContain("Bibliothèque › Référentiel › Familles d'articles → /structure/familles-articles");
    expect(lignes).toContain("+ Nouveau › Devis → /devis/nouveau");
    expect(lignes).toContain("Trésorerie › Clients › Débiteurs → /debiteurs");
    // Les écrans pas encore construits n'y sont pas.
    expect(lignes.some((l) => l.includes("Stock"))).toBe(false);
  });

  it("trouve l'écran d'une question", () => {
    expect(chercherEcran("Où sont les familles d'articles ?")?.chemin).toBe("Bibliothèque › Référentiel › Familles d'articles");
    expect(chercherEcran("Comment créer une remise de chèques ?")?.chemin).toBe("+ Nouveau › Remise de chèques");
    expect(chercherEcran("Où voir mes remises de chèques ?")?.chemin).toBe("Trésorerie › Banque › Remises de chèques");
    expect(chercherEcran("la liste des débiteurs")?.route).toBe("/debiteurs");
    expect(chercherEcran("où est la balance âgée")?.route).toBe("/balance-agee");
    expect(chercherEcran("bonjour")).toBeNull();
  });

  it("retrouve l'écran d'une route", () => {
    expect(ecranDeRoute("/devis/nouveau")?.id).toBe("nouveau.devis");
    expect(ecranDeRoute("/devis/12/modifier")?.id).toBe("ventes.devis");
    expect(ecranDeRoute("/relances/a-faire?client=3")?.id).toBe("tresorerie.relances-a-faire");
    expect(ecranDeRoute("/inconnu")).toBeNull();
  });
});
