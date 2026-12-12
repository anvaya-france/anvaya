import { ChangeDetectionStrategy, Component, computed, inject, output } from "@angular/core";
import { RouterLink } from "@angular/router";

import { ParametresService } from "../core/parametres/parametres.service";
import { initiales } from "../core/utils";
import { IconComponent } from "../shared/icon.component";

/** Barre supérieure : bouton menu (mobile), recherche, notifications, entreprise. */
@Component({
  selector: "app-topbar",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent],
  templateUrl: "./topbar.component.html",
})
export class TopbarComponent {
  readonly menuToggle = output<void>();
  private readonly parametres = inject(ParametresService);
  protected readonly nomEntreprise = computed(() => this.parametres.etat()?.nomLegal || "Votre entreprise");
  protected readonly initialesEntreprise = computed(() => initiales(this.nomEntreprise()) || "?");
}
