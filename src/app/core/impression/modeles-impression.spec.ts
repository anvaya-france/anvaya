import { describe, expect, it } from "vitest";

import { REGLAGES_STANDARD, TITRES_ORIGINE, TYPES_MODELE, colonnesImposees, origineModele } from "./modeles-impression";

describe("modèles d'impression", () => {
  it("impose les colonnes obligatoires sur les factures et les avoirs seulement", () => {
    expect(colonnesImposees("facture")).toBe(true);
    expect(colonnesImposees("avoir")).toBe(true);
    for (const t of ["devis", "commande_client", "bon_livraison", "commande_fournisseur", null]) {
      expect(colonnesImposees(t)).toBe(false);
    }
  });

  it("dit d'où vient le modèle d'un document", () => {
    expect(origineModele("document", "devis")).toBe("choisi sur ce document");
    expect(origineModele("client", "devis")).toBe("celui du client");
    expect(origineModele("fournisseur", "commande_fournisseur")).toBe("celui du fournisseur");
    expect(origineModele("defaut", "devis")).toBe("défaut des devis");
    expect(origineModele("defaut", "bon_livraison")).toBe("défaut des bons de livraison");
    expect(origineModele("standard", "facture")).toBe("aucun autre choisi");
  });

  it("« Standard » garde la mise en page d'origine", () => {
    expect(REGLAGES_STANDARD.couleur).toBeNull();
    expect(Object.values(REGLAGES_STANDARD.colonnes).every(Boolean)).toBe(true);
    expect(REGLAGES_STANDARD.titres).toEqual({});
    // Bloc de paiement d'origine : les lignes à filet, sans QR code ni mentions déplacées.
    expect([REGLAGES_STANDARD.paiement, REGLAGES_STANDARD.paiementQr, REGLAGES_STANDARD.paiementMentions]).toEqual(["filet", false, false]);
    expect(TITRES_ORIGINE.prix).toBe("PU HT");
    expect(TYPES_MODELE.map((t) => t.type)).toHaveLength(8);
  });
});
