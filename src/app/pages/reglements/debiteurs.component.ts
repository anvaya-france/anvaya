import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import type { Apercu } from "../../core/impression/impression.service";
import { jourIso, libelleRetard } from "../../core/reglements/reglements.logique";
import { Debiteur } from "../../core/reglements/reglements.model";
import { ReglementsService } from "../../core/reglements/reglements.service";
import { IconComponent } from "../../shared/icon.component";
import { ApercuPdfComponent } from "../../shared/impression/apercu-pdf";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";

const date = (iso: string | null | undefined) => (iso ? iso.split("-").reverse().join("/") : "");

/**
 * Trésorerie › Débiteurs (OpenConcerto `customer.dept.list`) : à une date, les
 * clients qui doivent quelque chose, le plus échu d'abord, avec leur retard, leur délai moyen de
 * paiement, leur dernier règlement et leur dernière relance. Actions : relevé, encaisser, relancer.
 */
@Component({
  selector: "app-debiteurs",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [CurrencyPipe, RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective, ApercuPdfComponent],
  template: `
    <app-page-header title="Débiteurs" subtitle="Clients qui doivent de l'argent, le plus échu d'abord.">
      <label class="flex items-center gap-2 text-sm text-zinc-600">
        Au
        <input type="date" class="input w-auto" data-champ="au" [value]="au()" (change)="changerAu($any($event.target).value)" />
      </label>
      <button type="button" class="btn btn-secondary" data-action="apercu-debiteurs" [disabled]="chargement()" (click)="ouvrirApercu()">
        <app-icon name="printer" class="size-4" />
        Aperçu et impression
      </button>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <dl class="mb-6 grid gap-4 sm:grid-cols-3" data-debiteurs="totaux">
      <div class="card p-5">
        <dt class="text-sm text-zinc-500">Total dû</dt>
        <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="du">{{ euros(totalDu()) | currency }}</dd>
      </div>
      <div class="card p-5">
        <dt class="text-sm text-zinc-500">Dont échu</dt>
        <dd class="mt-1 text-xl font-semibold text-rose-700 tabular-nums" data-total="echu">{{ euros(totalEchu()) | currency }}</dd>
      </div>
      <div class="card p-5">
        <dt class="text-sm text-zinc-500">Débiteurs</dt>
        <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="nombre">{{ debiteurs().length }}</dd>
      </div>
    </dl>
    <app-liste
      cle="debiteurs"
      [titreExport]="'Débiteurs au ' + au().split('-').reverse().join('/')"
      placeholderRecherche="Client, code, téléphone…"
      [colonnes]="colonnes"
      [lignes]="debiteurs()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appCellule="client" let-d>
        <a [routerLink]="['/clients', d.clientId]" [queryParams]="{ onglet: 'compte' }" class="font-medium text-zinc-900 hover:underline" (click)="$event.stopPropagation()">{{ d.clientNom }}</a>
        <p class="font-mono text-xs text-zinc-500">{{ d.clientCode }}</p>
        @if (d.litige) {
          <p class="text-xs font-medium text-rose-700">Facture en litige</p>
        }
        @if (d.relancesSuspendues) {
          <p class="text-xs text-zinc-500">Relances suspendues</p>
        }
        @if (d.encoursMax !== null && d.solde > d.encoursMax) {
          <p class="text-xs font-medium text-amber-700">Au-delà de l'encours autorisé ({{ euros(d.encoursMax) | currency }})</p>
        }
      </ng-template>
      <ng-template appCellule="retardMax" let-d>
        @if (d.retardMax) {
          <span class="text-sm font-medium text-rose-700" [attr.title]="retard(d.retardMax)">{{ d.retardMax }} j</span>
        } @else {
          <span class="text-xs text-zinc-400">À échoir</span>
        }
      </ng-template>
      <ng-template appCellule="actions" let-d>
        <div class="flex justify-end gap-1">
          <a
            [routerLink]="['/releve-client']"
            [queryParams]="{ client: d.clientId, mode: 'situation', au: au() }"
            class="btn-icon p-1.5"
            [attr.aria-label]="'Relevé de ' + d.clientNom"
            title="Relevé de compte"
            data-action="releve"
            (click)="$event.stopPropagation()"
          >
            <app-icon name="file-text" class="size-4" />
          </a>
          <a
            [routerLink]="['/encaissements', 'nouveau']"
            [queryParams]="{ client: d.clientId }"
            class="btn-icon p-1.5"
            [attr.aria-label]="'Encaisser ' + d.clientNom"
            title="Enregistrer un règlement"
            data-action="encaisser"
            (click)="$event.stopPropagation()"
          >
            <app-icon name="euro" class="size-4" />
          </a>
          @if (d.echu > 0 && !d.relancesSuspendues) {
            <a
              [routerLink]="['/relances', 'a-faire']"
              [queryParams]="{ client: d.clientId }"
              class="btn-icon p-1.5"
              [attr.aria-label]="'Relancer ' + d.clientNom"
              title="Relancer"
              data-action="relancer"
              (click)="$event.stopPropagation()"
            >
              <app-icon name="send" class="size-4" />
            </a>
          }
        </div>
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-emerald-50 text-emerald-600">
            <app-icon name="check-circle" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900">Aucun client ne doit d'argent à cette date</p>
        </div>
      </ng-template>
    </app-liste>
    @if (apercu(); as c) {
      <app-apercu-pdf [chargeur]="c" [enregistrable]="true" (fermer)="apercu.set(null)" />
    }
  `,
})
export class DebiteursComponent {
  private readonly service = inject(ReglementsService);
  private readonly router = inject(Router);

