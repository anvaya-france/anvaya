import { creerLigne } from "../../shared/grille-lignes/lignes";
import { INFO_TYPE_ACHAT, LigneAchat, SuiviLigneAchat, arrondirAuConditionnement, libelleEtatAchat, repartirPaiement, texteLienAchat, texteSuiviAchat } from "./achats.model";
import { versGroupesAchat, versSaisieLignesAchat } from "./lignes-achat";

const tva = { id: 2, taux: 2000 };

function ligne(id: number, valeurs: Partial<LigneAchat> = {}): LigneAchat {
  return {
    id,
    type: "article",
    articleId: 7,
    code: "REF-7",
    designation: "Panneau chêne",
    description: null,
    unite: "m²",
    nature: "fourniture",
    quantite: 2_500,
    prixUnitaire: 123_456,
    remise: 500,
    tauxTvaId: 2,
    tauxTva: 2000,
    montant: null,
    totalHt: 29_322,
    compteAchat: null,
    ligneSourceId: null,
    lignePiloteId: null,
    ligneVenteId: 41,
    ...valeurs,
  };
}

describe("achats", () => {
  it("arrondit la quantité au conditionnement supérieur", () => {
    expect(arrondirAuConditionnement(21_600, 2_000)).toBe(22_000);
    expect(arrondirAuConditionnement(22_000, 2_000)).toBe(22_000);
    expect(arrondirAuConditionnement(5_000, null)).toBe(5_000);
    expect(arrondirAuConditionnement(5_000, 0)).toBe(5_000);
  });

  it("relit une ligne enregistrée et la renvoie à l'identique", () => {
    const [groupe] = versGroupesAchat([ligne(9)], () => tva);
    const v = groupe.getRawValue();
    expect(v).toMatchObject({ code: "REF-7", quantite: "2,5", prixUnitaire: "12,3456", remise: "5", unite: "m²" });
    expect(versSaisieLignesAchat([v])[0]).toEqual({
      id: 9,
      type: "article",
      articleId: 7,
      code: "REF-7",
      designation: "Panneau chêne",
      description: null,
      unite: "m²",
      nature: "fourniture",
      quantite: 2_500,
      prixUnitaire: 123_456,
      remise: 500,
      tauxTvaId: 2,
      montant: null,
      compteAchat: null,
    });
  });

  it("ne chiffre ni les titres ni les textes", () => {
    const titre = creerLigne("titre", tva, { designation: " Bois ", code: "X", quantite: "3", prixUnitaire: "4" }).getRawValue();
    expect(versSaisieLignesAchat([titre])[0]).toMatchObject({ designation: "Bois", code: null, quantite: 0, prixUnitaire: 0, tauxTvaId: null, articleId: null });
  });

  it("garde le montant d'une ligne saisie au montant", () => {
    const [groupe] = versGroupesAchat([ligne(3, { type: "libre", articleId: null, montant: 4_500, quantite: 1_000, prixUnitaire: 0 })], () => tva);
    const v = groupe.getRawValue();
    expect(v.quantite).toBe("");
    expect(versSaisieLignesAchat([v])[0]).toMatchObject({ id: 3, articleId: null, montant: 4_500 });
  });

  it("dit ce qui est commandé, reçu et restant (7B)", () => {
    const s: SuiviLigneAchat = { ligneId: 1, commande: 4_000, recu: 2_000, enPreparation: 1_500, reste: 2_000, disponible: 500, recevable: true, facture: 0 };
    expect(texteSuiviAchat(s, 4_000, false, false)).toBe("Cdé 4 · reçu 2 · en préparation 1,5 · reste 2");
    // Sur une réception en brouillon : ce que les autres réceptions ont déjà reçu.
    expect(texteSuiviAchat(s, 1_500, true, false)).toBe("Cdé 4 · déjà reçu 2 · reste 2");
    // Validée, elle compte dans le reçu : elle n'est pas « déjà reçue » par ailleurs.
    expect(texteSuiviAchat({ ...s, recu: 3_500, enPreparation: 0 }, 1_500, true, true)).toBe("Cdé 4 · déjà reçu 2 · reste 2");
  });

  it("déduit les avoirs d'abord, le paiement solde le reste (7D)", () => {
    const r = repartirPaiement(
      [
        { echeanceId: 1, montant: 120_000 },
        { echeanceId: 2, montant: 30_000 },
      ],
      [
        { avoirId: 7, libre: 12_000 },
        { avoirId: 8, libre: 120_000 },
      ],
    );
    expect(r.avoirs).toEqual([
      { avoirId: 7, echeanceId: 1, montant: 12_000 },
      { avoirId: 8, echeanceId: 1, montant: 108_000 },
      { avoirId: 8, echeanceId: 2, montant: 12_000 },
    ]);
    expect(r.affectations).toEqual([{ echeanceId: 2, montant: 18_000 }]);
    expect(r.montant).toBe(18_000);
    expect(repartirPaiement([{ echeanceId: 1, montant: 5_000 }], []).montant).toBe(5_000);
  });

  it("accorde l'état selon le document", () => {
    expect(libelleEtatAchat("envoyee", "demande_prix")).toBe("Envoyée");
    expect(libelleEtatAchat("enregistree", "avoir_fournisseur")).toBe("Enregistré");
    expect(libelleEtatAchat("valide", "bon_reception")).toBe("Validé");
    expect(libelleEtatAchat("envoyee", "commande_fournisseur")).toBe("Envoyée");
    expect(libelleEtatAchat("brouillon", "avoir_fournisseur")).toBe("Brouillon");
    expect(INFO_TYPE_ACHAT.commande_fournisseur.route).toBe("/commandes-fournisseurs");
  });

  it("accorde les liens au document affiché", () => {
    expect(texteLienAchat("bon_reception", "source", "commande_fournisseur")).toBe("Issu de commande fournisseur");
    expect(texteLienAchat("facture_fournisseur", "source", "bon_reception")).toBe("Issue de réception");
    expect(texteLienAchat("commande_fournisseur", "suite", "bon_reception")).toBe("Suite : réception");
    expect(INFO_TYPE_ACHAT.avoir_fournisseur.textes.supprime("AF-1")).toBe("AF-1 supprimé.");
    expect(INFO_TYPE_ACHAT.demande_prix.textes.rouvert).toBe("Rouverte : elle se modifie de nouveau.");
  });
});
