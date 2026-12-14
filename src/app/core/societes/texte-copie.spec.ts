import { describe, expect, it } from "vitest";

import { texteCopie } from "./texte-copie";

describe("texteCopie", () => {
  it("résume ce qui a été repris, au singulier comme au pluriel", () => {
    expect(texteCopie({ articles: 120, produitsConfigurables: 2, cataloguesFournisseurs: 1, fournisseurs: 1 })).toBe(
      "120 articles, 2 produits configurables, 1 catalogue fournisseur et les réglages repris.",
    );
    expect(texteCopie({ articles: 1, produitsConfigurables: 0, cataloguesFournisseurs: 0, fournisseurs: 0 })).toBe(
      "1 article et les réglages repris.",
    );
  });
});
