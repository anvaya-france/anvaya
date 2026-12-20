import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, effect, inject, input, signal } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { RouterLink } from "@angular/router";

import { CompteFournisseur, INFO_TYPE_ACHAT, MouvementFournisseur } from "../../core/achats/achats.model";
import { AchatsService } from "../../core/achats/achats.service";
import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { IconComponent } from "../icon.component";
import { DateAppPipe } from "../../core/i18n/dates";

const aujourdHui = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/**
 * Onglet « Compte » d'un fournisseur (étape 7D) : à une date, ce qui reste à payer (dont en
 * retard), les avoirs à imputer, et ses factures, avoirs, paiements et remboursements reçus avec
 * le solde après chacun.
 */
@Component({
  selector: "app-compte-fournisseur",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, FormsModule, RouterLink, CurrencyPipe, IconComponent],
  template: `
    <div class="space-y-4" data-compte-fournisseur>
      <div class="flex flex-wrap items-end gap-4">
        <label class="block">
          <span class="label" i18n="Date du compte fournisseur">Au</span>
          <input type="date" class="input" name="au" [(ngModel)]="au" (ngModelChange)="charger()" data-compte="au" />
        </label>
        <a [routerLink]="['/paiements-fournisseurs', 'nouveau']" [queryParams]="{ fournisseur: fournisseurId() }" class="btn btn-primary ml-auto" data-action="payer_fournisseur">
          <app-icon name="euro" class="size-4" />
          <ng-container i18n="Bouton qui paie le fournisseur">Payer…</ng-container>
        </a>
      </div>
      @if (erreur(); as message) {
        <p class="rounded-lg border border-rose-200 bg-rose-50 p-3 text-sm text-rose-800" role="alert">{{ message }}</p>
      }
      @if (compte(); as c) {
        <div class="grid gap-3 sm:grid-cols-4">
          <div class="card p-4"><p class="text-xs text-zinc-500" i18n>Reste à payer</p><p class="text-lg font-semibold tabular-nums" data-compte="a-payer">{{ euros(c.aPayer) | currency: "EUR" }}</p></div>
          <div class="card p-4"><p class="text-xs text-zinc-500" i18n>Dont en retard</p><p class="text-lg font-semibold text-rose-700 tabular-nums">{{ euros(c.enRetard) | currency: "EUR" }}</p></div>
          <div class="card p-4"><p class="text-xs text-zinc-500" i18n>Avoirs à imputer</p><p class="text-lg font-semibold text-emerald-700 tabular-nums">{{ euros(c.avoirs) | currency: "EUR" }}</p></div>
          <div class="card p-4"><p class="text-xs text-zinc-500" i18n="solde comptable|Solde dû au fournisseur">Solde dû</p><p class="text-lg font-semibold tabular-nums" data-compte="solde">{{ euros(c.solde) | currency: "EUR" }}</p></div>
        </div>
        <section class="card overflow-hidden">
          <table class="w-full text-sm" data-compte="mouvements">
            <thead class="bg-zinc-50 text-left text-xs text-zinc-500">
              <tr>
                <th class="px-3 py-2" i18n="Colonne">Date</th>
                <th class="px-3 py-2" i18n="pièce comptable|Colonne, numéro de la pièce">Pièce</th>
                <th class="px-3 py-2" i18n="Colonne">Libellé</th>
                <th class="px-3 py-2 text-right" i18n="Colonne, montant dû">Dû</th>
                <th class="px-3 py-2 text-right" i18n="Colonne, montant réglé">Réglé</th>
                <th class="px-3 py-2 text-right" i18n="solde comptable|Colonne">Solde</th>
              </tr>
            </thead>
            <tbody class="divide-y divide-zinc-100">
              @for (m of c.mouvements; track m.type + m.id) {
                <tr [attr.data-mouvement]="m.type">
                  <td class="px-3 py-2">{{ m.date | dateApp: "courte" }}</td>
                  <td class="px-3 py-2"><a [routerLink]="lien(m)" class="font-mono text-xs text-brand-700 hover:underline">{{ m.numero }}</a></td>
                  <td class="px-3 py-2">{{ m.libelle }}</td>
                  <td class="px-3 py-2 text-right tabular-nums">{{ m.du ? (euros(m.du) | currency: "EUR") : "" }}</td>
                  <td class="px-3 py-2 text-right tabular-nums">{{ m.regle ? (euros(m.regle) | currency: "EUR") : "" }}</td>
                  <td class="px-3 py-2 text-right font-medium tabular-nums">{{ euros(m.solde) | currency: "EUR" }}</td>
                </tr>
              } @empty {
                <tr><td colspan="6" class="px-3 py-8 text-center text-zinc-500" i18n>Aucune facture ni paiement à cette date.</td></tr>
              }
            </tbody>
          </table>
        </section>
      }
    </div>
  `,
})
export class CompteFournisseurComponent {
  private readonly service = inject(AchatsService);

  readonly fournisseurId = input.required<number>();
  protected readonly compte = signal<CompteFournisseur | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly euros = euros;
  protected au = aujourdHui();

  constructor() {
    effect(() => {
      this.fournisseurId();
      void this.charger();
    });
  }

  protected async charger(): Promise<void> {
    try {
      this.compte.set(await this.service.compte(this.fournisseurId(), this.au || null));
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected lien(m: MouvementFournisseur): unknown[] {
    switch (m.type) {
      case "facture":
        return [INFO_TYPE_ACHAT.facture_fournisseur.route, m.id];
      case "avoir":
        return [INFO_TYPE_ACHAT.avoir_fournisseur.route, m.id];
      default:
        return ["/paiements-fournisseurs", m.id];
    }
  }
}
