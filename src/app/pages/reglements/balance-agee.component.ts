import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import type { Apercu } from "../../core/impression/impression.service";
import { jourIso } from "../../core/reglements/reglements.logique";
import { BalanceAgee, LigneBalanceAgee } from "../../core/reglements/reglements.model";
import { ReglementsService } from "../../core/reglements/reglements.service";
import { IconComponent } from "../../shared/icon.component";
import { ApercuPdfComponent } from "../../shared/impression/apercu-pdf";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";

/**
 * Comptabilité › Balance âgée (OpenConcerto `accounting.client.balance`) : à une date, le reste dû
 * de chaque client par ancienneté du retard (non échu, 1–30, 31–60, 61–90, plus de 90 jours),
 * ses crédits libres et le solde. La date peut être passée (situation reconstituée) ou à venir.
 */
@Component({
  selector: "app-balance-agee",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [CurrencyPipe, RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective, ApercuPdfComponent],
  template: `
    <app-page-header title="Balance âgée" subtitle="Reste dû des clients par ancienneté du retard, à une date.">
      <label class="flex items-center gap-2 text-sm text-zinc-600">
        Au
        <input type="date" class="input w-auto" data-champ="au" [value]="au()" (change)="changerAu($any($event.target).value)" />
      </label>
      <button type="button" class="btn btn-secondary" data-action="apercu-balance" [disabled]="!balance()" (click)="ouvrirApercu()">
        <app-icon name="printer" class="size-4" />
        Aperçu et impression
      </button>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    @if (balance(); as b) {
      <dl class="mb-6 grid gap-4 sm:grid-cols-3 lg:grid-cols-6" data-balance="totaux">
        @for (t of tranches; track t.id) {
          <div class="card p-4">
            <dt class="text-xs text-zinc-500">{{ t.libelle }}</dt>
            <dd class="mt-1 text-lg font-semibold tabular-nums" [class.text-rose-700]="t.retard && t.valeur(b.total) > 0" [attr.data-total]="t.id">
              {{ euros(t.valeur(b.total)) | currency }}
            </dd>
          </div>
        }
        <div class="card p-4">
          <dt class="text-xs text-zinc-500">Solde (crédits déduits)</dt>
          <dd class="mt-1 text-lg font-semibold tabular-nums" data-total="solde">{{ euros(b.total.solde) | currency }}</dd>
        </div>
      </dl>
    }
    <app-liste
      cle="balance-agee"
      [titreExport]="'Balance âgée au ' + au().split('-').reverse().join('/')"
      placeholderRecherche="Client, code…"
      [colonnes]="colonnes"
      [lignes]="balance()?.lignes ?? []"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appCellule="client" let-l>
        <a [routerLink]="['/clients', l.clientId]" [queryParams]="{ onglet: 'compte' }" class="font-medium text-zinc-900 hover:underline" (click)="$event.stopPropagation()">{{ l.clientNom }}</a>
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-emerald-50 text-emerald-600">
            <app-icon name="check-circle" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900">Aucun client ne doit ni n'a de crédit à cette date</p>
        </div>
      </ng-template>
    </app-liste>
    @if (apercu(); as c) {
      <app-apercu-pdf [chargeur]="c" [enregistrable]="true" (fermer)="apercu.set(null)" />
    }
  `,
})
export class BalanceAgeeComponent {
  private readonly service = inject(ReglementsService);
  private readonly router = inject(Router);

  protected readonly au = signal(jourIso());
  protected readonly balance = signal<BalanceAgee | null>(null);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly apercu = signal<(() => Promise<Apercu>) | null>(null);
  protected readonly cle = (l: LigneBalanceAgee) => l.clientId;
  protected readonly euros = euros;

  protected readonly tranches: { id: string; libelle: string; retard: boolean; valeur: (l: LigneBalanceAgee) => number }[] = [
    { id: "non-echu", libelle: "Non échu", retard: false, valeur: (l) => l.nonEchu },
    { id: "1-30", libelle: "1 à 30 jours", retard: true, valeur: (l) => l.de1a30 },
    { id: "31-60", libelle: "31 à 60 jours", retard: true, valeur: (l) => l.de31a60 },
    { id: "61-90", libelle: "61 à 90 jours", retard: true, valeur: (l) => l.de61a90 },
    { id: "plus-90", libelle: "Plus de 90 jours", retard: true, valeur: (l) => l.plus90 },
  ];

  protected readonly colonnes: ColonneListe<LigneBalanceAgee>[] = [
    { id: "code", libelle: "Code", valeur: (l) => l.clientCode, largeur: "w-28" },
    { id: "client", libelle: "Client", valeur: (l) => l.clientNom, masquable: false },
    { id: "nonEchu", libelle: "Non échu", type: "montant", valeur: (l) => euros(l.nonEchu), total: true, largeur: "w-32" },
    { id: "de1a30", libelle: "1 à 30 j", type: "montant", valeur: (l) => euros(l.de1a30), total: true, largeur: "w-32" },
    { id: "de31a60", libelle: "31 à 60 j", type: "montant", valeur: (l) => euros(l.de31a60), total: true, largeur: "w-32" },
    { id: "de61a90", libelle: "61 à 90 j", type: "montant", valeur: (l) => euros(l.de61a90), total: true, largeur: "w-32" },
    { id: "plus90", libelle: "Plus de 90 j", type: "montant", valeur: (l) => euros(l.plus90), total: true, largeur: "w-32" },
    { id: "du", libelle: "Total dû", type: "montant", valeur: (l) => euros(l.du), total: true, largeur: "w-32" },
    { id: "credits", libelle: "Crédits", type: "montant", valeur: (l) => euros(l.credits), total: true, largeur: "w-28" },
    { id: "solde", libelle: "Solde", type: "montant", valeur: (l) => euros(l.solde), total: true, largeur: "w-32", masquable: false },
  ];

  protected readonly filtres: FiltreRapide<LigneBalanceAgee>[] = [
    { id: "tous", libelle: "Tous", filtre: () => true },
    { id: "en_retard", libelle: "En retard", filtre: (l) => l.de1a30 + l.de31a60 + l.de61a90 + l.plus90 > 0 },
    { id: "plus_90", libelle: "Plus de 90 jours", filtre: (l) => l.plus90 > 0 },
    { id: "crediteurs", libelle: "Solde créditeur", filtre: (l) => l.solde < 0 },
  ];

  constructor() {
    void this.charger();
  }

  protected changerAu(au: string): void {
    if (!au) return;
    this.au.set(au);
    void this.charger();
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    this.chargement.set(true);
    try {
      this.balance.set(await this.service.balanceAgee(this.au()));
      this.erreur.set(null);
    } catch (e) {
      this.balance.set(null);
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected ouvrirApercu(): void {
    const au = this.au();
    this.apercu.set(() => this.service.apercuBalanceAgee(au));
  }

  /** La situation du compte du client à la même date. */
  protected ouvrir(l: LigneBalanceAgee): void {
    void this.router.navigate(["/releve-client"], { queryParams: { client: l.clientId, mode: "situation", au: this.au() } });
  }
}
