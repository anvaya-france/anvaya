import { ChangeDetectionStrategy, Component, input } from "@angular/core";
import { FormArray, ReactiveFormsModule } from "@angular/forms";

import { LIBELLES_TYPE_REFERENCE, TypeReference } from "../../core/catalogue/catalogue.model";
import { ReferenceForm, creerReference } from "../../core/catalogue/donnees-article";
import { IconComponent } from "../icon.component";
import { ChampComponent } from "../ui/champ";

/** Références d'un article en plus du code-barres (fabricant, ancien code, EAN…) : la recherche les trouve. */
@Component({
  selector: "app-editeur-references",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, IconComponent, ChampComponent],
  template: `
    <div class="space-y-3" [formGroup]="$any(lignes().parent)">
      <div formArrayName="references" class="space-y-3">
        @for (r of lignes().controls; track r; let i = $index) {
          <div class="grid items-end gap-3 sm:grid-cols-6" [formGroupName]="i" [attr.data-reference]="i">
            <app-champ class="sm:col-span-2" libelle="Type" i18n-libelle="Type de référence d'un article">
              <select [id]="'ref-type-' + i" class="input" formControlName="type">
                @for (t of types; track t[0]) {
                  <option [value]="t[0]">{{ t[1] }}</option>
                }
              </select>
            </app-champ>
            <app-champ class="sm:col-span-3" libelle="Référence" i18n-libelle>
              <input [id]="'ref-' + i" class="input font-mono" formControlName="reference" />
            </app-champ>
            <div class="flex justify-end">
              <button type="button" class="btn-icon" [attr.aria-label]="aria.retirerLaReference(i + 1)" (click)="retirer(i)">
                <app-icon name="trash" class="size-4" />
              </button>
            </div>
          </div>
        }
      </div>
      <button type="button" class="btn btn-secondary" data-references="ajouter" (click)="ajouter()">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n>Ajouter une référence</ng-container>
      </button>
    </div>
  `,
})
export class EditeurReferencesComponent {
  /** Libellés accessibles avec une valeur : `aria-label` interpolé et balisé n'est pas rendu par Angular (docs/i18n.md). */
  protected readonly aria = {
    retirerLaReference: (rang: string | number) => $localize`Retirer la référence ${rang}:rang:`,
  };
  readonly lignes = input.required<FormArray<ReferenceForm>>();
  protected readonly types = Object.entries(LIBELLES_TYPE_REFERENCE) as [TypeReference, string][];

  protected ajouter(): void {
    this.lignes().push(creerReference());
    this.lignes().markAsDirty();
  }

  protected retirer(i: number): void {
    this.lignes().removeAt(i);
    this.lignes().markAsDirty();
  }
}
