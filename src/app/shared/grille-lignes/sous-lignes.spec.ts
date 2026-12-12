import { describe, expect, it } from "vitest";

import { quantitesDesLiens, versGroupesLignes, versSaisieLignes } from "../../core/ventes/lignes-vente";
import { LigneVente } from "../../core/ventes/ventes.model";
import {
  GroupeLigne,
  creerLigne,
  debutDeGroupe,
  finDeGroupe,
  groupeProtege,
  nouvelOrdre,
  synchroniserSousLignes,
  totauxEco,
  versLignesCalcul,
} from "./lignes";

const tva = { id: 1, taux: 2000 };

const ligne = (id: number, autres: Partial<LigneVente> = {}): LigneVente => ({
  id,
  type: "article",
  articleId: id,
  code: `A${id}`,
  designation: `Article ${id}`,
  description: null,
  unite: "u",
  nature: "fourniture",
  quantite: 3000,
  prixUnitaire: 1_800_000,
  remise: 0,
  tauxTvaId: 1,
  coutUnitaire: null,
  avancement: null,
  tauxTva: 2000,
  montant: null,
  tva: null,
  totalHt: null,
  ligneSourceId: null,
  lignePiloteId: null,
  documentDeduitId: null,
  compteVente: null,
  ...autres,
});

/** Tablette (offert, éco), lame (obligatoire avec son éco), libre. */
const document = (): LigneVente[] => [
  ligne(1),
  ligne(2, { articleId: 1, designation: "dont 1 offert", quantite: 1000, prixUnitaire: 0, rattachement: "quantite_offerte", ligneRattacheeId: 1 }),
  ligne(3, { type: "libre", articleId: null, quantite: 4000, prixUnitaire: 5000, rattachement: "eco_contribution", ligneRattacheeId: 1 }),
  ligne(4, { quantite: 10_000 }),
  ligne(5, { quantite: 4000, rattachement: "obligatoire", ligneRattacheeId: 4 }),
  ligne(6, { type: "libre", articleId: null, quantite: 4000, prixUnitaire: 200, rattachement: "eco_contribution", ligneRattacheeId: 5 }),
  ligne(7, { type: "libre", articleId: null }),
];

