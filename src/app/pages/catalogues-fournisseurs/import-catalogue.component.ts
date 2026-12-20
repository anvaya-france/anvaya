import { CurrencyPipe, DecimalPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormsModule } from "@angular/forms";
import { ActivatedRoute, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { CatalogueService } from "../../core/catalogue/catalogue.service";
import type {
  ApercuImport,
  BilanImport,
  CatalogueFournisseur,
  Champ,
  Encodage,
  InfosFichier,
  Lecture,
  ReglagesImport,
} from "../../core/catalogue/catalogues-fournisseurs.model";
import { CataloguesFournisseursService } from "../../core/catalogue/catalogues-fournisseurs.service";
import { enEuros } from "../../core/catalogue/calcul-catalogue";
import { CHAMPS, alerteArchivage, champsManquants, choisirColonne, libelleSeparateur } from "../../core/catalogue/import.logique";
import { versErreurApp } from "../../core/commande";
import { choisirFichierAOuvrir } from "../../core/dialogues";
import { ParametresService } from "../../core/parametres/parametres.service";
import { IconComponent } from "../../shared/icon.component";

type Etape = "fichier" | "correspondance" | "apercu" | "termine";

const ENCODAGES: { id: Encodage; libelle: string }[] = [
  { id: "utf8", libelle: "UTF-8" },
  { id: "windows1252", libelle: "Windows (ANSI, Excel)" },
  { id: "utf16_le", libelle: "Unicode (UTF-16)" },
];

/** Import du fichier de tarifs d'un catalogue fournisseur (`/catalogues-fournisseurs/:id/import`). */
@Component({
  selector: "app-import-catalogue",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [CurrencyPipe, DecimalPipe, FormsModule, RouterLink, IconComponent],
  template: `
    <a [routerLink]="['/catalogues-fournisseurs', id()]" class="mb-3 inline-flex items-center gap-1.5 text-sm font-medium text-zinc-500 hover:text-zinc-800">
      <app-icon name="arrow-left" class="size-4" /> {{ catalogue()?.nom ?? libelleCatalogue }}
    </a>
    <h1 class="text-2xl font-semibold text-zinc-900" i18n>Importer un fichier de tarifs</h1>
    <p class="mt-1 mb-6 text-sm text-zinc-500" i18n>
      Excel (.xlsx, .xls), CSV ou FAB-DIS. Les articles du fichier sont créés ou mis à jour ; ceux qui n'y sont plus sont archivés (sauf fichier partiel).
    </p>

    <ol class="mb-6 flex flex-wrap gap-2 text-sm" data-import="etapes">
      @for (e of etapes; track e.id; let i = $index) {
        <li class="rounded-full px-3 py-1" [class]="etape() === e.id ? 'bg-brand-100 font-medium text-brand-800' : 'bg-zinc-100 text-zinc-500'">{{ i + 1 }}. {{ e.libelle }}</li>
      }
    </ol>

    @if (erreur(); as m) {
      <div class="mb-4 flex gap-3 rounded-lg border border-red-200 bg-red-50 p-4 text-sm text-red-800" role="alert" data-import="erreur">
        <app-icon name="alert-circle" class="size-5 text-red-600" />
        <p>{{ m }}</p>
      </div>
    }

    @switch (etape()) {
      @case ("fichier") {
        <div class="card flex flex-col items-center px-6 py-12 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="file-spreadsheet" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900" i18n>Choisissez le fichier de tarifs du fournisseur</p>
          <p class="mt-1 max-w-md text-sm text-zinc-500" i18n>200 Mo au plus. La correspondance des colonnes est retenue pour le prochain import.</p>
          <button type="button" class="btn btn-primary mt-5" data-import="choisir" [disabled]="travail()" (click)="choisirFichier()" i18n>Choisir un fichier…</button>
        </div>
      }
      @case ("correspondance") {
        @if (infos(); as f) {
          <div class="space-y-5">
            <div class="card flex flex-wrap items-center gap-x-6 gap-y-2 p-4 text-sm">
              <span class="font-medium text-zinc-900" data-import="nom-fichier">{{ f.nom }}</span>
              <span class="text-zinc-500 uppercase">{{ f.format }}</span>
              @if (f.fabdis) {
                <span class="rounded-full bg-sky-100 px-2 py-0.5 text-xs font-medium text-sky-800" data-import="fabdis">
                  @if (f.fabdis === "colonnes") {
                    <ng-container i18n>Colonnes FAB-DIS reconnues</ng-container>
                  } @else {
                    <ng-container i18n="Version du format FAB-DIS reconnue">FAB-DIS {{ f.fabdis // i18n(ph="version") }} reconnu</ng-container>
                  }
                </span>
              }
              @if (f.memorisee) {
                <span class="rounded-full bg-emerald-100 px-2 py-0.5 text-xs font-medium text-emerald-800" i18n>Correspondance du dernier import</span>
              }
              <button type="button" class="btn btn-secondary ml-auto" (click)="choisirFichier()" i18n>Autre fichier…</button>
            </div>

            <div class="card grid gap-4 p-5 sm:grid-cols-2 lg:grid-cols-4" data-import="lecture">
              @if (f.feuilles.length > 1) {
                <label class="block text-sm">
                  <span class="font-medium text-zinc-700" i18n="Feuille d'un classeur Excel">Feuille</span>
                  <select id="import-feuille" class="input mt-1" name="feuille" [ngModel]="f.feuille" (ngModelChange)="relire({ feuille: $event, ligneEntete: null })">
                    @for (n of f.feuilles; track n) {
                      <option [ngValue]="n">{{ n }}</option>
                    }
                  </select>
                </label>
              }
              <label class="block text-sm">
                <span class="font-medium text-zinc-700" i18n>Ligne d'en-tête</span>
                <input id="import-entete" type="number" min="1" class="input mt-1" [value]="f.ligneEntete" (change)="relire({ ligneEntete: +$any($event.target).value || null })" />
              </label>
              @if (f.format === "csv") {
                <label class="block text-sm">
                  <span class="font-medium text-zinc-700" i18n="Encodage des caractères du fichier">Encodage</span>
                  <select id="import-encodage" class="input mt-1" name="encodage" [ngModel]="f.encodage" (ngModelChange)="relire({ encodage: $event })">
                    @for (e of encodages; track e.id) {
                      <option [ngValue]="e.id">{{ e.libelle }}</option>
                    }
                  </select>
                </label>
                <label class="block text-sm">
                  <span class="font-medium text-zinc-700" i18n="Séparateur de colonnes du fichier CSV">Séparateur</span>
                  <select id="import-separateur" class="input mt-1" name="separateur" [ngModel]="f.separateur" (ngModelChange)="relire({ separateur: $event })">
                    @for (s of separateurs; track s) {
                      <option [ngValue]="s">{{ libelleSeparateur(s) }}</option>
                    }
                  </select>
                </label>
              }
              <label class="inline-flex items-center gap-2 self-end text-sm text-zinc-700">
                <input type="checkbox" class="size-4 accent-brand-600" [checked]="f.virguleDecimale" (change)="relire({ virguleDecimale: $any($event.target).checked })" />
                <ng-container i18n="Case à cocher, les nombres du fichier ont une virgule décimale">Virgule décimale (12,50)</ng-container>
              </label>
            </div>

            <div class="card overflow-x-auto">
              <table class="data-table" data-import="correspondance">
                <thead>
                  <tr>
                    <th i18n="Colonne, donnée importée">Donnée</th>
                    <th i18n="Colonne">Colonne du fichier</th>
                    <th i18n="Colonne">Exemples</th>
                  </tr>
                </thead>
                <tbody>
                  @for (c of champs; track c.champ) {
                    <tr [attr.data-champ]="c.champ">
                      <td class="font-medium whitespace-nowrap text-zinc-900">{{ c.libelle }}@if (c.obligatoire) {<span class="text-red-600"> *</span>}</td>
                      <td>
                        <select class="input min-w-48" [attr.data-colonne-champ]="c.champ" [ngModel]="colonne(c.champ)" (ngModelChange)="choisirColonne(c.champ, $event)">
                          <option [ngValue]="null">-</option>
                          @for (i of f.intitules; track i) {
                            <option [ngValue]="i">{{ i }}</option>
                          }
                        </select>
                      </td>
                      <td class="max-w-md truncate text-xs text-zinc-500">{{ exemples(c.champ) }}</td>
                    </tr>
                  }
                </tbody>
              </table>
            </div>

            <div class="card flex flex-wrap items-end gap-6 p-5">
              <label class="block text-sm">
                <span class="font-medium text-zinc-700" i18n>Unité des lignes sans unité</span>
                <select id="import-unite-defaut" class="input mt-1" [ngModel]="reglages()?.uniteDefaut ?? null" (ngModelChange)="majReglages({ uniteDefaut: $event })">
                  <option [ngValue]="null" i18n="Unité par défaut">Unité (u)</option>
                  @for (u of unites(); track u.id) {
                    <option [ngValue]="u.id">{{ u.libelle }} ({{ u.code }})</option>
                  }
                </select>
              </label>
              <label class="inline-flex items-center gap-2 text-sm text-zinc-700">
                <input type="checkbox" class="size-4 accent-brand-600" data-import="partiel" [checked]="partiel()" (change)="partiel.set($any($event.target).checked)" />
                <ng-container i18n="Case à cocher">Fichier partiel : ne pas archiver les articles absents</ng-container>
              </label>
              <span class="ml-auto flex items-center gap-3">
                @if (manquants().length) {
                  <span class="text-sm text-red-700" i18n="Données obligatoires sans colonne">Choisissez : {{ manquants().join(", ") // i18n(ph="donnees") }}</span>
                }
                <button type="button" class="btn btn-primary" data-import="apercu" [disabled]="manquants().length > 0 || travail()" (click)="calculerApercu()" i18n="Bouton, aperçu de l'import">Aperçu</button>
              </span>
            </div>
          </div>
        }
      }
      @case ("apercu") {
        @if (apercu(); as a) {
          <div class="space-y-5">
            <div class="grid gap-3 sm:grid-cols-3 lg:grid-cols-6" data-import="compteurs">
              @for (t of tuiles(a); track t.cle) {
                <div class="card p-4" [attr.data-compteur]="t.cle">
                  <p class="text-xs font-medium tracking-wide text-zinc-500 uppercase">{{ t.libelle }}</p>
                  <p class="mt-1 text-2xl font-semibold text-zinc-900 tabular-nums">{{ t.valeur | number }}</p>
                </div>
              }
            </div>
            @if (alerteArchivage(a.compteurs)) {
              <div class="flex gap-3 rounded-lg border border-amber-300 bg-amber-50 p-4 text-sm text-amber-900" role="alert" data-import="alerte-archivage">
                <app-icon name="alert-circle" class="size-5 text-amber-600" />
                <p i18n>
                  {{ a.compteurs.archives // i18n(ph="archives") }} articles sur {{ a.compteurs.actifsAvant // i18n(ph="total") }} seraient archivés. S'il s'agit d'une mise à jour partielle des prix,
                  cochez « Fichier partiel » à l'étape précédente.
                </p>
              </div>
            }
            @if (a.ouvragesTouches.length) {
              <div class="flex gap-3 rounded-lg border border-amber-300 bg-amber-50 p-4 text-sm text-amber-900" role="alert" data-import="alerte-ouvrages">
                <app-icon name="alert-circle" class="size-5 shrink-0 text-amber-600" />
                <div>
                  <p i18n>Des ouvrages de « Mes articles » utilisent des articles qui seront archivés. Ils restent chiffrés au dernier prix connu ; remplacez ces composants.</p>
                  <ul class="mt-2 list-disc space-y-0.5 pl-5">
                    @for (o of a.ouvragesTouches; track o.ouvrageId + "/" + o.composant) {
                      <li [attr.data-ouvrage-touche]="o.ouvrage" i18n="Ouvrage touché et son composant archivé">
                        <a [routerLink]="['/bibliotheque', o.ouvrageId]" class="font-medium underline hover:text-amber-950">{{ o.designation // i18n(ph="ouvrage") }}</a>
                        <span class="font-mono text-xs">({{ o.ouvrage // i18n(ph="code") }})</span> : composant <span class="font-mono text-xs">{{ o.composant // i18n(ph="composant") }}</span>
                      </li>
                    }
                  </ul>
                </div>
              </div>
            }
            @if (a.blocage; as b) {
              <div class="rounded-lg border border-red-200 bg-red-50 p-4 text-sm text-red-800" role="alert" data-import="blocage">{{ b }}</div>
            }
            @if (a.unitesInconnues.length || a.tvaInconnues.length) {
              <div class="card space-y-3 p-5" data-import="choix">
                @for (u of a.unitesInconnues; track u.cle) {
                  <label class="flex flex-wrap items-center gap-3 text-sm" [attr.data-unite-inconnue]="u.valeur">
                    <span class="w-48" i18n="Unité inconnue du fichier et son nombre de lignes"
                      >{u.lignes, plural, one {Unité « {{ u.valeur // i18n(ph="unite") }} » ({{ u.lignes // i18n(ph="nombre") }} ligne)} other {Unité « {{ u.valeur // i18n(ph="unite") }} » ({{ u.lignes // i18n(ph="nombre") }} lignes)}}</span
                    >
                    <select class="input w-64" [ngModel]="null" (ngModelChange)="choisirUnite(u.cle, $event)">
                      <option [ngValue]="null" i18n>Choisir l'unité…</option>
                      @for (x of unites(); track x.id) {
                        <option [ngValue]="x.id">{{ x.libelle }} ({{ x.code }})</option>
                      }
                    </select>
                  </label>
                }
                @for (t of a.tvaInconnues; track t.cle) {
                  <label class="flex flex-wrap items-center gap-3 text-sm" [attr.data-tva-inconnue]="t.valeur">
                    <span class="w-48" i18n="Taux de TVA inconnu du fichier et son nombre de lignes"
                      >{t.lignes, plural, one {Taux « {{ t.valeur // i18n(ph="taux") }} » ({{ t.lignes // i18n(ph="nombre") }} ligne)} other {Taux « {{ t.valeur // i18n(ph="taux") }} » ({{ t.lignes // i18n(ph="nombre") }} lignes)}}</span
                    >
                    <select class="input w-64" [ngModel]="'?'" (ngModelChange)="choisirTaux(t.cle, $event)">
                      <option [ngValue]="'?'" disabled i18n>Choisir le taux…</option>
                      <option [ngValue]="null" i18n>Sans TVA (taux de la famille liée ou du devis)</option>
                      @for (x of taux(); track x.id) {
                        <option [ngValue]="x.id">{{ x.libelleAffiche || x.libelle }}</option>
                      }
                    </select>
                  </label>
                }
              </div>
            }
            @if (a.erreursTotal) {
              <div class="card overflow-x-auto">
                <p class="border-b border-zinc-100 px-4 py-3 text-sm font-medium text-zinc-900">
                  <ng-container i18n="Nombre de lignes ou valeurs en erreur">{{ a.erreursTotal // i18n(ph="nombre") }} ligne(s) ou valeur(s) en erreur</ng-container>
                  @if (a.erreursTotal > a.erreurs.length) {
                    &ngsp;<ng-container i18n="accord avec « erreur »|Seules les premières erreurs sont listées">({{ a.erreurs.length // i18n(ph="nombre") }} premières)</ng-container>
                  }
                </p>
                <table class="data-table" data-import="erreurs">
                  <tbody>
                    @for (e of a.erreurs; track $index) {
                      <tr [attr.data-erreur-ligne]="e.ligne">
                        <td class="w-24 whitespace-nowrap tabular-nums" i18n="Numéro de ligne du fichier">Ligne {{ e.ligne // i18n(ph="ligne") }}</td>
                        <td class="w-40 text-zinc-500">{{ e.colonne ?? "" }}</td>
                        <td>
                          {{ e.message }}
                          @if (!e.bloquante) {
                            <span class="ml-1 text-xs text-zinc-500" i18n="Erreur non bloquante">(ligne importée)</span>
                          }
                        </td>
                      </tr>
                    }
                  </tbody>
                </table>
              </div>
            }
            @if (a.exemples.length) {
              <div class="card overflow-x-auto">
                <p class="border-b border-zinc-100 px-4 py-3 text-sm font-medium text-zinc-900" i18n="Exemples d'articles importés">Exemples</p>
                <table class="data-table" data-import="exemples">
                  <thead>
                    <tr>
                      <th i18n="Colonne">Référence</th>
                      <th i18n="Colonne">Désignation</th>
                      <th></th>
                      <th class="text-right" i18n="Colonne">Ancien prix</th>
                      <th class="text-right" i18n="Colonne">Nouveau prix</th>
                    </tr>
                  </thead>
                  <tbody>
                    @for (x of a.exemples; track x.ligne) {
                      <tr>
                        <td class="font-mono text-xs">{{ x.reference }}</td>
                        <td>{{ x.designation }}</td>
                        <td class="text-xs text-zinc-500">{{ libelleAction[x.action] }}</td>
                        <td class="text-right tabular-nums">{{ x.ancienPrix === null ? "-" : (enEuros(x.ancienPrix) | currency: "EUR" : "symbol" : "1.2-4") }}</td>
                        <td class="text-right tabular-nums">{{ x.nouveauPrix === null ? surDemande : (enEuros(x.nouveauPrix) | currency: "EUR" : "symbol" : "1.2-4") }}</td>
                      </tr>
                    }
                  </tbody>
                </table>
              </div>
            }
            <div class="flex justify-between gap-3">
              <button type="button" class="btn btn-secondary" (click)="etape.set('correspondance')" i18n>Modifier la correspondance</button>
              <button type="button" class="btn btn-primary" data-import="importer" [disabled]="!!a.blocage || travail()" (click)="importer()" i18n="Bouton qui lance l'import">Importer</button>
            </div>
          </div>
        }
      }
      @case ("termine") {
        @if (bilan(); as b) {
          <div class="card p-6" data-import="bilan">
            <p class="text-lg font-semibold text-zinc-900" i18n>Import terminé</p>
            <p class="mt-2 text-sm text-zinc-600" data-import="resume" i18n="accord avec « article »|Bilan de l'import">
              {{ b.compteurs.crees // i18n(ph="crees") }} créé(s), {{ b.compteurs.modifies // i18n(ph="modifies") }} modifié(s), {{ b.compteurs.inchanges // i18n(ph="inchanges") }} inchangé(s),
              {{ b.compteurs.reactives // i18n(ph="reactives") }} réactivé(s), {{ b.compteurs.archives // i18n(ph="archives") }} archivé(s) ; {{ b.compteurs.erreurs // i18n(ph="erreurs") }} ligne(s) en erreur.
            </p>
            @if (b.import.sauvegarde; as s) {
              <p class="mt-1 text-xs text-zinc-500" i18n>Copie de la base faite avant l'import : {{ s // i18n(ph="fichier") }}</p>
            }
            @if (b.ouvragesTouches.length) {
              <p class="mt-3 text-sm text-amber-800" data-import="bilan-ouvrages">
                <ng-container i18n>{{ b.ouvragesTouches.length // i18n(ph="nombre") }} composant(s) d'ouvrage archivé(s) :</ng-container>&ngsp;
                @for (o of b.ouvragesTouches; track o.ouvrageId + "/" + o.composant; let last = $last) {
                  <a [routerLink]="['/bibliotheque', o.ouvrageId]" class="underline">{{ o.designation }}</a> ({{ o.composant }}){{ last ? "." : ", " }}
                }
              </p>
            }
            <a [routerLink]="['/catalogues-fournisseurs', id()]" class="btn btn-primary mt-5" data-import="voir" i18n>Voir le catalogue</a>
          </div>
        }
      }
    }

    @if (travail(); as message) {
      <div class="fixed inset-0 z-50 flex items-center justify-center bg-zinc-900/30" role="status" data-import="travail">
        <div class="card px-8 py-6 text-sm font-medium text-zinc-800">{{ message }}</div>
      </div>
    }
  `,
})
export class ImportCatalogueComponent {
  private readonly service = inject(CataloguesFournisseursService);
  private readonly catalogueService = inject(CatalogueService);
  private readonly parametres = inject(ParametresService);
  protected readonly id = toSignal(inject(ActivatedRoute).paramMap.pipe(map((p) => Number(p.get("id")))), { requireSync: true });

  protected readonly etapes: { id: Etape; libelle: string }[] = [
    { id: "fichier", libelle: $localize`:Étape de l'import:Fichier` },
    { id: "correspondance", libelle: $localize`:Étape de l'import, correspondance des colonnes:Correspondance` },
    { id: "apercu", libelle: $localize`:Étape de l'import:Aperçu` },
    { id: "termine", libelle: $localize`:Étape de l'import:Import` },
  ];
  protected readonly champs = CHAMPS;
  protected readonly encodages = ENCODAGES;
  protected readonly separateurs = [";", ",", "\\t", "|"];
  protected readonly libelleSeparateur = libelleSeparateur;
  protected readonly alerteArchivage = alerteArchivage;
  protected readonly enEuros = enEuros;
  protected readonly libelleAction: Record<string, string> = {
    creation: $localize`:accord avec « article »|Action de l'import sur un article:Créé`,
    modification: $localize`:accord avec « article »|Action de l'import sur un article:Modifié`,
    reactivation: $localize`:accord avec « article »|Action de l'import sur un article:Réactivé`,
    inchange: $localize`:accord avec « article »|Action de l'import sur un article:Inchangé`,
    ignore: $localize`:accord avec « article »|Action de l'import, article arrêté par le fournisseur:Arrêté`,
  };
  protected readonly libelleCatalogue = $localize`:Retour au catalogue:Catalogue`;
  protected readonly surDemande = $localize`:Prix sur demande:Sur demande`;

  protected readonly catalogue = signal<CatalogueFournisseur | null>(null);
  protected readonly etape = signal<Etape>("fichier");
  protected readonly erreur = signal<string | null>(null);
  protected readonly travail = signal<string | null>(null);
  private chemin: string | null = null;
  protected readonly infos = signal<InfosFichier | null>(null);
  protected readonly reglages = signal<ReglagesImport | null>(null);
  protected readonly partiel = signal(false);
  protected readonly apercu = signal<ApercuImport | null>(null);
  protected readonly bilan = signal<BilanImport | null>(null);

  protected readonly unites = computed(() => this.catalogueService.unitesActives());
  protected readonly taux = computed(() => this.parametres.tauxActifs());
  protected readonly manquants = computed(() => champsManquants(this.reglages()?.colonnes ?? {}));

  constructor() {
    void this.catalogueService.chargerReferentiels();
    void this.parametres.chargerTaux();
    void this.service.lire(this.id()).then(
      (c) => this.catalogue.set(c),
      (e) => this.erreur.set(versErreurApp(e).message),
    );
  }

  private async occupe<T>(message: string, f: () => Promise<T>): Promise<T | null> {
    this.travail.set(message);
    this.erreur.set(null);
    try {
      return await f();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
      return null;
    } finally {
      this.travail.set(null);
    }
  }

  protected async choisirFichier(): Promise<void> {
    const chemin = await choisirFichierAOuvrir({
      titre: $localize`:Titre de la fenêtre de choix du fichier:Fichier de tarifs du fournisseur`,
      filtres: [
        { name: $localize`:Filtre de la fenêtre de choix du fichier:Tarifs (Excel, CSV)`, extensions: ["xlsx", "xls", "csv", "txt"] },
        { name: $localize`:Filtre de la fenêtre de choix du fichier:Tous les fichiers`, extensions: ["*"] },
      ],
    });
    if (!chemin) return;
    this.chemin = chemin;
    const infos = await this.occupe($localize`Lecture du fichier…`, () => this.service.analyser(this.id(), chemin, null));
    if (infos) {
      this.infos.set(infos);
      this.reglages.set(infos.reglages);
      this.apercu.set(null);
      this.etape.set("correspondance");
    }
  }

  /** Relit le fichier avec d'autres réglages de lecture (feuille, en-tête, encodage…). */
  protected async relire(changement: Partial<Lecture>): Promise<void> {
    const f = this.infos();
    const chemin = this.chemin;
    if (!f || !chemin) return;
    const lecture: Lecture = {
      feuille: f.feuille,
      encodage: f.encodage,
      separateur: f.separateur,
      ligneEntete: f.ligneEntete,
      virguleDecimale: f.virguleDecimale,
      ...changement,
    };
    const infos = await this.occupe($localize`Lecture du fichier…`, () => this.service.analyser(this.id(), chemin, lecture));
    if (infos) {
      this.infos.set(infos);
      // Les colonnes choisies restent si elles existent encore.
      const colonnes = this.reglages()?.colonnes ?? {};
      const encore = Object.values(colonnes).every((noms) => (noms ?? []).every((n) => infos.intitules.includes(n)));
      this.reglages.set({ ...infos.reglages, colonnes: encore && Object.keys(colonnes).length ? colonnes : infos.reglages.colonnes, unites: this.reglages()?.unites ?? {}, tva: this.reglages()?.tva ?? {}, uniteDefaut: this.reglages()?.uniteDefaut ?? null });
    }
  }

  protected colonne(champ: Champ): string | null {
    return this.reglages()?.colonnes[champ]?.[0] ?? null;
  }

  protected exemples(champ: Champ): string {
    const c = this.colonne(champ);
    return c ? (this.infos()?.exemples[c] ?? []).join(" · ") : "";
  }

  protected choisirColonne(champ: Champ, intitule: string | null): void {
    const r = this.reglages();
    if (r) this.reglages.set(choisirColonne(r, champ, intitule));
  }

  protected majReglages(changement: Partial<ReglagesImport>): void {
    const r = this.reglages();
    if (r) this.reglages.set({ ...r, ...changement });
  }

  private reglagesComplets(): ReglagesImport | null {
    const r = this.reglages();
    const f = this.infos();
    if (!r || !f) return null;
    return {
      ...r,
      lecture: { feuille: f.feuille, encodage: f.encodage, separateur: f.separateur, ligneEntete: f.ligneEntete, virguleDecimale: f.virguleDecimale },
    };
  }

  protected async calculerApercu(): Promise<void> {
    const r = this.reglagesComplets();
    const chemin = this.chemin;
    if (!r || !chemin) return;
    const apercu = await this.occupe($localize`Analyse du fichier…`, () => this.service.apercu(this.id(), chemin, r, this.partiel()));
    if (apercu) {
      this.apercu.set(apercu);
      this.etape.set("apercu");
    }
  }

  protected async choisirUnite(cle: string, unite: number | null): Promise<void> {
    const r = this.reglages();
    if (!r || unite === null) return;
    this.reglages.set({ ...r, unites: { ...r.unites, [cle]: unite } });
    await this.calculerApercu();
  }

  protected async choisirTaux(cle: string, taux: number | null): Promise<void> {
    const r = this.reglages();
    if (!r) return;
    this.reglages.set({ ...r, tva: { ...r.tva, [cle]: taux } });
    await this.calculerApercu();
  }

  protected tuiles(a: ApercuImport): { cle: string; libelle: string; valeur: number }[] {
    const c = a.compteurs;
    return [
      { cle: "lignes", libelle: $localize`:Compteur de l'import:Lignes lues`, valeur: c.lignes },
      { cle: "crees", libelle: $localize`:accord avec « article »|Compteur de l'import:Créés`, valeur: c.crees },
      { cle: "modifies", libelle: $localize`:accord avec « article »|Compteur de l'import:Modifiés`, valeur: c.modifies },
      { cle: "inchanges", libelle: $localize`:accord avec « article »|Compteur de l'import:Inchangés`, valeur: c.inchanges },
      { cle: "reactives", libelle: $localize`:accord avec « article »|Compteur de l'import:Réactivés`, valeur: c.reactives },
      { cle: "archives", libelle: $localize`:accord avec « article »|Compteur de l'import:Archivés`, valeur: c.archives },
      { cle: "familles", libelle: $localize`:Compteur de l'import:Familles créées`, valeur: c.famillesCreees },
      { cle: "erreurs", libelle: $localize`:Compteur de l'import:Lignes en erreur`, valeur: c.erreurs },
      { cle: "sans-prix", libelle: $localize`:Compteur de l'import, articles sans prix:Sans prix`, valeur: c.sansPrix },
      { cle: "arretes", libelle: $localize`:accord avec « article »|Compteur de l'import, articles arrêtés par le fournisseur:Arrêtés`, valeur: c.arretes },
      { cle: "arrondis", libelle: $localize`:Compteur de l'import:Prix arrondis`, valeur: c.prixArrondis },
      { cle: "avertissements", libelle: $localize`:Compteur de l'import:Valeurs ignorées`, valeur: c.avertissements },
    ];
  }

  protected async importer(): Promise<void> {
    const r = this.reglagesComplets();
    const a = this.apercu();
    const chemin = this.chemin;
    if (!r || !a || !chemin) return;
    const bilan = await this.occupe($localize`Import en cours… (copie de sécurité de la base, puis écriture)`, () =>
      this.service.importer(this.id(), chemin, r, this.partiel(), a.signature),
    );
    if (bilan) {
      this.bilan.set(bilan);
      this.etape.set("termine");
      void this.service.charger();
    }
  }
}
