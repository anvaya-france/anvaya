import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { ReglementResume } from "../../core/reglements/reglements.model";
import { ReglementsService } from "../../core/reglements/reglements.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";

/** Trésorerie › Encaissements (OpenConcerto `customer.payment.list`). */
@Component({
  selector: "app-liste-encaissements",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header title="Encaissements" subtitle="Règlements reçus des clients, et les factures qu'ils soldent.">
      <a routerLink="/encaissements/nouveau" class="btn btn-primary" data-liste="nouveau">
        <app-icon name="plus" class="size-4" />
        Enregistrer un règlement
      </a>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <app-liste
      cle="encaissements"
      titreExport="Encaissements"
      colonneDate="date"
      placeholderRecherche="Numéro, client, référence, facture…"
      [colonnes]="colonnes"
      [lignes]="reglements()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appCellule="numero" let-r>
        <a [routerLink]="['/encaissements', r.id]" class="font-mono text-sm font-medium text-zinc-900 hover:underline" data-reglement-lien (click)="$event.stopPropagation()">{{ r.numero }}</a>
      </ng-template>
      <ng-template appCellule="client" let-r>
        <p class="font-medium text-zinc-900">{{ r.clientNom }}</p>
        @if (r.documentLieNumero) {
          <p class="text-xs text-zinc-500">Acompte sur {{ r.documentLieNumero }}</p>
        }
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="euro" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900">Aucun règlement enregistré</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500">Enregistrez ce que vos clients vous paient : les factures réglées sont aussitôt à jour.</p>
        </div>
      </ng-template>
    </app-liste>
  `,
})
export class ListeEncaissementsComponent {
  private readonly service = inject(ReglementsService);
  private readonly router = inject(Router);

  protected readonly reglements = signal<ReglementResume[]>([]);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly cle = (r: ReglementResume) => r.id;

  protected readonly colonnes: ColonneListe<ReglementResume>[] = [
    { id: "date", libelle: "Date", type: "date", valeur: (r) => r.date, largeur: "w-28" },
    { id: "numero", libelle: "Numéro", valeur: (r) => r.numero, masquable: false, largeur: "w-36" },
    { id: "client", libelle: "Client", valeur: (r) => r.clientNom, recherche: (r) => `${r.clientCode} ${r.documentLieNumero ?? ""}`, masquable: false },
    { id: "moyen", libelle: "Moyen", type: "statut", valeur: (r) => r.moyenLibelle, largeur: "w-36" },
    { id: "reference", libelle: "Référence", valeur: (r) => r.reference, largeur: "w-36" },
    { id: "banque", libelle: "Banque", valeur: (r) => r.banque, visible: false },
    { id: "factures", libelle: "Factures réglées", valeur: (r) => r.factures.join(", ") },
    { id: "montant", libelle: "Montant", type: "montant", valeur: (r) => euros(r.montant), total: true, largeur: "w-32" },
    { id: "libre", libelle: "Non affecté", type: "montant", valeur: (r) => euros(r.libre), total: true, largeur: "w-32" },
  ];

  protected readonly filtres: FiltreRapide<ReglementResume>[] = [
    { id: "tous", libelle: "Tous", filtre: () => true },
    { id: "non_affectes", libelle: "Non affectés", filtre: (r) => r.libre > 0 },
    { id: "acomptes", libelle: "Acomptes", filtre: (r) => !!r.documentLieNumero },
    { id: "cheques", libelle: "Chèques", filtre: (r) => r.moyen === "cheque" },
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
      this.reglements.set(await this.service.lister());
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected ouvrir(r: ReglementResume): void {
    void this.router.navigate(["/encaissements", r.id]);
  }
}
