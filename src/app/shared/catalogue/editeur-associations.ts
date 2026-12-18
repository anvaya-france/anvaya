import { ChangeDetectionStrategy, Component, input } from "@angular/core";
import { FormArray, ReactiveFormsModule } from "@angular/forms";

import { LIBELLES_TYPE_ASSOCIATION, TypeAssociation } from "../../core/catalogue/catalogue.model";
import { AssociationForm, creerAssociation } from "../../core/catalogue/donnees-article";
import { IconComponent } from "../icon.component";
import { ChampComponent } from "../ui/champ";
import { ChoixArticleComponent } from "./choix-article";

/**
 * Articles liés (accessoire, associé, obligatoire…) avec leur quantité par unité de l'article.
 * Leur usage sur les devis (obligatoires ajoutés, autres proposés) vient avec l'étape C4b.
 */
@Component({
  selector: "app-editeur-associations",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, IconComponent, ChampComponent, ChoixArticleComponent],
  template: `
    <div class="space-y-3" [formGroup]="$any(lignes().parent)">
      <div formArrayName="associations" class="space-y-3">
        @for (a of lignes().controls; track a; let i = $index) {
          <div class="grid items-end gap-3 sm:grid-cols-12" [formGroupName]="i" [attr.data-association]="i">
            <app-champ class="sm:col-span-3" libelle="Type" i18n-libelle="Type de lien entre articles">
              <select [id]="'lie-type-' + i" class="input" formControlName="type">
                @for (t of types; track t[0]) {
                  <option [value]="t[0]">{{ t[1] }}</option>
                }
              </select>
            </app-champ>
            <app-champ class="sm:col-span-6" libelle="Article" i18n-libelle>
              <app-choix-article formControlName="articleId" [exclure]="exclure()" [cle]="'lie-' + i" libelleAccessible="Article lié" i18n-libelleAccessible />
            </app-champ>
            <app-champ class="sm:col-span-2" libelle="Quantité" i18n-libelle>
              <input [id]="'lie-qte-' + i" class="input text-right" formControlName="quantite" inputmode="decimal" />
            </app-champ>
            <div class="flex justify-end">
              <button type="button" class="btn-icon" [attr.aria-label]="aria.retirerLArticleLie(i + 1)" (click)="retirer(i)">
                <app-icon name="trash" class="size-4" />
              </button>
            </div>
          </div>
        }
      </div>
      <button type="button" class="btn btn-secondary" data-associations="ajouter" (click)="ajouter()">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n>Ajouter un article lié</ng-container>
      </button>
    </div>
  `,
})
export class EditeurAssociationsComponent {
  /** Libellés accessibles avec une valeur : `aria-label` interpolé et balisé n'est pas rendu par Angular (docs/i18n.md). */
  protected readonly aria = {
    retirerLArticleLie: (rang: string | number) => $localize`Retirer l'article lié ${rang}:rang:`,
  };
  readonly lignes = input.required<FormArray<AssociationForm>>();
  /** L'article lui-même n'est pas proposé. */
  readonly exclure = input<readonly number[]>([]);
  protected readonly types = Object.entries(LIBELLES_TYPE_ASSOCIATION) as [TypeAssociation, string][];

  protected ajouter(): void {
    this.lignes().push(creerAssociation());
    this.lignes().markAsDirty();
  }

  protected retirer(i: number): void {
    this.lignes().removeAt(i);
    this.lignes().markAsDirty();
  }
}
