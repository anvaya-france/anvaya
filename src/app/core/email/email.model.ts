export type ModeEnvoiEmail = "smtp" | "microsoft_graph";

/** État de connexion Outlook / Microsoft 365 (API Microsoft Graph). */
export interface EtatMicrosoftGraph {
  configure: boolean;
  connecte: boolean;
  compteNom: string | null;
  compteEmail: string | null;
  tenantId: string;
  clientIdMasque: string | null;
  utiliseClientIntegre: boolean;
}

export interface ConfigMicrosoftGraphSaisie {
  clientId?: string | null;
  tenantId?: string | null;
  effacerConfig?: boolean;
}

/** Réglages d'envoi des emails (Préférences › Email). Les secrets n'en font pas partie. */
export interface ParametresEmail {
  serveur: string | null;
  port: number;
  securite: "ssl" | "starttls" | "aucune";
  utilisateur: string | null;
  expediteurEmail: string | null;
  expediteurNom: string | null;
  repondreA: string | null;
  copieAMoi: boolean;
  signature: string;
  /** Un mot de passe est rangé dans le gestionnaire d'identifiants de Windows. */
  motDePasseEnregistre: boolean;
  /** Serveur et expéditeur renseignés (ou compte Microsoft Graph connecté). */
  configure: boolean;
  /** Mode d'envoi actif : SMTP classique ou Microsoft Graph (Outlook / Microsoft 365). */
  modeEnvoi: ModeEnvoiEmail;
  microsoftGraph: EtatMicrosoftGraph;
}

/** Fournisseurs de messagerie courants : serveur, port, chiffrement. */
export interface Prereglage {
  nom: string;
  serveur: string;
  port: number;
  securite: ParametresEmail["securite"];
  conseil?: string;
}

export const PREREGLAGES: Prereglage[] = [
  // Le nom d'un fournisseur est une marque, et sert de valeur au choix du préréglage : il ne se traduit pas.
  {
    nom: "Gmail", // i18n-ignorer
    serveur: "smtp.gmail.com",
    port: 465,
    securite: "ssl",
    conseil: $localize`Gmail demande un « mot de passe d'application » (compte Google › Sécurité › Validation en deux étapes).`,
  },
  {
    nom: "Outlook / Microsoft 365",
    serveur: "smtp.office365.com",
    port: 587,
    securite: "starttls",
    conseil: $localize`Microsoft désactive l'authentification SMTP par mot de passe : utilisez de préférence le mode « Outlook / Microsoft 365 (Graph API) » ci-dessus.`,
  },
  { nom: "OVH", serveur: "ssl0.ovh.net", port: 465, securite: "ssl" },
  // i18n-ignorer
  { nom: "Orange", serveur: "smtp.orange.fr", port: 465, securite: "ssl" },
  // i18n-ignorer
  { nom: "Free", serveur: "smtp.free.fr", port: 465, securite: "ssl" },
  // i18n-ignorer
  { nom: "Infomaniak", serveur: "mail.infomaniak.com", port: 465, securite: "ssl" },
  // i18n-ignorer
  { nom: "Ionos", serveur: "smtp.ionos.fr", port: 465, securite: "ssl" },
];

export type TypeModele = "devis" | "commande_client" | "bon_livraison" | "facture" | "avoir" | "demande_prix" | "commande_fournisseur";

export interface ModeleEmail {
  id: number | null;
  nom: string;
  /** Vide : pour tous les documents. */
  typeDocument: TypeModele | null;
  /** Objet français : le champ du formulaire. */
  objet: string;
  /** Objet dans la langue de l'interface (liste des modèles) : sa traduction si elle existe. */
  objetAffiche?: string;
  corps: string;
  parDefaut: boolean;
  actif: boolean;
  ordre: number;
}

export const LIBELLES_TYPE_MODELE: Record<TypeModele, string> = {
  devis: $localize`:Type de document:Devis`,
  commande_client: $localize`:Type de document:Commande`,
  bon_livraison: $localize`:Type de document:Bon de livraison`,
  facture: $localize`:Type de document:Facture`,
  avoir: $localize`:avoir (document)|Type de document:Avoir`,
  demande_prix: $localize`:Type de document:Demande de prix`,
  commande_fournisseur: $localize`:Type de document:Commande fournisseur`,
};

export interface VariableModele {
  nom: string;
  description: string;
}

export interface PreparationEnvoi {
  a: string;
  cc: string;
  suggestions: { nom: string; email: string }[];
  modeles: { id: number; nom: string; parDefaut: boolean }[];
  modeleId: number | null;
  objet: string;
  corps: string;
  pieceJointe: string;
  /** La pièce jointe est l'original figé (facture ou avoir émis). */
  fige: boolean;
  configure: boolean;
  expediteur: string | null;
  copieAMoi: boolean;
}

export interface SaisieEnvoi {
  a: string;
  cc: string;
  objet: string;
  corps: string;
}

export interface EnvoiEmail {
  id: number;
  destinataires: { a?: string[]; cc?: string[]; cci?: string[] } | null;
  objet: string;
  pieceJointe: string | null;
  statut: "envoye" | "echec";
  erreur: string | null;
  envoyeLe: string;
}

/** Insère `texte` à la place de la sélection d'un champ ; renvoie la nouvelle valeur et le curseur. */
export function insererAuCurseur(valeur: string, debut: number, fin: number, texte: string): { valeur: string; curseur: number } {
  const avant = valeur.slice(0, Math.max(0, debut));
  const apres = valeur.slice(Math.max(debut, fin));
  return { valeur: avant + texte + apres, curseur: avant.length + texte.length };
}
