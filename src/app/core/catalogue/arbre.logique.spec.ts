import { FamilleArticle } from "./catalogue.model";
import { chemin, compterParFamille, construireArbre, descendants, optionsIndentees } from "./arbre.logique";

const f = (id: number, nom: string, parentId: number | null = null): FamilleArticle => ({
  id,
  parentId,
  code: null,
  nom,
  modePrix: null,
  compteVente: null,
  compteAchat: null,
  tauxTvaId: null,
  coefficient: null,
  actif: true,
  ordre: id,
  articles: 0,
  enfants: 0,
});

const familles = [f(1, "Bois massif"), f(2, "Chêne", 1), f(3, "Rouvre", 2), f(4, "Panneaux"), f(5, "Hêtre", 1)];

describe("arborescence des familles", () => {
  it("construit l'arbre et additionne les articles des sous-familles", () => {
    const nombres = compterParFamille([{ familleId: 2 }, { familleId: 3 }, { familleId: 3 }, { familleId: 4 }, { familleId: null }]);
    const arbre = construireArbre(familles, nombres);
    expect(arbre.map((n) => [n.famille.nom, n.total])).toEqual([
      ["Bois massif", 3],
      ["Panneaux", 1],
    ]);
    expect(arbre[0].enfants.map((n) => n.famille.nom)).toEqual(["Chêne", "Hêtre"]);
    expect(arbre[0].enfants[0].enfants[0].niveau).toBe(2);
  });

  it("trouve les descendants et le chemin", () => {
    expect([...descendants(familles, 1)].sort()).toEqual([1, 2, 3, 5]);
    expect(chemin(familles, 3)).toBe("Bois massif › Chêne › Rouvre");
    expect(chemin(familles, null)).toBe("");
  });

  it("propose des options indentées, sans la famille modifiée ni ses sous-familles", () => {
    expect(optionsIndentees(familles).map((o) => o.libelle)).toEqual(["Bois massif", "— Chêne", "— — Rouvre", "— Hêtre", "Panneaux"]);
    expect(optionsIndentees(familles, 2).map((o) => o.id)).toEqual([1, 5, 4]);
  });

  it("résiste à une boucle de parents", () => {
    const boucle = [f(1, "A", 2), f(2, "B", 1)];
    expect(construireArbre(boucle)).toEqual([]);
    expect(chemin(boucle, 1)).toBe("B › A");
  });

  it("lit des familles minimales (catalogue fournisseur) et reste linéaire sur des milliers de familles", () => {
    const minimales = Array.from({ length: 5000 }, (_, i) => ({ id: i + 1, parentId: i === 0 ? null : Math.floor(i / 3) + 1, nom: `F${i + 1}`, actif: true }));
    const debut = performance.now();
    const arbre = construireArbre(minimales);
    expect(performance.now() - debut).toBeLessThan(500);
    expect(arbre).toHaveLength(1);
    expect(descendants(minimales, 1).size).toBe(5000);
    expect(chemin(minimales, 5)).toBe("F1 › F2 › F5");
  });
});
