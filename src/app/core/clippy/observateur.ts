import { ElementEcran, EtatEcran } from "./clippy.model";

const ATTR_REF = "data-clippy-ref";

/** Motifs de boutons susceptibles d'écrire, émettre, envoyer ou supprimer en base. */
const MOTIF_MUTATION =
  /\b(enregistrer|valider|émettre|emettre|supprimer|archiver|restaurer|envoyer|transmettre|confirmer|importer|clôturer|cloturer|finaliser|sauvegarder|effacer|annuler la facture|facturer la sélection|créer la|creer la|créer le|creer le|dupliquer)\b/i;

/** Boutons sûrs qui ouvrent seulement un formulaire/panneau/modale/menu sans rien écrire en base. */
const MOTIF_OUVERTURE_SURE =
  /(…|\.\.\.|^nouveau\b|^nouvelle\b|^modifier\b|^essayer\b|^configurer\b|^aperçu|^apercu|^rejouer|^voir\b|^ajouter une ligne|^ajouter un titre|^sous-total|^vérifier l'annuaire|^valider avant envoi|^actualiser)/i;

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
  // Règlements (phase 6B) : bordereau validé, rejet d'un règlement.
  "valider-remise",
  "confirmer-rejet",
  // Relances (phase 6C) : faire et envoyer les relances, suspendre celles d'un client.
  "generer-relances",
  "renvoyer-relance",
  "suspendre-relances",
]);

/** Actions d'ouverture de boîte de dialogue sûres (n'envoient ni n'écrivent rien avant confirmation dans la modale). */
const ACTIONS_OUVERTURE_SURE = new Set([
  "facturer_acompte",
  // Ouvre le formulaire d'acompte prérempli : rien n'est écrit avant « Créer la facture ».
  "facturer_acompte_recu",
  "envoyer_email",
  "envoyer_pdp",
  "apercu",
  // Ouvre la boîte d'envoi du relevé : rien ne part avant « Envoyer » (phase 6D).
  "envoyer-releve",
]);

