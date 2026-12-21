import { ElementEcran, EtatEcran, NatureElement } from "./clippy.model";
import { langueCourante } from "../i18n/langue";
import { libelleFiche, masquerRoute, masquerTexte } from "./masquer";

const ATTR_REF = "data-clippy-ref";

/**
 * Libellés de boutons, par langue de l'interface (docs/i18n.md) : un bouton sans `data-action`
 * connu est classé d'après son texte. Le français vaut toujours ; la langue de l'interface s'y
 * ajoute. `observateur-langues.spec.ts` vérifie que chaque libellé français « écriture » reste
 * « écriture » une fois traduit : un traducteur ne peut pas ouvrir une brèche sans faire échouer
 * les tests.
 */
export interface MotifsBoutons {
  /** Boutons qui écrivent, émettent, envoient ou suppriment. */
  mutation: RegExp;
  /** Sûrs même s'ils contiennent un verbe d'écriture (« Valider avant envoi » ne fait que vérifier). */
  ouverturePrioritaire: RegExp;
  /** Ouvrent seulement un formulaire, un panneau, une boîte de dialogue ou un menu. */
  ouvertureSure: RegExp;
}

export const MOTIFS_BOUTONS: Record<"fr" | "en-GB" | "es-ES", MotifsBoutons> = {
  fr: {
    mutation:
      /\b(enregistrer|valider|émettre|emettre|supprimer|archiver|restaurer|envoyer|transmettre|confirmer|importer|clôturer|cloturer|finaliser|sauvegarder|effacer|annuler la facture|facturer la sélection|créer la|creer la|créer le|creer le|dupliquer|livrer|désactiver|desactiver|réactiver|reactiver|installer|publier|republier|annuler la publication|accepter le nouveau prix)\b/i,
    ouverturePrioritaire: /^(valider avant envoi|vérifier l'annuaire|verifier l'annuaire)/i,
    ouvertureSure:
      /((…|\.\.\.)$|^nouveau\b|^nouvelle\b|^modifier\b|^essayer\b|^configurer\b|^aperçu|^apercu|^rejouer|^voir\b|^ajouter une ligne|^ajouter un titre|^sous-total|^vérifier l'annuaire|^valider avant envoi|^actualiser)/i,
  },
  "en-GB": {
    mutation:
      /\b(save|validate|unvalidate|issue|delete|remove|archive|restore|send|submit|confirm|import|close|finalise|finalize|back up|erase|clear|discard|leave without saving|cancel (the )?invoice|invoice (the )?selection|create|record|duplicate|deliver|deactivate|reactivate|disable|enable|turn off|turn (back )?on|install|publish|republish|unpublish|cancel (the )?publication|accept (the )?new price|apply|post)\b/i,
    ouverturePrioritaire: /^(validate before sending|check the directory)/i,
    ouvertureSure: /((…|\.\.\.)$|^new\b|^edit\b|^try\b|^configure\b|^set up\b|^preview|^replay|^view\b|^see\b|^add a line|^add a heading|^subtotal|^check the directory|^validate before sending|^refresh)/i,
  },
  "es-ES": {
    mutation:
      /(?<![\p{L}])(guardar|validar|desvalidar|registrar|emitir|enviarme|republicar|entrega|eliminar|borrar|archivar|restaurar|enviar|transmitir|confirmar|importar|cerrar|finalizar|hacer copia|anular la factura|facturar la selección|crear el|crear la|crear los|crear las|duplicar|entregar|desactivar|reactivar|instalar|publicar|volver a publicar|anular la publicación|aceptar el nuevo precio|aplicar|contabilizar)(?![\p{L}])/iu,
    ouverturePrioritaire: /^(validar antes del envío|comprobar el directorio)/i,
    ouvertureSure: /((…|\.\.\.)$|^nuevo\b|^nueva\b|^editar\b|^modificar\b|^probar\b|^configurar\b|^vista previa|^repetir|^ver\b|^añadir una línea|^añadir un título|^subtotal|^comprobar el directorio|^validar antes del envío|^actualizar)/iu,
  },
};

/** Les motifs du français et de la langue de l'interface. */
function motifs(): MotifsBoutons[] {
  const langue = langueCourante();
  return langue === "en-GB" || langue === "es-ES" ? [MOTIFS_BOUTONS.fr, MOTIFS_BOUTONS[langue]] : [MOTIFS_BOUTONS.fr];
}

/** Classe un libellé de bouton seul : écriture, ouverture, ou inconnu (`null`). */
export function natureLibelle(texte: string, liste: MotifsBoutons[] = motifs()): "ecriture" | "ouverture" | null {
  if (liste.some((m) => m.ouverturePrioritaire.test(texte))) return "ouverture";
  if (liste.some((m) => m.mutation.test(texte))) return "ecriture";
  if (liste.some((m) => m.ouvertureSure.test(texte))) return "ouverture";
  return null;
}

/** Actions qui écrivent (même dans un formulaire). */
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
  "livrer",
  "partiel",
  "annulation",
  // Règlements (phase 6B) : bordereau validé, rejet d'un règlement ; correction (le règlement est
  // annulé et remplacé, conformité anti-fraude).
  "valider-remise",
  "confirmer-rejet",
  "enregistrer-correction",
  // Conformité : une vérification qui trouve une anomalie la scelle ; le nom de l'opérateur.
  "verifier-conformite",
  "enregistrer-operateur",
  // Archives fiscales : une archive générée est scellée ; vérifier ouvre le choix d'un fichier.
  "generer-archive",
  // Destinations hors site (FTPS, SFTP) : envoi, test, enregistrement, restauration, retrait.
  "envoyer-destination",
  "tester-destination",
  "enregistrer-destination",
  "restaurer-destination",
  "supprimer-destination",
  // Horodatage chez un tiers : envoi réseau et réglage scellé.
  "horodater-maintenant",
  "basculer-horodatage",
  "enregistrer-autorite",
  "verifier-archive",
  // Relances (phase 6C) : faire et envoyer les relances, suspendre celles d'un client.
  "generer-relances",
  "renvoyer-relance",
  "suspendre-relances",
  // Achats (phase 7A) : ces boutons écrivent tout de suite, sans panneau de confirmation.
  "accepter_commander",
  "marquer_envoyee",
  "rouvrir",
  // Réceptions (phase 7B) : « Réceptionner » crée une réception en brouillon.
  "receptionner",
  // Factures fournisseurs (phase 7C) : chacun écrit tout de suite (le choix du fichier compris).
  "enregistrer_facture",
  "creer_avoir_fournisseur",
  "facturer_selection",
  "joindre_piece",
  "mettre_a_jour_prix",
  // Paiements fournisseurs (phase 7D).
  "preparer_virement",
  "marquer_exporte",
  "enregistrer_fichier",
  // Factures reçues (phase 7E) : la facture d'achat préparée, la réponse envoyée au fournisseur,
  // le fichier reçu écrit sur le disque.
  "enregistrer-recue",
  "envoyer-reponse",
  "enregistrer-fichier-recu",
  // Comptabilité (phase 10) : « Tout recalculer » refait les écritures pas encore validées ;
  // écritures saisies enregistrées ou supprimées (10C).
  "recalculer-compta",
  "enregistrer-ecriture",
  "enregistrer-saisie",
  "supprimer-ecriture",
  // Lettrage et validation (10D) : la validation est définitive.
  "lettrer",
  "delettrer",
  "lettrer-par-montant",
  "valider-ecritures",
  // Opérations sur les prix (étape U6) : changent de nombreux prix d'un coup.
  "creer-operation-prix",
  "appliquer-operation-prix",
  "annuler-operation-prix",
  "creer-exercice-suivant",
  // Rapprochement bancaire (10E) : import, pointage, écritures créées depuis le relevé.
  "importer-releve",
  "importer-csv",
  "pointer",
  "pointer-auto",
  "pointer-anterieures",
  "ecritures-connues",
  "depointer",
  "creer-ecriture-operation",
  "supprimer-releve",
  // Exports et imports (10F) : un fichier écrit (et la date d'export posée), des écritures importées.
  "exporter-compta",
  "importer-compta",
  "annuler-import",
  // Sociétés (phase 14) : ouvrir une autre société recharge l'application ; créer, ajouter (choix
  // d'un fichier) et retirer changent la liste des sociétés.
  "changer-societe",
  "creer-societe",
  "retirer-societe",
  "ajouter-societe-sauvegarde",
]);

