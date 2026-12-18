import { NgTemplateOutlet } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, effect, inject, input, model, output, signal, untracked } from "@angular/core";

import { versErreurApp } from "../../core/commande";
import { choisirFichierAOuvrir } from "../../core/dialogues";
import {
  AjoutConfiguration,
  Deblocage,
  DemandeConfiguration,
  EtapeEtat,
  EtatConfiguration,
  QuestionEtat,
  ReponseEtat,
  ResultatDeblocage,
  SaisieConfiguration,
  ValeurReponse,
  VARIANTES_MAX,
  VarianteEtat,
} from "../../core/configurateur/configurateur.model";
import {
  avecReponse,
  avecVariante,
  bornes,
  changementsDeSaisie,
  delaiLisible,
  ecartDelaiLisible,
  ecartLisible,
  etapeDuSousProduit,
  fichierDe,
  filtrerReponses,
  libelleQuantite,
  libelleSurcout,
  montant,
  motifsAffiches,
  nombreLisible,
  nombreSaisi,
  nomPropose,
  questionAuChemin,
  questionsDeLEtape,
  reponseSaisie,
  retenirVariante,
  saisieVide,
  sansVariante,
  sansVariantes,
  SEUIL_RECHERCHE_REPONSES,
  valeurAvec,
  valeurLisible,
  varianteRenommee,
} from "../../core/configurateur/configurateur.logique";
import { ConfigurateurService } from "../../core/configurateur/configurateur.service";
import { Vue } from "../../core/configurateur/dessin";
import { IconComponent } from "../icon.component";
import { DessinMenuiserieComponent } from "./dessin-menuiserie";
import { PhotoProduitComponent } from "./photo-produit";
import { VisuelReponseComponent } from "./visuel-reponse";
import { formaterNombre } from "../../core/i18n/nombres";

/** Pause de frappe avant de réévaluer la configuration (ms). */
const DELAI_EVALUATION = 150;

/**
 * Assistant de configuration (étape C6, sur les lignes de documents depuis C7a) : étapes,
 * questions en vignettes ou en champs, dessin à l'échelle, prix et délai en direct,
 * récapitulatif. Le serveur évalue tout à chaque changement (`evaluer_configuration`) :
 * l'écran ne refait aucune règle. Seule la dernière réponse est gardée.
 */
/** Articles ajoutés par les règles (prix catalogue) et éco-contribution, pour une unité du
 *  produit (1/10 000 €) : ce que l'écart d'une variante compte en plus du prix du produit. */
function complementDe(e: EtatConfiguration): number {
  // Arrondi comme le serveur (`variantes::complement` : division tronquée).
  return e.prix.ajouts.reduce((t, a) => t + Math.trunc((a.prixUnitaire * a.quantite) / 1000), 0) + e.prix.ecoContribution;
}

