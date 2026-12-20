import { CdkDrag, CdkDragDrop, CdkDragHandle, CdkDropList } from "@angular/cdk/drag-drop";
import { ChangeDetectionStrategy, Component, computed, effect, inject, signal, untracked, viewChild } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";

import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { versErreurApp } from "../../core/commande";
import { champsDeLAction, deplacer, deplacerQuestion, partiesModele } from "../../core/configurateur/admin.logique";
import {
  ActionRegle,
  ArticleLie,
  CasTest,
  ElementModele,
  EtatPublication,
  LIBELLES_ACTION,
  LIBELLES_TYPE_QUESTION,
  ModeleResume,
  QuestionResume,
  SaisieEtape,
  SaisieModele,
  SaisieRegle,
  SaisieSousProduit,
} from "../../core/configurateur/admin.model";
import { ConfigurateurAdminService } from "../../core/configurateur/admin.service";
import { EtatConfiguration, SaisieConfiguration } from "../../core/configurateur/configurateur.model";
import { resumePublication } from "../../core/configurateur/publication.logique";
import { ConfigurateurComponent } from "../../shared/configurateur/configurateur";
import { ChampExpressionComponent } from "../../shared/expressions/champ-expression";
import { IconComponent } from "../../shared/icon.component";
import { Onglet, OngletsComponent } from "../../shared/ui/onglets";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { AvecModificationsNonEnregistrees } from "../../shared/ui/garde-modifications";
import { NotificationService } from "../../shared/ui/notifications";
import { GrilleArticleComponent } from "./grille-article.component";
import { ReglagesArticleComponent } from "./reglages-article.component";
import { TestsModeleComponent } from "./tests-modele.component";
import { VersionsModeleComponent } from "./versions-modele.component";

function modeleVide(): SaisieModele {
  return {
    id: null,
    code: null,
    nom: "",
    texteDevis: null,
    dessin: "aucun",
    actif: true,
    gabaritCode: null,
    imprimerCode: false,
    // Libellé enregistré tel quel avec le modèle (donnée de l'utilisateur, pas un texte de l'écran).
    elements: [{ genre: "etape", id: null, code: null, libelle: "Dimensions", description: null, facultative: false, questions: [] }], // i18n-ignorer
    regles: [],
  };
}

const ACTIONS = Object.entries(LIBELLES_ACTION) as [ActionRegle, string][];

/**
 * Éditeur de modèle du configurateur (`/configurateur/modeles/nouveau`, `/configurateur/modeles/:id`,
 * étape C6b) : étapes et emplacements (glissés pour les ordonner), questions glissées d'une
 * étape à l'autre, règles, texte de ligne et dessin, essai. Un seul enregistrement ; les
 * erreurs s'affichent sous leur champ.
 */
/** L'article d'un texte tapé : son id, `null` pour un texte vide, `undefined` s'il n'en est pas un. */
function idOuNul(id: number | null, texte: string): number | null | undefined {
  if (id !== null) return id;
  return texte.trim() ? undefined : null;
}

/** Message d'un texte tapé dans « Article » qui n'est pas un article. */
const articleInconnu = (t: string) => {
  const texte = t.trim();
  return $localize`:Article d'un emplacement de sous-produits:« ${texte}:texte: » n'est pas un article : choisissez-le dans la liste.`;
};

