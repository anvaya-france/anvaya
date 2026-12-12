import { NgTemplateOutlet } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, effect, inject, input, model, output, signal, untracked } from "@angular/core";

import { versErreurApp } from "../../core/commande";
import { choisirFichierAOuvrir } from "../../core/dialogues";
import {
  AjoutConfiguration,
  DemandeConfiguration,
  EtapeEtat,
  EtatConfiguration,
  QuestionEtat,
  ReponseEtat,
  SaisieConfiguration,
  ValeurReponse,
} from "../../core/configurateur/configurateur.model";
import {
  avecReponse,
  bornes,
  delaiLisible,
  etapeDuSousProduit,
  fichierDe,
  filtrerReponses,
  libelleQuantite,
  libelleSurcout,
  montant,
  nombreLisible,
  nombreSaisi,
  questionsDeLEtape,
  reponseSaisie,
  saisieVide,
  SEUIL_RECHERCHE_REPONSES,
  valeurLisible,
} from "../../core/configurateur/configurateur.logique";
import { ConfigurateurService } from "../../core/configurateur/configurateur.service";
import { Vue } from "../../core/configurateur/dessin";
import { IconComponent } from "../icon.component";
import { DessinMenuiserieComponent } from "./dessin-menuiserie";
import { VisuelReponseComponent } from "./visuel-reponse";

/** Pause de frappe avant de réévaluer la configuration (ms). */
const DELAI_EVALUATION = 150;

/**
 * Assistant de configuration (étape C6, sur les lignes de documents depuis C7a) : étapes,
 * questions en vignettes ou en champs, dessin à l'échelle, prix et délai en direct,
 * récapitulatif. Le serveur évalue tout à chaque changement (`evaluer_configuration`) :
 * l'écran ne refait aucune règle. Seule la dernière réponse est gardée.
 */
