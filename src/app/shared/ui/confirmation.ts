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
  /** Motif à saisir, obligatoire (`demanderMotif`) : « Confirmer » attend qu'il soit rempli. */
  motif?: { libelle: string; placeholder?: string };
}

interface DemandeEnCours extends DemandeConfirmation {
  resoudre: (ok: boolean, motif: string) => void;
}

/**
 * Boîte de dialogue « Êtes-vous sûr ? » : `await confirmation.confirmer({...})` ; avec un motif
 * obligatoire (annulation d'une pièce) : `await confirmation.demanderMotif({..., motif: {...}})`.
 */
@Injectable({ providedIn: "root" })
export class ConfirmationService {
  readonly demande = signal<DemandeEnCours | null>(null);

  confirmer(demande: DemandeConfirmation): Promise<boolean> {
    this.demande()?.resoudre(false, "");
    return new Promise((resoudre) => this.demande.set({ ...demande, motif: undefined, resoudre: (ok) => resoudre(ok) }));
  }

  /** Le motif saisi (sans espaces autour), ou `null` si l'on renonce. */
  demanderMotif(demande: DemandeConfirmation & Required<Pick<DemandeConfirmation, "motif">>): Promise<string | null> {
    this.demande()?.resoudre(false, "");
    return new Promise((resoudre) => this.demande.set({ ...demande, resoudre: (ok, motif) => resoudre(ok && motif.trim() ? motif.trim() : null) }));
  }

  repondre(ok: boolean, motif = ""): void {
    const demande = this.demande();
    if (!demande) return;
    this.demande.set(null);
    demande.resoudre(ok, motif);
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
            @if (d.motif; as m) {
              <label class="mt-4 block">
                <span class="label">{{ m.libelle }} <span class="text-rose-600" aria-hidden="true">*</span></span>
                <input
                  class="input"
                  data-confirmation="motif"
                  maxlength="500"
                  required
                  [placeholder]="m.placeholder ?? ''"
                  [value]="motif()"
                  (input)="motif.set($any($event.target).value)"
                  (keydown.enter)="$event.preventDefault(); motif().trim() && service.repondre(true, motif())"
                />
              </label>
            }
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
            [disabled]="!!d.motif && !motif().trim()"
            (click)="service.repondre(true, motif())"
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
  /** Motif saisi, remis à vide à chaque demande. */
  protected readonly motif = signal("");

  private readonly injector = inject(Injector);

  constructor() {
    effect(() => {
      const d = this.dialogue().nativeElement;
      const demande = this.service.demande();
      if (demande && !d.open) {
        this.motif.set("");
        d.showModal();
        // Un motif à saisir a le focus ; sinon, action destructrice : « Annuler », sinon « Confirmer ».
        const bouton = demande.motif ? "motif" : demande.danger ? "annuler" : "confirmer";
        afterNextRender(() => d.querySelector<HTMLElement>(`[data-confirmation="${bouton}"]`)?.focus(), {
          injector: this.injector,
        });
      } else if (!demande && d.open) {
        d.close();
      }
    });
  }
}
