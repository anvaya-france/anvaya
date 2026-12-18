import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, effect, input, signal } from "@angular/core";
import { FormArray, ReactiveFormsModule } from "@angular/forms";

import { DECIMALES, RemiseGlobale, calculer, depuisUnites, euros, montantSituation, pourcentageDe, versUnites } from "../../core/calcul/calcul";
import { SuiviFacture } from "../../core/ventes/ventes.model";
import { libelleTotalTva } from "../grille-lignes/grille-lignes.component";
import { GroupeLigne, OptionTva, memeTva, synchroniserSousLignes, totauxEco, versLignesCalcul } from "../grille-lignes/lignes";
import { TotauxAffiches, TotauxDocumentComponent } from "./totaux-document";

/** Montants d'une ligne de situation, recalculés en direct (mêmes règles que Rust). */
export function montantsSituation(s: SuiviFacture, avancementTexte: string) {
  const avancement = versUnites(avancementTexte || "0", DECIMALES.pourcentage) ?? 0;
  return {
    avancement,
    cumul: pourcentageDe(s.reference, avancement),
    periode: montantSituation(s.reference, avancement, s.montantDeja),
    baisse: avancement < (s.avancementPrecedent ?? 0),
  };
}

/**
 * Facture de situation : pour chaque ligne du marché, l'avancement cumulé (%) ; le montant de
 * la période = cumul − déjà facturé. « Appliquer à toutes les lignes » remplit un même %.
 * Un solde à l'avancement s'affiche à 100 % en lecture seule. L'éco-contribution d'une ligne
 * (en retrait) prend l'avancement de sa ligne.
 */
@Component({
  selector: "app-tableau-situation",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, CurrencyPipe, TotauxDocumentComponent],
  template: `
    <div class="card overflow-hidden" data-situation>
      @if (!lectureSeule()) {
        <div class="flex flex-wrap items-end gap-3 border-b border-zinc-200 bg-zinc-50 p-3">
          <label class="text-sm text-zinc-700">
            <ng-container i18n>Appliquer un avancement cumulé à toutes les lignes</ng-container>
            <span class="mt-1 flex gap-2">
              <input class="input w-28 text-right" inputmode="decimal" placeholder="%" data-situation="global" #global />
              <button type="button" class="btn btn-secondary" (click)="appliquer(global.value)" i18n="Bouton qui applique l'avancement à toutes les lignes">Appliquer</button>
            </span>
          </label>
        </div>
      }
      <div class="relative overflow-x-auto">
        <table class="w-full min-w-[56rem] text-sm">
          <thead>
            <tr class="border-b border-zinc-200 bg-zinc-50 text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
              <th class="px-3 py-2.5" i18n="Colonne">Désignation</th>
              <th class="w-28 px-3 py-2.5 text-right" i18n="Colonne, montant du marché hors taxes">Marché HT</th>
              <th class="w-24 px-3 py-2.5 text-right" i18n="Colonne, avancement de la situation précédente">Précédent</th>
              <th class="w-28 px-3 py-2.5 text-right" i18n="Colonne, avancement cumulé en pourcentage">Cumul %</th>
              <th class="w-28 px-3 py-2.5 text-right" i18n="Colonne, montant cumulé hors taxes">Cumul HT</th>
              <th class="w-28 px-3 py-2.5 text-right" i18n="Colonne">Déjà facturé</th>
              <th class="w-32 px-3 py-2.5 text-right" i18n="Colonne, montant de la facture de situation en cours">Cette situation</th>
              <th class="w-20 px-3 py-2.5 text-right" i18n="Colonne, taux de TVA">TVA</th>
            </tr>
          </thead>
          <tbody>
            @for (ligne of lignes().controls; track ligne; let i = $index) {
              @if (suivi(ligne); as s) {
                @let m = montants(s, ligne.controls.avancement.value);
                @let sous = ligne.controls.meta.value.rattachement;
                <tr
                  class="border-b border-zinc-100 align-top"
                  [class.bg-zinc-50/60]="!!sous"
                  [formGroup]="ligne"
                  [attr.data-situation-ligne]="i"
                  [attr.data-rattachement]="sous"
                >
                  <td class="px-3 py-2" [class]="sous ? 'pl-8 text-zinc-600' : 'text-zinc-900'">
                    @if (sous) {
                      <span class="text-zinc-400" aria-hidden="true">↳ </span>
                    }
                    {{ ligne.controls.designation.value }}
                  </td>
                  <td class="px-3 py-2 text-right tabular-nums">{{ euros(s.reference) | currency }}</td>
                  <td class="px-3 py-2 text-right text-zinc-500 tabular-nums">{{ pct(s.avancementPrecedent ?? 0) }}</td>
                  <td class="px-1 py-1">
                    @if (lectureSeule() || sous === "eco_contribution") {
                      <span class="block px-2 py-1.5 text-right tabular-nums" [attr.data-ligne]="i" data-col="avancement">{{ pct(m.avancement) }}</span>
                    } @else {
                      <input
                        class="cellule text-right tabular-nums"
                        inputmode="decimal"
                        formControlName="avancement"
                        aria-label="Avancement cumulé en pourcentage"
                        i18n-aria-label
                        [attr.aria-invalid]="ligne.controls.avancement.invalid || m.baisse || null"
                        [attr.data-ligne]="i"
                        data-col="avancement"
                      />
                    }
                  </td>
                  <td class="px-3 py-2 text-right tabular-nums">{{ euros(m.cumul) | currency }}</td>
                  <td class="px-3 py-2 text-right text-zinc-500 tabular-nums">{{ euros(s.montantDeja) | currency }}</td>
                  <td class="px-3 py-2 text-right font-medium text-zinc-900 tabular-nums" data-total>{{ euros(m.periode) | currency }}</td>
                  <td class="px-3 py-2 text-right text-zinc-500 tabular-nums">{{ pct(ligne.controls.tva.value.taux) }}</td>
                </tr>
              } @else if (ligne.controls.type.value === "deduction") {
                <tr class="border-b border-zinc-100">
                  <td colspan="6" class="px-3 py-2 text-zinc-700 italic">{{ ligne.controls.designation.value }}</td>
                  <td class="px-3 py-2 text-right font-medium tabular-nums" data-total>{{ euros(ligne.controls.meta.value.montant ?? 0) | currency }}</td>
                  <td></td>
                </tr>
              } @else if (ligne.controls.type.value === "titre") {
                <tr class="border-b border-zinc-100"><td colspan="8" class="px-3 pt-3 pb-1 font-semibold text-zinc-900">{{ ligne.controls.designation.value }}</td></tr>
              }
            }
          </tbody>
        </table>
      </div>
      <div class="flex justify-end border-t border-zinc-200 p-4">
        <app-totaux-document [totaux]="totaux()" />
      </div>
    </div>
  `,
})
export class TableauSituationComponent {
  readonly lignes = input.required<FormArray<GroupeLigne>>();
  /** Suivi des lignes (fiche.facturation), par identifiant de ligne. */
  readonly suivis = input.required<readonly SuiviFacture[]>();
  readonly optionsTva = input<OptionTva[]>([]);
  readonly retenueGarantie = input(0);
  /** Remise globale du contrat en pourcentage (reprise sur chaque situation). */
  readonly remiseGlobale = input<RemiseGlobale>({ type: "aucune" });
  readonly lectureSeule = input(false);

