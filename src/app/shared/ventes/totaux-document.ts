import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, input } from "@angular/core";

import { euros } from "../../core/calcul/calcul";
import { formaterNombre } from "../../core/i18n/nombres";

/** Totaux d'un document, en centimes, tels qu'ils s'affichent sous les lignes. */
export interface TotauxAffiches {
  totalBrutHt: number;
  remise: number;
  totalDeductionsHt: number;
  totalHt: number;
  totalTva: number;
  totalTtc: number;
  retenueGarantie: number;
  netAPayer: number;
  /** Une ligne par taux : « TVA 20 % » sur la base nette. */
  taux: { cle: string; libelle: string; netHt: number; tva: number }[];
  /** Coût de revient (marge affichée) ; vide : marge masquée. */
  cout?: number | null;
  /** « dont éco-contribution » HT et TTC (jamais remisée). */
  ecoContributionHt?: number;
  ecoContributionTtc?: number;
}

/**
 * Pied de document : total HT (avant et après remise), acomptes déduits, TVA par taux,
 * total TTC, retenue de garantie et net à payer, marge éventuelle.
 */
@Component({
  selector: "app-totaux-document",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [CurrencyPipe],
  host: { class: "block w-full max-w-sm" },
  template: `
    @let t = totaux();
    <dl class="space-y-1.5 text-sm" data-grille="totaux">
      @if (t.remise) {
        <div class="flex justify-between text-zinc-600">
          <dt i18n="remise de prix|">Total HT avant remise</dt>
          <dd class="tabular-nums">{{ euros(t.totalBrutHt) | currency }}</dd>
        </div>
        <div class="flex justify-between text-zinc-600">
          <dt>
            @if (t.ecoContributionHt) {
              <ng-container i18n="remise de prix|">Remise (hors éco-contribution)</ng-container>
            } @else {
              <ng-container i18n="remise de prix|">Remise</ng-container>
            }
          </dt>
          <dd class="tabular-nums" data-total="remise">−{{ euros(t.remise) | currency }}</dd>
        </div>
      }
      @if (t.totalDeductionsHt) {
        <div class="flex justify-between text-zinc-600">
          <dt i18n>Acomptes déduits (HT)</dt>
          <dd class="tabular-nums" data-total="deductions">{{ euros(t.totalDeductionsHt) | currency }}</dd>
        </div>
      }
      <div class="flex justify-between font-medium text-zinc-900">
        <dt i18n>Total HT</dt>
        <dd class="tabular-nums" data-total="ht">{{ euros(t.totalHt) | currency }}</dd>
      </div>
      @if (t.ecoContributionHt) {
        <div class="flex justify-between gap-4 text-xs text-zinc-500" data-total="eco">
          <dt i18n>dont éco-contribution</dt>
          <dd class="tabular-nums" i18n="Éco-contribution, montant hors taxes et toutes taxes comprises">
            {{ euros(t.ecoContributionHt) | currency // i18n(ph="montantHt") }} HT ({{ euros(t.ecoContributionTtc ?? t.ecoContributionHt) | currency // i18n(ph="montantTtc") }} TTC)
          </dd>
        </div>
      }
      @for (taux of t.taux; track taux.cle) {
        <div class="flex justify-between gap-4 text-zinc-600" data-total="tva">
          <dt i18n="TVA d'un taux sur sa base, « TVA 20 % sur 100,00 € »">{{ taux.libelle // i18n(ph="taux") }} sur {{ euros(taux.netHt) | currency // i18n(ph="base") }}</dt>
          <dd class="tabular-nums">{{ euros(taux.tva) | currency }}</dd>
        </div>
      }
      <div class="flex justify-between border-t border-zinc-200 pt-2 text-base font-semibold text-zinc-900">
        <dt i18n>Total TTC</dt>
        <dd class="tabular-nums" data-total="ttc">{{ euros(t.totalTtc) | currency }}</dd>
      </div>
      @if (t.retenueGarantie) {
        <div class="flex justify-between text-zinc-600">
          <dt i18n>Retenue de garantie</dt>
          <dd class="tabular-nums" data-total="retenue">−{{ euros(t.retenueGarantie) | currency }}</dd>
        </div>
        <div class="flex justify-between font-semibold text-zinc-900">
          <dt i18n>Net à payer</dt>
          <dd class="tabular-nums" data-total="net">{{ euros(t.netAPayer) | currency }}</dd>
        </div>
      }
      @if (marge(); as m) {
        <div class="mt-3 flex justify-between border-t border-dashed border-zinc-200 pt-2 text-xs text-zinc-500" data-total="marge">
          <dt i18n>Coût {{ euros(m.cout) | currency // i18n(ph="cout") }} · marge</dt>
          <dd class="tabular-nums">{{ euros(m.marge) | currency }}@if (m.taux !== null) { ({{ m.taux }}) }</dd>
        </div>
      }
    </dl>
  `,
})
export class TotauxDocumentComponent {
  readonly totaux = input.required<TotauxAffiches>();
  protected readonly euros = euros;

  protected readonly marge = computed(() => {
    const t = this.totaux();
    if (t.cout === null || t.cout === undefined) return null;
    const marge = t.totalHt - t.cout;
    const taux = t.totalHt ? $localize`:Pourcentage:${formaterNombre((marge / t.totalHt) * 100, { maximumFractionDigits: 1 })}:valeur: %` : null;
    return { cout: t.cout, marge, taux };
  });
}
