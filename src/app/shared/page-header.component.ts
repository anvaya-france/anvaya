import { ChangeDetectionStrategy, Component, input } from "@angular/core";

/** En-tête de page : titre, sous-titre et zone d'actions (boutons projetés). */
@Component({
  selector: "app-page-header",
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { class: "mb-6 flex flex-wrap items-end justify-between gap-4" },
  template: `
    <div class="min-w-0">
      <h1 class="text-2xl font-semibold tracking-tight text-zinc-900">{{ title() }}</h1>
      @if (subtitle()) {
        <p class="mt-1 text-sm text-zinc-500">{{ subtitle() }}</p>
      }
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <ng-content />
    </div>
  `,
})
export class PageHeaderComponent {
  readonly title = input.required<string>();
  readonly subtitle = input<string>();
}
