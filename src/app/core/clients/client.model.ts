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

/** Saisie du formulaire client (création ou modification). */
export interface SaisieClient {
  type: TypeClient;
  civilite: Civilite | null;
  nom: string | null;
  prenom: string | null;
  raisonSociale: string | null;
  formeJuridique: string | null;
  siret: string | null;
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
    label: "Particulier",
    labelPluriel: "Particuliers",
    description: "Propriétaire, locataire, couple…",
    icon: "user",
    libelleNom: "Nom",
    aideIdentite: "Les nom et prénom figureront sur vos devis et factures.",
    tvaDefaut: 10,
    avatar: "bg-brand-100 text-brand-800",
  },
  {
    valeur: "entreprise",
    label: "Entreprise",
    labelPluriel: "Entreprises",
    description: "Société, artisan, SCI, promoteur…",
    icon: "building-2",
    libelleNom: "Raison sociale",
    aideIdentite: "Identité légale de l'entreprise, reprise sur vos devis et factures.",
    tvaDefaut: 20,
    avatar: "bg-zinc-900 text-white",
  },
  {
    valeur: "collectivite",
    label: "Collectivité",
    labelPluriel: "Collectivités",
    description: "Mairie, école, département, établissement public…",
    icon: "landmark",
    libelleNom: "Nom de la collectivité",
    aideIdentite: "Le SIRET est indispensable pour déposer vos factures sur Chorus Pro, obligatoire pour le secteur public.",
    tvaDefaut: 20,
    avatar: "bg-sky-100 text-sky-800",
  },
  {
    valeur: "association",
    label: "Association",
    labelPluriel: "Associations",
    description: "Association loi 1901, club, fondation…",
    icon: "users",
    libelleNom: "Nom de l'association",
    aideIdentite: "Le numéro RNA identifie l'association ; elle n'a un SIRET que si elle emploie des salariés, reçoit des subventions ou exerce une activité commerciale.",
    tvaDefaut: 20,
    avatar: "bg-violet-100 text-violet-800",
  },
  {
    valeur: "copropriete",
    label: "Copropriété",
    labelPluriel: "Copropriétés",
    description: "Syndicat de copropriétaires, représenté par son syndic",
    icon: "home",
    libelleNom: "Nom de la copropriété",
    aideIdentite: "La copropriété est votre client ; le syndic la représente et reçoit vos devis.",
    tvaDefaut: 10,
    avatar: "bg-teal-100 text-teal-800",
  },
];

export const INFO_TYPE = Object.fromEntries(
  TYPES_CLIENT.map((t) => [t.valeur, t]),
) as Record<TypeClient, InfoTypeClient>;

export const FORMES_JURIDIQUES = [
  "EI (dont micro-entreprise)",
  "EURL",
  "SARL",
  "SASU",
  "SAS",
  "SA",
  "SNC",
  "SCI",
  "SCOP",
  "Autre",
] as const;

export const TYPES_COLLECTIVITE = [
  "Commune",
  "Département",
  "Région",
  "Intercommunalité",
  "Établissement public",
  "État",
  "Autre",
] as const;

/** Professionnels : les catégories « réservées aux professionnels » leur sont accessibles. */
export const estProfessionnel = (t: TypeClient) => t !== "particulier";
