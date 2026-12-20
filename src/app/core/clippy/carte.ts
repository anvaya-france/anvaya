/**
 * Carte des écrans d'anvaya pour Clippy, tirée du menu (`layout/menu.ts`) : le chemin de chaque
 * écran dans le menu (« Bibliothèque › Référentiel › Familles d'articles »), sa route, et la
 * recherche d'un écran d'après une question (« Où sont les familles d'articles ? »).
 * Rien n'est recopié à la main : un écran ajouté au menu est connu de Clippy.
 */
import { CREATIONS, MENU, menuVisible, sectionsVisibles } from "../../layout/menu";
import { Langue, langueCourante } from "../i18n/langue";
import { MotsParLangue, motifDesMots, motsDeLaLangue } from "./mots-langue";

export interface EcranCarte {
  /** Identifiant du menu (`bibliotheque.familles`, `nouveau.devis`). */
  id: string;
  /** « Bibliothèque › Référentiel › Familles d'articles », « + Nouveau › Devis ». */
  chemin: string;
  libelle: string;
  route: string;
  /** Groupe du menu (`bibliotheque`), ou `nouveau` pour « + Nouveau ». */
  groupe: string;
  creation: boolean;
}

/** Écrans du menu et de « + Nouveau » (construits seulement). */
export function ecransCarte(): EcranCarte[] {
  const ecrans: EcranCarte[] = [];
  for (const g of menuVisible(MENU, false)) {
    for (const s of g.sections) {
      for (const el of s.elements) {
        const chemin = [g.libelle, s.libelle, el.libelle].filter(Boolean).join(" › ");
        ecrans.push({ id: el.id, chemin, libelle: el.libelle, route: el.route!, groupe: g.id, creation: false });
      }
    }
  }
  // Le bouton « + Nouveau » du menu (même message que dans sidebar.component.ts).
  const nouveau = `+ ${$localize`:Bouton du menu qui crée un document ou une fiche:Nouveau`}`;
  for (const s of sectionsVisibles(CREATIONS)) {
    for (const el of s.elements) {
      ecrans.push({ id: el.id, chemin: [nouveau, el.libelle].join(" › "), libelle: el.libelle, route: el.route!, groupe: "nouveau", creation: true });
    }
  }
  return ecrans;
}

/** Lignes envoyées à Gemini : « Groupe › Section › Libellé → /route ». */
export function lignesCarte(): string[] {
  return ecransCarte().map((e) => `${e.chemin} → ${e.route}`);
}

/**
 * Écran de `route` : celui qui a exactement cette route (« + Nouveau » pour `/devis/nouveau`),
 * sinon l'entrée du menu dont la route est le plus long préfixe (`/devis/12` → Devis).
 */
