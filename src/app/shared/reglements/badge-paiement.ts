import { ChangeDetectionStrategy, Component, computed, input } from "@angular/core";

import { infoPaiement, libelleRetard } from "../../core/reglements/reglements.logique";
import { PaiementResume } from "../../core/reglements/reglements.model";

/** Pastille du paiement d'une facture émise : non payée, partielle, payée, en retard (phase 6). */
@Component({
  selector: "app-badge-paiement",
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <span
      class="inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ring-inset"
      [class]="info().badge"
      [attr.data-paiement]="enRetard() ? 'en_retard' : paiement().etat"
      [attr.title]="titre()"
    >
      <span class="size-1.5 rounded-full" [class]="info().point"></span>
      {{ info().libelle }}
    </span>
  `,
})
export class BadgePaiementComponent {
  readonly paiement = input.required<PaiementResume>();
  protected readonly info = computed(() => infoPaiement(this.paiement()));
  protected readonly enRetard = computed(() => this.paiement().joursRetard > 0 && this.paiement().reste > 0);
  protected readonly titre = computed(() => libelleRetard(this.paiement().joursRetard) || null);
}
