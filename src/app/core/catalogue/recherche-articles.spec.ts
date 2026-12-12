import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { lignesDeCalcul, creerComposant } from "../../shared/catalogue/composition";
import { ArticleResume, ComposantDetail } from "./catalogue.model";
import { ArticleProposable } from "./catalogues-fournisseurs.model";
import { DELAI_FOURNISSEURS, RechercheFournisseurs, depuisComposant, depuisProposable, fusionnerResultats } from "./recherche-articles";

const propre = (id: number, code: string): ArticleResume => ({
  id,
  code,
  designation: code,
  nature: "fourniture",
  familleId: null,
  famille: null,
  unite: "u",
  tauxTva: 2000,
  cout: 0,
  prixVente: 0,
  marge: { montant: 0, tauxMarge: null, tauxMarque: null },
  modePrix: "fixe",
  fournisseurPrincipal: null,
  codeBarre: null,
  statut: "actif",
  creeLe: "",
});

const proposable = (id: number, code: string, catalogueId: number, catalogue: string, extra: Partial<ArticleProposable> = {}): ArticleProposable => ({
  id,
  code,
  designation: `Article ${code}`,
  unite: "m³",
  catalogueId,
  catalogue,
  prixVente: 17_482_500,
  cout: 12_950_000,
  surDemande: false,
  tauxTva: 1000,
  nature: "fourniture",
  ...extra,
});

describe("recherche d'articles avec les catalogues fournisseurs", () => {
  it("met « Mes articles » d'abord, puis un groupe par catalogue dans l'ordre du serveur", () => {
    const options = fusionnerResultats(
      [propre(1, "CHE-PLAN")],
      [
        proposable(10, "CHE-27-SEC", 2, "Scierie du Jura"),
        proposable(20, "CHE-27-SEC-L", 3, "Bois de l'Est"),
        proposable(11, "PLA-SUR", 2, "Scierie du Jura"),
      ],
    );
    // Ordre affiché, qui est aussi celui du clavier : le second article du Jura rejoint son groupe.
    expect(options.map((o) => [o.groupe, o.article.code, o.entete])).toEqual([
      [null, "CHE-PLAN", false],
      ["Scierie du Jura", "CHE-27-SEC", true],
      ["Scierie du Jura", "PLA-SUR", false],
      ["Bois de l'Est", "CHE-27-SEC-L", true],
    ]);
    expect(options[1].article).toMatchObject({ catalogueId: 2, catalogue: "Scierie du Jura", nature: "fourniture", tauxTva: 1000 });
    expect(fusionnerResultats([propre(1, "A")], [])).toEqual([{ article: propre(1, "A"), groupe: null, entete: false }]);
  });

  it("convertit les articles fournisseurs pour les listes et les calculs", () => {
    const a = depuisProposable(proposable(10, "CHE", 2, "Jura", { tauxTva: null, surDemande: true, prixVente: 0, cout: 0 }));
    expect([a.tauxTva, a.surDemande, a.statut]).toEqual([-1, true, "actif"]);
    expect(depuisProposable(proposable(10, "CHE", 2, "Jura")).marge).toEqual({ montant: 4_532_500, tauxMarge: 3500, tauxMarque: 2593 });
    const composant: ComposantDetail = {
      articleId: 10,
      quantite: 500,
      perte: 0,
      code: "CHE-27-SEC",
      designation: "Chêne",
      unite: "m³",
      nature: "fourniture",
      statut: "archive",
      coutUnitaire: 12_950_000,
      prixUnitaire: 17_482_500,
      cout: 6_475_000,
      prix: 8_741_250,
      catalogueId: 2,
      catalogue: "Scierie du Jura",
    };
    expect(depuisComposant(composant)).toMatchObject({ id: 10, unite: "m³", cout: 12_950_000, prixVente: 17_482_500, statut: "archive" });
    expect(depuisComposant({ ...composant, catalogueId: undefined, catalogue: undefined })).toBeNull();
    // Un composant fournisseur connu se chiffre en direct dans la composition.
    const lignes = lignesDeCalcul([creerComposant({ articleId: 10, quantite: 500 }).getRawValue()], [propre(1, "MO"), depuisComposant(composant)!]);
    expect(lignes).toEqual([{ cout: 12_950_000, prix: 17_482_500, quantite: 500, perte: 0, surDemande: false }]);
  });

  describe("recherche différée", () => {
    beforeEach(() => vi.useFakeTimers());
    afterEach(() => vi.useRealTimers());

    it("attend 3 caractères et une pause, et ne garde que la dernière réponse", async () => {
      const appels: string[] = [];
      const reponses = new Map<string, (a: ArticleProposable[]) => void>();
      const r = new RechercheFournisseurs(
        (texte) =>
          new Promise((resoudre) => {
            appels.push(texte);
            reponses.set(texte, resoudre);
          }),
      );
      r.demander("0|ch", "ch");
      await vi.advanceTimersByTimeAsync(DELAI_FOURNISSEURS);
      expect(appels).toEqual([]);
      // Frappe rapide : une seule demande, pour le dernier texte.
      r.demander("0|che", "che");
      await vi.advanceTimersByTimeAsync(100);
      r.demander("0|chen", " chen ");
      await vi.advanceTimersByTimeAsync(DELAI_FOURNISSEURS);
      expect(appels).toEqual(["chen"]);
      // Une demande plus récente part avant la réponse : la réponse dépassée est ignorée.
      r.demander("0|chene", "chene");
      await vi.advanceTimersByTimeAsync(DELAI_FOURNISSEURS);
      reponses.get("chen")!([proposable(1, "VIEUX", 2, "Jura")]);
      await vi.advanceTimersByTimeAsync(0);
      expect(r.pour("0|chen")).toEqual([]);
      reponses.get("chene")!([proposable(10, "CHE-27-SEC", 2, "Jura")]);
      await vi.advanceTimersByTimeAsync(0);
      expect(r.pour("0|chene").map((a) => a.code)).toEqual(["CHE-27-SEC"]);
      expect(r.pour("1|chene"), "autre ligne").toEqual([]);
      r.annuler();
      expect(r.pour("0|chene")).toEqual([]);
    });

    it("ignore une recherche en erreur", async () => {
      const r = new RechercheFournisseurs(() => Promise.reject(new Error("hors Tauri")));
      r.demander("chene", "chene");
      await vi.advanceTimersByTimeAsync(DELAI_FOURNISSEURS + 1);
      expect(r.pour("chene")).toEqual([]);
    });
  });
});
