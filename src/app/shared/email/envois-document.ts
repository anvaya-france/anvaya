import { ChangeDetectionStrategy, Component, effect, inject, input, signal } from "@angular/core";

import { versErreurApp } from "../../core/commande";
import { EnvoiEmail } from "../../core/email/email.model";
import { EmailService } from "../../core/email/email.service";
import { NotificationService } from "../ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";

/** Journal des envois par email d'un document. */
@Component({
  selector: "app-envois-document",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe],
  template: `
    <div class="card overflow-hidden" data-envois>
      <h2 class="border-b border-zinc-200 bg-zinc-50 px-4 py-2.5 text-xs font-medium tracking-wide text-zinc-500 uppercase" i18n>Envois par email</h2>
      <ul class="divide-y divide-zinc-100 text-sm">
        @for (e of envois(); track e.id) {
          <li class="flex flex-wrap items-start gap-x-4 gap-y-1 px-4 py-2.5" [attr.data-envoi-statut]="e.statut">
            <span class="w-40 text-zinc-600">{{ e.envoyeLe | dateApp: "moyenneHeure" }}</span>
            <span class="min-w-0 flex-1">
              <span class="font-medium text-zinc-900">{{ (e.destinataires?.a ?? []).join(", ") }}</span>
              <span class="block text-zinc-500">{{ e.objet }}</span>
              @if (e.erreur) {
                <span class="block text-rose-700">{{ e.erreur }}</span>
              }
            </span>
            <span class="rounded-full px-2 py-0.5 text-xs font-medium" [class]="e.statut === 'envoye' ? 'bg-emerald-50 text-emerald-800' : 'bg-rose-50 text-rose-800'">
              @if (e.statut === "envoye") {
                <ng-container i18n="accord avec « e-mail »|Statut d'un envoi">Envoyé</ng-container>
              } @else {
                <ng-container i18n="Statut d'un envoi d'e-mail">Échec</ng-container>
              }
            </span>
          </li>
        } @empty {
          <li class="px-4 py-6 text-center text-zinc-500" i18n>Aucun envoi par email.</li>
        }
      </ul>
    </div>
  `,
})
export class EnvoisDocumentComponent {
  private readonly service = inject(EmailService);
  private readonly notifications = inject(NotificationService);

  readonly documentId = input.required<number>();
  readonly version = input(0);
  protected readonly envois = signal<EnvoiEmail[]>([]);

  constructor() {
    effect(() => {
      this.version();
      void this.charger(this.documentId());
    });
  }

  private async charger(id: number): Promise<void> {
    try {
      this.envois.set(await this.service.envois(id));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