@Component({
  selector: "app-configurateur",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [NgTemplateOutlet, IconComponent, DessinMenuiserieComponent, VisuelReponseComponent],
  template: `
    @if (erreur(); as m) {
      <div class="mb-4 flex gap-3 rounded-lg border border-red-200 bg-red-50 p-4 text-sm text-red-800" role="alert" data-configurateur="erreur">
        <app-icon name="alert-circle" class="size-5 text-red-600" />
        <p>{{ m }}</p>
      </div>
    }
    @if (etat(); as e) {
      <div class="grid items-start gap-6" [class]="modeClient() ? 'lg:grid-cols-[minmax(0,1fr)_34rem]' : 'lg:grid-cols-[minmax(0,1fr)_25rem]'">
        <section class="min-w-0" data-configurateur="assistant">
          <ol class="mb-5 flex flex-wrap gap-2" data-configurateur="etapes" data-non-imprime>
            @for (x of e.etapes; track x.code; let i = $index) {
              <li>
                <button
                  type="button"
                  class="inline-flex items-center gap-2 rounded-full px-3 py-1.5 text-sm font-medium ring-1 transition"
                  [class]="classePastille(x, i)"
                  [attr.data-etape]="x.code"
                  [attr.aria-current]="i === etapeActive() ? 'step' : null"
                  (click)="aller(i)"
                >
                  <span class="flex size-5 items-center justify-center rounded-full text-xs" [class]="i === etapeActive() ? 'bg-white/25' : 'bg-zinc-100 text-zinc-600'">
                    @if (x.complete && i < etapeActive()) {
                      ✓
                    } @else {
                      {{ i + 1 }}
                    }
                  </span>
                  {{ x.libelle }}
                  @if (!x.complete && erreursMontrees(x)) {
                    <span class="size-2 rounded-full bg-red-500" data-etape-erreur></span>
                  }
                </button>
              </li>
            }
            <li>
              <button
                type="button"
                class="inline-flex items-center gap-2 rounded-full px-3 py-1.5 text-sm font-medium ring-1 transition"
                [class]="estRecapitulatif() ? 'bg-zinc-900 text-white ring-zinc-900' : 'bg-white text-zinc-700 ring-zinc-200 hover:bg-zinc-50'"
                data-etape="recapitulatif"
                (click)="aller(e.etapes.length)"
              >
                <app-icon name="check" class="size-4" />
                Récapitulatif
              </button>
            </li>
          </ol>

          @if (etapeCourante(); as x) {
            <div class="card p-6" [attr.data-etape-active]="x.code">
              <div class="flex items-baseline justify-between gap-4">
                <h2 class="text-lg font-semibold text-zinc-900">{{ x.libelle }}</h2>
                @if (x.facultative) {
                  <span class="text-xs text-zinc-500">Étape facultative</span>
                }
              </div>
              @if (x.description) {
                <p class="mt-1 text-sm text-zinc-500">{{ x.description }}</p>
              }
              @if (x.emplacement; as m) {
                <div class="mt-4 flex gap-1 border-b border-zinc-200" role="tablist" [attr.aria-label]="x.libelle">
                  @for (inst of m.instances; track inst.chemin; let k = $index) {
                    <button
                      type="button"
                      role="tab"
                      class="-mb-px border-b-2 px-3 py-2 text-sm font-medium"
                      [class]="k === instanceActive(m.code) ? 'border-brand-500 text-zinc-900' : 'border-transparent text-zinc-500 hover:text-zinc-800'"
                      [attr.aria-selected]="k === instanceActive(m.code)"
                      [attr.data-instance]="inst.chemin"
                      (click)="choisirInstance(m.code, k)"
                    >
                      {{ inst.libelle }}
                    </button>
                  }
                </div>
                @if (m.instances[instanceActive(m.code)]; as inst) {
                  <ng-container *ngTemplateOutlet="listeQuestions; context: { $implicit: inst.questions, etape: x }" />
                }
              }
              <ng-container *ngTemplateOutlet="listeQuestions; context: { $implicit: x.questions, etape: x }" />
            </div>
          } @else {
            <div class="card p-6" data-configurateur="recapitulatif" data-imprimer>
              <div class="flex items-start justify-between gap-4">
                <div>
                  <h2 class="text-lg font-semibold text-zinc-900">Récapitulatif</h2>
                  <p class="mt-1 text-base font-medium text-zinc-900" data-configurateur="texte">{{ e.texte }}</p>
                </div>
                <button type="button" class="btn btn-secondary" data-non-imprime data-configurateur="imprimer" (click)="imprimer()">
                  <app-icon name="printer" class="size-4" />
                  Imprimer
                </button>
              </div>
              @if (e.description.length) {
                <ul class="mt-3 space-y-0.5 text-sm text-zinc-600" data-configurateur="description">
                  @for (l of e.description; track $index) {
                    <li>{{ l }}</li>
                  }
                </ul>
              }
              <div class="mt-5 grid gap-5 sm:grid-cols-2">
                @for (x of e.etapes; track x.code) {
                  <div>
                    <h3 class="mb-1 text-xs font-medium tracking-wide text-zinc-500 uppercase">{{ x.libelle }}</h3>
                    <dl class="space-y-1 text-sm">
                      @for (q of x.questions; track q.chemin) {
                        <div class="flex justify-between gap-3" [attr.data-recap]="q.chemin">
                          <dt class="text-zinc-600">{{ q.libelle }}</dt>
                          <dd class="text-right text-zinc-900">{{ valeurLisible(q) }}</dd>
                        </div>
                      }
                      @for (inst of x.emplacement?.instances ?? []; track inst.chemin) {
                        <div class="flex justify-between gap-3" [attr.data-recap]="inst.chemin">
                          <dt class="text-zinc-600">{{ inst.libelle }}</dt>
                          <dd class="text-right text-zinc-900">{{ resumeInstance(inst.questions) }}</dd>
                        </div>
                      }
                    </dl>
                  </div>
                }
              </div>
              <h3 class="mt-6 mb-2 text-xs font-medium tracking-wide text-zinc-500 uppercase">Prix</h3>
              <ng-container *ngTemplateOutlet="detailPrix" />
              @if (!modeClient() && e.nomenclature.length) {
                <h3 class="mt-6 mb-2 text-xs font-medium tracking-wide text-zinc-500 uppercase">Articles (pour une unité)</h3>
                <table class="data-table" data-configurateur="nomenclature">
                  <tbody>
                    @for (l of e.nomenclature; track $index) {
                      <tr [attr.data-nomenclature]="l.code">
                        <td class="font-mono text-xs">{{ l.code }}</td>
                        <td>{{ l.designation }}</td>
                        <td class="text-right tabular-nums">{{ nombreLisible(l.quantite / 1000) }} {{ l.unite }}</td>
                        <td class="text-xs text-zinc-500">{{ l.origine }}</td>
                      </tr>
                    }
                  </tbody>
                </table>
              }
            </div>
          }

          <div class="mt-5 flex justify-between gap-3" data-non-imprime>
            <button type="button" class="btn btn-secondary" data-configurateur="precedent" [disabled]="etapeActive() === 0" (click)="precedent()">
              <app-icon name="arrow-left" class="size-4" />
              Précédent
            </button>
            @if (!estRecapitulatif()) {
              <button type="button" class="btn btn-primary" data-configurateur="suivant" (click)="suivant()">
                Suivant
                <app-icon name="arrow-right" class="size-4" />
              </button>
            }
          </div>
        </section>

        <aside class="space-y-4 lg:sticky lg:top-4" data-configurateur="apercu" data-non-imprime>
          @if (e.dessin; as d) {
            <div class="card p-4" data-configurateur="dessin">
              <div class="mb-2 flex items-center justify-between gap-3">
                <p class="text-sm font-medium text-zinc-900">{{ e.modele.nom }}</p>
                <div class="inline-flex rounded-lg bg-zinc-100 p-0.5 text-xs font-medium" role="group" aria-label="Vue">
                  <button type="button" class="rounded-md px-2.5 py-1" [class]="vue() === 'interieur' ? 'bg-white text-zinc-900 shadow-sm' : 'text-zinc-500'" data-vue="interieur" (click)="vue.set('interieur')">
                    Intérieur
                  </button>
                  <button type="button" class="rounded-md px-2.5 py-1" [class]="vue() === 'exterieur' ? 'bg-white text-zinc-900 shadow-sm' : 'text-zinc-500'" data-vue="exterieur" (click)="vue.set('exterieur')">
                    Extérieur
                  </button>
                </div>
              </div>
              <app-dessin-menuiserie [dessin]="d" [vue]="vue()" [selection]="vantailSelectionne()" (vantailChoisi)="ouvrirSousProduit($event)" />
            </div>
          } @else if (e.dessinAbsent; as m) {
            <div class="card p-5 text-sm text-zinc-500" data-configurateur="dessin-absent">{{ m }}</div>
          }

          <div class="card p-5" data-configurateur="prix">
            <div class="flex items-start justify-between gap-3">
              <div>
                <p class="text-xs font-medium tracking-wide text-zinc-500 uppercase">Prix unitaire HT</p>
                <p class="mt-1 text-3xl font-semibold text-zinc-900 tabular-nums" data-configurateur="prix-unitaire">
                  {{ e.prix.surDemande ? "Sur demande" : montant(e.prix.prixUnitaire) }}
                </p>
              </div>
              @if (calcul()) {
                <span class="mt-1 text-xs text-zinc-400" data-configurateur="calcul">Calcul…</span>
              }
            </div>
            @if (clientId() && e.propose; as p) {
              <p class="mt-2 text-sm text-zinc-700" data-configurateur="prix-client">
                Pour ce client : <span class="font-semibold tabular-nums">{{ montant(p.propose.prixNet) }}</span>
                <span class="text-xs text-zinc-500">({{ p.propose.libelle }})</span>
              </p>
            }
            @if (e.prix.ajouts.length) {
              <ul class="mt-2 space-y-0.5 text-sm text-zinc-700" data-configurateur="ajouts">
                @for (a of e.prix.ajouts; track a.articleId) {
                  <li [attr.data-ajout]="a.code">
                    + {{ a.designation }} ({{ nombreLisible(a.quantite / 1000) }} {{ a.unite }}) :
                    <span class="tabular-nums">{{ montant(montantAjout(a)) }}</span>
                    <span class="text-xs text-zinc-500">(ligne séparée)</span>
                  </li>
                }
              </ul>
            }
            <details class="mt-3 text-sm" data-configurateur="detail-prix">
              <summary class="cursor-pointer text-zinc-600">Détail du prix</summary>
              <div class="mt-2"><ng-container *ngTemplateOutlet="detailPrix" /></div>
            </details>
            @if (!modeClient()) {
              <dl class="mt-3 grid grid-cols-2 gap-2 border-t border-zinc-100 pt-3 text-sm" data-configurateur="cout">
                <div>
                  <dt class="text-xs text-zinc-500">Coût</dt>
                  <dd class="tabular-nums">{{ montant(e.prix.coutUnitaire) }}</dd>
                </div>
                <div>
                  <dt class="text-xs text-zinc-500">Marge</dt>
                  <dd class="tabular-nums" data-configurateur="marge">
                    {{ montant(e.prix.marge.montant) }}
                    @if (e.prix.marge.tauxMarque !== null) {
                      <span class="text-xs text-zinc-500">({{ pourcent(e.prix.marge.tauxMarque) }})</span>
                    }
                  </dd>
                </div>
              </dl>
            }
            <p class="mt-3 flex items-center gap-2 border-t border-zinc-100 pt-3 text-sm text-zinc-700" data-configurateur="delai">
              <app-icon name="clock" class="size-4 text-zinc-400" />
              Délai : {{ delaiLisible(e.delaiJours) }}
            </p>
          </div>

          @if (e.blocages.length) {
            <div class="rounded-lg border border-red-200 bg-red-50 p-4 text-sm text-red-800" role="alert" data-configurateur="blocages">
              @for (b of e.blocages; track $index) {
                <p>{{ b }}</p>
              }
            </div>
          }
          @if (e.avertissements.length) {
            <div class="rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" data-configurateur="avertissements">
              @for (a of e.avertissements; track $index) {
                <p>{{ a }}</p>
              }
            </div>
          }
          @if (e.notices.length) {
            <div class="rounded-lg border border-sky-200 bg-sky-50 p-4 text-sm text-sky-900" data-configurateur="notices">
              @for (n of e.notices; track $index) {
                <p>{{ n }}</p>
              }
            </div>
          }
          @if (!modeClient() && e.anomalies.length) {
            <div class="rounded-lg border border-zinc-200 bg-zinc-50 p-4 text-xs text-zinc-600" data-configurateur="anomalies">
              <p class="mb-1 font-medium">Formules à revoir dans le modèle</p>
              @for (a of e.anomalies; track $index) {
                <p>{{ a }}</p>
              }
            </div>
          }
        </aside>
      </div>

      <ng-template #detailPrix>
        <dl class="space-y-1 text-sm" data-configurateur="lignes-prix">
          <div class="flex justify-between gap-3">
            <dt class="text-zinc-600">{{ e.article.designation }}</dt>
            <dd class="tabular-nums">{{ e.prix.base === null ? "Sur demande" : montant(e.prix.base) }}</dd>
          </div>
          @for (o of e.prix.options; track $index) {
            <div class="flex justify-between gap-3" data-option-prix>
              <dt class="text-zinc-600">{{ o.libelle }}</dt>
              <dd class="tabular-nums">{{ (o.montant >= 0 ? "+ " : "− ") + montant(abs(o.montant)) }}</dd>
            </div>
          }
          <div class="flex justify-between gap-3 border-t border-zinc-100 pt-1 font-medium">
            <dt>{{ e.prix.ajouts.length ? "Prix du produit HT" : "Total HT" }}</dt>
            <dd class="tabular-nums">{{ e.prix.surDemande ? "Sur demande" : montant(e.prix.prixUnitaire) }}</dd>
          </div>
          @if (e.prix.ajouts.length) {
            <p class="pt-2 text-xs font-medium tracking-wide text-zinc-500 uppercase">Ajouté en lignes séparées</p>
            @for (a of e.prix.ajouts; track a.articleId) {
              <div class="flex justify-between gap-3" [attr.data-ajout-prix]="a.code">
                <dt class="text-zinc-600">{{ a.designation }} ({{ nombreLisible(a.quantite / 1000) }} {{ a.unite }})</dt>
                <dd class="tabular-nums">+ {{ montant(montantAjout(a)) }}</dd>
              </div>
            }
            <div class="flex justify-between gap-3 border-t border-zinc-100 pt-1 font-medium" data-configurateur="total-ajouts">
              <dt>Total HT, ajouts compris</dt>
              <dd class="tabular-nums">{{ e.prix.surDemande ? "Sur demande" : montant(totalAvecAjouts(e)) }}</dd>
            </div>
          }
        </dl>
      </ng-template>
    } @else if (!erreur()) {
      <p class="text-sm text-zinc-500">Chargement du configurateur…</p>
    }

    <ng-template #listeQuestions let-questions let-etape="etape">
      <div class="mt-5 space-y-7">
        @for (q of questions; track q.chemin) {
          <div [attr.data-question-bloc]="q.chemin">
            <div class="mb-2 flex flex-wrap items-baseline justify-between gap-2">
              <label class="text-sm font-medium text-zinc-900" [attr.for]="'q-' + q.chemin">
                {{ q.libelle }}
                @if (q.obligatoire) {
                  <span class="text-red-600">*</span>
                }
              </label>
              @if (q.fixeePar) {
                <span class="rounded-full bg-amber-50 px-2 py-0.5 text-xs text-amber-800 ring-1 ring-amber-200" [attr.data-fixee]="q.chemin">
                  Fixé par « {{ q.fixeePar }} »
                </span>
              }
            </div>
            @if (q.aide) {
              <p class="-mt-1 mb-2 text-xs text-zinc-500">{{ q.aide }}</p>
            }
            @switch (q.type) {
              @case ("choix_unique") {
                <ng-container *ngTemplateOutlet="vignettes; context: { $implicit: q }" />
              }
              @case ("choix_multiple") {
                <ng-container *ngTemplateOutlet="vignettes; context: { $implicit: q }" />
              }
              @case ("nombre") {
                <div class="flex items-center gap-2">
                  <input
                    [id]="'q-' + q.chemin"
                    class="input w-40 text-right tabular-nums"
                    inputmode="decimal"
                    autocomplete="off"
                    [attr.data-question]="q.chemin"
                    [attr.aria-invalid]="erreurVisible(q, etape) ? true : null"
                    [placeholder]="q.exemple ?? ''"
                    [value]="valeurNombre(q)"
                    [disabled]="!!q.fixeePar"
                    (input)="saisirNombre(q, $any($event.target).value)"
                  />
                  @if (q.unite) {
                    <span class="text-sm text-zinc-500">{{ q.unite }}</span>
                  }
                  @if (bornes(q); as b) {
                    <span class="ml-2 text-xs text-zinc-400">{{ b }}</span>
                  }
                </div>
              }
              @case ("booleen") {
                <button
                  type="button"
                  role="switch"
                  class="inline-flex items-center gap-3 text-sm text-zinc-700"
                  [attr.aria-checked]="q.valeur === true"
                  [attr.data-question]="q.chemin"
                  [disabled]="!!q.fixeePar"
                  (click)="repondre(q.chemin, q.valeur !== true)"
                >
                  <span class="relative inline-flex h-6 w-11 rounded-full transition" [class]="q.valeur === true ? 'bg-brand-500' : 'bg-zinc-300'">
                    <span class="absolute top-0.5 size-5 rounded-full bg-white shadow transition" [class]="q.valeur === true ? 'left-5.5' : 'left-0.5'"></span>
                  </span>
                  {{ q.valeur === true ? "Oui" : "Non" }}
                </button>
              }
              @case ("date") {
                <input type="date" [id]="'q-' + q.chemin" class="input w-48" [attr.data-question]="q.chemin" [value]="q.valeur ?? ''" (change)="repondre(q.chemin, $any($event.target).value || null)" />
              }
              @case ("couleur") {
                <div class="flex items-center gap-3">
                  <input type="color" [id]="'q-' + q.chemin" class="h-10 w-14 rounded border border-zinc-300" [attr.data-question]="q.chemin" [value]="q.valeur ?? '#ffffff'" (change)="repondre(q.chemin, $any($event.target).value)" />
                  <span class="font-mono text-sm text-zinc-600">{{ q.valeur ?? "—" }}</span>
                </div>
              }
              @case ("fichier") {
                @if (fichierJoint(q); as f) {
                  <div class="flex flex-wrap items-center gap-3 rounded-lg border border-zinc-200 bg-white px-3 py-2 text-sm" [attr.data-fichier-joint]="q.chemin">
                    <app-icon name="file-text" class="size-4 text-zinc-400" />
                    <span class="font-medium text-zinc-900">{{ f.nom }}</span>
                    <button type="button" class="text-brand-700 hover:underline" [attr.data-ouvrir-fichier]="q.chemin" (click)="ouvrirFichier(f.fichier, f.nom)">Ouvrir</button>
                    <button type="button" class="text-zinc-600 hover:underline" [attr.data-retirer-fichier]="q.chemin" [disabled]="!!q.fixeePar" (click)="repondre(q.chemin, null)">Retirer</button>
                  </div>
                } @else {
                  <button type="button" class="btn btn-secondary" [id]="'q-' + q.chemin" [attr.data-joindre]="q.chemin" [disabled]="!!q.fixeePar || envoiFichier()" (click)="joindre(q)">
                    <app-icon name="upload" class="size-4" />
                    {{ envoiFichier() ? "Ajout…" : "Joindre un fichier…" }}
                  </button>
                }
                <p class="mt-1 text-xs text-zinc-500">Plan, photo… (10 Mo au plus) : gardé avec la ligne, son nom s'imprime ; il n'est pas envoyé au client.</p>
              }
              @default {
                <input [id]="'q-' + q.chemin" class="input" autocomplete="off" [attr.data-question]="q.chemin" [placeholder]="q.exemple ?? ''" [value]="q.valeur ?? ''" (change)="repondre(q.chemin, $any($event.target).value || null)" />
              }
            }
            @if (erreurVisible(q, etape)) {
              <p class="mt-1.5 text-sm text-red-700" [attr.data-erreur]="q.chemin">{{ q.erreur }}</p>
            }
          </div>
        }
      </div>
    </ng-template>

    <ng-template #vignettes let-q>
      @if (q.reponses.length > seuilRecherche) {
        <input
          type="search"
          class="input mb-3 max-w-sm"
          [attr.data-recherche-reponses]="q.chemin"
          [attr.aria-label]="'Chercher parmi les réponses : ' + q.libelle"
          placeholder="Chercher (ex. 16 Go, Intel)…"
          [value]="recherches()[q.chemin] ?? ''"
          (input)="chercher(q.chemin, $any($event.target).value)"
        />
      }
      <div
        class="grid grid-cols-2 gap-3 sm:grid-cols-3"
        [attr.role]="q.type === 'choix_unique' ? 'radiogroup' : 'group'"
        [attr.aria-label]="q.libelle"
        [attr.data-question]="q.chemin"
      >
        @for (r of reponsesAffichees(q); track r.code) {
          <button
            type="button"
            class="relative flex flex-col gap-1.5 rounded-xl border p-3 text-left text-sm transition"
            [class]="classeVignette(q, r)"
            [attr.role]="q.type === 'choix_unique' ? 'radio' : 'checkbox'"
            [attr.aria-checked]="estChoisie(q, r)"
            [attr.aria-disabled]="!r.disponible || !!q.fixeePar"
            [attr.data-reponse]="r.code"
            [attr.title]="r.disponible ? r.description : 'Indisponible avec ces choix' + (r.description ? ' : ' + r.description : '')"
            (click)="choisirReponse(q, r)"
          >
            @if (r.visuel; as v) {
              <app-visuel-reponse [visuel]="v" />
            }
            <span class="pr-6 font-medium text-zinc-900">{{ r.libelle }}</span>
            @if (r.description) {
              <span class="text-xs text-zinc-500">{{ r.description }}</span>
            }
            @if (libelleQuantite(r.quantite); as x) {
              <span class="text-xs font-medium text-zinc-700" [attr.data-quantite]="r.code">{{ x }}</span>
            }
            @if (libelleSurcout(r); as s) {
              <span class="mt-auto pt-1 text-xs font-medium tabular-nums" [class]="classeSurcout(r)" [attr.data-surcout]="r.code">{{ s }}</span>
            }
            @if (estChoisie(q, r)) {
              <span class="absolute top-2 right-2 flex size-5 items-center justify-center rounded-full bg-brand-500 text-white">
                <app-icon name="check" class="size-3.5" />
              </span>
            }
          </button>
        }
      </div>
    </ng-template>
  `,
})
export class ConfigurateurComponent {
  private readonly service = inject(ConfigurateurService);

