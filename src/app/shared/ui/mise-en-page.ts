import { ChangeDetectionStrategy, Component, input } from "@angular/core";

/**
 * Section d'un formulaire ou d'une page de paramètres : titre et description
 * à gauche, contenu (en général une `.card`) à droite.
 */
@Component({
  selector: "app-section-formulaire",
  changeDetection: ChangeDetectionStrategy.OnPush,
  // Requête de conteneur : côte à côte seulement s'il y a la place (48rem), quel que soit l'écran.
  host: { class: "@container block" },
  template: `
    <div class="grid gap-6 @3xl:grid-cols-3">
      <div>
        <h2 class="text-base font-semibold text-zinc-900">{{ titre() }}</h2>
        @if (description()) {
          <p class="mt-1 text-sm text-zinc-500">{{ description() }}</p>
        }
        <ng-content select="[description]" />
      </div>
      <div class="min-w-0 @3xl:col-span-2">
        <ng-content />
      </div>
    </div>
  `,
})
export class SectionFormulaireComponent {
  readonly titre = input.required<string>();
  readonly description = input<string>();
}

/** Barre d'actions collée en bas de la zone de contenu (Annuler / Enregistrer). */
@Component({
  selector: "app-barre-actions",
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: {
    class:
      "sticky bottom-0 z-10 -mx-4 flex flex-wrap items-center justify-end gap-3 border-t border-zinc-200 bg-zinc-50/95 px-4 py-4 backdrop-blur sm:-mx-6 sm:px-6 lg:-mx-8 lg:px-8",
  },
  template: `<ng-content />`,
})
export class BarreActionsComponent {}
