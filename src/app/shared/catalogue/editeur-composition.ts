import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, effect, inject, input, signal } from "@angular/core";
import { FormArray, ReactiveFormsModule } from "@angular/forms";

import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { enEuros, montantLigne } from "../../core/catalogue/calcul-catalogue";
import { IconComponent } from "../icon.component";
import { ChoixArticleComponent } from "./choix-article";
import { ComposantForm, creerComposant, lignesDeCalcul } from "./composition";

/**
 * Composition d'un ouvrage : article, quantité pour une unité de l'ouvrage, perte,
 * coût et prix de chaque ligne et totaux, recalculés pendant la saisie.
 */
@Component({
  selector: "app-editeur-composition",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, CurrencyPipe, IconComponent, ChoixArticleComponent],
  template: `
    <div class="card overflow-x-auto" [formGroup]="$any(composants().parent)">
      <table class="data-table" formArrayName="composants">
        <thead>
          <tr>
            <th class="min-w-64">Article</th>
            <th class="w-24 text-right">Qté</th>
            <th class="w-16">Unité</th>
            <th class="w-20 text-right">Perte %</th>
            <th class="w-28 text-right">Coût</th>
            <th class="w-28 text-right">Prix</th>
            <th class="w-10"><span class="sr-only">Actions</span></th>
          </tr>
        </thead>
        <tbody>
          @for (ligne of composants().controls; track ligne; let i = $index) {
            <tr [formGroupName]="i" [attr.data-composant]="i">
              <td>
                <app-choix-article
                  formControlName="articleId"
                  [fournisseurs]="true"
                  [exclure]="exclusions()"
                  [cle]="'comp-' + i"
                  [libelleAccessible]="'Composant ' + (i + 1)"
                />
              </td>
              <td>
                <input [id]="'comp-qte-' + i" class="input text-right" formControlName="quantite" inputmode="decimal" [attr.aria-label]="'Quantité ' + (i + 1)" />
              </td>
              <td class="text-sm text-zinc-500">{{ unites()[i] }}</td>
              <td>
                <input [id]="'comp-perte-' + i" class="input text-right" formControlName="perte" inputmode="decimal" placeholder="0" [attr.aria-label]="'Perte ' + (i + 1)" />
              </td>
              <td class="text-right tabular-nums">{{ calcul()[i] ? (enEuros(calcul()[i]!.cout) | currency: "EUR" : "symbol" : "1.2-4") : "-" }}</td>
              <td class="text-right tabular-nums">{{ calcul()[i] ? (enEuros(calcul()[i]!.prix) | currency: "EUR" : "symbol" : "1.2-4") : "-" }}</td>
              <td>
                <button type="button" class="btn-icon" [attr.aria-label]="'Retirer le composant ' + (i + 1)" (click)="retirer(i)">
                  <app-icon name="trash" class="size-4" />
                </button>
              </td>
            </tr>
          } @empty {
            <tr>
              <td colspan="7" class="py-6 text-center text-sm text-zinc-500">
                Ajoutez les fournitures et la main-d'œuvre nécessaires pour une unité de l'ouvrage.
              </td>
            </tr>
          }
        </tbody>
        <tfoot>
          <tr class="font-medium">
            <td colspan="4">
              <button type="button" class="btn btn-secondary" data-composition="ajouter" (click)="ajouter()">
                <app-icon name="plus" class="size-4" />
                Ajouter un composant
              </button>
            </td>
            <td class="text-right tabular-nums" data-composition="cout">{{ enEuros(totalCout()) | currency: "EUR" : "symbol" : "1.2-4" }}</td>
            <td class="text-right tabular-nums" data-composition="prix">{{ enEuros(totalPrix()) | currency: "EUR" : "symbol" : "1.2-4" }}</td>
            <td></td>
          </tr>
        </tfoot>
      </table>
    </div>
  `,
})
export class EditeurCompositionComponent {
  private readonly catalogue = inject(CatalogueService);

  readonly composants = input.required<FormArray<ComposantForm>>();
  /** Identifiant de l'ouvrage modifié (il ne peut pas se contenir). */
  readonly ouvrageId = input<number | null>(null);

  protected readonly enEuros = enEuros;
  /** Valeurs du tableau, suivies en direct. */
  private readonly valeurs = signal<ComposantForm["value"][]>([]);

  constructor() {
    effect((surNettoyage) => {
      const tableau = this.composants();
      this.valeurs.set(tableau.getRawValue());
      const abonnement = tableau.valueChanges.subscribe(() => this.valeurs.set(tableau.getRawValue()));
      surNettoyage(() => abonnement.unsubscribe());
    });
  }

  protected readonly exclusions = computed(() => {
    const id = this.ouvrageId();
    return id === null ? [] : [id];
  });
  protected readonly unites = computed(() =>
    this.valeurs().map((v) => this.catalogue.articlesEtFournisseurs().find((a) => a.id === v.articleId)?.unite ?? ""),
  );
  protected readonly calcul = computed(() =>
    lignesDeCalcul(this.valeurs(), this.catalogue.articlesEtFournisseurs()).map((l) =>
      l ? { cout: montantLigne(l.cout, l.quantite, l.perte), prix: montantLigne(l.prix, l.quantite, l.perte) } : null,
    ),
  );
  protected readonly totalCout = computed(() => this.calcul().reduce((s, l) => s + (l?.cout ?? 0), 0));
  protected readonly totalPrix = computed(() => this.calcul().reduce((s, l) => s + (l?.prix ?? 0), 0));

  protected ajouter(): void {
    this.composants().push(creerComposant());
    this.composants().markAsDirty();
  }

  protected retirer(i: number): void {
    this.composants().removeAt(i);
    this.composants().markAsDirty();
  }
}
