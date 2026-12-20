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
import { DateAppPipe } from "../../core/i18n/dates";
import { localeCourante } from "../../core/i18n/langue";

const aujourdHui = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/**
 * Trésorerie › Clients › Factures non payées (OpenConcerto `customer.invoice.unpaid.list`) :
 * une ligne par échéance restant due (net à payer, retenue de garantie), les plus anciennes d'abord.
 */
@Component({
  selector: "app-factures-non-payees",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, DateAppPipe, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header
      title="Factures non payées"
      i18n-title="Titre de la page"
      subtitle="Échéances des factures émises restant dues, retenues de garantie comprises."
      i18n-subtitle="ligne d'échéancier|Sous-titre de la page"
    >
      <a routerLink="/relances/a-faire" class="btn btn-secondary" data-action="relances-a-faire">
        <app-icon name="send" class="size-4" />
        <ng-container i18n="Bouton vers les relances à faire">Relances à faire</ng-container>
      </a>
      @if (selectionUnClient(); as client) {
        <button type="button" class="btn btn-primary" data-action="encaisser-selection" (click)="encaisserSelection(client)">
          <app-icon name="euro" class="size-4" />
          <ng-container i18n="Bouton qui enregistre un règlement pour les factures cochées">Encaisser la sélection</ng-container>
        </button>
      } @else if (selection().length) {
        <p class="text-sm text-zinc-500" i18n>Sélectionnez les factures d'un seul client pour les encaisser ensemble.</p>
      }
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <dl class="mb-6 grid gap-4 sm:grid-cols-3" data-non-payees="totaux">
      <div class="card p-5">
        <dt class="text-sm text-zinc-500" i18n="Total des factures non payées">Reste dû</dt>
        <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="du">{{ format(totalDu()) }}</dd>
      </div>
      <div class="card p-5">
        <dt class="text-sm text-zinc-500" i18n="Part du reste dû dont l'échéance est passée">Dont échu</dt>
        <dd class="mt-1 text-xl font-semibold text-rose-700 tabular-nums" data-total="echu">{{ format(totalEchu()) }}</dd>
      </div>
      <div class="card p-5">
        <dt class="text-sm text-zinc-500" i18n="Nombre de clients qui ont une facture non payée">Clients concernés</dt>
        <dd class="mt-1 text-xl font-semibold tabular-nums">{{ nombreClients() }}</dd>
      </div>
    </dl>
    <app-liste
      cle="factures-non-payees"
      titreExport="Factures non payées"
      i18n-titreExport="Titre du fichier exporté"
      colonneDate="dateEcheance"
      placeholderRecherche="Facture, client, objet…"
      i18n-placeholderRecherche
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
          <p class="text-xs text-zinc-500" i18n="Nature d'une échéance">Retenue de garantie</p>
        }
        @if (e.litige) {
          <p class="text-xs font-medium text-rose-700" [title]="e.motifLitige ?? ''" i18n="Facture contestée par le client">En litige</p>
        }
      </ng-template>
      <ng-template appCellule="dateEcheance" let-e>
        <span class="text-sm">{{ e.dateEcheance | dateApp }}</span>
        @if (e.dateReport) {
          <p class="text-xs text-sky-700" i18n="Date de paiement reportée, convenue avec le client">Convenu au {{ e.dateReport | dateApp // i18n(ph="dateReport") }}</p>
        }
      </ng-template>
      <ng-template appCellule="relance" let-e>
        @if (e.derniereRelanceNiveau) {
          <span class="text-sm text-zinc-700" i18n="Niveau de la dernière relance">Niveau {{ e.derniereRelanceNiveau // i18n(ph="derniereRelanceNiveau") }}</span>
          <p class="text-xs text-zinc-500">{{ e.derniereRelanceDate | dateApp }}</p>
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
          <span class="text-sm font-medium text-rose-700" [attr.title]="libelleRetard(e.joursRetard)" i18n="Jours de retard, j abrège jours">{{ e.joursRetard // i18n(ph="jours") }} j</span>
        } @else {
          <span class="text-xs text-zinc-400" i18n="Échéance pas encore atteinte">À échoir</span>
        }
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-emerald-50 text-emerald-600">
            <app-icon name="check-circle" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900" i18n="Liste vide">Toutes les factures émises sont réglées</p>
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
    { id: "dateEcheance", libelle: $localize`:échéance (date)|Colonne:Échéance`, type: "date", valeur: (e) => e.dateEcheance, largeur: "w-28" },
    { id: "numero", libelle: $localize`:Colonne:Facture`, valeur: (e) => e.numero, recherche: (e) => LIBELLES_NATURE_ECHEANCE[e.nature], masquable: false, largeur: "w-40" },
    { id: "date", libelle: $localize`:Colonne:Date facture`, type: "date", valeur: (e) => e.dateDocument, largeur: "w-28", visible: false },
    { id: "client", libelle: $localize`:Colonne:Client`, valeur: (e) => e.clientNom, recherche: (e) => `${e.clientCode} ${e.objet ?? ""}`, masquable: false },
    { id: "montant", libelle: $localize`:Colonne:Montant`, type: "montant", valeur: (e) => euros(e.montant), total: true, largeur: "w-32", visible: false },
    { id: "regle", libelle: $localize`:Colonne, montant déjà payé:Réglé`, type: "montant", valeur: (e) => euros(e.regle), total: true, largeur: "w-32" },
    { id: "reste", libelle: $localize`:Colonne:Reste dû`, type: "montant", valeur: (e) => euros(e.reste), total: true, largeur: "w-32" },
    { id: "retard", libelle: $localize`:Colonne, jours de retard:Retard`, type: "nombre", valeur: (e) => e.joursRetard, largeur: "w-24" },
    {
      id: "relance",
      libelle: $localize`:Colonne:Dernière relance`,
      valeur: (e) => (e.derniereRelanceNiveau ? $localize`:Niveau de la dernière relance:Niveau ${e.derniereRelanceNiveau}:niveau:` : null),
      largeur: "w-36",
    },
  ];

  protected readonly filtres: FiltreRapide<EcheanceOuverte>[] = [
    { id: "toutes", libelle: $localize`:accord avec « facture »|Filtre qui montre toutes les factures:Toutes`, filtre: () => true },
    { id: "en_retard", libelle: $localize`:Filtre, factures dont l'échéance est passée:En retard`, filtre: (e) => e.joursRetard > 0 },
    { id: "a_echoir", libelle: $localize`:Échéance pas encore atteinte:À échoir`, filtre: (e) => e.joursRetard === 0 },
    { id: "retenues", libelle: $localize`:Filtre:Retenues de garantie`, filtre: (e) => e.nature === "retenue" },
    { id: "litige", libelle: $localize`:Facture contestée par le client:En litige`, filtre: (e) => e.litige },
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
