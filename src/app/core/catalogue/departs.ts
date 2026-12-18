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
  { code: "menuiserie", titre: $localize`:Catalogue de départ, métier:Menuiserie`, batiment: true, description: $localize`:Contenu d'un catalogue de départ:Bois, panneaux, quincaillerie, main-d'œuvre et une fenêtre bois configurable.` },
  { code: "electricite", titre: $localize`:Catalogue de départ, métier:Électricité`, batiment: true, description: $localize`:Contenu d'un catalogue de départ:Appareillage, câbles, tableau, éclairage, main-d'œuvre ; prise et point lumineux posés.` },
  { code: "plomberie", titre: $localize`:Catalogue de départ, métier:Plomberie, sanitaire`, batiment: true, description: $localize`:Contenu d'un catalogue de départ:Tubes, évacuation, robinetterie, sanitaires ; chauffe-eau et WC suspendu posés.` },
  { code: "chauffage", titre: $localize`:Catalogue de départ, métier:Chauffage, climatisation`, batiment: true, description: $localize`:Contenu d'un catalogue de départ:Radiateurs, pompes à chaleur, climatisation, VMC, main-d'œuvre et installations posées.` },
  { code: "maconnerie", titre: $localize`:Catalogue de départ, métier:Maçonnerie, gros œuvre`, batiment: true, description: $localize`:Contenu d'un catalogue de départ:Liants, blocs, béton et aciers, gravats ; murs, dalles et enduits au m².` },
  { code: "platrerie_peinture", titre: $localize`:Catalogue de départ, métier:Plâtrerie, peinture`, batiment: true, description: $localize`:Contenu d'un catalogue de départ:Plaques, ossatures, isolants, peintures ; cloisons, doublages et peinture au m².` },
  { code: "informatique", titre: $localize`:Catalogue de départ, métier:Informatique`, batiment: false, description: $localize`:Contenu d'un catalogue de départ:Processeurs, cartes mères, mémoire, stockage… et un PC assemblé configurable.` },
  { code: "cycles", titre: $localize`:Catalogue de départ, métier:Cycles`, batiment: false, description: $localize`:Contenu d'un catalogue de départ:Transmissions, roues, accessoires et un vélo sur mesure configurable.` },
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
