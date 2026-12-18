/** Logique de l'import des catalogues fournisseurs et de leur affichage (sans Angular, testée seule). */

import type { Champ, CompteursImport, OrigineRemise, PrixFournisseur, ReglagesImport } from "./catalogues-fournisseurs.model";
import { localeCourante } from "../i18n/langue";

/** Champs proposés dans la correspondance, dans l'ordre de l'écran. */
export const CHAMPS: { champ: Champ; libelle: string; obligatoire?: boolean }[] = [
  { champ: "reference", libelle: $localize`:Champ d'un catalogue fournisseur importé:Référence (code)`, obligatoire: true },
  { champ: "designation", libelle: $localize`:Champ d'un catalogue fournisseur importé:Désignation`, obligatoire: true },
  { champ: "prix", libelle: $localize`:Champ d'un catalogue fournisseur importé:Prix public HT`, obligatoire: true },
  { champ: "quantite_prix", libelle: $localize`:Champ d'un catalogue fournisseur importé:Prix pour (quantité)` },
  { champ: "unite", libelle: $localize`:Champ d'un catalogue fournisseur importé:Unité` },
  { champ: "tva", libelle: $localize`:Champ d'un catalogue fournisseur importé:TVA` },
  { champ: "description", libelle: $localize`:Champ d'un catalogue fournisseur importé:Description` },
  { champ: "ean", libelle: $localize`:Champ d'un catalogue fournisseur importé:EAN` },
  { champ: "famille1", libelle: $localize`:Champ d'un catalogue fournisseur importé:Famille (code)` },
  { champ: "libelle_famille1", libelle: $localize`:Champ d'un catalogue fournisseur importé:Famille (libellé)` },
  { champ: "famille2", libelle: $localize`:Champ d'un catalogue fournisseur importé:Sous-famille (code)` },
  { champ: "libelle_famille2", libelle: $localize`:Champ d'un catalogue fournisseur importé:Sous-famille (libellé)` },
  { champ: "famille3", libelle: $localize`:Champ d'un catalogue fournisseur importé:3ᵉ niveau (code)` },
  { champ: "libelle_famille3", libelle: $localize`:Champ d'un catalogue fournisseur importé:3ᵉ niveau (libellé)` },
  { champ: "marque", libelle: $localize`:Champ d'un catalogue fournisseur importé:Marque` },
  { champ: "reference_fabricant", libelle: $localize`:Champ d'un catalogue fournisseur importé:Référence fabricant` },
  { champ: "date_prix", libelle: $localize`:Champ d'un catalogue fournisseur importé:Date du prix` },
  { champ: "etat", libelle: $localize`:Champ d'un catalogue fournisseur importé:État (A, F, S)` },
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
  if (!total) return $localize`Aucun article`;
  const debut = page * taille + 1;
  const fin = Math.min(total, (page + 1) * taille);
  const nombre = (n: number) => n.toLocaleString(localeCourante());
  return $localize`:Pagination d'une liste d'articles:${nombre(debut)}:debut:–${nombre(fin)}:fin: sur ${nombre(total)}:total:`;
}

/** Pourcentage en centièmes : « 30 % », « 12,5 % ». */
export function pourcent(centiemes: number): string {
  const valeur = (centiemes / 100).toLocaleString(localeCourante(), { maximumFractionDigits: 2 });
  return $localize`:Pourcentage:${valeur}:valeur: %`;
}

export function libelleOrigineRemise(o: OrigineRemise): string {
  switch (o.type) {
    case "famille":
      return $localize`:Origine d'une remise fournisseur:famille « ${o.chemin}:famille: »`;
    case "catalogue":
      return $localize`:Origine d'une remise fournisseur:tout le catalogue`;
    default:
      return $localize`:remise de prix|Origine d'une remise fournisseur:aucune remise`;
  }
}

/** Comment se calcule le prix de vente : « prix public » ou « coût × 1,35 (Bois massif) ». */
export function libelleCalcul(p: PrixFournisseur): string {
  if (p.surDemande) return $localize`:Calcul du prix de vente d'un article fournisseur:prix sur demande (pas de prix public)`;
  if (p.mode === "coefficient") {
    const k = ((p.coefficient ?? 1000) / 1000).toLocaleString(localeCourante(), { maximumFractionDigits: 3 });
    return p.familleLiee
      ? $localize`:Calcul du prix de vente d'un article fournisseur:coût × ${k}:coefficient: (famille liée « ${p.familleLiee.chemin}:famille: »)`
      : $localize`:Calcul du prix de vente d'un article fournisseur:coût × ${k}:coefficient:`;
  }
  return $localize`:Calcul du prix de vente d'un article fournisseur:prix public`;
}

/** Séparateur lisible. */
export function libelleSeparateur(s: string | null | undefined): string {
  switch (s) {
    case ";":
      return $localize`:Séparateur de colonnes:Point-virgule ( ; )`;
    case ",":
      return $localize`:Séparateur de colonnes:Virgule ( , )`;
    case "\\t":
    case "\t":
      return $localize`:Séparateur de colonnes:Tabulation`;
    case "|":
      return $localize`:Séparateur de colonnes:Barre verticale ( | )`;
    default:
      return s ? $localize`:Séparateur de colonnes, autre caractère:« ${s}:separateur: »` : "-";
  }
}
