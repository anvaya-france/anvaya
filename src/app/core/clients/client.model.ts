import type { IconName } from "../../shared/icon.component";

/** Miroir des types Rust (src-tauri/src/clients/model.rs). */
export type TypeClient =
  | "particulier"
  | "entreprise"
  | "collectivite"
  | "association"
  | "copropriete";

export type { Civilite } from "../tiers/tiers.model";
import type { Adresse, Civilite, Contact, LibellesTiers } from "../tiers/tiers.model";
import type { RemiseClient } from "../catalogue/catalogue.model";
import type { LangueDocument } from "../i18n/langue";

/** Saisie du formulaire client (création ou modification). */
export interface SaisieClient {
  type: TypeClient;
  /** Pays d'établissement (code ISO, « FR ») : il décide des champs d'identité (docs/tiers.md). */
  pays: string;
  civilite: Civilite | null;
  nom: string | null;
  prenom: string | null;
  raisonSociale: string | null;
  formeJuridique: string | null;
  siret: string | null;
  /** Numéro d'identification de l'entreprise hors de France (CUI, numéro BCE…). */
  identifiantEntreprise: string | null;
  tvaIntracom: string | null;
  rna: string | null;
  codeService: string | null;
  immatriculationCopro: string | null;
  syndic: string | null;
  email: string | null;
  telephone: string | null;
  mobile: string | null;
  siteWeb: string | null;
  adresse: Adresse | null;
  autresAdresses: Adresse[];
  contacts: Contact[];
  tauxTvaId: number | null;
  conditionPaiementId: number | null;
  categorieComptableId: number | null;
  tarifId: number | null;
  commercialId: number | null;
  /** Plafond d'encours en centimes. */
  encoursMax: number | null;
  /** Langue des devis, factures, relances et e-mails envoyés au client. */
  langue: LangueDocument;
  compteCollectif: string | null;
  iban: string | null;
  bic: string | null;
  bloque: boolean;
  motifBlocage: string | null;
  alerte: string | null;
  notes: string | null;
  /** Remises sur le catalogue ; absent : inchangées. */
  remises?: RemiseClient[] | null;
}

export interface ClientResume {
  id: number;
  code: string;
  type: TypeClient;
  nomAffiche: string;
  contactPrincipal: string | null;
  email: string | null;
  telephone: string | null;
  ville: string | null;
  /** Pays d'établissement (code ISO). */
  pays: string;
  categorie: string | null;
  commercial: string | null;
  encoursMax: number | null;
  bloque: boolean;
  /** Date ISO (UTC). */
  creeLe: string;
  archive: boolean;
}

/** Fiche complète (lire_client, modifier_client). */
export interface ClientDetail extends Omit<SaisieClient, "compteCollectif" | "remises"> {
  remises: RemiseClient[];
  id: number;
  code: string;
  compteCollectif: string;
  archive: boolean;
  creeLe: string;
  modifieLe: string;
  nomAffiche: string;
  libelles: LibellesTiers;
}

export type { ErreurApp } from "../commande";

export interface InfoTypeClient {
  valeur: TypeClient;
  label: string;
  labelPluriel: string;
  description: string;
  icon: IconName;
  /** Libellé du champ « raison sociale » pour les personnes morales. */
  libelleNom: string;
  /** Aide affichée à côté de la section « Identité ». */
  aideIdentite: string;
  /** Taux de TVA proposé par défaut. */
  tvaDefaut: number;
  /** Couleurs de l'avatar dans la liste. */
  avatar: string;
}

