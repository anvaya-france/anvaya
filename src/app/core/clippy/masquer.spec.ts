import { describe, expect, it } from "vitest";

import { libelleFiche, masquerRoute, masquerTexte } from "./masquer";

describe("masquage de ce qui part chez Gemini", () => {
  it("désigne une fiche par son type", () => {
    expect(libelleFiche("/clients/12")).toBe("Fiche client");
    expect(libelleFiche("/factures/7?onglet=reglements")).toBe("Facture");
    expect(libelleFiche("/configurateur/modeles/3")).toBe("Modèle de configuration");
    expect(libelleFiche("/commandes-fournisseurs/4/modifier")).toBe("Commande fournisseur");
    expect(libelleFiche("/receptions/2")).toBe("Bon de réception");
    expect(libelleFiche("/factures-fournisseurs/9")).toBe("Facture fournisseur");
    expect(libelleFiche("/factures-recues/4")).toBe("Facture reçue");
    expect(libelleFiche("/ecritures/7")).toBe("Écriture comptable");
    expect(libelleFiche("/consultation-compte?client=3&du=2026-01-01")).toBe("Consultation de compte");
    expect(libelleFiche("/ecritures/nouvelle")).toBeNull();
    expect(libelleFiche("/paiements-fournisseurs/nouveau")).toBeNull();
    expect(libelleFiche("/virements-sepa/3")).toBe("Virement SEPA");
    expect(libelleFiche("/inconnu/5/modifier")).toBe("Fiche");
    expect(libelleFiche("/clients/nouveau")).toBeNull();
    expect(libelleFiche(null)).toBeNull();
  });

  it("remplace montants, emails, téléphones, IBAN et numéros longs", () => {
    expect(masquerTexte("Total 1 234,56 € TTC")).toBe("Total [montant] TTC");
    expect(masquerTexte("-50,00 €")).toBe("[montant]");
    // Montants anglais (en-GB) et espagnols (es-ES), formatés par Intl.
    expect(masquerTexte("Total €1,234.56 inc. VAT")).toBe("Total [montant] inc. VAT");
    expect(masquerTexte("-€50.00")).toBe("[montant]");
    expect(masquerTexte("€12345.00, 3 lines")).toBe("[montant], 3 lines");
    expect(masquerTexte("Total 1234,56 € IVA incl.")).toBe("Total [montant] IVA incl.");
    expect(masquerTexte("12.345,67 €")).toBe("[montant]");
    expect(masquerTexte("Écrire à compta@hotel-du-lac.fr")).toBe("Écrire à [email]");
    expect(masquerTexte("Tél. 04 78 00 00 00 ou +33 6 12 34 56 78")).toBe("Tél. [téléphone] ou [téléphone]");
    expect(masquerTexte("IBAN FR76 3000 6000 0112 3456 7890 189")).toBe("IBAN [IBAN]");
    expect(masquerTexte("SIRET 732 829 320 00074")).toBe("SIRET [numéro]");
    expect(masquerTexte("SIREN 732829320")).toBe("SIREN [numéro]");
  });

  it("garde les numéros de pièces, les dates et les petits nombres", () => {
    expect(masquerTexte("Facture FA2026-00007 du 13/12/2026, 3 lignes")).toBe("Facture FA2026-00007 du 13/12/2026, 3 lignes");
    expect(masquerTexte("Étape 2 sur 5")).toBe("Étape 2 sur 5");
  });

  it("masque les liens mail et téléphone", () => {
    expect(masquerRoute("mailto:jean@dupont.fr")).toBe("[email]");
    expect(masquerRoute("tel:0612345678")).toBe("[téléphone]");
    expect(masquerRoute("/clients/12")).toBe("/clients/12");
  });
});
