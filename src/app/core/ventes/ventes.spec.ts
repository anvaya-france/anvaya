import { FormArray } from "@angular/forms";

import { calculer } from "../calcul/calcul";
import { OPTIONS_TVA_SIMPLES, libelleTotalTva } from "../../shared/grille-lignes/grille-lignes.component";
import { GroupeLigne, coutTotal, creerLigne, memeTva, versLignesCalcul } from "../../shared/grille-lignes/lignes";
import { texteSuivi, tvaDeLigne, versGroupeLigne, versSaisieLignes } from "./lignes-vente";
import {
  EtatAffiche,
  INFO_ETAT,
  INFO_LIVRAISON,
  INFO_TYPE_DOCUMENT,
  LigneVente,
  SuiviLigne,
  badgeCircuit,
  libelleEtat,
  libelleNature,
  rappelPlateforme,
  transmissionObligatoire,
} from "./ventes.model";
import { montantsSituation } from "../../shared/ventes/tableau-situation";

const options = [
  { id: 1, taux: 2000, libelle: "TVA 20 %" },
  { id: 2, taux: 1000, libelle: "TVA 10 %" },
  { id: 5, taux: 0, libelle: "Autoliquidation (sous-traitance BTP)" },
  { id: 6, taux: 0, libelle: "Exonérée" },
];