  private readonly version = signal(0);
  protected readonly euros = euros;
  protected readonly montants = montantsSituation;
  protected readonly pct = (centiemes: number) => $localize`:Pourcentage:${depuisUnites(centiemes, DECIMALES.pourcentage)}:valeur: %`;

  constructor() {
    effect((nettoyage) => {
      const abonnement = this.lignes().valueChanges.subscribe(() => {
        this.synchroniser();
        this.version.update((v) => v + 1);
      });
      this.synchroniser();
      nettoyage(() => abonnement.unsubscribe());
    });
  }

  /** L'éco-contribution prend l'avancement de sa ligne (rien d'autre ne change ici). */
  private synchroniser(): void {
    for (const [i, changement] of synchroniserSousLignes(this.lignes().getRawValue())) {
      if (changement.avancement !== undefined) this.lignes().at(i).patchValue({ avancement: changement.avancement }, { emitEvent: false });
    }
  }

  protected suivi(ligne: GroupeLigne): SuiviFacture | null {
    const id = ligne.controls.meta.value.id;
    return id === null ? null : (this.suivis().find((s) => s.ligneId === id) ?? null);
  }

  protected appliquer(texte: string): void {
    if (versUnites(texte, DECIMALES.pourcentage) === null) return;
    for (const l of this.lignes().controls) {
      if (this.suivi(l) && l.controls.meta.value.rattachement !== "eco_contribution") l.controls.avancement.setValue(texte.trim());
    }
  }

  protected readonly totaux = computed<TotauxAffiches>(() => {
    this.version();
    const valeurs = this.lignes().getRawValue().map((v) => {
      const s = v.meta.id === null ? null : this.suivis().find((x) => x.ligneId === v.meta.id);
      return s ? { ...v, meta: { ...v.meta, montant: montantsSituation(s, v.avancement).periode } } : v;
    });
    const remise = this.remiseGlobale();
    const r = calculer(versLignesCalcul(valeurs), {
      retenueGarantie: this.retenueGarantie(),
      remiseGlobale: remise.type === "pourcentage" ? remise : { type: "aucune" },
    });
    return {
      totalBrutHt: r.totalBrutHt,
      remise: r.remiseGlobale,
      totalDeductionsHt: r.totalDeductionsHt,
      totalHt: r.totalHt,
      totalTva: r.totalTva,
      totalTtc: r.totalTtc,
      retenueGarantie: r.retenueGarantie,
      netAPayer: r.netAPayer,
      taux: r.taux.map((t) => ({
        cle: `${t.cleTva}/${t.tauxTva}`,
        libelle: libelleTotalTva(t.tauxTva, this.optionsTva().find((o) => memeTva(o, { id: t.cleTva, taux: t.tauxTva }))?.libelle),
        netHt: t.netHt,
        tva: t.tva,
      })),
      ...totauxEco(valeurs, r.totauxLignes),
    };
  });
}
