/**
 * Masquage de ce que Clippy envoie à Google Gemini (docs/clippy.md) : l'écran est décrit par sa
 * structure, sans les noms, montants et coordonnées des clients. Les valeurs des champs ne
 * partent jamais (l'observateur n'envoie que « déjà rempli »).
 */

/**
 * Fiches (route avec un identifiant) : libellé générique à la place du nom affiché. Les motifs
 * portent sur la route (jamais sur le texte de l'écran) ; les libellés sont envoyés à Gemini
 * comme nom de l'écran ou du lien, dans la langue de l'interface comme le reste de l'écran.
 */
const FICHES: readonly [RegExp, string][] = [
  [/^\/clients\/\d+/, $localize`Fiche client`],
  [/^\/fournisseurs\/\d+/, $localize`Fiche fournisseur`],
  [/^\/devis\/\d+/, $localize`Devis`],
  [/^\/commandes\/\d+/, $localize`Commande`],
  [/^\/bons-livraison\/\d+/, $localize`Bon de livraison`],
  [/^\/factures\/\d+/, $localize`Facture`],
  [/^\/avoirs\/\d+/, $localize`:avoir (document)|:Avoir`],
  [/^\/encaissements\/\d+/, $localize`:règlement client|:Règlement`],
  [/^\/remises-cheques\/\d+/, $localize`Remise de chèques`],
  [/^\/bibliotheque\/\d+/, $localize`Article`],
  [/^\/catalogues-fournisseurs\/\d+/, $localize`Catalogue fournisseur`],
  [/^\/configurateur\/modeles\/\d+/, $localize`Modèle de configuration`],
  [/^\/structure\/questions\/\d+/, $localize`Question du configurateur`],
  [/^\/demandes-prix\/\d+/, $localize`Demande de prix`],
  [/^\/commandes-fournisseurs\/\d+/, $localize`Commande fournisseur`],
  [/^\/receptions\/\d+/, $localize`Bon de réception`],
  [/^\/factures-fournisseurs\/\d+/, $localize`Facture fournisseur`],
  [/^\/avoirs-fournisseurs\/\d+/, $localize`Avoir fournisseur`],
  [/^\/paiements-fournisseurs\/\d+/, $localize`Paiement fournisseur`],
  [/^\/virements-sepa\/\d+/, $localize`Virement SEPA`],
  [/^\/factures-recues\/\d+/, $localize`Facture reçue`],
  [/^\/ecritures\/\d+/, $localize`Écriture comptable`],
  // Les mouvements d'un compte ou d'un tiers (le nom du client en lien ou en titre).
  [/^\/consultation-compte$/, $localize`Consultation de compte`],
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
  return /\/\d+(\/|$)/.test(chemin) ? $localize`:Écran d'un document ou d'une fiche dont le type est inconnu|:Fiche` : null;
}

const EMAIL = /[\w.+-]+@[\w-]+(?:\.[\w-]+)+/g;
const IBAN = /\b[A-Z]{2}\d{2}(?:[  ]?[A-Z0-9]{4}){2,7}(?:[  ]?[A-Z0-9]{1,4})?\b/g;
const TELEPHONE = /(?:\+33[  .]?|\b0)[1-9](?:[  .-]?\d{2}){4}\b/g;
/**
 * Montant en euros, quelle que soit la langue de l'interface : « 1 234,56 € » (fr), « 1234,56 € »
 * (es-ES), « €1,234.56 » ou « -€50.00 » (en-GB).
 */
const MONTANT = /-?€[   ]?\d+(?:[,.   ]\d{3})*(?:[.,]\d+)?|-?\d[\d   .,]*[   ]?€/g;
/** SIRET, SIREN, numéros longs (9 chiffres ou plus, espaces permis). */
const NUMERO = /\b\d(?:[   ]?\d){8,}\b/g;

/**
 * Remplace dans un texte les emails, IBAN, téléphones, montants et numéros longs par un repère.
 * Les numéros de pièces (F2026-00001) et les dates restent.
 */
export function masquerTexte(texte: string): string {
  if (!texte) return texte;
  return texte
    // Repères fixes, cités tels quels dans le prompt de Clippy (src-tauri/src/clippy/gemini.rs).
    .replace(EMAIL, "[email]")
    .replace(IBAN, "[IBAN]")
    .replace(TELEPHONE, "[téléphone]") // i18n-ignorer
    .replace(MONTANT, "[montant]")
    .replace(NUMERO, "[numéro]"); // i18n-ignorer
}

/** Route d'un lien, sans les adresses mail ni les numéros de téléphone. */
export function masquerRoute(route: string | null): string | null {
  if (!route) return route;
  if (/^(mailto|tel):/i.test(route)) return route.toLowerCase().startsWith("tel") ? "[téléphone]" : "[email]"; // i18n-ignorer
  return route;
}