describe("sous-lignes de la grille", () => {
  it("relit les rattachements et les renvoie par position", () => {
    const groupes = versGroupesLignes(document(), () => tva);
    const metas = groupes.map((g) => g.controls.meta.value);
    expect(metas.map((m) => m.cle)).toEqual(["id:1", "id:2", "id:3", "id:4", "id:5", "id:6", "id:7"]);
    expect(metas.map((m) => m.parent)).toEqual([null, "id:1", "id:1", null, "id:4", "id:5", null]);
    const saisie = versSaisieLignes(groupes.map((g) => g.getRawValue()));
    expect(saisie.map((l) => [l.rattachement ?? null, l.rattacheeA ?? null])).toEqual([
      [null, null],
      ["quantite_offerte", 0],
      ["eco_contribution", 0],
      [null, null],
      ["obligatoire", 3],
      ["eco_contribution", 4],
      [null, null],
    ]);
    expect("rattachement" in saisie[0]).toBe(false);
    // L'éco-contribution est hors remise dans le calcul en direct.
    expect(versLignesCalcul(groupes.map((g) => g.getRawValue())).map((l) => l.horsRemise)).toEqual([false, false, true, false, false, true, false]);
  });

  it("délimite les groupes et déplace une ligne avec ses sous-lignes", () => {
    const v = versGroupesLignes(document(), () => tva).map((g) => g.getRawValue());
    expect([finDeGroupe(v, 0), finDeGroupe(v, 3), finDeGroupe(v, 4), finDeGroupe(v, 6)]).toEqual([3, 6, 6, 7]);
    expect([debutDeGroupe(v, 2), debutDeGroupe(v, 5)]).toEqual([0, 3]);
    // La tablette (0-2) glissée en dernier ; une cible au milieu d'un groupe va à sa fin.
    expect(nouvelOrdre(v, 0, 6)).toEqual([3, 4, 5, 6, 0, 1, 2]);
    expect(nouvelOrdre(v, 6, 1)).toEqual([0, 1, 2, 6, 3, 4, 5]);
  });

  it("aligne l'éco-contribution et l'article obligatoire sur leur ligne", () => {
    const groupes = versGroupesLignes(document(), () => tva);
    quantitesDesLiens(groupes);
    groupes[0].controls.quantite.setValue("5");
    groupes[0].controls.avancement.setValue("50");
    groupes[2].controls.remise.setValue("10");
    groupes[3].controls.quantite.setValue("20");
    const changements = synchroniserSousLignes(groupes.map((g) => g.getRawValue()));
    // Éco de la tablette : 5 payées + 1 offerte, sans remise, à l'avancement de sa ligne ; lambourde : 20 × 0,4.
    expect(changements.get(2)).toEqual({ quantite: "6", remise: "", avancement: "50" });
    expect(changements.get(4)).toMatchObject({ quantite: "8" });
    expect(changements.has(1)).toBe(false);
  });

  /** Applique les changements de la synchronisation, comme la grille. */
  const synchroniser = (groupes: GroupeLigne[], options = {}) => {
    for (const [i, v] of synchroniserSousLignes(groupes.map((g) => g.getRawValue()), options)) groupes[i].patchValue(v);
  };

  it("un article obligatoire suit sa ligne au prorata, sans dériver", () => {
    const groupes = versGroupesLignes([ligne(4, { quantite: 3000 }), ligne(5, { quantite: 1000, rattachement: "obligatoire", ligneRattacheeId: 4 })], () => tva);
    quantitesDesLiens(groupes);
    synchroniser(groupes);
    // 3 / 1 reste 1 (pas 0,999).
    expect(groupes[1].controls.quantite.value).toBe("1");
    groupes[0].controls.quantite.setValue("6");
    synchroniser(groupes);
    expect(groupes[1].controls.quantite.value).toBe("2");
    groupes[0].controls.quantite.setValue("3");
    synchroniser(groupes);
    expect(groupes[1].controls.quantite.value).toBe("1");
    // Saisi à la main (bon de livraison) : gardé tant que sa ligne ne change pas.
    groupes[1].controls.quantite.setValue("4");
    synchroniser(groupes);
    expect(groupes[1].controls.quantite.value).toBe("4");
    // Sans référence (ligne reprise d'une commande), il ne suit pas.
    const repris = versGroupesLignes([ligne(4, { quantite: 3000 }), ligne(5, { quantite: 1000, rattachement: "obligatoire", ligneRattacheeId: 4 })], () => tva);
    repris[0].controls.quantite.setValue("9");
    synchroniser(repris);
    expect(repris[1].controls.quantite.value).toBe("1");
  });

  it("un article ajouté par la configuration (pose) suit sa ligne configurée, et la copie reste", () => {
    const copie = { version: 1, article: { id: 4 }, saisie: { reponses: { largeur: 1200 }, sousProduits: {} } } as unknown as LigneVente["configuration"];
    const groupes = versGroupesLignes(
      [ligne(4, { quantite: 2000, configuration: copie }), ligne(6, { quantite: 8000, rattachement: "ajout_configuration", ligneRattacheeId: 4 })],
      () => tva,
    );
    quantitesDesLiens(groupes);
    groupes[0].controls.quantite.setValue("3");
    synchroniser(groupes);
    expect(groupes[1].controls.quantite.value).toBe("12");
    const saisie = versSaisieLignes(groupes.map((g) => g.getRawValue()));
    expect(saisie[0].configuration).toBe(copie);
    expect(saisie[1]).toMatchObject({ rattachement: "ajout_configuration", rattacheeA: 0, configuration: null });
  });

  it("nomme les unités offertes d'après leur quantité", () => {
    const groupes = versGroupesLignes(document(), () => tva);
    groupes[1].controls.quantite.setValue("2");
    synchroniser(groupes);
    expect(groupes[1].controls.designation.value).toBe("dont 2 offerts");
    // Éco : 3 + 2 offertes.
    expect(groupes[2].controls.quantite.value).toBe("5");
  });

  it("éco-contribution d'un avoir : suit ce qui est rendu", () => {
    const groupes = versGroupesLignes(document(), () => tva);
    const suivis = new Map([
      [1, { reference: 54_000, quantiteReference: 3000, montantMax: 54_000, prixReference: 1_800_000, remiseReference: 0 }],
      [3, { reference: 200, quantiteReference: 4000, montantMax: 200, prixReference: 5000, remiseReference: 0 }],
    ]);
    groupes[0].controls.quantite.setValue("2");
    synchroniser(groupes, { avoir: suivis });
    expect([groupes[2].controls.quantite.value, groupes[2].controls.prixUnitaire.value]).toEqual(["3", "0,5"]);
    // Geste (prix baissé) : équivalent d'unités.
    groupes[0].controls.quantite.setValue("3");
    groupes[0].controls.prixUnitaire.setValue("18");
    synchroniser(groupes, { avoir: suivis });
    expect(groupes[2].controls.quantite.value).toBe("1,3");
  });

  it("totaux de l'éco-contribution et groupes protégés", () => {
    const v = versGroupesLignes(document(), () => tva).map((g) => g.getRawValue());
    const totaux = [54_000, 0, 200, 10_000, 4_000, 80, 5_400];
    expect(totauxEco(v, totaux)).toEqual({ ecoContributionHt: 280, ecoContributionTtc: 336 });
    expect(groupeProtege(v, 0, (x) => x.meta.id === 2)).toBe(true);
    expect(groupeProtege(v, 3, (x) => x.meta.id === 2)).toBe(false);
    expect(groupeProtege(v, 3, (x) => x.meta.id === 6)).toBe(true);
  });

  it("une nouvelle ligne reçoit une clé", () => {
    const a = creerLigne("libre");
    const b = creerLigne("libre");
    expect(a.controls.meta.value.cle).not.toBe("");
    expect(a.controls.meta.value.cle).not.toBe(b.controls.meta.value.cle);
  });
});
