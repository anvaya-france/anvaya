/**
 * Masquage de ce que Clippy envoie à Google Gemini (docs/clippy.md) : l'écran est décrit par sa
 * structure, sans les noms, montants et coordonnées des clients. Les valeurs des champs ne
 * partent jamais (l'observateur n'envoie que « déjà rempli »).
 */

/** Fiches (route avec un identifiant) : libellé générique à la place du nom affiché. */
const FICHES: readonly [RegExp, string][] = [
  [/^\/clients\/\d+/, "Fiche client"],
  [/^\/fournisseurs\/\d+/, "Fiche fournisseur"],
  [/^\/devis\/\d+/, "Devis"],
  [/^\/commandes\/\d+/, "Commande"],
  [/^\/bons-livraison\/\d+/, "Bon de livraison"],
  [/^\/factures\/\d+/, "Facture"],
  [/^\/avoirs\/\d+/, "Avoir"],
  [/^\/encaissements\/\d+/, "Règlement"],
  [/^\/remises-cheques\/\d+/, "Remise de chèques"],
  [/^\/bibliotheque\/\d+/, "Article"],
  [/^\/catalogues-fournisseurs\/\d+/, "Catalogue fournisseur"],
  [/^\/configurateur\/modeles\/\d+/, "Modèle de configuration"],
  [/^\/structure\/questions\/\d+/, "Question du configurateur"],
  [/^\/demandes-prix\/\d+/, "Demande de prix"],
  [/^\/commandes-fournisseurs\/\d+/, "Commande fournisseur"],
  [/^\/receptions\/\d+/, "Bon de réception"],
  [/^\/factures-fournisseurs\/\d+/, "Facture fournisseur"],
  [/^\/avoirs-fournisseurs\/\d+/, "Avoir fournisseur"],
  [/^\/paiements-fournisseurs\/\d+/, "Paiement fournisseur"],
  [/^\/virements-sepa\/\d+/, "Virement SEPA"],
  [/^\/factures-recues\/\d+/, "Facture reçue"],
  [/^\/ecritures\/\d+/, "Écriture comptable"],
  // Les mouvements d'un compte ou d'un tiers (le nom du client en lien ou en titre).
  [/^\/consultation-compte$/, "Consultation de compte"],
];

/**
 * Libellé générique d'une fiche si `route` en désigne une (`/clients/12` → « Fiche client »),
 * sinon `null`. Une route inconnue avec un identifiant devient « Fiche ».
 */
export function libelleFiche(route: string | null | undefined): string | null {
  if (!route) return null;
  const chemin = route.split(/[?#]/)[0];
  for (const [motif, libelle] of FICHES) {
    if (motif.test(chemin)) return libelle;
  }
  return /\/\d+(\/|$)/.test(chemin) ? "Fiche" : null;
}

const EMAIL = /[\w.+-]+@[\w-]+(?:\.[\w-]+)+/g;
const IBAN = /\b[A-Z]{2}\d{2}(?:[  ]?[A-Z0-9]{4}){2,7}(?:[  ]?[A-Z0-9]{1,4})?\b/g;
const TELEPHONE = /(?:\+33[  .]?|\b0)[1-9](?:[  .-]?\d{2}){4}\b/g;
const MONTANT = /-?\d[\d   .,]*[   ]?€/g;
/** SIRET, SIREN, numéros longs (9 chiffres ou plus, espaces permis). */
const NUMERO = /\b\d(?:[   ]?\d){8,}\b/g;

/**
 * Remplace dans un texte les emails, IBAN, téléphones, montants et numéros longs par un repère.
 * Les numéros de pièces (F2026-00001) et les dates restent.
 */
export function masquerTexte(texte: string): string {
  if (!texte) return texte;
  return texte
    .replace(EMAIL, "[email]")
    .replace(IBAN, "[IBAN]")
    .replace(TELEPHONE, "[téléphone]")
    .replace(MONTANT, "[montant]")
    .replace(NUMERO, "[numéro]");
}

/** Route d'un lien, sans les adresses mail ni les numéros de téléphone. */
export function masquerRoute(route: string | null): string | null {
  if (!route) return route;
  if (/^(mailto|tel):/i.test(route)) return route.toLowerCase().startsWith("tel") ? "[téléphone]" : "[email]";
  return route;
}
