import { ElementEcran, EtatEcran } from "./clippy.model";

const ATTR_REF = "data-clippy-ref";

/** Motifs de boutons susceptibles d'écrire, émettre, envoyer ou supprimer en base. */
const MOTIF_MUTATION =
  /\b(enregistrer|valider|émettre|emettre|supprimer|archiver|restaurer|envoyer|confirmer|importer|clôturer|cloturer|finaliser|sauvegarder|annuler la facture|facturer la sélection|créer la|creer la|créer le|creer le|dupliquer)\b/i;

/** Boutons sûrs qui ouvrent seulement un formulaire/panneau/menu sans rien écrire en base. */
const MOTIF_OUVERTURE_SURE =
  /(…|\.\.\.|^nouveau\b|^nouvelle\b|^modifier\b|^essayer\b|^configurer\b|^aperçu|^apercu|^rejouer|^voir\b|^ajouter une ligne|^ajouter un titre|^sous-total)/i;

const ACTIONS_MUTATION = new Set([
  "facturer",
  "facturer-bons",
  "facturer_situation",
  "facturer_solde",
  "supprimer",
  "archiver",
  "emettre",
  "valider",
  "envoyer",
]);

/** Détermine de façon stricte si un clic sur cet élément risquerait d'écrire en base SQLite. */
export function estElementMutation(el: HTMLElement): boolean {
  if (el.hasAttribute("data-groupe") || el.hasAttribute("data-menu")) {
    return false;
  }
  if (el instanceof HTMLButtonElement || el instanceof HTMLInputElement) {
    if (el.type === "submit") return true;
  }

  const dataAction = el.getAttribute("data-action")?.toLowerCase().trim() ?? "";
  if (dataAction && ACTIONS_MUTATION.has(dataAction)) {
    return true;
  }
  if (dataAction === "facturer_acompte") {
    return false;
  }

  const texte = nettoyerTexte(el.textContent || el.getAttribute("aria-label") || "");
  if (MOTIF_OUVERTURE_SURE.test(texte)) {
    return false;
  }
  if (el.tagName === "BUTTON" && MOTIF_MUTATION.test(texte)) {
    return true;
  }
  return false;
}

export function nettoyerReferences(): void {
  if (typeof document === "undefined") return;
  document.querySelectorAll(`[${ATTR_REF}]`).forEach((el) => el.removeAttribute(ATTR_REF));
}

export function trouverElementParRef(refId: string): HTMLElement | null {
  if (typeof document === "undefined" || !refId) return null;
  const propre = refId.replace(/[^a-zA-Z0-9_-]/g, "");
  if (!propre) return null;
  return document.querySelector<HTMLElement>(`[${ATTR_REF}="${propre}"]`);
}

/**
 * Détecte les erreurs de validation, alertes et mentions obligatoires manquantes actuellement
 * visibles dans `<main>` (alimente le mode « Docteur des erreurs »).
 */
export function detecterErreursVisibles(): string[] {
  if (typeof document === "undefined") return [];
  const racine = document.querySelector<HTMLElement>("main") ?? document.body;
  const trouvees: string[] = [];
  const vues = new Set<string>();

  const ajouter = (texte: string) => {
    const propre = tronquer(nettoyerTexte(texte), 180);
    if (propre && !vues.has(propre) && trouvees.length < 10) {
      vues.add(propre);
      trouvees.push(propre);
    }
  };

  racine
    .querySelectorAll<HTMLElement>('.champ-erreur, [role="alert"], [data-formulaire="erreur"], [data-tableau="mentions"]')
    .forEach((n) => {
      if (!estVisible(n) || n.closest("[data-clippy]")) return;
      const msg = nettoyerTexte(n.textContent || "");
      if (!msg) return;
      const champ = n.closest("app-champ");
      const lib = champ?.querySelector("label")?.textContent;
      ajouter(lib ? `${nettoyerTexte(lib)} : ${msg}` : msg);
    });

  return trouvees;
}

/**
 * Observe l'écran actuellement affiché dans `<main>` + le menu latéral visible (`<aside>`)
 * et produit une carte sémantique légère et anonymisée.
 */
