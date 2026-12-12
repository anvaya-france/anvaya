import { ChangeDetectionStrategy, Component, computed, input } from "@angular/core";

import { EtatAffiche, INFO_ETAT, TypeDocument, libelleEtat } from "../../core/ventes/ventes.model";

/** Pastille d'état d'un document de vente (couleur + libellé, jamais la couleur seule). */
@Component({
  selector: "app-badge-etat",
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <span
      class="inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ring-inset"
      [class]="info().badge"
      [attr.data-etat]="etat()"
    >
      <span class="size-1.5 rounded-full" [class]="info().point"></span>
      {{ libelle() }}
    </span>
  `,
})
export class BadgeEtatComponent {
  readonly etat = input.required<EtatAffiche>();
  /** Accord du libellé (« Émise » pour une facture). */
  readonly type = input<TypeDocument | null>(null);
  protected readonly info = computed(() => INFO_ETAT[this.etat()]);
  protected readonly libelle = computed(() => libelleEtat(this.etat(), this.type() ?? undefined));
}
