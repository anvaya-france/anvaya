import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { etatCheque } from "../../core/reglements/reglements.logique";
import { INFO_CHEQUE, ReglementResume } from "../../core/reglements/reglements.model";
import { ReglementsService } from "../../core/reglements/reglements.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";

const aujourdHui = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/**
 * Trésorerie › Banque › Chèques reçus (OpenConcerto `customer.payment.check.pending.list`) :
 * chaque chèque reçu, à remettre, sur un bordereau, remis en banque ou rejeté.
 */
@Component({
  selector: "app-cheques",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header
      title="Chèques des clients"
      i18n-title="Titre de la page"
      subtitle="Chèques reçus : à remettre en banque, sur un bordereau, remis ou rejetés."
      i18n-subtitle="Sous-titre de la page"
    >
      @if (aRemettre().length) {
        <button type="button" class="btn btn-primary" data-action="remettre-selection" (click)="remettre()">
          <app-icon name="landmark" class="size-4" />
          <ng-container i18n="Bouton, entre parenthèses le nombre de chèques cochés">Remettre en banque ({{ aRemettre().length // i18n(ph="length") }})</ng-container>
        </button>
      } @else {
        <a routerLink="/remises-cheques/nouvelle" class="btn btn-secondary" data-action="nouvelle-remise">
          <app-icon name="landmark" class="size-4" />
          <ng-container i18n="Bouton qui ouvre une nouvelle remise de chèques">Chèques à encaisser</ng-container>
        </a>
      }
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <app-liste
      cle="cheques"
      titreExport="Chèques des clients"
      i18n-titreExport="Titre du fichier exporté"
      colonneDate="date"
      placeholderRecherche="Client, n° de chèque, banque…"
      i18n-placeholderRecherche
      [colonnes]="colonnes"
      [lignes]="cheques()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
      [selectionnable]="true"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
      (selectionChange)="selection.set($event)"
    >
      <ng-template appCellule="numero" let-c>
        <a [routerLink]="['/encaissements', c.id]" class="font-mono text-sm font-medium text-zinc-900 hover:underline" (click)="$event.stopPropagation()">{{ c.numero }}</a>
      </ng-template>
      <ng-template appCellule="etat" let-c>
        @let info = infoDe(c);
        <span
          class="inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ring-inset"
          [class]="info.badge"
          [attr.data-etat-cheque]="etat(c)"
        >
          <span class="size-1.5 rounded-full" [class]="info.point"></span>
          {{ info.libelle }}
        </span>
      </ng-template>
      <ng-template appCellule="remise" let-c>
        @if (c.remiseId) {
          <a [routerLink]="['/remises-cheques', c.remiseId]" class="font-mono text-sm hover:underline" (click)="$event.stopPropagation()">@if (c.remiseNumero) {{{ c.remiseNumero }}} @else {<ng-container i18n="remise bancaire|Remise de chèques pas encore numérotée">Brouillon</ng-container>}</a>
        }
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="landmark" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900" i18n="Liste vide">Aucun chèque reçu</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500" i18n="remise bancaire|Aide de la liste vide">Un règlement par chèque attend ici sa remise en banque.</p>
        </div>
      </ng-template>
    </app-liste>
  `,
})
export class ChequesComponent {
  private readonly service = inject(ReglementsService);
  private readonly router = inject(Router);

  protected readonly cheques = signal<ReglementResume[]>([]);
  protected readonly selection = signal<ReglementResume[]>([]);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly cle = (c: ReglementResume) => c.id;
  private readonly jour = aujourdHui();
  protected readonly etat = (c: ReglementResume) => etatCheque(c, this.jour);
  protected readonly infoDe = (c: ReglementResume) => INFO_CHEQUE[this.etat(c)];
  /** Chèques cochés qui peuvent aller sur un bordereau maintenant. */
  protected readonly aRemettre = computed(() => this.selection().filter((c) => this.etat(c) === "a_remettre"));

  private readonly brouillon = $localize`:remise bancaire|Remise de chèques pas encore numérotée:Brouillon`;

  protected readonly colonnes: ColonneListe<ReglementResume>[] = [
    { id: "date", libelle: $localize`:Colonne, date de réception du chèque:Reçu le`, type: "date", valeur: (c) => c.date, largeur: "w-28" },
    { id: "numero", libelle: $localize`:règlement client|Colonne:Règlement`, valeur: (c) => c.numero, largeur: "w-36" },
    { id: "client", libelle: $localize`:Colonne:Client`, valeur: (c) => c.clientNom, recherche: (c) => `${c.clientCode} ${c.tireur ?? ""}`, masquable: false },
    { id: "reference", libelle: $localize`:Colonne:N° du chèque`, valeur: (c) => c.reference, largeur: "w-32" },
    { id: "banqueEmettrice", libelle: $localize`:Colonne, banque qui a émis le chèque:Banque du chèque`, valeur: (c) => c.banqueEmettrice, largeur: "w-40" },
    { id: "tireur", libelle: $localize`:Colonne, personne qui a signé le chèque:Tireur`, valeur: (c) => c.tireur, visible: false },
    { id: "deposerApresLe", libelle: $localize`:Colonne, date avant laquelle le chèque ne doit pas être déposé:À remettre après le`, type: "date", valeur: (c) => c.deposerApresLe, visible: false },
    { id: "montant", libelle: $localize`:Colonne:Montant`, type: "montant", valeur: (c) => euros(c.montant), total: true, largeur: "w-32" },
    { id: "etat", libelle: $localize`:Colonne:État`, type: "statut", valeur: (c) => this.etat(c), texte: (c) => this.infoDe(c).libelle, largeur: "w-48" },
    { id: "remise", libelle: $localize`:Colonne, bordereau de remise de chèques:Bordereau`, valeur: (c) => c.remiseNumero ?? (c.remiseId ? this.brouillon : null), largeur: "w-36" },
  ];

  protected readonly filtres: FiltreRapide<ReglementResume>[] = [
    { id: "a_remettre", libelle: $localize`:accord avec « chèque »|Filtre, chèques pas encore remis en banque:À remettre`, filtre: (c) => this.etat(c) === "a_remettre" },
    { id: "differe", libelle: $localize`:accord avec « chèque »|Filtre, chèques à encaissement différé:Différés`, filtre: (c) => this.etat(c) === "differe" },
    { id: "en_preparation", libelle: $localize`:Filtre, chèques sur un bordereau en préparation:En préparation`, filtre: (c) => this.etat(c) === "en_preparation" },
    { id: "remis", libelle: $localize`:accord avec « chèque »|Filtre, chèques remis en banque:Remis`, filtre: (c) => this.etat(c) === "remis" },
    { id: "rejete", libelle: $localize`:accord avec « chèque »|Filtre, chèques rejetés par la banque:Rejetés`, filtre: (c) => this.etat(c) === "rejete" },
    { id: "tous", libelle: $localize`:accord avec « chèque »|Filtre qui montre tous les chèques:Tous`, filtre: () => true },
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
      this.cheques.set(await this.service.lister(null, "cheque"));
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected ouvrir(c: ReglementResume): void {
    void this.router.navigate(["/encaissements", c.id]);
  }

  /** Les chèques cochés vont sur un nouveau bordereau, à compléter puis valider. */
  protected remettre(): void {
    void this.router.navigate(["/remises-cheques", "nouvelle"], { queryParams: { cheques: this.aRemettre().map((c) => c.id).join(",") } });
  }
}
