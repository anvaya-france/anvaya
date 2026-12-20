import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { RouterLink } from "@angular/router";

import { versErreurApp } from "../../core/commande";
import {
  AnalyseImport,
  ApercuExport,
  BilanExport,
  BilanImportCompta,
  ComptesTiers,
  DemandeExportCompta,
  EchangeComptable,
  ExerciceCompta,
  FORMATS_EXPORT,
  FormatExportCompta,
  JournalRef,
  ModeImport,
  libelleFormatEchange,
  texteExercice,
} from "../../core/compta/compta.model";
import { ComptaService } from "../../core/compta/compta.service";
import { choisirFichierAEnregistrer, choisirFichierAOuvrir } from "../../core/dialogues";
import { afficherDansLeDossier } from "../../core/externe";
import { PreferencesService } from "../../core/preferences.service";
import { jourIso } from "../../core/reglements/reglements.logique";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";
import { OngletsComponent } from "../../shared/ui/onglets";
import { DateAppPipe } from "../../core/i18n/dates";
import { selonNombre } from "../../core/i18n/pluriel";

type Vue = "exporter" | "importer" | "historique";

/** Comptes de tiers retenus : une préférence de la société. */
const CLE_REGLAGES = "exports-comptables";

/**
 * Comptabilité › Échanges › « Exports et imports » (étape 10F, docs/comptabilite.md) : le FEC d'un
 * exercice, les fichiers pour le logiciel du comptable (EBP, Sage, Quadratus, Cegid), l'import
 * d'écritures (FEC, CSV ou Excel) et l'historique des échanges.
 */
