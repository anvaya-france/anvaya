import { ChangeDetectionStrategy, Component, computed, effect, inject, input, signal, untracked } from "@angular/core";
import { FormsModule } from "@angular/forms";

import { versErreurApp } from "../../core/commande";
import { ecrireValeursStandard } from "../../core/configurateur/admin.logique";
import { LIBELLES_TYPE_QUESTION, ModePrixReponse } from "../../core/configurateur/admin.model";
import { LIBELLES_TYPE, TypeExpression } from "../../core/expressions/expression.model";
import { ConfigurateurAdminService } from "../../core/configurateur/admin.service";
import { parEtape, prixDeLaReponse, QuestionReglee, ReglagesSaisis, reglagesVersSaisie, ReponseReglee, saisieVersReglages } from "../../core/configurateur/reglages.logique";
import { ChampExpressionComponent } from "../../shared/expressions/champ-expression";
import { IconComponent } from "../../shared/icon.component";
import { NotificationService } from "../../shared/ui/notifications";

/**
 * Réglages d'un article pour son modèle (onglet « Articles » de l'éditeur de modèle, étape
 * C6b-2) : bornes et valeur par défaut des questions, réponses proposées, réponses de série,
 * prix propres, valeurs des variables. Vide : ce que dit le modèle.
 */
