import { ChangeDetectionStrategy, Component, input } from "@angular/core";
import { FormArray, FormControl, ReactiveFormsModule } from "@angular/forms";

import { IconComponent } from "../icon.component";
import { ChampComponent } from "../ui/champ";
import { ContactForm, creerContact } from "./saisie-tiers";

/**
 * Liste modifiable des contacts d'une fiche (client ou fournisseur), avec le choix
 * du contact principal. Les identifiants des champs (`ct-nom-0`…) servent aux tests.
 */
@Component({
  selector: "app-editeur-contacts",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, IconComponent, ChampComponent],
  template: `
    <div class="space-y-4" [formGroup]="$any(contacts().parent)">
      <div class="space-y-4" [formArrayName]="nomTableau()">
        @for (contact of contacts().controls; track contact; let i = $index) {
          <div class="card p-5" [formGroupName]="i">
            <div class="mb-4 flex items-center justify-between gap-3">
              <label class="inline-flex cursor-pointer items-center gap-2 text-sm font-medium text-zinc-700">
                <input
                  type="radio"
                  name="contactPrincipal"
                  class="size-4 accent-brand-600"
                  [formControl]="principal()"
                  [value]="i"
                />
                <ng-container i18n>Contact principal</ng-container>
              </label>
              <button
                type="button"
                class="btn-icon -my-1"
                [attr.aria-label]="libelleRetirer(i + 1)"
                (click)="retirer(i)"
              >
                <app-icon name="trash" class="size-4" />
              </button>
            </div>
            <div class="grid gap-4 sm:grid-cols-6">
              <app-champ class="sm:col-span-1" libelle="Civilité" i18n-libelle>
                <select [id]="'ct-civ-' + i" class="input px-2" formControlName="civilite">
                  <option value="">-</option>
                  <option value="M." i18n="Civilité, monsieur">M.</option>
                  <option value="Mme" i18n="Civilité, madame">Mme</option>
                </select>
              </app-champ>
              <app-champ class="sm:col-span-2" libelle="Prénom" i18n-libelle>
                <input [id]="'ct-prenom-' + i" class="input" formControlName="prenom" autocomplete="off" />
              </app-champ>
              <app-champ class="sm:col-span-3" libelle="Nom" i18n-libelle="nom de famille|" requis [controleSupplementaire]="contact">
                <input [id]="'ct-nom-' + i" class="input" formControlName="nom" autocomplete="off" />
              </app-champ>
              <app-champ class="sm:col-span-3" libelle="Fonction" i18n-libelle>
                <input
                  [id]="'ct-fonction-' + i"
                  class="input"
                  formControlName="fonction"
                  placeholder="Gérant, gestionnaire…"
                  i18n-placeholder
                  autocomplete="off"
                />
              </app-champ>
              <app-champ class="sm:col-span-3" libelle="Service" i18n-libelle>
                <input [id]="'ct-service-' + i" class="input" formControlName="service" placeholder="Achats, travaux…" i18n-placeholder autocomplete="off" />
              </app-champ>
              <app-champ class="sm:col-span-2" libelle="Email" i18n-libelle>
                <input [id]="'ct-email-' + i" type="email" class="input" formControlName="email" autocomplete="off" />
              </app-champ>
              <app-champ class="sm:col-span-2" libelle="Téléphone" i18n-libelle>
                <input [id]="'ct-tel-' + i" type="tel" class="input" formControlName="telephone" autocomplete="off" />
              </app-champ>
              <app-champ class="sm:col-span-2" libelle="Mobile" i18n-libelle>
                <input [id]="'ct-mobile-' + i" type="tel" class="input" formControlName="mobile" autocomplete="off" />
              </app-champ>
            </div>
          </div>
        }
      </div>
      <button type="button" class="btn btn-secondary" data-contacts="ajouter" (click)="ajouter()">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n>Ajouter un contact</ng-container>
      </button>
    </div>
  `,
})
export class EditeurContactsComponent {
  readonly contacts = input.required<FormArray<ContactForm>>();
  /** Index du contact principal dans `contacts`. */
  readonly principal = input.required<FormControl<number>>();
  /** Nom du tableau dans le formulaire parent. */
  readonly nomTableau = input("contacts");

  protected readonly libelleRetirer = (n: number) => $localize`Retirer le contact ${n}:numero:`;

  protected ajouter(): void {
    this.contacts().push(creerContact());
    this.contacts().markAsDirty();
  }

  protected retirer(i: number): void {
    this.contacts().removeAt(i);
    this.contacts().markAsDirty();
    const principal = this.principal();
    if (principal.value === i) principal.setValue(0);
    else if (principal.value > i) principal.setValue(principal.value - 1);
  }
}