  readonly articleId = input.required<number>();
  readonly clientId = input<number | null>(null);
  /** Liste de prix du document ; sinon celle du client. */
  readonly tarifId = input<number | null>(null);
  /** Millièmes. */
  readonly quantite = input<number>(1000);
  readonly date = input<string | null>(null);
  /** Première étape montrée : la première, ou le récapitulatif (ligne configurée rouverte). */
  readonly etapeInitiale = input<"premiere" | "recapitulatif">("premiere");
  /** Masque coût, marge, nomenclature et formules à revoir ; agrandit le dessin. */
  readonly modeClient = model(false);
  readonly saisieInitiale = input<SaisieConfiguration | null>(null);
  readonly etatChange = output<EtatConfiguration>();

  protected readonly saisie = signal<SaisieConfiguration>(saisieVide());
  protected readonly etat = signal<EtatConfiguration | null>(null);
  protected readonly erreur = signal<string | null>(null);
  /** Fichier en cours d'ajout (réponse « Fichier »). */
  protected readonly envoiFichier = signal(false);
  protected readonly calcul = signal(false);
  protected readonly etapeActive = signal(0);
  protected readonly instances = signal<Record<string, number>>({});
  protected readonly vue = signal<Vue>("interieur");
  /** Étapes dont les erreurs sont montrées (après « Suivant ») ; questions déjà touchées. */
  private readonly etapesMontrees = signal<ReadonlySet<string>>(new Set());
  private readonly touchees = signal<ReadonlySet<string>>(new Set());
  /** Nombres en cours de frappe, par chemin (le texte tapé reste tel quel). */
  private readonly nombresTapes = signal<Record<string, string>>({});

