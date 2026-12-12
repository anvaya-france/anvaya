import { describe, expect, it } from "vitest";

import type { CompteursImport, PrixFournisseur, ReglagesImport } from "./catalogues-fournisseurs.model";
import { alerteArchivage, champsManquants, choisirColonne, libelleCalcul, libelleOrigineRemise, pagination, pourcent } from "./import.logique";

const compteurs = (archives: number, actifsAvant: number): CompteursImport => ({
  lignes: 0,
  crees: 0,
  modifies: 0,
  inchanges: 0,
  reactives: 0,
  archives,
  arretes: 0,
  famillesCreees: 0,
  sansPrix: 0,
  prixArrondis: 0,
  erreurs: 0,
  avertissements: 0,
  actifsAvant,
});

describe("import des catalogues fournisseurs", () => {
  it("signale les champs obligatoires sans colonne et choisit une colonne", () => {
    const r: ReglagesImport = { lecture: {}, colonnes: { reference: ["Réf"] }, unites: {}, tva: {}, uniteDefaut: null };
    expect(champsManquants(r.colonnes)).toEqual(["Désignation", "Prix public HT"]);
    const avec = choisirColonne(choisirColonne(r, "designation", "Libellé"), "prix", "Tarif");
    expect(champsManquants(avec.colonnes)).toEqual([]);
    expect(choisirColonne(avec, "prix", null).colonnes.prix).toBeUndefined();
    expect(r.colonnes.designation).toBeUndefined();
  });

  it("alerte quand plus de la moitié des articles seraient archivés", () => {
    expect(alerteArchivage(compteurs(6, 10))).toBe(true);
    expect(alerteArchivage(compteurs(5, 10))).toBe(false);
    expect(alerteArchivage(compteurs(3, 0))).toBe(false);
  });

  it("met en forme la pagination, les pourcentages et le calcul du prix", () => {
    expect(pagination(3, 50, 20000).replace(/\u202f|\u00a0/g, " ")).toBe("151–200 sur 20 000");
    expect(pagination(0, 50, 0)).toBe("Aucun article");
    expect(pourcent(3000)).toBe("30 %");
    expect(pourcent(1250)).toBe("12,5 %");
    expect(libelleOrigineRemise({ type: "famille", id: 1, chemin: "Bois › Feuillus" })).toBe("famille « Bois › Feuillus »");
    const prix = { surDemande: false, mode: "coefficient", coefficient: 1350, familleLiee: { id: 1, chemin: "Bois massif", depuis: null } } as PrixFournisseur;
    expect(libelleCalcul(prix)).toBe("coût × 1,35 (famille liée « Bois massif »)");
    expect(libelleCalcul({ ...prix, mode: "fixe" })).toBe("prix public");
    expect(libelleCalcul({ ...prix, surDemande: true })).toContain("sur demande");
  });
});