@Component({
  selector: "app-reglages-article",
  changeDetection: ChangeDetectionStrategy.OnPush,
  // Pendant l'enregistrement, la page ne se modifie pas : la réponse du serveur ne remplace
  // plus une frappe faite entre-temps (audit).
  host: { "[attr.inert]": "envoi() ? '' : null" },
  imports: [FormsModule, IconComponent, ChampExpressionComponent],
  template: `
    @if (saisie(); as s) {
      <div class="space-y-4" data-reglages="formulaire">
        <p class="text-sm text-zinc-500" i18n>
          Ce que « {{ s.designation // i18n(ph="designation") }} » change au modèle. Une case vide reprend la valeur du modèle, affichée en grisé. Une réponse de série est comprise dans le prix de
          base ; les autres sont comptées en plus.
        </p>
        @for (g of groupes(); track g.etape) {
          <section class="card p-5">
            <h3 class="mb-4 text-sm font-semibold text-zinc-900">{{ g.etape }}</h3>
            <div class="space-y-5">
              @for (x of g.questions; track x.q.questionId) {
                @let q = x.q;
                @let i = x.i;
                <div [attr.data-reglage-question]="q.code">
                  <div class="mb-2 flex flex-wrap items-baseline gap-2">
                    <span class="text-sm font-medium text-zinc-900">{{ q.libelle }}</span>
                    <span class="font-mono text-xs text-zinc-400">{{ q.code }}</span>
                    <span class="text-xs text-zinc-500">{{ libellesType[q.type] }}</span>
                  </div>
                  @if (erreur("questions." + i); as e) {
                    <p class="champ-erreur">{{ e }}</p>
                  }
                  @if (q.type === "nombre") {
                    <div class="grid gap-3 sm:grid-cols-3">
                      <label class="block text-sm">
                        <span class="text-zinc-600">
                          @if (q.unite) {
                            <ng-container i18n="Minimum d'une question numérique, avec son unité">Minimum ({{ q.unite // i18n(ph="unite") }})</ng-container>
                          } @else {
                            <ng-container i18n="Minimum d'une question numérique">Minimum</ng-container>
                          }
                        </span>
                        <input [id]="'reglage-min-' + q.code" class="input mt-1 text-right" inputmode="decimal" [placeholder]="q.minQuestion ?? '-'" [ngModel]="q.minTexte" (ngModelChange)="majQuestion(i, { minTexte: $event })" />
                        @if (erreur("questions." + i + ".min"); as e) {
                          <span class="champ-erreur" [attr.data-erreur]="'questions.' + i + '.min'">{{ e }}</span>
                        }
                      </label>
                      <label class="block text-sm">
                        <span class="text-zinc-600">
                          @if (q.unite) {
                            <ng-container i18n="Maximum d'une question numérique, avec son unité">Maximum ({{ q.unite // i18n(ph="unite") }})</ng-container>
                          } @else {
                            <ng-container i18n="Maximum d'une question numérique">Maximum</ng-container>
                          }
                        </span>
                        <input [id]="'reglage-max-' + q.code" class="input mt-1 text-right" inputmode="decimal" [placeholder]="q.maxQuestion ?? '-'" [ngModel]="q.maxTexte" (ngModelChange)="majQuestion(i, { maxTexte: $event })" />
                        @if (erreur("questions." + i + ".max"); as e) {
                          <span class="champ-erreur" [attr.data-erreur]="'questions.' + i + '.max'">{{ e }}</span>
                        }
                      </label>
                      <label class="block text-sm">
                        <span class="text-zinc-600" i18n="Valeur par défaut d'une question, propre à l'article">Par défaut</span>
                        <input [id]="'reglage-defaut-' + q.code" class="input mt-1 text-right" inputmode="decimal" [placeholder]="q.defautQuestion ?? '-'" [ngModel]="q.defaut ?? ''" (ngModelChange)="majQuestion(i, { defaut: $event || null })" />
                        @if (erreur("questions." + i + ".defaut"); as e) {
                          <span class="champ-erreur" [attr.data-erreur]="'questions.' + i + '.defaut'">{{ e }}</span>
                        }
                      </label>
                      <label class="block text-sm sm:col-span-2">
                        <span class="text-zinc-600" i18n>Valeurs standard (séparées par ;)</span>
                        <input
                          [id]="'reglage-standards-' + q.code"
                          class="input mt-1"
                          [placeholder]="ecrireValeursStandard(q.standardsModele) || textes.aucune"
                          [ngModel]="q.standardsTexte"
                          (ngModelChange)="majQuestion(i, { standardsTexte: $event })"
                        />
                        @if (erreur("questions." + i + ".valeursStandard"); as e) {
                          <span class="champ-erreur" [attr.data-erreur]="'questions.' + i + '.valeursStandard'">{{ e }}</span>
                        }
                      </label>
                      <label class="block text-sm">
                        <span class="text-zinc-600" i18n="Question numérique limitée à ses valeurs standard">Valeurs exactes</span>
                        <select [id]="'reglage-exactes-' + q.code" class="input mt-1" [ngModel]="q.valeursExactes" (ngModelChange)="majQuestion(i, { valeursExactes: $event })">
                          <option [ngValue]="null">
                            @if (q.exactesModele) {
                              <ng-container i18n="Réglage repris du modèle, qui vaut oui">Comme le modèle (oui)</ng-container>
                            } @else {
                              <ng-container i18n="Réglage repris du modèle, qui vaut non">Comme le modèle (non)</ng-container>
                            }
                          </option>
                          <option [ngValue]="true" i18n>Oui : seulement les valeurs standard</option>
                          <option [ngValue]="false" i18n="Réponse à « Valeurs exactes »">Non</option>
                        </select>
                      </label>
                    </div>
                  } @else if (q.type === "choix_unique" || q.type === "choix_multiple") {
                    <div class="mb-2 flex flex-wrap items-center gap-6">
                      <label class="inline-flex items-center gap-2 text-sm text-zinc-700">
                        <input [id]="'reglage-liste-' + q.code" type="checkbox" class="size-4 accent-brand-600" [ngModel]="q.liste" (ngModelChange)="majQuestion(i, { liste: $event })" />
                        <ng-container i18n>Seulement les réponses cochées</ng-container>
                      </label>
                      @if (q.type === "choix_unique") {
                        <label class="inline-flex items-center gap-2 text-sm text-zinc-700">
                          <ng-container i18n="Valeur par défaut d'une question, propre à l'article">Par défaut</ng-container>
                          <select [id]="'reglage-defaut-' + q.code" class="input w-56" [ngModel]="q.defaut" (ngModelChange)="majQuestion(i, { defaut: $event })">
                            <option [ngValue]="null" i18n="accord avec « réponse »|Réponse par défaut reprise du modèle">Celle du modèle</option>
                            @for (r of q.reponses; track r.reponseId) {
                              <option [ngValue]="r.code">{{ r.libelle }}</option>
                            }
                          </select>
                        </label>
                      }
                    </div>
                    @if (erreur("questions." + i + ".defaut"); as e) {
                      <p class="champ-erreur" [attr.data-erreur]="'questions.' + i + '.defaut'">{{ e }}</p>
                    }
                    @if (erreur("questions." + i + ".reponses"); as e) {
                      <p class="champ-erreur" [attr.data-erreur]="'questions.' + i + '.reponses'">{{ e }}</p>
                    }
                    <table class="w-full table-fixed text-sm">
                      <colgroup>
                        <col class="w-24" />
                        <col />
                        <col class="w-20" />
                        <col class="w-[28rem]" />
                      </colgroup>
                      <thead>
                        <tr class="text-left text-xs text-zinc-500">
                          <th class="py-1 font-normal" i18n="accord avec « réponse »|Colonne, réponse proposée pour cet article">Proposée</th>
                          <th class="py-1 font-normal" i18n="Colonne, réponse d'une question">Réponse</th>
                          <th class="py-1 font-normal" i18n="Colonne, réponse comprise dans le prix de base">De série</th>
                          <th class="py-1 font-normal" i18n>Prix pour cet article</th>
                        </tr>
                      </thead>
                      <tbody>
                        @for (r of q.reponses; track r.reponseId; let k = $index) {
                          @let cle = q.code + "-" + r.code;
                          <tr class="border-t border-zinc-100 align-top" [attr.data-reglage-reponse]="cle">
                            <td class="py-2">
                              <input
                                [id]="'reglage-proposee-' + cle"
                                type="checkbox"
                                class="size-4 accent-brand-600"
                                [disabled]="!q.liste"
                                [ngModel]="!q.liste || r.proposee"
                                (ngModelChange)="majReponse(i, k, { proposee: $event })"
                                [attr.aria-label]="textes.proposer(r.libelle)"
                              />
                            </td>
                            <td class="py-2">
                              {{ r.libelle }} <span class="font-mono text-xs text-zinc-400">{{ r.code }}</span>
                            </td>
                            <td class="py-2">
                              <input [id]="'reglage-serie-' + cle" type="checkbox" class="size-4 accent-brand-600" [ngModel]="r.deSerie" (ngModelChange)="majReponse(i, k, { deSerie: $event })" [attr.aria-label]="textes.deSerie(r.libelle)" />
                              @if (erreur("questions." + i + ".reponses." + k + ".deSerie"); as e) {
                                <span class="champ-erreur block" [attr.data-erreur]="'questions.' + i + '.reponses.' + k + '.deSerie'">{{ e }}</span>
                              }
                            </td>
                            <td class="py-2">
                              <div class="flex flex-wrap items-center gap-2">
                                <select [id]="'reglage-mode-' + cle" class="input w-64" [ngModel]="r.prix.mode" (ngModelChange)="majMode(i, k, $event)" [attr.aria-label]="textes.prixDe(r.libelle)">
                                  <option value="aucun">{{ prixDeLaReponse(r) }}</option>
                                  <option value="fixe" i18n>Prix fixe pour cet article</option>
                                  <option value="formule" i18n>Formule pour cet article</option>
                                </select>
                                @if (r.prix.mode === "fixe") {
                                  <input [id]="'reglage-prix-' + cle" class="input w-28 text-right" inputmode="decimal" [ngModel]="r.prixTexte" (ngModelChange)="majReponse(i, k, { prixTexte: $event })" placeholder="€ HT" i18n-placeholder="Prix en euros hors taxes" />
                                } @else if (r.prix.mode === "formule") {
                                  <div class="min-w-64 flex-1">
                                    <app-champ-expression [ngModel]="r.prix.formule ?? ''" (ngModelChange)="majFormule(i, k, $event)" usage="formule_grille" [lignes]="1" [cle]="'reglage-formule-' + cle" libelleAccessible="Formule du prix" i18n-libelleAccessible />
                                  </div>
                                }
                              </div>
                              @if (erreur("questions." + i + ".reponses." + k + ".prix"); as e) {
                                <span class="champ-erreur block" [attr.data-erreur]="'questions.' + i + '.reponses.' + k + '.prix'">{{ e }}</span>
                              }
                              @if (erreur("questions." + i + ".reponses." + k + ".proposee"); as e) {
                                <span class="champ-erreur block" [attr.data-erreur]="'questions.' + i + '.reponses.' + k + '.proposee'">{{ e }}</span>
                              }
                            </td>
                          </tr>
                        }
                      </tbody>
                    </table>
                  } @else if (q.type === "booleen") {
                    <label class="inline-flex items-center gap-2 text-sm text-zinc-700">
                      <ng-container i18n="Valeur par défaut d'une question, propre à l'article">Par défaut</ng-container>
                      <select [id]="'reglage-defaut-' + q.code" class="input w-48" [ngModel]="q.defaut" (ngModelChange)="majQuestion(i, { defaut: $event })">
                        <option [ngValue]="null">
                          @if (q.defautQuestion) {
                            <ng-container i18n="accord avec « réponse »|Réponse par défaut reprise du modèle, suivie de sa valeur">Celle du modèle ({{ ouiNon(q.defautQuestion) // i18n(ph="valeur") }})</ng-container>
                          } @else {
                            <ng-container i18n="accord avec « réponse »|Réponse par défaut reprise du modèle">Celle du modèle</ng-container>
                          }
                        </option>
                        <option ngValue="oui" i18n="Réponse à une question oui / non">Oui</option>
                        <option ngValue="non" i18n="Réponse à une question oui / non">Non</option>
                      </select>
                    </label>
                  } @else if (q.type !== "fichier") {
                    <!-- Un fichier se joint sur chaque devis : pas de valeur par défaut (audit). -->
                    <label class="block max-w-md text-sm">
                      <span class="text-zinc-600" i18n="Valeur par défaut d'une question, propre à l'article">Par défaut</span>
                      <input [id]="'reglage-defaut-' + q.code" class="input mt-1" [placeholder]="q.defautQuestion ?? '-'" [ngModel]="q.defaut ?? ''" (ngModelChange)="majQuestion(i, { defaut: $event || null })" />
                    </label>
                  }
                </div>
              }
            </div>
          </section>
        }
        @if (s.variables.length) {
          <section class="card p-5" data-reglages="variables">
            <h3 class="mb-1 text-sm font-semibold text-zinc-900" i18n="Variables d'un modèle de configuration">Variables</h3>
            <p class="mb-4 text-xs text-zinc-500" i18n>Valeur pour cet article ; vide : celle que donnent les réponses, la formule ou la valeur par défaut de la variable.</p>
            <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
              @for (v of s.variables; track v.variableId; let k = $index) {
                <label class="block text-sm">
                  <span class="font-mono text-zinc-700">{{ v.code }}</span>
                  <span class="ml-1 text-xs text-zinc-400">
                    @if (v.dessin) {
                      <ng-container i18n="Type d'une variable, utilisée par le dessin">{{ typeVariable(v.type) // i18n(ph="type") }} · dessin</ng-container>
                    } @else {
                      {{ typeVariable(v.type) }}
                    }
                  </span>
                  <input [id]="'reglage-variable-' + v.code" class="input mt-1" [placeholder]="v.defaut ?? '-'" [ngModel]="v.valeur ?? ''" (ngModelChange)="majVariable(k, $event)" />
                  @if (erreur("variables." + k + ".valeur"); as e) {
                    <span class="champ-erreur" [attr.data-erreur]="'variables.' + k + '.valeur'">{{ e }}</span>
                  }
                </label>
              }
            </div>
          </section>
        }
        <div class="flex justify-end">
          <button type="button" class="btn btn-primary" data-reglages="enregistrer" [disabled]="envoi() || !modifie()" (click)="enregistrer()">
            <app-icon name="check" class="size-4" />
            @if (envoi()) {
              <ng-container i18n>Enregistrement…</ng-container>
            } @else {
              <ng-container i18n>Enregistrer les réglages de l'article</ng-container>
            }
          </button>
        </div>
      </div>
    } @else {
      <p class="card p-6 text-sm text-zinc-500" i18n>Chargement des réglages…</p>
    }
  `,
})
export class ReglagesArticleComponent {
  private readonly service = inject(ConfigurateurAdminService);
  private readonly notifications = inject(NotificationService);