  private numero = 0;
  private minuteur: ReturnType<typeof setTimeout> | undefined;

  protected readonly etapes = computed(() => this.etat()?.etapes ?? []);
  protected readonly estRecapitulatif = computed(() => this.etapeActive() >= this.etapes().length);
  protected readonly etapeCourante = computed(() => (this.estRecapitulatif() ? null : this.etapes()[this.etapeActive()]));
  /** Vantail dont les questions sont affichées (surligné dans le dessin). */
  protected readonly vantailSelectionne = computed(() => {
    const m = this.etapeCourante()?.emplacement;
    return m ? (m.instances[this.instanceActive(m.code)]?.chemin ?? null) : null;
  });

  protected readonly montant = montant;
  protected readonly libelleSurcout = libelleSurcout;
  protected readonly libelleQuantite = libelleQuantite;
  protected readonly seuilRecherche = SEUIL_RECHERCHE_REPONSES;
  /** Recherche tapée au-dessus des longues listes de réponses, par chemin de question. */
  protected readonly recherches = signal<Record<string, string>>({});
  protected readonly delaiLisible = delaiLisible;
  protected readonly valeurLisible = valeurLisible;
  protected readonly nombreLisible = nombreLisible;
  protected readonly bornes = bornes;
  protected readonly abs = Math.abs;