@Component({
  selector: "app-modele-configurateur",
  changeDetection: ChangeDetectionStrategy.OnPush,
  // Pendant l'enregistrement, la page ne se modifie pas : la réponse du serveur ne remplace
  // plus une frappe faite entre-temps (audit).
  host: { "[attr.inert]": "envoi() ? '' : null" },
  imports: [
    FormsModule,
    RouterLink,
    CdkDropList,
    CdkDrag,
    CdkDragHandle,
    IconComponent,
    OngletsComponent,
    ChampExpressionComponent,
    ConfigurateurComponent,
    ReglagesArticleComponent,
    GrilleArticleComponent,
    TestsModeleComponent,
    VersionsModeleComponent,
  ],
  template: `
    <a routerLink="/configurateur" class="mb-3 inline-flex items-center gap-1.5 text-sm font-medium text-zinc-500 hover:text-zinc-800">
      <app-icon name="arrow-left" class="size-4" /> <ng-container i18n="Lien de retour vers la liste des produits configurables">Produits configurables</ng-container>
    </a>
    @let m = modele();
    <div class="mb-6 flex flex-wrap items-end justify-between gap-4">
      <div class="grid flex-1 gap-4 sm:grid-cols-[minmax(0,2fr)_minmax(0,1fr)_auto]">
        <label class="block text-sm">
          <span class="font-medium text-zinc-700" i18n="modèle de configuration|">Nom du modèle</span>
          <input id="modele-nom" class="input mt-1" [ngModel]="m.nom" (ngModelChange)="maj({ nom: $event })" [attr.aria-invalid]="!!erreur('nom')" />
          @if (erreur("nom"); as e) {
            <span class="champ-erreur" data-erreur="nom">{{ e }}</span>
          }
        </label>
        <label class="block text-sm">
          <span class="font-medium text-zinc-700" i18n="Code d'un modèle de configuration">Code</span>
          <input id="modele-code" class="input mt-1 font-mono" [ngModel]="m.code ?? ''" (ngModelChange)="maj({ code: $event || null })" placeholder="Automatique" i18n-placeholder="Code créé automatiquement s'il est laissé vide" />
          @if (erreur("code"); as e) {
            <span class="champ-erreur" data-erreur="code">{{ e }}</span>
          }
        </label>
        <label class="mb-2 inline-flex items-center gap-2 self-end text-sm text-zinc-700">
          <input id="modele-actif" type="checkbox" class="size-4 accent-brand-600" [ngModel]="m.actif" (ngModelChange)="maj({ actif: $event })" />
          <ng-container i18n="accord avec « modèle »|">Actif</ng-container>
        </label>
      </div>
      <button type="button" class="btn btn-primary" data-modele="enregistrer" [disabled]="envoi()" (click)="enregistrer()">
        <app-icon name="check" class="size-4" />
        @if (envoi()) {
          <ng-container i18n>Enregistrement…</ng-container>
        } @else {
          <ng-container i18n>Enregistrer le modèle</ng-container>
        }
      </button>
    </div>
    @if (articles().length || parents().length) {
      <p class="mb-4 text-sm text-zinc-600" data-modele="articles">
        @if (articles().length) {
          <ng-container i18n="Suivi de la liste des articles chiffrés par ce modèle">Chiffre :</ng-container>
          @for (a of articles(); track a.id; let dernier = $last) {
            <a [routerLink]="['/bibliotheque', a.id]" class="font-medium text-zinc-900 hover:underline">{{ a.designation }}</a>{{ dernier ? "" : ", " }}
          }
        }
        @if (parents().length) {
          <span class="ml-2" i18n="Suivi de la liste des modèles qui utilisent celui-ci comme sous-produit">Sous-produit de : {{ nomsParents() // i18n(ph="modeles") }}</span>
        }
      </p>
    }
    @if (bandeau(); as b) {
      <p
        class="mb-4 flex items-center gap-2 rounded-lg border px-3 py-2 text-sm"
        [class]="b.ton === 'alerte' ? 'border-amber-200 bg-amber-50 text-amber-900' : b.ton === 'info' ? 'border-emerald-200 bg-emerald-50 text-emerald-900' : 'border-zinc-200 bg-zinc-50 text-zinc-700'"
        data-modele="publication"
      >
        <app-icon name="info" class="size-4 shrink-0" />
        <span>{{ b.texte }}</span>
        <button type="button" class="ml-auto shrink-0 font-medium underline" data-modele="voir-versions" (click)="onglet.set('versions')" i18n="Onglet des versions publiées d'un modèle">Versions</button>
      </p>
    }

    <app-onglets class="mb-5" libelle="Modèle" i18n-libelle="Nom accessible des onglets de l'éditeur de modèle" [onglets]="onglets()" [(actif)]="onglet" />

    @if (parArticle() && m.id && articles().length) {
      <label class="mb-4 flex flex-wrap items-center gap-3 text-sm">
        <span class="font-medium text-zinc-700" i18n="Article choisi pour les onglets Articles, Prix et Essayer">Article</span>
        <select #choixArticle id="essai-article" class="input w-80" (change)="changerArticle(choixArticle)">
          @for (a of articles(); track a.id) {
            <option [value]="a.id" [selected]="a.id === articleEssai()">{{ a.designation }} ({{ a.code }})</option>
          }
        </select>
      </label>
    }
    @if (m.id && articles().length && articleEssai(); as a) {
      @if (visites().has("articles")) {
        <div [class.hidden]="onglet() !== 'articles'" data-modele="reglages">
          <app-reglages-article [articleId]="a" [versionModele]="versionModele()" />
        </div>
      }
      @if (visites().has("prix")) {
        <div [class.hidden]="onglet() !== 'prix'" data-modele="grille">
          <app-grille-article [articleId]="a" [versionModele]="versionModele()" />
        </div>
      }
    }

    @switch (onglet()) {
      @case ("etapes") {
        <div cdkDropList (cdkDropListDropped)="deposerElement($event)" class="space-y-4" data-modele="elements">
          @if (erreur("elements"); as e) {
            <p class="text-sm text-red-700" data-erreur="elements">{{ e }}</p>
          }
          @for (el of m.elements; track $index; let i = $index) {
            <div class="card p-5" cdkDrag [attr.data-element]="i" [attr.data-genre]="el.genre">
              <div class="mb-3 flex items-center gap-3">
                <button type="button" class="cursor-grab text-zinc-400" cdkDragHandle [attr.aria-label]="textes.deplacerElement(i + 1)">
                  <app-icon name="grip-vertical" class="size-4" />
                </button>
                <span class="text-xs font-medium tracking-wide text-zinc-500 uppercase">
                  @if (el.genre === "etape") {
                    <ng-container i18n="Étape d'un modèle de configuration, numérotée">Étape {{ i + 1 // i18n(ph="numero") }}</ng-container>
                  } @else {
                    <ng-container i18n="Emplacement de sous-produits d'un modèle">Sous-produits</ng-container>
                  }
                </span>
                <span class="flex-1"></span>
                <button type="button" class="btn-icon" [attr.aria-label]="textes.retirerElement(i + 1)" (click)="retirerElement(i)">
                  <app-icon name="trash" class="size-4" />
                </button>
              </div>
              @if (el.genre === "etape") {
                <div class="grid gap-4 sm:grid-cols-6">
                  <label class="block text-sm sm:col-span-3">
                    <span class="font-medium text-zinc-700" i18n="Libellé d'une étape">Libellé</span>
                    <input [id]="'etape-libelle-' + i" class="input mt-1" [ngModel]="el.libelle" (ngModelChange)="majElement(i, { libelle: $event })" />
                    @if (erreur("elements." + i + ".libelle"); as e) {
                      <span class="champ-erreur">{{ e }}</span>
                    }
                  </label>
                  <label class="block text-sm sm:col-span-2">
                    <span class="font-medium text-zinc-700" i18n="description du configurateur|Description d'une étape">Description</span>
                    <input [id]="'etape-description-' + i" class="input mt-1" [ngModel]="el.description ?? ''" (ngModelChange)="majElement(i, { description: $event || null })" />
                  </label>
                  <label class="mt-6 inline-flex items-center gap-2 text-sm text-zinc-700 sm:col-span-1">
                    <input type="checkbox" class="size-4 accent-brand-600" [ngModel]="el.facultative" (ngModelChange)="majElement(i, { facultative: $event })" />
                    <ng-container i18n="accord avec « étape »|">Facultative</ng-container>
                  </label>
                </div>
                <div
                  class="mt-4 min-h-12 space-y-2 rounded-lg border border-dashed border-zinc-200 p-2"
                  cdkDropList
                  [id]="'questions-' + i"
                  [cdkDropListData]="i"
                  [cdkDropListConnectedTo]="listesQuestions()"
                  (cdkDropListDropped)="deposerQuestion($event)"
                  [attr.data-etape-questions]="i"
                >
                  @for (qid of el.questions; track qid; let k = $index) {
                    @if (question(qid); as q) {
                      <div class="flex items-center gap-3 rounded-md bg-zinc-50 px-3 py-2 text-sm" cdkDrag [attr.data-question-placee]="q.code">
                        <app-icon name="grip-vertical" class="size-4 cursor-grab text-zinc-400" />
                        <a [routerLink]="['/structure/questions', q.id]" class="font-medium text-zinc-900 hover:underline">{{ q.libelle }}</a>
                        <span class="font-mono text-xs text-zinc-400">{{ q.code }}</span>
                        <span class="text-xs text-zinc-500">{{ libellesType[q.type] }}</span>
                        <span class="flex-1"></span>
                        <button type="button" class="btn-icon" [attr.aria-label]="textes.retirerQuestion(q.libelle)" (click)="retirerQuestion(i, k)">
                          <app-icon name="x" class="size-4" />
                        </button>
                      </div>
                    }
                  } @empty {
                    <p class="px-2 py-1 text-xs text-zinc-400" i18n>Ajoutez ou glissez des questions ici.</p>
                  }
                </div>
                @if (erreur("elements." + i + ".questions"); as e) {
                  <p class="champ-erreur" [attr.data-erreur]="'elements.' + i + '.questions'">{{ e }}</p>
                }
                <div class="mt-3 flex flex-wrap items-center gap-3">
                  <select class="input w-72" [attr.data-ajouter-question]="i" (change)="ajouterQuestion(i, $any($event.target)); ">
                    <option value="" i18n>+ Ajouter une question…</option>
                    @for (q of questionsLibres(); track q.id) {
                      <option [value]="q.id">{{ q.libelle }} ({{ q.code }})</option>
                    }
                  </select>
                  <button type="button" class="text-sm font-medium text-brand-700 hover:underline" [attr.data-nouvelle-question]="i" (click)="nouvelleQuestion(i)" i18n>Nouvelle question…</button>
                </div>
              } @else {
                <div class="grid gap-4 sm:grid-cols-6">
                  <label class="block text-sm sm:col-span-2">
                    <span class="font-medium text-zinc-700" i18n>Libellé de l'étape</span>
                    <input [id]="'sp-libelle-' + i" class="input mt-1" [ngModel]="el.libelle" (ngModelChange)="majElement(i, { libelle: $event })" />
                    @if (erreur("elements." + i + ".libelle"); as e) {
                      <span class="champ-erreur">{{ e }}</span>
                    }
                  </label>
                  <label class="block text-sm sm:col-span-1">
                    <span class="font-medium text-zinc-700" i18n="Code d'un emplacement de sous-produits">Code</span>
                    <input [id]="'sp-code-' + i" class="input mt-1 font-mono" [ngModel]="el.code" (ngModelChange)="majElement(i, { code: $event })" placeholder="vantaux" i18n-placeholder="Exemple de code d'un emplacement de sous-produits, en minuscules sans espace ni accent (vantaux d'une fenêtre)" />
                    @if (erreur("elements." + i + ".code"); as e) {
                      <span class="champ-erreur" [attr.data-erreur]="'elements.' + i + '.code'">{{ e }}</span>
                    }
                  </label>
                  <label class="block text-sm sm:col-span-2">
                    <span class="font-medium text-zinc-700" i18n>Modèle de chaque sous-produit</span>
                    <select [id]="'sp-modele-' + i" class="input mt-1" [ngModel]="el.modeleEnfantId" (ngModelChange)="majElement(i, { modeleEnfantId: $event })">
                      <option [ngValue]="null">-</option>
                      @for (x of autresModeles(); track x.id) {
                        <option [ngValue]="x.id">{{ x.nom }}</option>
                      }
                    </select>
                    @if (erreur("elements." + i + ".modeleEnfantId"); as e) {
                      <span class="champ-erreur" [attr.data-erreur]="'elements.' + i + '.modeleEnfantId'">{{ e }}</span>
                    }
                  </label>
                  <label class="block text-sm sm:col-span-1">
                    <span class="font-medium text-zinc-700" i18n>Article (facultatif)</span>
                    <input [id]="'sp-article-' + i" class="input mt-1 font-mono" list="codes-articles" [ngModel]="codeArticle(el.articleId)" (ngModelChange)="majArticle(i, $event)" />
                    @if (erreur("elements." + i + ".articleId"); as e) {
                      <span class="mt-1 block text-xs text-red-700">{{ e }}</span>
                    }
                  </label>
                  <label class="block text-sm sm:col-span-1">
                    <span class="font-medium text-zinc-700" i18n="Nombre minimum de sous-produits">Minimum</span>
                    <input [id]="'sp-min-' + i" class="input mt-1 text-right" type="number" min="0" [ngModel]="el.nombreMin" (ngModelChange)="majElement(i, { nombreMin: +$event || 0 })" />
                  </label>
                  <label class="block text-sm sm:col-span-1">
                    <span class="font-medium text-zinc-700" i18n="Nombre maximum de sous-produits">Maximum</span>
                    <input [id]="'sp-max-' + i" class="input mt-1 text-right" type="number" min="0" [ngModel]="el.nombreMax" (ngModelChange)="majElement(i, { nombreMax: $event === '' || $event === null ? null : +$event })" />
                    @if (erreur("elements." + i + ".nombreMax"); as e) {
                      <span class="champ-erreur">{{ e }}</span>
                    }
                  </label>
                  <label class="block text-sm sm:col-span-4">
                    <span class="font-medium text-zinc-700" i18n="Nombre de sous-produits, calculé par une formule">Nombre (formule)</span>
                    <app-champ-expression [ngModel]="el.expressionNombre ?? ''" (ngModelChange)="majElement(i, { expressionNombre: $event || null })" usage="nombre" [lignes]="1" [cle]="'sp-nombre-' + i" libelleAccessible="Nombre de sous-produits" i18n-libelleAccessible />
                    @if (erreur("elements." + i + ".expressionNombre"); as e) {
                      <span class="champ-erreur">{{ e }}</span>
                    }
                  </label>
                </div>
              }
            </div>
          }
        </div>
        <datalist id="codes-articles">
          @for (a of catalogue.articles(); track a.id) {
            <option [value]="a.code">{{ a.designation }}</option>
          }
        </datalist>
        <div class="mt-4 flex gap-3">
          <button type="button" class="btn btn-secondary" data-modele="ajouter-etape" (click)="ajouterEtape()">
            <app-icon name="plus" class="size-4" /> <ng-container i18n>Ajouter une étape</ng-container>
          </button>
          <button type="button" class="btn btn-secondary" data-modele="ajouter-sous-produits" (click)="ajouterSousProduits()">
            <app-icon name="plus" class="size-4" /> <ng-container i18n>Ajouter des sous-produits</ng-container>
          </button>
        </div>
      }

      @case ("regles") {
        <div cdkDropList (cdkDropListDropped)="deposerRegle($event)" class="space-y-4" data-modele="regles">
          <p class="text-sm text-zinc-500" i18n>
            La première règle qui s'applique l'emporte ; les ajustements de prix s'ajoutent tous, dans cet ordre. Glissez pour changer l'ordre.
          </p>
          @for (r of m.regles; track $index; let i = $index) {
            @let champs = champsDe(r.action);
            <div class="card grid gap-4 p-5 sm:grid-cols-6" cdkDrag [attr.data-regle]="i">
              <div class="flex items-center gap-3 sm:col-span-6">
                <button type="button" class="cursor-grab text-zinc-400" cdkDragHandle [attr.aria-label]="textes.deplacerRegle(i + 1)">
                  <app-icon name="grip-vertical" class="size-4" />
                </button>
                <input [id]="'regle-nom-' + i" class="input flex-1" placeholder="Nom de la règle" i18n-placeholder [ngModel]="r.nom" (ngModelChange)="majRegle(i, { nom: $event })" />
                <label class="inline-flex items-center gap-2 text-sm text-zinc-700">
                  <input type="checkbox" class="size-4 accent-brand-600" [ngModel]="r.actif" (ngModelChange)="majRegle(i, { actif: $event })" /> <ng-container i18n="accord avec « règle »|">Active</ng-container>
                </label>
                <button type="button" class="btn-icon" [attr.aria-label]="textes.retirerRegle(i + 1)" (click)="retirerRegle(i)">
                  <app-icon name="trash" class="size-4" />
                </button>
              </div>
              @if (erreur("regles." + i + ".nom"); as e) {
                <p class="champ-erreur sm:col-span-6" [attr.data-erreur]="'regles.' + i + '.nom'">{{ e }}</p>
              }
              <label class="block text-sm sm:col-span-2">
                <span class="font-medium text-zinc-700" i18n="Action d'une règle du configurateur">Action</span>
                <select [id]="'regle-action-' + i" class="input mt-1" [ngModel]="r.action" (ngModelChange)="majRegle(i, { action: $event, cible: null, expression: null, message: null })">
                  @for (a of actions; track a[0]) {
                    <option [value]="a[0]">{{ a[1] }}</option>
                  }
                </select>
              </label>
              <label class="block text-sm sm:col-span-4">
                <span class="font-medium text-zinc-700" i18n="Condition d'une règle du configurateur">Condition (vide : toujours)</span>
                <app-champ-expression [ngModel]="r.condition ?? ''" (ngModelChange)="majRegle(i, { condition: $event || null })" usage="condition" [lignes]="1" [montants]="!!champs.montants" [cle]="'regle-condition-' + i" libelleAccessible="Condition de la règle" i18n-libelleAccessible />
                @if (erreur("regles." + i + ".condition"); as e) {
                  <span class="champ-erreur" [attr.data-erreur]="'regles.' + i + '.condition'">{{ e }}</span>
                }
              </label>
              @if (champs.cible === "question") {
                <label class="block text-sm sm:col-span-2">
                  <span class="font-medium text-zinc-700" i18n="Question visée par une règle du configurateur">Question</span>
                  <select [id]="'regle-cible-' + i" class="input mt-1" [ngModel]="r.cible" (ngModelChange)="majRegle(i, { cible: $event })">
                    <option [ngValue]="null">-</option>
                    @for (q of questionsPlacees(); track q.id) {
                      <option [ngValue]="q.code">{{ q.libelle }} ({{ q.code }})</option>
                    }
                  </select>
                  @if (erreur("regles." + i + ".cible"); as e) {
                    <span class="champ-erreur" [attr.data-erreur]="'regles.' + i + '.cible'">{{ e }}</span>
                  }
                </label>
              } @else if (champs.cible === "article") {
                <label class="block text-sm sm:col-span-2">
                  <span class="font-medium text-zinc-700" i18n="Article visé par une règle du configurateur">Article (code)</span>
                  <input [id]="'regle-cible-' + i" class="input mt-1 font-mono" list="codes-articles-regles" [ngModel]="r.cible ?? ''" (ngModelChange)="majRegle(i, { cible: $event || null })" />
                  @if (erreur("regles." + i + ".cible"); as e) {
                    <span class="champ-erreur" [attr.data-erreur]="'regles.' + i + '.cible'">{{ e }}</span>
                  }
                </label>
              }
              @if (champs.valeur; as usage) {
                <label class="block text-sm sm:col-span-4">
                  <span class="font-medium text-zinc-700">{{ champs.libelleValeur }}</span>
                  <app-champ-expression [ngModel]="r.expression ?? ''" (ngModelChange)="majRegle(i, { expression: $event || null })" [usage]="usage" [lignes]="1" [montants]="!!champs.montants" [cle]="'regle-valeur-' + i" libelleAccessible="Valeur de la règle" i18n-libelleAccessible />
                  @if (champs.montants) {
                    <span class="mt-1 block text-xs text-zinc-500" data-aide-montants>{{ textes.aideMontants }}</span>
                  }
                  @if (erreur("regles." + i + ".expression"); as e) {
                    <span class="champ-erreur" [attr.data-erreur]="'regles.' + i + '.expression'">{{ e }}</span>
                  }
                </label>
              }
              @if (champs.message) {
                <label class="block text-sm sm:col-span-6">
                  <span class="font-medium text-zinc-700">{{ textes.libelleMessage(champs.libelleMessage) }}</span>
                  <input [id]="'regle-message-' + i" class="input mt-1" [ngModel]="r.message ?? ''" (ngModelChange)="majRegle(i, { message: $event || null })" />
                  @if (erreur("regles." + i + ".message"); as e) {
                    <span class="champ-erreur" [attr.data-erreur]="'regles.' + i + '.message'">{{ e }}</span>
                  }
                </label>
              }
            </div>
          }
          <datalist id="codes-articles-regles">
            @for (a of catalogue.articles(); track a.id) {
              <option [value]="a.code">{{ a.designation }}</option>
            }
          </datalist>
          <button type="button" class="btn btn-secondary" data-modele="ajouter-regle" (click)="ajouterRegle()">
            <app-icon name="plus" class="size-4" /> <ng-container i18n>Ajouter une règle</ng-container>
          </button>
        </div>
      }

      @case ("texte") {
        <div class="grid gap-6 lg:grid-cols-2">
          <div class="card space-y-4 p-6">
            <label class="block text-sm">
              <span class="font-medium text-zinc-700" i18n>Texte de la ligne de devis</span>
              <input id="modele-texte" class="input mt-1" [ngModel]="m.texteDevis ?? ''" (ngModelChange)="maj({ texteDevis: $event || null })" [placeholder]="textes.exempleTexte" />
              @if (erreur("texteDevis"); as e) {
                <span class="champ-erreur" data-erreur="texteDevis">{{ e }}</span>
              }
            </label>
            <p class="text-xs text-zinc-500">
              <ng-container i18n="Aide du texte de la ligne de devis ; suit l'aperçu du texte, formules à part">Vide : la désignation de l'article. Les parties entre accolades sont des formules :</ng-container>
              @for (p of parties(); track $index) {
                @if (p.formule) {
                  <code class="rounded bg-zinc-100 px-1 font-mono text-zinc-800">{{ p.texte }}</code>
                } @else {
                  <span>{{ p.texte }}</span>
                }
              }
            </p>
            <label class="block text-sm">
              <span class="font-medium text-zinc-700" i18n>Visuel du produit</span>
              <select id="modele-dessin" class="input mt-1" [ngModel]="m.dessin" (ngModelChange)="maj({ dessin: $event })">
                <option value="aucun" i18n>Photo de l'article (sa photo principale, s'il en a une)</option>
                <option value="menuiserie" i18n>Menuiserie : dessin à la mesure (fenêtre, porte, volet…)</option>
              </select>
            </label>
            <label class="block text-sm">
              <span class="font-medium text-zinc-700" i18n>Code de configuration</span>
              <input
                id="modele-gabarit"
                class="input mt-1 font-mono"
                autocomplete="off"
                maxlength="200"
                [ngModel]="m.gabaritCode ?? ''"
                (ngModelChange)="maj({ gabaritCode: $event || null })"
                [placeholder]="textes.exempleGabarit"
              />
              @if (erreur("gabaritCode"); as e) {
                <span class="champ-erreur" data-erreur="gabaritCode">{{ e }}</span>
              }
            </label>
            <p class="text-xs text-zinc-500" data-modele="aide-gabarit">{{ aideGabarit }}</p>
            <label class="flex items-center gap-2 text-sm text-zinc-700">
              <input id="modele-imprimer-code" type="checkbox" class="size-4 accent-brand-600" [ngModel]="m.imprimerCode ?? false" (ngModelChange)="maj({ imprimerCode: $event })" />
              <ng-container i18n>Imprimer le code sous la ligne des devis et des commandes</ng-container>
            </label>
            @if (erreur("imprimerCode"); as e) {
              <span class="champ-erreur" data-erreur="imprimerCode">{{ e }}</span>
            }
          </div>
          @if (m.dessin === "menuiserie") {
            <div class="card p-6" data-modele="controle-dessin">
              <h3 class="mb-3 text-sm font-medium text-zinc-900" i18n>Ce que le dessin trouve (après enregistrement)</h3>
              <ul class="space-y-2 text-sm">
                @for (p of controleDessin(); track p.libelle) {
                  <li class="flex items-start gap-2" [attr.data-point-dessin]="p.ok">
                    <span [class]="p.ok ? 'text-emerald-600' : 'text-amber-600'">{{ p.ok ? "✓" : "!" }}</span>
                    {{ p.libelle }}
                  </li>
                }
              </ul>
              <p class="mt-3 text-xs text-zinc-500" i18n="Bibliothèque › Configurateur › Questions est un chemin de menu">Les réponses règlent le dessin dans leur bloc « Dessin » (Bibliothèque › Configurateur › Questions).</p>
            </div>
          }
        </div>
      }

      @case ("essayer") {
        @if (!m.id || modifie()) {
          <p class="card p-6 text-sm text-zinc-600" data-modele="essai-indisponible" i18n>Enregistrez le modèle pour l'essayer.</p>
        } @else if (!articles().length) {
          <p class="card p-6 text-sm text-zinc-600" data-modele="essai-sans-article" i18n>
            Aucun article n'utilise ce modèle : choisissez-le dans « Modèle de configuration » de la fiche d'un article.
          </p>
        } @else {
          @if (reglagesEnCours()) {
            <p class="mb-4 text-sm text-amber-800" data-modele="essai-reglages" i18n>L'essai suit les réglages et la grille enregistrés : enregistrez d'abord vos changements.</p>
          }
          <div class="mb-4 flex flex-wrap items-center gap-3 text-sm" data-modele="essai-brouillon">
            <span class="rounded-full bg-amber-50 px-2.5 py-0.5 text-xs font-medium text-amber-800 ring-1 ring-amber-200" i18n="Essai du brouillon d'un modèle, pas de la version publiée">Brouillon</span>
            <span class="text-zinc-600" i18n>L'essai suit ce que vous avez enregistré ; les devis suivent la version publiée.</span>
            <span class="ml-auto inline-flex items-center gap-2">
              <input id="cas-nom" class="input w-56" placeholder="Nom du cas de test" i18n-placeholder [ngModel]="nomCas()" (ngModelChange)="nomCas.set($event)" />
              <button
                type="button"
                class="btn btn-secondary"
                data-action="enregistrer-cas-test"
                [disabled]="!dernierEssai()?.complet || !nomCas().trim() || envoiCas() || essaiEnAttente()"
                [attr.title]="dernierEssai()?.complet ? null : textes.essaiIncomplet"
                (click)="enregistrerCas()"
              >
                <app-icon name="check" class="size-4" />
                <ng-container i18n>Enregistrer comme cas de test</ng-container>
              </button>
            </span>
          </div>
          @if (articleEssai(); as a) {
            <app-configurateur [articleId]="a" [brouillon]="true" [saisieInitiale]="saisieEssai()" (etatChange)="dernierEssai.set($event)" (attenteChange)="essaiEnAttente.set($event)" />
          }
        }
      }

      @case ("tests") {
        @if (modifie() || reglagesEnCours()) {
          <p class="card p-6 text-sm text-zinc-600" data-modele="publication-modifications" i18n>
            Enregistrez d'abord vos changements : les cas de test et la publication suivent ce qui est enregistré.
          </p>
        } @else if (m.id) {
          <app-tests-modele [modeleId]="m.id" [version]="versionTests()" (ouvrir)="ouvrirCas($event)" (change)="chargerPublication()" />
        }
      }

      @case ("versions") {
        @if (modifie() || reglagesEnCours()) {
          <p class="card p-6 text-sm text-zinc-600" data-modele="publication-modifications" i18n>
            Enregistrez d'abord vos changements : les cas de test et la publication suivent ce qui est enregistré.
          </p>
        } @else if (m.id) {
          <app-versions-modele [modeleId]="m.id" [version]="versionPublication()" (change)="chargerPublication()" />
        }
      }
    }
  `,
})
export class ModeleConfigurateurComponent implements AvecModificationsNonEnregistrees {
  private readonly service = inject(ConfigurateurAdminService);
  protected readonly catalogue = inject(CatalogueService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);

