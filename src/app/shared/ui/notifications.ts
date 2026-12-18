import { ChangeDetectionStrategy, Component, Injectable, inject, signal } from "@angular/core";

import { IconComponent, IconName } from "../icon.component";

export type TypeNotification = "succes" | "erreur" | "info";

export interface Notification {
  id: number;
  type: TypeNotification;
  message: string;
  action?: { libelle: string; executer: () => void };
}

const DUREES: Record<TypeNotification, number> = { succes: 5000, info: 5000, erreur: 9000 };

/** Messages éphémères affichés en bas à droite (« Client créé », « Export terminé »…). */
@Injectable({ providedIn: "root" })
export class NotificationService {
  private seq = 0;
  readonly notifications = signal<Notification[]>([]);

  succes(message: string, action?: Notification["action"]): void {
    this.afficher("succes", message, action);
  }

  erreur(message: string): void {
    this.afficher("erreur", message);
  }

  info(message: string, action?: Notification["action"]): void {
    this.afficher("info", message, action);
  }

  fermer(id: number): void {
    this.notifications.update((liste) => liste.filter((n) => n.id !== id));
  }

  private afficher(type: TypeNotification, message: string, action?: Notification["action"]): void {
    const id = ++this.seq;
    this.notifications.update((liste) => [...liste.slice(-3), { id, type, message, action }]);
    setTimeout(() => this.fermer(id), DUREES[type]);
  }
}

const STYLES: Record<TypeNotification, { icone: IconName; couleur: string }> = {
  succes: { icone: "check-circle", couleur: "text-emerald-600" },
  erreur: { icone: "alert-circle", couleur: "text-rose-600" },
  info: { icone: "info", couleur: "text-sky-600" },
};

@Component({
  selector: "app-notifications",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [IconComponent],
  host: { class: "pointer-events-none fixed right-4 bottom-4 z-50 flex w-full max-w-sm flex-col gap-2" },
  template: `
    <div role="status" aria-live="polite" class="contents">
      @for (n of service.notifications(); track n.id) {
        <div
          class="pointer-events-auto flex items-start gap-3 rounded-xl border border-zinc-200 bg-white p-4 text-sm shadow-lg"
          [attr.data-type]="n.type"
        >
          <app-icon [name]="styles[n.type].icone" class="size-5" [class]="styles[n.type].couleur" />
          <p class="flex-1 text-zinc-800">{{ n.message }}</p>
          @if (n.action; as action) {
            <button
              type="button"
              class="font-medium whitespace-nowrap text-brand-700 hover:text-brand-600"
              (click)="action.executer(); service.fermer(n.id)"
            >
              {{ action.libelle }}
            </button>
          }
          <button
            type="button"
            class="-m-1 rounded-md p-1 text-zinc-400 hover:bg-zinc-100 hover:text-zinc-600"
            aria-label="Fermer"
            i18n-aria-label="Bouton qui ferme une notification"
            (click)="service.fermer(n.id)"
          >
            <app-icon name="x" class="size-4" />
          </button>
        </div>
      }
    </div>
  `,
})
export class NotificationsComponent {
  protected readonly service = inject(NotificationService);
  protected readonly styles = STYLES;
}
