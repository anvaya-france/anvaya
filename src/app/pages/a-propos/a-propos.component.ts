import { ChangeDetectionStrategy, Component, signal } from "@angular/core";
import { getVersion } from "@tauri-apps/api/app";
import { isTauri } from "@tauri-apps/api/core";

import { NOM_APPLICATION, SLOGAN } from "../../core/application";
import { ouvrirLien } from "../../core/externe";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";

/** Aide › Informations : version, licence GPL v3 et crédit OpenConcerto. */
@Component({
  selector: "app-a-propos",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [IconComponent, PageHeaderComponent],
  templateUrl: "./a-propos.component.html",
})
export class AProposComponent {
  protected readonly nomApplication = NOM_APPLICATION;
  protected readonly slogan = SLOGAN;
  protected readonly version = signal<string | null>(null);
  protected readonly ouvrir = ouvrirLien;

  constructor() {
    if (isTauri()) {
      getVersion().then((v) => this.version.set(v));
    }
  }
}
