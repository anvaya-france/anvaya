import { ChangeDetectionStrategy, Component, ElementRef, computed, effect, inject, viewChild } from "@angular/core";

import { ClippySimulationService } from "../../core/clippy/simulation.service";
import { ClippyAvatarComponent, HumeurClippy } from "./clippy-avatar.component";
import { ClippyMarkdownPipe } from "./format-markdown.pipe";

/**
 * Calque de démonstration de Clippy : spotlight, curseur virtuel, avatar, barre de progression,
 * raccourcis clavier (← → Espace Échap). À la fin, on reste sur la page : « Terminer » garde ce
 * que Clippy a saisi, « Effacer » le retire, « Revenir » ramène à la page de départ.
 */
@Component({
  selector: "app-clippy-overlay",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ClippyAvatarComponent, ClippyMarkdownPipe],
  host: {
    "(window:keydown)": "raccourci($event)",
  },
  template: `
    @if (sim.active()) {
      <div class="fixed inset-0 z-50" role="dialog" aria-modal="true" aria-label="Simulation guidée Clippy" i18n-aria-label data-clippy="simulation">
        <!-- Bandeau supérieur rappelant le mode bac à sable -->
        <div class="pointer-events-auto fixed top-3 left-1/2 z-50 flex -translate-x-1/2 items-center gap-3 rounded-full bg-slate-900/95 px-4 py-2 text-xs font-medium text-white shadow-xl ring-1 ring-white/15 backdrop-blur-sm">
          <span class="size-2 rounded-full bg-cyan-400" [class.animate-pulse]="sim.enObservation()"></span>
          <span>
            @if (sim.enObservation()) {
              <ng-container i18n>Clippy observe le nouvel écran…</ng-container>
            } @else {
              <ng-container i18n>Démonstration ({{ sim.titre() // i18n(ph="titre") }}) - rien n'est enregistré sans votre clic</ng-container>
            }
          </span>
          <button
            type="button"
            class="rounded-full bg-white/10 px-2.5 py-0.5 text-xs font-semibold text-white hover:bg-white/20"
            (click)="sim.terminer()"
            data-clippy="quitter-bandeau"
            i18n="Bouton qui arrête la démonstration de Clippy"
          >
            Terminer
          </button>
        </div>

        <!-- Fond légèrement assombri interceptant les clics accidentels -->
        <div class="fixed inset-0 bg-zinc-950/30"></div>

        <!-- Cadre spotlight sur l'élément ciblé -->
        @if (sim.cible(); as r) {
          <div
            data-clippy="spotlight"
            class="pointer-events-none fixed rounded-xl bg-transparent ring-2 ring-blue-500 transition-all duration-300 ease-out"
            [style.top.px]="r.top"
            [style.left.px]="r.left"
            [style.width.px]="r.width"
            [style.height.px]="r.height"
            style="box-shadow: 0 0 0 9999px rgba(15, 23, 42, 0.44);"
          ></div>
        }

        <!-- Curseur virtuel animé -->
        @if (sim.cible()) {
          <div
            class="pointer-events-none fixed top-0 left-0 z-50 transition-transform duration-300 ease-out"
            [style.transform]="'translate3d(' + sim.curseur().x + 'px, ' + sim.curseur().y + 'px, 0)'"
            aria-hidden="true"
          >
            <svg viewBox="0 0 24 24" class="size-6 drop-shadow-md" fill="#2563eb" stroke="#ffffff" stroke-width="1.6">
              <path d="M4 3l7.5 18 2.6-6.9L21 11.5 4 3z" />
            </svg>
          </div>
        }

        <!-- Bulle explicative de Clippy -->
        <div
          class="fixed z-50 w-[min(24.5rem,calc(100vw-2rem))] overflow-hidden rounded-2xl border border-zinc-200/90 bg-white shadow-2xl transition-all duration-300"
          [style.top.px]="positionBulle().top"
          [style.left.px]="positionBulle().left"
          data-clippy="bulle"
        >
          <!-- Barre de progression fine dégradée -->
          <div class="h-1 w-full bg-zinc-100">
            <div
              class="h-full bg-gradient-to-r from-indigo-600 via-blue-600 to-cyan-500 transition-all duration-300"
              [style.width.%]="pourcentProgression()"
            ></div>
          </div>

          <div class="p-4">
            @if (sim.enObservation()) {
              <div class="flex items-center gap-3 py-2 text-sm text-zinc-700">
                <span class="flex size-9 shrink-0 items-center justify-center rounded-xl bg-blue-50 p-1 ring-1 ring-blue-200/70">
                  <app-clippy-avatar variante="mascotte" humeur="thinking" class="block size-full" />
                </span>
                <span i18n>Clippy analyse les champs et boutons de cet écran…</span>
              </div>
            } @else if (sim.messageErreur(); as err) {
              <p class="text-sm font-medium text-rose-700" data-clippy="erreur-simulation">{{ err }}</p>
              <div class="mt-3 flex justify-end">
                <button type="button" class="btn btn-secondary px-3 py-1.5 text-xs" (click)="sim.terminer()" i18n>Fermer</button>
              </div>
            } @else if (sim.actionActuelle(); as action) {
              <div class="flex items-start gap-3">
                <span class="flex size-9 shrink-0 items-center justify-center rounded-xl bg-blue-50 p-1 ring-1 ring-blue-200/70">
                  <app-clippy-avatar variante="mascotte" [humeur]="humeur()" class="block size-full" />
                </span>
                <div class="min-w-0 flex-1">
                  <div class="flex items-center justify-between gap-2 text-xs text-zinc-500">
                    <span class="font-semibold text-blue-700" i18n>
                      Étape {{ sim.progression().courant // i18n(ph="etape") }} / {{ sim.progression().total // i18n(ph="total") }}
                    </span>
                    @if (sim.enFrappe()) {
                      <span class="text-zinc-400" i18n="Clippy est en train de taper dans un champ">Saisie…</span>
                    }
                  </div>
                  <h3 class="mt-0.5 text-sm font-semibold text-zinc-900">{{ action.titre }}</h3>
                </div>
              </div>

              <div class="mt-2 text-sm leading-relaxed text-zinc-600" [innerHTML]="action.explication | clippyMarkdown"></div>
              @if (sim.avertissement(); as a) {
                <p class="mt-2 rounded-lg bg-amber-50 px-2.5 py-1.5 text-xs text-amber-900" data-clippy="avertissement">{{ a }}</p>
              }

              <div class="mt-4 flex flex-wrap items-center justify-between gap-2 border-t border-zinc-100 pt-3">
                <div class="flex items-center gap-1.5">
                  <button
                    type="button"
                    class="btn btn-secondary px-2.5 py-1.5 text-xs"
                    [disabled]="sim.index() === 0"
                    (click)="sim.precedent()"
                    data-clippy="precedent"
                    i18n="Étape précédente de la démonstration"
                  >
                    Précédent
                  </button>
                  <button
                    type="button"
                    class="btn btn-secondary px-2.5 py-1.5 text-xs"
                    (click)="sim.basculerPause()"
                    data-clippy="pause"
                  >
                    @if (sim.enPause()) {
                      <ng-container i18n="Reprendre la démonstration">Reprendre</ng-container>
                    } @else {
                      <ng-container i18n="Mettre la démonstration en pause">Pause</ng-container>
                    }
                  </button>
                </div>

                <div class="flex flex-wrap items-center justify-end gap-1.5">
                  @if (estFin() && sim.peutRevenir()) {
                    <button type="button" class="btn btn-secondary px-2.5 py-1.5 text-xs" (click)="sim.terminer({ revenir: true })" data-clippy="revenir" i18n>
                      Revenir à la page de départ
                    </button>
                  }
                  @if (estFin() && sim.peutEffacer()) {
                    <button type="button" class="btn btn-secondary px-2.5 py-1.5 text-xs" (click)="sim.terminer({ effacer: true })" data-clippy="effacer" i18n>
                      Effacer la saisie
                    </button>
                  }
                  <button
                    #boutonSuivant
                    type="button"
                    class="rounded-lg bg-gradient-to-br from-blue-600 to-indigo-600 px-3 py-1.5 text-xs font-semibold text-white shadow-xs transition-all hover:from-blue-500 hover:to-indigo-500"
                    (click)="sim.suivant()"
                    data-clippy="suivant"
                  >
                    @if (!estFin()) {
                      <ng-container i18n="Étape suivante de la démonstration">Suivant</ng-container>
                    } @else if (sim.aSaisiDonnees()) {
                      <ng-container i18n>Garder la saisie</ng-container>
                    } @else {
                      <ng-container i18n="Bouton qui arrête la démonstration de Clippy">Terminer</ng-container>
                    }
                  </button>
                </div>
              </div>

              <p class="mt-2 text-center text-[11px] text-zinc-400" i18n>
                ← → étapes · Espace pause · Échap terminer
              </p>
            }
          </div>
        </div>
      </div>
    }
  `,
})
export class ClippyOverlayComponent {
  protected readonly sim = inject(ClippySimulationService);
  private readonly boutonSuivant = viewChild<ElementRef<HTMLButtonElement>>("boutonSuivant");

