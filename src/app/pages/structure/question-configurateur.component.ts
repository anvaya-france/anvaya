import { CdkDrag, CdkDragDrop, CdkDragHandle, CdkDropList, moveItemInArray } from "@angular/cdk/drag-drop";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormArray, FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";

import { depuisUnites, versUnites } from "../../core/calcul/calcul";
import { optionsIndentees } from "../../core/catalogue/arbre.logique";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { versErreurApp } from "../../core/commande";
import { dessinVide, ecrireValeursStandard, lireValeursStandard, visuelDeReponse } from "../../core/configurateur/admin.logique";
import {
  CibleCouleur,
  DessinReponse,
  LIBELLES_TYPE_QUESTION,
  ModePrixReponse,
  ModeleUtilisateur,
  OUVERTURES,
  QuestionDetail,
  REMPLISSAGES,
  SaisieQuestion,
  SaisieReponse,
  VariableConfigurateur,
} from "../../core/configurateur/admin.model";
import { ConfigurateurAdminService } from "../../core/configurateur/admin.service";
import { montant, nombreSaisi } from "../../core/configurateur/configurateur.logique";
import { TypeQuestion } from "../../core/configurateur/configurateur.model";
import { choisirFichierAOuvrir } from "../../core/dialogues";
import { ChoixArticleComponent } from "../../shared/catalogue/choix-article";
import { VisuelReponseComponent } from "../../shared/configurateur/visuel-reponse";
import { ChampExpressionComponent } from "../../shared/expressions/champ-expression";
import { IconComponent } from "../../shared/icon.component";
import { ChampComponent } from "../../shared/ui/champ";
import { appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { AvecModificationsNonEnregistrees } from "../../shared/ui/garde-modifications";
import { BarreActionsComponent, SectionFormulaireComponent } from "../../shared/ui/mise-en-page";
import { NotificationService } from "../../shared/ui/notifications";
import { versDecimaleLocale } from "../../core/i18n/nombres";

/** Le champ de formule vidé donne `null` (audit : `.trim()` plantait l'enregistrement). */
function texte(t: string | null | undefined): string | null {
  return t?.trim() || null;
}

const COULEUR = /^\s*(#[0-9a-fA-F]{6})?\s*$/;

function creerDessin(d: DessinReponse = dessinVide()) {
  const n = (v: number | null) => (v === null ? "" : String(v));
  return new FormGroup({
    ouverture: new FormControl<string | null>(d.ouverture),
    vantaux: new FormControl(n(d.vantaux), { nonNullable: true }),
    // Couleur #RRVVBB, vide permis : refusée ici et affichée (audit : le refus du serveur ne
    // s'affichait nulle part).
    couleur: new FormControl(d.couleur ?? "", { nonNullable: true, validators: [Validators.pattern(COULEUR)] }),
    cibleCouleur: new FormControl<CibleCouleur>(d.cibleCouleur ?? "teinte", { nonNullable: true }),
    couleurExterieure: new FormControl(d.couleurExterieure ?? "", { nonNullable: true, validators: [Validators.pattern(COULEUR)] }),
    remplissage: new FormControl<string | null>(d.remplissage),
    poignee: new FormControl<string | null>(d.poignee),
    croisillonsH: new FormControl(n(d.croisillonsH), { nonNullable: true }),
    croisillonsV: new FormControl(n(d.croisillonsV), { nonNullable: true }),
    imposteOuverture: new FormControl<string | null>(d.imposteOuverture),
  });
}
type DessinForm = ReturnType<typeof creerDessin>;

function creerVariable(v: { variableId: number | null; valeur: string } = { variableId: null, valeur: "" }) {
  return new FormGroup({
    variableId: new FormControl<number | null>(v.variableId),
    valeur: new FormControl(v.valeur, { nonNullable: true }),
  });
}
type VariableForm = ReturnType<typeof creerVariable>;

function creerReponse(r?: SaisieReponse) {
  return new FormGroup({
    id: new FormControl<number | null>(r?.id ?? null),
    code: new FormControl(r?.code ?? "", { nonNullable: true }),
    libelle: new FormControl(r?.libelle ?? "", { nonNullable: true }),
    description: new FormControl(r?.description ?? "", { nonNullable: true }),
    parDefaut: new FormControl(r?.parDefaut ?? false, { nonNullable: true }),
    disponibleSi: new FormControl(r?.disponibleSi ?? "", { nonNullable: true }),
    articleId: new FormControl<number | null>(r?.articleId ?? null),
    delai: new FormControl(r?.delai ? String(r.delai) : "", { nonNullable: true }),
    mediaId: new FormControl<number | null>(r?.mediaId ?? null),
    prix: new FormGroup({
      mode: new FormControl<ModePrixReponse>(r?.prix.mode ?? "aucun", { nonNullable: true }),
      prix: new FormControl(r?.prix.prix !== null && r?.prix.prix !== undefined ? depuisUnites(r.prix.prix, 4) : "", { nonNullable: true }),
      formule: new FormControl(r?.prix.formule ?? "", { nonNullable: true }),
    }),
    dessin: creerDessin(r?.dessin),
    variables: new FormArray<VariableForm>((r?.variables ?? []).map((v) => creerVariable(v))),
    quantite: new FormControl(r?.quantite ?? "", { nonNullable: true }),
    articlesRegles: new FormControl(r?.articlesRegles ?? 0, { nonNullable: true }),
    codeExterne: new FormControl(r?.codeExterne ?? "", { nonNullable: true }),
  });
}
type ReponseForm = ReturnType<typeof creerReponse>;

const TYPES = Object.entries(LIBELLES_TYPE_QUESTION) as [TypeQuestion, string][];

/**
 * Question du configurateur (`/structure/questions/nouvelle`, `/structure/questions/:id`, étape
 * C6b) : saisie, réponses avec leur prix, leur image et ce qu'elles changent au dessin ; pour
 * tout produit (étape G1) : réponses tirées d'une famille du catalogue, « Réponses proposées
 * si » (compatibilité par les propriétés), prix de l'article et quantité.
 * `?retour=…` : après l'enregistrement, on revient à l'éditeur de modèle qui l'a demandée.
 */
@Component({
  selector: "app-question-configurateur",
  changeDetection: ChangeDetectionStrategy.OnPush,
  // Pendant l'enregistrement, la page ne se modifie pas : la réponse du serveur ne remplace
  // plus une frappe faite entre-temps (audit).
  host: { "[attr.inert]": "envoi() ? '' : null" },
  imports: [
    ReactiveFormsModule,
    RouterLink,
    CdkDropList,
    CdkDrag,
    CdkDragHandle,
    IconComponent,
    ChampComponent,
    ChampExpressionComponent,
    ChoixArticleComponent,
    VisuelReponseComponent,
    SectionFormulaireComponent,
    BarreActionsComponent,
  ],
  template: `
    <a routerLink="/structure/questions" class="mb-3 inline-flex items-center gap-1.5 text-sm font-medium text-zinc-500 hover:text-zinc-800">
      <app-icon name="arrow-left" class="size-4" /> <ng-container i18n="Lien de retour à la liste">Questions du configurateur</ng-container>
    </a>
    <h1 class="mb-6 text-2xl font-semibold text-zinc-900" data-question="titre">
      @if (!id()) {
        <ng-container i18n>Nouvelle question</ng-container>
      } @else if (form.controls.libelle.value) {
        {{ form.controls.libelle.value }}
      } @else {
        <ng-container i18n="Titre d'une question sans libellé">Question</ng-container>
      }
    </h1>

    <form [formGroup]="form" (ngSubmit)="enregistrer()" novalidate class="space-y-8" data-formulaire="question">
      <app-section-formulaire
        titre="Question"
        i18n-titre="Section du formulaire d'une question"
        description="Le code se lit dans les formules (largeur, essence…). Vide : construit à partir du libellé."
        i18n-description
      >
        <div class="card grid gap-5 p-6 sm:grid-cols-6">
          <app-champ class="sm:col-span-4" libelle="Libellé" i18n-libelle requis>
            <input id="q-libelle" class="input" formControlName="libelle" autocomplete="off" />
          </app-champ>
          <app-champ class="sm:col-span-2" libelle="Code" i18n-libelle="Code d'une question">
            <input id="q-code" class="input font-mono" formControlName="code" autocomplete="off" placeholder="Automatique" i18n-placeholder="Code construit automatiquement" />
          </app-champ>
          <app-champ class="sm:col-span-2" libelle="Type" i18n-libelle="Type de question">
            <select id="q-type" class="input" formControlName="type">
              @for (t of types; track t[0]) {
                <option [value]="t[0]">{{ t[1] }}</option>
              }
            </select>
          </app-champ>
          <app-champ class="sm:col-span-4" libelle="Aide" i18n-libelle="Texte d'aide d'une question" aide="Affichée sous la question dans l'assistant." i18n-aide>
            <input id="q-aide" class="input" formControlName="aide" />
          </app-champ>
          <app-champ class="sm:col-span-2" libelle="Exemple" i18n-libelle="Exemple de réponse affiché dans le champ">
            <input id="q-exemple" class="input" formControlName="exemple" />
          </app-champ>
        </div>
      </app-section-formulaire>

      <app-section-formulaire
        titre="Saisie"
        i18n-titre="saisie d'une réponse|Section du formulaire d'une question"
        description="Formules : références aux autres réponses (largeur, imposte…), conditions vraies ou fausses."
        i18n-description
      >
        <div class="card grid gap-5 p-6 sm:grid-cols-6">
          <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-6">
            <input id="q-obligatoire" type="checkbox" class="size-4 accent-brand-600" formControlName="obligatoire" />
            <ng-container i18n>Réponse obligatoire</ng-container>
          </label>
          <app-champ class="sm:col-span-3" libelle="Obligatoire si" i18n-libelle>
            <app-champ-expression formControlName="obligatoireSi" usage="condition" [lignes]="1" cle="q-obligatoire-si" libelleAccessible="Obligatoire si" i18n-libelleAccessible />
          </app-champ>
          <app-champ class="sm:col-span-3" libelle="Visible si" i18n-libelle aide="Vide : toujours posée." i18n-aide="accord avec « question »|">
            <app-champ-expression formControlName="visibleSi" usage="condition" [lignes]="1" cle="q-visible-si" libelleAccessible="Visible si" i18n-libelleAccessible />
          </app-champ>
          <app-champ class="sm:col-span-6" libelle="Validation"
            i18n-libelle="Condition de validation d'une réponse"
            aide="Condition qui doit être vraie (ex. largeur <= hauteur * 2)."
            i18n-aide="L'exemple est une formule, à garder"
          >
            <app-champ-expression formControlName="validation" usage="condition" [lignes]="1" cle="q-validation" libelleAccessible="Validation" i18n-libelleAccessible="Condition de validation d'une réponse" />
          </app-champ>
          @if (type() === "nombre") {
            <app-champ class="sm:col-span-2" libelle="Unité" i18n-libelle>
              <select id="q-unite" class="input" formControlName="uniteId">
                <option [ngValue]="null">-</option>
                @for (u of catalogue.unitesActives(); track u.id) {
                  <option [ngValue]="u.id">{{ u.code }} - {{ u.libelle }}</option>
                }
              </select>
            </app-champ>
            <app-champ class="sm:col-span-1" libelle="Minimum" i18n-libelle>
              <input id="q-min" class="input text-right" formControlName="valeurMin" inputmode="decimal" />
            </app-champ>
            <app-champ class="sm:col-span-1" libelle="Maximum" i18n-libelle>
              <input id="q-max" class="input text-right" formControlName="valeurMax" inputmode="decimal" />
            </app-champ>
            <app-champ class="sm:col-span-1" libelle="Pas" i18n-libelle="Pas de saisie d'un nombre">
              <input id="q-pas" class="input text-right" formControlName="pas" inputmode="decimal" />
            </app-champ>
            <app-champ
              class="sm:col-span-4"
              libelle="Valeurs standard"
              i18n-libelle
              aide="Séparées par ; (ex. 800 ; 1 200 ; 1 800). Vide : les limites du tableau de prix de chaque article. Les formules les lisent avec est_standard(…)."
              i18n-aide="accord avec « valeur »|est_standard est une fonction de formule, à garder"
              [messages]="messagesStandards"
            >
              <input id="q-valeurs-standard" class="input" formControlName="valeursStandard" />
            </app-champ>
            <label class="mt-6 inline-flex items-center gap-2 text-sm text-zinc-700 sm:col-span-2">
              <input id="q-valeurs-exactes" type="checkbox" class="size-4 accent-brand-600" formControlName="valeursExactes" />
              <ng-container i18n>Seulement les valeurs standard</ng-container>
            </label>
          }
          @if (type() === "choix_multiple") {
            <app-champ class="sm:col-span-2" libelle="Choix minimum" i18n-libelle>
              <input id="q-choix-min" class="input text-right" formControlName="choixMin" inputmode="numeric" />
            </app-champ>
            <app-champ class="sm:col-span-2" libelle="Choix maximum" i18n-libelle>
              <input id="q-choix-max" class="input text-right" formControlName="choixMax" inputmode="numeric" />
            </app-champ>
          }
          <app-champ class="sm:col-span-2" libelle="Valeur par défaut" i18n-libelle [aide]="estChoix() ? textes.aideDefaut : null">
            <input id="q-defaut" class="input" formControlName="valeurDefaut" />
          </app-champ>
        </div>
      </app-section-formulaire>

      <app-section-formulaire
        titre="Devis"
        i18n-titre="Section du formulaire d'une question"
        description="La réponse est reprise dans la description de la ligne de devis."
        i18n-description
      >
        <div class="card grid gap-5 p-6 sm:grid-cols-6">
          <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-2">
            <input id="q-imprimer" type="checkbox" class="size-4 accent-brand-600" formControlName="imprimerDevis" />
            <ng-container i18n="accord avec « question »|">Imprimée sur le devis</ng-container>
          </label>
          <app-champ class="sm:col-span-4" libelle="Libellé sur le devis" i18n-libelle aide="Vide : le libellé de la question." i18n-aide>
            <input id="q-libelle-devis" class="input" formControlName="libelleDevis" />
          </app-champ>
        </div>
      </app-section-formulaire>

      @if (estChoix()) {
        <app-section-formulaire
        titre="Réponses"
        i18n-titre="Section du formulaire d'une question"
        description="Glissez pour réordonner. Le prix est la plus-value de la réponse ; une réponse de série (réglée par article) est comprise dans le prix."
        i18n-description
      >
          <div class="card mb-4 grid gap-5 p-6 sm:grid-cols-6" data-question="catalogue">
            <app-champ class="sm:col-span-3" libelle="Réponses tirées de la famille"
              i18n-libelle
              aide="Une réponse par article actif de la famille et de ses sous-familles, au prix de l'article ; les nouveaux articles s'ajoutent à chaque enregistrement."
              i18n-aide
            >
              <select id="q-famille" class="input" formControlName="familleId">
                <option [ngValue]="null" i18n="accord avec « famille »|">Aucune (réponses saisies)</option>
                @for (f of familles(); track f.id) {
                  <option [ngValue]="f.id">{{ f.libelle }}</option>
                }
              </select>
            </app-champ>
            @if (form.controls.familleId.value !== null) {
              <div class="flex items-end sm:col-span-3">
                <button type="submit" class="btn btn-secondary" data-question="synchroniser" [disabled]="envoi()">
                  <app-icon name="rotate-ccw" class="size-4" /> <ng-container i18n>Mettre à jour depuis la famille</ng-container>
                </button>
              </div>
            }
            <app-champ class="sm:col-span-6" libelle="Réponses proposées si"
              i18n-libelle
              [aide]="textes.aideReponsesSi"
            >
              <app-champ-expression formControlName="reponsesSi" usage="condition" [lignes]="1" cle="q-reponses-si" libelleAccessible="Réponses proposées si" i18n-libelleAccessible />
            </app-champ>
          </div>
          <div class="space-y-4" formArrayName="reponses" cdkDropList (cdkDropListDropped)="deposer($event)" data-question="reponses">
            @if (form.controls.reponses.errors?.["serveur"]; as m) {
              <p class="text-sm text-red-700" data-erreur="reponses">{{ m }}</p>
            }
            @for (r of form.controls.reponses.controls; track r; let i = $index) {
              <div class="card p-5" [formGroupName]="i" cdkDrag [attr.data-reponse]="i">
                <div class="mb-4 flex items-start gap-4">
                  <button type="button" class="mt-1 cursor-grab text-zinc-400" cdkDragHandle [attr.aria-label]="textes.deplacerReponse(i + 1)">
                    <app-icon name="grip-vertical" class="size-4" />
                  </button>
                  <div class="w-28 shrink-0 rounded-lg border border-zinc-200 p-2 text-center" data-apercu-vignette>
                    @if (visuel(r); as v) {
                      <app-visuel-reponse [visuel]="v" />
                    } @else {
                      <div class="flex h-16 items-center justify-center text-xs text-zinc-400" i18n>Sans visuel</div>
                    }
                    <p class="mt-1 truncate text-xs font-medium text-zinc-800">{{ r.controls.libelle.value || textes.reponse }}</p>
                    <p class="text-xs text-zinc-500">{{ libellePrix(r) }}</p>
                  </div>
                  <div class="grid flex-1 gap-4 sm:grid-cols-6">
                    <app-champ class="sm:col-span-3" libelle="Libellé" i18n-libelle requis>
                      <input [id]="'rep-libelle-' + i" class="input" formControlName="libelle" />
                    </app-champ>
                    <app-champ class="sm:col-span-2" libelle="Code" i18n-libelle="Code d'une réponse">
                      <input [id]="'rep-code-' + i" class="input font-mono" formControlName="code" placeholder="Automatique" i18n-placeholder="Code construit automatiquement" />
                    </app-champ>
                    <label class="mt-7 flex items-center gap-2 text-sm text-zinc-700 sm:col-span-1">
                      <input [id]="'rep-defaut-' + i" type="checkbox" class="size-4 accent-brand-600" formControlName="parDefaut" />
                      <ng-container i18n="accord avec « réponse »|">Par défaut</ng-container>
                    </label>
                    <app-champ [class]="type() === 'choix_unique' ? 'sm:col-span-4' : 'sm:col-span-6'" libelle="Description" i18n-libelle="description du configurateur|Description d'une question">
                      <input [id]="'rep-description-' + i" class="input" formControlName="description" />
                    </app-champ>
                    @if (type() === "choix_unique") {
                      <app-champ class="sm:col-span-2" libelle="Code externe" i18n-libelle aide="Écrit dans le code de configuration (CH, 01…)." i18n-aide="accord avec « code »|">
                        <input [id]="'rep-code-externe-' + i" class="input font-mono" formControlName="codeExterne" autocomplete="off" maxlength="30" />
                      </app-champ>
                    }
                  </div>
                  <button type="button" class="btn-icon" [attr.aria-label]="textes.retirerReponse(i + 1)" (click)="retirerReponse(i)">
                    <app-icon name="trash" class="size-4" />
                  </button>
                </div>
                <div class="grid gap-4 sm:grid-cols-6" formGroupName="prix">
                  <app-champ class="sm:col-span-2" libelle="Prix" i18n-libelle="Mode de prix d'une réponse">
                    <select [id]="'rep-mode-' + i" class="input" formControlName="mode">
                      <option value="aucun" i18n="accord avec « prix »|Mode de prix d'une réponse">Aucun</option>
                      <option value="fixe" i18n="Mode de prix d'une réponse">Prix fixe (€ HT)</option>
                      <option value="formule" i18n="Mode de prix d'une réponse">Formule (€ HT)</option>
                      <option value="article" [disabled]="!r.controls.articleId.value && r.controls.prix.controls.mode.value !== 'article'" i18n="Mode de prix d'une réponse">
                        Prix de l'article (catalogue)
                      </option>
                    </select>
                  </app-champ>
                  @switch (r.controls.prix.controls.mode.value) {
                    @case ("fixe") {
                      <app-champ class="sm:col-span-2" libelle="Montant HT" i18n-libelle>
                        <input [id]="'rep-prix-' + i" class="input text-right" formControlName="prix" inputmode="decimal" />
                      </app-champ>
                    }
                    @case ("formule") {
                      <app-champ class="sm:col-span-4" libelle="Formule" i18n-libelle aide="En euros ; ex. 95 * largeur * hauteur / 1000000." i18n-aide="L'exemple est une formule, à garder">
                        <app-champ-expression formControlName="formule" usage="formule_grille" [lignes]="1" [cle]="'rep-formule-' + i" libelleAccessible="Formule du prix" i18n-libelleAccessible />
                      </app-champ>
                    }
                    @case ("article") {
                      <p class="self-end pb-2 text-sm text-zinc-600 sm:col-span-4" [attr.data-prix-article]="i">{{ prixArticle(r) }}</p>
                    }
                  }
                </div>
                <div class="mt-4 grid gap-4 sm:grid-cols-6">
                  <app-champ class="sm:col-span-3" libelle="Disponible si" i18n-libelle aide="Faux : la réponse est grisée." i18n-aide>
                    <app-champ-expression formControlName="disponibleSi" usage="condition" [lignes]="1" [cle]="'rep-disponible-' + i" libelleAccessible="Disponible si" i18n-libelleAccessible />
                  </app-champ>
                  <app-champ class="sm:col-span-1" libelle="Délai +" i18n-libelle="Délai supplémentaire, en jours">
                    <input [id]="'rep-delai-' + i" class="input text-right" formControlName="delai" inputmode="numeric" placeholder="jours" i18n-placeholder="Unité du délai" />
                  </app-champ>
                  <app-champ class="sm:col-span-2" libelle="Article" i18n-libelle aide="Nomenclature ; « Prix de l'article » le chiffre au catalogue." i18n-aide="« Prix de l'article » est un mode de prix">
                    <app-choix-article formControlName="articleId" [cle]="'rep-article-' + i" libelleAccessible="Article de la réponse" i18n-libelleAccessible />
                  </app-champ>
                  <app-champ class="sm:col-span-3" libelle="Quantité"
                      i18n-libelle
                      aide="Formule ; vide : 1 (ex. nombre_barrettes). Multiplie le prix, le coût et la nomenclature."
                      i18n-aide="nombre_barrettes est un exemple de variable, à garder"
                    >
                    <app-champ-expression formControlName="quantite" usage="nombre" [lignes]="1" [cle]="'rep-quantite-' + i" libelleAccessible="Quantité de la réponse" i18n-libelleAccessible />
                  </app-champ>
                </div>
                <div class="mt-4 flex flex-wrap items-center gap-3 text-sm" formGroupName="dessin" [attr.data-vignette]="i">
                  <span class="font-medium text-zinc-700" i18n="Vignette d'une réponse">Vignette</span>
                  <span class="text-zinc-500" i18n="Pastille de couleur">Pastille :</span>
                  <input type="color" class="h-9 w-12 rounded border border-zinc-300" [value]="r.controls.dessin.controls.couleur.value || '#ffffff'" (input)="changerCouleur(r.controls.dessin, $any($event.target).value)" [attr.aria-label]="textes.couleurPastille(i + 1)" />
                  @let couleur = r.controls.dessin.controls.couleur;
                  <input
                    [id]="'rep-couleur-' + i"
                    class="input w-28 font-mono"
                    formControlName="couleur"
                    placeholder="#RRVVBB"
                    i18n-placeholder="Format d'une couleur, rouge vert bleu"
                    [attr.aria-invalid]="couleur.invalid && couleur.touched ? true : null"
                  />
                  @if (couleur.invalid && couleur.touched) {
                    <span class="champ-erreur" [attr.data-erreur]="'reponses.' + i + '.dessin.couleur'">{{ couleur.errors?.["serveur"] ?? textes.couleurAttendue }}</span>
                  }
                </div>
                <div class="mt-3 flex flex-wrap items-center gap-3 text-sm">
                  <span class="text-zinc-500" i18n>Image :</span>
                  @if (r.controls.mediaId.value; as m) {
                    <img [src]="catalogue.urlMedia(m)" alt="" class="h-10 w-10 rounded object-cover ring-1 ring-zinc-200" />
                    <button type="button" class="text-sm text-red-700 hover:underline" (click)="retirerImage(r)" i18n="Retirer l'image">Retirer</button>
                  } @else {
                    <button type="button" class="btn btn-secondary" [attr.data-image]="i" (click)="choisirImage(r)">
                      <app-icon name="plus" class="size-4" /> <ng-container i18n>Choisir une image…</ng-container>
                    </button>
                    @if (imageArticle(r)) {
                      <span class="text-xs text-zinc-500" i18n>sinon l'image de l'article</span>
                    }
                  }
                </div>
                <details class="mt-4 rounded-lg border border-zinc-200 p-4" formGroupName="dessin" [attr.data-dessin-reponse]="i" [open]="aUnDessin(r)">
                  <summary class="cursor-pointer text-sm font-medium text-zinc-800" i18n>
                    Dessin de menuiserie <span class="font-normal text-zinc-500">(fenêtre, porte, volet)</span>
                  </summary>
                  <div class="mt-3 grid gap-4 sm:grid-cols-6">
                    <app-champ class="sm:col-span-3" libelle="Ouverture" i18n-libelle="type d'ouverture d'une menuiserie|">
                      <select [id]="'rep-ouverture-' + i" class="input" formControlName="ouverture">
                        <option [ngValue]="null">-</option>
                        @for (o of ouvertures; track o.code) {
                          <option [ngValue]="o.code">{{ o.libelle }}</option>
                        }
                      </select>
                    </app-champ>
                    <app-champ class="sm:col-span-1" libelle="Vantaux" i18n-libelle>
                      <input [id]="'rep-vantaux-' + i" class="input text-right" formControlName="vantaux" inputmode="numeric" />
                    </app-champ>
                    <app-champ class="sm:col-span-2" libelle="Remplissage" i18n-libelle="Remplissage d'une menuiserie (vitrage, panneau…)">
                      <select [id]="'rep-remplissage-' + i" class="input" formControlName="remplissage">
                        <option [ngValue]="null">-</option>
                        @for (o of remplissages; track o.code) {
                          <option [ngValue]="o.code">{{ o.libelle }}</option>
                        }
                      </select>
                    </app-champ>
                    <app-champ class="sm:col-span-2" libelle="La pastille colore" i18n-libelle="Suivi de ce que la pastille de couleur colore">
                      <select [id]="'rep-cible-' + i" class="input" formControlName="cibleCouleur">
                        <option value="teinte" i18n="Ce que la pastille colore">Le matériau (teinte)</option>
                        <option value="les_deux" i18n="Ce que la pastille colore">L'intérieur et l'extérieur</option>
                        <option value="interieure" i18n="Ce que la pastille colore">L'intérieur</option>
                        <option value="exterieure" i18n="Ce que la pastille colore">L'extérieur</option>
                        <option value="differentes" i18n="Ce que la pastille colore">L'intérieur, et l'extérieur d'une autre couleur</option>
                      </select>
                    </app-champ>
                    @if (r.controls.dessin.controls.cibleCouleur.value === "differentes") {
                      <app-champ class="sm:col-span-2" libelle="Couleur extérieure" i18n-libelle>
                        <input [id]="'rep-couleur-ext-' + i" class="input font-mono" formControlName="couleurExterieure"
                          placeholder="#RRVVBB"
                          i18n-placeholder="Format d'une couleur, rouge vert bleu"
                        />
                      </app-champ>
                    }
                    <app-champ class="sm:col-span-2" libelle="Poignée" i18n-libelle>
                      <select [id]="'rep-poignee-' + i" class="input" formControlName="poignee">
                        <option [ngValue]="null">-</option>
                        <option ngValue="standard" i18n="Poignée standard">Standard</option>
                        <option ngValue="cle" i18n="Poignée à clé">À clé</option>
                        <option ngValue="aucune" i18n="accord avec « poignée »|">Aucune</option>
                      </select>
                    </app-champ>
                    <app-champ class="sm:col-span-1" libelle="Barres horizontales" i18n-libelle="Croisillons d'une fenêtre">
                      <input [id]="'rep-croisillons-h-' + i" class="input text-right" formControlName="croisillonsH" inputmode="numeric" />
                    </app-champ>
                    <app-champ class="sm:col-span-1" libelle="Barres verticales" i18n-libelle="Croisillons d'une fenêtre">
                      <input [id]="'rep-croisillons-v-' + i" class="input text-right" formControlName="croisillonsV" inputmode="numeric" />
                    </app-champ>
                    <app-champ class="sm:col-span-2" libelle="Ouverture de l'imposte" i18n-libelle>
                      <select [id]="'rep-imposte-' + i" class="input" formControlName="imposteOuverture">
                        <option [ngValue]="null">-</option>
                        @for (o of ouvertures; track o.code) {
                          <option [ngValue]="o.code">{{ o.libelle }}</option>
                        }
                      </select>
                    </app-champ>
                  </div>
                </details>
                <div class="mt-4" formArrayName="variables">
                  @for (v of r.controls.variables.controls; track v; let k = $index) {
                    <div class="mb-2 grid items-start gap-3 sm:grid-cols-6" [formGroupName]="k">
                      <app-champ class="sm:col-span-3" libelle="Variable" i18n-libelle>
                        <select [id]="'rep-' + i + '-var-' + k" class="input" formControlName="variableId">
                          <option [ngValue]="null">-</option>
                          @for (x of autresVariables(); track x.id) {
                            <option [ngValue]="x.id">{{ x.code }}</option>
                          }
                        </select>
                      </app-champ>
                      <app-champ class="sm:col-span-2" libelle="Valeur" i18n-libelle="Valeur d'une variable">
                        <input [id]="'rep-' + i + '-val-' + k" class="input" formControlName="valeur" />
                      </app-champ>
                      <button type="button" class="btn-icon mt-7" [attr.aria-label]="textes.retirerVariable(k + 1)" (click)="r.controls.variables.removeAt(k); form.markAsDirty()">
                        <app-icon name="trash" class="size-4" />
                      </button>
                    </div>
                  }
                  <button type="button" class="text-sm font-medium text-brand-700 hover:underline" (click)="r.controls.variables.push(nouvelleVariable()); form.markAsDirty()">
                    <ng-container i18n>+ Autre variable</ng-container>
                  </button>
                  @if (r.controls.articlesRegles.value) {
                    <span class="ml-3 text-xs text-zinc-500" i18n="accord avec « réponse »|Nombre d'articles pour lesquels la réponse est réglée"
                      >Réglée pour {{ r.controls.articlesRegles.value // i18n(ph="nombre") }} article(s).</span
                    >
                  }
                </div>
              </div>
            }
            <button type="button" class="btn btn-secondary" data-question="ajouter-reponse" (click)="ajouterReponse()">
              <app-icon name="plus" class="size-4" />
              <ng-container i18n>Ajouter une réponse</ng-container>
            </button>
          </div>
        </app-section-formulaire>
      }

      @if (modeles().length) {
        <app-section-formulaire titre="Utilisée dans" i18n-titre="accord avec « question »|Suivi de la liste des modèles qui posent la question">
          <ul class="card divide-y divide-zinc-100 text-sm" data-question="modeles">
            @for (m of modeles(); track m.id) {
              <li class="px-5 py-3">
                <a [routerLink]="['/configurateur/modeles', m.id]" class="font-medium text-zinc-900 hover:text-brand-700 hover:underline">{{ m.nom }}</a>
                <span class="ml-1 font-mono text-xs text-zinc-400">{{ m.code }}</span>
              </li>
            }
          </ul>
        </app-section-formulaire>
      }

      <app-barre-actions>
        <a [routerLink]="retour() ?? '/structure/questions'" class="btn btn-secondary" i18n="bouton annuler|">Annuler</a>
        <button type="submit" class="btn btn-primary" data-question="enregistrer" [disabled]="envoi()">
          <app-icon name="check" class="size-4" />
          @if (envoi()) {
            <ng-container i18n="Enregistrement en cours">Enregistrement…</ng-container>
          } @else {
            <ng-container i18n>Enregistrer la question</ng-container>
          }
        </button>
      </app-barre-actions>
    </form>
  `,
})
export class QuestionConfigurateurComponent implements AvecModificationsNonEnregistrees {
  private readonly service = inject(ConfigurateurAdminService);
  protected readonly catalogue = inject(CatalogueService);
  private readonly notifications = inject(NotificationService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);

  protected readonly types = TYPES;
  protected readonly ouvertures = OUVERTURES;
  protected readonly remplissages = REMPLISSAGES;
  protected readonly id = signal<number | null>(null);
  protected readonly retour = signal<string | null>(null);
  protected readonly modeles = signal<ModeleUtilisateur[]>([]);
  protected readonly variables = signal<VariableConfigurateur[]>([]);
  protected readonly envoi = signal(false);
  private enregistre = false;

  protected readonly form = new FormGroup({
    libelle: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    code: new FormControl("", { nonNullable: true }),
    type: new FormControl<TypeQuestion>("choix_unique", { nonNullable: true }),
    aide: new FormControl("", { nonNullable: true }),
    exemple: new FormControl("", { nonNullable: true }),
    obligatoire: new FormControl(false, { nonNullable: true }),
    obligatoireSi: new FormControl("", { nonNullable: true }),
    visibleSi: new FormControl("", { nonNullable: true }),
    validation: new FormControl("", { nonNullable: true }),
    uniteId: new FormControl<number | null>(null),
    valeurMin: new FormControl("", { nonNullable: true }),
    valeurMax: new FormControl("", { nonNullable: true }),
    pas: new FormControl("", { nonNullable: true }),
    valeursStandard: new FormControl("", { nonNullable: true, validators: (c) => (lireValeursStandard(c.value) === null ? { standards: true } : null) }),
    valeursExactes: new FormControl(false, { nonNullable: true }),
    choixMin: new FormControl("", { nonNullable: true }),
    choixMax: new FormControl("", { nonNullable: true }),
    valeurDefaut: new FormControl("", { nonNullable: true }),
    imprimerDevis: new FormControl(true, { nonNullable: true }),
    libelleDevis: new FormControl("", { nonNullable: true }),
    reponsesSi: new FormControl("", { nonNullable: true }),
    familleId: new FormControl<number | null>(null),
    reponses: new FormArray<ReponseForm>([creerReponse(), creerReponse()]),
  });
  protected readonly messagesStandards = { standards: $localize`Une valeur n'est pas un nombre : séparez-les par des points-virgules.` };
  protected readonly textes = {
    reponse: $localize`:Réponse sans libellé:Réponse`,
    aideDefaut: $localize`Code d'une réponse ; vide : la réponse cochée « par défaut ».`,
    aideReponsesSi: $localize`:reponse.<propriété> désigne une propriété de l'article ; seul « propriété » se traduit:Lue pour chaque réponse ; reponse.<propriété> est celle de son article. Ex. ${"reponse.socket = processeur.socket"}:exemple:. Faux : la réponse est grisée.`,
    couleurAttendue: $localize`:#RRVVBB, rouge vert bleu:Couleur attendue au format #RRVVBB.`,
    deplacerReponse: (n: number) => $localize`Déplacer la réponse ${n}:numero:`,
    retirerReponse: (n: number) => $localize`Retirer la réponse ${n}:numero:`,
    couleurPastille: (n: number) => $localize`Couleur de la pastille, réponse ${n}:numero:`,
    retirerVariable: (n: number) => $localize`:Variable d'une réponse:Retirer la variable ${n}:numero:`,
  };
  protected readonly type = toSignal(this.form.controls.type.valueChanges, { initialValue: this.form.controls.type.value });
  protected readonly estChoix = computed(() => this.type() === "choix_unique" || this.type() === "choix_multiple");
  /** Familles du catalogue propre, indentées (« Informatique › Processeurs »). */
  protected readonly familles = computed(() => optionsIndentees(this.catalogue.familles()));
  /** Variables hors dessin (celles du dessin se règlent par les champs « Dessin »). */
  protected readonly autresVariables = computed(() => this.variables().filter((v) => !v.dessin));

  constructor() {
    if (this.catalogue.disponible) {
      void this.catalogue.chargerReferentiels();
      if (this.catalogue.articles().length === 0) void this.catalogue.charger();
    }
    const parametres = this.route.snapshot;
    this.retour.set(parametres.queryParamMap.get("retour"));
    const id = parametres.paramMap.get("id");
    if (id) {
      this.id.set(Number(id));
      void this.charger(Number(id));
    }
    if (this.service.disponible) void this.service.listerVariables().then((v) => this.variables.set(v));
  }

  private async charger(id: number): Promise<void> {
    try {
      this.remplir(await this.service.lireQuestion(id));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  private remplir(q: QuestionDetail): void {
    const n = (v: number | null) => (v === null ? "" : versDecimaleLocale(String(v)));
    this.form.controls.reponses.clear({ emitEvent: false });
    for (const r of q.reponses) this.form.controls.reponses.push(creerReponse(r), { emitEvent: false });
    this.form.reset({
      libelle: q.libelle,
      code: q.code ?? "",
      type: q.type,
      aide: q.aide ?? "",
      exemple: q.exemple ?? "",
      obligatoire: q.obligatoire,
      obligatoireSi: q.obligatoireSi ?? "",
      visibleSi: q.visibleSi ?? "",
      validation: q.validation ?? "",
      uniteId: q.uniteId,
      valeurMin: n(q.valeurMin),
      valeurMax: n(q.valeurMax),
      pas: n(q.pas),
      valeursStandard: ecrireValeursStandard(q.valeursStandard),
      valeursExactes: q.valeursExactes,
      choixMin: n(q.choixMin),
      choixMax: n(q.choixMax),
      valeurDefaut: q.valeurDefaut ?? "",
      imprimerDevis: q.imprimerDevis,
      libelleDevis: q.libelleDevis ?? "",
      reponsesSi: q.reponsesSi ?? "",
      familleId: q.familleId,
      reponses: this.form.controls.reponses.getRawValue(),
    });
    this.modeles.set(q.modeles);
  }

  protected visuel(r: ReponseForm) {
    return visuelDeReponse({ mediaId: r.controls.mediaId.value ?? this.articleDe(r)?.imageId ?? null, dessin: this.dessinDe(r.controls.dessin) });
  }

  /** Champs du dessin de menuiserie renseignés (la pastille de couleur est à part). */
  protected aUnDessin(r: ReponseForm): boolean {
    const d = r.controls.dessin.getRawValue();
    return !!(d.ouverture || d.vantaux || d.remplissage || d.poignee || d.croisillonsH || d.croisillonsV || d.imposteOuverture || (d.couleur && d.cibleCouleur !== "teinte"));
  }

  private articleDe(r: ReponseForm) {
    const id = r.controls.articleId.value;
    return id === null ? undefined : this.catalogue.articles().find((a) => a.id === id);
  }

  protected imageArticle(r: ReponseForm): boolean {
    return !!this.articleDe(r)?.imageId;
  }

  protected prixArticle(r: ReponseForm): string {
    const a = this.articleDe(r);
    if (!a) return $localize`Choisissez l'article de la réponse.`;
    return a.surDemande
      ? $localize`« ${a.designation}:designation: » : prix sur demande (compté 0 €).`
      : $localize`Prix de vente de « ${a.designation}:designation: » : ${montant(a.prixVente)}:montant: HT, suivi au catalogue.`;
  }

  protected libellePrix(r: ReponseForm): string {
    const p = r.controls.prix.getRawValue();
    if (p.mode === "fixe") {
      const v = versUnites(p.prix, 4);
      return v === null ? $localize`:Prix d'une réponse invalide:prix ?` : `+ ${montant(v)}`;
    }
    if (p.mode === "formule") return $localize`:Prix d'une réponse donné par une formule:+ formule`;
    if (p.mode === "article") {
      const a = this.articleDe(r);
      return a && !a.surDemande ? `+ ${montant(a.prixVente)}` : $localize`:Prix d'une réponse:prix de l'article`;
    }
    return $localize`:Réponse sans prix:sans prix`;
  }

  protected changerCouleur(d: DessinForm, couleur: string): void {
    d.controls.couleur.setValue(couleur);
    d.markAsDirty();
  }

  protected nouvelleVariable(): VariableForm {
    return creerVariable();
  }

  protected ajouterReponse(): void {
    this.form.controls.reponses.push(creerReponse());
    this.form.markAsDirty();
  }

  protected retirerReponse(i: number): void {
    this.form.controls.reponses.removeAt(i);
    this.form.markAsDirty();
  }

  protected deposer(e: CdkDragDrop<unknown>): void {
    const tableau = this.form.controls.reponses;
    const controles = [...tableau.controls];
    moveItemInArray(controles, e.previousIndex, e.currentIndex);
    tableau.clear({ emitEvent: false });
    for (const c of controles) tableau.push(c, { emitEvent: false });
    tableau.updateValueAndValidity();
    this.form.markAsDirty();
  }

  protected async choisirImage(r: ReponseForm): Promise<void> {
    const chemin = await choisirFichierAOuvrir({
      titre: $localize`:Titre de la fenêtre de choix de fichier:Image de la réponse`,
      filtres: [{ name: $localize`:Filtre de la fenêtre de choix de fichier:Images`, extensions: ["png", "jpg", "jpeg", "webp", "gif", "svg"] }],
    });
    if (!chemin) return;
    try {
      r.controls.mediaId.setValue(await this.service.ajouterImage(chemin));
      this.form.markAsDirty();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected retirerImage(r: ReponseForm): void {
    r.controls.mediaId.setValue(null);
    this.form.markAsDirty();
  }

  private dessinDe(d: DessinForm): DessinReponse {
    const v = d.getRawValue();
    const entier = (t: string) => {
      const n = nombreSaisi(t);
      return n === null ? null : Math.round(n);
    };
    return {
      ouverture: v.ouverture,
      vantaux: entier(v.vantaux),
      couleur: texte(v.couleur),
      cibleCouleur: texte(v.couleur) ? v.cibleCouleur : null,
      couleurExterieure: texte(v.couleur) && v.cibleCouleur === "differentes" ? texte(v.couleurExterieure) : null,
      remplissage: v.remplissage,
      poignee: v.poignee,
      croisillonsH: entier(v.croisillonsH),
      croisillonsV: entier(v.croisillonsV),
      imposteOuverture: v.imposteOuverture,
    };
  }

  private construire(): SaisieQuestion {
    const v = this.form.getRawValue();
    const reel = (t: string) => nombreSaisi(t);
    const entier = (t: string) => {
      const n = nombreSaisi(t);
      return n === null ? null : Math.round(n);
    };
    const choix = v.type === "choix_unique" || v.type === "choix_multiple";
    return {
      id: this.id(),
      code: texte(v.code),
      type: v.type,
      libelle: v.libelle.trim(),
      aide: texte(v.aide),
      exemple: texte(v.exemple),
      obligatoire: v.obligatoire,
      obligatoireSi: texte(v.obligatoireSi),
      visibleSi: texte(v.visibleSi),
      validation: texte(v.validation),
      choixMin: entier(v.choixMin),
      choixMax: entier(v.choixMax),
      uniteId: v.uniteId,
      // Les champs d'un nombre ne partent que pour une question nombre (audit : cachés, ils
      // bloquaient l'enregistrement sans message).
      valeurMin: v.type === "nombre" ? reel(v.valeurMin) : null,
      valeurMax: v.type === "nombre" ? reel(v.valeurMax) : null,
      pas: v.type === "nombre" ? reel(v.pas) : null,
      valeursStandard: v.type === "nombre" ? (lireValeursStandard(v.valeursStandard) ?? []) : [],
      valeursExactes: v.valeursExactes,
      valeurDefaut: texte(v.valeurDefaut),
      imprimerDevis: v.imprimerDevis,
      libelleDevis: texte(v.libelleDevis),
      reponsesSi: choix ? texte(v.reponsesSi) : null,
      familleId: choix ? v.familleId : null,
      reponses: choix
        ? this.form.controls.reponses.controls.map((r) => {
            const x = r.getRawValue();
            return {
              id: x.id,
              code: texte(x.code),
              libelle: x.libelle.trim(),
              description: texte(x.description),
              parDefaut: x.parDefaut,
              disponibleSi: texte(x.disponibleSi),
              articleId: x.articleId,
              delai: entier(x.delai) ?? 0,
              mediaId: x.mediaId,
              prix: {
                mode: x.prix.mode,
                prix: x.prix.mode === "fixe" ? versUnites(x.prix.prix, 4) : null,
                formule: x.prix.mode === "formule" ? texte(x.prix.formule) : null,
              },
              dessin: this.dessinDe(r.controls.dessin),
              quantite: texte(x.quantite),
              codeExterne: v.type === "choix_unique" ? texte(x.codeExterne) : null,
              variables: x.variables.filter((y) => y.variableId !== null && y.valeur.trim()).map((y) => ({ variableId: y.variableId!, valeur: y.valeur.trim() })),
            };
          })
        : [],
    };
  }

  /** Chemin d'erreur du serveur → contrôle du formulaire (le prix selon son mode). */
  private traduire = (chemin: string): string => {
    // Variables d'une réponse : seules les lignes remplies partent ; le rang du serveur est
    // ramené à celui de l'écran (audit : le message tombait sur une ligne vide).
    const v = /^reponses\.(\d+)\.variables\.(\d+)(\..*)?$/.exec(chemin);
    if (v) {
      const lignes = this.form.controls.reponses.at(Number(v[1]))?.controls.variables.getRawValue() ?? [];
      const remplies = lignes.map((y, k) => (y.variableId !== null && y.valeur.trim() ? k : -1)).filter((k) => k >= 0);
      const k = remplies[Number(v[2])];
      if (k !== undefined) return `reponses.${v[1]}.variables.${k}${v[3] ?? ""}`;
    }
    const m = /^reponses\.(\d+)\.prix$/.exec(chemin);
    if (m) {
      const mode = this.form.controls.reponses.at(Number(m[1]))?.controls.prix.controls.mode.value;
      return `${chemin}.${mode === "formule" ? "formule" : mode === "article" ? "mode" : "prix"}`;
    }
    return chemin;
  };

  protected async enregistrer(): Promise<void> {
    effacerErreursServeur(this.form);
    // Une question qui n'est pas un nombre ne garde pas ses champs de nombre cachés.
    if (this.form.controls.type.value !== "nombre") {
      this.form.patchValue({ valeurMin: "", valeurMax: "", pas: "", valeursStandard: "" });
    }
    // La couleur extérieure cachée n'est pas enregistrée : elle ne bloque pas non plus.
    for (const r of this.form.controls.reponses.controls) {
      const d = r.controls.dessin.controls;
      if (d.cibleCouleur.value !== "differentes" && d.couleurExterieure.invalid) d.couleurExterieure.setValue("");
    }
    if (this.form.invalid) {
      this.form.markAllAsTouched();
      return;
    }
    this.envoi.set(true);
    try {
      const q = await this.service.enregistrerQuestion(this.construire());
      this.enregistre = true;
      this.notifications.succes($localize`Question « ${q.libelle}:libelle: » enregistrée.`);
      for (const r of q.remarques) this.notifications.info(r);
      const retour = this.retour();
      if (retour) {
        const etape = this.route.snapshot.queryParamMap.get("etape");
        await this.router.navigate([retour], { queryParams: { ajouter: q.id, etape } });
        return;
      }
      if (!this.id()) {
        await this.router.navigate(["/structure/questions", q.id], { replaceUrl: true });
      }
      this.id.set(q.id);
      this.remplir(q);
      this.enregistre = false;
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur, this.traduire)) this.notifications.erreur(erreur.message);
    } finally {
      this.envoi.set(false);
    }
  }

  modificationsNonEnregistrees(): boolean {
    return this.form.dirty && !this.enregistre;
  }
}
