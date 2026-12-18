import { ChangeDetectionStrategy, Component, input } from "@angular/core";
import { RouterLink } from "@angular/router";

import { IconComponent } from "../icon.component";

/**
 * En-tête d'une fiche (client, fournisseur, article) : retour à la liste, avatar ou image, nom, code,
 * badges (type, archivé, bloqué) et actions projetées (`[actions]`).
 */
@Component({
  selector: "app-entete-fiche",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent],
  template: `
    <a [routerLink]="retour()" class="mb-3 inline-flex items-center gap-1.5 text-sm font-medium text-zinc-500 hover:text-zinc-800">
      <app-icon name="arrow-left" class="size-4" />
      {{ libelleRetour() }}
    </a>
    <div class="mb-6 flex flex-wrap items-start justify-between gap-4">
      <div class="flex min-w-0 items-center gap-4">
        @if (image(); as src) {
          <img class="size-14 shrink-0 rounded-lg object-cover ring-1 ring-zinc-200" [src]="src" [alt]="titre()" data-fiche="image" />
        } @else {
          <span class="flex size-14 shrink-0 items-center justify-center rounded-full text-lg font-semibold" [class]="avatar()">
            {{ initiales() }}
          </span>
        }
        <div class="min-w-0">
          <h1 class="truncate text-2xl font-semibold tracking-tight text-zinc-900" data-fiche="nom">{{ titre() }}</h1>
          <div class="mt-1 flex flex-wrap items-center gap-2 text-sm text-zinc-500">
            <span class="font-mono font-medium text-zinc-700" data-fiche="code">{{ code() }}</span>
            @if (sousTitre()) {
              <span aria-hidden="true">·</span>
              <span>{{ sousTitre() }}</span>
            }
            @if (archive()) {
              <span class="rounded-full bg-zinc-100 px-2 py-0.5 text-xs font-medium text-zinc-600" data-fiche="archive" i18n="Badge d'une fiche archivée">Archivé</span>
            }
            @if (bloque()) {
              <span class="inline-flex items-center gap-1 rounded-full bg-rose-100 px-2 py-0.5 text-xs font-medium text-rose-700" data-fiche="bloque">
                <app-icon name="lock" class="size-3" />
                <ng-container i18n="Badge d'une fiche bloquée">Bloqué</ng-container>
              </span>
            }
          </div>
        </div>
      </div>
      <div class="flex flex-wrap gap-2">
        <ng-content select="[actions]" />
      </div>
    </div>
  `,
})
export class EnteteFicheComponent {
  readonly titre = input.required<string>();
  readonly code = input.required<string>();
  readonly initiales = input.required<string>();
  readonly avatar = input("bg-zinc-900 text-white");
  /** Image à la place des initiales (image principale d'un article). */
  readonly image = input<string | null>(null);
  readonly sousTitre = input<string | null>(null);
  readonly archive = input(false);
  readonly bloque = input(false);
  readonly retour = input.required<string>();
  readonly libelleRetour = input.required<string>();
}