@Component({
  selector: "app-configurateur",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [NgTemplateOutlet, IconComponent, DessinMenuiserieComponent, PhotoProduitComponent, VisuelReponseComponent],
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
                <ng-container i18n="Dernière étape du configurateur">Récapitulatif</ng-container>
              </button>
            </li>
          </ol>

          @if (etapeCourante(); as x) {
            <div class="card p-6" [attr.data-etape-active]="x.code">
              <div class="flex items-baseline justify-between gap-4">
                <h2 class="text-lg font-semibold text-zinc-900">{{ x.libelle }}</h2>
                @if (x.facultative) {
                  <span class="text-xs text-zinc-500" i18n>Étape facultative</span>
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
                  <h2 class="text-lg font-semibold text-zinc-900" i18n="Dernière étape du configurateur">Récapitulatif</h2>
                  <p class="mt-1 text-base font-medium text-zinc-900" data-configurateur="texte">{{ e.texte }}</p>
                </div>
                <button type="button" class="btn btn-secondary" data-non-imprime data-configurateur="imprimer" (click)="imprimer()">
                  <app-icon name="printer" class="size-4" />
                  <ng-container i18n="Bouton qui imprime le récapitulatif d'une configuration">Imprimer</ng-container>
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
              <h3 class="mt-6 mb-2 text-xs font-medium tracking-wide text-zinc-500 uppercase" i18n="Titre du détail du prix d'une configuration">Prix</h3>
              <ng-container *ngTemplateOutlet="detailPrix" />
              @if (e.variantes.length) {
                <h3 class="mt-6 mb-2 text-xs font-medium tracking-wide text-zinc-500 uppercase" i18n>Variantes proposées (hors du total, écart par unité)</h3>
                <table class="data-table" data-configurateur="comparaison">
                  <thead>
                    <tr>
                      <th i18n="Colonne du tableau comparant les variantes">Configuration</th>
                      <th i18n="Colonne du tableau comparant les variantes">Ce qui change</th>
                      <th class="text-right" i18n="Colonne du tableau comparant les variantes">Prix HT</th>
                      <th class="text-right" i18n="Colonne du tableau comparant les variantes, différence de prix">Écart</th>
                      <th i18n="Colonne du tableau comparant les variantes, délai de fabrication">Délai</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr data-comparaison="retenue">
                      <td class="font-medium" i18n="accord avec « configuration »|Configuration retenue, première ligne du tableau comparant les variantes">Retenue</td>
                      <td class="text-zinc-500">-</td>
                      <td class="text-right tabular-nums">{{ prixRetenu(e) }}</td>
                      <td></td>
                      <td>{{ delaiLisible(e.delaiJours) }}</td>
                    </tr>
                    @for (v of e.variantes; track $index; let i = $index) {
                      <tr [attr.data-comparaison]="i">
                        <td class="font-medium">{{ v.nom }}</td>
                        <td>
                          {{ v.changements.join(", ") }}
                          @if (!v.possible) {
                            <span class="block text-xs text-red-700">{{ v.motif }}</span>
                          }
                        </td>
                        <td class="text-right tabular-nums">{{ prixVariante(v) }}</td>
                        <td class="text-right tabular-nums">{{ ecartVariante(v) }}</td>
                        <td>{{ v.possible ? delaiLisible(v.delaiJours) : "-" }}</td>
                      </tr>
                    }
                  </tbody>
                </table>
              }
              @if (!modeClient() && e.nomenclature.length) {
                <h3 class="mt-6 mb-2 text-xs font-medium tracking-wide text-zinc-500 uppercase" i18n="Nomenclature d'un produit configuré">Articles (pour une unité)</h3>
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
              <ng-container i18n="Bouton qui revient à l'étape précédente du configurateur">Précédent</ng-container>
            </button>
            @if (!estRecapitulatif()) {
              <button type="button" class="btn btn-primary" data-configurateur="suivant" (click)="suivant()">
                <ng-container i18n="Bouton qui passe à l'étape suivante du configurateur">Suivant</ng-container>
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
                <div class="inline-flex rounded-lg bg-zinc-100 p-0.5 text-xs font-medium" role="group" aria-label="Vue" i18n-aria-label="Choix de la vue du dessin d'une fenêtre">
                  <button type="button" class="rounded-md px-2.5 py-1" [class]="vue() === 'interieur' ? 'bg-white text-zinc-900 shadow-sm' : 'text-zinc-500'" data-vue="interieur" (click)="vue.set('interieur')" i18n="Vue du dessin d'une fenêtre, depuis l'intérieur">
                    Intérieur
                  </button>
                  <button type="button" class="rounded-md px-2.5 py-1" [class]="vue() === 'exterieur' ? 'bg-white text-zinc-900 shadow-sm' : 'text-zinc-500'" data-vue="exterieur" (click)="vue.set('exterieur')" i18n="Vue du dessin d'une fenêtre, depuis l'extérieur">
                    Extérieur
                  </button>
                </div>
              </div>
              <app-dessin-menuiserie [dessin]="d" [vue]="vue()" [selection]="vantailSelectionne()" (vantailChoisi)="ouvrirSousProduit($event)" />
            </div>
          } @else if (e.dessinAbsent; as m) {
            <div class="card p-5 text-sm text-zinc-500" data-configurateur="dessin-absent">{{ m }}</div>
          } @else if (e.photo; as p) {
            <div class="card p-4" data-configurateur="photo">
              <p class="mb-2 text-sm font-medium text-zinc-900">{{ e.article.designation }}</p>
              <app-photo-produit [media]="p" [texte]="e.article.designation" />
            </div>
          }

          <div class="card p-5" data-configurateur="prix">
            <div class="flex items-start justify-between gap-3">
              <div>
                <p class="text-xs font-medium tracking-wide text-zinc-500 uppercase" i18n>Prix unitaire HT</p>
                <p class="mt-1 text-3xl font-semibold text-zinc-900 tabular-nums" data-configurateur="prix-unitaire">
                  @if (e.prix.surDemande) {
                    <ng-container i18n="Prix d'un produit configuré sans prix catalogue">Sur demande</ng-container>
                  } @else {
                    {{ montant(e.prix.prixUnitaire) }}
                  }
                </p>
              </div>
              @if (calcul()) {
                <span class="mt-1 text-xs text-zinc-400" data-configurateur="calcul" i18n="Prix en cours de calcul">Calcul…</span>
              }
            </div>
            @if (clientId() && e.propose; as p) {
              <p class="mt-2 text-sm text-zinc-700" data-configurateur="prix-client" i18n="Prix net du client du document ; entre parenthèses, la condition de prix appliquée">
                Pour ce client : <span class="font-semibold tabular-nums">{{ montant(p.propose.prixNet) // i18n(ph="prix") }}</span>
                <span class="text-xs text-zinc-500">({{ p.propose.libelle // i18n(ph="condition") }})</span>
              </p>
            }
            @if (e.prix.ajouts.length) {
              <ul class="mt-2 space-y-0.5 text-sm text-zinc-700" data-configurateur="ajouts">
                @for (a of e.prix.ajouts; track a.articleId) {
                  <li [attr.data-ajout]="a.code" i18n="Article ajouté par une configuration, en ligne séparée du document">
                    + {{ a.designation // i18n(ph="designation") }} ({{ nombreLisible(a.quantite / 1000) // i18n(ph="quantite") }} {{ a.unite // i18n(ph="unite") }}) :
                    <span class="tabular-nums">{{ montant(montantAjout(a)) // i18n(ph="montant") }}</span>
                    <span class="text-xs text-zinc-500">(ligne séparée)</span>
                  </li>
                }
              </ul>
            }
            <details class="mt-3 text-sm" data-configurateur="detail-prix">
              <summary class="cursor-pointer text-zinc-600" i18n>Détail du prix</summary>
              <div class="mt-2"><ng-container *ngTemplateOutlet="detailPrix" /></div>
            </details>
            @if (!modeClient()) {
              <dl class="mt-3 grid grid-cols-2 gap-2 border-t border-zinc-100 pt-3 text-sm" data-configurateur="cout">
                <div>
                  <dt class="text-xs text-zinc-500" i18n="Coût de revient d'un produit configuré">Coût</dt>
                  <dd class="tabular-nums">{{ montant(e.prix.coutUnitaire) }}</dd>
                </div>
                <div>
                  <dt class="text-xs text-zinc-500" i18n="Marge d'un produit configuré">Marge</dt>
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
              <ng-container i18n="Délai de fabrication d'un produit configuré">Délai : {{ delaiLisible(e.delaiJours) // i18n(ph="delai") }}</ng-container>
            </p>
            @if (e.code !== null || e.codeAbsent !== null) {
              <div class="mt-3 border-t border-zinc-100 pt-3 text-sm" data-configurateur="code">
                <div class="flex items-center justify-between gap-3">
                  <p class="text-zinc-700" i18n="Code de configuration d'une ligne">
                    Code : <span class="font-mono font-medium text-zinc-900" data-code-configuration>{{ e.code ?? "-" // i18n(ph="code") }}</span>
                  </p>
                  <button type="button" class="text-sm font-medium text-brand-700 hover:underline" data-action="saisir-code" (click)="basculerSaisieCode()">
                    <ng-container i18n="Bouton qui ouvre la saisie d'un code de configuration">Saisir un code…</ng-container>
                  </button>
                </div>
                @if (e.codeAbsent && !modeClient()) {
                  <p class="mt-1 text-xs text-amber-800" data-code-absent>{{ e.codeAbsent }}</p>
                }
                @if (codeTape() !== null) {
                  <div class="mt-2 flex gap-2">
                    <input
                      class="input font-mono"
                      autocomplete="off"
                      aria-label="Code de configuration à lire" i18n-aria-label
                      data-code-saisi
                      [value]="codeTape()"
                      (input)="codeTape.set($any($event.target).value)"
                      (keydown.enter)="lireCode()"
                    />
                    <button type="button" class="btn btn-secondary" data-action="lire-code" [disabled]="!codeTape()?.trim()" (click)="lireCode()" i18n="Bouton qui lit un code de configuration saisi">Lire</button>
                  </div>
                  @if (erreurCode(); as m) {
                    <p class="mt-1 text-sm text-red-700" data-code-erreur>{{ m }}</p>
                  }
                }
              </div>
            }
          </div>

          @if (preparation(); as p) {
            <div class="rounded-lg border border-sky-200 bg-sky-50 p-4 text-sm text-sky-900" role="region" aria-label="Variante en préparation" i18n-aria-label data-configurateur="variante-en-cours">
              <p class="font-medium" i18n>Variante en préparation</p>
              <p class="mt-1" i18n>Changez les réponses de la variante : la configuration retenue est gardée de côté.</p>
              <p class="mt-2 tabular-nums" data-variante-ecart i18n="Différence de prix et de délai de la variante en préparation">Écart : {{ ecartPreparation(e, p) // i18n(ph="ecart") }}</p>
              <label class="mt-3 mb-1 block text-xs font-medium" for="variante-nom" i18n>Nom de la variante</label>
              <input id="variante-nom" class="input" autocomplete="off" data-nom-variante [placeholder]="nomSuggere()" [value]="nomVariante()" (input)="nomVariante.set($any($event.target).value)" />
              @if (messageVariante(); as m) {
                <p class="mt-2 text-red-700" data-variante-message>{{ m }}</p>
              }
              <div class="mt-3 flex flex-wrap gap-2">
                <button type="button" class="btn btn-primary" data-action="garder-variante" [disabled]="attente()" (click)="garderVariante()" i18n>Garder comme variante</button>
                <button type="button" class="btn btn-secondary" data-action="annuler-variante" (click)="annulerVariante()" i18n="bouton annuler|">Annuler</button>
              </div>
            </div>
          } @else {
            <div class="card p-5" data-configurateur="variantes">
              <div class="flex items-center justify-between gap-3">
                <p class="text-xs font-medium tracking-wide text-zinc-500 uppercase" i18n="Variantes d'une configuration">Variantes</p>
                <button
                  type="button"
                  class="text-sm font-medium text-brand-700 hover:underline"
                  data-action="preparer-variante"
                  [disabled]="!peutPreparer() || attente()"
                  [attr.title]="peutPreparer() ? null : textes.cinqVariantes"
                  (click)="commencerVariante()"
                >
                  <ng-container i18n>Préparer une variante</ng-container>
                </button>
              </div>
              @if (!e.variantes.length) {
                <p class="mt-2 text-xs text-zinc-500" i18n>Proposez d'autres choix au client (triple vitrage, autre essence…) : chiffrés à part, hors du total, imprimés sous la ligne du devis.</p>
              }
              @for (v of e.variantes; track $index; let i = $index) {
                <div class="mt-3 border-t border-zinc-100 pt-3 text-sm" [attr.data-variante]="i">
                  @if (renommage() === i) {
                    <input
                      class="input"
                      autocomplete="off"
                      [attr.aria-label]="textes.nomVariante(i + 1)"
                      [attr.data-variante-renommer]="i"
                      [value]="v.nom"
                      (keydown.enter)="renommer(i, $any($event.target).value)"
                      (keydown.escape)="renommage.set(null)"
                      (blur)="renommer(i, $any($event.target).value)"
                    />
                  } @else {
                    <div class="flex justify-between gap-3">
                      <span class="font-medium text-zinc-900" data-variante-nom>{{ v.nom }}</span>
                      <span class="font-medium tabular-nums" [class]="v.possible ? 'text-zinc-900' : 'text-red-700'" data-variante-ecart>{{ ecartVariante(v) }}</span>
                    </div>
                  }
                  <p class="mt-0.5 text-xs text-zinc-500" data-variante-changements>
                    {{ v.changements.join(", ") }} @if (v.possible && v.ecartDelai) {<ng-container i18n="Écart de délai d'une variante, après la liste de ce qui change">· délai {{ ecartDelaiLisible(v.ecartDelai) // i18n(ph="ecart") }}</ng-container>}
                  </p>
                  @if (!v.possible) {
                    <p class="mt-1 text-xs text-red-700" data-variante-motif>{{ v.motif }}</p>
                  }
                  <div class="mt-1.5 flex flex-wrap gap-3 text-xs">
                    <button type="button" class="font-medium text-brand-700 hover:underline" [attr.data-retenir-variante]="i" [disabled]="!v.possible || attente()" (click)="retenir(i)" i18n="Bouton qui fait d'une variante la configuration retenue">Retenir</button>
                    <button type="button" class="text-zinc-600 hover:underline" [attr.data-renommer-variante]="i" [disabled]="attente()" (click)="renommage.set(i)" i18n="Bouton qui renomme une variante">Renommer</button>
                    <button type="button" class="text-zinc-600 hover:underline" [attr.data-retirer-variante]="i" [disabled]="attente()" (click)="retirer(i)" i18n="Bouton qui retire une variante">Retirer</button>
                  </div>
                </div>
              }
              @if (e.variantes.length) {
                <button type="button" class="mt-3 text-sm font-medium text-brand-700 hover:underline" data-action="comparer-variantes" (click)="aller(e.etapes.length)" i18n="Bouton qui compare les variantes dans le récapitulatif">Comparer</button>
              }
            </div>
          }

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
              <p class="mb-1 font-medium" i18n>Formules à revoir dans le modèle</p>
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
            <dd class="tabular-nums">
              @if (e.prix.base === null) {
                <ng-container i18n="Prix d'un produit configuré sans prix catalogue">Sur demande</ng-container>
              } @else {
                {{ montant(e.prix.base) }}
              }
            </dd>
          </div>
          @for (o of e.prix.options; track $index) {
            <div class="flex justify-between gap-3" data-option-prix>
              <dt class="text-zinc-600">{{ o.libelle }}</dt>
              <dd class="tabular-nums">{{ (o.montant >= 0 ? "+ " : "− ") + montant(abs(o.montant)) }}</dd>
            </div>
          }
          <div class="flex justify-between gap-3 border-t border-zinc-100 pt-1 font-medium">
            <dt>
              @if (e.prix.ajouts.length) {
                <ng-container i18n="Prix d'un produit configuré, hors articles ajoutés en lignes séparées">Prix du produit HT</ng-container>
              } @else {
                <ng-container i18n="Prix total d'un produit configuré">Total HT</ng-container>
              }
            </dt>
            <dd class="tabular-nums">
              @if (e.prix.surDemande) {
                <ng-container i18n="Prix d'un produit configuré sans prix catalogue">Sur demande</ng-container>
              } @else {
                {{ montant(e.prix.prixUnitaire) }}
              }
            </dd>
          </div>
          @if (e.prix.ajouts.length) {
            <p class="pt-2 text-xs font-medium tracking-wide text-zinc-500 uppercase" i18n="Articles qu'une configuration ajoute au document">Ajouté en lignes séparées</p>
            @for (a of e.prix.ajouts; track a.articleId) {
              <div class="flex justify-between gap-3" [attr.data-ajout-prix]="a.code">
                <dt class="text-zinc-600">{{ a.designation }} ({{ nombreLisible(a.quantite / 1000) }} {{ a.unite }})</dt>
                <dd class="tabular-nums">+ {{ montant(montantAjout(a)) }}</dd>
              </div>
            }
            <div class="flex justify-between gap-3 border-t border-zinc-100 pt-1 font-medium" data-configurateur="total-ajouts">
              <dt i18n>Total HT, ajouts compris</dt>
              <dd class="tabular-nums">
                @if (e.prix.surDemande) {
                  <ng-container i18n="Prix d'un produit configuré sans prix catalogue">Sur demande</ng-container>
                } @else {
                  {{ montant(totalAvecAjouts(e)) }}
                }
              </dd>
            </div>
          }
        </dl>
      </ng-template>
    } @else if (!erreur()) {
      <p class="text-sm text-zinc-500" i18n>Chargement du configurateur…</p>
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
                  <ng-container i18n="Réponse fixée par une règle du modèle ; le nom de la règle suit">Fixé par « {{ q.fixeePar // i18n(ph="regle") }} »</ng-container>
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
                @if (q.standards.length && !q.fixeePar) {
                  <div class="mt-1.5 flex flex-wrap items-center gap-1.5 text-xs" [attr.data-standards]="q.chemin">
                    <span class="text-zinc-500">
                      @if (q.exactes) {
                        <ng-container i18n="Valeurs proposées pour une question numérique, seules permises">Valeurs possibles :</ng-container>
                      } @else {
                        <ng-container i18n="Valeurs standard proposées pour une question numérique">Standard :</ng-container>
                      }
                    </span>
                    @for (v of q.standards; track v) {
                      <button
                        type="button"
                        class="rounded-full px-2 py-0.5 ring-1"
                        [class]="q.valeur === v ? 'bg-brand-50 font-medium text-brand-700 ring-brand-200' : 'bg-white text-zinc-700 ring-zinc-200 hover:bg-zinc-50'"
                        [attr.data-standard]="v"
                        (click)="appliquerValeur(q, v)"
                      >
                        {{ nombreLisible(v) }}
                      </button>
                    }
                    @if (q.horsStandard && !q.exactes) {
                      <span class="text-amber-800" [attr.data-hors-standard]="q.chemin" i18n="Valeur saisie qui n'est pas une valeur standard">hors standard</span>
                    }
                  </div>
                }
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
                  @if (q.valeur === true) {
                    <ng-container i18n="Réponse à une question oui / non">Oui</ng-container>
                  } @else {
                    <ng-container i18n="Réponse à une question oui / non">Non</ng-container>
                  }
                </button>
              }
              @case ("date") {
                <input type="date" [id]="'q-' + q.chemin" class="input w-48" [attr.data-question]="q.chemin" [value]="q.valeur ?? ''" (change)="repondre(q.chemin, $any($event.target).value || null)" />
              }
              @case ("couleur") {
                <div class="flex items-center gap-3">
                  <input type="color" [id]="'q-' + q.chemin" class="h-10 w-14 rounded border border-zinc-300" [attr.data-question]="q.chemin" [value]="q.valeur ?? '#ffffff'" (change)="repondre(q.chemin, $any($event.target).value)" />
                  <span class="font-mono text-sm text-zinc-600">{{ q.valeur ?? "-" }}</span>
                </div>
              }
              @case ("fichier") {
                @if (fichierJoint(q); as f) {
                  <div class="flex flex-wrap items-center gap-3 rounded-lg border border-zinc-200 bg-white px-3 py-2 text-sm" [attr.data-fichier-joint]="q.chemin">
                    <app-icon name="file-text" class="size-4 text-zinc-400" />
                    <span class="font-medium text-zinc-900">{{ f.nom }}</span>
                    <button type="button" class="text-brand-700 hover:underline" [attr.data-ouvrir-fichier]="q.chemin" (click)="ouvrirFichier(f.fichier)" i18n="Bouton qui ouvre un fichier joint">Ouvrir</button>
                    <button type="button" class="text-brand-700 hover:underline" [attr.data-enregistrer-fichier]="q.chemin" (click)="enregistrerFichier(f.fichier, f.nom)" i18n="Bouton qui enregistre une copie d'un fichier joint">Enregistrer sous…</button>
                    <button type="button" class="text-zinc-600 hover:underline" [attr.data-retirer-fichier]="q.chemin" [disabled]="!!q.fixeePar" (click)="repondre(q.chemin, null)" i18n="Bouton qui retire un fichier joint">Retirer</button>
                  </div>
                } @else {
                  <button type="button" class="btn btn-secondary" [id]="'q-' + q.chemin" [attr.data-joindre]="q.chemin" [disabled]="!!q.fixeePar || envoiFichier() || !!preparation()" [attr.title]="preparation() ? textes.fichierVariante : null" (click)="joindre(q)">
                    <app-icon name="upload" class="size-4" />
                    @if (envoiFichier()) {
                      <ng-container i18n="Fichier en cours d'ajout">Ajout…</ng-container>
                    } @else {
                      <ng-container i18n>Joindre un fichier…</ng-container>
                    }
                  </button>
                }
                <p class="mt-1 text-xs text-zinc-500" i18n>Plan, photo… (10 Mo au plus) : gardé avec la ligne, son nom s'imprime ; il n'est pas envoyé au client.</p>
              }
              @default {
                <input [id]="'q-' + q.chemin" class="input" autocomplete="off" [attr.data-question]="q.chemin" [placeholder]="q.exemple ?? ''" [value]="q.valeur ?? ''" (change)="repondre(q.chemin, $any($event.target).value || null)" />
              }
            }
            @if (erreurVisible(q, etape)) {
              <p class="mt-1.5 text-sm text-red-700" [attr.data-erreur]="q.chemin">{{ q.erreur }}</p>
              @if (q.type === "nombre" && !q.fixeePar) {
                @if (q.propositions.length) {
                  <div class="mt-1.5 flex flex-wrap items-center gap-2 text-sm" [attr.data-propositions]="q.chemin">
                    <span class="text-zinc-600" i18n="Valeurs qu'une question numérique accepte">Valeurs acceptées :</span>
                    @for (p of q.propositions; track p.valeur) {
                      <button type="button" [class]="classePastilleAction" [attr.data-proposition]="q.chemin" (click)="appliquerValeur(q, p.valeur)">{{ p.texte }}</button>
                    }
                  </div>
                } @else if (valeurCherchable(q)) {
                  @if (rechercheDe(q.chemin, null)) {
                    <ng-container *ngTemplateOutlet="deblocages; context: { $implicit: q, reponse: null }" />
                  } @else {
                    <button type="button" class="mt-1.5 text-sm font-medium text-brand-700 hover:underline" [attr.data-chercher-valeur]="q.chemin" (click)="chercherDeblocage(q.chemin, null)">
                      <ng-container i18n>Chercher une valeur acceptée</ng-container>
                    </button>
                  }
                }
              }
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
          [attr.aria-label]="textes.chercherReponses(q.libelle)"
          placeholder="Chercher (ex. 16 Go, Intel)…"
          i18n-placeholder="Recherche parmi les réponses d'une question ; l'exemple cite des réponses possibles"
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
            [attr.data-indisponible]="r.disponible ? null : 'true'"
            [attr.aria-describedby]="explicationDe(q)?.code === r.code ? 'explication-' + q.chemin : null"
            [attr.title]="titreVignette(q, r)"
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
            @if (!r.disponible && !q.fixeePar) {
              <span class="text-xs text-zinc-600 underline underline-offset-2" [attr.data-pourquoi]="r.code" i18n="Lien sous une réponse grisée, qui explique pourquoi">Pourquoi ?</span>
            }
            @if (estChoisie(q, r)) {
              <span class="absolute top-2 right-2 flex size-5 items-center justify-center rounded-full bg-brand-500 text-white">
                <app-icon name="check" class="size-3.5" />
              </span>
            }
          </button>
        }
      </div>
      @if (explicationDe(q); as r) {
        <div
          class="mt-3 rounded-lg border border-zinc-200 bg-zinc-50 p-4 text-sm"
          role="region"
          [id]="'explication-' + q.chemin"
          [attr.aria-label]="titreExplication(r)"
          [attr.data-explication]="q.chemin"
        >
          <div class="flex items-start justify-between gap-3">
            <p class="font-medium text-zinc-900">{{ titreExplication(r) }}</p>
            <button type="button" class="text-zinc-400 hover:text-zinc-700" aria-label="Fermer l'explication" i18n-aria-label data-explication-fermer (click)="fermerExplication()">
              <app-icon name="x" class="size-4" />
            </button>
          </div>
          <ul class="mt-2 list-disc space-y-0.5 pl-5 text-zinc-700">
            @for (m of motifsAffiches(r, modeClient()); track $index) {
              <li data-motif>{{ m }}</li>
            }
          </ul>
          <ng-container *ngTemplateOutlet="deblocages; context: { $implicit: q, reponse: r }" />
        </div>
      }
    </ng-template>

    <ng-template #deblocages let-q let-r="reponse">
      @if (rechercheDe(q.chemin, r?.code ?? null); as x) {
        @if (x.erreur) {
          <p class="mt-3 text-sm text-red-700" data-deblocage-erreur>{{ x.erreur }}</p>
        } @else if (!x.resultat) {
          <p class="mt-3 text-sm text-zinc-500" data-deblocage-recherche>
            @if (r) {
              <ng-container i18n="Recherche en cours de ce qui rend possible une réponse grisée">Recherche de ce qui le rend possible…</ng-container>
            } @else {
              <ng-container i18n="Recherche en cours d'une valeur acceptée pour une question numérique">Recherche d'une valeur acceptée…</ng-container>
            }
          </p>
        } @else if (x.resultat.propositions.length) {
          <p class="mt-3 text-xs font-medium tracking-wide text-zinc-500 uppercase">
            @if (r) {
              <ng-container i18n="Changements qui rendent possible une réponse grisée">Ce qui le rend possible</ng-container>
            } @else {
              <ng-container i18n="Valeurs qu'une question numérique accepte">Valeurs acceptées</ng-container>
            }
          </p>
          <div class="mt-1.5 flex flex-wrap gap-2">
            @for (d of x.resultat.propositions; track $index) {
              <button type="button" [class]="classePastilleAction" [attr.data-deblocage]="d.chemin" (click)="appliquer(d, q, r)">{{ d.texte }}</button>
            }
          </div>
          @if (!x.resultat.complet) {
            <p class="mt-2 text-xs text-zinc-500" i18n>Recherche arrêtée avant la fin : d'autres changements sont possibles.</p>
          }
        } @else {
          <p class="mt-3 text-sm text-zinc-500" data-deblocage-aucun>
            @if (x.resultat.complet) {
              <ng-container i18n>Aucun changement simple ne suffit : plusieurs choix sont à revoir ensemble.</ng-container>
            } @else {
              <ng-container i18n>Rien trouvé dans le temps imparti.</ng-container>
            }
          </p>
        }
      }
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
  /** Le brouillon du modèle au lieu de sa version publiée (onglet « Essayer » de l'éditeur, étape U2). */
  readonly brouillon = input(false);
  readonly etatChange = output<EtatConfiguration>();
  /** Une variante se prépare (étape U4) : la configuration retenue ne s'applique pas pendant ce temps. */
  readonly preparationChange = output<boolean>();
  /** Un changement attend son évaluation : l'état reçu n'est pas encore celui de l'écran. */
  readonly attenteChange = output<boolean>();

  protected readonly saisie = signal<SaisieConfiguration>(saisieVide());
  protected readonly etat = signal<EtatConfiguration | null>(null);
  protected readonly erreur = signal<string | null>(null);
  /** Fichier en cours d'ajout (réponse « Fichier »). */
  protected readonly envoiFichier = signal(false);
  protected readonly calcul = signal(false);
  /** Un changement attend son évaluation (de la saisie jusqu'à la réponse du serveur). */
  protected readonly attente = signal(false);
  protected readonly etapeActive = signal(0);
  protected readonly instances = signal<Record<string, number>>({});
  protected readonly vue = signal<Vue>("interieur");
  /** Étapes dont les erreurs sont montrées (après « Suivant ») ; questions déjà touchées. */
  private readonly etapesMontrees = signal<ReadonlySet<string>>(new Set());
  private readonly touchees = signal<ReadonlySet<string>>(new Set());
  /** Nombres en cours de frappe, par chemin (le texte tapé reste tel quel). */
  private readonly nombresTapes = signal<Record<string, string>>({});
  /** Réponse grisée dont l'explication est ouverte (une à la fois, étape U1). */
  protected readonly explication = signal<{ chemin: string; reponse: string } | null>(null);
  /**
   * Recherche de ce qui rend possible une réponse grisée, ou d'une valeur acceptée pour un
   * nombre refusé (`reponse` vide) ; oubliée dès que la saisie change.
   */
  protected readonly recherche = signal<{ cle: string; resultat: ResultatDeblocage | null; erreur: string | null } | null>(null);

  /**
   * Variante en préparation (étape U4) : la configuration retenue gardée de côté, ses prix et
   * son délai ; les réponses changées en attendant sont celles de la variante.
   */
  protected readonly preparation = signal<{
    reference: SaisieConfiguration;
    prix: number | null;
    prixClient: number | null;
    delai: number;
    complement: number;
  } | null>(null);
  protected readonly nomVariante = signal("");
  protected readonly messageVariante = signal<string | null>(null);
  /** Variante dont le nom se modifie. */
  protected readonly renommage = signal<number | null>(null);
  protected readonly peutPreparer = computed(() => !!this.etat() && (this.saisie().variantes?.length ?? 0) < VARIANTES_MAX);
  /** Nom proposé : la réponse choisie si une seule change, sinon « Variante n ». */
  protected readonly nomSuggere = computed(() => {
    const p = this.preparation();
    const e = this.etat();
    if (!p || !e) return "";
    const chemins = Object.keys(changementsDeSaisie(p.reference, this.saisie(), (c) => questionAuChemin(e.etapes, c)?.valeur));
    return nomPropose(e.etapes, chemins, (p.reference.variantes?.length ?? 0) + 1);
  });
  protected readonly ecartDelaiLisible = ecartDelaiLisible;
  protected readonly textes = {
    cinqVariantes: $localize`:Infobulle du bouton « Préparer une variante », grisé:Cinq variantes au plus.`,
    fichierVariante: $localize`:Infobulle du bouton « Joindre un fichier », grisé pendant la préparation d'une variante:Un fichier se joint à la configuration, pas à une variante.`,
    nomVariante: (numero: number) => $localize`:Nom accessible du champ qui renomme une variante:Nom de la variante ${numero}:numero:`,
    chercherReponses: (question: string) => $localize`:Nom accessible de la recherche parmi les réponses d'une question:Chercher parmi les réponses : ${question}:question:`,
  };
  /** Code tapé pour remplir la configuration (étape U5) ; `null` : champ fermé. */
  protected readonly codeTape = signal<string | null>(null);
  protected readonly erreurCode = signal<string | null>(null);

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
  protected readonly motifsAffiches = motifsAffiches;
  protected readonly abs = Math.abs;
  protected readonly classePastilleAction =
    "rounded-full bg-white px-3 py-1 text-sm font-medium text-brand-700 ring-1 ring-brand-200 hover:bg-brand-50";

  /** Ce que le serveur évalue : l'article, la saisie et le contexte de vente. */
  private readonly demande = computed<DemandeConfiguration>(() => ({
    articleId: this.articleId(),
    saisie: this.saisie(),
    quantite: this.quantite(),
    clientId: this.clientId(),
    tarifId: this.tarifId(),
    date: this.date(),
    brouillon: this.brouillon(),
  }));

  constructor() {
    effect(() => {
      const initiale = this.saisieInitiale();
      if (initiale) untracked(() => this.saisie.set(initiale));
    });
    effect(() => {
      const demande = this.demande();
      untracked(() => this.planifier(demande));
    });
  }

  private planifier(demande: DemandeConfiguration): void {
    clearTimeout(this.minuteur);
    const n = ++this.numero;
    // En attente dès le changement, pas seulement quand l'appel part (audit : « Appliquer »
    // prenait l'état d'avant la dernière frappe).
    this.marquerAttente(true);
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
          // Pendant la préparation d'une variante, la configuration retenue reste celle d'avant.
          if (!this.preparation()) this.etatChange.emit(e);
        } catch (err) {
          if (n === this.numero) this.erreur.set(versErreurApp(err).message);
        } finally {
          if (n === this.numero) {
            this.calcul.set(false);
            // Un fichier encore en route garde l'attente (audit : « Appliquer » partait sans lui).
            this.marquerAttente(this.envoiFichier());
          }
        }
      },
      this.etat() ? DELAI_EVALUATION : 0,
    );
  }

  /** Toute modification de la saisie met l'écran « en attente » tout de suite (deux clics de
   *  suite ne voient jamais l'état d'avant : audit de l'assistant). */
  private changerSaisie(nouvelle: () => SaisieConfiguration): void {
    this.mettreAJourSaisie(() => nouvelle());
  }

  private mettreAJourSaisie(f: (s: SaisieConfiguration) => SaisieConfiguration): void {
    const avant = this.saisie();
    this.saisie.update(f);
    // Même saisie : pas de nouvelle évaluation, donc pas d'attente.
    if (this.saisie() !== avant) this.marquerAttente(true);
  }

  private marquerAttente(en: boolean): void {
    if (this.attente() === en) return;
    this.attente.set(en);
    this.attenteChange.emit(en);
  }

  protected repondre(chemin: string, valeur: ValeurReponse | undefined): void {
    this.touchees.update((s) => new Set(s).add(chemin));
    this.mettreAJourSaisie((s) => avecReponse(s, chemin, valeur));
    this.recherche.set(null);
  }

  /** Prépare une variante : la saisie en cours est gardée de côté, les changements suivants sont ceux de la variante. */
  protected commencerVariante(): void {
    const e = this.etat();
    if (!e || !this.peutPreparer()) return;
    this.preparation.set({
      reference: this.saisie(),
      prix: e.prix.surDemande ? null : e.prix.prixUnitaire,
      prixClient: e.propose?.propose.prixNet ?? null,
      delai: e.delaiJours,
      complement: complementDe(e),
    });
    this.nomVariante.set("");
    this.messageVariante.set(null);
    this.renommage.set(null);
    this.changerSaisie(() => sansVariantes(this.saisie()));
    this.preparationChange.emit(true);
  }

  /** Les réponses changées deviennent une variante ; la configuration retenue revient. */
  protected garderVariante(): void {
    const p = this.preparation();
    const e = this.etat();
    if (!p || !e || this.attente()) return;
    const reponses = changementsDeSaisie(p.reference, this.saisie(), (c) => questionAuChemin(e.etapes, c)?.valeur);
    if (!Object.keys(reponses).length) {
      this.messageVariante.set($localize`Aucune réponse n'a changé : choisissez d'abord celles de la variante.`);
      return;
    }
    const nom = this.nomVariante().trim() || this.nomSuggere();
    this.terminerPreparation(avecVariante(p.reference, { nom, reponses }));
  }

  protected annulerVariante(): void {
    const p = this.preparation();
    if (p) this.terminerPreparation(p.reference);
  }

  private terminerPreparation(saisie: SaisieConfiguration): void {
    this.preparation.set(null);
    this.messageVariante.set(null);
    this.nombresTapes.set({});
    this.fermerExplication();
    this.changerSaisie(() => saisie);
    this.preparationChange.emit(false);
  }

  protected basculerSaisieCode(): void {
    this.codeTape.set(this.codeTape() === null ? "" : null);
    this.erreurCode.set(null);
  }

  /** Un code tapé remplit toute la configuration (étape U5) ; les variantes restent. */
  protected async lireCode(): Promise<void> {
    const texte = this.codeTape()?.trim();
    if (!texte) return;
    const contexte = this.preparation();
    try {
      // L'essai d'un modèle lit son brouillon, comme il l'évalue (audit).
      const lu = await this.service.lireCode(texte, this.articleId(), this.date(), this.brouillon());
      // Une variante commencée ou abandonnée pendant la lecture : le code ne remplace rien.
      if (this.preparation() !== contexte) return;
      const variantes = this.saisie().variantes;
      this.nombresTapes.set({});
      this.fermerExplication();
      this.changerSaisie(() => variantes?.length ? { ...lu.saisie, variantes } : lu.saisie);
      this.codeTape.set(null);
      this.erreurCode.set(null);
    } catch (e) {
      this.erreurCode.set(versErreurApp(e).message);
    }
  }

  /** Échange la variante et la configuration retenue : l'ancienne devient une variante. */
  protected retenir(rang: number): void {
    const e = this.etat();
    const v = this.saisie().variantes?.[rang];
    if (!e || !v || this.attente()) return;
    const chemins = Object.keys(v.reponses);
    const nom = chemins.length === 1 ? nomPropose(e.etapes, chemins, rang + 1) : $localize`:Nom donné à l'ancienne configuration retenue, devenue une variante:Configuration précédente`;
    this.nombresTapes.set({});
    this.fermerExplication();
    this.mettreAJourSaisie((s) => retenirVariante(s, rang, (c) => questionAuChemin(e.etapes, c)?.valeur, nom));
  }

  protected retirer(rang: number): void {
    if (this.attente()) return;
    this.renommage.set(null);
    this.mettreAJourSaisie((s) => sansVariante(s, rang));
  }

  protected renommer(rang: number, nom: string): void {
    if (this.renommage() !== rang) return;
    this.renommage.set(null);
    if (nom.trim()) this.mettreAJourSaisie((s) => varianteRenommee(s, rang, nom));
  }

  /** Écart d'une variante : prix du client quand il y en a un, sinon prix catalogue. */
  protected ecartVariante(v: VarianteEtat): string {
    if (!v.possible) return $localize`:accord avec « variante »|Variante impossible avec ces choix:impossible`;
    const ecart = this.clientId() && v.ecartClient !== null ? v.ecartClient : v.ecartCatalogue;
    return ecart === null ? $localize`:Écart de prix d'une variante sans prix catalogue:sur demande` : ecartLisible(ecart);
  }

  protected prixVariante(v: VarianteEtat): string {
    if (!v.possible) return "-";
    const prix = this.clientId() && v.prixClient !== null ? v.prixClient : v.prixUnitaire;
    return prix === null ? $localize`:Prix d'un produit configuré sans prix catalogue:Sur demande` : montant(prix);
  }

  protected prixRetenu(e: EtatConfiguration): string {
    if (e.prix.surDemande) return $localize`:Prix d'un produit configuré sans prix catalogue:Sur demande`;
    return montant(this.clientId() && e.propose ? e.propose.propose.prixNet : e.prix.prixUnitaire);
  }

  /** Écart de la variante en préparation face à la configuration retenue. */
  protected ecartPreparation(e: EtatConfiguration, p: { prix: number | null; prixClient: number | null; delai: number; complement: number }): string {
    if (e.prix.surDemande || p.prix === null) return $localize`:Écart de prix d'une variante sans prix catalogue:prix sur demande`;
    // Les articles ajoutés par les règles et l'éco-contribution comptent aussi, comme dans
    // l'écart de la variante gardée (sixième audit : « même prix » puis « − 90 € »).
    const complement = complementDe(e) - p.complement;
    const client = !!(this.clientId() && e.propose && p.prixClient !== null);
    const ecart = (client ? e.propose!.propose.prixNet - p.prixClient! : e.prix.prixUnitaire - (p.prix ?? 0)) + complement;
    const delai = ecartDelaiLisible(e.delaiJours - p.delai);
    // Pour un client, les articles ajoutés comptent ici au prix catalogue ; le serveur applique
    // ses conditions en gardant la variante (relecture du sixième audit).
    const ecartHt = ecartLisible(ecart);
    let texte = ecart === 0 ? ecartLisible(0) : $localize`:Écart de prix d'une variante, hors taxes:${ecartHt}:ecart: HT`;
    if (client && complement !== 0) {
      texte = $localize`:Écart de prix approché de la variante en préparation:${texte}:ecart: environ (articles ajoutés au prix catalogue)`;
    }
    return delai ? $localize`:Écart de prix, puis écart de délai, de la variante en préparation:${texte}:ecart:, délai ${delai}:delai:` : texte;
  }

  /** Réponse grisée dont l'explication est ouverte sous cette question (toujours grisée). */
  protected explicationDe(q: QuestionEtat): ReponseEtat | null {
    const x = this.explication();
    if (!x || x.chemin !== q.chemin) return null;
    const r = q.reponses.find((y) => y.code === x.reponse);
    return r && !r.disponible ? r : null;
  }

  protected titreExplication(r: ReponseEtat): string {
    return $localize`:Titre de l'explication d'une réponse grisée:« ${r.libelle}:reponse: » n'est pas possible avec ces choix`;
  }

  protected titreVignette(q: QuestionEtat, r: ReponseEtat): string | null {
    if (r.disponible || q.fixeePar) return r.description;
    const motifs = motifsAffiches(r, this.modeClient()).join(" ");
    return $localize`:Infobulle d'une réponse grisée ; les raisons viennent d'abord:${motifs}:raisons: Cliquez pour savoir quoi changer.`;
  }

  /** Ouvre (ou ferme) l'explication d'une réponse grisée et cherche ce qui la rend possible. */
  private basculerExplication(q: QuestionEtat, r: ReponseEtat): void {
    const x = this.explication();
    if (x?.chemin === q.chemin && x.reponse === r.code) {
      this.fermerExplication();
      return;
    }
    this.explication.set({ chemin: q.chemin, reponse: r.code });
    void this.chercherDeblocage(q.chemin, r.code);
  }

  protected fermerExplication(): void {
    this.explication.set(null);
    this.recherche.set(null);
  }

  /** La recherche en cours ou finie pour cette question (et cette réponse grisée). */
  protected rechercheDe(chemin: string, reponse: string | null) {
    const x = this.recherche();
    return x && x.cle === `${chemin}|${reponse ?? ""}` ? x : null;
  }

  /** Demande au serveur ce qui rend possible une réponse grisée, ou une valeur acceptée. */
  protected async chercherDeblocage(chemin: string, reponse: string | null): Promise<void> {
    const cle = `${chemin}|${reponse ?? ""}`;
    this.recherche.set({ cle, resultat: null, erreur: null });
    try {
      const resultat = await this.service.debloquer(this.demande(), chemin, reponse);
      if (this.recherche()?.cle === cle) this.recherche.set({ cle, resultat, erreur: null });
    } catch (e) {
      if (this.recherche()?.cle === cle) this.recherche.set({ cle, resultat: null, erreur: versErreurApp(e).message });
    }
  }

  /** Applique un changement proposé, et choisit la réponse grisée qu'il rend possible. */
  protected appliquer(d: Deblocage, q: QuestionEtat, r: ReponseEtat | null): void {
    this.oublierFrappe(d.chemin);
    this.touchees.update((s) => new Set(s).add(d.chemin).add(q.chemin));
    this.mettreAJourSaisie((s) => {
      const suite = avecReponse(s, d.chemin, d.valeur);
      return r ? avecReponse(suite, q.chemin, valeurAvec(q, r)) : suite;
    });
    this.fermerExplication();
  }

  /** Une valeur acceptée proposée sous un nombre refusé. */
  protected appliquerValeur(q: QuestionEtat, valeur: number): void {
    this.oublierFrappe(q.chemin);
    this.repondre(q.chemin, valeur);
  }

  /** Nombre refusé par une formule de validation : une valeur acceptée se cherche. */
  protected valeurCherchable(q: QuestionEtat): boolean {
    return q.type === "nombre" && typeof q.valeur === "number" && !q.propositions.length;
  }

  /** Le champ montre de nouveau la valeur retenue au lieu du texte tapé. */
  private oublierFrappe(chemin: string): void {
    this.nombresTapes.update((m) => Object.fromEntries(Object.entries(m).filter(([c]) => c !== chemin)));
  }

  /** Fichier joint à une question « Fichier » (dans la saisie : la valeur affichée est son nom). */
  protected fichierJoint(q: QuestionEtat) {
    return fichierDe(reponseSaisie(this.saisie(), q.chemin));
  }

  /** Joint un fichier (rangé par le serveur, 10 Mo au plus) à une question « Fichier ». */
  protected async joindre(q: QuestionEtat): Promise<void> {
    const chemin = await choisirFichierAOuvrir({ titre: $localize`:Titre de la fenêtre de choix d'un fichier:Joindre un fichier : ${q.libelle}:question:`, filtres: [] });
    if (!chemin) return;
    // En attente pendant l'envoi : « Appliquer » ou « Garder » ne partent pas sans le fichier,
    // et le fichier ne tombe pas dans une autre configuration (audit).
    const contexte = this.preparation();
    this.envoiFichier.set(true);
    this.marquerAttente(true);
    let repondu = false;
    try {
      const f = await this.service.ajouterFichier(chemin);
      if (this.preparation() !== contexte) {
        this.erreur.set($localize`Le fichier n'a pas été joint : la variante en préparation a changé pendant l'envoi. Joignez-le de nouveau.`);
      } else {
        this.repondre(q.chemin, { fichier: f.fichier, nom: f.nom });
        repondu = true;
        this.erreur.set(null);
      }
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoiFichier.set(false);
      // Rien de joint : une évaluation de la saisie telle quelle lève l'attente.
      if (!repondu) this.planifier(this.demande());
    }
  }

  protected async ouvrirFichier(fichier: number): Promise<void> {
    try {
      await this.service.ouvrirFichier(fichier);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected async enregistrerFichier(fichier: number, nom: string): Promise<void> {
    try {
      await this.service.enregistrerFichierSous(fichier, nom);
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
    if (q.fixeePar) return;
    if (!r.disponible) {
      this.basculerExplication(q, r);
      return;
    }
    if (q.type === "choix_multiple") {
      const actuelles = Array.isArray(q.valeur) ? q.valeur : [];
      const suite = actuelles.includes(r.code) ? actuelles.filter((c) => c !== r.code) : [...actuelles, r.code];
      this.repondre(q.chemin, suite);
    } else {
      this.repondre(q.chemin, r.code);
    }
  }

  protected valeurNombre(q: QuestionEtat): string {
    // Fixée par une règle : la valeur de la règle, pas ce qui avait été tapé (audit).
    const tape = q.fixeePar ? undefined : this.nombresTapes()[q.chemin];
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
    if (!r.disponible) return "cursor-pointer border-zinc-200 bg-zinc-50 opacity-60";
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
    return formaterNombre(centiemes / 10_000, { style: "percent", maximumFractionDigits: 1 });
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
