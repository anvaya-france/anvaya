import { localeCourante } from "../i18n/langue";
import { estPaysFrance, nomPays } from "../pays/pays";
/** Miroir des types Rust communs aux clients et fournisseurs (src-tauri/src/tiers). */

export type Civilite = "M." | "Mme" | "M. et Mme";

export type TypeAdresse = "principale" | "facturation" | "livraison" | "enlevement" | "autre";

export interface Adresse {
  id: number | null;
  type: TypeAdresse;
  libelle: string | null;
  destinataire: string | null;
  ligne1: string | null;
  ligne2: string | null;
  codePostal: string | null;
  ville: string | null;
  pays: string | null;
  parDefaut: boolean;
}

export interface Contact {
  id: number | null;
  civilite: "M." | "Mme" | null;
  nom: string | null;
  prenom: string | null;
  fonction: string | null;
  service: string | null;
  email: string | null;
  telephone: string | null;
  mobile: string | null;
  principal: boolean;
}

export type TypeTiers = "client" | "fournisseur";

/** Ligne des listes de contacts (clients ou fournisseurs). */
export interface ContactResume {
  id: number;
  proprietaireId: number;
  proprietaireCode: string;
  proprietaireNom: string;
  proprietaireArchive: boolean;
  civilite: "M." | "Mme" | null;
  nom: string;
  prenom: string | null;
  fonction: string | null;
  service: string | null;
  email: string | null;
  telephone: string | null;
  mobile: string | null;
  principal: boolean;
}

/** Libellés des éléments référencés par une fiche (affichage). */
export interface LibellesTiers {
  tauxTva: string | null;
  conditionPaiement: string | null;
  categorieComptable: string | null;
  tarif: string | null;
  commercial: string | null;
  compteCollectif: string | null;
  compteCharge: string | null;
}

// --- Référentiels (Structure) ------------------------------------------------------

export interface CategorieComptable {
  id: number | null;
  nom: string;
  tauxTvaVenteId: number | null;
  tauxTvaAchatId: number | null;
  compteVente: string | null;
  compteAchat: string | null;
  mention: string | null;
  professionnelsSeulement: boolean;
  actif: boolean;
  ordre: number;
  utilise: boolean;
  /** Catégorie de TVA de la facture électronique quand la catégorie impose son taux ; vide : celle du taux. */
  categorieTva: string | null;
  codeExoneration: string | null;
  /** Taux de la TVA autoliquidée sur les achats (catégories AE, K), en centièmes de %. */
  tauxAutoliquidation: number;
}

export interface Tarif {
  id: number | null;
  nom: string;
  notes: string | null;
  actif: boolean;
  ordre: number;
  /** Nombre de clients qui ont ce tarif. */
  clients: number;
}

export interface Commercial {
  id: number | null;
  civilite: "M." | "Mme" | null;
  nom: string;
  prenom: string | null;
  fonction: string | null;
  telephone: string | null;
  mobile: string | null;
  email: string | null;
  actif: boolean;
  /** Nombre de clients suivis. */
  clients: number;
}

export const nomCommercial = (c: Pick<Commercial, "prenom" | "nom">) => [c.prenom, c.nom].filter(Boolean).join(" ");

// --- Libellés ---------------------------------------------------------------------------

/** Nom affiché d'une civilité ; la valeur enregistrée (« M. », « Mme »…) ne change pas. */
export const LIBELLES_CIVILITE: Record<Civilite, string> = {
  "M.": $localize`:Civilité, monsieur:M.`,
  Mme: $localize`:Civilité, madame:Mme`,
  "M. et Mme": $localize`:Civilité, monsieur et madame:M. et Mme`,
};

/** Civilité affichée (une valeur inconnue reste telle quelle). */
export const libelleCivilite = (c: string | null | undefined): string | null =>
  c ? (LIBELLES_CIVILITE[c as Civilite] ?? c) : null;

export const LIBELLES_TYPES_ADRESSE: Record<TypeAdresse, string> = {
  principale: $localize`Adresse principale`,
  facturation: $localize`:Type d'adresse:Facturation`,
  livraison: $localize`:Type d'adresse:Livraison / chantier`,
  enlevement: $localize`:Type d'adresse:Enlèvement`,
  autre: $localize`:accord avec « type d'adresse »|:Autre`,
};