/** Boutons qui ouvrent un panneau ou une boîte de dialogue : rien n'est écrit avant sa confirmation. */
const ACTIONS_OUVERTURE_SURE = new Set([
  // Ouvrent le dialogue d'une destination hors site, ou la liste de ses sauvegardes.
  "ajouter-destination",
  "modifier-destination",
  "lister-destination",
  "facturer_acompte",
  // Ouvre le formulaire d'acompte prérempli : rien n'est écrit avant « Créer la facture ».
  "facturer_acompte_recu",
  "envoyer_email",
  "envoyer_pdp",
  "apercu",
  // Ouvre la boîte d'envoi du relevé : rien ne part avant « Envoyer » (phase 6D).
  "envoyer-releve",
  // Ouvrent un panneau de confirmation ou un formulaire.
  "accepter",
  "refuser",
  "imputer",
  "rejeter",
  "rembourser",
  // Règlements : « Corriger… » ouvre la correction, « Annuler… » demande le motif ; rien n'est
  // écrit avant « Enregistrer la correction » ou la confirmation.
  "corriger",
  "abandonner-correction",
  "annuler-reglement",
  "annuler-remboursement",
  // Conformité : ouvre la confirmation, rien n'est écrit avant elle.
  "declarer-essai",
  // Ouvre « Commander aux fournisseurs » : rien n'est créé avant « Créer les commandes » (phase 7A).
  "commander_fournisseurs",
  // Paiements fournisseurs (phase 7D) : ouvrent un formulaire ou un panneau, rien n'est écrit.
  "payer_selection",
  "virement_sepa",
  "debite_le",
  "remboursement_recu",
  // Factures reçues (phase 7E) : ouvrent la boîte de réponse, rien ne part avant « Envoyer ».
  "reponse-approuvee",
  "reponse-en_litige",
  "reponse-refusee",
  "reponse-paiement_transmis",
]);

