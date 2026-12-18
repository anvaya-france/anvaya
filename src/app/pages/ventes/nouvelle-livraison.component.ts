import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { DECIMALES, depuisUnites } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { ElementALivrer } from "../../core/ventes/ventes.model";
import { VentesService } from "../../core/ventes/ventes.service";
import { correspond } from "../../core/utils";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";

interface CommandeALivrer {
  id: number;
  numero: string | null;
  date: string;
  dateLivraison: string | null;
  clientNom: string;
  objet: string | null;
  /** Lignes encore disponibles pour un nouveau bon (« 1 Porte intérieure, 6 Paumelle… »). */
  lignes: string[];
}

/**
 * « + Nouveau › Bon de livraison » : choisir la commande à livrer (le bon reprend ce qui reste à
 * livrer), ou créer un bon de livraison sans commande.
 */
@Component({
  selector: "app-nouvelle-livraison",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, RouterLink, IconComponent, PageHeaderComponent],
  template: `
    <a routerLink="/bons-livraison" class="mb-3 inline-flex items-center gap-1.5 text-sm font-medium text-zinc-500 hover:text-zinc-800">
      <app-icon name="arrow-left" class="size-4" />
      <ng-container i18n="Lien de retour vers la liste des bons de livraison">Bons de livraison</ng-container>
    </a>
    <app-page-header
      title="Nouveau bon de livraison"
      i18n-title
      subtitle="Choisissez la commande à livrer : le bon reprend les marchandises qui restent à livrer."
      i18n-subtitle
    >
      <a routerLink="/bons-livraison/nouveau/libre" class="btn btn-secondary" data-livraison="libre">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n>Bon de livraison sans commande</ng-container>
      </a>
    </app-page-header>

    @if (erreur(); as message) {
      <div class="mb-4 flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">
        <app-icon name="alert-circle" class="size-5 text-amber-600" />
        <p>{{ message }}</p>
      </div>
    }

    <div class="mb-4 max-w-md">
      <input
        class="input"
        type="search"
        placeholder="Numéro, client, objet…"
        i18n-placeholder
        aria-label="Rechercher une commande"
        i18n-aria-label
        data-livraison="recherche"
        [value]="recherche()"
        (input)="recherche.set($any($event.target).value)"
      />
    </div>

    @if (chargement()) {
      <p class="text-sm text-zinc-500" data-chargement i18n>Chargement…</p>
    } @else {
      <ul class="space-y-3" data-livraison="commandes">
        @for (c of filtrees(); track c.id) {
          <li class="card flex flex-wrap items-center justify-between gap-4 p-4" [attr.data-commande]="c.numero">
            <div class="min-w-0">
              <p class="font-medium text-zinc-900">
                <a [routerLink]="['/commandes', c.id]" class="font-mono hover:text-brand-700 hover:underline">{{ c.numero }}</a>
                <span class="ml-2">{{ c.clientNom }}</span>
                @if (c.objet) {
                  <span class="ml-1 text-sm font-normal text-zinc-500">· {{ c.objet }}</span>
                }
              </p>
              <p class="mt-0.5 text-xs text-zinc-500">
                @if (c.dateLivraison) {
                  <ng-container i18n>Commande du {{ c.date | dateApp: "moyenne" // i18n(ph="date") }} · livraison prévue le {{ c.dateLivraison | dateApp: "moyenne" // i18n(ph="dateLivraison") }}</ng-container>
                } @else {
                  <ng-container i18n>Commande du {{ c.date | dateApp: "moyenne" // i18n(ph="date") }}</ng-container>
                }
              </p>
              <p class="mt-1 text-sm text-zinc-700" i18n>À livrer : {{ c.lignes.join(", ") // i18n(ph="lignes") }}</p>
            </div>
            <button type="button" class="btn btn-primary" data-action="livrer" [disabled]="envoi()" (click)="livrer(c)">
              <app-icon name="truck" class="size-4" />
              <ng-container i18n="Bouton qui crée le bon de livraison d'une commande">Livrer</ng-container>
            </button>
          </li>
        } @empty {
          <li class="card flex flex-col items-center px-6 py-12 text-center">
            <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
              <app-icon name="truck" class="size-6" />
            </span>
            <p class="mt-4 font-medium text-zinc-900" i18n>Aucune commande à livrer</p>
            <p class="mt-1 max-w-sm text-sm text-zinc-500" i18n>
              Les commandes en cours dont des marchandises restent à livrer apparaissent ici (hors bons déjà en préparation).
            </p>
          </li>
        }
      </ul>
    }
  `,
})
export class NouvelleLivraisonComponent {
  private readonly service = inject(VentesService);
  private readonly router = inject(Router);
  private readonly notifications = inject(NotificationService);

  protected readonly elements = signal<ElementALivrer[]>([]);
  protected readonly chargement = signal(true);
  protected readonly envoi = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly recherche = signal("");

  /** Commandes qui ont encore une quantité disponible pour un nouveau bon. */
  protected readonly commandes = computed<CommandeALivrer[]>(() => {
    const parCommande = new Map<number, CommandeALivrer>();
    for (const e of this.elements().filter((x) => x.disponible > 0)) {
      const c = parCommande.get(e.commandeId) ?? {
        id: e.commandeId,
        numero: e.numero,
        date: e.date,
        dateLivraison: e.dateLivraison,
        clientNom: e.clientNom,
        objet: e.objet,
        lignes: [],
      };
      c.lignes.push(`${depuisUnites(e.disponible, DECIMALES.quantite)} ${e.unite ?? ""} ${e.designation}`.replace(/\s+/g, " "));
      parCommande.set(e.commandeId, c);
    }
    return [...parCommande.values()];
  });

  protected readonly filtrees = computed(() =>
    this.commandes().filter((c) => correspond(this.recherche(), c.numero, c.clientNom, c.objet)),
  );

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      this.chargement.set(false);
      return;
    }
    try {
      this.elements.set(await this.service.listerElementsALivrer());
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected async livrer(c: CommandeALivrer): Promise<void> {
    this.envoi.set(true);
    try {
      const bon = await this.service.transformer(c.id, "bon_livraison");
      this.notifications.succes($localize`Bon de livraison ${bon.numero}:numero: préparé pour la commande ${c.numero}:commande:.`);
      await this.router.navigate(["/bons-livraison", bon.id, "modifier"]);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
