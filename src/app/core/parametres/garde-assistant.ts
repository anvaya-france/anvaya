import { inject } from "@angular/core";
import { CanActivateChildFn, Router } from "@angular/router";

import { ParametresService } from "./parametres.service";

/**
 * Ouvre l'assistant de démarrage tant que l'entreprise n'est ni configurée ni « passée ».
 * L'état n'est chargé qu'une fois par session (ensuite il est en mémoire).
 */
export const assistantSiNecessaire: CanActivateChildFn = async () => {
  // inject() doit être appelé avant tout « await ».
  const parametres = inject(ParametresService);
  const router = inject(Router);
  if (!parametres.disponible) return true;
  if (!parametres.etat()) {
    try {
      await parametres.chargerEssentiel();
    } catch {
      return true; // ne jamais bloquer l'application si la lecture échoue
    }
  }
  const etat = parametres.etat();
  return etat && !etat.configuree && !etat.ignoree ? router.createUrlTree(["/assistant"]) : true;
};
