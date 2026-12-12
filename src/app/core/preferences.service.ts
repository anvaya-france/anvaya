import { Injectable } from "@angular/core";

import { appeler, baseDisponible } from "./commande";

/**
 * Préférences de l'application (colonnes des listes, menu ouvert, sauvegardes…).
 * Stockées dans la base SQLite, donc incluses dans les sauvegardes ;
 * dans un simple navigateur (npm start), repli sur le localStorage.
 */
@Injectable({ providedIn: "root" })
export class PreferencesService {
  async lire<T>(cle: string, defaut: T): Promise<T> {
    try {
      if (baseDisponible) {
        const valeur = await appeler<T | null>("lire_preference", { cle });
        return valeur ?? defaut;
      }
      const texte = localStorage.getItem(`anvaya.${cle}`);
      return texte === null ? defaut : (JSON.parse(texte) as T);
    } catch {
      return defaut;
    }
  }

  async ecrire<T>(cle: string, valeur: T): Promise<void> {
    if (baseDisponible) {
      await appeler<void>("ecrire_preference", { cle, valeur });
    } else {
      localStorage.setItem(`anvaya.${cle}`, JSON.stringify(valeur));
    }
  }
}
