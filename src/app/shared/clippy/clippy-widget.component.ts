import { ChangeDetectionStrategy, Component, ElementRef, computed, effect, inject, signal, viewChild } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { Router, RouterLink } from "@angular/router";

import { ClippyService } from "../../core/clippy/clippy.service";
import { selonNombre } from "../../core/i18n/pluriel";
import { modaleActive } from "../../core/clippy/observateur";
import { ClippySimulationService } from "../../core/clippy/simulation.service";
import { ClippyAvatarComponent, HumeurClippy } from "./clippy-avatar.component";
import { ClippyMarkdownPipe } from "./format-markdown.pipe";

/**
 * Mascotte flottante et panneau de discussion moderne de Clippy :
 * - Connecté à Google Gemini (avec mode hors-ligne intégré sans clé API)
 * - Suggestions contextuelles selon l'écran actif, Markdown sécurisé, Copier, Arrêter,
 *   détection temps réel des erreurs sur la mascotte et persistance de session.
 * Raccourcis : F1 ou Ctrl+Shift+C pour ouvrir/fermer.
 */
@Component({
  selector: "app-clippy-widget",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [FormsModule, RouterLink, ClippyAvatarComponent, ClippyMarkdownPipe],
  host: {
    "(window:keydown)": "raccourci($event)",
  },
  styles: `
    @keyframes clippy-panel-in {
      from {
        opacity: 0;
        transform: translateY(10px) scale(0.97);
      }
      to {
        opacity: 1;
        transform: translateY(0) scale(1);
      }
    }
    .clippy-panel {
      animation: clippy-panel-in 180ms cubic-bezier(0.16, 1, 0.3, 1);
      transform-origin: bottom right;
    }
    @media (prefers-reduced-motion: reduce) {
      .clippy-panel {
        animation: none;
      }
    }
  `,
  template: `
    @if (!simulation.active()) {
      <div class="fixed right-5 bottom-5 z-40 flex flex-col items-end gap-3" data-non-imprime>
        @if (clippy.ouvert()) {
          <section
            class="clippy-panel flex h-[36rem] w-[min(26.5rem,calc(100vw-2.5rem))] flex-col overflow-hidden rounded-2xl border border-zinc-200/90 bg-white shadow-[0_24px_60px_-15px_rgba(15,23,42,0.22),0_0_0_1px_rgba(15,23,42,0.03)]"
            aria-label="Assistant Clippy"
            i18n-aria-label
            data-clippy="panneau"
          >
            <!-- Liseré supérieur signature ANVAYA® (indigo → bleu → cyan) -->
            <div class="h-0.5 w-full shrink-0 bg-gradient-to-r from-indigo-600 via-blue-600 to-cyan-500" aria-hidden="true"></div>

            <!-- En-tête moderne avec la mascotte bleue Clippy -->
            <header class="flex items-center gap-3 border-b border-zinc-200/80 bg-white/95 px-4 py-3 backdrop-blur-sm">
              <div class="relative flex size-10 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br from-blue-50 to-indigo-50 p-1 ring-1 ring-blue-200/70">
                <app-clippy-avatar variante="mascotte" [humeur]="humeur()" class="block size-full" />
                <span
                  class="absolute -right-0.5 -bottom-0.5 size-2.5 rounded-full ring-2 ring-white"
                  [class]="
                    clippy.erreursEcran().length > 0
                      ? 'bg-rose-500'
                      : clippy.parametres().cleEnregistree
                        ? 'bg-emerald-500'
                        : 'bg-sky-500'
                  "
                  aria-hidden="true"
                ></span>
              </div>

              <div class="min-w-0 flex-1 leading-tight">
                <div class="flex items-center gap-2">
                  <p class="text-sm font-semibold tracking-tight text-zinc-900">Clippy</p>
                  <span
                    class="rounded-full px-2 py-0.5 text-[10px] font-semibold ring-1"
                    [class]="
                      clippy.parametres().cleEnregistree
                        ? 'bg-blue-50 text-blue-700 ring-blue-200/70'
                        : 'bg-sky-50 text-sky-700 ring-sky-200/70'
                    "
                  >
                    @if (clippy.parametres().cleEnregistree) {
                      <ng-container i18n>Agent IA</ng-container>
                    } @else {
                      <ng-container i18n>Hors-ligne</ng-container>
                    }
                  </span>
                </div>
                <p class="mt-0.5 truncate text-[11.5px] text-zinc-500">
                  @if (clippy.parametres().cleEnregistree) {
                    <ng-container i18n>{{ clippy.parametres().modele // i18n(ph="modele") }} · Écran en direct</ng-container>
                  } @else {
                    <ng-container i18n>Aide locale active · Gemini optionnel</ng-container>
                  }
                </p>
              </div>

              <div class="flex items-center gap-0.5">
                <a
                  routerLink="/parametres/assistant"
                  (click)="clippy.fermer()"
                  class="rounded-lg p-1.5 text-zinc-400 transition-colors hover:bg-zinc-100 hover:text-zinc-700"
                  title="Réglages de Clippy (clé API Gemini)"
                  i18n-title
                  aria-label="Réglages de Clippy"
                  i18n-aria-label
                >
                  <svg viewBox="0 0 24 24" class="size-4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <circle cx="12" cy="12" r="3" />
                    <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z" />
                  </svg>
                </a>
                <button
                  type="button"
                  class="rounded-lg p-1.5 text-zinc-400 transition-colors hover:bg-zinc-100 hover:text-zinc-700"
                  (click)="clippy.reinitialiserConversation()"
                  title="Nouvelle conversation"
                  i18n-title
                  aria-label="Nouvelle conversation"
                  i18n-aria-label
                >
                  <svg viewBox="0 0 24 24" class="size-4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
                    <path d="M3 3v5h5" />
                  </svg>
                </button>
                <button
                  type="button"
                  class="rounded-lg p-1.5 text-zinc-400 transition-colors hover:bg-zinc-100 hover:text-zinc-700"
                  (click)="clippy.fermer()"
                  title="Fermer (Échap)"
                  i18n-title
                  aria-label="Fermer Clippy"
                  i18n-aria-label
                >
                  <svg viewBox="0 0 24 24" class="size-4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="M18 6 6 18M6 6l12 12" />
                  </svg>
                </button>
              </div>
            </header>

            <!-- Fil des messages -->
            <div
              #fil
              class="sidebar-scroll flex-1 space-y-3.5 overflow-y-auto bg-gradient-to-b from-slate-50/90 via-zinc-50/40 to-white p-4 text-[13.5px]"
              role="log"
              aria-live="polite"
              aria-label="Conversation avec Clippy"
              i18n-aria-label
              (click)="clicFil($event)"
            >
              @if (!clippy.parametres().cleEnregistree) {
                <div class="rounded-xl border border-sky-200/90 bg-sky-50/75 p-3 text-xs text-sky-950 shadow-2xs">
                  <p class="font-semibold" i18n>Mode hors-ligne actif</p>
                  <p class="mt-0.5 leading-relaxed text-sky-800" i18n>
                    Vous pouvez déjà poser vos questions ou utiliser les suggestions ci-dessous. Pour le guidage interactif complet, ajoutez une clé Gemini dans
                    <a routerLink="/parametres/assistant" (click)="clippy.fermer()" class="font-semibold text-sky-950 underline decoration-sky-400 underline-offset-2 hover:text-blue-700">
                      Préférences › Assistant (Clippy)
                    </a>.
                  </p>
                </div>
              }

              <!-- Mode Docteur des erreurs (disponible même hors-ligne !) -->
              @if (clippy.erreursEcran().length > 0) {
                <div
                  class="flex items-center justify-between gap-2.5 rounded-xl border border-rose-200/90 bg-rose-50/90 p-3 text-xs text-rose-900 shadow-2xs"
                  data-clippy="docteur"
                >
                  <div class="flex min-w-0 items-center gap-2">
                    <span class="flex size-6 shrink-0 items-center justify-center rounded-lg bg-rose-100 text-rose-600">
                      <svg viewBox="0 0 24 24" class="size-3.5" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                        <circle cx="12" cy="12" r="10" />
                        <path d="M12 8v4M12 16h.01" />
                      </svg>
                    </span>
                    <p class="font-medium" i18n>
                      {clippy.erreursEcran().length, plural, one {{{ clippy.erreursEcran().length // i18n(ph="nombre") }} alerte sur cet écran} other {{{ clippy.erreursEcran().length // i18n(ph="nombre") }} alertes sur cet écran}}
                    </p>
                  </div>
                  <button
                    type="button"
                    class="shrink-0 rounded-lg bg-rose-600 px-2.5 py-1.5 text-[11.5px] font-semibold text-white shadow-2xs transition-colors hover:bg-rose-700 disabled:opacity-50"
                    [disabled]="clippy.chargement()"
                    (click)="clippy.diagnostiquerErreurs()"
                    i18n
                  >
                    Pourquoi ça bloque ?
                  </button>
                </div>
              }

              @for (m of clippy.messages(); track m.id) {
                @if (m.role === "user") {
                  <div class="flex justify-end">
                    <div class="max-w-[85%] rounded-2xl rounded-tr-sm bg-gradient-to-br from-blue-600 to-indigo-600 px-3.5 py-2.5 leading-relaxed whitespace-pre-line text-white shadow-xs">
                      {{ m.texte }}
                    </div>
                  </div>
                } @else {
                  <div class="group/msg flex items-start gap-2">
                    <span class="mt-0.5 flex size-7 shrink-0 items-center justify-center rounded-lg bg-blue-50/90 p-0.5 ring-1 ring-blue-100">
                      <app-clippy-avatar variante="mascotte" [humeur]="m.erreur ? 'alert' : 'idle'" class="block size-full" />
                    </span>
                    <div class="flex min-w-0 flex-1 flex-col items-start">
                      <div
                        class="max-w-[96%] rounded-2xl rounded-tl-sm px-3.5 py-2.5 shadow-2xs"
                        [class]="
                          m.erreur
                            ? 'border border-rose-200 bg-rose-50/90 text-rose-800'
                            : 'border border-zinc-200/80 bg-white text-zinc-800'
                        "
                        [innerHTML]="m.texte | clippyMarkdown"
                      ></div>
                      <div class="mt-1 flex flex-wrap items-center gap-2">
                        @if (m.plan; as plan) {
                          <button
                            type="button"
                            class="inline-flex items-center gap-1.5 rounded-lg border border-blue-200 bg-blue-50/90 px-2.5 py-1 text-xs font-semibold text-blue-700 transition-colors hover:border-blue-300 hover:bg-blue-100/80"
                            (click)="clippy.lancerPlan(plan, m.questionOrigine || plan.titre)"
                          >
                            <svg viewBox="0 0 24 24" class="size-3.5 fill-current" aria-hidden="true">
                              <path d="M8 5.14v14l11-7-11-7Z" />
                            </svg>
                            <ng-container i18n>Rejouer : {{ plan.titre // i18n(ph="titre") }}</ng-container>
                          </button>
                        }
                        @if (m.id !== "bienvenue" && !m.erreur) {
                          <button
                            type="button"
                            class="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[11px] text-zinc-400 opacity-0 transition-opacity group-hover/msg:opacity-100 hover:bg-zinc-100 hover:text-zinc-700 focus-visible:opacity-100"
                            (click)="copier(m.id, m.texte)"
                            [attr.aria-label]="copieId() === m.id ? textes.copie : textes.copierReponse"
                          >
                            @if (copieId() === m.id) {
                              <ng-container i18n>Copié ✓</ng-container>
                            } @else {
                              <ng-container i18n>Copier</ng-container>
                            }
                          </button>
                        }
                        @if (m.horsLigne) {
                          <span class="rounded bg-sky-50 px-1.5 py-0.5 text-[10px] font-medium text-sky-700" i18n>Aide locale</span>
                        }
                      </div>
                    </div>
                  </div>
                }
              }

              @if (clippy.chargement()) {
                <div class="flex items-start gap-2">
                  <span class="mt-0.5 flex size-7 shrink-0 items-center justify-center rounded-lg bg-blue-50/90 p-0.5 ring-1 ring-blue-100">
                    <app-clippy-avatar variante="mascotte" humeur="thinking" class="block size-full" />
                  </span>
                  <div class="inline-flex items-center gap-2.5 rounded-2xl rounded-tl-sm border border-zinc-200/80 bg-white px-3.5 py-2.5 text-xs text-zinc-500 shadow-2xs">
                    <span class="flex gap-1" aria-hidden="true">
                      <span class="size-1.5 animate-bounce rounded-full bg-blue-500 [animation-delay:-0.2s]"></span>
                      <span class="size-1.5 animate-bounce rounded-full bg-blue-500 [animation-delay:-0.1s]"></span>
                      <span class="size-1.5 animate-bounce rounded-full bg-blue-500"></span>
                    </span>
                    <span i18n>Clippy observe l'écran…</span>
                    <button
                      type="button"
                      class="rounded-md bg-zinc-100 px-2 py-0.5 text-[11px] font-medium text-zinc-600 hover:bg-rose-50 hover:text-rose-700"
                      (click)="clippy.annulerRequete()"
                      data-clippy="annuler"
                      i18n
                    >
                      Arrêter
                    </button>
                  </div>
                </div>
              }

              <!-- Suggestions contextuelles selon l'écran ouvert -->
              @if (clippy.messages().length <= 1) {
                <div class="pt-1" data-clippy="suggestions">
                  <p class="mb-2 text-[10.5px] font-semibold tracking-wider text-zinc-400 uppercase" i18n>Suggestions pour cet écran</p>
                  <div class="grid gap-1.5">
                    @for (q of clippy.suggestions(); track q) {
                      <button
                        type="button"
                        class="group flex items-center justify-between gap-2 rounded-xl border border-zinc-200/85 bg-white px-3 py-2 text-left text-xs font-medium text-zinc-700 shadow-2xs transition-all hover:border-blue-300 hover:bg-blue-50/50 hover:text-blue-900 disabled:opacity-50"
                        [disabled]="clippy.chargement()"
                        (click)="poserSuggestion(q)"
                      >
                        <span class="leading-snug">{{ q }}</span>
                        <svg viewBox="0 0 24 24" class="size-3.5 shrink-0 text-zinc-300 transition-transform group-hover:translate-x-0.5 group-hover:text-blue-600" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                          <path d="m9 18 6-6-6-6" />
                        </svg>
                      </button>
                    }
                  </div>
                </div>
              }
            </div>

            <!-- Zone de saisie multi-lignes moderne -->
            <form class="border-t border-zinc-200/80 bg-white px-3.5 pt-3 pb-2.5" (ngSubmit)="soumettre()">
              <div class="flex items-end gap-1.5 rounded-xl border border-zinc-200/90 bg-zinc-50/80 p-1.5 pl-3 transition-all focus-within:border-blue-500 focus-within:bg-white focus-within:ring-2 focus-within:ring-blue-500/15">
                <textarea
                  rows="1"
                  class="max-h-24 min-w-0 flex-1 resize-none bg-transparent py-1 text-[13.5px] leading-snug text-zinc-900 placeholder:text-zinc-400 focus:outline-none disabled:opacity-50"
                  name="question"
                  [(ngModel)]="saisie"
                  placeholder="Demandez une démonstration ou de l'aide…"
                  i18n-placeholder
                  [disabled]="clippy.chargement()"
                  autocomplete="off"
                  data-clippy="saisie"
                  (keydown)="clavierSaisie($event)"
                ></textarea>
                <button
                  type="submit"
                  class="flex size-8 shrink-0 items-center justify-center rounded-lg bg-gradient-to-br from-blue-600 to-indigo-600 text-white shadow-xs transition-all hover:from-blue-500 hover:to-indigo-500 active:scale-95 disabled:cursor-not-allowed disabled:opacity-35"
                  [disabled]="clippy.chargement() || !saisie().trim()"
                  aria-label="Envoyer"
                  i18n-aria-label
                  data-clippy="envoyer"
                >
                  <svg viewBox="0 0 24 24" class="size-4" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="m22 2-7 20-4-9-9-4Z" />
                    <path d="M22 2 11 13" />
                  </svg>
                </button>
              </div>
              <p class="mt-1.5 text-center text-[10.5px] text-zinc-400" i18n>
                Entrée envoyer · Maj+Entrée ligne · <kbd class="font-mono">F1</kbd> ouvrir / fermer
              </p>
            </form>
          </section>
        }

        <button
          type="button"
          class="group relative flex h-24 w-20 cursor-pointer items-center justify-center rounded-2xl bg-transparent p-0 transition-transform duration-200 hover:-translate-y-1 hover:scale-105 active:scale-95 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-blue-600"
          (click)="clippy.basculer()"
          [attr.aria-expanded]="clippy.ouvert()"
          [attr.aria-label]="clippy.ouvert() ? textes.fermer : textes.ouvrir"
          title="Clippy - Besoin d'aide ? (F1 ou Ctrl+Shift+C)"
          i18n-title
          data-clippy="bouton"
        >
          <!-- Petite bulle moderne au survol / focus -->
          <span
            class="pointer-events-none absolute right-full bottom-5 mr-2 translate-x-1 whitespace-nowrap rounded-xl border border-blue-200/80 bg-white px-2.5 py-1 text-xs font-medium text-zinc-800 opacity-0 shadow-lg transition-all duration-150 group-hover:translate-x-0 group-hover:opacity-100 group-focus-visible:opacity-100"
          >
            @if (clippy.ouvert()) {
              <ng-container i18n>Fermer Clippy</ng-container>
            } @else {
              <ng-container i18n>Besoin d'aide ?</ng-container>
            }
            <kbd class="ml-1 rounded border border-zinc-200 bg-zinc-50 px-1 py-0.5 font-mono text-[10px] text-zinc-500">F1</kbd>
          </span>

          <!-- La mascotte Clippy elle-même fait office de bouton -->
          <app-clippy-avatar variante="mascotte" [humeur]="humeur()" class="block size-full" />

          <!-- Pastille d'alerte temps réel si le Docteur des erreurs repère un blocage -->
          @if (clippy.erreursEcran().length > 0 && !clippy.ouvert()) {
            <span
              class="absolute top-1 right-1 flex size-5 items-center justify-center rounded-full bg-rose-600 text-[10px] font-bold text-white shadow ring-2 ring-white"
              [attr.aria-label]="libelleAlertes(clippy.erreursEcran().length)"
            >
              {{ clippy.erreursEcran().length }}
            </span>
          }
        </button>
      </div>
    }
  `,
})
export class ClippyWidgetComponent {
  protected readonly clippy = inject(ClippyService);
  private readonly router = inject(Router);
  protected readonly simulation = inject(ClippySimulationService);
  protected readonly saisie = signal("");
  protected readonly copieId = signal<string | null>(null);
  private readonly fil = viewChild<ElementRef<HTMLElement>>("fil");

