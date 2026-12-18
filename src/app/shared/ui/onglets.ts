import { ChangeDetectionStrategy, Component, ElementRef, effect, inject, input, model, untracked } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute, Router } from "@angular/router";

export interface Onglet {
  id: string;
  libelle: string;
  /** Nombre affiché en pastille (ex. contacts). */
  nombre?: number | null;
}

/** Onglet suivant au clavier : flèches (avec bouclage), Début et Fin. */
export function ongletVoisin(ids: readonly string[], actuel: string, touche: string): string | null {
  const i = ids.indexOf(actuel);
  if (i < 0 || !ids.length) return null;
  switch (touche) {
    case "ArrowRight":
      return ids[(i + 1) % ids.length];
    case "ArrowLeft":
      return ids[(i - 1 + ids.length) % ids.length];
    case "Home":
      return ids[0];
    case "End":
      return ids[ids.length - 1];
    default:
      return null;
  }
}

/**
 * Barre d'onglets (rôle `tablist`). Le parent affiche le panneau de l'onglet actif avec
 * `role="tabpanel"`, `id="panneau-<id>"` et `aria-labelledby="onglet-<id>"`.
 * L'onglet ouvert est gardé dans l'adresse (`?onglet=contacts`) pour y revenir.
 *
 *   <app-onglets [onglets]="onglets()" [(actif)]="onglet" />
 */
@Component({
  selector: "app-onglets",
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { class: "block" },
  template: `
    <div role="tablist" class="flex gap-1 overflow-x-auto overflow-y-hidden border-b border-zinc-200" [attr.aria-label]="libelle()">
      @for (o of onglets(); track o.id) {
        <button
          type="button"
          role="tab"
          [id]="'onglet-' + o.id"
          [attr.aria-controls]="'panneau-' + o.id"
          [attr.aria-selected]="actif() === o.id"
          [attr.data-onglet-fiche]="o.id"
          [tabIndex]="actif() === o.id ? 0 : -1"
          class="-mb-px flex items-center gap-2 border-b-2 px-3 py-3 text-sm font-medium whitespace-nowrap transition-colors"
          [class]="
            actif() === o.id
              ? 'border-brand-500 text-zinc-900'
              : 'border-transparent text-zinc-500 hover:border-zinc-300 hover:text-zinc-700'
          "
          (click)="choisir(o.id)"
          (keydown)="clavier($event)"
        >
          {{ o.libelle }}
          @if (o.nombre !== undefined && o.nombre !== null) {
            <span
              class="rounded-full px-2 py-0.5 text-xs tabular-nums"
              [class]="actif() === o.id ? 'bg-brand-100 text-brand-700' : 'bg-zinc-100 text-zinc-600'"
            >
              {{ o.nombre }}
            </span>
          }
        </button>
      }
    </div>
  `,
})
export class OngletsComponent {
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly hote = inject<ElementRef<HTMLElement>>(ElementRef);

  readonly onglets = input.required<readonly Onglet[]>();
  readonly actif = model.required<string>();
  readonly libelle = input($localize`Sections de la fiche`);
  /** Paramètre d'adresse qui garde l'onglet ouvert (`null` : aucun). */
  readonly parametre = input<string | null>("onglet");

  private readonly parametresUrl = toSignal(this.route.queryParamMap);

  constructor() {
    // Onglet demandé dans l'adresse (ex. depuis la liste des contacts).
    effect(() => {
      const cle = this.parametre();
      const demande = cle ? this.parametresUrl()?.get(cle) : null;
      if (demande && this.onglets().some((o) => o.id === demande)) untracked(() => this.actif.set(demande));
    });
  }

  protected choisir(id: string): void {
    this.actif.set(id);
    const cle = this.parametre();
    if (cle) {
      void this.router.navigate([], {
        relativeTo: this.route,
        queryParams: { [cle]: id },
        queryParamsHandling: "merge",
        replaceUrl: true,
      });
    }
  }

  protected clavier(e: KeyboardEvent): void {
    const id = ongletVoisin(this.onglets().map((o) => o.id), this.actif(), e.key);
    if (!id) return;
    e.preventDefault();
    this.choisir(id);
    this.hote.nativeElement.querySelector<HTMLElement>(`#onglet-${id}`)?.focus();
  }
}
