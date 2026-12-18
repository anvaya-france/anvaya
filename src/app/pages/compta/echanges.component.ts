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
    <app-page-header title="Exports et imports comptables" subtitle="Le FEC, les fichiers pour le logiciel de votre comptable, l'import d'écritures." />
    <app-onglets class="mb-4" libelle="Échanges" parametre="vue" [onglets]="onglets" [actif]="vue()" (actifChange)="changerVue($any($event))" />
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert" data-echanges="erreur">{{ message }}</div>
    }

    @if (vue() === "exporter") {
      <section class="card mb-4 grid gap-4 p-5 text-sm sm:grid-cols-2 lg:grid-cols-3">
        <label class="flex flex-col gap-1 text-zinc-600 lg:col-span-3">
          Format
          <select class="input" data-champ="format" [ngModel]="format()" (ngModelChange)="format.set($event); apercevoir()">
            @for (f of formats; track f.id) {
              <option [ngValue]="f.id">{{ f.libelle }}</option>
            }
          </select>
        </label>
        @if (estFec()) {
          <label class="flex flex-col gap-1 text-zinc-600">
            Exercice
            <select class="input" data-champ="exercice" [ngModel]="exerciceId()" (ngModelChange)="exerciceId.set($event); apercevoir()">
              @for (x of exercices(); track x.id) {
                <option [ngValue]="x.id">{{ periode(x) }}</option>
              }
            </select>
          </label>
        } @else {
          <label class="flex flex-col gap-1 text-zinc-600">
            Du
            <input type="date" class="input" data-champ="du" [ngModel]="du()" (ngModelChange)="du.set($event); apercevoir()" />
          </label>
          <label class="flex flex-col gap-1 text-zinc-600">
            Au
            <input type="date" class="input" data-champ="au" [ngModel]="au()" (ngModelChange)="au.set($event); apercevoir()" />
          </label>
          <label class="flex flex-col gap-1 text-zinc-600">
            Journal
            <select class="input" data-champ="journal" [ngModel]="journal()" (ngModelChange)="journal.set($event); apercevoir()">
              <option [ngValue]="null">Tous</option>
              @for (j of journaux(); track j.code) {
                <option [ngValue]="j.code">{{ j.code }} · {{ j.libelle }}</option>
              }
            </select>
          </label>
          <label class="flex flex-col gap-1 text-zinc-600">
            Comptes des clients et fournisseurs
            <select class="input" data-champ="tiers" [ngModel]="tiers()" (ngModelChange)="tiers.set($event); retenir(); apercevoir()">
              <option ngValue="collectif">Collectifs (411, 401)</option>
              <option ngValue="auxiliaire">Auxiliaires (code du client ou du fournisseur)</option>
            </select>
          </label>
          <label class="flex items-center gap-2 pt-6 text-zinc-700">
            <input type="checkbox" class="size-4 accent-brand-600" data-champ="nouvelles" [ngModel]="nouvelles()" (ngModelChange)="nouvelles.set($event); apercevoir()" />
            Nouvelles écritures seulement (pas encore exportées)
          </label>
        }
      </section>
      @if (apercu(); as a) {
        <section class="card mb-4 p-5 text-sm" data-echanges="apercu">
          <p class="text-zinc-900">
            <span class="font-semibold" data-apercu-export="ecritures">{{ a.ecritures }}</span> écriture{{ a.ecritures > 1 ? "s" : "" }} ({{ a.lignes }} lignes) du
            {{ a.du | dateApp: "courte" }} au {{ a.au | dateApp: "courte" }} · fichier <span class="font-mono">{{ a.nomFichier }}</span>
          </p>
          @if (a.nonValidees > 0 && format() !== "fec_provisoire") {
            <p class="mt-2 text-amber-800" data-echanges="non-validees">
              {{ a.nonValidees }} écriture{{ a.nonValidees > 1 ? "s" : "" }} de la période ne {{ a.nonValidees > 1 ? "sont" : "est" }} pas encore validée{{ a.nonValidees > 1 ? "s" : "" }} :
              {{ estFec() ? "le FEC définitif les attend" : "elles ne partent pas" }}.
              <a routerLink="/validation-ecritures" class="font-medium underline">Valider les écritures</a>
            </p>
          }
          @if (format() === "fec_provisoire") {
            <p class="mt-2 text-zinc-600">FEC provisoire : les écritures pas encore validées y sont numérotées P000001… ; ce n'est pas le FEC à remettre à l'administration.</p>
          }
          @for (e of a.erreurs; track $index) {
            <p class="mt-1 text-rose-700" data-echanges="erreur-export">{{ e }}</p>
          }
          <div class="mt-4 flex justify-end">
            <button type="button" class="btn btn-primary" data-action="exporter-compta" [disabled]="envoi() || a.ecritures === 0 || a.erreurs.length > 0" (click)="exporter()">
              <app-icon name="download" class="size-4" />
              Exporter…
            </button>
          </div>
        </section>
      }
      @if (bilanExport(); as b) {
        <div class="rounded-lg border border-emerald-200 bg-emerald-50 p-4 text-sm text-emerald-900" role="status" data-echanges="bilan-export">
          {{ b.ecritures }} écriture{{ b.ecritures > 1 ? "s" : "" }} exportée{{ b.ecritures > 1 ? "s" : "" }} dans {{ b.fichier }}.
          @if (chemin(); as c) {
            <button type="button" class="ml-2 font-medium underline" (click)="afficher(c)">Afficher</button>
          }
        </div>
      }
    }

    @if (vue() === "importer") {
      <section class="card mb-4 p-5 text-sm">
        <p class="text-zinc-600">
          Un FEC (d'un autre logiciel, ou de l'exercice précédent pour reprendre ses soldes en à-nouveaux), ou un tableau CSV ou Excel aux colonnes
          Journal, Date, Pièce, Compte, Libellé, Débit, Crédit (Tiers et Échéance facultatives).
        </p>
        <button type="button" class="btn btn-secondary mt-3" data-action="choisir-import" [disabled]="envoi()" (click)="choisirImport()">
          <app-icon name="upload" class="size-4" />
          Choisir un fichier…
        </button>
      </section>
      @if (analyse(); as a) {
        <section class="card mb-4 p-5 text-sm" data-echanges="analyse">
          <h2 class="font-semibold text-zinc-900">{{ a.fichier }} · {{ a.format === "fec" ? "FEC" : "tableau" }}</h2>
          <p class="mt-1 text-zinc-600" data-analyse="resume">
            {{ a.ecritures }} écriture{{ a.ecritures > 1 ? "s" : "" }} ({{ a.lignes }} lignes)
            @if (a.du && a.au) {
              du {{ a.du | dateApp: "courte" }} au {{ a.au | dateApp: "courte" }}
            }
          </p>
          @for (e of a.erreurs; track $index) {
            <p class="mt-1 text-rose-700" data-echanges="erreur-import">{{ e }}</p>
          }
          @if (!a.erreurs.length) {
            <fieldset class="mt-4">
              <legend class="font-medium text-zinc-900">Importer</legend>
              <label class="mt-2 flex items-center gap-2">
                <input type="radio" name="mode" value="ecritures" data-mode="ecritures" [ngModel]="mode()" (ngModelChange)="mode.set($event)" />
                Les écritures telles quelles
                @if (a.avantDebut > 0) {
                  <span class="text-amber-800">({{ a.avantDebut }} datée{{ a.avantDebut > 1 ? "s" : "" }} d'avant le début de la comptabilité, le {{ a.debut | dateApp: "courte" }} : refusées)</span>
                }
              </label>
              <label class="mt-1 flex items-center gap-2">
                <input type="radio" name="mode" value="a_nouveaux" data-mode="a_nouveaux" [ngModel]="mode()" (ngModelChange)="mode.set($event)" />
                Les soldes en à-nouveaux au {{ a.debut | dateApp: "courte" }} (FEC de l'exercice précédent)
              </label>
            </fieldset>
            @if (mode() === "ecritures") {
              <table class="data-table mt-4">
                <thead>
                  <tr>
                    <th scope="col">Journal du fichier</th>
                    <th scope="col" class="text-right">Écritures</th>
                    <th scope="col">Journal d'anvaya</th>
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
              <p class="mt-3 text-zinc-600">Comptes créés : {{ comptes(a) }}.</p>
            }
            @if (a.tiersInconnus.length) {
              <p class="mt-1 text-amber-800">Clients ou fournisseurs inconnus (leurs lignes s'importent sans tiers) : {{ a.tiersInconnus.join(", ") }}.</p>
            }
            <div class="mt-4 flex justify-end gap-2">
              <button type="button" class="btn btn-secondary" (click)="analyse.set(null)">Annuler</button>
              <button type="button" class="btn btn-primary" data-action="importer-compta" [disabled]="envoi()" (click)="importer()">Importer</button>
            </div>
          }
        </section>
      }
      @if (bilanImport(); as b) {
        <div class="rounded-lg border border-emerald-200 bg-emerald-50 p-4 text-sm text-emerald-900" role="status" data-echanges="bilan-import">
          {{ b.ecritures }} écriture{{ b.ecritures > 1 ? "s" : "" }} importée{{ b.ecritures > 1 ? "s" : "" }} ({{ b.lignes }} lignes)
          @if (b.comptesCrees) {
            · {{ b.comptesCrees }} compte{{ b.comptesCrees > 1 ? "s" : "" }} créé{{ b.comptesCrees > 1 ? "s" : "" }}
          }
          · <a routerLink="/ecritures" class="font-medium underline">Voir les écritures</a>
        </div>
      }
    }

    @if (vue() === "historique") {
      <section class="card overflow-x-auto" data-echanges="historique">
        <table class="data-table">
          <thead>
            <tr>
              <th scope="col">Le</th>
              <th scope="col">Échange</th>
              <th scope="col">Fichier</th>
              <th scope="col">Période</th>
              <th scope="col" class="text-right">Écritures</th>
              <th scope="col"><span class="sr-only">Actions</span></th>
            </tr>
          </thead>
          <tbody>
            @for (x of echanges(); track x.id) {
              <tr [attr.data-echange]="x.format" [class.text-zinc-400]="x.annuleLe">
                <td class="text-sm">{{ x.creeLe | dateApp: "courteHeure" }}</td>
                <td class="text-sm">{{ x.sens === "export" ? "Export" : "Import" }} · {{ libelle(x.format) }}</td>
                <td class="text-sm">{{ x.fichier }}</td>
                <td class="text-sm">
                  @if (x.du && x.au) {
                    {{ x.du | dateApp: "courte" }} – {{ x.au | dateApp: "courte" }}
                  }
                </td>
                <td class="text-right tabular-nums">{{ x.ecritures }}</td>
                <td class="text-right text-sm">
                  @if (x.annuleLe) {
                    Annulé
                  } @else if (x.annulable) {
                    <button type="button" class="text-brand-700 hover:underline" data-action="annuler-import" (click)="annuler(x)">Annuler l'import</button>
                  }
                </td>
              </tr>
            } @empty {
              <tr>
                <td colspan="6" class="py-8 text-center text-sm text-zinc-500">Aucun échange pour l'instant.</td>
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
    { id: "exporter", libelle: "Exporter" },
    { id: "importer", libelle: "Importer" },
    { id: "historique", libelle: "Historique" },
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
  protected readonly periode = (x: ExerciceCompta) => `Exercice ${texteExercice(`${x.dateDebut}|${x.dateFin}`)} (${x.validees}/${x.ecritures} validées)`;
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
    const chemin = await choisirFichierAEnregistrer({ titre: "Exporter les écritures", nomParDefaut: a.nomFichier, filtres: [{ name: "Fichier texte", extensions: ["txt"] }] });
    if (!chemin) return;
    this.envoi.set(true);
    try {
      this.bilanExport.set(await this.service.exporter(this.demande(), chemin));
      this.chemin.set(chemin);
      this.notifications.succes("Export enregistré.");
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
    const chemin = await choisirFichierAOuvrir({ titre: "Importer des écritures", filtres: [{ name: "FEC, CSV ou Excel", extensions: ["txt", "csv", "xlsx", "xls"] }] });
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
      this.notifications.succes("Écritures importées.");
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
      titre: "Annuler cet import ?",
      message: `Les ${x.ecritures} écritures importées de « ${x.fichier} » sont supprimées.`,
      libelleConfirmer: "Annuler l'import",
      danger: true,
    });
    if (!ok) return;
    try {
      const n = await this.service.annulerImport(x.id);
      this.notifications.succes(`${n} écriture${n > 1 ? "s" : ""} supprimée${n > 1 ? "s" : ""}.`);
      await this.chargerHistorique();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }
}
