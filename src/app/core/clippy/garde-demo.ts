import { Injectable, signal } from "@angular/core";

/**
 * Pendant qu'une démonstration de Clippy navigue, la garde « Quitter sans enregistrer ? » ne
 * demande rien. Ce signal est à part pour que la garde, chargée au démarrage avec les routes,
 * n'entraîne pas la simulation et l'observateur de Clippy, chargés plus tard avec Clippy.
 */
@Injectable({ providedIn: "root" })
export class GardeDemoClippy {
  readonly ignorer = signal(false);
}