  protected readonly actions = ACTIONS;
  protected readonly libellesType = LIBELLES_TYPE_QUESTION;
  protected readonly modele = signal<SaisieModele>(modeleVide());
  private readonly enregistre = signal<string>(JSON.stringify(modeleVide()));
  protected readonly modifie = computed(() => JSON.stringify(this.modele()) !== this.enregistre());
  protected readonly erreurs = signal<Record<string, string>>({});
  protected readonly envoi = signal(false);
  protected readonly onglet = signal("etapes");
  protected readonly dictionnaire = signal<QuestionResume[]>([]);
  protected readonly modeles = signal<ModeleResume[]>([]);
  protected readonly articles = signal<ArticleLie[]>([]);
  protected readonly parents = signal<{ id: number; nom: string }[]>([]);
  protected readonly controleDessin = signal<{ libelle: string; ok: boolean }[]>([]);
  /** Article choisi pour les onglets Articles, Prix et Essayer. */
  protected readonly articleEssai = signal<number | null>(null);
  /** Onglets Articles et Prix ouverts au moins une fois (gardés, pour ne rien perdre en changeant d'onglet). */
  protected readonly visites = signal<ReadonlySet<string>>(new Set());
  private readonly reglagesVue = viewChild(ReglagesArticleComponent);
  private readonly grilleVue = viewChild(GrilleArticleComponent);
  protected readonly reglagesEnCours = computed(() => !!this.reglagesVue()?.modifie() || !!this.grilleVue()?.modifie());
  protected readonly parArticle = computed(() => ["articles", "prix", "essayer"].includes(this.onglet()));

