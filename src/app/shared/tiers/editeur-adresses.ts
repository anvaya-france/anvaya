import { ChangeDetectionStrategy, Component, inject, input } from "@angular/core";
import { FormArray, ReactiveFormsModule } from "@angular/forms";

import { ParametresService } from "../../core/parametres/parametres.service";
import { libelleTypeAdresse, TypeAdresse } from "../../core/tiers/tiers.model";
import { IconComponent } from "../icon.component";
import { AutocompletionAdresseDirective } from "../ui/autocompletion-adresse";
import { ChampComponent } from "../ui/champ";
import { ChoixPaysComponent } from "../ui/choix-pays";
import { AdresseForm, creerAdresse } from "./saisie-tiers";

/**
 * Adresses supplémentaires d'une fiche : facturation, livraison / chantier, enlèvement…
 * Pour chaque type, une adresse est « par défaut » (proposée sur les documents).
 */
@Component({
  selector: "app-editeur-adresses",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, IconComponent, ChampComponent, AutocompletionAdresseDirective, ChoixPaysComponent],
  template: `
    <div class="space-y-4" [formGroup]="$any(adresses().parent)">
      <div class="space-y-4" formArrayName="autresAdresses">
        @for (adresse of adresses().controls; track adresse; let i = $index) {
          <div class="card p-5" [formGroupName]="i" [attr.data-adresse]="i">
            <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
              <div class="flex items-center gap-3">
                <label class="sr-only" [for]="'ad-type-' + i" i18n>Type d'adresse</label>
                <select [id]="'ad-type-' + i" class="input w-auto" formControlName="type">
                  @for (t of types(); track t) {
                    <option [value]="t">{{ libelle(t) }}</option>
                  }
                </select>
                <label class="inline-flex cursor-pointer items-center gap-2 text-sm text-zinc-700">
                  <input type="checkbox" class="size-4 accent-brand-600" formControlName="parDefaut" />
                  <ng-container i18n="accord avec « adresse »|">Par défaut</ng-container>
                </label>
              </div>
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
              <app-champ class="sm:col-span-3" libelle="Libellé" i18n-libelle>
                <input [id]="'ad-libelle-' + i" class="input" formControlName="libelle" placeholder="Ex. Chantier rue des Lilas" i18n-placeholder autocomplete="off" />
              </app-champ>
              <app-champ class="sm:col-span-3" libelle="Destinataire" i18n-libelle>
                <input [id]="'ad-dest-' + i" class="input" formControlName="destinataire" placeholder="Nom à l'attention de…" i18n-placeholder autocomplete="off" />
              </app-champ>
              <app-champ class="sm:col-span-6" libelle="Adresse" i18n-libelle>
                <input
                  [id]="'ad-ligne1-' + i"
                  class="input"
                  formControlName="ligne1"
                  placeholder="N° et rue" i18n-placeholder
                  autocomplete="off"
                  appAutocompletionAdresse
                  [groupeAdresse]="adresse"
                />
              </app-champ>
              <app-champ class="sm:col-span-6" libelle="Complément d'adresse" i18n-libelle>
                <input [id]="'ad-ligne2-' + i" class="input" formControlName="ligne2" autocomplete="off" />
              </app-champ>
              <app-champ class="sm:col-span-2" libelle="Code postal" i18n-libelle>
                <input
                  [id]="'ad-cp-' + i"
                  class="input"
                  formControlName="codePostal"
                  autocomplete="off"
                  appAutocompletionAdresse="codePostal"
                  [groupeAdresse]="adresse"
                />
              </app-champ>
              <app-champ class="sm:col-span-2" libelle="Ville" i18n-libelle requis [controleSupplementaire]="adresse">
                <input [id]="'ad-ville-' + i" class="input" formControlName="ville" autocomplete="off" />
              </app-champ>
              <app-champ class="sm:col-span-2" libelle="Pays" i18n-libelle requis>
                <app-choix-pays formControlName="pays" [idChamp]="'ad-pays-' + i" />
              </app-champ>
            </div>
          </div>
        }
      </div>
      <button type="button" class="btn btn-secondary" data-adresses="ajouter" (click)="ajouter()">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n>Ajouter une adresse</ng-container>
      </button>
    </div>
  `,
})
export class EditeurAdressesComponent {
  readonly adresses = input.required<FormArray<AdresseForm>>();
  /** Types proposés ; le premier est choisi pour une nouvelle adresse. */
  readonly types = input.required<readonly TypeAdresse[]>();
  /** Pays d'une nouvelle adresse : celui du tiers (code ISO). */
  readonly paysParDefaut = input("FR");

  private readonly vocabulaire = inject(ParametresService).vocabulaire;
  protected libelle(t: TypeAdresse): string {
    return libelleTypeAdresse(t, this.vocabulaire().typeAdresseLivraison);
  }

  protected readonly libelleRetirer = (n: number) => $localize`Retirer l'adresse ${n}:numero:`;

  protected ajouter(): void {
    const type = this.types().find((t) => t === "livraison" || t === "enlevement") ?? this.types()[0];
    this.adresses().push(creerAdresse({ type, pays: this.paysParDefaut() || "FR" }));
    this.adresses().markAsDirty();
  }

  protected retirer(i: number): void {
    this.adresses().removeAt(i);
    this.adresses().markAsDirty();
  }
}
