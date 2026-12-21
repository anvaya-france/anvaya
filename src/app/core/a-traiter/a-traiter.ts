import type { IconName } from "../../shared/icon.component";
import { selonNombre } from "../i18n/pluriel";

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
  /** Exercices terminés, avec des ventes ou des encaissements, sans archive fiscale. */
  exercicesSansArchive?: number | null;
  /** Libellés des mentions légales absentes de la fiche entreprise. */
  mentionsManquantes: string[];
  /** Version d'anvaya disponible au téléchargement, s'il y en a une. */
  miseAJour?: string | null;
}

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
    texte: selonNombre(n, {
      one: $localize`${n}:nombre: client à relancer`,
      other: $localize`${n}:nombre: clients à relancer`,
    }),
    detail: $localize`Factures impayées arrivées à une étape de relance.`,
    lien: "/relances/a-faire",
  }));
  si(s.facturesFournisseursEnRetard, (n) => ({
    id: "fournisseurs-retard",
    icone: "clock",
    urgent: true,
    texte: selonNombre(n, {
      one: $localize`${n}:nombre: facture fournisseur en retard`,
      other: $localize`${n}:nombre: factures fournisseurs en retard`,
    }),
    detail: $localize`Échéance de paiement dépassée.`,
    lien: "/factures-fournisseurs-a-payer",
  }));
  si(s.refusPlateforme, (n) => ({
    id: "refus-plateforme",
    icone: "alert-circle",
    urgent: true,
    texte: selonNombre(n, {
      one: $localize`${n}:nombre: facture refusée par la plateforme`,
      other: $localize`${n}:nombre: factures refusées par la plateforme`,
    }),
    detail: $localize`:avoir (document)|Facture refusée par la plateforme:À annuler par un avoir, puis à refaire.`,
    lien: "/factures-a-transmettre",
  }));
  si(s.aTransmettre, (n) => ({
    id: "a-transmettre",
    icone: "send",
    urgent: false,
    texte: selonNombre(n, {
      one: $localize`${n}:nombre: facture à transmettre`,
      other: $localize`${n}:nombre: factures à transmettre`,
    }),
    detail: $localize`Transmission à la plateforme obligatoire.`,
    lien: "/factures-a-transmettre",
  }));
  si(s.facturesRecues, (n) => ({
    id: "factures-recues",
    icone: "inbox",
    urgent: false,
    texte: selonNombre(n, {
      one: $localize`${n}:nombre: facture reçue à traiter`,
      other: $localize`${n}:nombre: factures reçues à traiter`,
    }),
    detail: $localize`:accord avec « facture »|Factures reçues par la plateforme:Reçues par la plateforme, à enregistrer ou refuser.`,
    lien: "/factures-recues",
  }));
  si(s.devisExpires, (n) => ({
    id: "devis-expires",
    icone: "file-text",
    urgent: false,
    texte: selonNombre(n, {
      one: $localize`${n}:nombre: devis expiré sans réponse`,
      other: $localize`${n}:nombre: devis expirés sans réponse`,
    }),
    detail: $localize`Validité dépassée : relancez le client ou classez le devis.`,
    lien: "/devis",
  }));
  si(s.exercicesSansArchive ?? null, (n) => ({
    id: "archives-fiscales",
    icone: "archive",
    urgent: false,
    texte: selonNombre(n, {
      one: $localize`${n}:nombre: exercice terminé sans archive fiscale`,
      other: $localize`${n}:nombre: exercices terminés sans archive fiscale`,
    }),
    detail: $localize`La loi anti-fraude demande au moins une archive par exercice (Aide › Conformité).`,
    lien: "/conformite",
  }));
  if (s.miseAJour) {
    elements.push({
      id: "mise-a-jour",
      icone: "download",
      urgent: false,
      texte: $localize`anvaya ${s.miseAJour}:version: est disponible`,
      detail: $localize`Installer la mise à jour (Aide › Informations).`,
      lien: "/a-propos",
    });
  }
  if (s.mentionsManquantes.length) {
    elements.push({
      id: "mentions",
      icone: "info",
      urgent: false,
      texte: $localize`Mentions légales manquantes`,
      detail: s.mentionsManquantes.join(", "),
      lien: "/parametres/societe",
    });
  }
  return elements.sort((a, b) => Number(b.urgent) - Number(a.urgent));
}