  readonly articleId = input.required<number>();

  protected readonly libellesType = LIBELLES_TYPE_QUESTION;
  protected readonly ecrireValeursStandard = ecrireValeursStandard;
  protected readonly prixDeLaReponse = prixDeLaReponse;
  protected readonly textes = {
    aucune: $localize`:accord avec « valeur »|Aucune valeur standard dans le modèle:aucune`,
    proposer: (reponse: string) => $localize`:Case qui propose une réponse pour cet article:Proposer ${reponse}:reponse:`,
    deSerie: (reponse: string) => $localize`:Case qui rend une réponse de série pour cet article:${reponse}:reponse: de série`,
    prixDe: (reponse: string) => $localize`:Prix d'une réponse pour cet article:Prix de ${reponse}:reponse:`,
  };
  /** Valeur « oui » / « non » d'une question oui / non, écrite dans la langue de l'interface. */
  protected ouiNon(valeur: string): string {
    if (valeur === "oui") return $localize`:Réponse à une question oui / non, dans le récapitulatif:oui`;
    if (valeur === "non") return $localize`:Réponse à une question oui / non, dans le récapitulatif:non`;
    return valeur;
  }
  /** Type d'une variable (code « nombre », « booleen »…) en clair. */
  protected typeVariable(type: string): string {
    return LIBELLES_TYPE[type as TypeExpression] ?? type;
  }
  protected readonly saisie = signal<ReglagesSaisis | null>(null);
  private readonly enregistre = signal("");
  readonly modifie = computed(() => {
    const s = this.saisie();
    return s !== null && JSON.stringify(s) !== this.enregistre();
  });
  protected readonly erreurs = signal<Record<string, string>>({});
  protected readonly envoi = signal(false);
  protected readonly groupes = computed(() => parEtape(this.saisie()?.questions ?? []));

