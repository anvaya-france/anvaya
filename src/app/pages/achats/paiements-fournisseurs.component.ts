import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { PaiementResume } from "../../core/achats/achats.model";
import { AchatsService } from "../../core/achats/achats.service";
import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { localeCourante } from "../../core/i18n/langue";

/** Trésorerie › Fournisseurs › Paiements fournisseurs (étape 7D), dont les chèques émis à débiter. */
@Component({
  selector: "app-paiements-fournisseurs",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header title="Paiements fournisseurs" subtitle="Ce que vous avez payé à vos fournisseurs, et les remboursements reçus.">
      <a routerLink="/paiements-fournisseurs/nouveau" class="btn btn-primary" data-liste="nouveau">
        <app-icon name="plus" class="size-4" />
        Nouveau paiement
      </a>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <app-liste
      cle="paiements-fournisseurs"
      titreExport="Paiements fournisseurs"
      colonneDate="date"
      placeholderRecherche="Numéro, fournisseur, référence…"
      [colonnes]="colonnes"
      [lignes]="paiements()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appCellule="numero" let-p>
        <a [routerLink]="['/paiements-fournisseurs', p.id]" class="font-mono text-sm font-medium text-zinc-900 hover:underline" (click)="$event.stopPropagation()">{{ p.numero }}</a>
        @if (p.sens === "remboursement") {
          <span class="ml-1 text-xs text-emerald-700">reçu</span>
        }
      </ng-template>
      <ng-template appCellule="dateDebit" let-p>
        @if (p.aDebiter) {
          <span class="inline-flex rounded-full bg-amber-50 px-2 py-0.5 text-xs font-medium text-amber-800 ring-1 ring-amber-600/20 ring-inset" data-a-debiter>À débiter</span>
        } @else if (p.dateDebit) {
          {{ dateCourte(p.dateDebit) }}
        }
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="euro" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900">Aucun paiement fournisseur</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500">Payez depuis « Factures fournisseurs à payer », ou saisissez un paiement.</p>
        </div>
      </ng-template>
    </app-liste>
  `,
})
export class PaiementsFournisseursComponent {
  private readonly service = inject(AchatsService);
  private readonly router = inject(Router);

  protected readonly paiements = signal<PaiementResume[]>([]);
  protected readonly chargement = signal(true);
  protected readonly erreur = signal<string | null>(null);
  protected readonly cle = (p: PaiementResume) => p.id;
  protected readonly dateCourte = (iso: string) => new Date(`${iso}T00:00:00`).toLocaleDateString(localeCourante());

  protected readonly colonnes: ColonneListe<PaiementResume>[] = [
    { id: "numero", libelle: "Numéro", valeur: (p) => p.numero, masquable: false, largeur: "w-40" },
    { id: "date", libelle: "Date", type: "date", valeur: (p) => p.date, largeur: "w-28" },
    { id: "fournisseur", libelle: "Fournisseur", valeur: (p) => p.fournisseurNom, masquable: false },
    { id: "moyen", libelle: "Moyen", valeur: (p) => p.moyenLibelle, largeur: "w-32" },
    { id: "reference", libelle: "Référence", valeur: (p) => p.reference, largeur: "w-32" },
    { id: "montant", libelle: "Montant", type: "montant", valeur: (p) => euros(p.sens === "remboursement" ? -p.montant : p.montant), total: true, largeur: "w-32" },
    { id: "dateDebit", libelle: "Débité le", valeur: (p) => p.dateDebit, largeur: "w-32" },
    { id: "virement", libelle: "Virement SEPA", valeur: (p) => p.virementNumero, largeur: "w-32", visible: false },
    { id: "banque", libelle: "Banque", valeur: (p) => p.banque, visible: false },
  ];

  protected readonly filtres: FiltreRapide<PaiementResume>[] = [
    { id: "tous", libelle: "Tous", filtre: () => true },
    { id: "a_debiter", libelle: "Chèques à débiter", filtre: (p) => p.aDebiter },
    { id: "virements", libelle: "Virements", filtre: (p) => p.moyen === "virement" && p.sens === "paiement" },
    { id: "remboursements", libelle: "Remboursements reçus", filtre: (p) => p.sens === "remboursement" },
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
      this.paiements.set(await this.service.listerPaiements());
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected ouvrir(p: PaiementResume): void {
    void this.router.navigate(["/paiements-fournisseurs", p.id]);
  }
}
