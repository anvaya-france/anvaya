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

  constructor() {
    inject(Router)
      .events.pipe(
        filter((e) => e instanceof NavigationEnd),
        takeUntilDestroyed(),
      )
      .subscribe(() => {
        this.sidebarOpen.set(false);
        this.main().nativeElement.scrollTop = 0;
      });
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
        titre: "Fermer sans enregistrer ?",
        message: "Les informations saisies sur cette page seront perdues.",
        libelleConfirmer: "Fermer sans enregistrer",
        libelleAnnuler: "Continuer la saisie",
        danger: true,
      });
      if (ok) await fenetre.destroy();
    });
  }
}
