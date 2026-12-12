import { describe, expect, it } from "vitest";

import {
  classesBadgeEnvironnementPdp,
  classesBadgeStatutPdp,
  libelleEnvironnementPdp,
  tailleFichier,
} from "./pdp.model";

describe("pdp.model", () => {
  it("attribue les bonnes classes de badge selon la catégorie de statut", () => {
    expect(classesBadgeStatutPdp("succes")).toContain("emerald");
    expect(classesBadgeStatutPdp("avertissement")).toContain("amber");
    expect(classesBadgeStatutPdp("erreur")).toContain("rose");
    expect(classesBadgeStatutPdp("en_cours")).toContain("sky");
  });

  it("distingue visuellement le bac à sable de la production", () => {
    expect(libelleEnvironnementPdp("production")).toBe("Production");
    expect(libelleEnvironnementPdp("sandbox")).toBe("Bac à sable");
    expect(libelleEnvironnementPdp(null)).toBe("Bac à sable");
    expect(classesBadgeEnvironnementPdp("production")).toContain("emerald");
    expect(classesBadgeEnvironnementPdp("sandbox")).toContain("amber");
  });

  it("formate les tailles de fichiers Factur-X", () => {
    expect(tailleFichier(512)).toBe("512 o");
    expect(tailleFichier(2048)).toBe("2,0 Ko");
    expect(tailleFichier(1_572_864)).toBe("1,50 Mo");
  });
});