/** Marqueurs des boutons d'envoi définitif (modales Email, Super PDP, confirmation). */
function estEnvoiDefinitif(el: HTMLElement): boolean {
  return (
    el.getAttribute("data-envoi") === "envoyer" ||
    el.getAttribute("data-envoi-pdp") === "envoyer" ||
    el.getAttribute("data-pdp") === "effacer-secret" ||
    el.getAttribute("data-confirmation") === "confirmer"
  );
}

/**
 * Champ où Clippy peut saisir ou choisir : dans un formulaire ou une boîte de dialogue (rien
 * n'est enregistré avant « Enregistrer »), ou une recherche, un filtre de liste, une date, une
 * liste de suggestions. Un champ hors formulaire peut enregistrer à chaque changement : non.
 */
function estChampLibre(el: HTMLElement): boolean {
  if (el.closest("form, dialog, app-liste")) return true;
  if (el.getAttribute("role") === "combobox") return true;
  return el instanceof HTMLInputElement && ["search", "date", "month"].includes(el.type);
}

/**
 * Nature d'un élément pour Clippy (liste blanche) : il ne clique que sur la navigation et les
 * boutons qui ouvrent quelque chose, ne saisit que dans les champs libres ; tout le reste est
 * `ecriture` et se surligne seulement. Un bouton inconnu est donc protégé d'office.
 */
export function natureElement(el: HTMLElement): NatureElement {
  if (estEnvoiDefinitif(el)) return "ecriture";
  const dataAction = el.getAttribute("data-action")?.toLowerCase().trim() ?? "";
  if (dataAction && ACTIONS_MUTATION.has(dataAction)) return "ecriture";

  if (el.hasAttribute("data-groupe") || el.hasAttribute("data-menu") || el.getAttribute("role") === "tab") return "navigation";
  if (el instanceof HTMLAnchorElement && el.hasAttribute("href")) return "navigation";

  const estBouton = el instanceof HTMLButtonElement || (el instanceof HTMLInputElement && ["submit", "button", "reset", "image"].includes(el.type));
  if (el instanceof HTMLInputElement || el instanceof HTMLSelectElement || el instanceof HTMLTextAreaElement) {
    if (!estBouton) return estChampLibre(el) ? "champ" : "ecriture";
  }
  if (!estBouton) return "repere";

  const bouton = el as HTMLButtonElement | HTMLInputElement;
  // Un bouton d'envoi n'enregistre que dans un formulaire (hors formulaire, « submit » ne fait rien).
  if (bouton.type === "submit" && (bouton.form || el.closest("form"))) return "ecriture";
  if (dataAction && ACTIONS_OUVERTURE_SURE.has(dataAction)) return "ouverture";
  if (el.hasAttribute("aria-haspopup") || el.hasAttribute("aria-expanded")) return "ouverture";
  const texte = nettoyerTexte(el.textContent || el.getAttribute("aria-label") || (el instanceof HTMLInputElement ? el.value : ""));
  const parLibelle = natureLibelle(texte);
  if (parLibelle) return parLibelle;
  // Dans un formulaire, un bouton qui n'envoie pas change seulement la saisie (ajouter une adresse…).
  if (el.closest("form")) return "ouverture";
  return "ecriture";
}

/** Un clic ou une saisie sur cet élément pourrait-il écrire en base ou envoyer quelque chose ? */
export function estElementMutation(el: HTMLElement): boolean {
  return natureElement(el) === "ecriture";
}

