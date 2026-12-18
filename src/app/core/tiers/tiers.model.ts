import { localeCourante } from "../i18n/langue";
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

export const LIBELLES_TYPES_ADRESSE: Record<TypeAdresse, string> = {
  principale: "Adresse principale",
  facturation: "Facturation",
  livraison: "Livraison / chantier",
  enlevement: "Enlèvement",
  autre: "Autre",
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
  type: "Type de client",
  civilite: "Civilité",
  nom: "Nom",
  prenom: "Prénom",
  raisonSociale: "Raison sociale",
  formeJuridique: "Forme juridique",
  siret: "SIRET",
  tvaIntracom: "N° de TVA",
  rna: "N° RNA",
  codeService: "Code service",
  immatriculationCopro: "Immatriculation",
  syndic: "Syndic",
  email: "Email",
  telephone: "Téléphone",
  mobile: "Mobile",
  siteWeb: "Site web",
  adresse: "Adresse principale",
  autresAdresses: "Adresses",
  contacts: "Contacts",
  tauxTvaId: "TVA par défaut",
  conditionPaiementId: "Conditions de paiement",
  categorieComptableId: "Catégorie comptable",
  tarifId: "Tarif",
  commercialId: "Commercial",
  encoursMax: "Plafond d'encours",
  compteCollectif: "Compte collectif",
  compteCharge: "Compte de charge",
  iban: "IBAN",
  bic: "BIC",
  bloque: "Blocage",
  motifBlocage: "Motif du blocage",
  alerte: "Message d'alerte",
  conditionsPort: "Conditions de port",
  notreNumeroClient: "Notre n° client",
  notes: "Notes",
  remises: "Remises",
};

export function libellesChamps(champs: readonly string[]): string {
  return champs.map((c) => LIBELLES_CHAMPS[c] ?? c).join(", ");
}

/** Lignes d'une adresse prête à imprimer (pays omis pour la France). */
export function lignesAdresse(a: Adresse | null): string[] {
  if (!a) return [];
  const pays = a.pays && a.pays.toLowerCase() !== "france" ? a.pays : null;
  return [
    a.destinataire,
    a.ligne1,
    a.ligne2,
    [a.codePostal, a.ville].filter(Boolean).join(" ") || null,
    pays,
  ].filter((l): l is string => !!l);
}

/** Montant en centimes → euros affichés (« 5 000 € »). */
export function euros(centimes: number | null): string {
  if (centimes === null) return "-";
  return new Intl.NumberFormat(localeCourante(), { style: "currency", currency: "EUR", maximumFractionDigits: 2, minimumFractionDigits: 0 }).format(
    centimes / 100,
  );
}
