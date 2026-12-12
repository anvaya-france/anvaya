import { describe, expect, it } from "vitest";

import cas from "../../../../fixtures/dessin/cas.json";
import { Dessin, Vantail } from "./configurateur.model";
import { Vue, cotePaumelles, geometrie, symboleOuverture } from "./dessin";

/** Un trait sans pointillé n'a pas la clé (comme en Rust, src-tauri/src/configurateur/dessin_svg.rs). */
const normaliser = (v: unknown) => JSON.parse(JSON.stringify(v, (k, x) => (k === "pointille" && x === false ? undefined : x)));

describe("cas partagés avec l'impression (fixtures/dessin/cas.json)", () => {
  for (const c of cas) {
    it(c.description, () => expect(normaliser(geometrie(c.dessin as Dessin, c.vue as Vue))).toEqual(c.attendu));
  }
});

const vantail = (ouverture: string, chemin: string | null = null, largeur = 600): Vantail => ({
  largeur,
  ouverture,
  remplissage: "vitrage",
  croisillonsH: 0,
  croisillonsV: 0,
  chemin,
});

const fenetre = (vantaux: Vantail[], extra: Partial<Dessin> = {}): Dessin => ({
  largeur: 1200,
  hauteur: 1450,
  couleurInterieure: "#b5814a",
  couleurExterieure: "#383e42",
  imposte: null,
  allege: null,
  vantaux,
  poignee: "standard",
  ...extra,
});

describe("dessin d'une menuiserie", () => {
  it("place les vantaux côte à côte avec leurs cotes", () => {
    const g = geometrie(fenetre([vantail("oscillo_g", "vantaux[1]"), vantail("oscillo_d", "vantaux[2]")]), "interieur");
    expect(g.zones.map((z) => [z.rang, z.chemin])).toEqual([
      [1, "vantaux[1]"],
      [2, "vantaux[2]"],
    ]);
    // Le jour du dormant (58 mm) est partagé en deux.
    expect(g.zones[0].ouvrant!.x).toBeCloseTo(58 + 4);
    expect(g.zones[1].ouvrant!.x + g.zones[1].ouvrant!.l).toBeCloseTo(1200 - 58 - 4);
    expect(g.cotes.map((c) => c.texte)).toEqual(["1200", "1450", "600", "600"]);
    expect(g.couleur).toBe("#b5814a");
    // Poignée côté opposé aux paumelles.
    expect(g.zones[0].poignee!.x).toBeGreaterThan(g.zones[0].ouvrant!.x + g.zones[0].ouvrant!.l / 2);
    expect(g.zones[1].poignee!.x).toBeLessThan(g.zones[1].ouvrant!.x + g.zones[1].ouvrant!.l / 2);
  });

  it("dessine les symboles : pointe côté paumelles, soufflet en bas, fixe sans trait", () => {
    const r = { x: 0, y: 0, l: 100, h: 200 };
    expect(cotePaumelles("oscillo_g")).toBe("g");
    const francaise = symboleOuverture("francaise_g", r);
    expect(francaise.every((t) => t.x2 === 0 && t.y2 === 100)).toBe(true);
    const oscillo = symboleOuverture("oscillo_d", r);
    expect(oscillo).toHaveLength(4);
    expect(oscillo.filter((t) => t.pointille).every((t) => t.y2 === 200 && t.x2 === 50)).toBe(true);
    expect(symboleOuverture("soufflet", r).every((t) => t.y2 === 200)).toBe(true);
    expect(symboleOuverture("fixe", r)).toEqual([]);
    expect(symboleOuverture("coulissant_g", r)).toHaveLength(3);
  });

  it("vue extérieure : miroir et couleur extérieure", () => {
    const d = fenetre([vantail("oscillo_g", "vantaux[1]", 400), vantail("fixe", "vantaux[2]", 800)]);
    const i = geometrie(d, "interieur");
    const e = geometrie(d, "exterieur");
    expect(e.couleur).toBe("#383e42");
    expect(e.zones[0].vitrage.x + e.zones[0].vitrage.l).toBeCloseTo(1200 - i.zones[0].vitrage.x);
    expect(e.zones[0].symbole[0].x1).toBeCloseTo(1200 - i.zones[0].symbole[0].x1);
    // Fixe : pas d'ouvrant ni de poignée ; cotes des vantaux inversées.
    expect([i.zones[1].ouvrant, i.zones[1].poignee]).toEqual([null, null]);
    expect(e.cotes.filter((c) => c.y1 < 0).map((c) => c.texte)).toEqual(["400", "800"]);
    expect(e.cotes[2].x1).toBeCloseTo(800);
  });

  it("imposte, petits bois et poignée à clé", () => {
    const d = fenetre([{ ...vantail("oscillo_g"), croisillonsH: 1, croisillonsV: 1 }], {
      imposte: { hauteur: 400, ouverture: "soufflet", remplissage: "vitrage" },
      poignee: "cle",
    });
    const g = geometrie(d, "interieur");
    expect(g.traverses).toHaveLength(1);
    expect(g.traverses[0].y + g.traverses[0].h / 2).toBeCloseTo(400);
    expect(g.zones[0].rang).toBe(0);
    expect(g.zones[0].poignee?.horizontale).toBe(true);
    expect(g.zones[1].croisillons).toHaveLength(2);
    expect(g.zones[1].poignee?.cle).toBe(true);
    expect(g.cotes.some((c) => c.vertical && c.texte === "400")).toBe(true);
  });
});
