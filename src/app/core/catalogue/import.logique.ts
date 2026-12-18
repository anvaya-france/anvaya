/** Logique de l'import des catalogues fournisseurs et de leur affichage (sans Angular, testée seule). */

import type { Champ, CompteursImport, OrigineRemise, PrixFournisseur, ReglagesImport } from "./catalogues-fournisseurs.model";
import { localeCourante } from "../i18n/langue";

/** Champs proposés dans la correspondance, dans l'ordre de l'écran. */
export const CHAMPS: { champ: Champ; libelle: string; obligatoire?: boolean }[] = [
  { champ: "reference", libelle: "Référence (code)", obligatoire: true },
  { champ: "designation", libelle: "Désignation", obligatoire: true },
  { champ: "prix", libelle: "Prix public HT", obligatoire: true },
  { champ: "quantite_prix", libelle: "Prix pour (quantité)" },
  { champ: "unite", libelle: "Unité" },
  { champ: "tva", libelle: "TVA" },
  { champ: "description", libelle: "Description" },
  { champ: "ean", libelle: "EAN" },
  { champ: "famille1", libelle: "Famille (code)" },
  { champ: "libelle_famille1", libelle: "Famille (libellé)" },
  { champ: "famille2", libelle: "Sous-famille (code)" },
  { champ: "libelle_famille2", libelle: "Sous-famille (libellé)" },
  { champ: "famille3", libelle: "3ᵉ niveau (code)" },
  { champ: "libelle_famille3", libelle: "3ᵉ niveau (libellé)" },
  { champ: "marque", libelle: "Marque" },
  { champ: "reference_fabricant", libelle: "Référence fabricant" },
  { champ: "date_prix", libelle: "Date du prix" },
  { champ: "etat", libelle: "État (A, F, S)" },
];

/** Champs obligatoires sans colonne. */
export function champsManquants(colonnes: ReglagesImport["colonnes"]): string[] {
  return CHAMPS.filter((c) => c.obligatoire && !colonnes[c.champ]?.length).map((c) => c.libelle);
}

/** Choisit (ou retire) la colonne d'un champ. */
export function choisirColonne(reglages: ReglagesImport, champ: Champ, intitule: string | null): ReglagesImport {
  const colonnes = { ...reglages.colonnes };
  if (intitule) colonnes[champ] = [intitule];
  else delete colonnes[champ];
  return { ...reglages, colonnes };
}

/** Plus de la moitié des articles actifs seraient archivés (fichier partiel oublié ?). */
export function alerteArchivage(c: CompteursImport): boolean {
  return c.actifsAvant > 0 && c.archives * 2 > c.actifsAvant;
}

/** « 1–50 sur 20 000 ». */
export function pagination(page: number, taille: number, total: number): string {
  if (!total) return "Aucun article";
  const debut = page * taille + 1;
  const fin = Math.min(total, (page + 1) * taille);
  const nombre = (n: number) => n.toLocaleString(localeCourante());
  return `${nombre(debut)}–${nombre(fin)} sur ${nombre(total)}`;
}

/** Pourcentage en centièmes : « 30 % », « 12,5 % ». */
export function pourcent(centiemes: number): string {
  return `${(centiemes / 100).toLocaleString(localeCourante(), { maximumFractionDigits: 2 })} %`;
}

export function libelleOrigineRemise(o: OrigineRemise): string {
  switch (o.type) {
    case "famille":
      return `famille « ${o.chemin} »`;
    case "catalogue":
      return "tout le catalogue";
    default:
      return "aucune remise";
  }
}

/** Comment se calcule le prix de vente : « prix public » ou « coût × 1,35 (Bois massif) ». */
export function libelleCalcul(p: PrixFournisseur): string {
  if (p.surDemande) return "prix sur demande (pas de prix public)";
  if (p.mode === "coefficient") {
    const k = ((p.coefficient ?? 1000) / 1000).toLocaleString(localeCourante(), { maximumFractionDigits: 3 });
    return `coût × ${k}${p.familleLiee ? ` (famille liée « ${p.familleLiee.chemin} »)` : ""}`;
  }
  return "prix public";
}

/** Séparateur lisible. */
export function libelleSeparateur(s: string | null | undefined): string {
  switch (s) {
    case ";":
      return "Point-virgule ( ; )";
    case ",":
      return "Virgule ( , )";
    case "\\t":
    case "\t":
      return "Tabulation";
    case "|":
      return "Barre verticale ( | )";
    default:
      return s ? `« ${s} »` : "-";
  }
}
