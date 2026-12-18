/** Conversions entre les lignes de la grille (texte saisi) et les lignes de vente (unités entières). */
import { DECIMALES, aUnMontant, depuisUnites, versUnites } from "../calcul/calcul";
import { GroupeLigne, OptionTva, TvaLigne, ValeursLigne, creerLigne, nouvelleCle, suitSaLigne } from "../../shared/grille-lignes/lignes";
import { LignePreparee, LigneVente, SaisieLigneVente, SuiviLigne, TypeDocument } from "./ventes.model";

const texte = (v: string | null | undefined) => {
  const t = (v ?? "").trim();
  return t ? t : null;
};

/** Lignes de la grille → lignes envoyées à Rust (une sous-ligne désigne sa ligne par sa position). */
export function versSaisieLignes(valeurs: ValeursLigne[]): SaisieLigneVente[] {
  const positions = new Map(valeurs.map((v, i) => [v.meta.cle, i]));
  return valeurs.map((v) => {
    const chiffree = aUnMontant(v.type);
    const parent = v.meta.parent ? positions.get(v.meta.parent) : undefined;
    const rattachee = v.meta.rattachement && parent !== undefined ? { rattachement: v.meta.rattachement, rattacheeA: parent } : {};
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
      tauxTvaId: chiffree || v.type === "deduction" ? v.tva.id : null,
      coutUnitaire: chiffree ? v.meta.coutUnitaire : null,
      avancement: chiffree && v.avancement.trim() ? versUnites(v.avancement, DECIMALES.pourcentage) : null,
      configuration: v.type === "article" ? v.meta.configuration : null,
      ...rattachee,
    };
  });
}

/**
 * Lignes enregistrées (ou copiées) → lignes de grille, sous-lignes rattachées à leur ligne par
 * sa clé (« id:42 », ou une nouvelle clé pour une copie). `tvaDe` donne le taux de chaque ligne.
 */
export function versGroupesLignes(lignes: (LigneVente | SaisieLigneVente)[], tvaDe: (l: LigneVente | SaisieLigneVente) => TvaLigne): GroupeLigne[] {
  const cles = lignes.map((l) => (l.id !== null ? `id:${l.id}` : nouvelleCle()));
  return lignes.map((l, i) => {
    const parentId = "ligneRattacheeId" in l ? l.ligneRattacheeId : undefined;
    const position = parentId !== undefined ? lignes.findIndex((x) => x.id === parentId) : (l.rattacheeA ?? -1);
    return versGroupeLigne(l, tvaDe(l), {
      cle: cles[i],
      rattachement: l.rattachement && position >= 0 ? l.rattachement : null,
      parent: l.rattachement && position >= 0 ? cles[position] : null,
    });
  });
}

/** Une ligne enregistrée (ou copiée) → ligne de grille. */
export function versGroupeLigne(
  l: LigneVente | SaisieLigneVente,
  tva: TvaLigne,
  rattachement: { cle?: string; rattachement?: ValeursLigne["meta"]["rattachement"]; parent?: string | null } = {},
): GroupeLigne {
  const chiffree = aUnMontant(l.type);
  return creerLigne(l.type, tva, {
    code: l.code ?? "",
    designation: l.designation,
    description: l.description ?? "",
    quantite: chiffree ? depuisUnites(l.quantite, DECIMALES.quantite) : "",
    unite: l.unite ?? "",
    prixUnitaire: chiffree ? depuisUnites(l.prixUnitaire, DECIMALES.prix) : "",
    remise: chiffree && l.remise ? depuisUnites(l.remise, DECIMALES.pourcentage) : "",
    avancement: l.avancement !== null && l.avancement !== undefined ? depuisUnites(l.avancement, DECIMALES.pourcentage) : "",
    meta: {
      id: l.id,
      articleId: l.articleId,
      nature: l.nature,
      coutUnitaire: l.coutUnitaire,
      montant: "montant" in l ? l.montant : null,
      tva: "tva" in l ? l.tva : null,
      cle: rattachement.cle ?? (l.id !== null ? `id:${l.id}` : ""),
      rattachement: rattachement.rattachement ?? null,
      parent: rattachement.parent ?? null,
      configuration: l.configuration ?? null,
    },
  });
}

