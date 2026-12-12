import { Dessin, Zone } from "./configurateur.model";

/**
 * Géométrie du dessin d'une menuiserie, en millimètres (le `viewBox` du SVG est en mm) :
 * dormant, traverses, vantaux (ouvrant, vitrage, symbole d'ouverture, petits bois, poignée)
 * et cotes. Vue de l'intérieur ; la vue de l'extérieur est le miroir (paumelles de l'autre
 * côté) avec la couleur extérieure. Symboles : triangle dont la pointe est côté paumelles.
 * Le même calcul existe en Rust pour l'impression (src-tauri/src/configurateur/dessin_svg.rs) :
 * les cas partagés de fixtures/dessin/cas.json gardent les deux identiques.
 */

export type Vue = "interieur" | "exterieur";

export interface Trait {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  pointille?: boolean;
}

export interface Rect {
  x: number;
  y: number;
  l: number;
  h: number;
}

export interface ZoneDessinee {
  /** Chemin du sous-produit (vantail cliquable) ; vide pour une imposte ou une allège. */
  chemin: string | null;
  /** Rang du vantail, depuis 1 ; 0 pour une imposte ou une allège. */
  rang: number;
  ouverture: string;
  remplissage: string;
  /** Cadre de l'ouvrant ; vide pour un fixe (vitrage dans le dormant). */
  ouvrant: Rect | null;
  vitrage: Rect;
  symbole: Trait[];
  croisillons: Trait[];
  poignee: { x: number; y: number; horizontale: boolean; cle: boolean } | null;
}

export interface Cote {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  texte: string;
  /** Position du texte ; `vertical` : texte tourné d'un quart de tour. */
  tx: number;
  ty: number;
  vertical: boolean;
}

export interface GeometrieMenuiserie {
  viewBox: string;
  dormant: Rect;
  /** Ouverture intérieure du dormant. */
  jour: Rect;
  traverses: Rect[];
  zones: ZoneDessinee[];
  cotes: Cote[];
  couleur: string;
  police: number;
  trait: number;
}

const DORMANT = 58;
const OUVRANT = 52;
const TRAVERSE = 64;
const PARCLOSE = 16;
const JEU = 4;

function rect(x: number, y: number, l: number, h: number): Rect {
  return { x, y, l: Math.max(l, 0), h: Math.max(h, 0) };
}

function interieur(r: Rect, marge: number): Rect {
  return rect(r.x + marge, r.y + marge, r.l - 2 * marge, r.h - 2 * marge);
}

/** Côté des paumelles d'une ouverture (vu de l'intérieur). */
export function cotePaumelles(ouverture: string): "g" | "d" | null {
  if (ouverture.endsWith("_g")) return "g";
  if (ouverture.endsWith("_d")) return "d";
  return null;
}

/** Traits du symbole d'une ouverture dans un rectangle (vue intérieure). */
export function symboleOuverture(ouverture: string, r: Rect): Trait[] {
  const { x, y, l, h } = r;
  const milieuX = x + l / 2;
  const milieuY = y + h / 2;
  const battant = (cote: "g" | "d"): Trait[] =>
    cote === "g"
      ? [
          { x1: x + l, y1: y, x2: x, y2: milieuY },
          { x1: x + l, y1: y + h, x2: x, y2: milieuY },
        ]
      : [
          { x1: x, y1: y, x2: x + l, y2: milieuY },
          { x1: x, y1: y + h, x2: x + l, y2: milieuY },
        ];
  const soufflet = (pointille: boolean): Trait[] => [
    { x1: x, y1: y, x2: milieuX, y2: y + h, pointille },
    { x1: x + l, y1: y, x2: milieuX, y2: y + h, pointille },
  ];
  const cote = cotePaumelles(ouverture);
  if (ouverture.startsWith("francaise") && cote) return battant(cote);
  if (ouverture.startsWith("oscillo") && cote) return [...battant(cote), ...soufflet(true)];
  if (ouverture === "soufflet") return soufflet(false);
  if (ouverture === "basculant") return [{ x1: x, y1: milieuY, x2: x + l, y2: milieuY, pointille: true }];
  if (ouverture.startsWith("coulissant") && cote) {
    // Flèche vers le côté où le vantail glisse (à l'opposé des paumelles, par convention).
    const vers = cote === "g" ? 1 : -1;
    const debut = milieuX - (vers * l) / 4;
    const fin = milieuX + (vers * l) / 4;
    const pointe = Math.min(l, h) / 10;
    return [
      { x1: debut, y1: milieuY, x2: fin, y2: milieuY },
      { x1: fin, y1: milieuY, x2: fin - vers * pointe, y2: milieuY - pointe },
      { x1: fin, y1: milieuY, x2: fin - vers * pointe, y2: milieuY + pointe },
    ];
  }
  return [];
}

