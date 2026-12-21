import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { INFO_REGLEMENT, ReglementResume, etatReglement } from "../../core/reglements/reglements.model";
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
    <app-page-header
      title="Encaissements"
      i18n-title="Titre de la page"
      subtitle="Règlements reçus des clients, et les factures qu'ils soldent."
      i18n-subtitle="règlement client|Sous-titre de la page"
    >
      <a routerLink="/encaissements/nouveau" class="btn btn-primary" data-liste="nouveau">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n="règlement client|Bouton">Enregistrer un règlement</ng-container>
      </a>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <app-liste
      cle="encaissements"
      titreExport="Encaissements"
      i18n-titreExport="Titre du fichier exporté"
      colonneDate="date"
      placeholderRecherche="Numéro, client, référence, facture…"
      i18n-placeholderRecherche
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
      <ng-template appCellule="etat" let-r>
        @let info = infoDe(r);
        <span
          class="inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ring-inset"
          [class]="info.badge"
          [attr.data-etat-reglement]="etat(r)"
        >
          <span class="size-1.5 rounded-full" [class]="info.point"></span>
          {{ info.libelle }}
        </span>
      </ng-template>
      <ng-template appCellule="client" let-r>
        <p class="font-medium text-zinc-900">{{ r.clientNom }}</p>
        @if (r.documentLieNumero) {
          <p class="text-xs text-zinc-500" i18n="Règlement versé en acompte sur une commande ou un devis">Acompte sur {{ r.documentLieNumero // i18n(ph="documentLieNumero") }}</p>
        }
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="euro" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900" i18n="règlement client|Liste vide">Aucun règlement enregistré</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500" i18n>Enregistrez ce que vos clients vous paient : les factures réglées sont aussitôt à jour.</p>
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
  protected readonly etat = etatReglement;
  protected readonly infoDe = (r: ReglementResume) => INFO_REGLEMENT[etatReglement(r)];

  protected readonly colonnes: ColonneListe<ReglementResume>[] = [
    { id: "date", libelle: $localize`:Colonne:Date`, type: "date", valeur: (r) => r.date, largeur: "w-28" },
    { id: "numero", libelle: $localize`:Colonne:Numéro`, valeur: (r) => r.numero, masquable: false, largeur: "w-36" },
    { id: "client", libelle: $localize`:Colonne:Client`, valeur: (r) => r.clientNom, recherche: (r) => `${r.clientCode} ${r.documentLieNumero ?? ""}`, masquable: false },
    { id: "moyen", libelle: $localize`:Colonne, moyen de paiement:Moyen`, type: "statut", valeur: (r) => r.moyenLibelle, largeur: "w-36" },
    { id: "reference", libelle: $localize`:Colonne:Référence`, valeur: (r) => r.reference, largeur: "w-36" },
    { id: "banque", libelle: $localize`:Colonne:Banque`, valeur: (r) => r.banque, visible: false },
    { id: "factures", libelle: $localize`:Colonne:Factures réglées`, valeur: (r) => r.factures.join(", ") },
    { id: "montant", libelle: $localize`:Colonne:Montant`, type: "montant", valeur: (r) => euros(r.montant), total: true, largeur: "w-32" },
    { id: "libre", libelle: $localize`:Colonne, part d'un règlement affectée à aucune facture:Non affecté`, type: "montant", valeur: (r) => euros(r.libre), total: true, largeur: "w-32" },
    { id: "etat", libelle: $localize`:Colonne:État`, type: "statut", valeur: (r) => etatReglement(r), texte: (r) => this.infoDe(r).libelle, largeur: "w-32" },
  ];

  protected readonly filtres: FiltreRapide<ReglementResume>[] = [
    // Par défaut, ce qui compte : les totaux ne mêlent pas les règlements rejetés ou annulés.
    { id: "valables", libelle: $localize`:accord avec « règlement »|Filtre, règlements ni rejetés ni annulés:En vigueur`, filtre: (r) => !r.rejete },
    { id: "non_affectes", libelle: $localize`:accord avec « règlement »|Filtre, règlements pas entièrement affectés:Non affectés`, filtre: (r) => r.libre > 0 },
    { id: "acomptes", libelle: $localize`:Filtre, règlements versés en acompte:Acomptes`, filtre: (r) => !!r.documentLieNumero },
    { id: "cheques", libelle: $localize`:Filtre, règlements par chèque:Chèques`, filtre: (r) => r.moyen === "cheque" },
    { id: "rejetes", libelle: $localize`:accord avec « règlement »|Filtre, règlements impayés:Rejetés`, filtre: (r) => r.rejete && !r.annule },
    { id: "annules", libelle: $localize`:accord avec « règlement »|Filtre, règlements saisis par erreur et annulés:Annulés`, filtre: (r) => r.annule },
    { id: "tous", libelle: $localize`:accord avec « règlement »|Filtre qui montre tous les règlements:Tous`, filtre: () => true },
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
