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
              <h2 class="text-base font-semibold text-zinc-900">Publication</h2>
              <p class="mt-1 text-sm text-zinc-600">
                Les devis utilisent la version en vigueur à leur date. Ce que vous enregistrez dans l'éditeur reste un brouillon, essayé dans « Essayer », jusqu'à la
                publication suivante. Un article jamais publié suit ce qui est enregistré.
              </p>
              <a class="mt-1 inline-block text-sm font-medium text-brand-700 hover:underline" routerLink="/operations-prix" [queryParams]="{ modele: modeleId() }" data-versions="operations-prix">
                Changer les prix de ce modèle (tableaux, plus-values)…
              </a>
            </div>
            @if (!formulaire()) {
              <button type="button" class="btn btn-primary" data-versions="publier" [disabled]="!e.articles.length" (click)="ouvrirPublication()">
                <app-icon name="send" class="size-4" />
                Publier…
              </button>
            }
          </div>

          <table class="data-table mt-4" data-versions="articles">
            <thead>
              <tr>
                <th>Article</th>
                <th>Version en vigueur</th>
                <th>Brouillon</th>
              </tr>
            </thead>
            <tbody>
              @for (a of e.articles; track a.articleId) {
                <tr [attr.data-article-publication]="a.code">
                  <td>{{ a.designation }} <span class="font-mono text-xs text-zinc-500">{{ a.code }}</span></td>
                  <td>{{ a.version === null ? "Jamais publié" : "Version " + a.version }}</td>
                  <td [class]="a.modifie ? 'text-amber-800' : 'text-zinc-500'">
                    {{ a.version === null ? "Utilisé par les devis" : a.modifie ? "Modifications non publiées" : "Identique" }}
                  </td>
                </tr>
              }
            </tbody>
          </table>

          @if (formulaire()) {
            <div class="mt-5 rounded-lg border border-zinc-200 bg-zinc-50 p-4" data-versions="formulaire">
              <h3 class="text-sm font-semibold text-zinc-900">
                {{ formulaire()!.reprise ? "Republier la version " + formulaire()!.reprise!.numero : "Publier le brouillon" }}
              </h3>
              <div class="mt-3 grid gap-4 sm:grid-cols-3">
                <label class="block text-sm">
                  <span class="font-medium text-zinc-700">Date d'effet</span>
                  <input id="publication-date" type="date" class="input mt-1" [min]="e.aujourdhui" [(ngModel)]="dateEffet" />
                  @if (erreurs()["dateEffet"]; as m) {
                    <span class="champ-erreur" data-erreur="dateEffet">{{ m }}</span>
                  }
                </label>
                @if (remplacante(e); as v) {
                  <p class="text-sm text-amber-800 sm:col-span-3" data-versions="remplacee">
                    La version {{ v.numero }}, programmée le {{ jourFr(v.dateEffet) }}, remplacera celle-ci ce jour-là : annulez-la si elle n'est plus voulue.
                  </p>
                }
                <label class="block text-sm sm:col-span-2">
                  <span class="font-medium text-zinc-700">Note</span>
                  <input id="publication-note" class="input mt-1" [(ngModel)]="note" placeholder="Ce qui change (facultatif)" />
                </label>
              </div>
              @if (!formulaire()!.reprise) {
                @if (tests(); as t) {
                  @if (t.length) {
                    <ul class="mt-3 space-y-0.5 text-sm" data-versions="tests">
                      @for (r of t; track r.casId) {
                        <li [class]="r.statut === 'ok' ? 'text-emerald-700' : 'text-red-700'" [attr.data-test-publication]="r.statut">
                          {{ r.nom }} : {{ libelleStatutCas(r.statut) }}{{ r.message ? " (" + r.message + ")" : "" }}
                        </li>
                      }
                    </ul>
                    @if (bloquee()) {
                      <p class="mt-2 text-sm text-red-700" data-versions="bloquee">
                        Publication bloquée : corrigez le modèle, ou acceptez les nouveaux prix dans l'onglet « Tests ».
                      </p>
                    }
                  } @else {
                    <p class="mt-3 text-sm text-zinc-500" data-versions="sans-tests">Aucun cas de test : rien ne vérifie les prix avant la publication.</p>
                  }
                } @else {
                  <p class="mt-3 text-sm text-zinc-500">Cas de test en cours…</p>
                }
              } @else {
                <p class="mt-3 text-sm text-zinc-600">La version {{ formulaire()!.reprise!.numero }} est reprise telle quelle : les cas de test ne la bloquent pas.</p>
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
                  {{ envoi() ? "Publication…" : formulaire()!.reprise ? "Republier" : "Publier" }}
                </button>
                <button type="button" class="btn btn-secondary" data-versions="annuler-formulaire" (click)="formulaire.set(null)">Annuler</button>
              </div>
            </div>
          }
        </div>

        <div class="card p-5">
          <h2 class="text-base font-semibold text-zinc-900">Versions publiées</h2>
          @if (!e.versions.length) {
            <p class="mt-2 text-sm text-zinc-500" data-versions="aucune">Aucune version : les devis utilisent ce qui est enregistré.</p>
          } @else {
            <table class="data-table mt-3" data-versions="liste">
              <thead>
                <tr>
                  <th>Version</th>
                  <th>Date d'effet</th>
                  <th>Publiée le</th>
                  <th>Note</th>
                  <th>État</th>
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
                        <button type="button" class="text-sm text-zinc-600 hover:underline" data-action="annuler-version" (click)="annuler(v)">Annuler la publication</button>
                      } @else if (v.etat === "ancienne") {
                        <button type="button" class="text-sm font-medium text-brand-700 hover:underline" data-versions="republier" (click)="ouvrirReprise(v)">Republier…</button>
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
        v.etat === "programmee" ? `Version ${v.numero} publiée : en vigueur le ${jourFr(v.dateEffet)}.` : `Version ${v.numero} publiée : les devis l'utilisent dès maintenant.`,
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
      titre: `Annuler la version ${v.numero} ?`,
      message: `Elle devait entrer en vigueur le ${jourFr(v.dateEffet)}. Son numéro ne sera pas réutilisé.`,
      libelleConfirmer: "Annuler la publication",
    });
    if (!ok) return;
    try {
      await this.service.annulerVersion(v.id);
      this.notifications.succes(`Version ${v.numero} annulée.`);
      await this.charger();
      this.change.emit();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