@Component({
  selector: "app-echanges-comptables",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, FormsModule, RouterLink, IconComponent, PageHeaderComponent, OngletsComponent],
  template: `
    <app-page-header
      title="Exports et imports comptables"
      i18n-title
      subtitle="Le FEC, les fichiers pour le logiciel de votre comptable, l'import d'écritures."
      i18n-subtitle
    />
    <app-onglets class="mb-4" libelle="Échanges" i18n-libelle="Libellé accessible des onglets des échanges comptables" parametre="vue" [onglets]="onglets" [actif]="vue()" (actifChange)="changerVue($any($event))" />
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert" data-echanges="erreur">{{ message }}</div>
    }

    @if (vue() === "exporter") {
      <section class="card mb-4 grid gap-4 p-5 text-sm sm:grid-cols-2 lg:grid-cols-3">
        <label class="flex flex-col gap-1 text-zinc-600 lg:col-span-3">
          <ng-container i18n="Champ, format du fichier exporté">Format</ng-container>
          <select class="input" data-champ="format" [ngModel]="format()" (ngModelChange)="format.set($event); apercevoir()">
            @for (f of formats; track f.id) {
              <option [ngValue]="f.id">{{ f.libelle }}</option>
            }
          </select>
        </label>
        @if (estFec()) {
          <label class="flex flex-col gap-1 text-zinc-600">
            <ng-container i18n="Champ, exercice comptable">Exercice</ng-container>
            <select class="input" data-champ="exercice" [ngModel]="exerciceId()" (ngModelChange)="exerciceId.set($event); apercevoir()">
              @for (x of exercices(); track x.id) {
                <option [ngValue]="x.id">{{ periode(x) }}</option>
              }
            </select>
          </label>
        } @else {
          <label class="flex flex-col gap-1 text-zinc-600">
            <ng-container i18n="Début d'une période">Du</ng-container>
            <input type="date" class="input" data-champ="du" [ngModel]="du()" (ngModelChange)="du.set($event); apercevoir()" />
          </label>
          <label class="flex flex-col gap-1 text-zinc-600">
            <ng-container i18n="Fin d'une période">Au</ng-container>
            <input type="date" class="input" data-champ="au" [ngModel]="au()" (ngModelChange)="au.set($event); apercevoir()" />
          </label>
          <label class="flex flex-col gap-1 text-zinc-600">
            <ng-container i18n="journal comptable|Champ">Journal</ng-container>
            <select class="input" data-champ="journal" [ngModel]="journal()" (ngModelChange)="journal.set($event); apercevoir()">
              <option [ngValue]="null" i18n="accord avec « journal »|Choix de tous les journaux">Tous</option>
              @for (j of journaux(); track j.code) {
                <option [ngValue]="j.code">{{ j.code }} · {{ j.libelle }}</option>
              }
            </select>
          </label>
          <label class="flex flex-col gap-1 text-zinc-600">
            <ng-container i18n>Comptes des clients et fournisseurs</ng-container>
            <select class="input" data-champ="tiers" [ngModel]="tiers()" (ngModelChange)="tiers.set($event); retenir(); apercevoir()">
              <option ngValue="collectif" i18n="Comptes de tiers collectifs">Collectifs (411, 401)</option>
              <option ngValue="auxiliaire" i18n="Comptes de tiers auxiliaires">Auxiliaires (code du client ou du fournisseur)</option>
            </select>
          </label>
          <label class="flex items-center gap-2 pt-6 text-zinc-700">
            <input type="checkbox" class="size-4 accent-brand-600" data-champ="nouvelles" [ngModel]="nouvelles()" (ngModelChange)="nouvelles.set($event); apercevoir()" />
            <ng-container i18n="écriture comptable|Case à cocher de l'export">Nouvelles écritures seulement (pas encore exportées)</ng-container>
          </label>
        }
      </section>
      @if (apercu(); as a) {
        <section class="card mb-4 p-5 text-sm" data-echanges="apercu">
          <p class="text-zinc-900" i18n="écriture comptable|Aperçu de l'export">
            <span class="font-semibold" data-apercu-export="ecritures">{{ a.ecritures // i18n(ph="nombre") }}</span>
            {a.ecritures, plural, one {écriture} other {écritures}} ({{ a.lignes // i18n(ph="lignes") }} lignes) du
            {{ a.du | dateApp: "courte" // i18n(ph="du") }} au {{ a.au | dateApp: "courte" // i18n(ph="au") }} · fichier
            <span class="font-mono">{{ a.nomFichier // i18n(ph="fichier") }}</span>
          </p>
          @if (a.nonValidees > 0 && format() !== "fec_provisoire") {
            <p class="mt-2 text-amber-800" data-echanges="non-validees">
              @if (estFec()) {
                <ng-container i18n="validation des écritures|Export du FEC, des écritures de la période ne sont pas validées">{a.nonValidees, plural,
                  one {{{ a.nonValidees }} écriture de la période n'est pas encore validée : le FEC définitif l'attend.}
                  other {{{ a.nonValidees }} écritures de la période ne sont pas encore validées : le FEC définitif les attend.}
                }</ng-container>
              } @else {
                <ng-container i18n="validation des écritures|Export, des écritures de la période ne sont pas validées">{a.nonValidees, plural,
                  one {{{ a.nonValidees }} écriture de la période n'est pas encore validée : elle ne part pas.}
                  other {{{ a.nonValidees }} écritures de la période ne sont pas encore validées : elles ne partent pas.}
                }</ng-container>
              }
              <a routerLink="/validation-ecritures" class="font-medium underline" i18n="validation des écritures|Lien vers l'écran de validation">Valider les écritures</a>
            </p>
          }
          @if (format() === "fec_provisoire") {
            <p class="mt-2 text-zinc-600" i18n="validation des écritures|Aide sur le FEC provisoire">FEC provisoire : les écritures pas encore validées y sont numérotées P000001… ; ce n'est pas le FEC à remettre à l'administration.</p>
          }
          @for (e of a.erreurs; track $index) {
            <p class="mt-1 text-rose-700" data-echanges="erreur-export">{{ e }}</p>
          }
          <div class="mt-4 flex justify-end">
            <button type="button" class="btn btn-primary" data-action="exporter-compta" [disabled]="envoi() || a.ecritures === 0 || a.erreurs.length > 0" (click)="exporter()">
              <app-icon name="download" class="size-4" />
              <ng-container i18n="Bouton qui exporte les écritures">Exporter…</ng-container>
            </button>
          </div>
        </section>
      }
      @if (bilanExport(); as b) {
        <div class="rounded-lg border border-emerald-200 bg-emerald-50 p-4 text-sm text-emerald-900" role="status" data-echanges="bilan-export">
          <ng-container i18n="écriture comptable|Bilan de l'export">{b.ecritures, plural,
            one {{{ b.ecritures }} écriture exportée dans {{ b.fichier }}.}
            other {{{ b.ecritures }} écritures exportées dans {{ b.fichier }}.}
          }</ng-container>
          @if (chemin(); as c) {
            <button type="button" class="ml-2 font-medium underline" (click)="afficher(c)" i18n="Bouton qui montre le fichier exporté dans son dossier">Afficher</button>
          }
        </div>
      }
    }

    @if (vue() === "importer") {
      <section class="card mb-4 p-5 text-sm">
        <p class="text-zinc-600" i18n="solde comptable|Aide de l'import d'écritures ; la traduction cite les en-têtes de colonnes dans sa langue, reconnus à l'import (Journal, Date, Reference, Account, Description, Debit, Credit, Third party, Due date, Amount, Direction ; Diario, Fecha, Documento, Cuenta, Concepto, Debe, Haber, Tercero, Vencimiento, Importe, Sentido)">
          Un FEC (d'un autre logiciel, ou de l'exercice précédent pour reprendre ses soldes en à-nouveaux), ou un tableau CSV ou Excel aux colonnes
          Journal, Date, Pièce, Compte, Libellé, Débit, Crédit (Tiers et Échéance facultatives ; Montant et Sens à la place de Débit et Crédit). Les mêmes colonnes en anglais ou en espagnol sont aussi reconnues.
        </p>
        <button type="button" class="btn btn-secondary mt-3" data-action="choisir-import" [disabled]="envoi()" (click)="choisirImport()">
          <app-icon name="upload" class="size-4" />
          <ng-container i18n>Choisir un fichier…</ng-container>
        </button>
      </section>
      @if (analyse(); as a) {
        <section class="card mb-4 p-5 text-sm" data-echanges="analyse">
          <h2 class="font-semibold text-zinc-900">
            @if (a.format === "fec") {
              <ng-container i18n="Fichier importé au format FEC">{{ a.fichier // i18n(ph="fichier") }} · FEC</ng-container>
            } @else {
              <ng-container i18n="Fichier importé, tableau CSV ou Excel">{{ a.fichier // i18n(ph="fichier") }} · tableau</ng-container>
            }
          </h2>
          <p class="mt-1 text-zinc-600" data-analyse="resume">
            @if (a.du && a.au) {
              <ng-container i18n="écriture comptable|Analyse du fichier importé">{a.ecritures, plural,
                one {{{ a.ecritures }} écriture ({{ a.lignes }} lignes) du {{ a.du | dateApp: "courte" }} au {{ a.au | dateApp: "courte" }}}
                other {{{ a.ecritures }} écritures ({{ a.lignes }} lignes) du {{ a.du | dateApp: "courte" }} au {{ a.au | dateApp: "courte" }}}
              }</ng-container>
            } @else {
              <ng-container i18n="écriture comptable|Analyse du fichier importé, sans dates">{a.ecritures, plural,
                one {{{ a.ecritures }} écriture ({{ a.lignes }} lignes)}
                other {{{ a.ecritures }} écritures ({{ a.lignes }} lignes)}
              }</ng-container>
            }
          </p>
          @for (e of a.erreurs; track $index) {
            <p class="mt-1 text-rose-700" data-echanges="erreur-import">{{ e }}</p>
          }
          @if (!a.erreurs.length) {
            <fieldset class="mt-4">
              <legend class="font-medium text-zinc-900" i18n="Titre du choix de ce qu'on importe">Importer</legend>
              <label class="mt-2 flex items-center gap-2">
                <input type="radio" name="mode" value="ecritures" data-mode="ecritures" [ngModel]="mode()" (ngModelChange)="mode.set($event)" />
                <ng-container i18n="écriture comptable|Choix de l'import">Les écritures telles quelles</ng-container>
                @if (a.avantDebut > 0) {
                  <span class="text-amber-800" i18n="écriture comptable|Écritures refusées à l'import">{a.avantDebut, plural,
                    one {({{ a.avantDebut }} datée d'avant le début de la comptabilité, le {{ a.debut | dateApp: "courte" }} : refusée)}
                    other {({{ a.avantDebut }} datées d'avant le début de la comptabilité, le {{ a.debut | dateApp: "courte" }} : refusées)}
                  }</span>
                }
              </label>
              <label class="mt-1 flex items-center gap-2">
                <input type="radio" name="mode" value="a_nouveaux" data-mode="a_nouveaux" [ngModel]="mode()" (ngModelChange)="mode.set($event)" />
                <ng-container i18n="solde comptable|Choix de l'import"
                  >Les soldes en à-nouveaux au {{ a.debut | dateApp: "courte" // i18n(ph="date") }} (FEC de l'exercice précédent)</ng-container
                >
              </label>
            </fieldset>
            @if (mode() === "ecritures") {
              <table class="data-table mt-4">
                <thead>
                  <tr>
                    <th scope="col" i18n="journal comptable|Colonne">Journal du fichier</th>
                    <th scope="col" class="text-right" i18n="écriture comptable|Colonne">Écritures</th>
                    <th scope="col" i18n="journal comptable|Colonne">Journal d'anvaya</th>
                  </tr>
                </thead>
                <tbody>
                  @for (j of a.journaux; track j.code) {
                    <tr>
                      <td><span class="font-mono">{{ j.code }}</span> {{ j.libelle }}</td>
                      <td class="text-right tabular-nums">{{ j.ecritures }}</td>
                      <td>
                        <select class="input" [attr.data-journal-import]="j.code" [ngModel]="correspondance()[j.code]" (ngModelChange)="poserJournal(j.code, $event)">
                          @for (x of journaux(); track x.code) {
                            <option [ngValue]="x.code">{{ x.code }} · {{ x.libelle }}</option>
                          }
                        </select>
                      </td>
                    </tr>
                  }
                </tbody>
              </table>
            }
            @if (a.comptesACreer.length) {
              <p class="mt-3 text-zinc-600" i18n="Comptes créés par l'import, la liste suit">Comptes créés : {{ comptes(a) // i18n(ph="comptes") }}.</p>
            }
            @if (a.tiersInconnus.length) {
              <p class="mt-1 text-amber-800" i18n="La liste des codes suit">Clients ou fournisseurs inconnus (leurs lignes s'importent sans tiers) : {{ a.tiersInconnus.join(", ") // i18n(ph="codes") }}.</p>
            }
            <div class="mt-4 flex justify-end gap-2">
              <button type="button" class="btn btn-secondary" (click)="analyse.set(null)" i18n="bouton annuler|Bouton qui ferme l'analyse sans importer">Annuler</button>
              <button type="button" class="btn btn-primary" data-action="importer-compta" [disabled]="envoi()" (click)="importer()" i18n="Bouton qui lance l'import">Importer</button>
            </div>
          }
        </section>
      }
      @if (bilanImport(); as b) {
        <div class="rounded-lg border border-emerald-200 bg-emerald-50 p-4 text-sm text-emerald-900" role="status" data-echanges="bilan-import">
          <ng-container i18n="écriture comptable|Bilan de l'import">{b.ecritures, plural,
            one {{{ b.ecritures }} écriture importée ({{ b.lignes }} lignes)}
            other {{{ b.ecritures }} écritures importées ({{ b.lignes }} lignes)}
          }</ng-container>
          @if (b.comptesCrees) {
            · <ng-container i18n="Bilan de l'import">{b.comptesCrees, plural, one {{{ b.comptesCrees }} compte créé} other {{{ b.comptesCrees }} comptes créés}}</ng-container>
          }
          · <a routerLink="/ecritures" class="font-medium underline" i18n="écriture comptable|Lien vers la liste des écritures">Voir les écritures</a>
        </div>
      }
    }

    @if (vue() === "historique") {
      <section class="card overflow-x-auto" data-echanges="historique">
        <table class="data-table">
          <thead>
            <tr>
              <th scope="col" i18n="Colonne, date et heure de l'échange">Le</th>
              <th scope="col" i18n="Colonne, export ou import">Échange</th>
              <th scope="col" i18n="Colonne">Fichier</th>
              <th scope="col" i18n="Colonne">Période</th>
              <th scope="col" class="text-right" i18n="écriture comptable|Colonne">Écritures</th>
              <th scope="col"><span class="sr-only" i18n="Colonne des boutons d'action">Actions</span></th>
            </tr>
          </thead>
          <tbody>
            @for (x of echanges(); track x.id) {
              <tr [attr.data-echange]="x.format" [class.text-zinc-400]="x.annuleLe">
                <td class="text-sm">{{ x.creeLe | dateApp: "courteHeure" }}</td>
                <td class="text-sm">
                  @if (x.sens === "export") {
                    <ng-container i18n="Historique, export suivi de son format">Export · {{ libelle(x.format) // i18n(ph="format") }}</ng-container>
                  } @else {
                    <ng-container i18n="Historique, import suivi de son format">Import · {{ libelle(x.format) // i18n(ph="format") }}</ng-container>
                  }
                </td>
                <td class="text-sm">{{ x.fichier }}</td>
                <td class="text-sm">
                  @if (x.du && x.au) {
                    {{ x.du | dateApp: "courte" }} – {{ x.au | dateApp: "courte" }}
                  }
                </td>
                <td class="text-right tabular-nums">{{ x.ecritures }}</td>
                <td class="text-right text-sm">
                  @if (x.annuleLe) {
                    <ng-container i18n="accord avec « échange »|État d'un import annulé">Annulé</ng-container>
                  } @else if (x.annulable) {
                    <button type="button" class="text-brand-700 hover:underline" data-action="annuler-import" (click)="annuler(x)" i18n>Annuler l'import</button>
                  }
                </td>
              </tr>
            } @empty {
              <tr>
                <td colspan="6" class="py-8 text-center text-sm text-zinc-500" i18n>Aucun échange pour l'instant.</td>
              </tr>
            }
          </tbody>
        </table>
      </section>
    }
  `,
})
export class EchangesComptablesComponent {
  private readonly service = inject(ComptaService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly preferences = inject(PreferencesService);

  protected readonly vue = signal<Vue>("exporter");
  protected readonly onglets = [
    { id: "exporter", libelle: $localize`:Onglet des échanges comptables:Exporter` },
    { id: "importer", libelle: $localize`:Onglet des échanges comptables:Importer` },
    { id: "historique", libelle: $localize`:Onglet des échanges comptables:Historique` },
  ];
  protected readonly formats = FORMATS_EXPORT;
  protected readonly format = signal<FormatExportCompta>("fec");
  protected readonly exercices = signal<ExerciceCompta[]>([]);
  protected readonly exerciceId = signal<number | null>(null);
  protected readonly du = signal("");
  protected readonly au = signal("");
  protected readonly journal = signal<string | null>(null);
  protected readonly nouvelles = signal(false);
  protected readonly tiers = signal<ComptesTiers>("collectif");
  protected readonly journaux = signal<JournalRef[]>([]);
  protected readonly apercu = signal<ApercuExport | null>(null);
  protected readonly bilanExport = signal<BilanExport | null>(null);
  protected readonly chemin = signal<string | null>(null);
  protected readonly analyse = signal<AnalyseImport | null>(null);
  protected readonly mode = signal<ModeImport>("ecritures");
  protected readonly correspondance = signal<Record<string, string>>({});
  private cheminImport: string | null = null;
  protected readonly bilanImport = signal<BilanImportCompta | null>(null);
  protected readonly echanges = signal<EchangeComptable[]>([]);
  protected readonly erreur = signal<string | null>(null);
  protected readonly envoi = signal(false);

  protected readonly estFec = computed(() => this.formats.find((f) => f.id === this.format())?.fec ?? false);
  protected readonly periode = (x: ExerciceCompta) =>
    $localize`:validation des écritures|Exercice dans la liste de choix de l'export, avec ses écritures validées sur le total:Exercice ${texteExercice(`${x.dateDebut}|${x.dateFin}`)}:periode: (${x.validees}:validees:/${x.ecritures}:ecritures: validées)`;
  protected readonly libelle = libelleFormatEchange;
  protected readonly comptes = (a: AnalyseImport) => a.comptesACreer.map((c) => `${c.numero} ${c.libelle}`).join(", ");

  constructor() {
    void this.demarrer();
  }

  private async demarrer(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    try {
      const reglages = await this.preferences.lire<{ tiers?: ComptesTiers }>(CLE_REGLAGES, {});
      if (reglages.tiers) this.tiers.set(reglages.tiers);
      const [exercices, ref] = await Promise.all([this.service.exercices(), this.service.referentiel()]);
      this.exercices.set(exercices);
      this.journaux.set(ref.journaux.filter((j) => j.actif));
      const jour = jourIso();
      const courant = exercices.find((x) => x.dateDebut <= jour && jour <= x.dateFin) ?? exercices.at(-1);
      this.exerciceId.set(courant?.id ?? null);
      // Par défaut : le mois dernier.
      const [a, m] = jour.split("-").map(Number);
      const debut = new Date(Date.UTC(a, m - 2, 1));
      const fin = new Date(Date.UTC(a, m - 1, 0));
      this.du.set(debut.toISOString().slice(0, 10));
      this.au.set(fin.toISOString().slice(0, 10));
      await this.apercevoir();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected changerVue(vue: Vue): void {
    this.vue.set(vue);
    this.erreur.set(null);
    if (vue === "historique") void this.chargerHistorique();
    if (vue === "exporter") void this.apercevoir();
  }

  protected retenir(): void {
    void this.preferences.ecrire(CLE_REGLAGES, { tiers: this.tiers() }).catch(() => undefined);
  }

  private demande(): DemandeExportCompta {
    return {
      format: this.format(),
      exerciceId: this.exerciceId(),
      du: this.du() || null,
      au: this.au() || null,
      journal: this.journal(),
      nouvellesSeulement: this.nouvelles(),
      comptesTiers: this.tiers(),
    };
  }

  protected async apercevoir(): Promise<void> {
    this.bilanExport.set(null);
    try {
      this.apercu.set(await this.service.apercuExport(this.demande()));
      this.erreur.set(null);
    } catch (e) {
      this.apercu.set(null);
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected async exporter(): Promise<void> {
    const a = this.apercu();
    if (!a) return;
    const chemin = await choisirFichierAEnregistrer({
      titre: $localize`:Titre de la fenêtre d'enregistrement:Exporter les écritures`,
      nomParDefaut: a.nomFichier,
      filtres: [{ name: $localize`:Type de fichier dans la fenêtre d'enregistrement:Fichier texte`, extensions: ["txt"] }],
    });
    if (!chemin) return;
    this.envoi.set(true);
    try {
      this.bilanExport.set(await this.service.exporter(this.demande(), chemin));
      this.chemin.set(chemin);
      this.notifications.succes($localize`Export enregistré.`);
      this.apercu.set(await this.service.apercuExport(this.demande()));
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected afficher(chemin: string): void {
    void afficherDansLeDossier(chemin);
  }

  protected async choisirImport(): Promise<void> {
    const chemin = await choisirFichierAOuvrir({
      titre: $localize`:Titre de la fenêtre d'ouverture:Importer des écritures`,
      filtres: [{ name: $localize`:Type de fichier dans la fenêtre d'ouverture:FEC, CSV ou Excel`, extensions: ["txt", "csv", "xlsx", "xls"] }],
    });
    if (!chemin) return;
    this.cheminImport = chemin;
    this.bilanImport.set(null);
    try {
      const a = await this.service.analyserImport(chemin);
      this.analyse.set(a);
      this.correspondance.set(Object.fromEntries(a.journaux.map((j) => [j.code, j.propose])));
      this.mode.set(a.avantDebut > 0 && a.avantDebut === a.ecritures ? "a_nouveaux" : "ecritures");
      this.erreur.set(null);
    } catch (e) {
      this.analyse.set(null);
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected poserJournal(code: string, cible: string): void {
    this.correspondance.update((c) => ({ ...c, [code]: cible }));
  }

  protected async importer(): Promise<void> {
    if (!this.cheminImport) return;
    this.envoi.set(true);
    try {
      this.bilanImport.set(await this.service.importer(this.cheminImport, this.mode(), this.correspondance()));
      this.analyse.set(null);
      this.erreur.set(null);
      this.notifications.succes($localize`Écritures importées.`);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  private async chargerHistorique(): Promise<void> {
    try {
      this.echanges.set(await this.service.echanges());
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected async annuler(x: EchangeComptable): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Annuler cet import ?`,
      message: selonNombre(x.ecritures, {
        one: $localize`:écriture comptable|Confirmation de l'annulation d'un import:L'écriture importée de « ${x.fichier}:fichier: » est supprimée.`,
        other: $localize`:écriture comptable|Confirmation de l'annulation d'un import:Les ${x.ecritures}:nombre: écritures importées de « ${x.fichier}:fichier: » sont supprimées.`,
      }),
      libelleConfirmer: $localize`Annuler l'import`,
      danger: true,
    });
    if (!ok) return;
    try {
      const n = await this.service.annulerImport(x.id);
      this.notifications.succes(
        selonNombre(n, {
          one: $localize`:écriture comptable|Après l'annulation d'un import:${n}:nombre: écriture supprimée.`,
          other: $localize`:écriture comptable|Après l'annulation d'un import:${n}:nombre: écritures supprimées.`,
        }),
      );
      await this.chargerHistorique();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }
}
