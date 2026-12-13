import { describe, expect, it } from "vitest";

import { suggestionsPourRoute } from "./suggestions";

describe("suggestionsPourRoute", () => {
  it("propose des suggestions Super PDP sur une fiche facture", () => {
    const s = suggestionsPourRoute("/factures/42");
    expect(s.length).toBe(4);
    expect(s.some((q) => q.includes("Super PDP"))).toBe(true);
    expect(s.some((q) => q.includes("Factur-X"))).toBe(true);
    expect(s.some((q) => q.includes("règlement"))).toBe(true);
  });

  it("propose des suggestions de règlement sur les encaissements", () => {
    expect(suggestionsPourRoute("/encaissements/nouveau").some((q) => q.includes("plusieurs factures"))).toBe(true);
    expect(suggestionsPourRoute("/factures-non-payees").length).toBe(4);
  });

  it("propose des suggestions de relevé sur les états des comptes clients", () => {
    for (const route of ["/releve-client?client=3", "/debiteurs", "/balance-agee"]) {
      expect(suggestionsPourRoute(route).some((q) => q.includes("relevé") || q.includes("balance âgée"))).toBe(true);
    }
  });

  it("propose des suggestions Outlook / SMTP sur /parametres/email", () => {
    const s = suggestionsPourRoute("/parametres/email");
    expect(s.some((q) => q.includes("Outlook"))).toBe(true);
    expect(s.some((q) => q.includes("SMTP"))).toBe(true);
  });

  it("propose des suggestions Google Drive sur /sauvegarde", () => {
    const s = suggestionsPourRoute("/sauvegarde");
    expect(s.some((q) => q.includes("Google Drive"))).toBe(true);
  });

  it("revient aux suggestions par défaut sur le tableau de bord", () => {
    const s = suggestionsPourRoute("/tableau");
    expect(s.length).toBe(4);
  });
});