export function observerEcran(route: string): EtatEcran {
  if (typeof document === "undefined") {
    return { route, titrePage: "", texteResume: "", erreursVisibles: [], elements: [] };
  }

  nettoyerReferences();
  const racine = document.querySelector<HTMLElement>("main") ?? document.body;
  const titrePage = nettoyerTexte(racine.querySelector("h1")?.textContent ?? document.title ?? "");
  const erreursVisibles = detecterErreursVisibles();

  const morceauxResume: string[] = [];
  racine.querySelectorAll<HTMLElement>("h2, [role='note'], p.text-center").forEach((n) => {
    if (!estVisible(n) || n.closest("[data-clippy]")) return;
    const t = nettoyerTexte(n.textContent || "");
    if (t && t.length <= 160 && morceauxResume.length < 8) {
      morceauxResume.push(t);
    }
  });

  const selecteurMain = [
    "button",
    "a[href]",
    "input:not([type='hidden'])",
    "select",
    "textarea",
    "[data-formulaire='prix']",
    "app-grille-lignes",
    "app-choix-client",
    "section[data-facture]",
    "[data-transition]",
  ].join(",");

  const noeudsMain = Array.from(racine.querySelectorAll<HTMLElement>(selecteurMain));
  const noeudsMenu = Array.from(
    document.querySelectorAll<HTMLElement>("aside [data-groupe], aside [data-menu]"),
  );

  const elements: ElementEcran[] = [];
  let compteur = 0;

  const ajouterElement = (el: HTMLElement, depuisMenu: boolean) => {
    if (elements.length >= 85) return;
    if (el.closest("[data-clippy]")) return;
    if (!estVisible(el)) return;

    const libelleBrut = libelleElement(el);
    if (!libelleBrut) return;
    const libelle = depuisMenu ? `[menu] ${libelleBrut}` : libelleBrut;

    compteur += 1;
    const refId = `e${compteur}`;
    el.setAttribute(ATTR_REF, refId);

    const balise = el.tagName.toLowerCase();
    const typeChamp =
      el instanceof HTMLInputElement || el instanceof HTMLButtonElement ? el.type || null : null;

    const options =
      el instanceof HTMLSelectElement
        ? Array.from(el.options)
            .slice(0, 12)
            .map((o) => {
              const t = nettoyerTexte(o.textContent || "");
              return o.value && o.value !== t ? `${o.value}: ${t}` : t;
            })
            .filter(Boolean)
        : [];

    const routeLien = el instanceof HTMLAnchorElement ? el.getAttribute("href") : null;
    const desactive =
      (el instanceof HTMLButtonElement ||
        el instanceof HTMLInputElement ||
        el instanceof HTMLSelectElement ||
        el instanceof HTMLTextAreaElement) &&
      el.disabled;

    const rempli =
      (el instanceof HTMLInputElement && el.type !== "password" && el.type !== "checkbox" && el.type !== "radio" && el.value.trim().length > 0) ||
      (el instanceof HTMLTextAreaElement && el.value.trim().length > 0) ||
      (el instanceof HTMLSelectElement && el.value !== "" && el.value !== "0: null");

    const invalide = el.getAttribute("aria-invalid") === "true";

    elements.push({
      refId,
      balise,
      typeChamp,
      libelle: tronquer(libelle, 90),
      options,
      route: routeLien,
      rempli,
      invalide,
      mutation: estElementMutation(el),
      desactive,
    });
  };

  noeudsMain.forEach((el) => ajouterElement(el, false));
  noeudsMenu.forEach((el) => ajouterElement(el, true));

  return {
    route,
    titrePage: tronquer(titrePage, 100),
    texteResume: tronquer(morceauxResume.join(" · "), 450),
    erreursVisibles,
    elements,
  };
}

function libelleElement(el: HTMLElement): string {
  const aria = el.getAttribute("aria-label");
  if (aria?.trim()) return nettoyerTexte(aria);

  if (el.id) {
    const lab = document.querySelector<HTMLLabelElement>(`label[for="${CSS.escape(el.id)}"]`);
    if (lab?.textContent?.trim()) return nettoyerTexte(lab.textContent);
  }

  const champ = el.closest("app-champ");
  if (champ) {
    const lab = champ.querySelector("label");
    if (lab?.textContent?.trim()) return nettoyerTexte(lab.textContent);
  }

  if (el instanceof HTMLInputElement && el.type === "radio") {
    const parentLabel = el.closest("label");
    if (parentLabel?.textContent?.trim()) {
      return `${nettoyerTexte(parentLabel.textContent)} (${el.value})`;
    }
  }

  if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) {
    if (el.placeholder?.trim()) return nettoyerTexte(el.placeholder);
    if (el.name?.trim()) return el.name;
    if (el.id) return el.id;
  }

  if (el instanceof HTMLSelectElement) {
    if (el.name?.trim()) return el.name;
    if (el.id) return el.id;
  }

  if (el.matches("[data-formulaire='prix']")) return "Récapitulatif coût, prix de vente et marge";
  if (el.matches("app-grille-lignes")) return "Grille de lignes du document";
  if (el.matches("app-choix-client")) return "Sélecteur de client";
  if (el.matches("section[data-facture]")) {
    const h2 = el.querySelector("h2")?.textContent;
    if (h2) return `Section : ${nettoyerTexte(h2)}`;
  }

  const txt = nettoyerTexte(el.textContent || "");
  if (txt) {
    const contrat = el.closest<HTMLElement>("[data-contrat]")?.getAttribute("data-contrat");
    if (contrat && el.tagName === "BUTTON") {
      return `${txt} (${contrat})`;
    }
    return txt;
  }

  return "";
}

function estVisible(el: HTMLElement): boolean {
  if (el.hidden) return false;
  if (el.classList.contains("sr-only")) return true;
  const style = typeof window !== "undefined" ? window.getComputedStyle(el) : null;
  if (style && (style.display === "none" || style.visibility === "hidden")) return false;
  return true;
}

function nettoyerTexte(s: string): string {
  return s.replace(/\s+/g, " ").trim();
}

function tronquer(s: string, max: number): string {
  return s.length > max ? `${s.slice(0, max - 1)}…` : s;
}