  protected readonly onglets = computed<Onglet[]>(() => [
    { id: "etapes", libelle: $localize`:Onglet de l'éditeur de modèle:Étapes`, nombre: this.modele().elements.length },
    { id: "regles", libelle: $localize`:Onglet de l'éditeur de modèle:Règles`, nombre: this.modele().regles.length },
    { id: "texte", libelle: $localize`:Onglet de l'éditeur de modèle:Texte et dessin` },
    ...(this.modele().id && this.articles().length
      ? [
          { id: "articles", libelle: $localize`:Onglet de l'éditeur de modèle, réglages par article:Articles`, nombre: this.articles().length },
          { id: "prix", libelle: $localize`:Onglet de l'éditeur de modèle, tableau de prix:Prix` },
        ]
      : []),
    { id: "essayer", libelle: $localize`:Onglet de l'éditeur de modèle:Essayer` },
    ...(this.modele().id && this.articles().length
      ? [
          { id: "tests", libelle: $localize`:Onglet de l'éditeur de modèle, cas de test:Tests` },
          { id: "versions", libelle: $localize`:Onglet des versions publiées d'un modèle:Versions` },
        ]
      : []),
  ]);
  /** État de la publication (étape U2) et son bandeau. */
  protected readonly publication = signal<EtatPublication | null>(null);
  protected readonly bandeau = computed(() => {
    const p = this.publication();
    return p ? resumePublication(p) : null;
  });
  protected readonly versionTests = signal(0);
  /** Incrémentée à chaque enregistrement du modèle : les onglets Articles et Prix se relisent. */
  protected readonly versionModele = signal(0);
  protected readonly versionPublication = signal(0);
  /** Dernière évaluation de l'essai (le brouillon) : un cas de test se fait d'une configuration complète. */
  protected readonly dernierEssai = signal<EtatConfiguration | null>(null);
  /** Saisie d'un cas de test rouvert dans « Essayer ». */
  protected readonly saisieEssai = signal<SaisieConfiguration | null>(null);
  protected readonly nomCas = signal("");
  protected readonly envoiCas = signal(false);
  /** L'essai attend une évaluation : le cas de test attend aussi (audit : il gardait la
   *  configuration d'avant la dernière frappe). */
  protected readonly essaiEnAttente = signal(false);
  protected readonly placees = computed(() => new Set(this.modele().elements.flatMap((e) => (e.genre === "etape" ? e.questions : []))));
  protected readonly questionsLibres = computed(() => this.dictionnaire().filter((q) => !this.placees().has(q.id)));
  protected readonly questionsPlacees = computed(() => this.dictionnaire().filter((q) => this.placees().has(q.id)));
  protected readonly autresModeles = computed(() => this.modeles().filter((x) => x.id !== this.modele().id));
  protected readonly listesQuestions = computed(() => this.modele().elements.map((e, i) => (e.genre === "etape" ? `questions-${i}` : "")).filter((x) => x));
  protected readonly parties = computed(() => partiesModele(this.modele().texteDevis ?? ""));
  /** Aide du gabarit du code (étape U5) : les accolades ne s'écrivent pas dans un modèle Angular. */
  // Les parties entre accolades sont du code (gabarit), passées en placeholders.
  protected readonly aideGabarit = $localize`:Aide du gabarit du code de configuration ; O et N sont les lettres produites pour oui et non, « Code » est une colonne des devis, « Questions » un écran:Vide : pas de code. Entre accolades : ${"{question}"}:question: (le code externe de la réponse, un nombre, O ou N), ${"{largeur:4}"}:largeur: (sur 4 chiffres), ${"{pose:P/-}"}:pose: (oui / non), ${"{vantaux[2].ouverture}"}:sousProduit: (un sous-produit), ${"{article}"}:article:. Le code s'affiche dans l'assistant, se tape dans la cellule Code d'un devis ou se colle en liste, et part sur les commandes fournisseur. Les codes externes se règlent sur les réponses (Questions).`;
  protected readonly textes = {
    deplacerElement: (n: number) => $localize`:Poignée qui déplace une étape ou un emplacement de sous-produits:Déplacer l'élément ${n}:numero:`,
    retirerElement: (n: number) => $localize`:Bouton qui retire une étape ou un emplacement de sous-produits:Retirer l'élément ${n}:numero:`,
    retirerQuestion: (question: string) => $localize`:Bouton qui retire une question d'une étape:Retirer ${question}:question:`,
    deplacerRegle: (n: number) => $localize`:Poignée qui déplace une règle:Déplacer la règle ${n}:numero:`,
    retirerRegle: (n: number) => $localize`:Bouton qui retire une règle:Retirer la règle ${n}:numero:`,
    /** Libellé du champ message d'une règle ; les accolades entourent des formules. */
    libelleMessage: (libelle: string | undefined) =>
      libelle
        ? $localize`:Champ message d'une règle ; les accolades sont à garder:${libelle}:libelle: (des {formules} sont permises)`
        : $localize`:Champ message d'une règle ; les accolades sont à garder:Message (des {formules} sont permises)`,
    aideMontants: $localize`:Aide des références de montant d'une règle « ajuster le prix »:${"montant.base, montant.total"}:montants: (avant cette règle), ${"montant.<question> ; est_standard(largeur), standard_dessous(largeur)"}:references:…`,
    exempleTexte: $localize`:Exemple du texte de la ligne de devis ; les parties entre accolades sont des formules:Ex. Fenêtre ${"{label(essence)}"}:essence:, ${"{largeur} × {hauteur}"}:dimensions: mm ; PC ${"{label(processeur)}"}:processeur:`,
    exempleGabarit: $localize`:Exemple du gabarit du code de configuration:Ex. ${"{essence}{largeur:4}{hauteur:4}-{vantaux[1].ouverture}"}:gabarit:`,
    essaiIncomplet: $localize`:Infobulle du bouton « Enregistrer comme cas de test », grisé:Complétez la configuration pour en faire un cas de test.`,
  };
  protected readonly nomsParents = computed(() => this.parents().map((p) => p.nom).join(", "));