  constructor() {
    effect(() => {
      const initiale = this.saisieInitiale();
      if (initiale) untracked(() => this.saisie.set(initiale));
    });
    effect(() => {
      const demande: DemandeConfiguration = {
        articleId: this.articleId(),
        saisie: this.saisie(),
        quantite: this.quantite(),
        clientId: this.clientId(),
        tarifId: this.tarifId(),
        date: this.date(),
      };
      untracked(() => this.planifier(demande));
    });
  }

  private planifier(demande: DemandeConfiguration): void {
    clearTimeout(this.minuteur);
    const n = ++this.numero;
    this.minuteur = setTimeout(
      async () => {
        this.calcul.set(true);
        try {
          const e = await this.service.evaluer(demande);
          if (n !== this.numero) return;
          const premiere = this.etat() === null;
          this.etat.set(e);
          if (premiere && this.etapeInitiale() === "recapitulatif") this.etapeActive.set(e.etapes.length);
          this.erreur.set(null);
          if (this.etapeActive() > e.etapes.length) this.etapeActive.set(e.etapes.length);
          this.etatChange.emit(e);
        } catch (err) {
          if (n === this.numero) this.erreur.set(versErreurApp(err).message);
        } finally {
          if (n === this.numero) this.calcul.set(false);
        }
      },
      this.etat() ? DELAI_EVALUATION : 0,
    );
  }

