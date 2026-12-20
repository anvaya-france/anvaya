import { DecimalPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, effect, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormsModule } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { construireArbre, NoeudFamille, optionsIndentees } from "../../core/catalogue/arbre.logique";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import type { CatalogueFournisseur, FamilleCatalogue, ImportCatalogue } from "../../core/catalogue/catalogues-fournisseurs.model";
import { CataloguesFournisseursService } from "../../core/catalogue/catalogues-fournisseurs.service";
import { libelleOrigineRemise, pourcent } from "../../core/catalogue/import.logique";
import { versErreurApp } from "../../core/commande";
import { ArticlesCatalogueComponent } from "../../shared/catalogue/articles-catalogue";
import { IconComponent } from "../../shared/icon.component";
import { HistoriqueAuditComponent } from "../../shared/tiers/historique-audit";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";
import { Onglet, OngletsComponent } from "../../shared/ui/onglets";
import { versDecimaleLocale, versPointDecimal } from "../../core/i18n/nombres";
import { DateAppPipe } from "../../core/i18n/dates";
import { selonNombre } from "../../core/i18n/pluriel";

interface LigneFamille {
  famille: FamilleCatalogue | null;
  niveau: number;
}

/** Fiche d'un catalogue fournisseur (`/catalogues-fournisseurs/:id`). */
@Component({
  selector: "app-catalogue-fournisseur",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, DecimalPipe, FormsModule, RouterLink, IconComponent, OngletsComponent, ArticlesCatalogueComponent, HistoriqueAuditComponent],
  template: `
    <a routerLink="/catalogues-fournisseurs" class="mb-3 inline-flex items-center gap-1.5 text-sm font-medium text-zinc-500 hover:text-zinc-800">
      <app-icon name="arrow-left" class="size-4" /> <ng-container i18n="Retour à la liste des catalogues">Catalogues fournisseurs</ng-container>
    </a>
    @if (erreur(); as message) {
      <div class="mb-4 flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">
        <app-icon name="alert-circle" class="size-5 text-amber-600" />
        <p>{{ message }}</p>
      </div>
    }
    @if (catalogue(); as c) {
      <div class="mb-5 flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 class="text-2xl font-semibold text-zinc-900" data-catalogue-fiche="nom">
            {{ c.nom }}
            @if (!c.actif) {
              <span class="ml-2 rounded-full bg-zinc-100 px-2 py-0.5 align-middle text-xs font-medium text-zinc-600" i18n="accord avec « catalogue »|Catalogue inactif">Inactif</span>
            }
          </h1>
          <p class="mt-1 text-sm text-zinc-500">
            <a [routerLink]="['/fournisseurs', c.fournisseurId]" class="font-medium text-zinc-700 hover:text-brand-700 hover:underline">{{ c.fournisseurNom }}</a>
            · <span class="font-mono">{{ c.code }}</span> ·
            @if (c.archives) {
              <ng-container i18n="accord avec « catalogue »|Nombre d'articles du catalogue, dont archivés"
                >{c.articles, plural, one {{{ c.articles | number // i18n(ph="nombre") }} article} other {{{ c.articles | number // i18n(ph="nombre") }} articles}} ({c.archives, plural, one {{{ c.archives | number // i18n(ph="archives") }} archivé} other {{{ c.archives | number // i18n(ph="archives") }} archivés}}) · lecture seule, mis à jour par l'import</ng-container
              >
            } @else {
              <ng-container i18n="accord avec « catalogue »|Nombre d'articles du catalogue"
                >{c.articles, plural, one {{{ c.articles | number // i18n(ph="nombre") }} article} other {{{ c.articles | number // i18n(ph="nombre") }} articles}} · lecture seule, mis à jour par l'import</ng-container
              >
            }
          </p>
        </div>
        <a [routerLink]="['/catalogues-fournisseurs', c.id, 'import']" class="btn btn-primary" data-catalogue-fiche="importer">
          <app-icon name="file-spreadsheet" class="size-4" />
          <ng-container i18n>Importer un fichier</ng-container>
        </a>
      </div>

      <app-onglets class="mb-5" libelle="Catalogue" i18n-libelle="Nom accessible des onglets du catalogue" [onglets]="onglets()" [(actif)]="onglet" />

      @switch (onglet()) {
        @case ("articles") {
          <div role="tabpanel" id="panneau-articles" aria-labelledby="onglet-articles">
            <app-articles-catalogue [catalogueId]="c.id" [familles]="familles()" />
          </div>
        }
        @case ("familles") {
          <div role="tabpanel" id="panneau-familles" aria-labelledby="onglet-familles" class="grid items-start gap-6 lg:grid-cols-[1fr_22rem]">
            <div class="card overflow-x-auto">
              <table class="data-table" data-catalogue-fiche="familles">
                <thead>
                  <tr>
                    <th i18n="Colonne, famille d'articles">Famille</th>
                    <th class="text-right" i18n="Colonne, nombre d'articles">Articles</th>
                    <th class="text-right" i18n="remise de prix|Colonne, remise du fournisseur">Remise</th>
                    <th i18n="Colonne">Famille liée</th>
                  </tr>
                </thead>
                <tbody>
                  @for (l of lignesFamilles(); track l.famille?.id ?? 0) {
                    <tr
                      class="cursor-pointer"
                      [class.bg-brand-50]="(l.famille?.id ?? null) === choisie()"
                      [attr.data-famille-catalogue]="l.famille?.code ?? 'catalogue'"
                      (click)="choisir(l.famille)"
                    >
                      <td [style.padding-left.rem]="0.75 + l.niveau * 1.1">
                        <span class="font-medium text-zinc-900">{{ l.famille?.nom ?? toutLeCatalogue }}</span>
                        @if (l.famille) {
                          <span class="ml-1 font-mono text-xs text-zinc-400">{{ l.famille.code }}</span>
                        }
                      </td>
                      <td class="text-right tabular-nums">{{ l.famille ? l.famille.articles : c.articles }}</td>
                      <td class="text-right tabular-nums" data-colonne="remise">
                        @if (l.famille; as f) {
                          <span [class.text-zinc-400]="f.remise === null" [title]="libelleOrigineRemise(f.origineRemise)">{{ f.remiseEffective ? pourcent(f.remiseEffective) : "-" }}</span>
                        } @else {
                          {{ c.remise === null ? "-" : pourcent(c.remise) }}
                        }
                      </td>
                      <td class="text-sm" data-colonne="famille-liee">
                        @if (l.famille; as f) {
                          <span [class.text-zinc-400]="f.familleLieeId === null">{{ f.familleLiee?.chemin ?? "-" }}</span>
                        } @else {
                          {{ c.familleLiee?.chemin ?? "-" }}
                        }
                      </td>
                    </tr>
                  }
                </tbody>
              </table>
            </div>
            <form class="card space-y-4 p-5" data-reglage="formulaire" (ngSubmit)="enregistrerReglage()">
              <p class="font-medium text-zinc-900">{{ titreReglage() }}</p>
              <label class="block text-sm">
                <span class="font-medium text-zinc-700" i18n="remise de prix|Remise du fournisseur">Remise fournisseur (%)</span>
                <input id="reglage-remise" class="input mt-1 text-right" inputmode="decimal" name="remise" [(ngModel)]="remise" placeholder="hérite" i18n-placeholder="accord avec « remise »|Vide, la remise vient de la famille parente" />
                <span class="mt-1 block text-xs text-zinc-500" i18n="remise de prix|Aide du champ remise">Vide : la remise de la famille parente, sinon du catalogue. Coût = prix public × (1 − remise).</span>
              </label>
              <label class="block text-sm">
                <span class="font-medium text-zinc-700" i18n>Famille liée (Mes articles)</span>
                <select id="reglage-famille-liee" class="input mt-1" name="familleLiee" [(ngModel)]="familleLiee">
                  <option [ngValue]="null" i18n="accord avec « famille liée »|Famille liée héritée">Hérite (ou aucune)</option>
                  @for (o of optionsPropres(); track o.id) {
                    <option [ngValue]="o.id">{{ o.libelle }}</option>
                  }
                </select>
                <span class="mt-1 block text-xs text-zinc-500" i18n>
                  Ses articles prennent le mode de prix, le coefficient, la TVA et les comptes de cette famille ; sans lien, ils se vendent au prix public.
                </span>
              </label>
              @if (erreurReglage(); as m) {
                <p class="text-sm text-red-700" role="alert">{{ m }}</p>
              }
              <button type="submit" class="btn btn-primary w-full" data-reglage="enregistrer" i18n="Bouton">Enregistrer</button>
            </form>
          </div>
        }
        @case ("imports") {
          <div role="tabpanel" id="panneau-imports" aria-labelledby="onglet-imports">
            @if (imports().length) {
              <div class="card overflow-x-auto">
                <table class="data-table" data-catalogue-fiche="imports">
                  <thead>
                    <tr>
                      <th i18n="Colonne">Date</th>
                      <th i18n="Colonne">Fichier</th>
                      <th class="text-right" i18n="accord avec « article »|Colonne, articles créés par l'import">Créés</th>
                      <th class="text-right" i18n="accord avec « article »|Colonne, articles modifiés par l'import">Modifiés</th>
                      <th class="text-right" i18n="accord avec « article »|Colonne, articles inchangés">Inchangés</th>
                      <th class="text-right" i18n="accord avec « article »|Colonne, articles réactivés par l'import">Réactivés</th>
                      <th class="text-right" i18n="accord avec « article »|Colonne, articles archivés par l'import">Archivés</th>
                      <th class="text-right" i18n="Colonne, lignes en erreur">Erreurs</th>
                    </tr>
                  </thead>
                  <tbody>
                    @for (i of imports(); track i.id) {
                      <tr>
                        <td class="whitespace-nowrap">{{ i.date | dateApp: "moyenneHeure" }}</td>
                        <td>
                          {{ i.fichier }}
                          <span class="ml-1 text-xs text-zinc-500 uppercase">{{ i.format }}</span>
                          @if (i.fabdis) {
                            <span class="ml-1 rounded-full bg-sky-100 px-2 py-0.5 text-xs font-medium text-sky-800">{{ libelleFabdis(i.fabdis) }}</span>
                          }
                          @if (i.partiel) {
                            <span class="ml-1 rounded-full bg-zinc-100 px-2 py-0.5 text-xs font-medium text-zinc-600" i18n="accord avec « import »|Import d'un fichier partiel">Partiel</span>
                          }
                        </td>
                        <td class="text-right tabular-nums">{{ i.crees }}</td>
                        <td class="text-right tabular-nums">{{ i.modifies }}</td>
                        <td class="text-right tabular-nums">{{ i.inchanges }}</td>
                        <td class="text-right tabular-nums">{{ i.reactives }}</td>
                        <td class="text-right tabular-nums">{{ i.archives }}</td>
                        <td class="text-right tabular-nums">{{ i.erreurs }}</td>
                      </tr>
                    }
                  </tbody>
                </table>
              </div>
            } @else {
              <p class="card p-5 text-sm text-zinc-500" i18n>Aucun import pour le moment.</p>
            }
          </div>
        }
        @case ("informations") {
          <div role="tabpanel" id="panneau-informations" aria-labelledby="onglet-informations" class="grid items-start gap-6 lg:grid-cols-2">
            <form class="card space-y-4 p-5" data-catalogue-fiche="informations" (ngSubmit)="enregistrerInfos()">
              <label class="block text-sm">
                <span class="font-medium text-zinc-700" i18n>Nom</span>
                <input id="catalogue-info-nom" class="input mt-1" name="nom" [(ngModel)]="infoNom" />
              </label>
              <label class="block text-sm">
                <span class="font-medium text-zinc-700" i18n>Code</span>
                <input id="catalogue-info-code" class="input mt-1 font-mono" name="code" [(ngModel)]="infoCode" />
              </label>
              <label class="inline-flex items-center gap-2 text-sm text-zinc-700">
                <input type="checkbox" class="size-4 accent-brand-600" name="actif" [(ngModel)]="infoActif" />
                <ng-container i18n="accord avec « catalogue »|Case à cocher">Actif (proposé sur les devis et dans les ouvrages)</ng-container>
              </label>
              @if (erreurInfos(); as m) {
                <p class="text-sm text-red-700" role="alert">{{ m }}</p>
              }
              <div class="flex justify-between gap-2">
                <button type="button" class="btn btn-secondary text-red-700" data-catalogue-fiche="supprimer" (click)="supprimer()" i18n>Supprimer le catalogue</button>
                <button type="submit" class="btn btn-primary" i18n="Bouton">Enregistrer</button>
              </div>
            </form>
            <div class="card p-6">
              <app-historique-audit entite="catalogue" [id]="c.id" [version]="version()" />
            </div>
          </div>
        }
      }
    }
  `,
})
export class CatalogueFournisseurComponent {
  private readonly service = inject(CataloguesFournisseursService);
  private readonly catalogueService = inject(CatalogueService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly router = inject(Router);
  protected readonly id = toSignal(inject(ActivatedRoute).paramMap.pipe(map((p) => Number(p.get("id")))), { requireSync: true });

  protected readonly catalogue = signal<CatalogueFournisseur | null>(null);
  protected readonly familles = signal<FamilleCatalogue[]>([]);
  protected readonly imports = signal<ImportCatalogue[]>([]);
  protected readonly erreur = signal<string | null>(null);
  protected readonly onglet = signal("articles");
  protected readonly version = signal(0);
  protected readonly pourcent = pourcent;
  protected readonly libelleOrigineRemise = libelleOrigineRemise;
  protected readonly toutLeCatalogue = $localize`:Toutes les familles du catalogue:Tout le catalogue`;
  /** Badge d'un import FAB-DIS : sa version, sauf pour des colonnes reconnues. */
  protected readonly libelleFabdis = (fabdis: string) => (fabdis === "colonnes" ? "FAB-DIS" : `FAB-DIS ${fabdis}`);

  /** Famille réglée (vide : le catalogue entier). */
  protected readonly choisie = signal<number | null>(null);
  protected remise = "";
  protected familleLiee: number | null = null;
  protected readonly erreurReglage = signal<string | null>(null);
  protected infoNom = "";
  protected infoCode = "";
  protected infoActif = true;
  protected readonly erreurInfos = signal<string | null>(null);

  protected readonly onglets = computed<Onglet[]>(() => {
    const c = this.catalogue();
    return [
      { id: "articles", libelle: $localize`:Onglet d'une fiche:Articles`, nombre: c?.articles ?? null },
      { id: "familles", libelle: $localize`:Onglet du catalogue:Familles et remises`, nombre: c?.familles ?? null },
      { id: "imports", libelle: $localize`:Onglet du catalogue:Imports`, nombre: this.imports().length },
      { id: "informations", libelle: $localize`:Onglet d'une fiche:Informations` },
    ];
  });
  protected readonly lignesFamilles = computed<LigneFamille[]>(() => {
    const lignes: LigneFamille[] = [{ famille: null, niveau: 0 }];
    const parcourir = (noeuds: NoeudFamille<FamilleCatalogue>[]) => {
      for (const n of noeuds) {
        lignes.push({ famille: n.famille, niveau: n.niveau + 1 });
        parcourir(n.enfants);
      }
    };
    parcourir(construireArbre(this.familles()));
    return lignes;
  });
  protected readonly optionsPropres = computed(() => optionsIndentees(this.catalogueService.familles().filter((f) => f.actif)));
  protected readonly titreReglage = computed(() => {
    const f = this.familles().find((x) => x.id === this.choisie());
    return f ? $localize`:Famille du catalogue réglée:Famille « ${f.nom}:famille: »` : this.toutLeCatalogue;
  });

  constructor() {
    void this.catalogueService.chargerReferentiels();
    effect(() => {
      void this.charger(this.id());
    });
  }

  private async charger(id: number): Promise<void> {
    try {
      const [c, familles, imports] = await Promise.all([this.service.lire(id), this.service.familles(id), this.service.imports(id)]);
      this.catalogue.set(c);
      this.familles.set(familles);
      this.imports.set(imports);
      this.infoNom = c.nom;
      this.infoCode = c.code;
      this.infoActif = c.actif;
      this.choisir(this.familles().find((f) => f.id === this.choisie()) ?? null);
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected choisir(f: FamilleCatalogue | null): void {
    const c = this.catalogue();
    this.choisie.set(f?.id ?? null);
    const remise = f ? f.remise : (c?.remise ?? null);
    this.remise = remise === null ? "" : versDecimaleLocale(String(remise / 100));
    this.familleLiee = f ? f.familleLieeId : (c?.familleLiee?.id ?? null);
    this.erreurReglage.set(null);
  }

  protected async enregistrerReglage(): Promise<void> {
    const texte = versPointDecimal(this.remise.trim().replace("%", "").trim());
    const valeur = texte === "" ? null : Math.round(Number(texte) * 100);
    if (valeur !== null && (Number.isNaN(valeur) || valeur < 0 || valeur > 10000)) {
      this.erreurReglage.set($localize`:remise de prix|:La remise fournisseur est comprise entre 0 et 100 %.`);
      return;
    }
    try {
      const id = this.id();
      this.familles.set(await this.service.regler(id, { familleId: this.choisie(), remise: valeur, familleLieeId: this.familleLiee }));
      this.catalogue.set(await this.service.lire(id));
      this.version.update((v) => v + 1);
      this.erreurReglage.set(null);
      this.notifications.succes($localize`Réglage enregistré : les prix du catalogue sont recalculés.`);
    } catch (e) {
      this.erreurReglage.set(versErreurApp(e).message);
    }
  }

  protected async enregistrerInfos(): Promise<void> {
    try {
      const c = await this.service.enregistrer({ id: this.id(), nom: this.infoNom, code: this.infoCode, actif: this.infoActif });
      this.catalogue.set(c);
      this.version.update((v) => v + 1);
      this.erreurInfos.set(null);
      this.notifications.succes($localize`Catalogue enregistré.`);
    } catch (e) {
      this.erreurInfos.set(versErreurApp(e).message);
    }
  }

  protected async supprimer(): Promise<void> {
    const c = this.catalogue();
    if (!c) return;
    const ok = await this.confirmation.confirmer({
      titre: $localize`Supprimer ce catalogue ?`,
      message: selonNombre(c.articles + c.archives, {
        one: $localize`:forme au singulier|:« ${c.nom}:nom: », ses familles et ses ${c.articles + c.archives}:nombre: articles seront supprimés. Un nouvel import les recrée.`,
        other: $localize`:forme au pluriel|:« ${c.nom}:nom: », ses familles et ses ${c.articles + c.archives}:nombre: articles seront supprimés. Un nouvel import les recrée.`,
      }),
      libelleConfirmer: $localize`:Bouton:Supprimer`,
      danger: true,
    });
    if (!ok) return;
    try {
      await this.service.supprimer(c.id);
      this.notifications.succes($localize`Catalogue « ${c.nom}:nom: » supprimé.`);
      await this.router.navigateByUrl("/catalogues-fournisseurs");
    } catch (e) {
      this.erreurInfos.set(versErreurApp(e).message);
    }
  }
}