export function ecranDeRoute(route: string): EcranCarte | null {
  const chemin = route.split(/[?#]/)[0];
  const ecrans = ecransCarte();
  const exact = ecrans.find((e) => e.route === chemin);
  if (exact) return exact;
  let meilleur: EcranCarte | null = null;
  for (const e of ecrans) {
    if (!e.creation && chemin.startsWith(e.route + "/") && (!meilleur || e.route.length > meilleur.route.length)) meilleur = e;
  }
  return meilleur;
}

/** Routes connues (pour les liens dans les réponses de Clippy). */
export function routeConnue(route: string): boolean {
  return ecransCarte().some((e) => e.route === route) || /^\/parametres\/[a-z-]+$/.test(route);
}

export function normaliser(s: string): string {
  return s
    .toLowerCase()
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[^a-z0-9 ]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

/** Mots vides ignorés dans les questions et les libellés, par langue (comparés, jamais affichés). */
const MOTS_VIDES: MotsParLangue = {
  fr: [
    "a", "au", "aux", "de", "des", "du", "d", "l", "la", "le", "les", "un", "une", "et", "ou", "en", "est", "sont", "se", "trouve",
    "trouver", "ou", "comment", "je", "j", "mes", "mon", "ma", "me", "on", "y", "pour", "sur", "dans", "par", "que", "quoi", "qui",
    "il", "elle", "ce", "cet", "cette", "faire", "voir", "ouvrir", "aller", "acceder", "creer", "nouveau", "nouvelle", "liste",
    "ecran", "page", "menu", "puis", "peux", "veux", "faut", "s", "t", "n", "ne", "pas", "plus", "the",
  ],
  "en-GB": [
    "a", "an", "the", "of", "to", "in", "on", "at", "for", "from", "by", "with", "and", "or", "is", "are", "be", "do", "does",
    "did", "i", "m", "s", "t", "d", "ll", "ve", "re", "my", "me", "we", "our", "you", "your", "it", "its", "this", "that",
    "these", "those", "how", "where", "what", "which", "who", "can", "could", "should", "would", "will", "want", "need", "there",
    "here", "find", "see", "view", "show", "open", "go", "get", "access", "create", "new", "add", "list", "screen", "page",
    "menu", "then", "not", "no", "please",
  ],
  "es-ES": [
    "el", "la", "los", "las", "lo", "un", "una", "unos", "unas", "de", "del", "al", "a", "y", "e", "o", "u", "en", "es", "son",
    "esta", "estan", "se", "donde", "como", "que", "cual", "cuales", "quien", "mi", "mis", "me", "yo", "le", "les", "su", "sus",
    "para", "por", "con", "sin", "este", "esto", "ese", "esa", "eso", "hacer", "ver", "abrir", "ir", "acceder", "crear", "nuevo",
    "nueva", "lista", "pantalla", "pagina", "menu", "luego", "puedo", "quiero", "hay", "encuentro", "encontrar", "encuentra",
    "no", "mas", "tengo", "debo",
  ],
};

/** Mots d'une question qui demande de créer quelque chose, par langue. */
const MOTS_CREATION: MotsParLangue = {
  fr: ["creer", "cree", "nouveau", "nouvelle", "ajouter", "saisir", "faire un", "faire une", "etablir", "enregistrer un", "enregistrer une"], // i18n-ignorer
  "en-GB": ["create", "new", "add", "make a", "make an", "enter a", "enter an", "record a", "record an", "set up a", "raise a", "raise an", "issue a", "issue an", "draw up"],
  "es-ES": ["crear", "nuevo", "nueva", "anadir", "agregar", "dar de alta", "hacer un", "hacer una", "registrar un", "registrar una", "introducir un", "introducir una", "emitir un", "emitir una", "generar un", "generar una"], // i18n-ignorer
};

const ensembles = new WeakMap<readonly string[], ReadonlySet<string>>();

function motsVides(langue: Langue): ReadonlySet<string> {
  const liste = motsDeLaLangue(MOTS_VIDES, langue);
  let ensemble = ensembles.get(liste);
  if (!ensemble) {
    ensemble = new Set(liste);
    ensembles.set(liste, ensemble);
  }
  return ensemble;
}

function mots(s: string, langue: Langue): string[] {
  const vides = motsVides(langue);
  return normaliser(s)
    .split(" ")
    .filter((m) => m && !vides.has(m))
    .map((m) => (m.length > 3 && m.endsWith("s") ? m.slice(0, -1) : m));
}

/** La question demande-t-elle de créer quelque chose ? (mots de la langue de l'interface) */
export function demandeCreation(question: string, langue: Langue = langueCourante()): boolean {
  return motifDesMots(motsDeLaLangue(MOTS_CREATION, langue)).test(normaliser(question));
}

/**
 * Écran le plus proche d'une question : chaque mot du libellé trouvé dans la question compte
 * 3 points, un mot de la section ou du groupe 1 point ; il faut au moins un mot du libellé.
 * Une question qui parle de créer préfère « + Nouveau ».
 */
export function chercherEcran(question: string, langue: Langue = langueCourante()): EcranCarte | null {
  const q = new Set(mots(question, langue));
  if (!q.size) return null;
  const creation = demandeCreation(question, langue);
  let meilleur: { e: EcranCarte; score: number } | null = null;
  for (const e of ecransCarte()) {
    const motsLibelle = mots(e.libelle, langue);
    const communs = motsLibelle.filter((m) => q.has(m)).length;
    if (!communs) continue;
    const contexte = mots(e.chemin.split(" › ").slice(0, -1).join(" "), langue).filter((m) => q.has(m)).length;
    // Tous les mots du libellé présents : bonus (« familles d'articles » plutôt qu'« Articles »).
    const complet = communs === motsLibelle.length ? 2 : 0;
    const score = communs * 3 + contexte + complet + (e.creation === creation ? 1 : 0);
    if (!meilleur || score > meilleur.score) meilleur = { e, score };
  }
  return meilleur?.e ?? null;
}