function croisillons(r: Rect, horizontaux: number, verticaux: number): Trait[] {
  const traits: Trait[] = [];
  for (let i = 1; i <= horizontaux; i++) {
    const y = r.y + (r.h * i) / (horizontaux + 1);
    traits.push({ x1: r.x, y1: y, x2: r.x + r.l, y2: y });
  }
  for (let i = 1; i <= verticaux; i++) {
    const x = r.x + (r.l * i) / (verticaux + 1);
    traits.push({ x1: x, y1: r.y, x2: x, y2: r.y + r.h });
  }
  return traits;
}

function poignee(ouverture: string, ouvrant: Rect, cle: boolean): ZoneDessinee["poignee"] {
  if (ouverture === "fixe") return null;
  if (ouverture === "soufflet" || ouverture === "basculant") {
    return { x: ouvrant.x + ouvrant.l / 2, y: ouvrant.y + OUVRANT / 2, horizontale: true, cle };
  }
  const cote = cotePaumelles(ouverture);
  const x = cote === "g" ? ouvrant.x + ouvrant.l - OUVRANT / 2 : ouvrant.x + OUVRANT / 2;
  return { x, y: ouvrant.y + ouvrant.h / 2, horizontale: false, cle };
}

function zone(
  cadre: Rect,
  ouverture: string,
  remplissage: string,
  croisillonsH: number,
  croisillonsV: number,
  chemin: string | null,
  rang: number,
  cle: boolean,
  avecPoignee: boolean,
): ZoneDessinee {
  const fixe = ouverture === "fixe";
  const ouvrant = fixe ? null : interieur(cadre, JEU);
  const vitrage = fixe ? interieur(cadre, PARCLOSE) : interieur(ouvrant!, OUVRANT);
  return {
    chemin,
    rang,
    ouverture,
    remplissage,
    ouvrant,
    vitrage,
    symbole: symboleOuverture(ouverture, ouvrant ?? vitrage),
    // Petits bois sur un vitrage ; sur un panneau plein, des lames (persiennes…).
    croisillons: croisillons(vitrage, croisillonsH, croisillonsV),
    poignee: ouvrant && avecPoignee ? poignee(ouverture, ouvrant, cle) : null,
  };
}

function miroir(z: ZoneDessinee, largeur: number): ZoneDessinee {
  const r = (x: Rect): Rect => ({ ...x, x: largeur - x.x - x.l });
  const t = (x: Trait): Trait => ({ ...x, x1: largeur - x.x1, x2: largeur - x.x2 });
  return {
    ...z,
    ouvrant: z.ouvrant ? r(z.ouvrant) : null,
    vitrage: r(z.vitrage),
    symbole: z.symbole.map(t),
    croisillons: z.croisillons.map(t),
    poignee: z.poignee ? { ...z.poignee, x: largeur - z.poignee.x } : null,
  };
}

const arrondi = (n: number) => String(Math.round(n));

