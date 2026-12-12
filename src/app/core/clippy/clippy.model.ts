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

export interface ElementEcran {
  refId: string;
  balise: string;
  typeChamp?: string | null;
  libelle: string;
  options: string[];
  route?: string | null;
  rempli: boolean;
  invalide: boolean;
  mutation: boolean;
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
}

export type TypeActionAgent = "naviguer" | "cliquer" | "saisir" | "choisir" | "surligner";

export interface ActionAgent {
  type: TypeActionAgent;
  titre: string;
  explication: string;
  refId?: string | null;
  route?: string | null;
  valeur?: string | null;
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
  { valeur: "gemini-2.5-flash", libelle: "Gemini 2.5 Flash (recommandé)", detail: "Rapide, précis et économique." },
  { valeur: "gemini-2.5-flash-lite", libelle: "Gemini 2.5 Flash-Lite", detail: "Ultra-rapide et très léger en quota." },
  { valeur: "gemini-2.5-pro", libelle: "Gemini 2.5 Pro", detail: "Raisonnement approfondi pour les questions complexes." },
  { valeur: "gemini-2.0-flash", libelle: "Gemini 2.0 Flash", detail: "Alternative rapide." },
];

export const SUGGESTIONS_QUESTIONS: readonly string[] = [
  "Montre-moi comment créer un article",
  "Montre-moi comment faire une facture d'acompte",
  "Montre-moi comment créer un client professionnel",
  "Où importer un catalogue fournisseur FAB-DIS ?",
];
