import { ChangeDetectionStrategy, Component, computed, input, signal } from "@angular/core";
import { FormArray, ReactiveFormsModule } from "@angular/forms";

import { Propriete } from "../../core/catalogue/catalogue.model";
import { Attendue, ProprieteForm, creerPropriete } from "../../core/catalogue/donnees-article";
import { IconComponent } from "../icon.component";
import { ChampComponent } from "../ui/champ";
import { versDecimaleLocale } from "../../core/i18n/nombres";

/**
 * Propriétés d'un article (étape C4a) : celles qu'attend sa famille (ou une famille parente)
 * d'abord, marquées * quand elles sont obligatoires ; « Ajouter une propriété » pour les autres.
 * La saisie dépend du type : texte, nombre (avec son unité), date, oui/non, liste.
 */
@Component({
  selector: "app-editeur-proprietes",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, IconComponent, ChampComponent],
  template: `
    <div class="space-y-4" [formGroup]="$any(lignes().parent)">
      <div formArrayName="proprietes" class="space-y-4">
        @for (g of groupes(); track g.nom) {
          <div class="space-y-3" [attr.data-groupe-proprietes]="g.nom">
            @if (g.nom) {
              <p class="text-xs font-semibold tracking-wide text-zinc-500 uppercase">{{ g.nom }}</p>
            }
            <div class="grid gap-4 sm:grid-cols-2">
              @for (i of g.indices; track i) {
                @let def = definition(i);
                @if (def) {
                  <div class="flex items-start gap-2" [formGroupName]="i" [attr.data-propriete]="def.code">
                    <!-- Un champ par type : le contrôle doit être un enfant direct de app-champ. -->
                    @switch (def.typeDonnee) {
                      @case ("liste") {
                        <app-champ class="flex-1" [libelle]="def.nom" [requis]="obligatoire(def.id)" [aide]="aide(def)">
                          <select [id]="'prop-' + def.code" class="input" formControlName="valeur">
                            <option value="">-</option>
                            @for (v of def.valeurs; track v.id) {
                              <option [value]="'' + v.id">{{ v.libelle }}</option>
                            }
                          </select>
                        </app-champ>
                      }
                      @case ("booleen") {
                        <app-champ class="flex-1" [libelle]="def.nom" [requis]="obligatoire(def.id)" [aide]="aide(def)">
                          <select [id]="'prop-' + def.code" class="input" formControlName="valeur">
                            <option value="">-</option>
                            <option value="true" i18n>Oui</option>
                            <option value="false" i18n>Non</option>
                          </select>
                        </app-champ>
                      }
                      @case ("date") {
                        <app-champ class="flex-1" [libelle]="def.nom" [requis]="obligatoire(def.id)" [aide]="aide(def)">
                          <input [id]="'prop-' + def.code" type="date" class="input" formControlName="valeur" />
                        </app-champ>
                      }
                      @case ("nombre") {
                        <app-champ class="flex-1" [libelle]="libelleNombre(def)" [requis]="obligatoire(def.id)" [aide]="aide(def)">
                          <input [id]="'prop-' + def.code" class="input text-right" formControlName="valeur" inputmode="decimal" />
                        </app-champ>
                      }
                      @default {
                        <app-champ class="flex-1" [libelle]="def.nom" [requis]="obligatoire(def.id)" [aide]="aide(def)">
                          <input [id]="'prop-' + def.code" class="input" formControlName="valeur" />
                        </app-champ>
                      }
                    }
                    @if (lignes().at(i).controls.ajoutee.value) {
                      <button type="button" class="btn-icon mt-7" [attr.aria-label]="aria.retirerLaPropriete(def.nom)" (click)="retirer(i)">
                        <app-icon name="trash" class="size-4" />
                      </button>
                    }
                  </div>
                }
              }
            </div>
          </div>
        }
      </div>
      @if (disponibles().length) {
        <div class="flex flex-wrap items-center gap-2">
          <select class="input max-w-xs" aria-label="Propriété à ajouter" i18n-aria-label data-proprietes="choix" [value]="choix() ?? ''" (change)="choix.set(+$any($event.target).value || null)">
            <option value="" i18n>Ajouter une propriété…</option>
            @for (p of disponibles(); track p.id) {
              <option [value]="p.id">{{ p.nom }}</option>
            }
          </select>
          <button type="button" class="btn btn-secondary" data-proprietes="ajouter" [disabled]="choix() === null" (click)="ajouter()">
            <app-icon name="plus" class="size-4" />
            <ng-container i18n="Bouton qui ajoute la propriété choisie">Ajouter</ng-container>
          </button>
        </div>
      } @else if (!lignes().length) {
        <p class="text-sm text-zinc-500" i18n>Aucune propriété définie (Bibliothèque › Référentiel › Propriétés des articles).</p>
      }
    </div>
  `,
})
export class EditeurProprietesComponent {
  /** Libellés accessibles avec une valeur : `aria-label` interpolé et balisé n'est pas rendu par Angular (docs/i18n.md). */
  protected readonly aria = {
    retirerLaPropriete: (propriete: string | number) => $localize`Retirer la propriété ${propriete}:propriete:`,
  };
  readonly lignes = input.required<FormArray<ProprieteForm>>();
  readonly definitions = input.required<readonly Propriete[]>();
  readonly attendues = input<readonly Attendue[]>([]);
  /** Change à chaque ajout ou retrait (le tableau de formulaires reste le même objet). */
  readonly version = input(0);

