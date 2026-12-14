/** Conversions entre les lignes de la grille (texte saisi) et les lignes d'achat (unités entières). */
import { DECIMALES, aUnMontant, depuisUnites, versUnites } from "../calcul/calcul";
import { GroupeLigne, TvaLigne, ValeursLigne, creerLigne } from "../../shared/grille-lignes/lignes";
import { LigneAchat, SaisieLigneAchat } from "./achats.model";

const texte = (v: string | null | undefined) => {
  const t = (v ?? "").trim();
  return t ? t : null;
};

/** Lignes de la grille → lignes envoyées à Rust. */
export function versSaisieLignesAchat(valeurs: ValeursLigne[]): SaisieLigneAchat[] {
  return valeurs.map((v) => {
    const chiffree = aUnMontant(v.type);
    return {
      id: v.meta.id,
      type: v.type,
      articleId: v.type === "article" ? v.meta.articleId : null,
      code: chiffree ? texte(v.code) : null,
      designation: v.designation.trim(),
      description: texte(v.description),
      unite: chiffree ? texte(v.unite) : null,
      nature: v.type === "article" ? v.meta.nature : null,
      quantite: chiffree ? (versUnites(v.quantite, DECIMALES.quantite) ?? 0) : 0,
      prixUnitaire: chiffree ? (versUnites(v.prixUnitaire, DECIMALES.prix) ?? 0) : 0,
      remise: chiffree ? (versUnites(v.remise || "0", DECIMALES.pourcentage) ?? 0) : 0,
      tauxTvaId: chiffree ? v.tva.id : null,
      montant: chiffree ? v.meta.montant : null,
      compteAchat: null,
    };
  });
}

/** Lignes enregistrées → lignes de grille ; `tvaDe` donne le taux de chaque ligne. */
export function versGroupesAchat(lignes: LigneAchat[], tvaDe: (l: LigneAchat) => TvaLigne): GroupeLigne[] {
  return lignes.map((l) => {
    const chiffree = aUnMontant(l.type);
    return creerLigne(l.type, tvaDe(l), {
      code: l.code ?? "",
      designation: l.designation,
      description: l.description ?? "",
      quantite: chiffree && l.montant === null ? depuisUnites(l.quantite, DECIMALES.quantite) : "",
      unite: l.unite ?? "",
      prixUnitaire: chiffree && l.montant === null ? depuisUnites(l.prixUnitaire, DECIMALES.prix) : "",
      remise: chiffree && l.remise ? depuisUnites(l.remise, DECIMALES.pourcentage) : "",
      meta: {
        id: l.id,
        articleId: l.articleId,
        nature: l.nature,
        coutUnitaire: null,
        montant: l.montant,
        tva: null,
        cle: `id:${l.id}`,
        rattachement: null,
        parent: null,
        lien: null,
        configuration: null,
      },
    });
  });
}