/** Géométrie complète du dessin. */
export function geometrie(d: Dessin, vue: Vue): GeometrieMenuiserie {
  const { largeur: L, hauteur: H } = d;
  const dormant = rect(0, 0, L, H);
  const jour = interieur(dormant, DORMANT);
  const traverses: Rect[] = [];
  const zones: ZoneDessinee[] = [];
  const cle = d.poignee === "cle";
  // « aucune » : pas de poignée dessinée.
  const avecPoignee = d.poignee !== "aucune";
  let haut = jour.y;
  let bas = jour.y + jour.h;
  const bande = (z: Zone, depuisLeHaut: boolean) => {
    if (depuisLeHaut) {
      const fin = Math.min(z.hauteur, H - 2 * DORMANT) - TRAVERSE / 2;
      zones.push(zone(rect(jour.x, haut, jour.l, fin - haut), z.ouverture, z.remplissage, 0, 0, null, 0, cle, avecPoignee));
      traverses.push(rect(jour.x, fin, jour.l, TRAVERSE));
      haut = fin + TRAVERSE;
    } else {
      const debut = H - Math.min(z.hauteur, H - 2 * DORMANT) + TRAVERSE / 2;
      zones.push(zone(rect(jour.x, debut, jour.l, bas - debut), z.ouverture, z.remplissage, 0, 0, null, 0, cle, avecPoignee));
      traverses.push(rect(jour.x, debut - TRAVERSE, jour.l, TRAVERSE));
      bas = debut - TRAVERSE;
    }
  };
  if (d.imposte) bande(d.imposte, true);
  if (d.allege) bande(d.allege, false);
  // Vantaux côte à côte, en proportion de leurs largeurs.
  const total = d.vantaux.reduce((s, v) => s + v.largeur, 0) || 1;
  let x = jour.x;
  d.vantaux.forEach((v, i) => {
    const l = (jour.l * v.largeur) / total;
    zones.push(zone(rect(x, haut, l, bas - haut), v.ouverture, v.remplissage, v.croisillonsH, v.croisillonsV, v.chemin, i + 1, cle, avecPoignee));
    x += l;
  });

  const police = Math.max(40, Math.min(90, Math.max(L, H) / 16));
  const ecart = police * 1.6;
  const cotes: Cote[] = [
    { x1: 0, y1: H + ecart, x2: L, y2: H + ecart, texte: arrondi(L), tx: L / 2, ty: H + ecart + police * 1.15, vertical: false },
    { x1: L + ecart, y1: 0, x2: L + ecart, y2: H, texte: arrondi(H), tx: L + ecart + police * 1.15, ty: H / 2, vertical: true },
  ];
  if (d.vantaux.length > 1) {
    let debut = 0;
    for (const v of d.vantaux) {
      const part = (L * v.largeur) / total;
      const xs = vue === "interieur" ? [debut, debut + part] : [L - debut - part, L - debut];
      cotes.push({ x1: xs[0], y1: -ecart * 0.6, x2: xs[1], y2: -ecart * 0.6, texte: arrondi(part), tx: (xs[0] + xs[1]) / 2, ty: -ecart * 0.6 - police * 0.45, vertical: false });
      debut += part;
    }
  }
  if (d.imposte) {
    cotes.push({ x1: -ecart, y1: 0, x2: -ecart, y2: d.imposte.hauteur, texte: arrondi(d.imposte.hauteur), tx: -ecart - police * 0.55, ty: d.imposte.hauteur / 2, vertical: true });
  }
  const marge = ecart + police * 1.6;
  return {
    viewBox: `${-marge} ${-marge} ${L + 2 * marge} ${H + 2 * marge}`,
    dormant,
    jour,
    traverses,
    zones: vue === "interieur" ? zones : zones.map((z) => miroir(z, L)),
    cotes,
    couleur: vue === "interieur" ? d.couleurInterieure : d.couleurExterieure,
    police,
    trait: Math.max(3, Math.max(L, H) / 400),
  };
}

/** Couleur du remplissage d'un vitrage ou d'un panneau. */
export function teinteRemplissage(remplissage: string, couleurCadre: string): string {
  if (remplissage === "panneau") return couleurCadre;
  if (remplissage === "depoli") return "#e6ebef";
  return "#cfe4ef";
}
