import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, effect, inject, input, signal } from "@angular/core";

import { depuisUnites, versUnites } from "../../core/calcul/calcul";
import { CandidatDetail, PrixPropose } from "../../core/catalogue/catalogue.model";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { enEuros, pourcent } from "../../core/catalogue/calcul-catalogue";
import { ClientsService } from "../../core/clients/clients.service";
import { versErreurApp } from "../../core/commande";

/** Aujourd'hui au format AAAA-MM-JJ (heure locale). */
export function aujourdhui(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/**
 * Simulateur de prix : le prix qu'anvaya proposera sur un devis pour un client,
 * une quantité et une date (règles : docs/prix.md).
 */
@Component({
  selector: "app-simulateur-prix",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [CurrencyPipe],
  template: `
    <section class="card p-6" data-simulateur>
      <h2 class="text-base font-semibold text-zinc-900" i18n>Prix proposé sur un devis</h2>
      <p class="mt-1 text-sm text-zinc-500" i18n>
        Le meilleur prix pour le client : liste de prix, remise client, prix pour tous (promotion, quantité) ou règle de prix.
      </p>
      <div class="mt-4 grid gap-4 sm:grid-cols-3">
        <label class="block">
          <span class="label" i18n>Client</span>
          <select id="simu-client" class="input" (change)="client.set(+$any($event.target).value || null)">
            <option value="" i18n>- Sans client -</option>
            @for (c of clients.clients(); track c.id) {
              <option [value]="c.id">{{ c.nomAffiche }}</option>
            }
          </select>
        </label>
        <label class="block">
          <span class="label" i18n>Quantité</span>
          <input id="simu-qte" class="input text-right" inputmode="decimal" [value]="quantite()" (input)="quantite.set($any($event.target).value)" />
        </label>
        <label class="block">
          <span class="label" i18n>Date</span>
          <input id="simu-date" type="date" class="input" [value]="date()" (change)="date.set($any($event.target).value)" />
        </label>
      </div>
      @if (erreur(); as e) {
        <p class="mt-4 text-sm text-rose-700">{{ e }}</p>
      } @else if (resultat(); as r) {
        <dl class="mt-5 grid gap-4 border-t border-zinc-100 pt-4 sm:grid-cols-4">
          <div>
            <dt class="text-xs text-zinc-500" i18n>Prix unitaire HT</dt>
            <dd class="font-medium text-zinc-900 tabular-nums" data-simulateur="prix">{{ enEuros(r.prixUnitaire) | currency: "EUR" : "symbol" : "1.2-4" }}</dd>
          </div>
          <div>
            <dt class="text-xs text-zinc-500" i18n="remise de prix|Libellé">Remise</dt>
            <dd class="font-medium text-zinc-900 tabular-nums" data-simulateur="remise">{{ r.remise ? pourcent(r.remise) : "-" }}</dd>
          </div>
          <div>
            <dt class="text-xs text-zinc-500" i18n>Prix net HT</dt>
            <dd class="font-semibold text-zinc-900 tabular-nums" data-simulateur="net">
              @if (r.surDemande) {
                <ng-container i18n="Prix sur demande">Sur demande</ng-container>
              } @else {
                {{ enEuros(r.prixNet) | currency: "EUR" : "symbol" : "1.2-4" }}
              }
            </dd>
          </div>
          <div>
            <dt class="text-xs text-zinc-500" i18n="Origine du prix proposé">Origine</dt>
            <dd class="font-medium text-brand-800" data-simulateur="origine">{{ r.libelle }}</dd>
          </div>
        </dl>
        @if (offerts()) {
          <p class="mt-3 text-sm text-zinc-600" data-simulateur="offerts" i18n="Unités offertes par une règle de prix">
            {nombreOfferts(), plural, =1 {+ {{ offerts() // i18n(ph="quantite") }} offert, sur une ligne à 0 €.} other {+ {{ offerts() // i18n(ph="quantite") }} offerts, sur une ligne à 0 €.}}
          </p>
        }
        @if (eco()) {
          <p class="mt-3 text-sm text-zinc-600" data-simulateur="eco" i18n="remise de prix|Éco-contribution ajoutée au prix">
            + éco-contribution {{ enEuros(eco()) | currency: "EUR" : "symbol" : "1.2-4" // i18n(ph="montant") }} HT par unité, sur une ligne à part (sans remise).
          </p>
        }
        @if (candidats().length > 1 || regles().length) {
          <details class="mt-4 rounded-lg border border-zinc-200 px-4 py-3" data-simulateur="pourquoi">
            <summary class="cursor-pointer text-sm font-medium text-zinc-700" i18n>Pourquoi ce prix ?</summary>
            <p class="mt-2 text-xs text-zinc-500" i18n="remise de prix|Explication du choix du prix">Chaque prix possible est comparé : le moins cher l'emporte, les remises ne s'ajoutent jamais.</p>
            <ul class="mt-2 divide-y divide-zinc-100 text-sm">
              @for (c of candidats(); track $index) {
                <li class="flex items-center justify-between gap-4 py-1.5" [class.font-semibold]="c.retenu" [attr.data-candidat]="c.retenu ? 'retenu' : 'autre'">
                  <span>{{ c.retenu ? "✓ " : "" }}{{ c.libelle }}</span>
                  <span class="tabular-nums">
                    {{ enEuros(c.prixNet) | currency: "EUR" : "symbol" : "1.2-4" }}
                    @if (c.remise) {
                      <span class="text-xs font-normal text-zinc-500">({{ enEuros(c.prixUnitaire) | currency: "EUR" : "symbol" : "1.2-4" }} − {{ pourcent(c.remise) }})</span>
                    }
                  </span>
                </li>
              }
            </ul>
            @if (regles().length) {
              <p class="mt-2 text-xs text-zinc-500" data-simulateur="regles" i18n>Règles de prix appliquées : {{ regles().join(", ") // i18n(ph="regles") }}</p>
            }
          </details>
        }
      }
    </section>
  `,
})
export class SimulateurPrixComponent {
  private readonly catalogue = inject(CatalogueService);
  protected readonly clients = inject(ClientsService);

  readonly articleId = input.required<number>();
  /** Change pour recalculer (ex. après une modification de l'article). */
  readonly version = input<unknown>(null);

  protected readonly client = signal<number | null>(null);
  protected readonly quantite = signal("1");
  protected readonly date = signal(aujourdhui());
  protected readonly resultat = signal<PrixPropose | null>(null);
  protected readonly candidats = signal<CandidatDetail[]>([]);
  protected readonly regles = signal<string[]>([]);
  protected readonly eco = signal(0);
  protected readonly offerts = signal("");
  /** Unités offertes (nombre), pour l'accord de « offert ». */
  protected readonly nombreOfferts = signal(0);
  protected readonly erreur = signal<string | null>(null);
  protected readonly enEuros = enEuros;
  protected readonly pourcent = pourcent;

  constructor() {
    if (this.clients.clients().length === 0) void this.clients.charger();
    effect(() => {
      const quantite = versUnites(this.quantite(), 3);
      const article = this.articleId();
      const contexte = { clientId: this.client(), tarifId: null, date: this.date() || null };
      this.version();
      if (quantite === null || quantite <= 0) {
        this.erreur.set($localize`Quantité invalide.`);
        return;
      }
      void this.catalogue
        .detaillerPrix(article, contexte, quantite)
        .then((d) => {
          this.resultat.set(d.propose);
          this.candidats.set(d.candidats);
          this.regles.set(d.regles);
          this.eco.set(d.ecoContribution ?? 0);
          this.offerts.set(d.quantiteOfferte ? depuisUnites(d.quantiteOfferte, 3) : "");
          this.nombreOfferts.set((d.quantiteOfferte ?? 0) / 1000);
          this.erreur.set(null);
        })
        .catch((e) => this.erreur.set(versErreurApp(e).message));
    });
  }
}
