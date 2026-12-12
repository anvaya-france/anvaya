import { inject } from "@angular/core";
import { CanDeactivateFn } from "@angular/router";

import { ClippySimulationService } from "../../core/clippy/simulation.service";
import { ConfirmationService } from "./confirmation";

/** Page avec un formulaire dont la saisie peut être perdue en la quittant. */
export interface AvecModificationsNonEnregistrees {
  modificationsNonEnregistrees(): boolean;
}

/** Demande confirmation avant de quitter une page dont la saisie n'est pas enregistrée. */
export const quitterSansEnregistrer: CanDeactivateFn<AvecModificationsNonEnregistrees> = (page) =>
  inject(ClippySimulationService).ignorerGarde() ||
  !page.modificationsNonEnregistrees() ||
  inject(ConfirmationService).confirmer({
    titre: "Quitter sans enregistrer ?",
    message: "Les informations saisies sur cette page seront perdues.",
    libelleConfirmer: "Quitter sans enregistrer",
    libelleAnnuler: "Continuer la saisie",
    danger: true,
  });
