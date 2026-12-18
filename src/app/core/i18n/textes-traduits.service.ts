import { Injectable } from "@angular/core";

import { appeler, baseDisponible } from "../commande";

/** Langue d'une traduction de texte configurable : le français reste dans le champ d'origine. */
export type LangueTraduction = "en-GB" | "es-ES";

/** Traduction d'un champ d'une ligne (`textes_traduits`, src-tauri/src/commun/textes.rs). */
export interface TexteTraduit {
  champ: string;
  langue: LangueTraduction;
  texte: string;
}

/**
 * Traductions des textes configurables (modèles d'e-mail, relances, mentions, CGV…). Pour un
 * paramètre unique (`parametres_documents`, `parametres_relances`, `charte_impression`,
 * `parametres_email`), la ligne vaut 1.
 */
@Injectable({ providedIn: "root" })
export class TextesTraduitsService {
  readonly disponible = baseDisponible;

  /** Toutes les traductions de la ligne, tous champs confondus. */
  lire = (tableNom: string, ligneId: number) => appeler<TexteTraduit[]>("lire_textes_traduits", { tableNom, ligneId });

  /** Remplace les traductions des champs envoyés ; un texte vide supprime la traduction. */
  enregistrer = (tableNom: string, ligneId: number, textes: TexteTraduit[]) =>
    appeler<void>("enregistrer_textes_traduits", { tableNom, ligneId, textes });
}
