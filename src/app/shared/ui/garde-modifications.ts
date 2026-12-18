import { Injectable, inject } from "@angular/core";
import { CanDeactivateFn } from "@angular/router";

import { GardeDemoClippy } from "../../core/clippy/garde-demo";
import { ConfirmationService } from "./confirmation";

/** Page avec un formulaire dont la saisie peut être perdue en la quittant. */
export interface AvecModificationsNonEnregistrees {
  modificationsNonEnregistrees(): boolean;
}

function gardee(page: object): page is AvecModificationsNonEnregistrees {
  return typeof (page as Partial<AvecModificationsNonEnregistrees>).modificationsNonEnregistrees === "function";
}

/** Pages affichées par les zones de navigation : la fermeture de la fenêtre leur demande si
 *  une saisie serait perdue (audit : fermer la fenêtre perdait tout sans prévenir). */
@Injectable({ providedIn: "root" })
export class PagesAffichees {
  private readonly pages = new Set<object>();
  ajouter(page: object): void {
    this.pages.add(page);
  }
  retirer(page: object): void {
    this.pages.delete(page);
  }
  modifiees(): boolean {
    return [...this.pages].some((p) => gardee(p) && p.modificationsNonEnregistrees());
  }
}

/** Demande confirmation avant de quitter une page dont la saisie n'est pas enregistrée. */
export const quitterSansEnregistrer: CanDeactivateFn<AvecModificationsNonEnregistrees> = (page) =>
  inject(GardeDemoClippy).ignorer() ||
  !page.modificationsNonEnregistrees() ||
  inject(ConfirmationService).confirmer({
    titre: $localize`Quitter sans enregistrer ?`,
    message: $localize`Les informations saisies sur cette page seront perdues.`,
    libelleConfirmer: $localize`Quitter sans enregistrer`,
    libelleAnnuler: $localize`Continuer la saisie`,
    danger: true,
  });