  constructor() {
    if (this.catalogue.disponible && this.catalogue.articles().length === 0) void this.catalogue.charger();
    effect(() => {
      const o = this.onglet();
      if ((o === "articles" || o === "prix") && !this.visites().has(o)) this.visites.update((v) => new Set([...v, o]));
    });
    // Les réglages et la grille s'enregistrent dans leurs onglets : l'état de la publication est
    // relu à chaque changement d'onglet.
    effect(() => {
      this.onglet();
      untracked(() => void this.chargerPublication());
    });
    void this.demarrer();
  }

  /** Autre article : les réglages et la grille non enregistrés sont abandonnés, après confirmation. */
  protected async changerArticle(choix: HTMLSelectElement): Promise<void> {
    const id = Number(choix.value);
    if (id === this.articleEssai()) return;
    if (this.reglagesEnCours()) {
      const ok = await this.confirmation.confirmer({
        titre: $localize`:Article choisi dans l'éditeur de modèle:Changer d'article ?`,
        message: $localize`Les réglages ou la grille de prix de l'article en cours ne sont pas enregistrés : ils seront perdus.`,
        libelleConfirmer: $localize`:Article choisi dans l'éditeur de modèle:Changer d'article`,
      });
      if (!ok) {
        choix.value = String(this.articleEssai());
        return;
      }
    }
    this.articleEssai.set(id);
  }

