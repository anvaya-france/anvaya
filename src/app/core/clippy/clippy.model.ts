/** Réglages de l'assistant Clippy renvoyés par Rust (la clé API reste dans le coffre Windows). */
export interface ParametresClippy {
  modele: string;
  cleEnregistree: boolean;
  vitesse: VitesseSimulation;
}

export type VitesseSimulation = "normale" | "rapide" | "manuel";

export interface ParametresClippySaisie {
  modele: string;
  vitesse: VitesseSimulation;
  cleApi?: string | null;
  effacerCle?: boolean;
}

export interface MessageClippy {
  id: string;
  role: "user" | "model";
  texte: string;
  plan?: PlanAgent | null;
  questionOrigine?: string;
  erreur?: boolean;
  horsLigne?: boolean;
}

/**
 * Ce qu'un clic ou une saisie de Clippy peut faire sur un élément (liste blanche, docs/clippy.md) :
 * - `navigation` : lien, entrée de menu, onglet : Clippy peut cliquer ;
 * - `ouverture` : bouton qui ouvre seulement un panneau, un menu, une boîte de dialogue : Clippy peut cliquer ;
 * - `champ` : champ d'un formulaire non enregistré (ou recherche, filtre, date) : Clippy peut saisir ou choisir ;
 * - `ecriture` : tout le reste, qui pourrait enregistrer : Clippy surligne seulement ;
 * - `repere` : zone affichée (grille, section) : à surligner.
 */
export type NatureElement = "navigation" | "ouverture" | "champ" | "ecriture" | "repere";

export interface ElementEcran {
  refId: string;
  balise: string;
  typeChamp?: string | null;
  libelle: string;
  options: string[];
  route?: string | null;
  rempli: boolean;
  invalide: boolean;
  /** `nature === "ecriture"` (gardé pour la compatibilité). */
  mutation: boolean;
  nature: NatureElement;
  desactive: boolean;
  coche?: boolean | null;
  selection?: string | null;
  dansModale?: boolean;
}

export interface EtatEcran {
  route: string;
  titrePage: string;
  texteResume: string;
  erreursVisibles: string[];
  elements: ElementEcran[];
}

export interface RequeteClippy {
  historique: { role: "user" | "model"; texte: string }[];
  question: string;
  activite: string;
  ecran: EtatEcran;
  modeSuite: boolean;
  etapesFaites: string[];
  /** Écrans d'anvaya tirés du menu : « Groupe › Section › Libellé → /route ». */
  carte: string[];
}

export type TypeActionAgent = "naviguer" | "cliquer" | "saisir" | "choisir" | "surligner" | "montrer";

/** L'élément visé tel qu'il était à l'observation : sert à le retrouver si sa référence a changé. */
export interface CibleAction {
  balise: string;
  libelle: string;
}

export interface ActionAgent {
  type: TypeActionAgent;
  titre: string;
  explication: string;
  refId?: string | null;
  route?: string | null;
  valeur?: string | null;
  cible?: CibleAction | null;
}

export interface PlanAgent {
  titre: string;
  actions: ActionAgent[];
  continuerApres: boolean;
}

export interface ReponseClippy {
  reponse: string;
  plan: PlanAgent | null;
}

export interface RectangleCible {
  top: number;
  left: number;
  width: number;
  height: number;
}

export const MODELES_GEMINI: readonly { valeur: string; libelle: string; detail: string }[] = [
  { valeur: "gemini-2.5-flash", libelle: $localize`Gemini 2.5 Flash (recommandé)`, detail: $localize`Rapide, précis et économique.` },
  { valeur: "gemini-2.5-flash-lite", libelle: "Gemini 2.5 Flash-Lite", detail: $localize`Ultra-rapide et très léger en quota.` },
  { valeur: "gemini-2.5-pro", libelle: "Gemini 2.5 Pro", detail: $localize`Raisonnement approfondi pour les questions complexes.` },
];

export const SUGGESTIONS_QUESTIONS: readonly string[] = [
  $localize`Montre-moi comment créer un article`,
  $localize`Montre-moi comment faire une facture d'acompte`,
  $localize`Montre-moi comment créer un client professionnel`,
  $localize`Où importer un catalogue fournisseur FAB-DIS ?`,
];
