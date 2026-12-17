import type { IconName } from "../../shared/icon.component";

/**
 * « À traiter » (cloche de la barre du haut) : ce qui attend une action, lu dans la base
 * (rien n'est synchronisé avec la plateforme pour le calculer). Chaque élément mène à l'écran
 * où le traiter.
 */
export interface ElementATraiter {
  id: string;
  icone: IconName;
  /** Urgent (retard, refus) ou simple rappel. */
  urgent: boolean;
  texte: string;
  detail: string;
  lien: string;
}

/** Ce que les écrans concernés savent déjà compter ; `null` : source illisible, ignorée. */
export interface SourcesATraiter {
  /** Clients à relancer aujourd'hui. */
  relances: number | null;
  /** Échéances de factures fournisseurs dépassées. */
  facturesFournisseursEnRetard: number | null;
  /** Factures reçues par la plateforme, ni enregistrées ni refusées. */
  facturesRecues: number | null;
  /** Factures dont la transmission à la plateforme est obligatoire et pas encore faite. */
  aTransmettre: number | null;
  /** Factures refusées ou rejetées par la plateforme. */
  refusPlateforme: number | null;
  /** Devis en attente dont la validité est dépassée. */
  devisExpires: number | null;
  /** Libellés des mentions légales absentes de la fiche entreprise. */
  mentionsManquantes: string[];
  /** Version d'anvaya disponible au téléchargement, s'il y en a une. */
  miseAJour?: string | null;
}

const pluriel = (n: number, singulier: string, plurielTexte: string) => `${n} ${n > 1 ? plurielTexte : singulier}`;

/** Les éléments à afficher, les plus urgents d'abord ; une source à zéro n'apparaît pas. */
export function elementsATraiter(s: SourcesATraiter): ElementATraiter[] {
  const elements: ElementATraiter[] = [];
  const si = (n: number | null, element: (n: number) => ElementATraiter) => {
    if (n) elements.push(element(n));
  };

  si(s.relances, (n) => ({
    id: "relances",
    icone: "mail",
    urgent: true,
    texte: `${pluriel(n, "client", "clients")} à relancer`,
    detail: "Factures impayées arrivées à une étape de relance.",
    lien: "/relances/a-faire",
  }));
  si(s.facturesFournisseursEnRetard, (n) => ({
    id: "fournisseurs-retard",
    icone: "clock",
    urgent: true,
    texte: `${pluriel(n, "facture fournisseur", "factures fournisseurs")} en retard`,
    detail: "Échéance de paiement dépassée.",
    lien: "/factures-fournisseurs-a-payer",
  }));
  si(s.refusPlateforme, (n) => ({
    id: "refus-plateforme",
    icone: "alert-circle",
    urgent: true,
    texte: `${pluriel(n, "facture refusée", "factures refusées")} par la plateforme`,
    detail: "À annuler par un avoir, puis à refaire.",
    lien: "/factures-a-transmettre",
  }));
  si(s.aTransmettre, (n) => ({
    id: "a-transmettre",
    icone: "send",
    urgent: false,
    texte: `${pluriel(n, "facture", "factures")} à transmettre`,
    detail: "Transmission à la plateforme obligatoire.",
    lien: "/factures-a-transmettre",
  }));
  si(s.facturesRecues, (n) => ({
    id: "factures-recues",
    icone: "inbox",
    urgent: false,
    texte: `${pluriel(n, "facture reçue", "factures reçues")} à traiter`,
    detail: "Reçues par la plateforme, à enregistrer ou refuser.",
    lien: "/factures-recues",
  }));
  si(s.devisExpires, (n) => ({
    id: "devis-expires",
    icone: "file-text",
    urgent: false,
    texte: `${pluriel(n, "devis expiré", "devis expirés")} sans réponse`,
    detail: "Validité dépassée : relancez le client ou classez le devis.",
    lien: "/devis",
  }));
  if (s.miseAJour) {
    elements.push({
      id: "mise-a-jour",
      icone: "download",
      urgent: false,
      texte: `anvaya ${s.miseAJour} est disponible`,
      detail: "Installer la mise à jour (Aide › Informations).",
      lien: "/a-propos",
    });
  }
  if (s.mentionsManquantes.length) {
    elements.push({
      id: "mentions",
      icone: "info",
      urgent: false,
      texte: "Mentions légales manquantes",
      detail: s.mentionsManquantes.join(", "),
      lien: "/parametres/societe",
    });
  }
  return elements.sort((a, b) => Number(b.urgent) - Number(a.urgent));
}
