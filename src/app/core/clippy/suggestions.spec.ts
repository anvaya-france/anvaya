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

  it("propose des suggestions d'achat sur les commandes fournisseurs, pas celles des ventes", () => {
    expect(suggestionsPourRoute("/commandes-fournisseurs/4")[0]).toContain("fournisseurs");
    expect(suggestionsPourRoute("/demandes-prix").some((q) => q.includes("demande de prix"))).toBe(true);
    expect(suggestionsPourRoute("/devis/3").some((q) => q.includes("aux fournisseurs"))).toBe(true);
    expect(suggestionsPourRoute("/elements-a-recevoir")[0]).toContain("réceptionner");
    expect(suggestionsPourRoute("/factures-fournisseurs/3")[0]).toContain("facture fournisseur");
    expect(suggestionsPourRoute("/factures-fournisseurs-a-payer").some((q) => q.includes("virement SEPA"))).toBe(true);
    expect(suggestionsPourRoute("/factures-recues/2")[0]).toContain("facture reçue");
    expect(suggestionsPourRoute("/ecritures/3")[0]).toContain("écritures comptables");
    expect(suggestionsPourRoute("/ecritures/nouvelle")[0]).toContain("opérations diverses");
    expect(suggestionsPourRoute("/ecritures/3/modifier")[0]).toContain("opérations diverses");
    expect(suggestionsPourRoute("/grand-livre")[0]).toContain("grand livre");
    expect(suggestionsPourRoute("/lettrage?compte=411")[0]).toContain("lettrée");
    expect(suggestionsPourRoute("/validation-ecritures")[0]).toContain("valide");
    expect(suggestionsPourRoute("/rapprochement?banque=2")[0]).toContain("relevé bancaire");
    expect(suggestionsPourRoute("/exports-comptables")[0]).toContain("FEC");
    expect(suggestionsPourRoute("/balance-agee")[0]).not.toContain("grand livre");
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

  it("propose des suggestions sur Paramètres › Sociétés", () => {
    const s = suggestionsPourRoute("/societes");
    expect(s.some((q) => q.includes("société"))).toBe(true);
  });

  it("revient aux suggestions par défaut sur le tableau de bord", () => {
    const s = suggestionsPourRoute("/tableau");
    expect(s.length).toBe(4);
  });
});
