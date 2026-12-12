import { signal } from "@angular/core";

import { ArticleResume, ComposantDetail, Marge } from "./catalogue.model";
import { ArticleProposable } from "./catalogues-fournisseurs.model";

/** Nombre de caractères à partir duquel les catalogues fournisseurs sont interrogés. */
export const SAISIE_MIN_FOURNISSEURS = 3;
/** Pause de frappe avant d'interroger les catalogues fournisseurs (ms). */
export const DELAI_FOURNISSEURS = 250;

/** Option d'une liste de choix d'article : l'article et son groupe (vide : « Mes articles »). */
export interface OptionArticle {
  article: ArticleResume;
  /** Nom du catalogue fournisseur ; vide pour « Mes articles ». */
  groupe: string | null;
  /** Premier article de son groupe fournisseur : le titre du groupe s'affiche avant lui. */
  entete: boolean;
}

function marge(cout: number, prix: number): Marge {
  const montant = prix - cout;
  return {
    montant,
    tauxMarge: cout ? Math.round((montant * 10000) / cout) : null,
    tauxMarque: prix ? Math.round((montant * 10000) / prix) : null,
  };
}

/** Article fournisseur au format des articles de « Mes articles » (listes de choix, calculs). */
export function depuisProposable(p: ArticleProposable): ArticleResume {
  return {
    id: p.id,
    code: p.code,
    designation: p.designation,
    nature: "fourniture",
    familleId: null,
    famille: null,
    unite: p.unite,
    // Sans taux connu, aucune option ne correspond : la ligne garde le sien en attendant le serveur.
    tauxTva: p.tauxTva ?? -1,
    cout: p.cout,
    prixVente: p.prixVente,
    marge: marge(p.cout, p.prixVente),
    modePrix: "fixe",
    fournisseurPrincipal: null,
    codeBarre: null,
    statut: "actif",
    creeLe: "",
    surDemande: p.surDemande || undefined,
    catalogueId: p.catalogueId,
    catalogue: p.catalogue,
  };
}

/** Composant fournisseur d'un ouvrage lu, au même format ; `null` pour « Mes articles ». */
export function depuisComposant(c: ComposantDetail): ArticleResume | null {
  if (c.catalogueId === undefined) return null;
  return {
    id: c.articleId,
    code: c.code,
    designation: c.designation,
    nature: c.nature,
    familleId: null,
    famille: null,
    unite: c.unite,
    tauxTva: -1,
    cout: c.coutUnitaire,
    prixVente: c.prixUnitaire,
    marge: marge(c.coutUnitaire, c.prixUnitaire),
    modePrix: "fixe",
    fournisseurPrincipal: null,
    codeBarre: null,
    statut: c.statut,
    creeLe: "",
    catalogueId: c.catalogueId,
    catalogue: c.catalogue,
  };
}

/**
 * Liste de choix : « Mes articles » d'abord, puis un groupe par catalogue fournisseur, dans
 * l'ordre où le serveur les donne (code exact d'abord). C'est aussi l'ordre du clavier.
 */
export function fusionnerResultats(propres: readonly ArticleResume[], fournisseurs: readonly ArticleProposable[]): OptionArticle[] {
  const options: OptionArticle[] = propres.map((article) => ({ article, groupe: null, entete: false }));
  const groupes = new Map<number, ArticleProposable[]>();
  for (const p of fournisseurs) {
    if (options.some((o) => o.article.id === p.id)) continue;
    groupes.set(p.catalogueId, [...(groupes.get(p.catalogueId) ?? []), p]);
  }
  for (const liste of groupes.values()) {
    liste.forEach((p, k) => options.push({ article: depuisProposable(p), groupe: p.catalogue, entete: k === 0 }));
  }
  return options;
}

/**
 * Recherche différée dans les catalogues fournisseurs pendant la frappe : à partir de
 * 3 caractères, après une pause ; seule la réponse à la dernière demande est gardée, et
 * seulement pour sa clé (ligne et texte). Hors Tauri ou en erreur : rien de plus.
 */
export class RechercheFournisseurs {
  private readonly reponse = signal<{ cle: string; articles: ArticleProposable[] } | null>(null);
  private minuteur: ReturnType<typeof setTimeout> | undefined;
  private numero = 0;

  constructor(private readonly chercher: (texte: string) => Promise<ArticleProposable[]>) {}

  demander(cle: string, texte: string): void {
    clearTimeout(this.minuteur);
    const n = ++this.numero;
    const t = texte.trim();
    if (t.length < SAISIE_MIN_FOURNISSEURS) {
      this.reponse.set(null);
      return;
    }
    this.minuteur = setTimeout(() => {
      this.chercher(t).then(
        (articles) => {
          if (n === this.numero) this.reponse.set({ cle, articles });
        },
        () => undefined,
      );
    }, DELAI_FOURNISSEURS);
  }

  annuler(): void {
    clearTimeout(this.minuteur);
    this.numero++;
    this.reponse.set(null);
  }

  /** Articles trouvés pour cette clé (lu dans un `computed`). */
  pour(cle: string): ArticleProposable[] {
    const r = this.reponse();
    return r?.cle === cle ? r.articles : [];
  }
}
