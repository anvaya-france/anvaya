import { DecimalPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormsModule } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { CataloguesFournisseursService } from "../../core/catalogue/catalogues-fournisseurs.service";
import { pourcent } from "../../core/catalogue/import.logique";
import { versErreurApp } from "../../core/commande";
import { FournisseursService } from "../../core/fournisseurs/fournisseurs.service";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";

/** Bibliothèque › Catalogues fournisseurs (`/catalogues-fournisseurs`). */
@Component({
  selector: "app-liste-catalogues",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, DecimalPipe, FormsModule, RouterLink, IconComponent, PageHeaderComponent],
  template: `
    <app-page-header
      title="Catalogues fournisseurs"
      i18n-title
      subtitle="Tarifs importés de vos fournisseurs : prix publics, remises, familles liées à vos familles."
      i18n-subtitle
    >
      <button type="button" class="btn btn-primary" data-catalogues="nouveau" (click)="ouvrirCreation()">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n>Nouveau catalogue</ng-container>
      </button>
    </app-page-header>

    @if (service.erreur(); as message) {
      <div class="mb-4 flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">
        <app-icon name="alert-circle" class="size-5 text-amber-600" />
        <p>{{ message }}</p>
      </div>
    }

    @if (creation()) {
      <form class="card mb-6 grid gap-4 p-5 sm:grid-cols-[1fr_1fr_auto] sm:items-end" data-catalogues="creation" (ngSubmit)="creer()">
        <label class="block text-sm">
          <span class="font-medium text-zinc-700" i18n>Fournisseur</span>
          <select id="catalogue-fournisseur" class="input mt-1" name="fournisseur" [(ngModel)]="fournisseurId" (ngModelChange)="proposerNom()">
            <option [ngValue]="null" i18n="Liste déroulante sans choix">Choisir…</option>
            @for (f of fournisseursActifs(); track f.id) {
              <option [ngValue]="f.id">{{ f.raisonSociale }}</option>
            }
          </select>
        </label>
        <label class="block text-sm">
          <span class="font-medium text-zinc-700" i18n>Nom du catalogue</span>
          <input id="catalogue-nom" class="input mt-1" name="nom" [(ngModel)]="nom" placeholder="ex. Tarif 2026" i18n-placeholder />
        </label>
        <span class="flex gap-2">
          <button type="button" class="btn btn-secondary" (click)="creation.set(false)" i18n="bouton annuler|Ferme le formulaire sans rien faire">Annuler</button>
          <button type="submit" class="btn btn-primary" data-catalogues="creer" [disabled]="envoi()" i18n="Bouton qui crée le catalogue">Créer</button>
        </span>
        @if (erreurCreation(); as m) {
          <p class="text-sm text-red-700 sm:col-span-3" role="alert">{{ m }}</p>
        }
      </form>
    }

    @if (service.catalogues().length) {
      <div class="card overflow-x-auto">
        <table class="data-table" data-catalogues="liste">
          <thead>
            <tr>
              <th i18n="Colonne">Catalogue</th>
              <th i18n="Colonne">Fournisseur</th>
              <th class="text-right" i18n="Colonne, nombre d'articles">Articles</th>
              <th class="text-right" i18n="remise de prix|Colonne, remise du fournisseur">Remise</th>
              <th i18n="Colonne">Dernier import</th>
            </tr>
          </thead>
          <tbody>
            @for (c of service.catalogues(); track c.id) {
              <tr [attr.data-catalogue]="c.nom" [class.opacity-60]="!c.actif">
                <td>
                  <a [routerLink]="['/catalogues-fournisseurs', c.id]" class="font-medium text-zinc-900 hover:text-brand-700 hover:underline">{{ c.nom }}</a>
                  <span class="ml-1 font-mono text-xs text-zinc-400">{{ c.code }}</span>
                  @if (!c.actif) {
                    <span class="ml-1.5 rounded-full bg-zinc-100 px-2 py-0.5 text-xs font-medium text-zinc-600" i18n="accord avec « catalogue »|Catalogue inactif">Inactif</span>
                  }
                </td>
                <td><a [routerLink]="['/fournisseurs', c.fournisseurId]" class="text-zinc-700 hover:text-brand-700 hover:underline">{{ c.fournisseurNom }}</a></td>
                <td class="text-right tabular-nums">{{ c.articles | number }}</td>
                <td class="text-right tabular-nums">{{ c.remise === null ? "-" : pourcent(c.remise) }}</td>
                <td class="text-sm text-zinc-600">
                  @if (c.dernierImport; as i) {
                    {{ i.date | dateApp: "moyenneHeure" }} · <span class="text-zinc-500">{{ i.fichier }}</span>
                  } @else {
                    <ng-container i18n="accord avec « catalogue »|Catalogue jamais importé">Jamais importé</ng-container>
                  }
                </td>
              </tr>
            }
          </tbody>
        </table>
      </div>
    } @else if (!service.chargement()) {
      <div class="card flex flex-col items-center px-6 py-16 text-center">
        <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
          <app-icon name="book-open" class="size-6" />
        </span>
        <p class="mt-4 font-medium text-zinc-900" i18n>Aucun catalogue fournisseur</p>
        <p class="mt-1 max-w-md text-sm text-zinc-500" i18n>
          Créez un catalogue pour un fournisseur, puis importez son fichier de tarifs (Excel, CSV ou FAB-DIS) : ses articles se mettront à jour à chaque nouvel import.
        </p>
      </div>
    }
  `,
})
export class ListeCataloguesComponent {
  protected readonly service = inject(CataloguesFournisseursService);
  private readonly fournisseurs = inject(FournisseursService);
  private readonly router = inject(Router);
  private readonly notifications = inject(NotificationService);
  private readonly demande = toSignal(inject(ActivatedRoute).queryParamMap.pipe(map((p) => Number(p.get("fournisseur")) || null)), { initialValue: null });

  protected readonly creation = signal(false);
  protected readonly envoi = signal(false);
  protected readonly erreurCreation = signal<string | null>(null);
  protected fournisseurId: number | null = null;
  protected nom = "";
  protected readonly pourcent = pourcent;
  protected readonly fournisseursActifs = computed(() => this.fournisseurs.fournisseurs().filter((f) => !f.archive));

  constructor() {
    void this.service.charger();
    void this.fournisseurs.charger().then(() => {
      const demande = this.demande();
      if (demande) this.ouvrirCreation(demande);
    });
  }

  protected ouvrirCreation(fournisseur: number | null = null): void {
    this.fournisseurId = fournisseur;
    this.nom = "";
    this.proposerNom();
    this.erreurCreation.set(null);
    this.creation.set(true);
  }

  protected proposerNom(): void {
    const f = this.fournisseurs.fournisseurs().find((x) => x.id === this.fournisseurId);
    if (f && !this.nom) this.nom = f.raisonSociale;
  }

  protected async creer(): Promise<void> {
    this.envoi.set(true);
    try {
      const c = await this.service.enregistrer({ nom: this.nom, fournisseurId: this.fournisseurId, actif: true });
      this.notifications.succes($localize`Catalogue « ${c.nom}:nom: » créé. Importez maintenant son fichier de tarifs.`);
      await this.router.navigate(["/catalogues-fournisseurs", c.id, "import"]);
    } catch (e) {
      this.erreurCreation.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