  protected readonly choix = signal<number | null>(null);
  private readonly revision = signal(0);

  private readonly ids = computed(() => {
    this.version();
    this.revision();
    return this.lignes().controls.map((c) => c.controls.proprieteId.value);
  });

  /** Lignes regroupées par groupe de propriété (sans groupe d'abord), indices du tableau gardés. */
  protected readonly groupes = computed(() => {
    const defs = this.definitions();
    const groupes = new Map<string, number[]>();
    this.ids().forEach((id, i) => {
      const nom = defs.find((d) => d.id === id)?.groupe ?? "";
      groupes.set(nom, [...(groupes.get(nom) ?? []), i]);
    });
    return [...groupes.entries()].sort(([a], [b]) => (a === "" ? -1 : b === "" ? 1 : a.localeCompare(b))).map(([nom, indices]) => ({ nom, indices }));
  });

  protected readonly disponibles = computed(() => {
    const deja = new Set(this.ids());
    return this.definitions().filter((d) => d.id !== null && !deja.has(d.id));
  });

  protected definition(i: number): Propriete | undefined {
    const id = this.lignes().at(i)?.controls.proprieteId.value;
    return this.definitions().find((d) => d.id === id);
  }

  protected obligatoire(id: number | null): boolean {
    return this.attendues().some((a) => a.proprieteId === id && a.obligatoire);
  }

  /** « Poids (kg) » : l'unité dans le libellé. */
  protected libelleNombre(def: Propriete): string {
    return def.unite ? `${def.nom} (${def.unite})` : def.nom;
  }

  protected aide(def: Propriete): string {
    const a = this.attendues().find((x) => x.proprieteId === def.id);
    const parts: string[] = [];
    if (a) parts.push($localize`:accord avec « propriété »|Aide d'une propriété d'article, famille qui l'attend:Attendue par ${a.famille}:famille:`);
    if (def.typeDonnee === "nombre" && (def.valeurMin !== null || def.valeurMax !== null)) {
      const n = (v: number) => versDecimaleLocale(String(v));
      parts.push(
        def.valeurMin !== null && def.valeurMax !== null
          ? $localize`:Plage permise d'une propriété numérique:de ${n(def.valeurMin)}:minimum: à ${n(def.valeurMax)}:maximum:`
          : def.valeurMin !== null
            ? $localize`:Valeur minimale d'une propriété numérique:au moins ${n(def.valeurMin)}:minimum:`
            : $localize`:Valeur maximale d'une propriété numérique:au plus ${n(def.valeurMax!)}:maximum:`,
      );
    }
    return parts.join(" · ");
  }

  protected ajouter(): void {
    const id = this.choix();
    if (id === null) return;
    this.lignes().push(creerPropriete(id, "", true));
    this.lignes().markAsDirty();
    this.choix.set(null);
    this.revision.update((n) => n + 1);
  }

  protected retirer(i: number): void {
    this.lignes().removeAt(i);
    this.lignes().markAsDirty();
    this.revision.update((n) => n + 1);
  }
}
