import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { RemiseResume } from "../../core/reglements/reglements.model";
import { ReglementsService } from "../../core/reglements/reglements.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";

/** Trésorerie › Remises de chèques (OpenConcerto `customer.payment.check.deposit.list`). */
@Component({
  selector: "app-liste-remises",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header
      title="Remises de chèques"
      i18n-title="remise bancaire|Titre de la page"
      subtitle="Bordereaux de remise en banque : en préparation, puis validés et imprimés."
      i18n-subtitle="remise bancaire|Sous-titre de la page"
    >
      <a routerLink="/remises-cheques/nouvelle" class="btn btn-primary" data-liste="nouveau">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n="remise bancaire|Bouton qui crée une remise de chèques">Nouvelle remise</ng-container>
      </a>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <app-liste
      cle="remises-cheques"
      titreExport="Remises de chèques"
      i18n-titreExport="remise bancaire|Titre du fichier exporté"
      colonneDate="date"
      placeholderRecherche="Numéro, banque…"
      i18n-placeholderRecherche
      [colonnes]="colonnes"
      [lignes]="remises()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appCellule="numero" let-r>
        <a [routerLink]="['/remises-cheques', r.id]" class="font-mono text-sm font-medium text-zinc-900 hover:underline" data-remise-lien (click)="$event.stopPropagation()">
          @if (r.numero) {
            {{ r.numero }}
          } @else {
            <ng-container i18n="remise bancaire|Remise de chèques pas encore numérotée">Brouillon</ng-container>
          }
        </a>
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="landmark" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900" i18n="remise bancaire|Liste vide">Aucune remise de chèques</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500" i18n>Regroupez les chèques reçus sur un bordereau à déposer à votre banque.</p>
        </div>
      </ng-template>
    </app-liste>
  `,
})
export class ListeRemisesComponent {
  private readonly service = inject(ReglementsService);
  private readonly router = inject(Router);

  protected readonly remises = signal<RemiseResume[]>([]);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly cle = (r: RemiseResume) => r.id;

  private readonly brouillon = $localize`:remise bancaire|Remise de chèques pas encore numérotée:Brouillon`;
  private readonly validee = $localize`:remise bancaire|État d'une remise de chèques:Validée`;
  private readonly enPreparation = $localize`:remise bancaire|État d'une remise de chèques:En préparation`;

  protected readonly colonnes: ColonneListe<RemiseResume>[] = [
    { id: "date", libelle: $localize`:Colonne:Date`, type: "date", valeur: (r) => r.date, largeur: "w-28" },
    { id: "numero", libelle: $localize`:Colonne:Numéro`, valeur: (r) => r.numero ?? this.brouillon, masquable: false, largeur: "w-36" },
    { id: "banque", libelle: $localize`:Colonne:Banque`, valeur: (r) => r.banque },
    { id: "nombre", libelle: $localize`:Colonne, nombre de chèques de la remise:Chèques`, type: "nombre", valeur: (r) => r.nombre, total: true, largeur: "w-24" },
    { id: "total", libelle: $localize`:Colonne:Total`, type: "montant", valeur: (r) => euros(r.total), total: true, largeur: "w-32" },
    { id: "etat", libelle: $localize`:Colonne:État`, type: "statut", valeur: (r) => (r.etat === "validee" ? this.validee : this.enPreparation), largeur: "w-36" },
  ];

  protected readonly filtres: FiltreRapide<RemiseResume>[] = [
    { id: "toutes", libelle: $localize`:accord avec « remise »|Filtre qui montre toutes les remises de chèques:Toutes`, filtre: () => true },
    { id: "brouillon", libelle: this.enPreparation, filtre: (r) => r.etat === "brouillon" },
    { id: "validee", libelle: $localize`:remise bancaire|Filtre, remises de chèques validées:Validées`, filtre: (r) => r.etat === "validee" },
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
      this.remises.set(await this.service.listerRemises());
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected ouvrir(r: RemiseResume): void {
    void this.router.navigate(["/remises-cheques", r.id]);
  }
}