  private async demarrer(): Promise<void> {
    if (!this.service.disponible) return;
    const [questions, modeles] = await Promise.all([this.service.listerQuestions(), this.service.listerModeles()]);
    this.dictionnaire.set(questions);
    this.modeles.set(modeles);
    const id = this.route.snapshot.paramMap.get("id");
    if (id) await this.charger(Number(id));
    // Retour de « Nouvelle question » : la question rejoint l'étape d'où elle a été demandée.
    const ajouter = Number(this.route.snapshot.queryParamMap.get("ajouter"));
    const etape = Number(this.route.snapshot.queryParamMap.get("etape"));
    if (ajouter && !Number.isNaN(etape)) this.placer(etape, ajouter);
  }

  private async charger(id: number): Promise<void> {
    try {
      const d = await this.service.lireModele(id);
      const { questions: _q, articles, parents, controleDessin, ...saisie } = d;
      void _q;
      this.modele.set(saisie);
      this.enregistre.set(JSON.stringify(saisie));
      this.articles.set(articles);
      this.parents.set(parents);
      this.controleDessin.set(controleDessin);
      if (articles.length && !this.articleEssai()) this.articleEssai.set(articles[0].id);
      await this.chargerPublication();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  /** Relit l'état de la publication (bandeau, onglet « Versions »). */
  protected async chargerPublication(): Promise<void> {
    const id = this.modele().id;
    if (!id || !this.articles().length || !this.service.disponible) {
      this.publication.set(null);
      return;
    }
    try {
      this.publication.set(await this.service.etatPublication(id));
    } catch (e) {
      // Sans état, le bandeau disait « jamais publié » : l'erreur est dite (audit).
      this.publication.set(null);
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  /** La configuration essayée (complète) devient un cas de test, à son prix actuel. */
  protected async enregistrerCas(): Promise<void> {
    const id = this.modele().id;
    const e = this.dernierEssai();
    if (!id || !e?.complet) return;
    this.envoiCas.set(true);
    try {
      const c = await this.service.enregistrerCasTest(id, { articleId: e.article.id, nom: this.nomCas().trim(), saisie: e.configuration.saisie });
      this.notifications.succes($localize`Cas de test « ${c.nom}:cas: » enregistré.`);
      this.nomCas.set("");
      this.versionTests.update((n) => n + 1);
    } catch (x) {
      this.notifications.erreur(versErreurApp(x).message);
    } finally {
      this.envoiCas.set(false);
    }
  }

  /** Rouvre un cas de test dans « Essayer ». */
  protected ouvrirCas(c: CasTest): void {
    // Un cas dont l'article n'utilise plus ce modèle ne s'ouvre pas ici (audit : l'éditeur
    // montrait alors les réglages d'un autre modèle).
    if (!this.articles().some((a) => a.id === c.articleId)) {
      this.notifications.info($localize`:Cas de test:« ${c.nom}:cas: » : son article n'utilise plus ce modèle. Supprimez ce cas, ou rouvrez-le depuis le modèle de l'article.`);
      return;
    }
    this.articleEssai.set(c.articleId);
    this.saisieEssai.set(c.saisie);
    this.onglet.set("essayer");
  }

  protected erreur(chemin: string): string | null {
    return this.erreurs()[chemin] ?? null;
  }

  protected question(id: number): QuestionResume | undefined {
    return this.dictionnaire().find((q) => q.id === id);
  }

  protected champsDe(action: ActionRegle) {
    return champsDeLAction(action);
  }

  protected maj(partiel: Partial<SaisieModele>): void {
    this.modele.update((m) => ({ ...m, ...partiel }));
  }

  protected majElement(i: number, partiel: Partial<SaisieEtape> | Partial<SaisieSousProduit>): void {
    this.modele.update((m) => ({ ...m, elements: m.elements.map((e, k) => (k === i ? ({ ...e, ...partiel } as ElementModele) : e)) }));
  }

  protected majRegle(i: number, partiel: Partial<SaisieRegle>): void {
    this.modele.update((m) => ({ ...m, regles: m.regles.map((r, k) => (k === i ? { ...r, ...partiel } : r)) }));
  }

  protected ajouterEtape(): void {
    this.maj({ elements: [...this.modele().elements, { genre: "etape", id: null, code: null, libelle: "", description: null, facultative: false, questions: [] }] });
  }

  protected ajouterSousProduits(): void {
    const sp: SaisieSousProduit = {
      genre: "sousProduit",
      id: null,
      code: "",
      libelle: "",
      modeleEnfantId: null,
      articleId: null,
      nombreMin: 1,
      nombreMax: 1,
      expressionNombre: null,
    };
    this.maj({ elements: [...this.modele().elements, sp] });
  }

  protected retirerElement(i: number): void {
    // Les articles tapés inconnus suivent leur emplacement (audit : retirer un autre élément
    // les oubliait, et l'article se perdait à l'enregistrement).
    const avant = [...this.articlesInconnus];
    this.articlesInconnus.clear();
    for (const [k, t] of avant) if (k !== i) this.articlesInconnus.set(k > i ? k - 1 : k, t);
    // Les messages d'erreur visent des rangs : ils changeraient d'élément (audit).
    this.oublierErreurs();
    this.maj({ elements: this.modele().elements.filter((_, k) => k !== i) });
  }

  protected deposerElement(e: CdkDragDrop<unknown>): void {
    // Les messages d'erreur visent des rangs : ils changeraient d'élément (audit).
    if (e.previousContainer !== e.container) return;
    const rangs = deplacer(
      this.modele().elements.map((_, k) => k),
      e.previousIndex,
      e.currentIndex,
    );
    const avant = [...this.articlesInconnus];
    this.articlesInconnus.clear();
    for (const [k, t] of avant) this.articlesInconnus.set(rangs.indexOf(k), t);
    this.oublierErreurs();
    this.maj({ elements: deplacer(this.modele().elements, e.previousIndex, e.currentIndex) });
  }

  protected deposerQuestion(e: CdkDragDrop<number>): void {
    this.maj({ elements: deplacerQuestion(this.modele().elements, e.previousContainer.data, e.previousIndex, e.container.data, e.currentIndex) });
  }

  private placer(etape: number, question: number): void {
    const el = this.modele().elements[etape];
    if (el?.genre !== "etape" || this.placees().has(question)) return;
    this.majElement(etape, { questions: [...el.questions, question] });
  }

  protected ajouterQuestion(etape: number, select: HTMLSelectElement): void {
    const id = Number(select.value);
    select.value = "";
    if (id) this.placer(etape, id);
  }

  protected retirerQuestion(etape: number, rang: number): void {
    const el = this.modele().elements[etape];
    if (el?.genre === "etape") this.majElement(etape, { questions: el.questions.filter((_, k) => k !== rang) });
  }

  protected async nouvelleQuestion(etape: number): Promise<void> {
    const id = this.modele().id;
    if (!id || this.modifie()) {
      this.notifications.info($localize`Enregistrez d'abord le modèle : la nouvelle question rejoindra ensuite cette étape.`);
      return;
    }
    await this.router.navigate(["/structure/questions/nouvelle"], { queryParams: { retour: `/configurateur/modeles/${id}`, etape } });
  }

  protected ajouterRegle(): void {
    const r: SaisieRegle = { id: null, nom: "", action: "avertir", condition: null, cible: null, expression: null, message: null, actif: true };
    this.maj({ regles: [...this.modele().regles, r] });
  }

  protected retirerRegle(i: number): void {
    // Les messages d'erreur visent des rangs : ils changeraient d'élément (audit).
    this.oublierErreurs();
    this.maj({ regles: this.modele().regles.filter((_, k) => k !== i) });
  }

  protected deposerRegle(e: CdkDragDrop<unknown>): void {
    // Les messages d'erreur visent des rangs : ils changeraient d'élément (audit).
    this.oublierErreurs();
    this.maj({ regles: deplacer(this.modele().regles, e.previousIndex, e.currentIndex) });
  }

  protected codeArticle(id: number | null): string {
    return id === null ? "" : (this.catalogue.articles().find((a) => a.id === id)?.code ?? "");
  }

  protected idArticle(code: string): number | null {
    const t = code.trim().toLowerCase();
    return this.catalogue.articles().find((a) => a.code.toLowerCase() === t || a.designation.toLowerCase() === t)?.id ?? null;
  }

  /** Textes tapés dans « Article » d'un emplacement qui ne sont pas un article (rang → texte) :
   *  l'enregistrement attend qu'ils soient corrigés (audit : l'article se perdait en silence). */
  private readonly articlesInconnus = new Map<number, string>();

  /** Oublie les erreurs, sauf celles des articles tapés inconnus : ils bloquent toujours
   *  l'enregistrement (audit). */
  private oublierErreurs(): void {
    this.erreurs.set(Object.fromEntries([...this.articlesInconnus].map(([i, t]) => [`elements.${i}.articleId`, articleInconnu(t)])));
  }

  protected majArticle(i: number, texte: string): void {
    const id = idOuNul(this.idArticle(texte), texte);
    const cle = `elements.${i}.articleId`;
    if (id === undefined) {
      this.articlesInconnus.set(i, texte);
      this.erreurs.update((e) => ({ ...e, [cle]: articleInconnu(texte) }));
      return;
    }
    this.articlesInconnus.delete(i);
    this.erreurs.update((e) => {
      const { [cle]: _retiree, ...reste } = e;
      void _retiree;
      return reste;
    });
    this.majElement(i, { articleId: id });
  }

  /** Onglet où se trouve un champ en erreur. */
  private ongletDe(chemin: string): string {
    if (chemin.startsWith("regles")) return "regles";
    if (chemin.startsWith("elements")) return "etapes";
    if (["texteDevis", "dessin", "gabaritCode", "imprimerCode"].includes(chemin)) return "texte";
    return this.onglet();
  }

  protected async enregistrer(): Promise<void> {
    // Des réglages ou un tableau non enregistrés viseraient peut-être des questions que ce
    // modèle retire : ils s'enregistrent d'abord (audit : ils restaient bloqués ensuite).
    if (this.reglagesEnCours()) {
      this.notifications.info($localize`:Articles et Prix sont des onglets de l'éditeur de modèle:Enregistrez d'abord les réglages de l'article ou son tableau de prix (onglets Articles et Prix), puis le modèle.`);
      return;
    }
    if (this.articlesInconnus.size) {
      this.erreurs.set(Object.fromEntries([...this.articlesInconnus].map(([i, t]) => [`elements.${i}.articleId`, articleInconnu(t)])));
      this.onglet.set("etapes");
      return;
    }
    this.erreurs.set({});
    this.envoi.set(true);
    try {
      const nouveau = !this.modele().id;
      const d = await this.service.enregistrerModele(this.modele());
      const { questions: _q, articles, parents, controleDessin, ...saisie } = d;
      void _q;
      this.modele.set(saisie);
      this.enregistre.set(JSON.stringify(saisie));
      this.versionModele.update((v) => v + 1);
      this.articles.set(articles);
      this.parents.set(parents);
      this.controleDessin.set(controleDessin);
      this.notifications.succes($localize`Modèle « ${saisie.nom}:modele: » enregistré.`);
      void this.chargerPublication();
      this.versionPublication.update((n) => n + 1);
      if (nouveau) await this.router.navigate(["/configurateur/modeles", saisie.id], { replaceUrl: true });
      this.modeles.set(await this.service.listerModeles());
    } catch (e) {
      const erreur = versErreurApp(e);
      if (erreur.champ) {
        this.erreurs.set({ [erreur.champ]: erreur.message });
        this.onglet.set(this.ongletDe(erreur.champ));
      }
      this.notifications.erreur(erreur.message);
    } finally {
      this.envoi.set(false);
    }
  }

  modificationsNonEnregistrees(): boolean {
    return this.modifie() || this.reglagesEnCours();
  }
}
