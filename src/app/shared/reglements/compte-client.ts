import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, effect, inject, input, signal } from "@angular/core";
import { RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { libelleRetard } from "../../core/reglements/reglements.logique";
import { LIBELLES_NATURE_ECHEANCE, SituationClient } from "../../core/reglements/reglements.model";
import { IconComponent } from "../icon.component";
import { NotificationService } from "../ui/notifications";
import { versErreurApp } from "../../core/commande";
import { LIBELLES_CANAL, RelanceResume, SuspensionClient } from "../../core/relances/relances.model";
import { RelancesService } from "../../core/relances/relances.service";
import { DateAppPipe } from "../../core/i18n/dates";

/** Onglet « Compte » d'un client : ce qu'il doit, ses crédits libres, ses derniers règlements (phase 6). */
@Component({
  selector: "app-compte-client",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, RouterLink, IconComponent],
  template: `
    @let s = situation();
    <div class="space-y-6" data-compte="client">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <dl class="flex flex-wrap gap-x-8 gap-y-2 text-sm">
          <div><dt class="text-zinc-500">Reste dû</dt><dd class="text-lg font-semibold tabular-nums" data-compte="du">{{ euros(s.totalDu) | currency }}</dd></div>
          <div><dt class="text-zinc-500">Dont échu</dt><dd class="text-lg font-semibold tabular-nums" [class.text-rose-700]="s.echu > 0" data-compte="echu">{{ euros(s.echu) | currency }}</dd></div>
          <div><dt class="text-zinc-500">Crédit du client</dt><dd class="text-lg font-semibold tabular-nums" data-compte="credit">{{ euros(s.creditLibre) | currency }}</dd></div>
          <div><dt class="text-zinc-500">Solde</dt><dd class="text-lg font-semibold tabular-nums" data-compte="solde">{{ euros(s.solde) | currency }}</dd></div>
        </dl>
        <div class="flex flex-wrap gap-2">
          <a routerLink="/releve-client" [queryParams]="{ client: s.clientId }" class="btn btn-secondary" data-action="releve">
            <app-icon name="file-text" class="size-4" />
            Relevé
          </a>
          @if (s.echu > 0) {
            <a [routerLink]="['/relances', 'a-faire']" [queryParams]="{ client: s.clientId }" class="btn btn-secondary" data-action="relancer">
              <app-icon name="send" class="size-4" />
              Relancer
            </a>
          }
          <a [routerLink]="['/encaissements', 'nouveau']" [queryParams]="{ client: s.clientId }" class="btn btn-primary" data-action="encaisser">
            <app-icon name="euro" class="size-4" />
            Enregistrer un règlement
          </a>
        </div>
      </div>

      <section class="card p-5" data-compte="suspension">
        @if (suspension(); as su) {
          <label class="flex items-center gap-2 text-sm text-zinc-700">
            <input type="checkbox" class="size-4 accent-brand-600" data-champ="suspendre" data-action="suspendre-relances" [checked]="su.suspendues" (change)="suspendre($any($event.target).checked)" />
            Ne pas relancer ce client
          </label>
          @if (su.suspendues) {
            <input class="input mt-2" placeholder="Motif (échéancier accordé, contentieux confié à un tiers…)" [value]="su.motif ?? ''" (change)="suspendre(true, $any($event.target).value)" />
          }
        }
      </section>

      <section class="card overflow-hidden">
        <h2 class="border-b border-zinc-200 px-5 py-3 text-sm font-semibold text-zinc-900">Factures à payer</h2>
        <table class="w-full text-sm">
          <thead>
            <tr class="border-b border-zinc-200 bg-zinc-50 text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
              <th class="px-4 py-2">Facture</th>
              <th class="px-4 py-2">Échéance</th>
              <th class="px-4 py-2 text-right">Montant</th>
              <th class="px-4 py-2 text-right">Reste dû</th>
            </tr>
          </thead>
          <tbody>
            @for (e of s.echeances; track e.id) {
              <tr class="border-b border-zinc-100" [attr.data-compte-echeance]="e.numero">
                <td class="px-4 py-2">
                  <a [routerLink]="['/factures', e.documentId]" class="font-mono font-medium text-zinc-900 hover:underline">{{ e.numero }}</a>
                  @if (e.nature === "retenue") {
                    <span class="ml-1 text-xs text-zinc-500">{{ natures.retenue }}</span>
                  }
                </td>
                <td class="px-4 py-2 text-zinc-600">
                  {{ e.dateEcheance | dateApp: "moyenne" }}
                  @if (e.joursRetard) {
                    <span class="ml-1 text-xs font-medium text-rose-700">{{ retard(e.joursRetard) }}</span>
                  }
                </td>
                <td class="px-4 py-2 text-right tabular-nums">{{ euros(e.montant) | currency }}</td>
                <td class="px-4 py-2 text-right font-medium tabular-nums">{{ euros(e.reste) | currency }}</td>
              </tr>
            } @empty {
              <tr><td colspan="4" class="px-4 py-6 text-center text-zinc-500">Aucune facture à payer.</td></tr>
            }
          </tbody>
        </table>
      </section>

      @if (s.credits.length) {
        <section class="card overflow-hidden" data-compte="credits">
          <h2 class="border-b border-zinc-200 px-5 py-3 text-sm font-semibold text-zinc-900">Crédits du client</h2>
          <ul class="divide-y divide-zinc-100 text-sm">
            @for (c of s.credits; track c.type + c.id) {
              <li class="flex justify-between gap-3 px-5 py-2.5">
                <span>
                  @if (c.type === "avoir") {
                    <a [routerLink]="['/avoirs', c.id]" class="font-medium text-zinc-900 hover:underline">Avoir {{ c.numero }}</a>
                  } @else {
                    <a [routerLink]="['/encaissements', c.id]" class="font-mono font-medium text-zinc-900 hover:underline">{{ c.numero }}</a>
                    <span class="ml-1 text-zinc-500">règlement non affecté</span>
                  }
                  <span class="ml-1 text-xs text-zinc-500">du {{ c.date | dateApp: "moyenne" }}</span>
                </span>
                <span class="flex items-center gap-3">
                  <span class="font-medium text-emerald-700 tabular-nums">{{ euros(c.libre) | currency }}</span>
                  <a
                    [routerLink]="['/remboursements', 'a-faire']"
                    [queryParams]="c.type === 'avoir' ? { avoir: c.id } : { reglement: c.id }"
                    class="text-xs font-medium text-brand-700 hover:underline"
                    data-action="rembourser"
                    >Rembourser…</a
                  >
                </span>
              </li>
            }
          </ul>
        </section>
      }

      @if (relances().length) {
        <section class="card overflow-hidden" data-compte="relances">
          <h2 class="border-b border-zinc-200 px-5 py-3 text-sm font-semibold text-zinc-900">Relances</h2>
          <ul class="divide-y divide-zinc-100 text-sm">
            @for (r of relances(); track r.id) {
              <li class="flex flex-wrap justify-between gap-3 px-5 py-2.5" [attr.data-relance]="r.numero">
                <span>
                  <span class="text-zinc-500">{{ r.date | dateApp: "moyenne" }}</span>
                  <span class="ml-2 font-mono font-medium text-zinc-900">{{ r.numero }}</span>
                  <span class="ml-2 text-zinc-600">{{ r.libelleNiveau }} · {{ canaux[r.canal] }}</span>
                </span>
                <span class="tabular-nums">{{ euros(r.totalReclame) | currency }}</span>
              </li>
            }
          </ul>
        </section>
      }

      <section class="card overflow-hidden">
        <h2 class="border-b border-zinc-200 px-5 py-3 text-sm font-semibold text-zinc-900">Derniers règlements</h2>
        <ul class="divide-y divide-zinc-100 text-sm">
          @for (r of s.derniersReglements; track r.id) {
            <li class="flex flex-wrap justify-between gap-3 px-5 py-2.5">
              <span>
                <span class="text-zinc-500">{{ r.date | dateApp: "moyenne" }}</span>
                <a [routerLink]="['/encaissements', r.id]" class="ml-2 font-mono font-medium text-zinc-900 hover:underline">{{ r.numero }}</a>
                <span class="ml-1 text-zinc-500">{{ r.moyenLibelle }}@if (r.factures.length) { · {{ r.factures.join(", ") }} }</span>
              </span>
              <span class="tabular-nums">{{ euros(r.montant) | currency }}</span>
            </li>
          } @empty {
            <li class="px-5 py-6 text-center text-zinc-500">Aucun règlement reçu.</li>
          }
        </ul>
      </section>
    </div>
  `,
})
export class CompteClientComponent {
  private readonly relancesService = inject(RelancesService);
  private readonly notifications = inject(NotificationService);
  readonly situation = input.required<SituationClient>();
  protected readonly euros = euros;
  protected readonly canaux = LIBELLES_CANAL;
  protected readonly relances = signal<RelanceResume[]>([]);
  protected readonly suspension = signal<SuspensionClient | null>(null);

  constructor() {
    effect(() => {
      const client = this.situation().clientId;
      if (!this.relancesService.disponible) return;
      void this.relancesService.lister(client).then((r) => this.relances.set(r), () => this.relances.set([]));
      void this.relancesService.suspension(client).then((s) => this.suspension.set(s), () => this.suspension.set(null));
    });
  }

  /** Suspend ou reprend les relances du client (avec un motif). */
  protected async suspendre(suspendues: boolean, motif: string | null = null): Promise<void> {
    try {
      this.suspension.set(await this.relancesService.suspendre(this.situation().clientId, suspendues, motif ?? this.suspension()?.motif ?? null));
      this.notifications.succes(suspendues ? "Ce client ne sera plus relancé." : "Les relances de ce client reprennent.");
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
  protected readonly natures = LIBELLES_NATURE_ECHEANCE;
  protected readonly retard = libelleRetard;
}