describe("lignes des documents de vente", () => {
  it("convertit la grille en unités entières, avec l'identifiant du taux", () => {
    const lignes = new FormArray<GroupeLigne>([
      creerLigne("titre", { id: 1, taux: 2000 }, { designation: " Cuisine ", quantite: "3" }),
      creerLigne("article", { id: 2, taux: 1000 }, {
        code: "MO-POSE",
        designation: "Pose",
        quantite: "8",
        unite: "h",
        prixUnitaire: "55,5",
        remise: "5",
        meta: { id: 41, articleId: 7, nature: "main_oeuvre", coutUnitaire: 340_000 },
      }),
      creerLigne("libre", { id: 5, taux: 0 }, { designation: "Déplacement", prixUnitaire: "abc" }),
    ]);
    const saisie = versSaisieLignes(lignes.getRawValue());
    expect(saisie[0]).toMatchObject({ type: "titre", designation: "Cuisine", quantite: 0, tauxTvaId: null, code: null });
    expect(saisie[1]).toEqual({
      id: 41,
      type: "article",
      articleId: 7,
      code: "MO-POSE",
      designation: "Pose",
      description: null,
      unite: "h",
      nature: "main_oeuvre",
      quantite: 8000,
      prixUnitaire: 555_000,
      remise: 500,
      tauxTvaId: 2,
      coutUnitaire: 340_000,
      avancement: null,
      configuration: null,
    });
    expect(saisie[2]).toMatchObject({ articleId: null, nature: null, quantite: 1000, prixUnitaire: 0, tauxTvaId: 5, configuration: null });
    expect(coutTotal(lignes.getRawValue())).toBe(27_200);
  });

  it("compte le coût d'une ligne de situation au prorata de son montant, comme en Rust", () => {
    // 10 u × 1 000 €, coût 600 €/u ; situation à 30 % : 3 000 € facturés, 1 800 € de coût.
    const ligne = creerLigne("article", { id: 2, taux: 2000 }, { quantite: "10", prixUnitaire: "1000", meta: { coutUnitaire: 6_000_000, montant: 300_000 } });
    expect(coutTotal([ligne.getRawValue()])).toBe(180_000);
  });

  it("relit une ligne enregistrée dans la grille", () => {
    const ligne: LigneVente = {
      id: 9,
      type: "article",
      articleId: 3,
      code: "SER-ENC",
      designation: "Serrure",
      description: "Encastrée, 3 points",
      unite: "u",
      nature: "fourniture",
      quantite: 2500,
      prixUnitaire: 123_456,
      remise: 0,
      tauxTvaId: 2,
      tauxTva: 1000,
      coutUnitaire: null,
      montant: null,
      tva: null,
      avancement: null,
      totalHt: 3_086,
      ligneSourceId: null,
      lignePiloteId: null,
      documentDeduitId: null,
      compteVente: null,
    };
    const groupe = versGroupeLigne(ligne, tvaDeLigne(options, 2, 1000));
    expect(groupe.getRawValue()).toMatchObject({ quantite: "2,5", prixUnitaire: "12,3456", remise: "", description: "Encastrée, 3 points" });
    expect(groupe.controls.meta.value.id).toBe(9);
    expect(versSaisieLignes([groupe.getRawValue()])[0]).toMatchObject({ id: 9, quantite: 2500, prixUnitaire: 123_456, tauxTvaId: 2 });
    expect(calculer(versLignesCalcul([groupe.getRawValue()])).totalHt).toBe(3_086);
  });

  it("garde séparés deux taux à 0 % et nomme les taux dans les totaux", () => {
    const valeurs = [
      creerLigne("libre", { id: 5, taux: 0 }, { prixUnitaire: "100" }).getRawValue(),
      creerLigne("libre", { id: 6, taux: 0 }, { prixUnitaire: "50" }).getRawValue(),
    ];
    expect(calculer(versLignesCalcul(valeurs)).taux.map((t) => [t.cleTva, t.netHt])).toEqual([
      [5, 10_000],
      [6, 5_000],
    ]);
    expect(memeTva({ id: 5, taux: 0 }, { id: 6, taux: 0 })).toBe(false);
    expect(memeTva({ id: null, taux: 2000 }, OPTIONS_TVA_SIMPLES[0])).toBe(true);
    expect(tvaDeLigne(options, 99, 550)).toEqual({ id: 99, taux: 550 });
    expect(libelleTotalTva(2000, "TVA 20 %")).toBe("TVA 20 %");
    expect(libelleTotalTva(550, "5,5 %")).toBe("TVA 5,5 %");
    expect(libelleTotalTva(0, "Autoliquidation (sous-traitance BTP)")).toBe("Autoliquidation (sous-traitance BTP)");
    expect(libelleTotalTva(1000, null)).toBe("TVA 10 %");
  });

  it("a un libellé pour chaque état et chaque onglet de liste", () => {
    for (const info of Object.values(INFO_TYPE_DOCUMENT)) {
      for (const etat of info.etats) expect(INFO_ETAT[etat as EtatAffiche].libelle).toBeTruthy();
    }
    expect(INFO_ETAT.expire.libelle).toBe("Expiré");
    expect(INFO_TYPE_DOCUMENT.devis.etats).toEqual(["en_cours", "en_attente", "accepte", "refuse"]);
  });

  it("décrit le suivi des livraisons d'une ligne", () => {
    const suivi = (livre: number, enPreparation: number): SuiviLigne => ({
      ligneId: 1,
      commande: 3000,
      livre,
      enPreparation,
      reste: Math.max(3000 - livre, 0),
      disponible: 3000 - livre - enPreparation,
      livrable: true,
    });
    expect(texteSuivi("commande_client", suivi(2000, 0), 3000, false)).toBe("Cdé 3 · livré 2 · reste 1");
    expect(texteSuivi("commande_client", suivi(1000, 1500), 3000, false)).toBe("Cdé 3 · livré 1 · en préparation 1,5 · reste 2");
    // Bon en préparation de 1 porte : 2 déjà livrées ailleurs, il peut aller jusqu'à 1.
    expect(texteSuivi("bon_livraison", suivi(2000, 1000), 1000, true)).toBe("Cdé 3 · déjà livré 2 · maximum 1");
    // Bon validé de 1 porte : sa quantité est comprise dans « livré ».
    expect(texteSuivi("bon_livraison", suivi(3000, 0), 1000, false)).toBe("Cdé 3 · déjà livré 2");
  });

  it("accorde les libellés selon le type de document", () => {
    // Phrases entières, accordées au type (docs/i18n.md).
    expect(INFO_TYPE_DOCUMENT.commande_client.textes.enregistre("C-1")).toBe("Commande C-1 enregistrée.");
    expect(INFO_TYPE_DOCUMENT.bon_livraison.textes.enregistre("BL-1")).toBe("Bon de livraison BL-1 enregistré.");
    expect(INFO_TYPE_DOCUMENT.facture.textes.copieCreee("F-2", "F-1")).toBe("F-2 créée à partir de F-1.");
    expect(INFO_TYPE_DOCUMENT.devis.textes.creerPremier).toBe("Créer mon premier devis");
    expect(INFO_TYPE_DOCUMENT.facture.textes.tous).toBe("Toutes");
    expect(INFO_TYPE_DOCUMENT.commande_client.modifier).toBe("Modifier la commande");
    expect(INFO_TYPE_DOCUMENT.commande_client.aucun).toBe("Aucune commande");
    expect(INFO_LIVRAISON.partielle.libelle).toBe("Livraison partielle");
    expect(Object.keys(INFO_LIVRAISON)).toEqual(["aucune", "partielle", "complete", "sans_objet"]);
  });

  it("affiche le circuit de la facture électronique", () => {
    expect(badgeCircuit(null, null)).toBeNull();
    // Brouillon à une entreprise : facture électronique, sans état auprès de la plateforme.
    expect(badgeCircuit("b2b", null)).toMatchObject({ libelle: "Facture électronique", icone: "file-check" });
    // Émise et pas encore transmise : ambre.
    const aTransmettre = badgeCircuit("b2g", "non_transmise");
    expect(aTransmettre?.libelle).toBe("Facture électronique à transmettre");
    expect(aTransmettre?.badge).toContain("amber");
    expect(badgeCircuit("b2b", "acceptee")?.badge).toContain("sky");
    // Particulier, étranger : e-reporting.
    expect(badgeCircuit("b2c", null)).toMatchObject({ libelle: "E-reporting", icone: "landmark" });
    expect(badgeCircuit("international", null)?.aide).toContain("hors de France");
    // À transmettre : ambre seulement quand c'est obligatoire ; avoir interne en gris.
    expect(badgeCircuit("b2b", "non_transmise", "2026-12-14")?.badge).toContain("sky");
    expect(badgeCircuit("b2b", "non_transmise", "2027-09-01")?.badge).toContain("amber");
    expect(badgeCircuit("b2b", "avoir_interne", "2026-12-14")).toMatchObject({ libelle: "Avoir interne" });
  });

  it("dit quand la transmission par la plateforme est obligatoire", () => {
    expect(transmissionObligatoire("b2b", "2027-08-31")).toBe(false);
    expect(transmissionObligatoire("b2b", "2027-09-01")).toBe(true);
    expect(transmissionObligatoire("b2g", "2020-01-02")).toBe(true);
  });

  it("rappelle la plateforme sur une facture émise", () => {
    const f = { type: "facture" as const, circuit: "b2b" as const, plateforme: "non_transmise" as const, annulee: false, date: "2026-12-14" };
    // Avant l'obligation : information, transmission possible.
    expect(rappelPlateforme(f)).toMatchObject({ ton: "info", actions: ["transmettre"] });
    expect(rappelPlateforme({ ...f, date: "2027-10-01" })).toMatchObject({ ton: "ambre", actions: ["transmettre"] });
    expect(rappelPlateforme({ ...f, circuit: "b2g" })?.texte).toContain("organisme public");
    // En cours, acceptée, particulier : rien.
    expect(rappelPlateforme({ ...f, plateforme: "en_cours" })).toBeNull();
    expect(rappelPlateforme({ ...f, plateforme: "acceptee" })).toBeNull();
    expect(rappelPlateforme({ ...f, circuit: "b2c", plateforme: null })).toBeNull();
    // Refusée : l'avoir interne ; une fois annulée, la facture corrigée.
    const refusee = rappelPlateforme({ ...f, plateforme: "refusee" });
    expect(refusee).toMatchObject({ ton: "rose", actions: ["avoir"] });
    expect(refusee?.texte).toContain("refusée par le client");
    expect(rappelPlateforme({ ...f, plateforme: "rejetee", annulee: true })).toMatchObject({ ton: "rose", actions: ["refacturer"] });
    expect(rappelPlateforme({ ...f, type: "avoir", plateforme: "rejetee" })?.texte).toContain("Avoir rejeté par la plateforme");
    expect(rappelPlateforme({ ...f, type: "avoir", plateforme: "avoir_interne" })).toMatchObject({ ton: "gris", actions: [] });
  });

  it("calcule une ligne de situation comme le serveur", () => {
    const suivi = { ligneId: 1, reference: 108_500, quantiteReference: 1000, montantDeja: 36_163, quantiteDeja: 0, avancementPrecedent: 3333, quantiteMax: 1000, montantMax: 72_337 };
    expect(montantsSituation(suivi, "66,67")).toEqual({ avancement: 6667, cumul: 72_337, periode: 36_174, baisse: false });
    expect(montantsSituation(suivi, "20").baisse).toBe(true);
    expect(montantsSituation(suivi, "100").periode).toBe(72_337);
  });

  it("nomme les factures et leurs états", () => {
    expect(libelleNature("situation", 2)).toBe("Situation n° 2");
    expect(libelleNature("standard")).toBe("");
    expect(libelleEtat("emis", "facture")).toBe("Émise");
    expect(libelleEtat("emis", "avoir")).toBe("Émis");
    expect(libelleEtat("annulee", "facture")).toBe("Annulée");
  });
});
