import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { Router } from "@angular/router";

import { depuisUnites } from "../../core/calcul/calcul";
import { PrixDuCatalogue } from "../../core/catalogue/catalogue.model";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { enEuros } from "../../core/catalogue/calcul-catalogue";
import { versErreurApp } from "../../core/commande";
import { ReferentielsService } from "../../core/tiers/referentiels.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { localeCourante } from "../../core/i18n/langue";

/** Bibliothèque › Tarifs et promotions : listes de prix et barèmes de vente de tout le catalogue. */
@Component({
  selector: "app-tarifs-promotions",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header
      title="Tarifs et promotions"
      subtitle="Prix des listes de prix et prix pour tous les clients (barèmes : prix par quantité, promotions) de tout le catalogue. Ils se modifient dans la fiche de chaque article."
    />

    @if (erreur(); as message) {
      <div class="mb-4 flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">
        <app-icon name="alert-circle" class="size-5 text-amber-600" />
        <p>{{ message }}</p>
      </div>
    }

    <app-liste
      cle="tarifs-promotions"
      titreExport="Tarifs et promotions"
      placeholderRecherche="Article, liste de prix, libellé…"
      [colonnes]="colonnes"
      [lignes]="lignes()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <label barre class="inline-flex items-center gap-2 px-1 text-sm text-zinc-600">
        Liste de prix
        <select id="filtre-tarif" class="input w-auto py-1" (change)="tarif.set(+$any($event.target).value || null); charger()">
          <option value="">Toutes</option>
          @for (t of referentiels.tarifs(); track t.id) {
            <option [value]="t.id">{{ t.nom }}</option>
          }
        </select>
      </label>
      <ng-template appCellule="article" let-p>
        <p class="font-medium text-zinc-900">{{ p.designation }}</p>
        <p class="font-mono text-xs text-zinc-500">{{ p.code }}</p>
      </ng-template>
      <ng-template appCellule="periode" let-p>
        @if (p.debut || p.fin) {
          <span [class]="p.enCours ? 'text-emerald-700' : 'text-zinc-500'">{{ periode(p) }}</span>
        } @else {
          <span class="text-zinc-400">-</span>
        }
      </ng-template>
      <ng-template appListeVide>
        <p class="px-6 py-12 text-center text-sm text-zinc-500">Aucun prix particulier. Ajoutez-en depuis la fiche d'un article (section « Prix particuliers »).</p>
      </ng-template>
    </app-liste>
  `,
})
export class TarifsPromotionsComponent {
  private readonly catalogue = inject(CatalogueService);
  protected readonly referentiels = inject(ReferentielsService);
  private readonly router = inject(Router);

  protected readonly lignes = signal<PrixDuCatalogue[]>([]);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly tarif = signal<number | null>(null);
  protected readonly cle = (p: PrixDuCatalogue) => `${p.articleId}-${p.tarifId}-${p.baremeId}-${p.quantiteMin}-${p.debut}-${p.fin}`;

  protected readonly colonnes: ColonneListe<PrixDuCatalogue>[] = [
    { id: "article", libelle: "Article", valeur: (p) => p.designation, recherche: (p) => p.code, masquable: false },
    { id: "pour", libelle: "Pour", valeur: (p) => (p.tarif ? `Tarif ${p.tarif}` : p.typeBareme === "promotion" ? "Tous les clients (promotion)" : "Tous les clients") },
    { id: "quantite", libelle: "À partir de", valeur: (p) => (p.quantiteMin ? `${depuisUnites(p.quantiteMin, 3)} ${p.unite}` : null) },
    {
      id: "valeur",
      libelle: "Prix ou remise",
      valeur: (p) => (p.prix !== null ? `${enEuros(p.prix).toLocaleString(localeCourante(), { minimumFractionDigits: 2, maximumFractionDigits: 4 })} €` : `− ${depuisUnites(p.remise ?? 0, 2)} %`),
    },
    { id: "base", libelle: "Prix de base", type: "montant", decimales: 4, valeur: (p) => enEuros(p.prixBase), visible: false },
    { id: "net", libelle: "Prix net", type: "montant", decimales: 4, valeur: (p) => enEuros(p.prixNet) },
    { id: "periode", libelle: "Période", valeur: (p) => p.debut ?? p.fin },
    { id: "libelle", libelle: "Libellé", valeur: (p) => p.libelle },
  ];

  protected readonly filtres: FiltreRapide<PrixDuCatalogue>[] = [
    { id: "tous", libelle: "Tous", filtre: () => true },
    { id: "listes", libelle: "Listes de prix", filtre: (p) => p.tarifId !== null },
    { id: "quantites", libelle: "Par quantité", filtre: (p) => p.baremeId !== null && p.typeBareme !== "promotion" && p.quantiteMin > 0 },
    { id: "promotions", libelle: "Promotions", filtre: (p) => p.baremeId !== null && p.typeBareme === "promotion" },
    { id: "en-cours", libelle: "En cours", filtre: (p) => p.enCours && !!(p.debut || p.fin) },
  ];

  constructor() {
    if (this.referentiels.disponible) void this.referentiels.chargerTarifs();
    void this.charger();
  }

  protected async charger(): Promise<void> {
    if (!this.catalogue.disponible) return;
    this.chargement.set(true);
    try {
      this.lignes.set(await this.catalogue.listerPrixParticuliers(this.tarif(), false));
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected periode(p: PrixDuCatalogue): string {
    const date = (d: string | null) => (d ? new Date(`${d}T00:00:00`).toLocaleDateString(localeCourante()) : "…");
    return `${date(p.debut)} → ${date(p.fin)}`;
  }

  protected ouvrir(p: PrixDuCatalogue): void {
    void this.router.navigate(["/bibliotheque", p.articleId], { queryParams: { onglet: "prix" } });
  }
}
