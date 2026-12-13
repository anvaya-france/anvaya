import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { DECIMALES, depuisUnites } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { EcheanceListe, INFO_TYPE_DOCUMENT } from "../../core/ventes/ventes.model";
import { VentesService } from "../../core/ventes/ventes.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";

const NATURES: Record<string, string> = { acompte: "Acompte", situation: "Situation", solde: "Solde" };

/** Ventes › Suivi › Échéancier de facturation : toutes les échéances de facturation prévues. */
@Component({
  selector: "app-echeancier-commandes",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header title="Échéancier de facturation" subtitle="Acomptes, situations et soldes prévus sur les devis et les commandes." />
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <app-liste
      cle="echeancier-commandes"
      titreExport="Échéancier de facturation"
      colonneDate="datePrevue"
      placeholderRecherche="Document, client, libellé…"
      [colonnes]="colonnes"
      [lignes]="echeances()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appCellule="document" let-e>
        <a [routerLink]="[route(e), e.documentId]" class="font-mono text-sm font-medium text-zinc-900 hover:underline" (click)="$event.stopPropagation()">{{ e.documentNumero }}</a>
      </ng-template>
      <ng-template appCellule="facture" let-e>
        @if (e.factureId) {
          <a [routerLink]="['/factures', e.factureId]" class="text-sm hover:underline" (click)="$event.stopPropagation()">
            {{ e.factureNumero ?? "Prévisionnelle" }}
          </a>
        } @else {
          <span class="text-xs text-zinc-500">À facturer</span>
        }
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <app-icon name="calendar" class="size-6 text-brand-600" />
          <p class="mt-4 font-medium text-zinc-900">Aucune échéance prévue</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500">Préparez l'échéancier d'un devis ou d'une commande dans son onglet « Échéancier ».</p>
        </div>
      </ng-template>
    </app-liste>
  `,
})
export class EcheancierCommandesComponent {
  private readonly service = inject(VentesService);
  private readonly router = inject(Router);

  protected readonly echeances = signal<EcheanceListe[]>([]);
  protected readonly erreur = signal<string | null>(null);
  protected readonly cle = (e: EcheanceListe) => e.id ?? 0;
  protected readonly route = (e: EcheanceListe) => INFO_TYPE_DOCUMENT[e.typeDocument].route;

  protected readonly colonnes: ColonneListe<EcheanceListe>[] = [
    { id: "datePrevue", libelle: "Date prévue", type: "date", valeur: (e) => e.datePrevue, largeur: "w-32" },
    { id: "document", libelle: "Document", valeur: (e) => e.documentNumero, masquable: false, largeur: "w-32" },
    { id: "client", libelle: "Client", valeur: (e) => e.clientNom },
    { id: "libelle", libelle: "Échéance", valeur: (e) => e.libelle },
    { id: "nature", libelle: "Nature", valeur: (e) => NATURES[e.nature] ?? e.nature, largeur: "w-28" },
    {
      id: "montant",
      libelle: "Montant",
      valeur: (e) =>
        e.montantTtc !== null
          ? `${depuisUnites(e.montantTtc, DECIMALES.montant)} € TTC`
          : e.pourcent !== null
            ? `${depuisUnites(e.pourcent, DECIMALES.pourcentage)} %`
            : "Reste",
      largeur: "w-32",
    },
    { id: "facture", libelle: "Facture", valeur: (e) => e.factureNumero ?? (e.factureId ? "Prévisionnelle" : "À facturer"), largeur: "w-36" },
  ];

  protected readonly filtres: FiltreRapide<EcheanceListe>[] = [
    { id: "toutes", libelle: "Toutes", filtre: () => true },
    { id: "a_facturer", libelle: "À facturer", filtre: (e) => e.factureId === null },
    { id: "previsionnelles", libelle: "Prévisionnelles", filtre: (e) => e.factureId !== null && e.factureEtat === "brouillon" },
    { id: "emises", libelle: "Émises", filtre: (e) => e.factureEtat === "emis" },
  ];

  constructor() {
    void this.service
      .listerEcheances()
      .then((l) => this.echeances.set(l))
      .catch((e) => this.erreur.set(versErreurApp(e).message));
  }

  protected ouvrir(e: EcheanceListe): void {
    void this.router.navigate([this.route(e), e.documentId]);
  }
}