export const TYPES_CLIENT: readonly InfoTypeClient[] = [
  {
    valeur: "particulier",
    label: $localize`:Type de client:Particulier`,
    labelPluriel: $localize`:Type de client, au pluriel:Particuliers`,
    description: $localize`Propriétaire, locataire, couple…`,
    icon: "user",
    libelleNom: $localize`:nom de famille|:Nom`,
    aideIdentite: $localize`Les nom et prénom figureront sur vos devis et factures.`,
    tvaDefaut: 10,
    avatar: "bg-brand-100 text-brand-800",
  },
  {
    valeur: "entreprise",
    label: $localize`:Type de client:Entreprise`,
    labelPluriel: $localize`:Type de client, au pluriel:Entreprises`,
    description: $localize`Société, artisan, SCI, promoteur…`,
    icon: "building-2",
    libelleNom: $localize`Raison sociale`,
    aideIdentite: $localize`Identité légale de l'entreprise, reprise sur vos devis et factures.`,
    tvaDefaut: 20,
    avatar: "bg-zinc-900 text-white",
  },
  {
    valeur: "collectivite",
    label: $localize`:Type de client:Collectivité`,
    labelPluriel: $localize`:Type de client, au pluriel:Collectivités`,
    description: $localize`Mairie, école, département, établissement public…`,
    icon: "landmark",
    libelleNom: $localize`Nom de la collectivité`,
    aideIdentite: $localize`Le SIRET est indispensable pour déposer vos factures sur Chorus Pro, obligatoire pour le secteur public.`,
    tvaDefaut: 20,
    avatar: "bg-sky-100 text-sky-800",
  },
  {
    valeur: "association",
    label: $localize`:Type de client:Association`,
    labelPluriel: $localize`:Type de client, au pluriel:Associations`,
    description: $localize`Association loi 1901, club, fondation…`,
    icon: "users",
    libelleNom: $localize`Nom de l'association`,
    aideIdentite: $localize`Le numéro RNA identifie l'association ; elle n'a un SIRET que si elle emploie des salariés, reçoit des subventions ou exerce une activité commerciale.`,
    tvaDefaut: 20,
    avatar: "bg-violet-100 text-violet-800",
  },
  {
    valeur: "copropriete",
    label: $localize`:Type de client:Copropriété`,
    labelPluriel: $localize`:Type de client, au pluriel:Copropriétés`,
    description: $localize`Syndicat de copropriétaires, représenté par son syndic`,
    icon: "home",
    libelleNom: $localize`Nom de la copropriété`,
    aideIdentite: $localize`La copropriété est votre client ; le syndic la représente et reçoit vos devis.`,
    tvaDefaut: 10,
    avatar: "bg-teal-100 text-teal-800",
  },
];

export const INFO_TYPE = Object.fromEntries(
  TYPES_CLIENT.map((t) => [t.valeur, t]),
) as Record<TypeClient, InfoTypeClient>;

/** Formes juridiques d'un client : la valeur enregistrée, affichée par `libelleFormeJuridique()`. */
export const FORMES_JURIDIQUES = [
  "EI (dont micro-entreprise)", // i18n-ignorer
  "EURL",
  "SARL",
  "SASU",
  "SAS",
  "SA",
  "SNC",
  "SCI",
  "SCOP",
  "Autre", // i18n-ignorer
] as const;

/** Types de collectivité : la valeur enregistrée, affichée par `libelleFormeJuridique()`. */
export const TYPES_COLLECTIVITE = [
  "Commune", // i18n-ignorer
  "Département", // i18n-ignorer
  "Région", // i18n-ignorer
  "Intercommunalité", // i18n-ignorer
  "Établissement public", // i18n-ignorer
  "État", // i18n-ignorer
  "Autre", // i18n-ignorer
] as const;

/** Libellés affichés des valeurs enregistrées ci-dessus (les sigles SARL, SAS… restent tels quels). */
const LIBELLES_FORMES: Record<string, string> = {
  "EI (dont micro-entreprise)": $localize`EI (dont micro-entreprise)`, // i18n-ignorer
  Commune: $localize`:Type de collectivité:Commune`,
  Département: $localize`:Type de collectivité:Département`,
  Région: $localize`:Type de collectivité:Région`,
  Intercommunalité: $localize`:Type de collectivité:Intercommunalité`,
  "Établissement public": $localize`:Type de collectivité:Établissement public`, // i18n-ignorer
  État: $localize`:Type de collectivité:État`,
};

/**
 * Libellé affiché d'une forme juridique ou d'un type de collectivité enregistré ; une valeur
 * inconnue (saisie ancienne) s'affiche telle quelle.
 */
export function libelleFormeJuridique(valeur: string, collectivite = false): string {
  if (valeur === "Autre") {
    return collectivite
      ? $localize`:accord avec « type de collectivité »|:Autre`
      : $localize`:accord avec « forme juridique »|:Autre`;
  }
  return LIBELLES_FORMES[valeur] ?? valeur;
}

/** Professionnels : les catégories « réservées aux professionnels » leur sont accessibles. */
export const estProfessionnel = (t: TypeClient) => t !== "particulier";
