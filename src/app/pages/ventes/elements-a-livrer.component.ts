import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { ElementALivrer } from "../../core/ventes/ventes.model";
import { VentesService } from "../../core/ventes/ventes.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";

const quantite = (q: number) => q / 1000;

/**
 * Ventes › Suivi › Éléments à livrer : les marchandises des
 * commandes en cours qui restent à livrer (reliquats), par date de livraison prévue.
 */
@Component({
  selector: "app-elements-a-livrer",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header
      title="Éléments en attente de livraison"
      i18n-title
      subtitle="Marchandises des commandes en cours qui restent à livrer, y compris celles déjà sur un bon en préparation."
      i18n-subtitle
    >
      <a routerLink="/bons-livraison/nouveau" class="btn btn-primary">
        <app-icon name="truck" class="size-4" />
        <ng-container i18n>Livrer une commande</ng-container>
      </a>
    </app-page-header>

    @if (erreur(); as message) {
      <div class="mb-4 flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">
        <app-icon name="alert-circle" class="size-5 text-amber-600" />
        <p>{{ message }}</p>
      </div>
    }

    <app-liste
      cle="elements-a-livrer"
      titreExport="Éléments en attente de livraison"
      i18n-titreExport
      colonneDate="date"
      placeholderRecherche="Commande, client, article…"
      i18n-placeholderRecherche
      [colonnes]="colonnes"
      [lignes]="elements()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appCellule="numero" let-e>
        <a
          [routerLink]="['/commandes', e.commandeId]"
          class="font-mono text-sm font-medium text-zinc-900 hover:text-brand-700 hover:underline"
          (click)="$event.stopPropagation()"
          >{{ e.numero }}</a
        >
      </ng-template>
      <ng-template appCellule="designation" let-e>
        <p class="text-zinc-900">{{ e.designation }}</p>
        @if (e.code) {
          <p class="font-mono text-xs text-zinc-500">{{ e.code }}</p>
        }
      </ng-template>

      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="truck" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900" i18n>Rien n'attend d'être livré</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500" i18n>
            Les marchandises commandées et pas encore livrées apparaissent ici, jusqu'à leur livraison ou la clôture de la commande.
          </p>
        </div>
      </ng-template>
    </app-liste>
  `,
})
export class ElementsALivrerComponent {
  private readonly service = inject(VentesService);
  private readonly router = inject(Router);

  protected readonly elements = signal<ElementALivrer[]>([]);
  protected readonly chargement = signal(true);
  protected readonly erreur = signal<string | null>(null);
  protected readonly cle = (e: ElementALivrer) => e.ligneId;

  protected readonly colonnes: ColonneListe<ElementALivrer>[] = [
    { id: "numero", libelle: $localize`:Colonne:Commande`, valeur: (e) => e.numero, recherche: (e) => e.objet, masquable: false, largeur: "w-32" },
    { id: "date", libelle: $localize`:Colonne:Date`, type: "date", valeur: (e) => e.date, largeur: "w-28", visible: false },
    { id: "dateLivraison", libelle: $localize`:Colonne:Livraison prévue`, type: "date", valeur: (e) => e.dateLivraison, largeur: "w-32" },
    { id: "client", libelle: $localize`:Colonne:Client`, valeur: (e) => e.clientNom },
    { id: "designation", libelle: $localize`:Colonne:Article`, valeur: (e) => e.designation, recherche: (e) => e.code, masquable: false },
    { id: "commande", libelle: $localize`:accord avec « quantité »|Colonne, quantité commandée:Commandé`, type: "nombre", valeur: (e) => quantite(e.commande), largeur: "w-24" },
    { id: "livre", libelle: $localize`:accord avec « quantité »|Colonne, quantité livrée:Livré`, type: "nombre", valeur: (e) => quantite(e.livre), largeur: "w-20" },
    { id: "enPreparation", libelle: $localize`:Colonne, quantité sur un bon de livraison en préparation:En préparation`, type: "nombre", valeur: (e) => quantite(e.enPreparation), largeur: "w-28", visible: false },
    { id: "reste", libelle: $localize`:Colonne, quantité qui reste à livrer:Reste`, type: "nombre", valeur: (e) => quantite(e.reste), largeur: "w-20" },
    { id: "unite", libelle: $localize`:Colonne:Unité`, valeur: (e) => e.unite, largeur: "w-16" },
    { id: "montant", libelle: $localize`:Colonne:Montant HT restant`, type: "montant", valeur: (e) => euros(e.montantHtRestant), total: true, largeur: "w-36" },
  ];

  protected readonly filtres: FiltreRapide<ElementALivrer>[] = [
    { id: "tous", libelle: $localize`:accord avec « élément »|Filtre qui montre tous les éléments à livrer:Tous`, filtre: () => true },
    { id: "a_preparer", libelle: $localize`:Filtre des éléments à livrer:À préparer`, filtre: (e) => e.disponible > 0 },
    { id: "en_preparation", libelle: $localize`:Filtre des éléments à livrer:En préparation`, filtre: (e) => e.enPreparation > 0 },
  ];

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

  protected ouvrir(e: ElementALivrer): void {
    void this.router.navigate(["/commandes", e.commandeId]);
  }
}
