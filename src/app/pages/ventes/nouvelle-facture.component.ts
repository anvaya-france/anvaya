import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { Router, RouterLink } from "@angular/router";

import { DECIMALES, euros, versUnites } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { AFacturer, ContratAFacturer, DocumentDetail, INFO_TYPE_DOCUMENT } from "../../core/ventes/ventes.model";
import { VentesService } from "../../core/ventes/ventes.service";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";

/**
 * « + Nouveau › Facture » : facturer des bons de livraison validés (même client), un devis accepté ou
 * une commande (quantités, acompte, situation, solde), ou créer une facture libre.
 */
@Component({
  selector: "app-nouvelle-facture",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, FormsModule, RouterLink, IconComponent, PageHeaderComponent],
  template: `
    <a routerLink="/factures" class="mb-3 inline-flex items-center gap-1.5 text-sm font-medium text-zinc-500 hover:text-zinc-800">
      <app-icon name="arrow-left" class="size-4" />
      <ng-container i18n="Lien de retour vers la liste des factures">Factures</ng-container>
    </a>
    <app-page-header
      title="Nouvelle facture"
      i18n-title
      subtitle="Choisissez ce que vous facturez : la facture est créée en brouillon, à vérifier avant de l'émettre."
      i18n-subtitle
    >
      <a routerLink="/factures/nouveau/libre" class="btn btn-secondary" data-facture="libre">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n>Facture libre</ng-container>
      </a>
    </app-page-header>

    @if (chargement()) {
      <p class="text-sm text-zinc-500" data-chargement i18n>Chargement…</p>
    } @else if (a(); as liste) {
      <section class="mb-8" data-facture="bons">
        <div class="mb-3 flex flex-wrap items-end justify-between gap-3">
          <div>
            <h2 class="text-base font-semibold text-zinc-900" i18n>Bons de livraison à facturer</h2>
            <p class="text-sm text-zinc-500" i18n>Bons validés et pas encore facturés ; plusieurs bons d'un même client font une seule facture.</p>
          </div>
          <button type="button" class="btn btn-primary" data-action="facturer-bons" [disabled]="!selection().length || envoi()" (click)="facturerBons()" i18n>
            Facturer la sélection ({{ selection().length // i18n(ph="nombre") }})
          </button>
        </div>
        <div class="card divide-y divide-zinc-100">
          @for (b of liste.bons; track b.id) {
            <label class="flex cursor-pointer items-center gap-3 px-4 py-3 text-sm" [class.opacity-50]="!selectionnable(b.clientId)" [attr.data-bon]="b.numero">
              <input
                type="checkbox"
                class="size-4 accent-brand-600"
                [disabled]="!selectionnable(b.clientId)"
                [checked]="selection().includes(b.id)"
                (change)="basculer(b.id, b.clientId)"
              />
              <span class="font-mono font-medium text-zinc-900">{{ b.numero }}</span>
              <span class="text-zinc-700">{{ b.clientNom }}</span>
              @if (b.commande) {
                <span class="text-xs text-zinc-500" i18n="Commande d'origine d'un bon de livraison, en minuscules">commande {{ b.commande // i18n(ph="numero") }}</span>
              }
              <span class="ml-auto text-zinc-500" i18n="Date et montant hors taxes d'un bon de livraison">{{ b.date | dateApp: "moyenne" // i18n(ph="date") }} · {{ euros(b.totalHt) | currency // i18n(ph="montant") }} HT</span>
            </label>
          } @empty {
            <p class="px-4 py-6 text-center text-sm text-zinc-500" i18n>Aucun bon de livraison à facturer.</p>
          }
        </div>
      </section>

      <section data-facture="contrats">
        <h2 class="text-base font-semibold text-zinc-900" i18n>Devis acceptés et commandes</h2>
        <p class="mb-3 text-sm text-zinc-500" i18n="facture de solde|">Facture des quantités restantes, facture d'acompte, situation de travaux ou solde.</p>
        <ul class="space-y-3">
          @for (c of liste.contrats; track c.id) {
            <li class="card p-4" [attr.data-contrat]="c.numero">
              <div class="flex flex-wrap items-center justify-between gap-3">
                <div class="min-w-0">
                  <p class="font-medium text-zinc-900">
                    <a [routerLink]="[route(c), c.id]" class="font-mono hover:underline">{{ c.numero }}</a>
                    <span class="ml-2">{{ c.clientNom }}</span>
                    @if (c.objet) {
                      <span class="ml-1 text-sm font-normal text-zinc-500">· {{ c.objet }}</span>
                    }
                  </p>
                  <p class="text-xs text-zinc-500">
                    @if (c.type === "devis") {
                      <ng-container i18n="Date et montant toutes taxes comprises d'un devis">Devis du {{ c.date | dateApp: "moyenne" // i18n(ph="date") }} · {{ euros(c.totalTtc) | currency // i18n(ph="montant") }} TTC</ng-container>
                    } @else {
                      <ng-container i18n="Date et montant toutes taxes comprises d'une commande">Commande du {{ c.date | dateApp: "moyenne" // i18n(ph="date") }} · {{ euros(c.totalTtc) | currency // i18n(ph="montant") }} TTC</ng-container>
                    }
                  </p>
                </div>
                <div class="flex flex-wrap gap-2">
                  @if (c.actions.includes("facturer")) {
                    <button type="button" class="btn btn-secondary" data-action="facturer" [disabled]="envoi()" (click)="facturer(c, 'standard')" i18n="Bouton qui crée une facture des quantités restantes">Facture</button>
                  }
                  @if (c.actions.includes("facturer_acompte")) {
                    <button type="button" class="btn btn-secondary" data-action="facturer_acompte" (click)="acompte.set(c.id)" i18n="Bouton qui crée une facture d'acompte">Acompte…</button>
                  }
                  @if (c.actions.includes("facturer_situation")) {
                    <button type="button" class="btn btn-secondary" data-action="facturer_situation" [disabled]="envoi()" (click)="facturer(c, 'situation')" i18n="Bouton qui crée une facture de situation">Situation</button>
                  }
                  @if (c.actions.includes("facturer_solde")) {
                    <button type="button" class="btn btn-secondary" data-action="facturer_solde" [disabled]="envoi()" (click)="facturer(c, 'solde')" i18n="facture de solde|Bouton qui crée une facture de solde">Solde</button>
                  }
                </div>
              </div>
              @if (acompte() === c.id) {
                <form class="mt-3 flex flex-wrap items-end gap-3 border-t border-zinc-100 pt-3" (ngSubmit)="facturerAcompte(c)" data-transition="acompte">
                  <select class="input w-auto" name="mode" [(ngModel)]="acompteMode">
                    <option value="pourcentage">%</option>
                    <option value="montant" i18n="Acompte en euros toutes taxes comprises">€ TTC</option>
                  </select>
                  <input class="input w-32 text-right" inputmode="decimal" name="valeur" [(ngModel)]="acompteValeur" aria-label="Acompte" i18n-aria-label="Valeur de l'acompte" />
                  <button type="submit" class="btn btn-primary" [disabled]="envoi()" i18n>Créer la facture d'acompte</button>
                </form>
              }
            </li>
          } @empty {
            <li class="card px-4 py-6 text-center text-sm text-zinc-500" i18n>Aucun devis accepté ni commande à facturer.</li>
          }
        </ul>
      </section>
    }
  `,
})
export class NouvelleFactureComponent {
  private readonly service = inject(VentesService);
  private readonly router = inject(Router);
  private readonly notifications = inject(NotificationService);