/**
 * Lignes de grille d'une ligne préparée et de ses sous-lignes (un article obligatoire porte la
 * sienne) : la ligne, puis ses sous-lignes rattachées par clé. `tvaDe` donne le taux d'une ligne.
 */
export function groupesPrepares(p: LignePreparee, tvaDe: (p: LignePreparee) => TvaLigne, parent: string | null = null): GroupeLigne[] {
  const cle = nouvelleCle();
  const groupe = versGroupeLigne(p.ligne, tvaDe(p), { cle, rattachement: parent ? (p.ligne.rattachement ?? null) : null, parent });
  return [groupe, ...(p.sousLignes ?? []).flatMap((s) => groupesPrepares(s, tvaDe, cle))];
}

/** Taux d'une ligne parmi les options (par identifiant), à défaut un taux sans identifiant. */
export function tvaDeLigne(options: OptionTva[], tauxTvaId: number | null, taux: number): TvaLigne {
  const option = options.find((o) => o.id !== null && o.id === tauxTvaId);
  return option ? { id: option.id, taux: option.taux } : { id: tauxTvaId, taux };
}

const qte = (q: number) => depuisUnites(q, DECIMALES.quantite);

/**
 * Suivi d'une ligne, affiché sous sa désignation :
 * - commande : « Cdé 3 · livré 2 · en préparation 1 · reste 1 » ;
 * - bon de livraison en préparation : « Cdé 3 · déjà livré 1 · maximum 2 » (sa quantité comprise).
 */
/** « Cdé 3 » : la quantité commandée, en abrégé. */
const commande = (quantite: string) => $localize`:Suivi d'une ligne, quantité commandée, en abrégé:Cdé ${quantite}:quantite:`;

export function texteSuivi(type: TypeDocument, s: SuiviLigne, quantiteLigne: number, brouillon: boolean): string {
  if (type === "bon_livraison") {
    const autres = s.livre - (brouillon ? 0 : quantiteLigne);
    const parties = [commande(qte(s.commande)), $localize`:Suivi d'une ligne de bon de livraison:déjà livré ${qte(Math.max(autres, 0))}:quantite:`];
    if (brouillon) parties.push($localize`:Suivi d'une ligne de bon de livraison:maximum ${qte(Math.max(quantiteLigne + s.disponible, 0))}:quantite:`);
    return parties.join(" · ");
  }
  const parties = [commande(qte(s.commande)), $localize`:Suivi d'une ligne de commande:livré ${qte(s.livre)}:quantite:`];
  if (s.enPreparation) parties.push($localize`:Suivi d'une ligne de commande:en préparation ${qte(s.enPreparation)}:quantite:`);
  parties.push($localize`:Suivi d'une ligne de commande:reste ${qte(s.reste)}:quantite:`);
  return parties.join(" · ");
}

/**
 * Quantités de référence des articles obligatoires (et ajoutés par la configuration) qui suivent
 * leur ligne (lui, sa ligne) : la
 * sous-ligne suit ensuite la quantité de sa ligne, au prorata, sans attendre le serveur. Seuls
 * les liens absents sont posés, ou ceux des lignes `forcer` (clés des lignes, après une réponse
 * du serveur) ; `suit` dit si le groupe d'une ligne suit sa quantité.
 */
export function quantitesDesLiens(
  groupes: GroupeLigne[],
  suit: (ligne: GroupeLigne) => boolean = () => true,
  forcer: ReadonlySet<string> = new Set(),
): void {
  const parCle = new Map(groupes.map((g) => [g.controls.meta.value.cle, g]));
  for (const g of groupes) {
    const meta = g.controls.meta.value;
    if (!suitSaLigne(meta.rattachement) || !meta.parent) continue;
    if (meta.lien && !forcer.has(meta.parent)) continue;
    const parent = parCle.get(meta.parent);
    if (!parent || !suit(parent)) continue;
    const qParent = versUnites(parent.controls.quantite.value, DECIMALES.quantite) ?? 0;
    const q = versUnites(g.controls.quantite.value, DECIMALES.quantite) ?? 0;
    if (qParent > 0) g.controls.meta.setValue({ ...meta, lien: { quantite: q, parent: qParent, vu: qParent } }, { emitEvent: false });
  }
}

