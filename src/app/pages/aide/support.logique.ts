import type { IconName } from "../../shared/icon.component";

export const EMAIL_SUPPORT = "contact@anvaya.fr";
export const LIEN_ISSUES_GITHUB = "https://github.com/anvaya-france/anvaya/issues";
export const LIEN_DEPOT_GITHUB = "https://github.com/anvaya-france/anvaya";

export type CategorieSupport =
  | "bug"
  | "depannage"
  | "installation"
  | "migration"
  | "formation"
  | "pdp"
  | "sur-mesure";

export interface BesoinSupport {
  id: CategorieSupport;
  etiquette: string;
  titre: string;
  description: string;
  icone: IconName;
  sujetEmail: string;
  amorce: string;
}

export const BESOINS_SUPPORT: readonly BesoinSupport[] = [
  {
    id: "bug",
    etiquette: "Gratuit",
    titre: "Signaler un bug",
    description:
      "Un comportement anormal ou un message d'erreur ? Les bugs sont corrigés gratuitement tout au long de la vie du projet.",
    icone: "alert-circle",
    sujetEmail: "Signalement de bug",
    amorce: "Écran concerné :\nCe qui s'est passé :\nCe que j'attendais :",
  },
  {
    id: "depannage",
    etiquette: "Coup de main",
    titre: "Question ou blocage",
    description:
      "Facture d'acompte, réglage TVA, modèle PDF ou envoi Factur-X : expliquez ce qui vous bloque et on regarde ensemble.",
    icone: "info",
    sujetEmail: "Question / blocage sur anvaya",
    amorce: "Bonjour,\n\nJ'ai besoin d'un coup de main sur :",
  },
  {
    id: "installation",
    etiquette: "Mise en route",
    titre: "Installation & réglages",
    description:
      "Paramétrage de votre société, logo, modèles de devis/factures, emails Outlook ou SMTP, Google Drive et Clippy.",
    icone: "settings",
    sujetEmail: "Installation et mise en route",
    amorce: "Bonjour,\n\nJe souhaite être accompagné pour configurer anvaya (modèles, emails, sauvegardes…) :",
  },
  {
    id: "migration",
    etiquette: "Reprise",
    titre: "Import & migration de données",
    description:
      "Reprise propre de vos clients, fournisseurs, articles et tarifs depuis votre ancien logiciel ou vos fichiers Excel / CSV.",
    icone: "upload",
    sujetEmail: "Reprise de données / Migration",
    amorce: "Bonjour,\n\nJe souhaite reprendre mes données depuis mon ancien outil (clients, articles, tarifs…) :",
  },
  {
    id: "formation",
    etiquette: "Humain à humain",
    titre: "Formation prise en main",
    description:
      "Session à distance ou sur site centrée sur vos vrais cas métier : devis, factures, catalogues, configurateur et BTP.",
    icone: "users",
    sujetEmail: "Formation utilisateur / équipe",
    amorce: "Bonjour,\n\nJe souhaite organiser une formation de prise en main pour mon activité :",
  },
  {
    id: "pdp",
    etiquette: "Factur-X",
    titre: "Autre Plateforme Agréée (PDP)",
    description:
      "Super PDP est intégré par défaut. Vous utilisez déjà une autre Plateforme Agréée ? Expliquez-nous laquelle pour la connecter.",
    icone: "file-check",
    sujetEmail: "Connexion d'une autre Plateforme Agréée (PDP)",
    amorce: "Bonjour,\n\nNous utilisons déjà la Plateforme Agréée suivante et souhaitons la connecter à anvaya :",
  },
  {
    id: "sur-mesure",
    etiquette: "Sur mesure",
    titre: "Développement & configurateur",
    description:
      "Champ métier particulier, règle de calcul, modèle spécifique ou configurateur dédié à votre activité.",
    icone: "columns",
    sujetEmail: "Développement ou configurateur sur mesure",
    amorce: "Bonjour,\n\nVoici le besoin spécifique que nous aimerions mettre en place dans anvaya :",
  },
];

export interface DiagnosticAnonyme {
  version: string | null;
  versionSchema: number | null;
  plateforme: string;
}

/**
 * Construit un bloc de diagnostic strictement anonyme (0 donnée personnelle,
 * 0 nom de client, 0 SIRET, 0 chemin utilisateur).
 */
export function formaterDiagnosticAnonyme(diag: DiagnosticAnonyme): string {
  return [
    "--- Diagnostic technique anonyme ---",
    `Application : anvaya ${diag.version ? `v${diag.version}` : "(non détectée)"}`,
    `Schéma base : ${diag.versionSchema !== null ? `v${diag.versionSchema}` : "non détecté"}`,
    `Système : ${diag.plateforme || "Windows"}`,
  ].join("\n");
}

export interface DemandeSupport {
  categorie: CategorieSupport;
  message: string;
  joindreDiagnostic: boolean;
  diagnostic: DiagnosticAnonyme;
}

export function construireMessageSupport(demande: DemandeSupport): {
  sujet: string;
  corps: string;
  mailto: string;
} {
  const besoin = BESOINS_SUPPORT.find((b) => b.id === demande.categorie) ?? BESOINS_SUPPORT[1];
  const sujet = `[anvaya] ${besoin.sujetEmail}`;
  const texte = demande.message.trim() || besoin.amorce;
  const corps = demande.joindreDiagnostic
    ? `${texte}\n\n${formaterDiagnosticAnonyme(demande.diagnostic)}`
    : texte;
  const mailto = `mailto:${EMAIL_SUPPORT}?subject=${encodeURIComponent(sujet)}&body=${encodeURIComponent(corps)}`;
  return { sujet, corps, mailto };
}
