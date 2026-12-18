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
    etiquette: $localize`:Étiquette d'une carte de demande de support:Gratuit`,
    titre: $localize`:Titre d'une carte de demande de support:Signaler un bug`,
    description:
      $localize`:Description d'une carte de demande de support:Un comportement anormal ou un message d'erreur ? Les bugs sont corrigés gratuitement tout au long de la vie du projet.`,
    icone: "alert-circle",
    sujetEmail: $localize`:Objet de l'e-mail envoyé au support d'anvaya:Signalement de bug`,
    amorce: $localize`:Début du corps de l'e-mail envoyé au support d'anvaya ; garder les retours à la ligne:Écran concerné :\nCe qui s'est passé :\nCe que j'attendais :`,
  },
  {
    id: "depannage",
    etiquette: $localize`:Étiquette d'une carte de demande de support:Coup de main`,
    titre: $localize`:Titre d'une carte de demande de support:Question ou blocage`,
    description:
      $localize`:Description d'une carte de demande de support:Facture d'acompte, réglage TVA, modèle PDF ou envoi Factur-X : expliquez ce qui vous bloque et on regarde ensemble.`,
    icone: "info",
    sujetEmail: $localize`:Objet de l'e-mail envoyé au support d'anvaya:Question / blocage sur anvaya`,
    amorce: $localize`:Début du corps de l'e-mail envoyé au support d'anvaya ; garder les retours à la ligne:Bonjour,\n\nJ'ai besoin d'un coup de main sur :`,
  },
  {
    id: "installation",
    etiquette: $localize`:Étiquette d'une carte de demande de support:Mise en route`,
    titre: $localize`:Titre d'une carte de demande de support:Installation & réglages`,
    description:
      $localize`:Description d'une carte de demande de support:Paramétrage de votre société, logo, modèles de devis/factures, emails Outlook ou SMTP, Google Drive et Clippy.`,
    icone: "settings",
    sujetEmail: $localize`:Objet de l'e-mail envoyé au support d'anvaya:Installation et mise en route`,
    amorce: $localize`:Début du corps de l'e-mail envoyé au support d'anvaya ; garder les retours à la ligne:Bonjour,\n\nJe souhaite être accompagné pour configurer anvaya (modèles, emails, sauvegardes…) :`,
  },
  {
    id: "migration",
    etiquette: $localize`:Étiquette d'une carte de demande de support:Reprise`,
    titre: $localize`:Titre d'une carte de demande de support:Import & migration de données`,
    description:
      $localize`:Description d'une carte de demande de support:Reprise propre de vos clients, fournisseurs, articles et tarifs depuis votre ancien logiciel ou vos fichiers Excel / CSV.`,
    icone: "upload",
    sujetEmail: $localize`:Objet de l'e-mail envoyé au support d'anvaya:Reprise de données / Migration`,
    amorce: $localize`:Début du corps de l'e-mail envoyé au support d'anvaya ; garder les retours à la ligne:Bonjour,\n\nJe souhaite reprendre mes données depuis mon ancien outil (clients, articles, tarifs…) :`,
  },
  {
    id: "formation",
    etiquette: $localize`:Étiquette d'une carte de demande de support:Humain à humain`,
    titre: $localize`:Titre d'une carte de demande de support:Formation prise en main`,
    description:
      $localize`:Description d'une carte de demande de support:Session à distance ou sur site centrée sur vos vrais cas métier : devis, factures, catalogues, configurateur et BTP.`,
    icone: "users",
    sujetEmail: $localize`:Objet de l'e-mail envoyé au support d'anvaya:Formation utilisateur / équipe`,
    amorce: $localize`:Début du corps de l'e-mail envoyé au support d'anvaya ; garder les retours à la ligne:Bonjour,\n\nJe souhaite organiser une formation de prise en main pour mon activité :`,
  },
  {
    id: "pdp",
    etiquette: $localize`:Étiquette d'une carte de demande de support:Factur-X`,
    titre: $localize`:Titre d'une carte de demande de support:Autre Plateforme Agréée (PDP)`,
    description:
      $localize`:Description d'une carte de demande de support:Super PDP est intégré par défaut. Vous utilisez déjà une autre Plateforme Agréée ? Expliquez-nous laquelle pour la connecter.`,
    icone: "file-check",
    sujetEmail: $localize`:Objet de l'e-mail envoyé au support d'anvaya:Connexion d'une autre Plateforme Agréée (PDP)`,
    amorce: $localize`:Début du corps de l'e-mail envoyé au support d'anvaya ; garder les retours à la ligne:Bonjour,\n\nNous utilisons déjà la Plateforme Agréée suivante et souhaitons la connecter à anvaya :`,
  },
  {
    id: "sur-mesure",
    etiquette: $localize`:Étiquette d'une carte de demande de support:Sur mesure`,
    titre: $localize`:Titre d'une carte de demande de support:Développement & configurateur`,
    description:
      $localize`:Description d'une carte de demande de support:Champ métier particulier, règle de calcul, modèle spécifique ou configurateur dédié à votre activité.`,
    icone: "columns",
    sujetEmail: $localize`:Objet de l'e-mail envoyé au support d'anvaya:Développement ou configurateur sur mesure`,
    amorce: $localize`:Début du corps de l'e-mail envoyé au support d'anvaya ; garder les retours à la ligne:Bonjour,\n\nVoici le besoin spécifique que nous aimerions mettre en place dans anvaya :`,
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
    $localize`:Diagnostic joint à l'e-mail au support:--- Diagnostic technique anonyme ---`,
    diag.version
      ? $localize`:Diagnostic joint à l'e-mail au support, version de l'application:Application : anvaya v${diag.version}:version:`
      : $localize`:Diagnostic joint à l'e-mail au support, version de l'application inconnue:Application : anvaya (non détectée)`,
    diag.versionSchema !== null
      ? $localize`:Diagnostic joint à l'e-mail au support, version du schéma de la base:Schéma base : v${diag.versionSchema}:version:`
      : $localize`:Diagnostic joint à l'e-mail au support, version du schéma inconnue:Schéma base : non détecté`,
    $localize`:Diagnostic joint à l'e-mail au support, système d'exploitation:Système : ${diag.plateforme || "Windows"}:systeme:`,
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
