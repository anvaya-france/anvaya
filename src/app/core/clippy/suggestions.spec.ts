import { describe, expect, it } from "vitest";

import { suggestionsPourRoute } from "./suggestions";

describe("suggestionsPourRoute", () => {
  it("propose des suggestions Super PDP sur une fiche facture", () => {
    const s = suggestionsPourRoute("/factures/42");
    expect(s.length).toBe(4);
    expect(s.some((q) => q.includes("Super PDP"))).toBe(true);
    expect(s.some((q) => q.includes("Factur-X"))).toBe(true);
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
