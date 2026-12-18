import { ChangeDetectionStrategy, Component, computed, inject, input } from "@angular/core";
import { FormArray, FormControl, FormGroup, ReactiveFormsModule } from "@angular/forms";

import { depuisUnites, versUnites } from "../../core/calcul/calcul";
import { optionsIndentees } from "../../core/catalogue/arbre.logique";
import { RemiseClient } from "../../core/catalogue/catalogue.model";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { IconComponent } from "../icon.component";
import { ChampComponent } from "../ui/champ";
import { ChoixArticleComponent } from "./choix-article";

export type RemiseForm = FormGroup<{
  cible: FormControl<"famille" | "article">;
  familleId: FormControl<number | null>;
  articleId: FormControl<number | null>;
  remise: FormControl<string>;
}>;

export function creerRemise(r: Partial<RemiseClient> = {}): RemiseForm {
  return new FormGroup({
    cible: new FormControl<"famille" | "article">(r.articleId ? "article" : "famille", { nonNullable: true }),
    familleId: new FormControl<number | null>(r.familleId ?? null),
    articleId: new FormControl<number | null>(r.articleId ?? null),
    remise: new FormControl(r.remise ? depuisUnites(r.remise, 2) : "", { nonNullable: true }),
  });
}

/** Remises à envoyer (lignes commencées) et leur position dans le formulaire. */
export function versRemises(valeurs: RemiseForm["value"][]): { remises: RemiseClient[]; index: number[] } {
  const lignes = valeurs
    .map((v, i) => ({ v, i }))
    .filter(({ v }) => (v.cible === "article" ? v.articleId : v.familleId) !== null || (v.remise ?? "").trim());
  return {
    index: lignes.map((l) => l.i),
    remises: lignes.map(({ v }) => ({
      articleId: v.cible === "article" ? (v.articleId ?? null) : null,
      familleId: v.cible === "famille" ? (v.familleId ?? null) : null,
      remise: versUnites(v.remise ?? "", 2) ?? 0,
    })),
  };
}

/** Traduit `remises.<i>.cible` / `remises.<i>.remise` vers la ligne du formulaire. */
export function traduireRemise(chemin: string, index: number[], valeurs: RemiseForm["value"][]): string | null {
  const m = /^remises\.(\d+)(?:\.(.+))?$/.exec(chemin);
  if (!m) return null;
  const ligne = index[Number(m[1])] ?? Number(m[1]);
  const champ = m[2] === "remise" ? "remise" : valeurs[ligne]?.cible === "article" ? "articleId" : "familleId";
  return `remises.${ligne}.${champ}`;
}

/** Remises d'un client sur une famille (sous-familles comprises) ou sur un article. */
@Component({
  selector: "app-editeur-remises",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, IconComponent, ChampComponent, ChoixArticleComponent],
  template: `
    <div class="space-y-3" [formGroup]="$any(remises().parent)">
      <div class="space-y-3" formArrayName="remises">
        @for (r of remises().controls; track r; let i = $index) {
          <div class="card grid items-end gap-4 p-4 sm:grid-cols-12" [formGroupName]="i" [attr.data-remise]="i">
            <app-champ class="sm:col-span-3" libelle="Sur" i18n-libelle="Ce sur quoi porte une remise de prix, famille ou article">
              <select [id]="'rem-cible-' + i" class="input" formControlName="cible">
                <option value="famille" i18n>Une famille</option>
                <option value="article" i18n>Un article</option>
              </select>
            </app-champ>
            @if (r.controls.cible.value === "famille") {
              <app-champ class="sm:col-span-6" libelle="Famille" i18n-libelle>
                <select [id]="'rem-famille-' + i" class="input" formControlName="familleId">
                  <option [ngValue]="null">-</option>
                  @for (f of familles(); track f.id) {
                    <option [ngValue]="f.id">{{ f.libelle }}</option>
                  }
                </select>
              </app-champ>
            } @else {
              <app-champ class="sm:col-span-6" libelle="Article" i18n-libelle>
                <app-choix-article formControlName="articleId" [cle]="'rem-article-' + i" />
              </app-champ>
            }
            <app-champ class="sm:col-span-2" libelle="Remise %" i18n-libelle="remise de prix|Pourcentage de remise">
              <input [id]="'rem-valeur-' + i" class="input text-right" formControlName="remise" inputmode="decimal" />
            </app-champ>
            <div class="flex justify-end sm:col-span-1">
              <button type="button" class="btn-icon" [attr.aria-label]="aria.retirerLaRemise(i + 1)" (click)="retirer(i)">
                <app-icon name="trash" class="size-4" />
              </button>
            </div>
          </div>
        }
      </div>
      <button type="button" class="btn btn-secondary" data-remises="ajouter" (click)="ajouter()">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n="remise de prix|Bouton">Ajouter une remise</ng-container>
      </button>
    </div>
  `,
})
export class EditeurRemisesComponent {
  /** Libellés accessibles avec une valeur : `aria-label` interpolé et balisé n'est pas rendu par Angular (docs/i18n.md). */
  protected readonly aria = {
    retirerLaRemise: (rang: string | number) => $localize`:remise de prix|Bouton qui retire la remise n:Retirer la remise ${rang}:rang:`,
  };
  private readonly catalogue = inject(CatalogueService);
  readonly remises = input.required<FormArray<RemiseForm>>();
  protected readonly familles = computed(() => optionsIndentees(this.catalogue.familles()));

  protected ajouter(): void {
    this.remises().push(creerRemise());
    this.remises().markAsDirty();
  }

  protected retirer(i: number): void {
    this.remises().removeAt(i);
    this.remises().markAsDirty();
  }
}
