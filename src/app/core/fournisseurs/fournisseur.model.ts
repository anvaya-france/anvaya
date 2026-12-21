import type { Adresse, Contact, LibellesTiers } from "../tiers/tiers.model";
import type { LangueDocument } from "../i18n/langue";

/** Miroir des types Rust (src-tauri/src/fournisseurs/model.rs). */
export interface SaisieFournisseur {
  /** Pays d'établissement (code ISO, « FR ») : il décide des champs d'identité (docs/tiers.md). */
  pays: string;
  raisonSociale: string | null;
  formeJuridique: string | null;
  siret: string | null;
  /** Numéro d'identification de l'entreprise hors de France (CUI, numéro BCE…). */
  identifiantEntreprise: string | null;
  tvaIntracom: string | null;
  email: string | null;
  telephone: string | null;
  mobile: string | null;
  siteWeb: string | null;
  adresse: Adresse | null;
  autresAdresses: Adresse[];
  contacts: Contact[];
  conditionPaiementId: number | null;
  categorieComptableId: number | null;
  compteCollectif: string | null;
  compteCharge: string | null;
  iban: string | null;
  bic: string | null;
  /** Le fournisseur a opté pour la TVA sur les débits : la TVA de ses services se déduit à la facture. */
  tvaSurDebits: boolean;
  conditionsPort: string | null;
  notreNumeroClient: string | null;
  notes: string | null;
  /** Langue des demandes de prix, commandes et e-mails envoyés au fournisseur. */
  langue: LangueDocument;
}

export interface FournisseurResume {
  id: number;
  code: string;
  raisonSociale: string;
  contactPrincipal: string | null;
  email: string | null;
  telephone: string | null;
  ville: string | null;
  /** Pays d'établissement (code ISO). */
  pays: string;
  categorie: string | null;
  creeLe: string;
  archive: boolean;
}

export interface FournisseurDetail extends Omit<SaisieFournisseur, "compteCollectif" | "raisonSociale"> {
  id: number;
  code: string;
  raisonSociale: string;
  compteCollectif: string;
  archive: boolean;
  creeLe: string;
  modifieLe: string;
  libelles: LibellesTiers;
}
