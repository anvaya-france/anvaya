import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { ClientsService } from "../../core/clients/clients.service";
import { nombreSaisi } from "../../core/configurateur/configurateur.logique";
import { EtatConfiguration } from "../../core/configurateur/configurateur.model";
import { ConfigurateurComponent } from "../../shared/configurateur/configurateur";
import { IconComponent } from "../../shared/icon.component";

/**
 * Essai d'un produit configurable (`/bibliotheque/:id/configurer`, étape C6) : client,
 * quantité et date du devis, puis l'assistant. Rien n'est enregistré : sur un document, c'est
 * la ligne qui configure (étape C7a, « Configurer »).
 */
@Component({
  selector: "app-essai-configuration",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, ConfigurateurComponent],
  template: `
    <div class="mb-5 flex flex-wrap items-end justify-between gap-4" data-non-imprime>
      <div>
        <a [routerLink]="['/bibliotheque', articleId()]" class="mb-2 inline-flex items-center gap-1.5 text-sm font-medium text-zinc-500 hover:text-zinc-800">
          <app-icon name="arrow-left" class="size-4" />
          @if (etat()?.article?.designation; as designation) {
            {{ designation }}
          } @else {
            <ng-container i18n="Lien de retour vers la fiche de l'article">Article</ng-container>
          }
        </a>
        <h1 class="text-2xl font-semibold text-zinc-900" data-configurateur="titre" i18n="Titre de l'essai d'un produit configurable, suivi de sa désignation">Configurer {{ etat()?.article?.designation ?? "" // i18n(ph="designation") }}</h1>
        <p class="mt-1 text-sm text-zinc-500" i18n>Essai : rien n'est enregistré. Les devis configurés arrivent à l'étape suivante.</p>
      </div>
      <div class="flex flex-wrap items-end gap-3">
        <label class="block text-sm">
          <span class="font-medium text-zinc-700" i18n="Client du devis essayé">Client</span>
          <select id="essai-client" class="input mt-1 w-56" (change)="clientId.set(+$any($event.target).value || null)">
            <option value="" i18n>- Sans client -</option>
            @for (c of clients.clients(); track c.id) {
              <option [value]="c.id">{{ c.nomAffiche }}</option>
            }
          </select>
        </label>
        <label class="block text-sm">
          <span class="font-medium text-zinc-700" i18n>Quantité</span>
          <input id="essai-quantite" class="input mt-1 w-24 text-right" inputmode="decimal" value="1" (input)="changerQuantite($any($event.target).value)" />
        </label>
        <label class="block text-sm">
          <span class="font-medium text-zinc-700" i18n="Date du devis essayé">Date</span>
          <input id="essai-date" type="date" class="input mt-1 w-40" (change)="date.set($any($event.target).value || null)" />
        </label>
        <button
          type="button"
          role="switch"
          class="mb-1 inline-flex items-center gap-2 text-sm font-medium text-zinc-700"
          [attr.aria-checked]="modeClient()"
          data-configurateur="mode-client"
          (click)="modeClient.set(!modeClient())"
        >
          <span class="relative inline-flex h-6 w-11 rounded-full transition" [class]="modeClient() ? 'bg-brand-500' : 'bg-zinc-300'">
            <span class="absolute top-0.5 size-5 rounded-full bg-white shadow transition" [class]="modeClient() ? 'left-5.5' : 'left-0.5'"></span>
          </span>
          <ng-container i18n="Interrupteur qui masque les coûts, marges et formules devant le client">Mode client</ng-container>
        </button>
      </div>
    </div>
    <app-configurateur
      [articleId]="articleId()"
      [clientId]="clientId()"
      [quantite]="quantite()"
      [date]="date()"
      [(modeClient)]="modeClient"
      (etatChange)="etat.set($event)"
    />
  `,
})
export class EssaiConfigurationComponent {
  private readonly route = inject(ActivatedRoute);
  protected readonly clients = inject(ClientsService);

  protected readonly articleId = toSignal(this.route.paramMap.pipe(map((p) => Number(p.get("id")))), { requireSync: true });
  protected readonly clientId = signal<number | null>(null);
  protected readonly quantite = signal(1000);
  protected readonly date = signal<string | null>(null);
  protected readonly modeClient = signal(false);
  protected readonly etat = signal<EtatConfiguration | null>(null);

  constructor() {
    if (this.clients.clients().length === 0) void this.clients.charger();
  }

  protected changerQuantite(texte: string): void {
    const n = nombreSaisi(texte);
    if (n !== null && n > 0) this.quantite.set(Math.round(n * 1000));
  }
}
