import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  Injectable,
  Injector,
  afterNextRender,
  effect,
  inject,
  signal,
  viewChild,
} from "@angular/core";

import { IconComponent } from "../icon.component";

export interface DemandeConfirmation {
  titre: string;
  message: string;
  libelleConfirmer?: string;
  libelleAnnuler?: string;
  /** Action destructrice : bouton rouge, et « Annuler » sélectionné par défaut. */
  danger?: boolean;
}

interface DemandeEnCours extends DemandeConfirmation {
  resoudre: (ok: boolean) => void;
}

/** Boîte de dialogue « Êtes-vous sûr ? » : `await confirmation.confirmer({...})`. */
@Injectable({ providedIn: "root" })
export class ConfirmationService {
  readonly demande = signal<DemandeEnCours | null>(null);

  confirmer(demande: DemandeConfirmation): Promise<boolean> {
    this.demande()?.resoudre(false);
    return new Promise((resoudre) => this.demande.set({ ...demande, resoudre }));
  }

  repondre(ok: boolean): void {
    const demande = this.demande();
    if (!demande) return;
    this.demande.set(null);
    demande.resoudre(ok);
  }
}

@Component({
  selector: "app-confirmation",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [IconComponent],
  template: `
    <dialog
      #dialogue
      class="m-auto w-full max-w-md rounded-xl border border-zinc-200 p-0 shadow-2xl outline-none backdrop:bg-zinc-950/50 backdrop:backdrop-blur-sm"
      aria-labelledby="confirmation-titre"
      (cancel)="$event.preventDefault(); service.repondre(false)"
    >
      @if (service.demande(); as d) {
        <div class="flex gap-4 p-6">
          <span
            class="flex size-10 shrink-0 items-center justify-center rounded-full"
            [class]="d.danger ? 'bg-rose-100 text-rose-600' : 'bg-brand-100 text-brand-700'"
          >
            <app-icon [name]="d.danger ? 'alert-circle' : 'info'" class="size-5" />
          </span>
          <div>
            <h2 id="confirmation-titre" class="text-base font-semibold text-zinc-900">{{ d.titre }}</h2>
            <p class="mt-1.5 text-sm leading-relaxed text-zinc-600">{{ d.message }}</p>
          </div>
        </div>
        <div class="flex justify-end gap-3 rounded-b-xl border-t border-zinc-200 bg-zinc-50 px-6 py-4">
          <button
            type="button"
            class="btn btn-secondary"
            data-confirmation="annuler"
            (click)="service.repondre(false)"
          >
            {{ d.libelleAnnuler ?? libelleAnnuler }}
          </button>
          <button
            type="button"
            class="btn"
            data-confirmation="confirmer"
            [class]="d.danger ? 'bg-rose-600 text-white hover:bg-rose-500' : 'btn-primary'"
            (click)="service.repondre(true)"
          >
            {{ d.libelleConfirmer ?? libelleConfirmer }}
          </button>
        </div>
      }
    </dialog>
  `,
})
export class ConfirmationComponent {
  protected readonly service = inject(ConfirmationService);
  protected readonly libelleAnnuler = $localize`:bouton annuler|Bouton qui ferme un dialogue sans rien faire:Annuler`;
  protected readonly libelleConfirmer = $localize`:Bouton qui accepte une confirmation:Confirmer`;
  private readonly dialogue = viewChild.required<ElementRef<HTMLDialogElement>>("dialogue");

  private readonly injector = inject(Injector);

  constructor() {
    effect(() => {
      const d = this.dialogue().nativeElement;
      const demande = this.service.demande();
      if (demande && !d.open) {
        d.showModal();
        // Action destructrice : « Annuler » a le focus, sinon « Confirmer ».
        const bouton = demande.danger ? "annuler" : "confirmer";
        afterNextRender(() => d.querySelector<HTMLElement>(`[data-confirmation="${bouton}"]`)?.focus(), {
          injector: this.injector,
        });
      } else if (!demande && d.open) {
        d.close();
      }
    });
  }
}
