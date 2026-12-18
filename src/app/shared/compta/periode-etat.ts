import { ChangeDetectionStrategy, Component, model, output } from "@angular/core";
import { FormsModule } from "@angular/forms";

/**
 * Barre d'un état comptable : période (du, au) et « Écritures validées seulement ». Émet
 * `changer` après chaque modification valide ; le contenu projeté (genre, comptes…) se place avant.
 */
@Component({
  selector: "app-periode-etat",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [FormsModule],
  host: { class: "card mb-4 flex flex-wrap items-end gap-4 p-4 text-sm" },
  template: `
    <ng-content />
    <label class="flex flex-col gap-1 text-zinc-600">
      <ng-container i18n="Début d'une période">Du</ng-container>
      <input type="date" class="input w-auto" data-champ="du" [ngModel]="du()" (ngModelChange)="poser('du', $event)" />
    </label>
    <label class="flex flex-col gap-1 text-zinc-600">
      <ng-container i18n="Fin d'une période">Au</ng-container>
      <input type="date" class="input w-auto" data-champ="au" [ngModel]="au()" (ngModelChange)="poser('au', $event)" />
    </label>
    <label class="flex items-center gap-2 pb-2 text-zinc-700">
      <input type="checkbox" class="size-4 accent-brand-600" data-champ="validees" [ngModel]="validees()" (ngModelChange)="validees.set($event); changer.emit()" />
      <ng-container i18n="validation des écritures|Case à cocher d'un état comptable">Écritures validées seulement</ng-container>
    </label>
  `,
})
export class PeriodeEtatComponent {
  readonly du = model.required<string>();
  readonly au = model.required<string>();
  readonly validees = model(false);
  readonly changer = output<void>();

  protected poser(borne: "du" | "au", valeur: string): void {
    if (!valeur) return;
    (borne === "du" ? this.du : this.au).set(valeur);
    this.changer.emit();
  }
}