  protected repondre(chemin: string, valeur: ValeurReponse | undefined): void {
    this.touchees.update((s) => new Set(s).add(chemin));
    this.saisie.update((s) => avecReponse(s, chemin, valeur));
  }

  /** Fichier joint à une question « Fichier » (dans la saisie : la valeur affichée est son nom). */
  protected fichierJoint(q: QuestionEtat) {
    return fichierDe(reponseSaisie(this.saisie(), q.chemin));
  }

  /** Joint un fichier (rangé par le serveur, 10 Mo au plus) à une question « Fichier ». */
  protected async joindre(q: QuestionEtat): Promise<void> {
    const chemin = await choisirFichierAOuvrir({ titre: `Joindre un fichier : ${q.libelle}`, filtres: [] });
    if (!chemin) return;
    this.envoiFichier.set(true);
    try {
      const f = await this.service.ajouterFichier(chemin);
      this.repondre(q.chemin, { fichier: f.fichier, nom: f.nom });
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoiFichier.set(false);
    }
  }

  protected async ouvrirFichier(fichier: number, nom: string): Promise<void> {
    try {
      await this.service.ouvrirFichier(fichier, nom);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected chercher(chemin: string, texte: string): void {
    this.recherches.update((r) => ({ ...r, [chemin]: texte }));
  }

  protected reponsesAffichees(q: QuestionEtat): ReponseEtat[] {
    const texte = this.recherches()[q.chemin] ?? "";
    if (q.reponses.length <= SEUIL_RECHERCHE_REPONSES || !texte.trim()) return q.reponses;
    const choisies = Array.isArray(q.valeur) ? q.valeur : typeof q.valeur === "string" ? [q.valeur] : [];
    return filtrerReponses(q.reponses, texte, choisies);
  }

  protected estChoisie(q: QuestionEtat, r: ReponseEtat): boolean {
    return Array.isArray(q.valeur) ? q.valeur.includes(r.code) : q.valeur === r.code;
  }

  protected choisirReponse(q: QuestionEtat, r: ReponseEtat): void {
    if (!r.disponible || q.fixeePar) return;
    if (q.type === "choix_multiple") {
      const actuelles = Array.isArray(q.valeur) ? q.valeur : [];
      const suite = actuelles.includes(r.code) ? actuelles.filter((c) => c !== r.code) : [...actuelles, r.code];
      this.repondre(q.chemin, suite);
    } else {
      this.repondre(q.chemin, r.code);
    }
  }

  protected valeurNombre(q: QuestionEtat): string {
    const tape = this.nombresTapes()[q.chemin];
    if (tape !== undefined) return tape;
    return typeof q.valeur === "number" ? nombreLisible(q.valeur).replace(/\s/g, "") : "";
  }

  protected saisirNombre(q: QuestionEtat, texte: string): void {
    this.nombresTapes.update((m) => ({ ...m, [q.chemin]: texte }));
    const n = nombreSaisi(texte);
    this.repondre(q.chemin, texte.trim() === "" ? null : (n ?? texte));
  }

  protected erreursMontrees(e: EtapeEtat): boolean {
    return this.etapesMontrees().has(e.code) || questionsDeLEtape(e).some((q) => q.erreur && this.touchees().has(q.chemin));
  }

  protected erreurVisible(q: QuestionEtat, etape: EtapeEtat): boolean {
    return !!q.erreur && (this.touchees().has(q.chemin) || this.etapesMontrees().has(etape.code) || reponseSaisie(this.saisie(), q.chemin) !== undefined);
  }

  protected classePastille(x: EtapeEtat, i: number): string {
    if (i === this.etapeActive()) return "bg-zinc-900 text-white ring-zinc-900";
    if (!x.complete && this.erreursMontrees(x)) return "bg-white text-red-700 ring-red-200 hover:bg-red-50";
    return "bg-white text-zinc-700 ring-zinc-200 hover:bg-zinc-50";
  }

  protected classeVignette(q: QuestionEtat, r: ReponseEtat): string {
    if (this.estChoisie(q, r)) return "border-brand-500 bg-brand-50 ring-1 ring-brand-500";
    if (!r.disponible) return "cursor-not-allowed border-zinc-200 bg-zinc-50 opacity-50";
    if (q.fixeePar) return "cursor-not-allowed border-zinc-200 bg-white opacity-60";
    return "border-zinc-200 bg-white hover:border-brand-300 hover:bg-zinc-50";
  }

  protected classeSurcout(r: ReponseEtat): string {
    if (r.deSerie || r.surcout === 0) return "text-emerald-700";
    return (r.surcout ?? 0) > 0 ? "text-zinc-700" : "text-emerald-700";
  }

  /** Article ajouté (pose…) pour une unité du produit, au prix du catalogue. */
  protected montantAjout(a: AjoutConfiguration): number {
    return Math.round((a.prixUnitaire * a.quantite) / 1000);
  }

  protected totalAvecAjouts(e: EtatConfiguration): number {
    return e.prix.prixUnitaire + e.prix.ajouts.reduce((s, a) => s + this.montantAjout(a), 0);
  }

  protected pourcent(centiemes: number): string {
    return `${(centiemes / 100).toLocaleString("fr-FR", { maximumFractionDigits: 1 })} %`;
  }

  protected instanceActive(code: string): number {
    return this.instances()[code] ?? 0;
  }

  protected choisirInstance(code: string, rang: number): void {
    this.instances.update((m) => ({ ...m, [code]: rang }));
  }

  protected resumeInstance(questions: QuestionEtat[]): string {
    return questions.map((q) => valeurLisible(q)).join(", ");
  }

  protected aller(i: number): void {
    this.etapeActive.set(i);
  }

  protected precedent(): void {
    this.etapeActive.update((i) => Math.max(0, i - 1));
  }

  /** Étape suivante ; une étape obligatoire avec des erreurs montre ses erreurs à la place. */
  protected suivant(): void {
    const x = this.etapeCourante();
    if (x && !x.complete && !x.facultative) {
      this.etapesMontrees.update((s) => new Set(s).add(x.code));
      return;
    }
    this.etapeActive.update((i) => Math.min(i + 1, this.etapes().length));
  }

  /** Clic sur un vantail du dessin : son étape et son onglet. */
  protected ouvrirSousProduit(chemin: string): void {
    const cible = etapeDuSousProduit(this.etapes(), chemin);
    if (!cible) return;
    const code = this.etapes()[cible.etape].emplacement!.code;
    this.choisirInstance(code, cible.instance);
    this.etapeActive.set(cible.etape);
  }

  protected imprimer(): void {
    document.body.classList.add("impression-partielle");
    const fin = () => {
      document.body.classList.remove("impression-partielle");
      window.removeEventListener("afterprint", fin);
    };
    window.addEventListener("afterprint", fin);
    window.print();
  }
}