/** Clippy peut-il faire cette action sur cet élément (sinon il le surligne seulement) ? */
export function actionPermise(type: "cliquer" | "saisir" | "choisir", el: HTMLElement): boolean {
  const nature = natureElement(el);
  if (type === "cliquer") {
    if (el instanceof HTMLInputElement && (el.type === "checkbox" || el.type === "radio")) return nature === "champ";
    return nature === "navigation" || nature === "ouverture";
  }
  return nature === "champ";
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

/** Numéro de pièce (FA2026-00007, RG2026-00004) : pas une donnée personnelle, il reste. */
const NUMERO_PIECE = /^[A-Z]{1,4}\d{4}-\d{3,6}$/;

/**
 * Noms affichés à ne pas envoyer : le texte des liens vers une fiche (« Jean Dupont » pour
 * `/clients/12`) et le titre d'une page de fiche, avec le type qui les remplace. Ils sont
 * remplacés partout, libellés accessibles compris (« Actions pour Jean Dupont » →
 * « Actions pour Fiche client »). Les plus longs d'abord.
 */
function nomsDeLEcran(route: string): [string, string][] {
  const noms = new Map<string, string>();
  document.querySelectorAll<HTMLAnchorElement>("a[href]").forEach((a) => {
    const type = libelleFiche(a.getAttribute("href"));
    const texte = nettoyerTexte(a.textContent || "");
    if (type && texte.length >= 3 && texte !== type && !NUMERO_PIECE.test(texte)) noms.set(texte, type);
  });
  const typePage = libelleFiche(route);
  const titre = nettoyerTexte(document.querySelector("main h1")?.textContent ?? "");
  if (typePage && titre.length >= 3 && !NUMERO_PIECE.test(titre)) noms.set(titre, typePage);
  return [...noms].sort((a, b) => b[0].length - a[0].length);
}

/** Masque un texte de l'écran : noms des fiches, puis montants, emails, téléphones, numéros. */
function masqueur(noms: [string, string][]): (texte: string) => string {
  return (texte) => {
    let t = texte;
    for (const [nom, type] of noms) {
      if (t.includes(nom)) t = t.split(nom).join(type);
    }
    return masquerTexte(t);
  };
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
  const masquer = masqueur(nomsDeLEcran(route));
  const modale = modaleActive();
  const racine = document.querySelector<HTMLElement>("main") ?? document.body;
  const titreModale = modale ? nettoyerTexte(modale.querySelector("h2, h1")?.textContent ?? "") : "";
  // Une fiche (client, facture…) est désignée par son type, jamais par le nom affiché.
  const titreBase = libelleFiche(route) ?? nettoyerTexte(racine.querySelector("h1")?.textContent ?? document.title ?? "");
  const titrePage = titreModale ? $localize`:Description de l'écran envoyée à l'assistant:${titreModale}:modale: (modale sur ${titreBase}:page:)` : titreBase;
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

    const routeLien = el instanceof HTMLAnchorElement ? el.getAttribute("href") : null;
    // Un lien vers une fiche porte le nom du client ou du document : on envoie son type.
    const libelleBrut = libelleFiche(routeLien) ?? masquer(libelleElement(el));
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
              const t = masquer(nettoyerTexte(o.textContent || ""));
              return o.value && o.value !== t ? `${masquer(o.value)}: ${t}` : t;
            })
            .filter(Boolean)
        : [];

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
        ? masquer(nettoyerTexte(el.options[el.selectedIndex]?.textContent || "")) || null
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
    const nature = natureElement(el);

    elements.push({
      refId,
      balise,
      typeChamp,
      libelle: tronquer(libelle, 90),
      options: listeOptions,
      route: masquerRoute(routeLien),
      rempli,
      invalide,
      mutation: nature === "ecriture",
      nature,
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
    titrePage: tronquer(masquer(titrePage), 100),
    texteResume: tronquer(masquer(morceauxResume.join(" · ")), 450),
    erreursVisibles: erreursVisibles.map(masquer),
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

  if (el.matches("[data-formulaire='prix']")) return $localize`:Description de l'écran envoyée à l'assistant:Récapitulatif coût, prix de vente et marge`;
  if (el.matches("app-grille-lignes")) return $localize`:Description de l'écran envoyée à l'assistant:Grille de lignes du document`;
  if (el.matches("app-choix-client")) return $localize`:Description de l'écran envoyée à l'assistant:Sélecteur de client`;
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
  // Chromium (WebView2) : tient compte des parents masqués (onglet fermé, groupe replié…).
  const verifier = (el as HTMLElement & { checkVisibility?: (o?: object) => boolean }).checkVisibility;
  if (typeof verifier === "function" && el.isConnected && !verifier.call(el, { visibilityProperty: true })) return false;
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
