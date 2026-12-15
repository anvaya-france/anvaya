import { describe, expect, it } from "vitest";

import { creerBareme, listeVersTexte, modeEffectif, reglagesFamille, texteVersListe, versSaisieBareme } from "./baremes";
import { FamilleArticle } from "./catalogue.model";

describe("nombres saisis dans un barème", () => {
  it("refuse une saisie illisible au lieu de l'ignorer (audit)", () => {
    const b = creerBareme("vente", { prix: 100_000 });
    b.controls.prixPour.setValue("1OO");
    b.controls.prixMin.setValue("abc");
    b.controls.priorite.setValue("2,5");
    expect([b.controls.prixPour.invalid, b.controls.prixMin.invalid, b.controls.priorite.invalid]).toEqual([true, true, true]);
    b.controls.prixPour.setValue("0");
    expect(b.controls.prixPour.invalid).toBe(true);
    b.controls.prixPour.setValue("100");
    expect(b.controls.prixPour.valid).toBe(true);
    // La valeur cachée (calcul par quantité) ne bloque pas.
    b.controls.valeur.setValue("abc");
    expect(b.controls.valeur.invalid).toBe(true);
    b.controls.calcul.setValue("paliers");
    expect(b.controls.valeur.valid).toBe(true);
  });

  it("ne bloque pas sur des paliers cachés, et contrôle une remise à 2 décimales", () => {
    const b = creerBareme("vente", { paliers: [{ quantiteMin: 10_000, prix: 90_000, remise: null }] });
    b.controls.paliers.at(0).controls.valeur.setValue("abc");
    expect(b.invalid).toBe(true);
    b.controls.calcul.setValue("prix");
    b.controls.valeur.setValue("12");
    expect(b.valid).toBe(true);
    expect(versSaisieBareme(b.getRawValue()).paliers).toEqual([]);
    b.controls.calcul.setValue("remise");
    b.controls.valeur.setValue("12,345");
    expect(b.controls.valeur.invalid).toBe(true);
    b.controls.valeur.setValue("12,34");
    expect(b.controls.valeur.valid).toBe(true);
  });
});

const famille = (id: number, parentId: number | null, autres: Partial<FamilleArticle> = {}): FamilleArticle => ({
  id,
  parentId,
  code: null,
  nom: `F${id}`,
  modePrix: null,
  compteVente: null,
  compteAchat: null,
  tauxTvaId: null,
  coefficient: null,
  actif: true,
  ordre: 0,
  articles: 0,
  enfants: 0,
  ...autres,
});

