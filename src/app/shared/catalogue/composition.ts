import { FormControl, FormGroup } from "@angular/forms";

import { depuisUnites, versUnites } from "../../core/calcul/calcul";
import { ArticleResume, ComposantDetail, SaisieComposant } from "../../core/catalogue/catalogue.model";
import { LigneComposition } from "../../core/catalogue/calcul-catalogue";

/** Une ligne de composition dans le formulaire (quantité et perte saisies en texte). */
export type ComposantForm = FormGroup<{
  articleId: FormControl<number | null>;
  quantite: FormControl<string>;
  perte: FormControl<string>;
}>;

export function creerComposant(c: Partial<ComposantDetail> = {}): ComposantForm {
  return new FormGroup({
    articleId: new FormControl<number | null>(c.articleId ?? null),
    quantite: new FormControl(c.quantite !== undefined ? depuisUnites(c.quantite, 3) : "1", { nonNullable: true }),
    perte: new FormControl(c.perte ? depuisUnites(c.perte, 2) : "", { nonNullable: true }),
  });
}

/** Lignes prises en compte : article choisi et quantité valide. */
export function versComposants(valeurs: ComposantForm["value"][]): SaisieComposant[] {
  return valeurs
    .filter((v) => v.articleId !== null && v.articleId !== undefined)
    .map((v) => ({
      articleId: v.articleId ?? null,
      quantite: versUnites(v.quantite ?? "", 3),
      perte: versUnites(v.perte || "0", 2) ?? 0,
    }));
}

/** Lignes de calcul (coût et prix unitaires des composants) pour les totaux en direct. */
export function lignesDeCalcul(valeurs: ComposantForm["value"][], articles: readonly ArticleResume[]): (LigneComposition | null)[] {
  return valeurs.map((v) => {
    const article = articles.find((a) => a.id === v.articleId);
    const quantite = versUnites(v.quantite ?? "", 3);
    const perte = versUnites(v.perte || "0", 2);
    if (!article || quantite === null || perte === null) return null;
    return { cout: article.cout, prix: article.prixVente, quantite, perte, surDemande: !!article.surDemande };
  });
}
