import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, effect, inject, input, signal } from "@angular/core";
import { RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { Ecriture, etatEcriture } from "../../core/compta/compta.model";
import { ComptaService } from "../../core/compta/compta.service";
import { DateAppPipe } from "../../core/i18n/dates";
import { IconComponent } from "../icon.component";

/**
 * Carte « Écriture comptable » d'une fiche (facture, avoir, règlement, remise de chèques, 10A ;
 * facture et avoir fournisseurs, paiement fournisseur, virement SEPA, 10B) : les écritures de
 * cette pièce (et son à-nouveau), comptes, débits et crédits. Rien ne s'affiche s'il n'y en a pas.
 */
@Component({
  selector: "app-ecritures-source",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, CurrencyPipe, DateAppPipe, IconComponent],
  template: `
    @if (ecritures().length) {
      <section class="card mt-6 p-5" data-ecritures-source>
        <div class="flex items-center gap-2">
          <app-icon name="book-open" class="size-4 text-zinc-500" />
          <h3 class="font-medium text-zinc-900" i18n="écriture comptable|Titre de la carte des écritures d'une pièce">{ecritures().length, plural, one {Écriture comptable} other {Écritures comptables}}</h3>
          <a routerLink="/ecritures" class="ml-auto text-sm text-brand-700 hover:underline" i18n="écriture comptable|Lien vers la liste des écritures">Écritures</a>
        </div>
        @for (e of ecritures(); track e.id) {
          <div class="mt-3" [attr.data-ecriture]="e.id">
            <p class="flex flex-wrap items-center gap-2 text-sm">
              <a [routerLink]="['/ecritures', e.id]" class="font-medium text-zinc-900 hover:underline">{{ e.libelle }}</a>
              <span class="text-xs text-zinc-500">{{ e.journal }} · {{ e.date | dateApp }}</span>
              <span class="inline-flex rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset" [class]="etat(e).badge">{{ etat(e).libelle }}</span>
            </p>
            <table class="mt-1 w-full text-sm">
              <tbody>
                @for (l of e.lignes; track l.id) {
                  <tr class="border-t border-zinc-100" [attr.data-ecriture-compte]="l.compte">
                    <td class="py-1 pr-2 font-mono text-xs">{{ l.compte }}</td>
                    <td class="py-1 pr-2 text-xs text-zinc-500">{{ l.tiersCode ?? l.compteLibelle }}</td>
                    <td class="py-1 text-right tabular-nums">{{ l.debit ? (euros(l.debit) | currency: "EUR") : "" }}</td>
                    <td class="py-1 text-right tabular-nums">{{ l.credit ? (euros(l.credit) | currency: "EUR") : "" }}</td>
                  </tr>
                }
              </tbody>
            </table>
          </div>
        }
      </section>
    }
  `,
})
export class EcrituresSourceComponent {
  private readonly service = inject(ComptaService);

  /** `vente:12` et `ouv_vente:12`, `reglement:5`, `remise:3`, `achat:7`, `paiement:4`… */
  readonly sources = input.required<string[]>();
  readonly version = input(0);

  protected readonly ecritures = signal<Ecriture[]>([]);
  protected readonly euros = euros;
  protected readonly etat = etatEcriture;

  constructor() {
    effect(() => {
      const sources = this.sources();
      this.version();
      void this.charger(sources);
    });
  }

  private async charger(sources: string[]): Promise<void> {
    if (!this.service.disponible) return;
    try {
      this.ecritures.set(await this.service.deLaSource(sources));
    } catch {
      this.ecritures.set([]);
    }
  }
}