  /** Change à chaque enregistrement du modèle : ses questions ont pu changer, la vue se relit
   *  (audit : elle gardait les anciennes et refusait ensuite de s'enregistrer). */
  readonly versionModele = input(0);

  constructor() {
    effect(() => {
      const id = this.articleId();
      this.versionModele();
      untracked(() => void this.charger(id));
    });
  }

  private async charger(id: number): Promise<void> {
    this.saisie.set(null);
    this.erreurs.set({});
    try {
      this.poser(reglagesVersSaisie(await this.service.lireReglages(id)));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  private poser(s: ReglagesSaisis): void {
    this.saisie.set(s);
    this.enregistre.set(JSON.stringify(s));
  }

  protected erreur(chemin: string): string | null {
    return this.erreurs()[chemin] ?? null;
  }

  protected majQuestion(i: number, partiel: Partial<QuestionReglee>): void {
    this.saisie.update((s) => (s ? { ...s, questions: s.questions.map((q, k) => (k === i ? { ...q, ...partiel } : q)) } : s));
  }

  protected majReponse(i: number, k: number, partiel: Partial<ReponseReglee>): void {
    const q = this.saisie()?.questions[i];
    if (q) this.majQuestion(i, { reponses: q.reponses.map((r, x) => (x === k ? { ...r, ...partiel } : r)) });
  }

  protected majMode(i: number, k: number, mode: ModePrixReponse): void {
    const r = this.saisie()?.questions[i]?.reponses[k];
    if (r) this.majReponse(i, k, { prix: { ...r.prix, mode } });
  }

  protected majFormule(i: number, k: number, formule: string): void {
    const r = this.saisie()?.questions[i]?.reponses[k];
    if (r) this.majReponse(i, k, { prix: { ...r.prix, formule: formule || null } });
  }

  protected majVariable(k: number, valeur: string): void {
    this.saisie.update((s) => (s ? { ...s, variables: s.variables.map((v, x) => (x === k ? { ...v, valeur: valeur || null } : v)) } : s));
  }

  async enregistrer(): Promise<boolean> {
    const s = this.saisie();
    if (!s) return false;
    const { reglages, erreurs } = saisieVersReglages(s);
    this.erreurs.set(erreurs);
    if (Object.keys(erreurs).length) {
      this.notifications.erreur($localize`Corrigez les champs signalés.`);
      return false;
    }
    this.envoi.set(true);
    try {
      this.poser(reglagesVersSaisie(await this.service.enregistrerReglages(s.articleId, reglages)));
      this.notifications.succes($localize`Réglages de « ${s.designation}:designation: » enregistrés.`);
      return true;
    } catch (e) {
      const erreur = versErreurApp(e);
      if (erreur.champ) this.erreurs.set({ [erreur.champ]: erreur.message });
      this.notifications.erreur(erreur.message);
      return false;
    } finally {
      this.envoi.set(false);
    }
  }
}