  protected readonly textes = {
    copie: $localize`Copié`,
    copierReponse: $localize`Copier la réponse`,
    fermer: $localize`Fermer Clippy`,
    ouvrir: $localize`Ouvrir Clippy (F1 ou Ctrl+Shift+C)`,
  };

  protected libelleAlertes(n: number): string {
    return selonNombre(n, {
      one: $localize`${n}:nombre: alerte sur cet écran`,
      other: $localize`${n}:nombre: alertes sur cet écran`,
    });
  }

  protected readonly humeur = computed<HumeurClippy>(() => {
    if (this.clippy.chargement()) return "thinking";
    if (this.clippy.erreursEcran().length > 0) return "alert";
    return "idle";
  });

  constructor() {
    effect(() => {
      this.clippy.messages();
      this.clippy.chargement();
      const el = this.fil()?.nativeElement;
      if (el) {
        queueMicrotask(() => {
          el.scrollTop = el.scrollHeight;
        });
      }
    });
  }

  protected raccourci(event: KeyboardEvent): void {
    if (this.simulation.active()) return;
    const estF1 = event.key === "F1";
    const estCtrlShiftC = event.ctrlKey && event.shiftKey && event.key.toLowerCase() === "c";
    if (estF1 || estCtrlShiftC) {
      event.preventDefault();
      this.clippy.basculer();
    } else if (event.key === "Escape" && this.clippy.ouvert() && !modaleActive()) {
      // Avec une boîte de dialogue ouverte dans la page, Échap ferme seulement celle-ci.
      this.clippy.fermer();
    }
  }

  /** Une route citée dans une réponse (`/factures/nouveau`) ouvre l'écran. */
  protected clicFil(event: MouseEvent): void {
    const lien = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-clippy-route]");
    const route = lien?.getAttribute("data-clippy-route");
    if (!route) return;
    event.preventDefault();
    this.clippy.fermer();
    void this.router.navigateByUrl(route);
  }

  protected clavierSaisie(event: KeyboardEvent): void {
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      void this.soumettre();
    }
  }

  protected async poserSuggestion(question: string): Promise<void> {
    await this.clippy.envoyer(question);
  }

  protected async soumettre(): Promise<void> {
    const q = this.saisie().trim();
    if (!q) return;
    this.saisie.set("");
    await this.clippy.envoyer(q);
  }

  protected async copier(id: string, texte: string): Promise<void> {
    try {
      if (typeof navigator !== "undefined" && navigator.clipboard) {
        await navigator.clipboard.writeText(texte);
      }
      this.copieId.set(id);
      setTimeout(() => {
        if (this.copieId() === id) this.copieId.set(null);
      }, 1500);
    } catch {
      // ignore clipboard denial
    }
  }
}
