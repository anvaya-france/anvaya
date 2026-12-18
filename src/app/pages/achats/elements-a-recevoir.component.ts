import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { ElementARecevoir, INFO_TYPE_ACHAT } from "../../core/achats/achats.model";
import { AchatsService } from "../../core/achats/achats.service";
import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { localeCourante } from "../../core/i18n/langue";

const quantite = (q: number) => q / 1000;
const ROUTE_COMMANDES = INFO_TYPE_ACHAT.commande_fournisseur.route;

/**
 * Achats › Documents › Éléments à recevoir (étape 7B) : les marchandises des commandes envoyées
 * qui ne sont pas encore arrivées, la livraison souhaitée la plus ancienne d'abord ; en retard
 * une fois cette date passée.
 */
@Component({
  selector: "app-elements-a-recevoir",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header
      title="Éléments à recevoir"
      subtitle="Marchandises commandées à vos fournisseurs et pas encore arrivées, y compris celles déjà sur une réception en brouillon."
    />

    @if (erreur(); as message) {
      <div class="mb-4 flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">
        <app-icon name="alert-circle" class="size-5 text-amber-600" />
        <p>{{ message }}</p>
      </div>
    }

    <app-liste
      cle="elements-a-recevoir"
      titreExport="Éléments à recevoir"
      colonneDate="date"
      placeholderRecherche="Commande, fournisseur, article…"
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
          [routerLink]="[routeCommandes, e.commandeId]"
          class="font-mono text-sm font-medium text-zinc-900 hover:text-brand-700 hover:underline"
          (click)="$event.stopPropagation()"
          >{{ e.numero }}</a
        >
      </ng-template>
      <ng-template appCellule="dateLivraison" let-e>
        @if (e.dateLivraison) {
          <span [class.text-rose-700]="e.enRetard" [class.font-medium]="e.enRetard">{{ dateCourte(e.dateLivraison) }}</span>
          @if (e.enRetard) {
            <span class="ml-1 inline-flex rounded-full bg-rose-50 px-2 py-0.5 text-xs font-medium text-rose-800 ring-1 ring-rose-600/20 ring-inset" data-retard>
              En retard
            </span>
          }
        }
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
          <p class="mt-4 font-medium text-zinc-900">Rien n'est attendu</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500">
            Les marchandises des commandes envoyées et pas encore reçues apparaissent ici, jusqu'à leur réception ou la clôture de la commande.
          </p>
        </div>
      </ng-template>
    </app-liste>
  `,
})
export class ElementsARecevoirComponent {
  private readonly service = inject(AchatsService);
  private readonly router = inject(Router);

  protected readonly routeCommandes = ROUTE_COMMANDES;
  protected readonly elements = signal<ElementARecevoir[]>([]);
  protected readonly chargement = signal(true);
  protected readonly erreur = signal<string | null>(null);
  protected readonly cle = (e: ElementARecevoir) => e.ligneId;
  protected readonly dateCourte = (iso: string) => new Date(`${iso}T00:00:00`).toLocaleDateString(localeCourante());

  protected readonly colonnes: ColonneListe<ElementARecevoir>[] = [
    { id: "numero", libelle: "Commande", valeur: (e) => e.numero, recherche: (e) => `${e.objet ?? ""} ${e.origineVente ?? ""}`, masquable: false, largeur: "w-32" },
    { id: "date", libelle: "Date", type: "date", valeur: (e) => e.date, largeur: "w-28", visible: false },
    { id: "dateLivraison", libelle: "Livraison souhaitée", type: "date", valeur: (e) => e.dateLivraison, largeur: "w-48" },
    { id: "fournisseur", libelle: "Fournisseur", valeur: (e) => e.fournisseurNom },
    { id: "origine", libelle: "Pour", valeur: (e) => e.origineVente, largeur: "w-32", visible: false },
    { id: "designation", libelle: "Article", valeur: (e) => e.designation, recherche: (e) => e.code, masquable: false },
    { id: "commande", libelle: "Commandé", type: "nombre", valeur: (e) => quantite(e.commande), largeur: "w-24" },
    { id: "recu", libelle: "Reçu", type: "nombre", valeur: (e) => quantite(e.recu), largeur: "w-20" },
    { id: "enPreparation", libelle: "En préparation", type: "nombre", valeur: (e) => quantite(e.enPreparation), largeur: "w-28", visible: false },
    { id: "reste", libelle: "Reste", type: "nombre", valeur: (e) => quantite(e.reste), largeur: "w-20" },
    { id: "unite", libelle: "Unité", valeur: (e) => e.unite, largeur: "w-16" },
    { id: "montant", libelle: "Montant HT restant", type: "montant", valeur: (e) => euros(e.montantHtRestant), total: true, largeur: "w-36" },
  ];

  protected readonly filtres: FiltreRapide<ElementARecevoir>[] = [
    { id: "tous", libelle: "Tous", filtre: () => true },
    { id: "en_retard", libelle: "En retard", filtre: (e) => e.enRetard },
    { id: "en_preparation", libelle: "En préparation", filtre: (e) => e.enPreparation > 0 },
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
      this.elements.set(await this.service.elementsARecevoir());
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected ouvrir(e: ElementARecevoir): void {
    void this.router.navigate([ROUTE_COMMANDES, e.commandeId]);
  }
}
