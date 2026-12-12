import { describe, expect, it } from "vitest";

import { ACTIVITES, vocabulaire } from "./activite";

describe("vocabulaire selon l'activité", () => {
  it("garde le bâtiment par défaut (bases existantes)", () => {
    for (const a of ["travaux", null, undefined, "inconnue"]) {
      const v = vocabulaire(a);
      expect([v.travaux, v.adresse, v.sectionClient]).toEqual([true, "Adresse du chantier", "Client et chantier"]);
    }
    expect(vocabulaire("travaux").assureur).toContain("décennale");
  });

  it("parle de livraison ou d'intervention ailleurs", () => {
    const vente = vocabulaire("fabrication_vente");
    expect([vente.travaux, vente.adresse, vente.typeAdresseLivraison]).toEqual([false, "Adresse de livraison", "Livraison"]);
    expect(vente.assureur).not.toContain("décennale");
    const services = vocabulaire("services");
    expect([services.adresse, services.sectionClient]).toEqual(["Adresse d'intervention", "Client et intervention"]);
  });

  it("parle d'intervention pour les métiers de dépannage du bâtiment (étape G3)", () => {
    const v = vocabulaire("travaux", true);
    expect([v.travaux, v.adresse, v.lieu, v.sectionClient]).toEqual([true, "Adresse d'intervention", "Lieu d'intervention", "Client et intervention"]);
    expect(v.assureur).toContain("décennale");
    expect(vocabulaire("travaux").lieu).toBe("Lieu des travaux");
    expect(vocabulaire("fabrication_vente", true).adresse).toBe("Adresse de livraison");
  });

  it("liste les trois activités", () => {
    expect(ACTIVITES.map((a) => a.code)).toEqual(["travaux", "fabrication_vente", "services"]);
  });
});