  constructor() {
    // Le clavier suit la démonstration : « Suivant » (ou « Terminer ») a le focus à chaque étape.
    effect(() => {
      this.sim.index();
      const bouton = this.boutonSuivant()?.nativeElement;
      if (bouton) queueMicrotask(() => bouton.focus({ preventScroll: true }));
    });
  }

  protected readonly estFin = computed(
    () => this.sim.progression().courant >= this.sim.progression().total && !this.sim.peutContinuer(),
  );

  protected readonly humeur = computed<HumeurClippy>(() => {
    if (this.sim.enObservation() || this.sim.enFrappe()) return "thinking";
    if (this.estFin()) return "happy";
    return "idle";
  });

  protected readonly pourcentProgression = computed(() => {
    const { courant, total } = this.sim.progression();
    return total > 0 ? Math.round((courant / total) * 100) : 0;
  });

  protected readonly positionBulle = computed(() => {
    const r = this.sim.cible();
    const largeurBulle = 384;
    const hauteurEstimee = 240;
    const vw = typeof window !== "undefined" ? window.innerWidth : 1280;
    const vh = typeof window !== "undefined" ? window.innerHeight : 800;

    if (!r) {
      return {
        top: Math.max(72, Math.round(vh - hauteurEstimee - 24)),
        left: Math.max(16, Math.round(vw - largeurBulle - 24)),
      };
    }

    const espaceDessous = vh - (r.top + r.height);
    const top =
      espaceDessous >= hauteurEstimee + 20
        ? r.top + r.height + 14
        : Math.max(68, r.top - hauteurEstimee - 14);
    const left = Math.min(Math.max(16, r.left), Math.max(16, vw - largeurBulle - 16));
    return { top: Math.round(top), left: Math.round(left) };
  });

  protected raccourci(event: KeyboardEvent): void {
    if (!this.sim.active()) return;
    if (event.key === "Escape") {
      event.preventDefault();
      void this.sim.terminer();
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      void this.sim.suivant();
    } else if (event.key === "ArrowLeft") {
      event.preventDefault();
      void this.sim.precedent();
    } else if (event.key === " " && !(event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement)) {
      event.preventDefault();
      this.sim.basculerPause();
    }
  }
}
