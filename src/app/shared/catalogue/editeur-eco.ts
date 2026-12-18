import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, input } from "@angular/core";
import { FormArray, ReactiveFormsModule } from "@angular/forms";

import { EcoContribution, Filiere, LIBELLES_FILIERE } from "../../core/catalogue/catalogue.model";
import { enEuros } from "../../core/catalogue/calcul-catalogue";
import { EcoForm, creerEco } from "../../core/catalogue/donnees-article";
import { ChampExpressionComponent } from "../expressions/champ-expression";
import { IconComponent } from "../icon.component";
import { ChampComponent } from "../ui/champ";

/**
 * Éco-contribution d'un article, une ligne par filière : une ligne du barème (Bibliothèque ›
 * Référentiel › Barème éco-contribution), un montant HT par unité, ou une formule (ex. article.poids * 0.12).
 * Hors prix et hors marge ; elle s'ajoutera sur une ligne à part des devis (étape C4b).
 */
@Component({
  selector: "app-editeur-eco",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, CurrencyPipe, IconComponent, ChampComponent, ChampExpressionComponent],
  template: `
    <div class="space-y-3" [formGroup]="$any(lignes().parent)">
      <div formArrayName="ecoContributions" class="space-y-3">
        @for (e of lignes().controls; track e; let i = $index) {
          <div class="grid items-start gap-3 rounded-lg border border-zinc-200 p-4 sm:grid-cols-12" [formGroupName]="i" [attr.data-eco]="i">
            <app-champ class="sm:col-span-4" libelle="Filière" i18n-libelle="Filière d'éco-contribution">
              <select [id]="'eco-filiere-' + i" class="input" formControlName="filiere">
                <option [ngValue]="null">-</option>
                @for (f of filieres; track f[0]) {
                  <option [ngValue]="f[0]">{{ f[1] }}</option>
                }
              </select>
            </app-champ>
            <app-champ class="sm:col-span-3" libelle="Source" i18n-libelle="Origine du montant d'éco-contribution">
              <select [id]="'eco-source-' + i" class="input" formControlName="source">
                <option value="bareme" i18n>Ligne du barème</option>
                <option value="montant" i18n>Montant</option>
                <option value="formule" i18n>Formule</option>
              </select>
            </app-champ>
            @switch (e.controls.source.value) {
              @case ("bareme") {
                <app-champ class="sm:col-span-4" libelle="Ligne du barème" i18n-libelle>
                  <select [id]="'eco-bareme-' + i" class="input" formControlName="ecoContributionId">
                    <option [ngValue]="null">-</option>
                    @for (l of lignesDe(e.controls.filiere.value, e.controls.ecoContributionId.value); track l.id) {
                      <option [ngValue]="l.id">
                        @if (l.actif) {<ng-container>{{ l.code // i18n(ph="code") }} · {{ l.libelle // i18n(ph="libelle") }} ({{ enEuros(l.montant) | currency: "EUR" : "symbol" : "1.2-4" // i18n(ph="montant") }})</ng-container>} @else {<ng-container i18n="Ligne désactivée du barème d'éco-contribution, code, libellé et montant">{{ l.code // i18n(ph="code2") }} · {{ l.libelle // i18n(ph="libelle2") }} ({{ enEuros(l.montant) | currency: "EUR" : "symbol" : "1.2-4" // i18n(ph="montant2") }}) - désactivée</ng-container>}
                      </option>
                    }
                  </select>
                </app-champ>
              }
              @case ("montant") {
                <app-champ class="sm:col-span-4" libelle="Montant HT par unité (€)" i18n-libelle>
                  <input [id]="'eco-montant-' + i" class="input text-right" formControlName="montant" inputmode="decimal" />
                </app-champ>
              }
              @case ("formule") {
                <app-champ class="sm:col-span-4" libelle="Formule (€ par unité)" i18n-libelle aide="Ex. article.poids * 0.12 ; calculée à l'enregistrement." i18n-aide>
                  <app-champ-expression formControlName="expressionMontant" usage="nombre" [lignes]="1" [cle]="'eco-formule-' + i" placeholder="article.poids * 0.12" i18n-placeholder="Exemple de formule, « poids » est le code d'une propriété d'article" />
                </app-champ>
              }
            }
            <div class="flex justify-end pt-7">
              <button type="button" class="btn-icon" [attr.aria-label]="aria.retirerLEcoContribution(i + 1)" (click)="retirer(i)">
                <app-icon name="trash" class="size-4" />
              </button>
            </div>
          </div>
        }
      </div>
      <button type="button" class="btn btn-secondary" data-eco="ajouter" (click)="ajouter()">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n>Ajouter une éco-contribution</ng-container>
      </button>
    </div>
  `,
})
export class EditeurEcoComponent {
  /** Libellés accessibles avec une valeur : `aria-label` interpolé et balisé n'est pas rendu par Angular (docs/i18n.md). */
  protected readonly aria = {
    retirerLEcoContribution: (rang: string | number) => $localize`Retirer l'éco-contribution ${rang}:rang:`,
  };
  readonly lignes = input.required<FormArray<EcoForm>>();
  readonly bareme = input.required<readonly EcoContribution[]>();
  protected readonly filieres = Object.entries(LIBELLES_FILIERE) as [Filiere, string][];
  protected readonly enEuros = enEuros;

  /** Lignes du barème de la filière : actives, plus celle déjà choisie. */
  protected lignesDe(filiere: Filiere | null, actuelle: number | null): EcoContribution[] {
    return this.bareme().filter((l) => l.filiere === filiere && (l.actif || l.id === actuelle));
  }

  protected ajouter(): void {
    this.lignes().push(creerEco());
    this.lignes().markAsDirty();
  }

  protected retirer(i: number): void {
    this.lignes().removeAt(i);
    this.lignes().markAsDirty();
  }
}
