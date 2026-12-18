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
      <app-icon name="arrow-left" class="size-4" /> {{ catalogue()?.nom ?? "Catalogue" }}
    </a>
    <h1 class="text-2xl font-semibold text-zinc-900">Importer un fichier de tarifs</h1>
    <p class="mt-1 mb-6 text-sm text-zinc-500">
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
          <p class="mt-4 font-medium text-zinc-900">Choisissez le fichier de tarifs du fournisseur</p>
          <p class="mt-1 max-w-md text-sm text-zinc-500">200 Mo au plus. La correspondance des colonnes est retenue pour le prochain import.</p>
          <button type="button" class="btn btn-primary mt-5" data-import="choisir" [disabled]="travail()" (click)="choisirFichier()">Choisir un fichier…</button>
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
                  {{ f.fabdis === "colonnes" ? "Colonnes FAB-DIS reconnues" : "FAB-DIS " + f.fabdis + " reconnu" }}
                </span>
              }
              @if (f.memorisee) {
                <span class="rounded-full bg-emerald-100 px-2 py-0.5 text-xs font-medium text-emerald-800">Correspondance du dernier import</span>
              }
              <button type="button" class="btn btn-secondary ml-auto" (click)="choisirFichier()">Autre fichier…</button>
            </div>

            <div class="card grid gap-4 p-5 sm:grid-cols-2 lg:grid-cols-4" data-import="lecture">
              @if (f.feuilles.length > 1) {
                <label class="block text-sm">
                  <span class="font-medium text-zinc-700">Feuille</span>
                  <select id="import-feuille" class="input mt-1" name="feuille" [ngModel]="f.feuille" (ngModelChange)="relire({ feuille: $event, ligneEntete: null })">
                    @for (n of f.feuilles; track n) {
                      <option [ngValue]="n">{{ n }}</option>
                    }
                  </select>
                </label>
              }
              <label class="block text-sm">
                <span class="font-medium text-zinc-700">Ligne d'en-tête</span>
                <input id="import-entete" type="number" min="1" class="input mt-1" [value]="f.ligneEntete" (change)="relire({ ligneEntete: +$any($event.target).value || null })" />
              </label>
              @if (f.format === "csv") {
                <label class="block text-sm">
                  <span class="font-medium text-zinc-700">Encodage</span>
                  <select id="import-encodage" class="input mt-1" name="encodage" [ngModel]="f.encodage" (ngModelChange)="relire({ encodage: $event })">
                    @for (e of encodages; track e.id) {
                      <option [ngValue]="e.id">{{ e.libelle }}</option>
                    }
                  </select>
                </label>
                <label class="block text-sm">
                  <span class="font-medium text-zinc-700">Séparateur</span>
                  <select id="import-separateur" class="input mt-1" name="separateur" [ngModel]="f.separateur" (ngModelChange)="relire({ separateur: $event })">
                    @for (s of separateurs; track s) {
                      <option [ngValue]="s">{{ libelleSeparateur(s) }}</option>
                    }
                  </select>
                </label>
              }
              <label class="inline-flex items-center gap-2 self-end text-sm text-zinc-700">
                <input type="checkbox" class="size-4 accent-brand-600" [checked]="f.virguleDecimale" (change)="relire({ virguleDecimale: $any($event.target).checked })" />
                Virgule décimale (12,50)
              </label>
            </div>

            <div class="card overflow-x-auto">
              <table class="data-table" data-import="correspondance">
                <thead>
                  <tr>
                    <th>Donnée</th>
                    <th>Colonne du fichier</th>
                    <th>Exemples</th>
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
                <span class="font-medium text-zinc-700">Unité des lignes sans unité</span>
                <select id="import-unite-defaut" class="input mt-1" [ngModel]="reglages()?.uniteDefaut ?? null" (ngModelChange)="majReglages({ uniteDefaut: $event })">
                  <option [ngValue]="null">Unité (u)</option>
                  @for (u of unites(); track u.id) {
                    <option [ngValue]="u.id">{{ u.libelle }} ({{ u.code }})</option>
                  }
                </select>
              </label>
              <label class="inline-flex items-center gap-2 text-sm text-zinc-700">
                <input type="checkbox" class="size-4 accent-brand-600" data-import="partiel" [checked]="partiel()" (change)="partiel.set($any($event.target).checked)" />
                Fichier partiel : ne pas archiver les articles absents
              </label>
              <span class="ml-auto flex items-center gap-3">
                @if (manquants().length) {
                  <span class="text-sm text-red-700">Choisissez : {{ manquants().join(", ") }}</span>
                }
                <button type="button" class="btn btn-primary" data-import="apercu" [disabled]="manquants().length > 0 || travail()" (click)="calculerApercu()">Aperçu</button>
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
                <p>
                  {{ a.compteurs.archives }} articles sur {{ a.compteurs.actifsAvant }} seraient archivés. S'il s'agit d'une mise à jour partielle des prix,
                  cochez « Fichier partiel » à l'étape précédente.
                </p>
              </div>
            }
            @if (a.ouvragesTouches.length) {
              <div class="flex gap-3 rounded-lg border border-amber-300 bg-amber-50 p-4 text-sm text-amber-900" role="alert" data-import="alerte-ouvrages">
                <app-icon name="alert-circle" class="size-5 shrink-0 text-amber-600" />
                <div>
                  <p>Des ouvrages de « Mes articles » utilisent des articles qui seront archivés. Ils restent chiffrés au dernier prix connu ; remplacez ces composants.</p>
                  <ul class="mt-2 list-disc space-y-0.5 pl-5">
                    @for (o of a.ouvragesTouches; track o.ouvrageId + "/" + o.composant) {
                      <li [attr.data-ouvrage-touche]="o.ouvrage">
                        <a [routerLink]="['/bibliotheque', o.ouvrageId]" class="font-medium underline hover:text-amber-950">{{ o.designation }}</a>
                        <span class="font-mono text-xs">({{ o.ouvrage }})</span> : composant <span class="font-mono text-xs">{{ o.composant }}</span>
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
                    <span class="w-48">Unité « {{ u.valeur }} » ({{ u.lignes }} lignes)</span>
                    <select class="input w-64" [ngModel]="null" (ngModelChange)="choisirUnite(u.cle, $event)">
                      <option [ngValue]="null">Choisir l'unité…</option>
                      @for (x of unites(); track x.id) {
                        <option [ngValue]="x.id">{{ x.libelle }} ({{ x.code }})</option>
                      }
                    </select>
                  </label>
                }
                @for (t of a.tvaInconnues; track t.cle) {
                  <label class="flex flex-wrap items-center gap-3 text-sm" [attr.data-tva-inconnue]="t.valeur">
                    <span class="w-48">Taux « {{ t.valeur }} » ({{ t.lignes }} lignes)</span>
                    <select class="input w-64" [ngModel]="'?'" (ngModelChange)="choisirTaux(t.cle, $event)">
                      <option [ngValue]="'?'" disabled>Choisir le taux…</option>
                      <option [ngValue]="null">Sans TVA (taux de la famille liée ou du devis)</option>
                      @for (x of taux(); track x.id) {
                        <option [ngValue]="x.id">{{ x.libelle }}</option>
                      }
                    </select>
                  </label>
                }
              </div>
            }
            @if (a.erreursTotal) {
              <div class="card overflow-x-auto">
                <p class="border-b border-zinc-100 px-4 py-3 text-sm font-medium text-zinc-900">
                  {{ a.erreursTotal }} ligne(s) ou valeur(s) en erreur
                  @if (a.erreursTotal > a.erreurs.length) {
                    ({{ a.erreurs.length }} premières)
                  }
                </p>
                <table class="data-table" data-import="erreurs">
                  <tbody>
                    @for (e of a.erreurs; track $index) {
                      <tr [attr.data-erreur-ligne]="e.ligne">
                        <td class="w-24 whitespace-nowrap tabular-nums">Ligne {{ e.ligne }}</td>
                        <td class="w-40 text-zinc-500">{{ e.colonne ?? "" }}</td>
                        <td>
                          {{ e.message }}
                          @if (!e.bloquante) {
                            <span class="ml-1 text-xs text-zinc-500">(ligne importée)</span>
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
                <p class="border-b border-zinc-100 px-4 py-3 text-sm font-medium text-zinc-900">Exemples</p>
                <table class="data-table" data-import="exemples">
                  <thead>
                    <tr>
                      <th>Référence</th>
                      <th>Désignation</th>
                      <th></th>
                      <th class="text-right">Ancien prix</th>
                      <th class="text-right">Nouveau prix</th>
                    </tr>
                  </thead>
                  <tbody>
                    @for (x of a.exemples; track x.ligne) {
                      <tr>
                        <td class="font-mono text-xs">{{ x.reference }}</td>
                        <td>{{ x.designation }}</td>
                        <td class="text-xs text-zinc-500">{{ libelleAction[x.action] }}</td>
                        <td class="text-right tabular-nums">{{ x.ancienPrix === null ? "-" : (enEuros(x.ancienPrix) | currency: "EUR" : "symbol" : "1.2-4") }}</td>
                        <td class="text-right tabular-nums">{{ x.nouveauPrix === null ? "Sur demande" : (enEuros(x.nouveauPrix) | currency: "EUR" : "symbol" : "1.2-4") }}</td>
                      </tr>
                    }
                  </tbody>
                </table>
              </div>
            }
            <div class="flex justify-between gap-3">
              <button type="button" class="btn btn-secondary" (click)="etape.set('correspondance')">Modifier la correspondance</button>
              <button type="button" class="btn btn-primary" data-import="importer" [disabled]="!!a.blocage || travail()" (click)="importer()">Importer</button>
            </div>
          </div>
        }
      }
      @case ("termine") {
        @if (bilan(); as b) {
          <div class="card p-6" data-import="bilan">
            <p class="text-lg font-semibold text-zinc-900">Import terminé</p>
            <p class="mt-2 text-sm text-zinc-600" data-import="resume">
              {{ b.compteurs.crees }} créé(s), {{ b.compteurs.modifies }} modifié(s), {{ b.compteurs.inchanges }} inchangé(s),
              {{ b.compteurs.reactives }} réactivé(s), {{ b.compteurs.archives }} archivé(s) ; {{ b.compteurs.erreurs }} ligne(s) en erreur.
            </p>
            @if (b.import.sauvegarde; as s) {
              <p class="mt-1 text-xs text-zinc-500">Copie de la base faite avant l'import : {{ s }}</p>
            }
            @if (b.ouvragesTouches.length) {
              <p class="mt-3 text-sm text-amber-800" data-import="bilan-ouvrages">
                {{ b.ouvragesTouches.length }} composant(s) d'ouvrage archivé(s) :
                @for (o of b.ouvragesTouches; track o.ouvrageId + "/" + o.composant; let last = $last) {
                  <a [routerLink]="['/bibliotheque', o.ouvrageId]" class="underline">{{ o.designation }}</a> ({{ o.composant }}){{ last ? "." : ", " }}
                }
              </p>
            }
            <a [routerLink]="['/catalogues-fournisseurs', id()]" class="btn btn-primary mt-5" data-import="voir">Voir le catalogue</a>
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
    { id: "fichier", libelle: "Fichier" },
    { id: "correspondance", libelle: "Correspondance" },
    { id: "apercu", libelle: "Aperçu" },
    { id: "termine", libelle: "Import" },
  ];
  protected readonly champs = CHAMPS;
  protected readonly encodages = ENCODAGES;
  protected readonly separateurs = [";", ",", "\\t", "|"];
  protected readonly libelleSeparateur = libelleSeparateur;
  protected readonly alerteArchivage = alerteArchivage;
  protected readonly enEuros = enEuros;
  protected readonly libelleAction: Record<string, string> = {
    creation: "Créé",
    modification: "Modifié",
    reactivation: "Réactivé",
    inchange: "Inchangé",
    ignore: "Arrêté",
  };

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
      titre: "Fichier de tarifs du fournisseur",
      filtres: [
        { name: "Tarifs (Excel, CSV)", extensions: ["xlsx", "xls", "csv", "txt"] },
        { name: "Tous les fichiers", extensions: ["*"] },
      ],
    });
    if (!chemin) return;
    this.chemin = chemin;
    const infos = await this.occupe("Lecture du fichier…", () => this.service.analyser(this.id(), chemin, null));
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
    const infos = await this.occupe("Lecture du fichier…", () => this.service.analyser(this.id(), chemin, lecture));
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
    const apercu = await this.occupe("Analyse du fichier…", () => this.service.apercu(this.id(), chemin, r, this.partiel()));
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
      { cle: "lignes", libelle: "Lignes lues", valeur: c.lignes },
      { cle: "crees", libelle: "Créés", valeur: c.crees },
      { cle: "modifies", libelle: "Modifiés", valeur: c.modifies },
      { cle: "inchanges", libelle: "Inchangés", valeur: c.inchanges },
      { cle: "reactives", libelle: "Réactivés", valeur: c.reactives },
      { cle: "archives", libelle: "Archivés", valeur: c.archives },
      { cle: "familles", libelle: "Familles créées", valeur: c.famillesCreees },
      { cle: "erreurs", libelle: "Lignes en erreur", valeur: c.erreurs },
      { cle: "sans-prix", libelle: "Sans prix", valeur: c.sansPrix },
      { cle: "arretes", libelle: "Arrêtés", valeur: c.arretes },
      { cle: "arrondis", libelle: "Prix arrondis", valeur: c.prixArrondis },
      { cle: "avertissements", libelle: "Valeurs ignorées", valeur: c.avertissements },
    ];
  }

  protected async importer(): Promise<void> {
    const r = this.reglagesComplets();
    const a = this.apercu();
    const chemin = this.chemin;
    if (!r || !a || !chemin) return;
    const bilan = await this.occupe("Import en cours… (copie de sécurité de la base, puis écriture)", () =>
      this.service.importer(this.id(), chemin, r, this.partiel(), a.signature),
    );
    if (bilan) {
      this.bilan.set(bilan);
      this.etape.set("termine");
      void this.service.charger();
    }
  }
}
