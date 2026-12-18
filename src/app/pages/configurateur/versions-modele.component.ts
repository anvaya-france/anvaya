import { ChangeDetectionStrategy, Component, computed, effect, inject, input, output, signal, untracked } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { RouterLink } from "@angular/router";

import { versErreurApp } from "../../core/commande";
import { EtatPublication, ResultatCas, VersionModele } from "../../core/configurateur/admin.model";
import { ConfigurateurAdminService } from "../../core/configurateur/admin.service";
import { jourFr, libelleEtatVersion, libelleStatutCas, publicationBloquee } from "../../core/configurateur/publication.logique";
import { IconComponent } from "../../shared/icon.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";

/**
 * Versions publiées d'un modèle (onglet « Versions » de l'éditeur, étape U2) : publier le
 * brouillon (cas de test rejoués d'abord, date d'effet), republier une ancienne version (retour
 * arrière), annuler une version programmée.
 */
@Component({
  selector: "app-versions-modele",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [FormsModule, IconComponent, RouterLink],
  template: `
    @if (etat(); as e) {
      <div class="space-y-5" data-modele="versions">
        <div class="card p-5">
          <div class="flex flex-wrap items-start justify-between gap-4">
            <div class="max-w-2xl">
              <h2 class="text-base font-semibold text-zinc-900" i18n="Publication d'un modèle de configuration">Publication</h2>
              <p class="mt-1 text-sm text-zinc-600" i18n>
                Les devis utilisent la version en vigueur à leur date. Ce que vous enregistrez dans l'éditeur reste un brouillon, essayé dans « Essayer », jusqu'à la
                publication suivante. Un article jamais publié suit ce qui est enregistré.
              </p>
              <a class="mt-1 inline-block text-sm font-medium text-brand-700 hover:underline" routerLink="/operations-prix" [queryParams]="{ modele: modeleId() }" data-versions="operations-prix">
                <ng-container i18n="Lien vers les opérations de prix">Changer les prix de ce modèle (tableaux, plus-values)…</ng-container>
              </a>
            </div>
            @if (!formulaire()) {
              <button type="button" class="btn btn-primary" data-versions="publier" [disabled]="!e.articles.length" (click)="ouvrirPublication()">
                <app-icon name="send" class="size-4" />
                <ng-container i18n="Bouton qui ouvre la publication d'un modèle">Publier…</ng-container>
              </button>
            }
          </div>

          <table class="data-table mt-4" data-versions="articles">
            <thead>
              <tr>
                <th i18n="Colonne, article d'un modèle de configuration">Article</th>
                <th i18n="Colonne, version publiée en vigueur">Version en vigueur</th>
                <th i18n="Colonne, état du brouillon d'un modèle">Brouillon</th>
              </tr>
            </thead>
            <tbody>
              @for (a of e.articles; track a.articleId) {
                <tr [attr.data-article-publication]="a.code">
                  <td>{{ a.designation }} <span class="font-mono text-xs text-zinc-500">{{ a.code }}</span></td>
                  <td>
                    @if (a.version === null) {
                      <ng-container i18n="accord avec « article »|Article jamais publié dans un modèle de configuration">Jamais publié</ng-container>
                    } @else {
                      <ng-container i18n="Version publiée d'un modèle de configuration">Version {{ a.version // i18n(ph="numero") }}</ng-container>
                    }
                  </td>
                  <td [class]="a.modifie ? 'text-amber-800' : 'text-zinc-500'">
                    @if (a.version === null) {
                      <ng-container i18n="accord avec « brouillon »|Brouillon d'un article jamais publié">Utilisé par les devis</ng-container>
                    } @else if (a.modifie) {
                      <ng-container i18n="Brouillon d'un modèle modifié depuis la publication">Modifications non publiées</ng-container>
                    } @else {
                      <ng-container i18n="accord avec « brouillon »|Brouillon identique à la version publiée">Identique</ng-container>
                    }
                  </td>
                </tr>
              }
            </tbody>
          </table>

          @if (formulaire()) {
            <div class="mt-5 rounded-lg border border-zinc-200 bg-zinc-50 p-4" data-versions="formulaire">
              <h3 class="text-sm font-semibold text-zinc-900">
                @if (formulaire()!.reprise; as reprise) {
                  <ng-container i18n="Titre du formulaire de publication">Republier la version {{ reprise.numero // i18n(ph="numero") }}</ng-container>
                } @else {
                  <ng-container i18n="Titre du formulaire de publication">Publier le brouillon</ng-container>
                }
              </h3>
              <div class="mt-3 grid gap-4 sm:grid-cols-3">
                <label class="block text-sm">
                  <span class="font-medium text-zinc-700" i18n="Date d'entrée en vigueur d'une version">Date d'effet</span>
                  <input id="publication-date" type="date" class="input mt-1" [min]="e.aujourdhui" [(ngModel)]="dateEffet" />
                  @if (erreurs()["dateEffet"]; as m) {
                    <span class="champ-erreur" data-erreur="dateEffet">{{ m }}</span>
                  }
                </label>
                @if (remplacante(e); as v) {
                  <p class="text-sm text-amber-800 sm:col-span-3" data-versions="remplacee" i18n>
                    La version {{ v.numero // i18n(ph="numero") }}, programmée le {{ jourFr(v.dateEffet) // i18n(ph="date") }}, remplacera celle-ci ce jour-là : annulez-la si elle n'est plus voulue.
                  </p>
                }
                <label class="block text-sm sm:col-span-2">
                  <span class="font-medium text-zinc-700" i18n="Note d'une version publiée">Note</span>
                  <input id="publication-note" class="input mt-1" [(ngModel)]="note" placeholder="Ce qui change (facultatif)" i18n-placeholder="Note d'une version publiée" />
                </label>
              </div>
              @if (!formulaire()!.reprise) {
                @if (tests(); as t) {
                  @if (t.length) {
                    <ul class="mt-3 space-y-0.5 text-sm" data-versions="tests">
                      @for (r of t; track r.casId) {
                        <li [class]="r.statut === 'ok' ? 'text-emerald-700' : 'text-red-700'" [attr.data-test-publication]="r.statut">
                          @if (r.message) {
                            <ng-container i18n="Résultat d'un cas de test, avec son message">{{ r.nom // i18n(ph="cas") }} : {{ libelleStatutCas(r.statut) // i18n(ph="resultat") }} ({{ r.message // i18n(ph="message") }})</ng-container>
                          } @else {
                            <ng-container i18n="Résultat d'un cas de test">{{ r.nom // i18n(ph="cas") }} : {{ libelleStatutCas(r.statut) // i18n(ph="resultat") }}</ng-container>
                          }
                        </li>
                      }
                    </ul>
                    @if (bloquee()) {
                      <p class="mt-2 text-sm text-red-700" data-versions="bloquee" i18n>
                        Publication bloquée : corrigez le modèle, ou acceptez les nouveaux prix dans l'onglet « Tests ».
                      </p>
                    }
                  } @else {
                    <p class="mt-3 text-sm text-zinc-500" data-versions="sans-tests" i18n>Aucun cas de test : rien ne vérifie les prix avant la publication.</p>
                  }
                } @else {
                  <p class="mt-3 text-sm text-zinc-500" i18n>Cas de test en cours…</p>
                }
              } @else {
                <p class="mt-3 text-sm text-zinc-600" i18n>La version {{ formulaire()!.reprise!.numero // i18n(ph="numero") }} est reprise telle quelle : les cas de test ne la bloquent pas.</p>
              }
              @if (erreurs()["tests"] ?? erreurs()["modele"]; as m) {
                <p class="mt-2 text-sm text-red-700" data-erreur="publication">{{ m }}</p>
              }
              <div class="mt-4 flex gap-3">
                <button
                  type="button"
                  class="btn btn-primary"
                  [attr.data-action]="formulaire()!.reprise ? 'republier-version' : 'publier-modele'"
                  [disabled]="envoi() || (!formulaire()!.reprise && (tests() === null || bloquee()))"
                  (click)="confirmerPublication()"
                >
                  @if (envoi()) {
                    <ng-container i18n="Publication d'un modèle en cours">Publication…</ng-container>
                  } @else if (formulaire()!.reprise) {
                    <ng-container i18n="Bouton qui republie une ancienne version">Republier</ng-container>
                  } @else {
                    <ng-container i18n="Bouton qui publie le brouillon d'un modèle">Publier</ng-container>
                  }
                </button>
                <button type="button" class="btn btn-secondary" data-versions="annuler-formulaire" (click)="formulaire.set(null)" i18n="bouton annuler|">Annuler</button>
              </div>
            </div>
          }
        </div>

        <div class="card p-5">
          <h2 class="text-base font-semibold text-zinc-900" i18n>Versions publiées</h2>
          @if (!e.versions.length) {
            <p class="mt-2 text-sm text-zinc-500" data-versions="aucune" i18n>Aucune version : les devis utilisent ce qui est enregistré.</p>
          } @else {
            <table class="data-table mt-3" data-versions="liste">
              <thead>
                <tr>
                  <th i18n="Colonne, numéro de version">Version</th>
                  <th i18n="Date d'entrée en vigueur d'une version">Date d'effet</th>
                  <th i18n="Colonne, date de publication d'une version">Publiée le</th>
                  <th i18n="Note d'une version publiée">Note</th>
                  <th i18n="Colonne, état d'une version publiée">État</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                @for (v of e.versions; track v.id) {
                  <tr [attr.data-version]="v.numero" [attr.data-etat-version]="v.etat">
                    <td class="font-medium tabular-nums">{{ v.numero }}</td>
                    <td class="tabular-nums">{{ jourFr(v.dateEffet) }}</td>
                    <td class="tabular-nums text-zinc-600">{{ jourFr(v.publieLe) }}</td>
                    <td class="text-zinc-600">{{ v.note ?? "" }}</td>
                    <td>
                      <span [class]="v.etat === 'en_vigueur' ? 'font-medium text-emerald-700' : v.etat === 'programmee' ? 'text-sky-700' : 'text-zinc-500'">
                        {{ libelleEtatVersion(v.etat) }}
                      </span>
                    </td>
                    <td class="text-right whitespace-nowrap">
                      @if (v.etat === "programmee") {
                        <button type="button" class="text-sm text-zinc-600 hover:underline" data-action="annuler-version" (click)="annuler(v)" i18n="Bouton qui annule une version programmée">Annuler la publication</button>
                      } @else if (v.etat === "ancienne") {
                        <button type="button" class="text-sm font-medium text-brand-700 hover:underline" data-versions="republier" (click)="ouvrirReprise(v)" i18n="Bouton qui ouvre la republication d'une ancienne version">Republier…</button>
                      }
                    </td>
                  </tr>
                }
              </tbody>
            </table>
          }
        </div>
      </div>
    }
  `,
})
export class VersionsModeleComponent {
  private readonly service = inject(ConfigurateurAdminService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  readonly modeleId = input.required<number>();
  /** Incrémenté par l'éditeur quand le brouillon change (relire l'état). */
  readonly version = input(0);
  /** Une version a été publiée, republiée ou annulée. */
  readonly change = output<void>();

  protected readonly etat = signal<EtatPublication | null>(null);
  /** Formulaire ouvert : publier le brouillon, ou republier une ancienne version. */
  protected readonly formulaire = signal<{ reprise: VersionModele | null } | null>(null);
  protected readonly tests = signal<ResultatCas[] | null>(null);
  protected readonly bloquee = computed(() => publicationBloquee(this.tests() ?? []));
  protected readonly erreurs = signal<Record<string, string>>({});
  protected readonly envoi = signal(false);
  protected dateEffet = "";

  /** Une version programmée plus tard que la date choisie la remplacera à sa date (audit). */
  protected remplacante(e: EtatPublication): VersionModele | null {
    const date = this.dateEffet || e.aujourdhui;
    return e.versions.filter((v) => v.etat === "programmee" && v.dateEffet > date).sort((a, b) => a.dateEffet.localeCompare(b.dateEffet))[0] ?? null;
  }
  protected note = "";

  protected readonly jourFr = jourFr;
  protected readonly libelleEtatVersion = libelleEtatVersion;
  protected readonly libelleStatutCas = libelleStatutCas;

  constructor() {
    effect(() => {
      this.modeleId();
      this.version();
      untracked(() => void this.charger());
    });
  }

  private async charger(): Promise<void> {
    try {
      this.etat.set(await this.service.etatPublication(this.modeleId()));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  private ouvrir(reprise: VersionModele | null): void {
    this.dateEffet = this.etat()?.aujourdhui ?? "";
    this.note = "";
    this.erreurs.set({});
    this.formulaire.set({ reprise });
  }

  /** Publier le brouillon : les cas de test sont rejoués d'abord. */
  protected async ouvrirPublication(): Promise<void> {
    this.ouvrir(null);
    this.tests.set(null);
    try {
      this.tests.set(await this.service.lancerCasTest(this.modeleId()));
    } catch (e) {
      // Les cas n'ont pas pu être rejoués : « Publier » reste inactif (audit : une liste vide
      // laissait publier sans contrôle).
      this.notifications.erreur(versErreurApp(e).message);
      this.tests.set(null);
    }
  }

  protected ouvrirReprise(v: VersionModele): void {
    this.ouvrir(v);
  }

  protected async confirmerPublication(): Promise<void> {
    const f = this.formulaire();
    if (!f) return;
    this.envoi.set(true);
    this.erreurs.set({});
    try {
      const date = this.dateEffet || null;
      const note = this.note.trim() || null;
      const v = f.reprise ? await this.service.republier(f.reprise.id, date, note) : await this.service.publier(this.modeleId(), date, note);
      this.notifications.succes(
        v.etat === "programmee"
          ? $localize`:Publication d'un modèle:Version ${v.numero}:numero: publiée : en vigueur le ${jourFr(v.dateEffet)}:date:.`
          : $localize`:Publication d'un modèle:Version ${v.numero}:numero: publiée : les devis l'utilisent dès maintenant.`,
      );
      this.formulaire.set(null);
      await this.charger();
      this.change.emit();
    } catch (e) {
      const erreur = versErreurApp(e);
      this.erreurs.set({ [erreur.champ ?? "modele"]: erreur.message });
      if (!erreur.champ) this.notifications.erreur(erreur.message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected async annuler(v: VersionModele): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`:Annulation d'une version programmée:Annuler la version ${v.numero}:numero: ?`,
      message: $localize`:Annulation d'une version programmée:Elle devait entrer en vigueur le ${jourFr(v.dateEffet)}:date:. Son numéro ne sera pas réutilisé.`,
      libelleConfirmer: $localize`:Bouton qui annule une version programmée:Annuler la publication`,
    });
    if (!ok) return;
    try {
      await this.service.annulerVersion(v.id);
      this.notifications.succes($localize`:Annulation d'une version programmée:Version ${v.numero}:numero: annulée.`);
      await this.charger();
      this.change.emit();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