/** Détermine de façon stricte si un clic sur cet élément risquerait d'écrire en base SQLite ou d'envoyer un flux réseau irréversible. */
export function estElementMutation(el: HTMLElement): boolean {
  if (el.hasAttribute("data-groupe") || el.hasAttribute("data-menu")) {
    return false;
  }
  if (el instanceof HTMLButtonElement || el instanceof HTMLInputElement) {
    if (el.type === "submit") return true;
  }

  // Boutons d'envoi définitif à l'intérieur des modales Email / Super PDP / Sauvegarde.
  if (
    el.getAttribute("data-envoi") === "envoyer" ||
    el.getAttribute("data-envoi-pdp") === "envoyer" ||
    el.getAttribute("data-pdp") === "effacer-secret" ||
    el.getAttribute("data-confirmation") === "confirmer"
  ) {
    return true;
  }

  const dataAction = el.getAttribute("data-action")?.toLowerCase().trim() ?? "";
  if (dataAction && ACTIONS_OUVERTURE_SURE.has(dataAction)) {
    return false;
  }
  if (dataAction && ACTIONS_MUTATION.has(dataAction)) {
    return true;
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

/** Retourne la boîte de dialogue `<dialog open>` active hors Clippy, si elle existe. */
export function modaleActive(): HTMLDialogElement | null {
  if (typeof document === "undefined") return null;
  const ouvertes = Array.from(document.querySelectorAll<HTMLDialogElement>("dialog[open]")).filter(
    (d) => !d.closest("[data-clippy]"),
  );
  return ouvertes.length ? ouvertes[ouvertes.length - 1] : null;
}

/**
 * Détecte les erreurs de validation, alertes et mentions obligatoires manquantes actuellement
 * visibles dans la modale ouverte (prioritaire) ou dans `<main>` (alimente le « Docteur des erreurs »).
 */
export function detecterErreursVisibles(): string[] {
  if (typeof document === "undefined") return [];
  const racines: HTMLElement[] = [];
  const modale = modaleActive();
  if (modale) racines.push(modale);
  const main = document.querySelector<HTMLElement>("main");
  if (main) racines.push(main);
  if (!racines.length && document.body) racines.push(document.body);

  const trouvees: string[] = [];
  const vues = new Set<string>();

  const ajouter = (texte: string) => {
    const propre = tronquer(nettoyerTexte(texte), 180);
    if (propre && !vues.has(propre) && trouvees.length < 10) {
      vues.add(propre);
      trouvees.push(propre);
    }
  };

  for (const racine of racines) {
    racine
      .querySelectorAll<HTMLElement>(
        '.champ-erreur, [role="alert"], [data-formulaire="erreur"], [data-tableau="mentions"]',
      )
      .forEach((n) => {
        if (!estVisible(n) || n.closest("[data-clippy]")) return;
        const msg = nettoyerTexte(n.textContent || "");
        if (!msg) return;
        const champ = n.closest("app-champ");
        const lib = champ?.querySelector("label")?.textContent;
        ajouter(lib ? `${nettoyerTexte(lib)} : ${msg}` : msg);
      });
  }

  return trouvees;
}

const SELECTEUR_INTERACTIFS = [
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

/**
 * Observe l'écran actuellement affiché : priorise un `<dialog open>` actif, inclut les overlays CDK
 * (ex. autocomplétion d'adresses BAN), puis `<main>` et le menu latéral visible (`<aside>`).
 */
export function observerEcran(route: string): EtatEcran {
  if (typeof document === "undefined") {
    return { route, titrePage: "", texteResume: "", erreursVisibles: [], elements: [] };
  }

  nettoyerReferences();
  const modale = modaleActive();
  const racine = document.querySelector<HTMLElement>("main") ?? document.body;
  const titreModale = modale ? nettoyerTexte(modale.querySelector("h2, h1")?.textContent ?? "") : "";
  const titreBase = nettoyerTexte(racine.querySelector("h1")?.textContent ?? document.title ?? "");
  const titrePage = titreModale ? `${titreModale} (modale sur ${titreBase})` : titreBase;
  const erreursVisibles = detecterErreursVisibles();

  const morceauxResume: string[] = [];
  const sourceResume = modale ?? racine;
  sourceResume.querySelectorAll<HTMLElement>("h2, [role='note'], p.text-center").forEach((n) => {
    if (!estVisible(n) || n.closest("[data-clippy]")) return;
    const t = nettoyerTexte(n.textContent || "");
    if (t && t.length <= 160 && morceauxResume.length < 8) {
      morceauxResume.push(t);
    }
  });

  const noeudsModale = modale ? Array.from(modale.querySelectorAll<HTMLElement>(SELECTEUR_INTERACTIFS)) : [];
  const noeudsOverlay = Array.from(
    document.querySelectorAll<HTMLElement>(".cdk-overlay-container [role='option'], .cdk-overlay-container button"),
  );
  const noeudsMain = Array.from(racine.querySelectorAll<HTMLElement>(SELECTEUR_INTERACTIFS));
  const noeudsMenu = Array.from(
    document.querySelectorAll<HTMLElement>("aside [data-groupe], aside [data-menu]"),
  );

  const elements: ElementEcran[] = [];
  const vus = new Set<HTMLElement>();
  let compteur = 0;

  const ajouterElement = (el: HTMLElement, options: { depuisMenu?: boolean; dansModale?: boolean }) => {
    if (elements.length >= 85) return;
    if (vus.has(el)) return;
    if (el.closest("[data-clippy]")) return;
    if (!estVisible(el)) return;

    const libelleBrut = libelleElement(el);
    if (!libelleBrut) return;
    const libelle = options.depuisMenu ? `[menu] ${libelleBrut}` : libelleBrut;

    vus.add(el);
    compteur += 1;
    const refId = `e${compteur}`;
    el.setAttribute(ATTR_REF, refId);

    const balise = el.tagName.toLowerCase();
    const typeChamp =
      el instanceof HTMLInputElement || el instanceof HTMLButtonElement ? el.type || null : null;

    const listeOptions =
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

    const estCheckable =
      el instanceof HTMLInputElement && (el.type === "checkbox" || el.type === "radio");
    const coche = estCheckable ? el.checked : null;

    const selection =
      el instanceof HTMLSelectElement && el.selectedIndex >= 0
        ? nettoyerTexte(el.options[el.selectedIndex]?.textContent || "") || null
        : null;

    const rempli =
      (el instanceof HTMLInputElement &&
        el.type !== "password" &&
        el.type !== "checkbox" &&
        el.type !== "radio" &&
        el.value.trim().length > 0) ||
      (el instanceof HTMLTextAreaElement && el.value.trim().length > 0) ||
      (el instanceof HTMLSelectElement && el.value !== "" && el.value !== "0: null");

    const invalide = el.getAttribute("aria-invalid") === "true";

    elements.push({
      refId,
      balise,
      typeChamp,
      libelle: tronquer(libelle, 90),
      options: listeOptions,
      route: routeLien,
      rempli,
      invalide,
      mutation: estElementMutation(el),
      desactive,
      coche,
      selection: selection ? tronquer(selection, 60) : null,
      dansModale: !!options.dansModale,
    });
  };

  // Ordre de priorité : modale ouverte -> overlays CDK (suggestions BAN) -> écran principal -> menu latéral.
  noeudsModale.forEach((el) => ajouterElement(el, { dansModale: true }));
  noeudsOverlay.forEach((el) => ajouterElement(el, { dansModale: !!modale }));
  if (!modale) {
    noeudsMain.forEach((el) => ajouterElement(el, {}));
    noeudsMenu.forEach((el) => ajouterElement(el, { depuisMenu: true }));
  }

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

  if (el instanceof HTMLInputElement && (el.type === "radio" || el.type === "checkbox")) {
    const parentLabel = el.closest("label");
    if (parentLabel?.textContent?.trim()) {
      const txt = nettoyerTexte(parentLabel.textContent);
      return el.type === "radio" ? `${txt} (${el.value})` : txt;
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
