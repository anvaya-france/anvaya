import { selonNombre } from "../i18n/pluriel";
import { BilanCopie } from "./societes.service";

/** « 120 articles, 2 produits configurables, 1 catalogue fournisseur et les réglages repris. » */
export function texteCopie(b: BilanCopie): string {
  const articles = selonNombre(b.articles, {
    one: $localize`${b.articles}:nombre: article`,
    other: $localize`${b.articles}:nombre: articles`,
  });
  const produits = selonNombre(b.produitsConfigurables, {
    one: $localize`${b.produitsConfigurables}:nombre: produit configurable`,
    other: $localize`${b.produitsConfigurables}:nombre: produits configurables`,
  });
  const catalogues = selonNombre(b.cataloguesFournisseurs, {
    one: $localize`${b.cataloguesFournisseurs}:nombre: catalogue fournisseur`,
    other: $localize`${b.cataloguesFournisseurs}:nombre: catalogues fournisseurs`,
  });
  if (b.produitsConfigurables && b.cataloguesFournisseurs) {
    return $localize`:Bilan de la copie d'une société:${articles}:articles:, ${produits}:produits:, ${catalogues}:catalogues: et les réglages repris.`;
  }
  if (b.produitsConfigurables) {
    return $localize`:Bilan de la copie d'une société:${articles}:articles:, ${produits}:produits: et les réglages repris.`;
  }
  if (b.cataloguesFournisseurs) {
    return $localize`:Bilan de la copie d'une société:${articles}:articles:, ${catalogues}:catalogues: et les réglages repris.`;
  }
  return $localize`:Bilan de la copie d'une société:${articles}:articles: et les réglages repris.`;
}
