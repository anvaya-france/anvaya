import { ChangeDetectionStrategy, Component, computed, input } from "@angular/core";

import { DevisStatut, STATUT_LABELS } from "../core/models";

const STYLES: Record<DevisStatut, { badge: string; dot: string }> = {
  brouillon: { badge: "bg-zinc-100 text-zinc-700 ring-zinc-500/20", dot: "bg-zinc-400" },
  envoye: { badge: "bg-sky-50 text-sky-800 ring-sky-600/20", dot: "bg-sky-500" },
  accepte: { badge: "bg-emerald-50 text-emerald-800 ring-emerald-600/20", dot: "bg-emerald-500" },
  refuse: { badge: "bg-rose-50 text-rose-800 ring-rose-600/20", dot: "bg-rose-500" },
};

/** Pastille de statut d'un devis (couleur + libellé, jamais la couleur seule). */
@Component({
  selector: "app-status-badge",
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <span
      class="inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset"
      [class]="style().badge"
    >
      <span class="size-1.5 rounded-full" [class]="style().dot"></span>
      {{ label() }}
    </span>
  `,
})
export class StatusBadgeComponent {
  readonly statut = input.required<DevisStatut>();
  protected readonly style = computed(() => STYLES[this.statut()]);
  protected readonly label = computed(() => STATUT_LABELS[this.statut()]);
}
