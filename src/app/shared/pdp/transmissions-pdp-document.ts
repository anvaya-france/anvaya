import { ChangeDetectionStrategy, Component, effect, inject, input, output, signal } from "@angular/core";

import { versErreurApp } from "../../core/commande";
import {
  TransmissionPdp,
  classesBadgeEnvironnementPdp,
  classesBadgeStatutPdp,
  libelleEnvironnementPdp,
} from "../../core/pdp/pdp.model";
import { PdpService } from "../../core/pdp/pdp.service";
import { IconComponent } from "../icon.component";
import { NotificationService } from "../ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";

/** Journal des transmissions électroniques (PDP / Super PDP) et suivi du cycle de vie d'une facture ou d'un avoir. */
@Component({
  selector: "app-transmissions-pdp-document",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, IconComponent],
  template: `
    <div class="card overflow-hidden" data-transmissions-pdp>
      <div class="flex items-center justify-between border-b border-zinc-200 bg-zinc-50 px-4 py-2.5">
        <h2 class="text-xs font-medium tracking-wide text-zinc-500 uppercase" i18n>Facture électronique (PDP)</h2>
        @if (transmissions().length) {
          <span class="text-xs text-zinc-500" i18n
            >{transmissions().length, plural, one {{{ transmissions().length // i18n(ph="nombre") }} transmission} other {{{ transmissions().length // i18n(ph="nombre") }} transmissions}}</span
          >
        }
      </div>
      <ul class="divide-y divide-zinc-100 text-sm">
        @for (t of transmissions(); track t.id) {
          <li class="space-y-2 px-4 py-3" [attr.data-pdp-statut]="t.statutCode">
            <div class="flex flex-wrap items-start gap-x-4 gap-y-2">
              <span class="w-40 text-zinc-600">{{ t.envoyeLe | dateApp: "moyenneHeure" }}</span>
              <div class="min-w-0 flex-1 space-y-1">
                <div class="flex flex-wrap items-center gap-2">
                  <span class="font-medium text-zinc-900" i18n="Nom de la plateforme">Super PDP</span>
                  <span
                    class="rounded-full px-2 py-0.5 text-[11px] font-medium ring-1 ring-inset"
                    [class]="classesEnv(t.environnement)"
                  >
                    {{ libelleEnv(t.environnement) }}
                  </span>
                  @if (t.identifiantPdp) {
                    <span class="font-mono text-xs text-zinc-500">#{{ t.identifiantPdp }}</span>
                  }
                  @if (t.regleTraitement) {
                    <span class="rounded bg-zinc-100 px-1.5 py-0.5 font-mono text-[11px] text-zinc-600">{{ t.regleTraitement }}</span>
                  }
                </div>
                @if (t.erreur) {
                  <p class="text-xs text-rose-700">{{ t.erreur }}</p>
                }
              </div>
              <div class="flex flex-wrap items-center gap-2">
                <span
                  class="rounded-full px-2.5 py-0.5 text-xs font-medium ring-1 ring-inset"
                  [class]="classesStatut(t.statutCategorie)"
                  [title]="t.statutCode"
                >
                  {{ t.statutLibelle }}
                </span>
                @if (t.identifiantPdp) {
                  <button
                    type="button"
                    class="btn btn-secondary px-2.5 py-1 text-xs"
                    [disabled]="actualisationId() === t.id"
                    data-pdp="actualiser"
                    (click)="actualiser(t)"
                  >
                    <app-icon name="rotate-ccw" class="size-3.5" />
                    @if (actualisationId() === t.id) {
                      <ng-container i18n>Actualisation…</ng-container>
                    } @else {
                      <ng-container i18n>Actualiser</ng-container>
                    }
                  </button>
                }
                @if (t.evenements.length) {
                  <button
                    type="button"
                    class="btn-icon p-1 text-zinc-500 hover:text-zinc-900"
                    [attr.aria-expanded]="ouvert() === t.id"
                    aria-label="Afficher la chronologie"
                    i18n-aria-label
                    (click)="basculer(t.id)"
                  >
                    <app-icon [name]="ouvert() === t.id ? 'chevron-up' : 'chevron-down'" class="size-4" />
                  </button>
                }
              </div>
            </div>

            @if (ouvert() === t.id && t.evenements.length) {
              <div class="ml-0 rounded-lg border border-zinc-200/80 bg-zinc-50/70 px-3.5 py-2.5 text-xs sm:ml-44">
                <p class="mb-1.5 font-medium text-zinc-700" i18n>
                  {t.evenements.length, plural, one {Cycle de vie ({{ t.evenements.length // i18n(ph="nombre") }} événement)} other {Cycle de vie ({{ t.evenements.length // i18n(ph="nombre") }} événements)}}
                </p>
                <ol class="space-y-1.5">
                  @for (ev of t.evenements; track ev.id) {
                    <li class="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
                      <span class="w-32 shrink-0 text-zinc-500">{{ ev.date | dateApp: "moyenneHeure" }}</span>
                      <span class="font-mono text-[11px] text-zinc-500">{{ ev.code }}</span>
                      <span class="font-medium text-zinc-900">{{ ev.libelle }}</span>
                      @if (ev.motif) {
                        <span class="text-rose-700">· {{ ev.motif }}</span>
                      }
                      @if (ev.notes.length) {
                        <span class="text-zinc-600">- {{ ev.notes.join(" ; ") }}</span>
                      }
                    </li>
                  }
                </ol>
              </div>
            }
          </li>
        } @empty {
          <li class="px-4 py-6 text-center text-zinc-500" i18n>Aucune transmission vers un PDP.</li>
        }
      </ul>
    </div>
  `,
})
export class TransmissionsPdpDocumentComponent {
  private readonly service = inject(PdpService);
  private readonly notifications = inject(NotificationService);

  readonly documentId = input.required<number>();
  readonly version = input(0);
  readonly misAJour = output<TransmissionPdp>();

  protected readonly transmissions = signal<TransmissionPdp[]>([]);
  protected readonly actualisationId = signal<number | null>(null);
  protected readonly ouvert = signal<number | null>(null);

  protected readonly classesStatut = classesBadgeStatutPdp;
  protected readonly classesEnv = classesBadgeEnvironnementPdp;
  protected readonly libelleEnv = libelleEnvironnementPdp;

  constructor() {
    effect(() => {
      this.version();
      void this.charger(this.documentId());
    });
  }

  protected basculer(id: number): void {
    this.ouvert.update((cur) => (cur === id ? null : id));
  }

  private async charger(id: number): Promise<void> {
    if (!this.service.disponible) return;
    try {
      this.transmissions.set(await this.service.listerTransmissions(id));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async actualiser(t: TransmissionPdp): Promise<void> {
    this.actualisationId.set(t.id);
    try {
      const maj = await this.service.actualiserStatut(t.id);
      this.transmissions.update((liste) => liste.map((x) => (x.id === maj.id ? maj : x)));
      this.notifications.succes($localize`Statut PDP actualisé : ${maj.statutLibelle}:statut:.`);
      this.misAJour.emit(maj);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.actualisationId.set(null);
    }
  }
}
