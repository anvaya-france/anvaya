import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, input, output } from "@angular/core";

import type { FormatExport } from "../../core/export.service";
import { IconComponent } from "../icon.component";

/** Bouton « Exporter » d'un état comptable : classeur Excel ou CSV. */
@Component({
  selector: "app-menu-export",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [CdkMenu, CdkMenuItem, CdkMenuTrigger, IconComponent],
  template: `
    <button type="button" class="btn btn-secondary" data-action="exporter-etat" [disabled]="desactive()" [cdkMenuTriggerFor]="menu">
      <app-icon name="download" class="size-4" />
      <ng-container i18n="Bouton qui ouvre le menu d'export">Exporter</ng-container>
    </button>
    <ng-template #menu>
      <div cdkMenu class="menu" data-liste="menu-export">
        <button cdkMenuItem class="menu-item" data-export="xlsx" (cdkMenuItemTriggered)="exporter.emit('xlsx')">
          <app-icon name="file-spreadsheet" class="size-4 text-emerald-600" />
          <ng-container i18n>Classeur Excel (.xlsx)</ng-container>
        </button>
        <button cdkMenuItem class="menu-item" data-export="csv" (cdkMenuItemTriggered)="exporter.emit('csv')">
          <app-icon name="file-text" class="size-4 text-zinc-400" />
          <ng-container i18n>Fichier CSV (.csv)</ng-container>
        </button>
      </div>
    </ng-template>
  `,
})
export class MenuExportComponent {
  readonly desactive = input(false);
  readonly exporter = output<FormatExport>();
}
