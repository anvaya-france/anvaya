import { BilanCopie } from "./societes.service";

/** « 120 articles, 2 produits configurables, 1 catalogue fournisseur et les réglages repris. » */
export function texteCopie(b: BilanCopie): string {
  const n = (nombre: number, singulier: string, pluriel: string) => `${nombre} ${nombre > 1 ? pluriel : singulier}`;
  const parties = [n(b.articles, "article", "articles")];
  if (b.produitsConfigurables) parties.push(n(b.produitsConfigurables, "produit configurable", "produits configurables"));
  if (b.cataloguesFournisseurs) parties.push(n(b.cataloguesFournisseurs, "catalogue fournisseur", "catalogues fournisseurs"));
  return `${parties.join(", ")} et les réglages repris.`;
}