  protected readonly au = signal(jourIso());
  protected readonly debiteurs = signal<Debiteur[]>([]);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly apercu = signal<(() => Promise<Apercu>) | null>(null);
  protected readonly cle = (d: Debiteur) => d.clientId;
  protected readonly euros = euros;
  protected readonly retard = libelleRetard;

  protected readonly totalDu = computed(() => this.debiteurs().reduce((s, d) => s + d.du, 0));
  protected readonly totalEchu = computed(() => this.debiteurs().reduce((s, d) => s + d.echu, 0));

  protected readonly colonnes: ColonneListe<Debiteur>[] = [
    { id: "client", libelle: "Client", valeur: (d) => d.clientNom, recherche: (d) => `${d.clientCode} ${d.telephone ?? ""} ${d.email ?? ""}`, masquable: false },
    { id: "telephone", libelle: "Téléphone", valeur: (d) => d.telephone, largeur: "w-36" },
    { id: "du", libelle: "Dû", type: "montant", valeur: (d) => euros(d.du), total: true, largeur: "w-32" },
    { id: "echu", libelle: "Échu", type: "montant", valeur: (d) => euros(d.echu), total: true, largeur: "w-32" },
    { id: "credits", libelle: "Crédits", type: "montant", valeur: (d) => euros(d.credits), total: true, largeur: "w-28", visible: false },
    { id: "solde", libelle: "Solde", type: "montant", valeur: (d) => euros(d.solde), total: true, largeur: "w-32", visible: false },
    { id: "nombreFactures", libelle: "Factures", type: "nombre", valeur: (d) => d.nombreFactures, total: true, largeur: "w-24" },
    { id: "plusAncienne", libelle: "Plus ancienne échéance", type: "date", valeur: (d) => d.plusAncienneEcheance, largeur: "w-32" },
    { id: "retardMax", libelle: "Retard max.", type: "nombre", valeur: (d) => d.retardMax, largeur: "w-24" },
    { id: "delaiMoyen", libelle: "Délai moyen (j)", type: "nombre", valeur: (d) => d.delaiMoyen, largeur: "w-28" },
    { id: "dernierReglement", libelle: "Dernier règlement", type: "date", valeur: (d) => d.dernierReglement, largeur: "w-32" },
    {
      id: "derniereRelance",
      libelle: "Dernière relance",
      valeur: (d) => (d.derniereRelanceNiveau ? `Niveau ${d.derniereRelanceNiveau}, ${date(d.derniereRelanceDate)}` : null),
      largeur: "w-40",
    },
    { id: "encoursMax", libelle: "Encours autorisé", type: "montant", valeur: (d) => (d.encoursMax === null ? null : euros(d.encoursMax)), largeur: "w-32", visible: false },
    { id: "actions", libelle: "Actions", valeur: () => null, masquable: false, largeur: "w-32" },
  ];

  protected readonly filtres: FiltreRapide<Debiteur>[] = [
    { id: "tous", libelle: "Tous", filtre: () => true },
    { id: "echus", libelle: "Échu", filtre: (d) => d.echu > 0 },
    { id: "plus_30", libelle: "Plus de 30 jours", filtre: (d) => d.retardMax > 30 },
    { id: "plus_90", libelle: "Plus de 90 jours", filtre: (d) => d.retardMax > 90 },
    { id: "litige", libelle: "En litige", filtre: (d) => d.litige },
    { id: "encours", libelle: "Encours dépassé", filtre: (d) => d.encoursMax !== null && d.solde > d.encoursMax },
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
      this.debiteurs.set(await this.service.debiteurs(this.au()));
      this.erreur.set(null);
    } catch (e) {
      this.debiteurs.set([]);
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected ouvrirApercu(): void {
    const au = this.au();
    this.apercu.set(() => this.service.apercuDebiteurs(au));
  }

  protected ouvrir(d: Debiteur): void {
    void this.router.navigate(["/clients", d.clientId], { queryParams: { onglet: "compte" } });
  }
}
