import { describe, expect, it } from "vitest";

import { insererAuCurseur, PREREGLAGES } from "./email.model";

describe("modèles d'email", () => {
  it("insère une variable à la place de la sélection", () => {
    expect(insererAuCurseur("Facture  du", 8, 8, "{numero}")).toEqual({ valeur: "Facture {numero} du", curseur: 16 });
    expect(insererAuCurseur("Bonjour XXX,", 8, 11, "{contact}")).toEqual({ valeur: "Bonjour {contact},", curseur: 17 });
    expect(insererAuCurseur("", 0, 0, "{signature}").valeur).toBe("{signature}");
  });

  it("prérègle les messageries courantes (SSL sur 465, STARTTLS sur 587)", () => {
    for (const p of PREREGLAGES) {
      expect(p.securite === "ssl" ? p.port === 465 : p.port === 587).toBe(true);
    }
  });
});
