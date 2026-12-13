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
 * Trésorerie › Chèques reçus (OpenConcerto `customer.payment.check.pending.list`) :
 * chaque chèque reçu, à remettre, sur un bordereau, remis en banque ou rejeté.
 */
@Component({
  selector: "app-cheques",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header title="Chèques des clients" subtitle="Chèques reçus : à remettre en banque, sur un bordereau, remis ou rejetés.">
      @if (aRemettre().length) {
        <button type="button" class="btn btn-primary" data-action="remettre-selection" (click)="remettre()">
          <app-icon name="landmark" class="size-4" />
          Remettre en banque ({{ aRemettre().length }})
        </button>
      } @else {
        <a routerLink="/remises-cheques/nouvelle" class="btn btn-secondary" data-action="nouvelle-remise">
          <app-icon name="landmark" class="size-4" />
          Chèques à encaisser
        </a>
      }
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <app-liste
      cle="cheques"
      titreExport="Chèques des clients"
      colonneDate="date"
      placeholderRecherche="Client, n° de chèque, banque…"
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
          <a [routerLink]="['/remises-cheques', c.remiseId]" class="font-mono text-sm hover:underline" (click)="$event.stopPropagation()">{{ c.remiseNumero ?? "Brouillon" }}</a>
        }
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="landmark" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900">Aucun chèque reçu</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500">Un règlement par chèque attend ici sa remise en banque.</p>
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

  protected readonly colonnes: ColonneListe<ReglementResume>[] = [
    { id: "date", libelle: "Reçu le", type: "date", valeur: (c) => c.date, largeur: "w-28" },
    { id: "numero", libelle: "Règlement", valeur: (c) => c.numero, largeur: "w-36" },
    { id: "client", libelle: "Client", valeur: (c) => c.clientNom, recherche: (c) => `${c.clientCode} ${c.tireur ?? ""}`, masquable: false },
    { id: "reference", libelle: "N° du chèque", valeur: (c) => c.reference, largeur: "w-32" },
    { id: "banqueEmettrice", libelle: "Banque du chèque", valeur: (c) => c.banqueEmettrice, largeur: "w-40" },
    { id: "tireur", libelle: "Tireur", valeur: (c) => c.tireur, visible: false },
    { id: "deposerApresLe", libelle: "À remettre après le", type: "date", valeur: (c) => c.deposerApresLe, visible: false },
    { id: "montant", libelle: "Montant", type: "montant", valeur: (c) => euros(c.montant), total: true, largeur: "w-32" },
    { id: "etat", libelle: "État", type: "statut", valeur: (c) => this.etat(c), texte: (c) => this.infoDe(c).libelle, largeur: "w-48" },
    { id: "remise", libelle: "Bordereau", valeur: (c) => c.remiseNumero ?? (c.remiseId ? "Brouillon" : null), largeur: "w-36" },
  ];

  protected readonly filtres: FiltreRapide<ReglementResume>[] = [
    { id: "a_remettre", libelle: "À remettre", filtre: (c) => this.etat(c) === "a_remettre" },
    { id: "differe", libelle: "Différés", filtre: (c) => this.etat(c) === "differe" },
    { id: "en_preparation", libelle: "En préparation", filtre: (c) => this.etat(c) === "en_preparation" },
    { id: "remis", libelle: "Remis", filtre: (c) => this.etat(c) === "remis" },
    { id: "rejete", libelle: "Rejetés", filtre: (c) => this.etat(c) === "rejete" },
    { id: "tous", libelle: "Tous", filtre: () => true },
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