  protected readonly a = signal<AFacturer | null>(null);
  protected readonly chargement = signal(true);
  protected readonly envoi = signal(false);
  protected readonly selection = signal<number[]>([]);
  private readonly clientSelection = signal<number | null>(null);
  protected readonly acompte = signal<number | null>(null);
  protected acompteMode: "pourcentage" | "montant" = "pourcentage";
  protected acompteValeur = "30";
  protected readonly euros = euros;

  protected readonly selectionnable = (client: number) => this.clientSelection() === null || this.clientSelection() === client;
  protected readonly route = (c: ContratAFacturer) => INFO_TYPE_DOCUMENT[c.type].route;
  protected readonly vide = computed(() => !this.a()?.bons.length && !this.a()?.contrats.length);

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    try {
      this.a.set(await this.service.listerAFacturer());
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected basculer(id: number, client: number): void {
    const liste = this.selection().includes(id) ? this.selection().filter((x) => x !== id) : [...this.selection(), id];
    this.selection.set(liste);
    this.clientSelection.set(liste.length ? client : null);
  }

  private async ouvrir(appel: () => Promise<DocumentDetail>, aSaisir: boolean): Promise<void> {
    this.envoi.set(true);
    try {
      const f = await appel();
      this.notifications.succes($localize`Facture créée en brouillon.`);
      await this.router.navigate(aSaisir ? ["/factures", f.id, "modifier"] : ["/factures", f.id]);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected facturerBons(): Promise<void> {
    return this.ouvrir(() => this.service.facturerBons(this.selection()), false);
  }

  protected facturer(c: ContratAFacturer, nature: "standard" | "situation" | "solde"): Promise<void> {
    return this.ouvrir(() => this.service.facturer(c.id, { nature }), nature !== "solde");
  }

  protected facturerAcompte(c: ContratAFacturer): Promise<void> {
    const valeur = versUnites(this.acompteValeur, this.acompteMode === "montant" ? DECIMALES.montant : DECIMALES.pourcentage);
    return this.ouvrir(
      () =>
        this.service.facturer(c.id, {
          nature: "acompte",
          acomptePourcent: this.acompteMode === "pourcentage" ? valeur : null,
          acompteMontantTtc: this.acompteMode === "montant" ? valeur : null,
        }),
      false,
    );
  }
}
