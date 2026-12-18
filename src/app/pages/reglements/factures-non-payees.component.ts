import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { libelleRetard } from "../../core/reglements/reglements.logique";
import { EcheanceOuverte, LIBELLES_NATURE_ECHEANCE } from "../../core/reglements/reglements.model";
import { ReglementsService } from "../../core/reglements/reglements.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { localeCourante } from "../../core/i18n/langue";

const aujourdHui = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/**
 * Trésorerie › Factures non payées (OpenConcerto `customer.invoice.unpaid.list`) :
 * une ligne par échéance restant due (net à payer, retenue de garantie), les plus anciennes d'abord.
 */
@Component({
  selector: "app-factures-non-payees",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header title="Factures non payées" subtitle="Échéances des factures émises restant dues, retenues de garantie comprises.">
      <a routerLink="/relances/a-faire" class="btn btn-secondary" data-action="relances-a-faire">
        <app-icon name="send" class="size-4" />
        Relances à faire
      </a>
      @if (selectionUnClient(); as client) {
        <button type="button" class="btn btn-primary" data-action="encaisser-selection" (click)="encaisserSelection(client)">
          <app-icon name="euro" class="size-4" />
          Encaisser la sélection
        </button>
      } @else if (selection().length) {
        <p class="text-sm text-zinc-500">Sélectionnez les factures d'un seul client pour les encaisser ensemble.</p>
      }
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <dl class="mb-6 grid gap-4 sm:grid-cols-3" data-non-payees="totaux">
      <div class="card p-5">
        <dt class="text-sm text-zinc-500">Reste dû</dt>
        <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="du">{{ format(totalDu()) }}</dd>
      </div>
      <div class="card p-5">
        <dt class="text-sm text-zinc-500">Dont échu</dt>
        <dd class="mt-1 text-xl font-semibold text-rose-700 tabular-nums" data-total="echu">{{ format(totalEchu()) }}</dd>
      </div>
      <div class="card p-5">
        <dt class="text-sm text-zinc-500">Clients concernés</dt>
        <dd class="mt-1 text-xl font-semibold tabular-nums">{{ nombreClients() }}</dd>
      </div>
    </dl>
    <app-liste
      cle="factures-non-payees"
      titreExport="Factures non payées"
      colonneDate="dateEcheance"
      placeholderRecherche="Facture, client, objet…"
      [colonnes]="colonnes"
      [lignes]="echeances()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
      [selectionnable]="true"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
      (selectionChange)="selection.set($event)"
    >
      <ng-template appCellule="numero" let-e>
        <a [routerLink]="['/factures', e.documentId]" class="font-mono text-sm font-medium text-zinc-900 hover:underline" (click)="$event.stopPropagation()">{{ e.numero }}</a>
        @if (e.nature === "retenue") {
          <p class="text-xs text-zinc-500">Retenue de garantie</p>
        }
        @if (e.litige) {
          <p class="text-xs font-medium text-rose-700" [title]="e.motifLitige ?? ''">En litige</p>
        }
      </ng-template>
      <ng-template appCellule="dateEcheance" let-e>
        <span class="text-sm">{{ e.dateEcheance.split("-").reverse().join("/") }}</span>
        @if (e.dateReport) {
          <p class="text-xs text-sky-700">Convenu au {{ e.dateReport.split("-").reverse().join("/") }}</p>
        }
      </ng-template>
      <ng-template appCellule="relance" let-e>
        @if (e.derniereRelanceNiveau) {
          <span class="text-sm text-zinc-700">Niveau {{ e.derniereRelanceNiveau }}</span>
          <p class="text-xs text-zinc-500">{{ e.derniereRelanceDate?.split("-")?.reverse()?.join("/") }}</p>
        }
      </ng-template>
      <ng-template appCellule="client" let-e>
        <a [routerLink]="['/clients', e.clientId]" class="font-medium text-zinc-900 hover:underline" (click)="$event.stopPropagation()">{{ e.clientNom }}</a>
        @if (e.objet) {
          <p class="max-w-xs truncate text-xs text-zinc-500">{{ e.objet }}</p>
        }
      </ng-template>
      <ng-template appCellule="retard" let-e>
        @if (e.joursRetard) {
          <span class="text-sm font-medium text-rose-700" [attr.title]="libelleRetard(e.joursRetard)">{{ e.joursRetard }} j</span>
        } @else {
          <span class="text-xs text-zinc-400">À échoir</span>
        }
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-emerald-50 text-emerald-600">
            <app-icon name="check-circle" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900">Toutes les factures émises sont réglées</p>
        </div>
      </ng-template>
    </app-liste>
  `,
})
export class FacturesNonPayeesComponent {
  private readonly service = inject(ReglementsService);
  private readonly router = inject(Router);

  protected readonly echeances = signal<EcheanceOuverte[]>([]);
  protected readonly selection = signal<EcheanceOuverte[]>([]);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly cle = (e: EcheanceOuverte) => e.id;
  protected readonly libelleRetard = libelleRetard;
  private readonly jour = aujourdHui();
  private readonly monnaie = new Intl.NumberFormat(localeCourante(), { style: "currency", currency: "EUR" });
  protected readonly format = (c: number) => this.monnaie.format(euros(c));

  protected readonly totalDu = computed(() => this.echeances().reduce((s, e) => s + e.reste, 0));
  protected readonly totalEchu = computed(() => this.echeances().filter((e) => e.dateEcheance < this.jour).reduce((s, e) => s + e.reste, 0));
  protected readonly nombreClients = computed(() => new Set(this.echeances().map((e) => e.clientId)).size);
  /** Sélection d'un seul client : elle s'encaisse en un règlement. */
  protected readonly selectionUnClient = computed(() => {
    const clients = new Set(this.selection().map((e) => e.clientId));
    return clients.size === 1 ? [...clients][0] : null;
  });

  protected readonly colonnes: ColonneListe<EcheanceOuverte>[] = [
    { id: "dateEcheance", libelle: "Échéance", type: "date", valeur: (e) => e.dateEcheance, largeur: "w-28" },
    { id: "numero", libelle: "Facture", valeur: (e) => e.numero, recherche: (e) => LIBELLES_NATURE_ECHEANCE[e.nature], masquable: false, largeur: "w-40" },
    { id: "date", libelle: "Date facture", type: "date", valeur: (e) => e.dateDocument, largeur: "w-28", visible: false },
    { id: "client", libelle: "Client", valeur: (e) => e.clientNom, recherche: (e) => `${e.clientCode} ${e.objet ?? ""}`, masquable: false },
    { id: "montant", libelle: "Montant", type: "montant", valeur: (e) => euros(e.montant), total: true, largeur: "w-32", visible: false },
    { id: "regle", libelle: "Réglé", type: "montant", valeur: (e) => euros(e.regle), total: true, largeur: "w-32" },
    { id: "reste", libelle: "Reste dû", type: "montant", valeur: (e) => euros(e.reste), total: true, largeur: "w-32" },
    { id: "retard", libelle: "Retard", type: "nombre", valeur: (e) => e.joursRetard, largeur: "w-24" },
    { id: "relance", libelle: "Dernière relance", valeur: (e) => (e.derniereRelanceNiveau ? `Niveau ${e.derniereRelanceNiveau}` : null), largeur: "w-36" },
  ];

  protected readonly filtres: FiltreRapide<EcheanceOuverte>[] = [
    { id: "toutes", libelle: "Toutes", filtre: () => true },
    { id: "en_retard", libelle: "En retard", filtre: (e) => e.joursRetard > 0 },
    { id: "a_echoir", libelle: "À échoir", filtre: (e) => e.joursRetard === 0 },
    { id: "retenues", libelle: "Retenues de garantie", filtre: (e) => e.nature === "retenue" },
    { id: "litige", libelle: "En litige", filtre: (e) => e.litige },
  ];

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    this.chargement.set(true);
    try {
      this.echeances.set(await this.service.echeancesOuvertes());
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected ouvrir(e: EcheanceOuverte): void {
    void this.router.navigate(["/factures", e.documentId]);
  }

  /** Un règlement pour les échéances cochées : le formulaire les répartit, les plus anciennes d'abord. */
  protected encaisserSelection(client: number): void {
    const ids = this.selection().map((e) => e.id);
    void this.router.navigate(["/encaissements", "nouveau"], { queryParams: { client, echeances: ids.join(",") } });
  }
}