/** Libellé d'un type d'adresse ; « livraison » suit l'activité (chantier, livraison, intervention). */
export function libelleTypeAdresse(type: TypeAdresse, livraison: string = LIBELLES_TYPES_ADRESSE.livraison): string {
  return type === "livraison" ? livraison : LIBELLES_TYPES_ADRESSE[type];
}

/** Types d'adresses supplémentaires possibles. */
export const TYPES_ADRESSE_CLIENT: readonly TypeAdresse[] = ["facturation", "livraison", "autre"];
export const TYPES_ADRESSE_FOURNISSEUR: readonly TypeAdresse[] = ["enlevement", "autre"];

/** Noms des champs des fiches, pour l'historique (« Modification : Email, Adresses »). */
export const LIBELLES_CHAMPS: Record<string, string> = {
  type: $localize`Type de client`,
  civilite: $localize`Civilité`,
  nom: $localize`:nom de famille|:Nom`,
  prenom: $localize`Prénom`,
  raisonSociale: $localize`Raison sociale`,
  formeJuridique: $localize`Forme juridique`,
  pays: $localize`Pays d'établissement`,
  siret: "SIRET",
  identifiantEntreprise: $localize`N° d'identification de l'entreprise`,
  tvaIntracom: $localize`N° de TVA`,
  rna: $localize`N° RNA`,
  codeService: $localize`Code service`,
  immatriculationCopro: $localize`:Immatriculation d'une copropriété:Immatriculation`,
  syndic: $localize`Syndic`,
  email: $localize`Email`,
  telephone: $localize`Téléphone`,
  mobile: $localize`Mobile`,
  siteWeb: $localize`Site web`,
  adresse: $localize`Adresse principale`,
  autresAdresses: $localize`Adresses`,
  contacts: $localize`Contacts`,
  tauxTvaId: $localize`TVA par défaut`,
  conditionPaiementId: $localize`Conditions de paiement`,
  categorieComptableId: $localize`Catégorie comptable`,
  tarifId: $localize`Tarif`,
  commercialId: $localize`:commercial (personne)|:Commercial`,
  encoursMax: $localize`Plafond d'encours`,
  langue: $localize`Langue des documents`,
  compteCollectif: $localize`Compte collectif`,
  compteCharge: $localize`Compte de charge`,
  iban: "IBAN",
  bic: "BIC",
  bloque: $localize`Blocage`,
  motifBlocage: $localize`Motif du blocage`,
  alerte: $localize`Message d'alerte`,
  conditionsPort: $localize`Conditions de port`,
  notreNumeroClient: $localize`Notre n° client`,
  notes: $localize`Notes`,
  remises: $localize`:remise de prix|:Remises`,
};

export function libellesChamps(champs: readonly string[]): string {
  return champs.map((c) => LIBELLES_CHAMPS[c] ?? c).join(", ");
}

/** Lignes d'une adresse prête à imprimer (pays omis pour la France). */
export function lignesAdresse(a: Adresse | null): string[] {
  if (!a) return [];
  const pays = estPaysFrance(a.pays) ? null : nomPays(a.pays);
  return [
    a.destinataire,
    a.ligne1,
    a.ligne2,
    [a.codePostal, a.ville].filter(Boolean).join(" ") || null,
    pays,
  ].filter((l): l is string => !!l);
}

/** Ville d'une liste, suivie du pays hors de France. */
export function villeEtPays(ville: string | null, pays: string | null | undefined): string | null {
  if (estPaysFrance(pays)) return ville;
  return [ville, nomPays(pays)].filter(Boolean).join(", ") || null;
}

/** Montant en centimes → euros affichés (« 5 000 € »). */
export function euros(centimes: number | null): string {
  if (centimes === null) return "-";
  return new Intl.NumberFormat(localeCourante(), { style: "currency", currency: "EUR", maximumFractionDigits: 2, minimumFractionDigits: 0 }).format(
    centimes / 100,
  );
}
