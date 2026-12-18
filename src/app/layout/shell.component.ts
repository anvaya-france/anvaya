import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  inject,
  signal,
  viewChild,
} from "@angular/core";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import { NavigationEnd, Router, RouterOutlet } from "@angular/router";
import { isTauri } from "@tauri-apps/api/core";

import { MiseAJourService } from "../core/mise-a-jour/mise-a-jour.service";
import { ConfirmationService } from "../shared/ui/confirmation";
import { PagesAffichees } from "../shared/ui/garde-modifications";
import { filter } from "rxjs";

import { ClippyOverlayComponent } from "../shared/clippy/clippy-overlay.component";
import { ClippyWidgetComponent } from "../shared/clippy/clippy-widget.component";
import { SidebarComponent } from "./sidebar.component";
import { TopbarComponent } from "./topbar.component";

/** Structure de l'application : menu latéral + barre supérieure + contenu routé. */
@Component({
  selector: "app-shell",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterOutlet, SidebarComponent, TopbarComponent, ClippyWidgetComponent, ClippyOverlayComponent],
  templateUrl: "./shell.component.html",
})
export class ShellComponent {
  /** Menu ouvert en mode tiroir (écrans étroits uniquement). */
  protected readonly sidebarOpen = signal(false);
  private readonly main = viewChild.required<ElementRef<HTMLElement>>("main");
  protected readonly pages = inject(PagesAffichees);
  private readonly confirmation = inject(ConfirmationService);

  /** La page affichée occupe toute la largeur (route data `pleinEcran`, ex. Modèles d'impression). */
  protected readonly pleinEcran = signal(false);
  private readonly router = inject(Router);

  constructor() {
    this.router.events
      .pipe(
        filter((e) => e instanceof NavigationEnd),
        takeUntilDestroyed(),
      )
      .subscribe(() => {
        let r = this.router.routerState.snapshot.root;
        while (r.firstChild) r = r.firstChild;
        this.pleinEcran.set(r.data["pleinEcran"] === true);
        this.sidebarOpen.set(false);
        this.main().nativeElement.scrollTop = 0;
      });
    // Nouvelle version d'anvaya ? Recherchée une fois, quelques secondes après le démarrage.
    inject(MiseAJourService).demarrer();
    // Fermer la fenêtre avec une saisie non enregistrée : demander d'abord (audit). Le module
    // de la fenêtre se charge à part : il pèserait sur le démarrage.
    if (isTauri()) void this.garderLaFermeture();
  }

  private async garderLaFermeture(): Promise<void> {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    const fenetre = getCurrentWindow();
    await fenetre.onCloseRequested(async (e) => {
      if (!this.pages.modifiees()) return;
      e.preventDefault();
      const ok = await this.confirmation.confirmer({
        titre: $localize`Fermer sans enregistrer ?`,
        message: $localize`Les informations saisies sur cette page seront perdues.`,
        libelleConfirmer: $localize`Fermer sans enregistrer`,
        libelleAnnuler: $localize`Continuer la saisie`,
        danger: true,
      });
      if (ok) await fenetre.destroy();
    });
  }
}
