/**
 * Catalogues de départ (étapes G2 et G3), miroir de `Depart` (src-tauri/src/catalogue/depart.rs).
 * Plusieurs s'installent côte à côte ; un catalogue déjà installé est refusé. Règles :
 * docs/activite.md.
 */
import type { Metier } from "../parametres/parametres.model";

export type Depart =
  | "menuiserie"
  | "electricite"
  | "plomberie"
  | "chauffage"
  | "maconnerie"
  | "platrerie_peinture"
  | "informatique"
  | "cycles";

export interface InfoDepart {
  code: Depart;
  titre: string;
  description: string;
  /** Métier du bâtiment (proposé aux entreprises de travaux). */
  batiment: boolean;
}

export const DEPARTS: InfoDepart[] = [
  { code: "menuiserie", titre: "Menuiserie", batiment: true, description: "Bois, panneaux, quincaillerie, main-d'œuvre et une fenêtre bois configurable." },
  { code: "electricite", titre: "Électricité", batiment: true, description: "Appareillage, câbles, tableau, éclairage, main-d'œuvre ; prise et point lumineux posés." },
  { code: "plomberie", titre: "Plomberie, sanitaire", batiment: true, description: "Tubes, évacuation, robinetterie, sanitaires ; chauffe-eau et WC suspendu posés." },
  { code: "chauffage", titre: "Chauffage, climatisation", batiment: true, description: "Radiateurs, pompes à chaleur, climatisation, VMC, main-d'œuvre et installations posées." },
  { code: "maconnerie", titre: "Maçonnerie, gros œuvre", batiment: true, description: "Liants, blocs, béton et aciers, gravats ; murs, dalles et enduits au m²." },
  { code: "platrerie_peinture", titre: "Plâtrerie, peinture", batiment: true, description: "Plaques, ossatures, isolants, peintures ; cloisons, doublages et peinture au m²." },
  { code: "informatique", titre: "Informatique", batiment: false, description: "Processeurs, cartes mères, mémoire, stockage… et un PC assemblé configurable." },
  { code: "cycles", titre: "Cycles", batiment: false, description: "Transmissions, roues, accessoires et un vélo sur mesure configurable." },
];

/**
 * Catalogues proposés par l'assistant : pour des travaux du bâtiment, ceux du métier principal
 * puis des autres métiers (sans métier choisi : la menuiserie, comme avant l'étape G3) ; rien
 * pour les autres activités.
 */
export function departsProposes(activite: string, metier: string | null, autres: string[], metiers: Metier[]): Depart[] {
  if (activite !== "travaux") return [];
  if (!metier) return ["menuiserie"];
  const proposes: Depart[] = [];
  for (const code of [metier, ...autres]) {
    const depart = metiers.find((m) => m.code === code)?.depart as Depart | null | undefined;
    if (depart && !proposes.includes(depart)) proposes.push(depart);
  }
  return proposes;
}
