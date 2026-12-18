import { ChangeDetectionStrategy, Component, ElementRef, afterNextRender, input, model, output, signal, viewChild } from "@angular/core";

import { ConfigurationLigne, EtatConfiguration, SaisieConfiguration } from "../../core/configurateur/configurateur.model";
import { IconComponent } from "../icon.component";
import { ConfigurateurComponent } from "./configurateur";
import { RecapitulatifConfigurationComponent } from "./recapitulatif-configuration";

/**
 * Configuration d'une ligne de document (étape C7a), en fenêtre : l'assistant avec le contexte
 * du document (client, liste de prix, date, quantité de la ligne), puis « Appliquer à la ligne »
 * quand la configuration est complète. En lecture seule (ligne reprise d'un autre document) :
 * la copie gardée par la ligne, sans rien recalculer.
 */
@Component({
  selector: "app-configuration-ligne",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [IconComponent, ConfigurateurComponent, RecapitulatifConfigurationComponent],
  template: `
    <dialog
      #dialogue
      class="m-auto h-[94vh] w-[min(1240px,96vw)] max-w-none overflow-hidden rounded-xl border border-zinc-200 bg-zinc-50 p-0 shadow-2xl outline-none backdrop:bg-zinc-950/50"
      aria-labelledby="configuration-ligne-titre"
      data-configuration-ligne
      (cancel)="$event.preventDefault(); fermer.emit()"
    >
      <div class="flex h-full flex-col">
        <header class="flex flex-wrap items-center gap-3 border-b border-zinc-200 bg-white px-5 py-3">
          <app-icon name="settings" class="size-5 text-zinc-500" />
          <h2 id="configuration-ligne-titre" class="min-w-0 truncate font-medium text-zinc-900">
            @if (lectureSeule()) {
              <ng-container i18n="Titre de la fenêtre de configuration d'une ligne, en lecture seule">Configuration : {{ designation() // i18n(ph="designation") }}</ng-container>
            } @else {
              <ng-container i18n="Titre de la fenêtre de configuration d'une ligne">Configurer : {{ designation() // i18n(ph="designation") }}</ng-container>
            }
          </h2>
          <div class="ml-auto flex items-center gap-4">
            <button
              type="button"
              role="switch"
              class="inline-flex items-center gap-2 text-sm text-zinc-700"
              [attr.aria-checked]="modeClient()"
              data-configuration-ligne="mode-client"
              (click)="modeClient.set(!modeClient())"
            >
              <span class="relative inline-flex h-5 w-9 rounded-full transition" [class]="modeClient() ? 'bg-brand-500' : 'bg-zinc-300'">
                <span class="absolute top-0.5 size-4 rounded-full bg-white shadow transition" [class]="modeClient() ? 'left-4.5' : 'left-0.5'"></span>
              </span>
              <ng-container i18n="Interrupteur qui masque les coûts, marges et formules devant le client">Mode client</ng-container>
            </button>
            <button type="button" class="btn-icon p-2" aria-label="Fermer" i18n-aria-label data-configuration-ligne="fermer" (click)="fermer.emit()">
              <app-icon name="x" class="size-5" />
            </button>
          </div>
        </header>
        <div class="min-h-0 flex-1 overflow-y-auto p-5">
          @if (lectureSeule()) {
            @if (copie(); as c) {
              <app-recapitulatif-configuration [configuration]="c" [modeClient]="modeClient()" />
            }
          } @else {
            <app-configurateur
              [articleId]="articleId()"
              [clientId]="clientId()"
              [tarifId]="tarifId()"
              [date]="date()"
              [quantite]="quantite()"
              [saisieInitiale]="saisieInitiale()"
              [etapeInitiale]="saisieInitiale() ? 'recapitulatif' : 'premiere'"
              [(modeClient)]="modeClient"
              (etatChange)="etat.set($event)"
              (preparationChange)="preparation.set($event)"
              (attenteChange)="attente.set($event)"
            />
          }
        </div>
        @if (!lectureSeule()) {
          <footer class="flex flex-wrap items-center justify-end gap-3 border-t border-zinc-200 bg-white px-5 py-3">
            @if (preparation()) {
              <p class="mr-auto text-sm text-zinc-600" data-configuration-ligne="variante-en-cours" i18n>Gardez ou annulez la variante en préparation avant d'appliquer.</p>
            } @else if (etat(); as e) {
              @if (!e.complet) {
                <p class="mr-auto text-sm text-zinc-600" data-configuration-ligne="incomplete">
                  @if (e.blocages[0]; as blocage) {
                    {{ blocage }}
                  } @else {
                    <ng-container i18n>Configuration incomplète : répondez aux questions signalées.</ng-container>
                  }
                </p>
              } @else if (e.prix.surDemande) {
                <p class="mr-auto text-sm text-amber-800" i18n>Prix sur demande : indiquez le prix de la ligne après l'avoir appliquée.</p>
              }
            }
            <button type="button" class="btn btn-secondary" data-configuration-ligne="annuler" (click)="fermer.emit()" i18n="bouton annuler|">Annuler</button>
            <button type="button" class="btn btn-primary" data-configuration-ligne="appliquer" [disabled]="!etat()?.complet || preparation() || attente()" (click)="appliquerEtat()">
              <app-icon name="check" class="size-4" />
              <ng-container i18n="Bouton qui reporte la configuration sur la ligne du document">Appliquer à la ligne</ng-container>
            </button>
          </footer>
        }
      </div>
    </dialog>
  `,
})
export class ConfigurationLigneComponent {
  private readonly dialogue = viewChild.required<ElementRef<HTMLDialogElement>>("dialogue");

  readonly articleId = input.required<number>();
  readonly designation = input("");
  readonly clientId = input<number | null>(null);
  readonly tarifId = input<number | null>(null);
  readonly date = input<string | null>(null);
  /** Millièmes : la quantité de la ligne. */
  readonly quantite = input(1000);
  /** Réponses d'une ligne déjà configurée (rouverte sur le récapitulatif). */
  readonly saisieInitiale = input<SaisieConfiguration | null>(null);
  /** Copie gardée par la ligne (lecture seule). */
  readonly copie = input<ConfigurationLigne | null>(null);
  readonly lectureSeule = input(false);
  readonly modeClient = model(false);
  /** Configuration complète : ses réponses, à préparer pour la ligne. */
  readonly appliquer = output<SaisieConfiguration>();
  readonly fermer = output<void>();

  protected readonly etat = signal<EtatConfiguration | null>(null);
  /** Une variante se prépare dans l'assistant (étape U4). */
  protected readonly preparation = signal(false);
  /** Un changement attend son évaluation : « Appliquer » attend l'état à jour (audit). */
  protected readonly attente = signal(true);

  constructor() {
    afterNextRender(() => this.dialogue().nativeElement.showModal());
  }

  protected appliquerEtat(): void {
    const e = this.etat();
    if (e?.complet && !this.preparation() && !this.attente()) this.appliquer.emit(e.configuration.saisie);
  }
}