describe("barèmes du formulaire article", () => {
  it("relit une grille à conditions et formules et la renvoie à l'identique", () => {
    const lignes = [
      {
        prix: 1_450_000,
        remise: null,
        formule: null,
        priorite: 2,
        conditions: [
          { operande: "client.tarif", operateur: "dans" as const, valeur: '["Collectivités","Revendeurs"]', valeurMax: null },
          { operande: "quantite", operateur: "entre" as const, valeur: "2", valeurMax: "10" },
        ],
      },
      { prix: null, remise: 500, formule: null, priorite: 0, conditions: [{ operande: "'BOIS' IN article.familles", operateur: "egal" as const, valeur: "vrai", valeurMax: null }] },
      { prix: 1_800_000, remise: null, formule: "prix_base * 0.9", priorite: 0, conditions: [] },
    ];
    const f = creerBareme("vente", { id: 7, nom: "Grille", type: "public", prix: null, remise: null, prixPour: 1000, prixMin: null, debut: null, fin: null, priorite: 0, paliers: [], lignes });
    expect(f.controls.calcul.value).toBe("grille");
    const premiere = f.controls.lignes.at(0).getRawValue();
    expect(premiere.resultat).toBe("prix");
    expect(premiere.valeur).toBe("145");
    expect(premiere.conditions[0].valeur).toBe("Collectivités; Revendeurs");
    expect(f.controls.lignes.at(1).controls.resultat.value).toBe("remise");
    expect(f.controls.lignes.at(2).controls.resultat.value).toBe("formule");
    const s = versSaisieBareme(f.getRawValue());
    expect(s.paliers).toEqual([]);
    expect(s.lignes).toEqual(lignes);
  });

  it("convertit les listes « dans » entre l'écran et la base", () => {
    expect(texteVersListe(" a ;b;; c ")).toBe('["a","b","c"]');
    expect(listeVersTexte('["a","b"]')).toBe("a; b");
    expect(listeVersTexte("pas du json")).toBe("pas du json");
  });

  it("n'envoie que le résultat choisi pour une ligne de grille", () => {
    const f = creerBareme("vente");
    f.controls.calcul.setValue("grille");
    f.controls.lignes.push(
      creerBareme("vente", { lignes: [{ prix: 100_000, remise: null, formule: null, priorite: 0, conditions: [] }] }).controls.lignes.at(0),
    );
    const ligne = f.controls.lignes.at(0);
    ligne.controls.resultat.setValue("remise");
    ligne.controls.valeur.setValue("12,5");
    ligne.controls.formule.setValue("prix_base * 2");
    const s = versSaisieBareme(f.getRawValue());
    expect(s.lignes[0]).toMatchObject({ prix: null, remise: 1250, formule: null });
    expect(s.prix).toBeNull();
  });

  it("relit un barème à paliers et le renvoie à l'identique", () => {
    const f = creerBareme("vente", {
      id: 4,
      nom: "Par quantité",
      type: "public",
      prix: null,
      remise: null,
      prixPour: 1000,
      prixMin: 1_550_000,
      debut: null,
      fin: null,
      priorite: 0,
      paliers: [
        { quantiteMin: 2000, prix: 1_650_000, remise: null },
        { quantiteMin: 5000, prix: null, remise: 1500 },
      ],
    });
    expect(f.controls.calcul.value).toBe("paliers");
    expect(f.controls.paliers.at(0).getRawValue()).toEqual({ quantiteMin: "2", type: "prix", valeur: "165" });
    const s = versSaisieBareme(f.getRawValue());
    expect(s).toMatchObject({ id: 4, prix: null, remise: null, prixPour: null, prixMin: 1_550_000 });
    expect(s.paliers).toEqual([
      { quantiteMin: 2000, prix: 1_650_000, remise: null },
      { quantiteMin: 5000, prix: null, remise: 1500 },
    ]);
  });

  it("une promotion en % datée, un prix au cent", () => {
    const promo = creerBareme("vente");
    promo.patchValue({ nom: " Promo ", type: "promotion", calcul: "remise", valeur: "5", debut: "2026-06-01", fin: "2026-06-30" });
    expect(versSaisieBareme(promo.getRawValue())).toMatchObject({ nom: "Promo", type: "promotion", prix: null, remise: 500, paliers: [] });
    const cent = creerBareme("achat");
    cent.patchValue({ calcul: "prix", valeur: "12,5", prixPour: "100", priorite: "2" });
    expect(versSaisieBareme(cent.getRawValue())).toMatchObject({ sorte: "achat", prix: 125_000, prixPour: 100_000, priorite: 2 });
  });

  it("hérite des réglages de la famille la plus proche", () => {
    const familles = [
      famille(1, null, { modePrix: "coefficient", coefficient: 1350, tauxTvaId: 1 }),
      famille(2, 1, { coefficient: 1500 }),
      famille(3, 2),
    ];
    expect(reglagesFamille(familles, 3)).toEqual({ mode: "coefficient", coefficient: 1500, tauxTvaId: 1 });
    expect(modeEffectif(reglagesFamille(familles, 3), null, null)).toEqual({ mode: "coefficient", coefficient: 1500 });
    expect(modeEffectif(reglagesFamille(familles, 3), null, 2000)).toEqual({ mode: "coefficient", coefficient: 2000 });
    expect(modeEffectif(reglagesFamille(familles, 3), "fixe", 2000)).toEqual({ mode: "fixe", coefficient: null });
    expect(modeEffectif(reglagesFamille(familles, null), null, null)).toEqual({ mode: "fixe", coefficient: null });
  });
});
