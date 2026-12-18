import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { ActionValidation, LIBELLES_ACTION_VALIDATION, RegleValidation } from "../../core/catalogue/catalogue.model";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { versErreurApp } from "../../core/commande";
import { ChampExpressionComponent } from "../../shared/expressions/champ-expression";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { ChampComponent } from "../../shared/ui/champ";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { NotificationService } from "../../shared/ui/notifications";

/** Exemples proposés sous le formulaire ; « Utiliser » les recopie. */
const EXEMPLES: { titre: string; action: ActionValidation; condition: string; message: string }[] = [
  {
    titre: $localize`:Exemple de règle de validation:Marge trop faible`,
    action: "bloquer",
    condition: "ligne.taux_marque < 15",
    message: $localize`:Exemple de message de règle de validation:Marge de ${"{round(ligne.taux_marque, 1)}"}:formule: % : 15 % au moins.`,
  },
  {
    titre: $localize`:remise de prix|Exemple de règle de validation:Grosse remise`,
    action: "avertir",
    condition: "ligne.remise > 20",
    message: $localize`:remise de prix|Exemple de message de règle de validation:Remise de ${"{ligne.remise}"}:formule: % : à faire valider.`,
  },
  {
    titre: $localize`:Exemple de règle de validation:Devis important`,
    action: "avertir",
    condition: "document.total_ht > 10000",
    message: $localize`:Exemple de message de règle de validation:Devis de ${"{round(document.total_ht, 0)}"}:formule: € HT : à faire valider.`,
  },
  {
    titre: $localize`:Exemple de règle de validation, le mélèze est une essence de bois:Mélèze grande largeur`,
    action: "avertir",
    condition: "essence = 'meleze' AND largeur > 2000", // i18n-ignorer : formule
    message: $localize`:Exemple de message de règle de validation, essence de bois et largeur:${"{label(essence)}"}:essence: en ${"{largeur}"}:largeur: mm : vérifier le débit.`,
  },
];

/**
 * Bibliothèque › Référentiel › Règles de prix et de devis, onglet « Validation des devis » (étape C7b) : avant la
 * finalisation d'un devis, chaque règle active examine le devis ou chacune de ses lignes ;
 * « Bloquer » empêche la finalisation, « Avertir » ajoute un point d'attention.
 */
@Component({
  selector: "app-regles-validation",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, CdkMenu, CdkMenuItem, CdkMenuTrigger, IconComponent, ListeComponent, ActionsLigneDirective, ChampComponent, ChampExpressionComponent],
  template: `
    <div class="mb-4 flex flex-wrap items-start justify-between gap-4">
      <p class="max-w-3xl text-sm text-zinc-600" i18n="« Bloquer » et « Avertir » sont les actions d'une règle de validation">
        Avant la finalisation d'un devis, chaque règle active examine le devis, ou chacune de ses lignes si elle lit une ligne, un article ou
        les réponses d'un produit configuré. « Bloquer » empêche la finalisation ; « Avertir » ajoute un point d'attention.
      </p>
      <button type="button" class="btn btn-primary" data-regle-validation="nouvelle" (click)="nouvelle()" [disabled]="!catalogue.disponible">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n="Bouton, règle de validation des devis">Nouvelle règle</ng-container>
      </button>
    </div>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-regle-validation="formulaire">
        <app-champ class="sm:col-span-4" libelle="Nom de la règle" i18n-libelle requis>
          <input id="validation-nom" class="input" formControlName="nom" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Priorité" i18n-libelle aide="Ordre des messages : la plus haute d'abord." i18n-aide="accord avec « priorité »|">
          <input id="validation-priorite" type="number" step="1" class="input text-right" formControlName="priorite" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Action" i18n-libelle="Action d'une règle de validation">
          <select id="validation-action" class="input" formControlName="action">
            @for (a of actions; track a[0]) {
              <option [value]="a[0]">{{ a[1] }}</option>
            }
          </select>
        </app-champ>
        <app-champ
          class="sm:col-span-4"
          libelle="Message"
          i18n-libelle="Message d'une règle de validation"
          requis
          [aide]="textes.aideMessage"
        >
          <input id="validation-message" class="input" formControlName="message" [placeholder]="textes.exempleMessage" />
        </app-champ>
        <app-champ
          class="sm:col-span-6"
          libelle="Condition"
          i18n-libelle="Condition d'une règle de validation"
          i18n-aide="accord avec « condition »|Les références (ligne.prix_unitaire, client.code…) sont des noms de variables de formule, à garder"
          aide="Vide : toujours vraie. Références : ligne.prix_unitaire, ligne.remise, ligne.total_ht, ligne.taux_marque, ligne.taux_marge, document.total_ht, document.remise, document.taux_marque, document.taux_marge, quantite, client.code, client.tarif, article.…, réponses d'un produit configuré."
        >
          <app-champ-expression
            formControlName="condition"
            usage="condition"
            [validation]="true"
            [lignes]="2"
            cle="validation-condition"
            libelleAccessible="Condition de la règle"
            i18n-libelleAccessible
            [placeholder]="exempleCondition"
          />
        </app-champ>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-6">
          <input id="validation-actif" type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          <ng-container i18n="accord avec « règle »|">Active</ng-container>
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary" i18n>Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)" i18n="bouton annuler|">Annuler</button>
        </div>
        <div class="rounded-lg bg-zinc-50 p-4 text-sm text-zinc-600 sm:col-span-6" data-regle-validation="exemples">
          <p class="font-medium text-zinc-700" i18n="Exemples de règles de validation">Exemples</p>
          <ul class="mt-2 space-y-2">
            @for (x of exemples; track x.titre) {
              <li class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                <span i18n="Exemple de règle de validation, suivi de sa condition">{{ x.titre // i18n(ph="titre") }} :</span>
                <code class="font-mono text-xs text-zinc-800">{{ x.condition }}</code>
                <span class="text-xs" i18n="Action et message d'un exemple de règle de validation"
                  >→ {{ libelleAction(x.action) // i18n(ph="action") }} « {{ x.message // i18n(ph="message") }} »</span
                >
                <button type="button" class="text-xs font-medium text-brand-700 hover:underline" (click)="utiliser(x)" i18n="Recopier l'exemple dans le formulaire">Utiliser</button>
              </li>
            }
          </ul>
          <p class="mt-3 text-xs" i18n>
            Taux de marque = marge ÷ prix de vente net ; taux de marge = marge ÷ coût (vides sans coût). Une condition qui ne s'évalue pas est
            considérée comme fausse.
          </p>
        </div>
      </form>
    }

    @if (!catalogue.disponible) {
      <p class="card p-6 text-sm text-zinc-500" i18n>Les règles de validation des devis sont disponibles dans l'application de bureau.</p>
    } @else {
      <app-liste cle="regles-validation" titreExport="Règles de validation des devis"
        i18n-titreExport="Nom du fichier exporté" [colonnes]="colonnes" [lignes]="regles()" [cleLigne]="cle">
        <ng-template appActionsLigne let-r>
          <button type="button" class="btn-icon" [attr.aria-label]="textes.actions(r.nom)" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: r }">
            <app-icon name="more-horizontal" class="size-5" />
          </button>
        </ng-template>
      </app-liste>
    }

    <ng-template #menu let-r>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(r)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> <ng-container i18n>Modifier</ng-container>
        </button>
        <button cdkMenuItem class="menu-item" data-action="basculer" (cdkMenuItemTriggered)="basculer(r)">
          <app-icon name="check-circle" class="size-4 text-zinc-400" />
          @if (r.actif) {
            <ng-container i18n>Désactiver</ng-container>
          } @else {
            <ng-container i18n>Activer</ng-container>
          }
        </button>
        <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(r)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> <ng-container i18n>Supprimer</ng-container>
        </button>
      </div>
    </ng-template>
  `,
})
export class ReglesValidationComponent {
  protected readonly catalogue = inject(CatalogueService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly textes = {
    actions: (nom: string) => $localize`Actions pour ${nom}:nom:`,
    aideMessage: $localize`:Message d'une règle de validation. {formules} est un mot à traduire, les accolades restent:Ce qui bloque ou ce qu'il faut vérifier ; des {formules} entre accolades donnent des valeurs, ex. ${"{ligne.remise}"}:formule:.`,
    exempleMessage: $localize`:remise de prix|Exemple de message de règle de validation:Remise de ${"{ligne.remise}"}:formule: % : à faire valider.`,
  };
  protected readonly actions = Object.entries(LIBELLES_ACTION_VALIDATION) as [ActionValidation, string][];
  protected readonly exemples = EXEMPLES;
  /** Exemple de condition (une formule, non traduite). */
  protected readonly exempleCondition = "ligne.taux_marque < 15";
  protected readonly regles = signal<RegleValidation[]>([]);
  protected readonly cle = (r: RegleValidation) => r.id ?? 0;
  protected readonly libelleAction = (a: ActionValidation) => LIBELLES_ACTION_VALIDATION[a];
  protected readonly colonnes: ColonneListe<RegleValidation>[] = [
    { id: "nom", libelle: $localize`:Colonne, règle de validation:Règle`, valeur: (r) => r.nom, masquable: false },
    { id: "action", libelle: $localize`:Colonne, action d'une règle de validation:Action`, valeur: (r) => LIBELLES_ACTION_VALIDATION[r.action] },
    { id: "message", libelle: $localize`:Colonne, message d'une règle de validation:Message`, valeur: (r) => r.message },
    { id: "condition", libelle: $localize`:Colonne, condition d'une règle de validation:Condition`, valeur: (r) => r.condition ?? $localize`:Règle sans condition:Toujours` },
    { id: "priorite", libelle: $localize`:Colonne:Priorité`, type: "nombre", valeur: (r) => r.priorite },
    {
      id: "actif",
      libelle: $localize`:Colonne:Statut`,
      type: "statut",
      valeur: (r) => (r.actif ? $localize`:accord avec « règle »|:Active` : $localize`:accord avec « règle »|:Inactive`),
    },
  ];

  protected readonly edition = signal(false);
  private enCours: RegleValidation | null = null;
  protected readonly form = new FormGroup({
    nom: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    priorite: new FormControl(0, { nonNullable: true }),
    action: new FormControl<ActionValidation>("avertir", { nonNullable: true }),
    message: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    condition: new FormControl("", { nonNullable: true }),
    actif: new FormControl(true, { nonNullable: true }),
  });

  constructor() {
    if (this.catalogue.disponible) void this.charger();
  }

  private async charger(): Promise<void> {
    try {
      this.regles.set(await this.catalogue.listerReglesValidation());
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected nouvelle(): void {
    this.enCours = null;
    this.form.reset({ nom: "", priorite: 0, action: "avertir", message: "", condition: "", actif: true });
    this.edition.set(true);
  }

  protected modifier(r: RegleValidation): void {
    this.enCours = r;
    this.form.reset({ nom: r.nom, priorite: r.priorite, action: r.action, message: r.message, condition: r.condition ?? "", actif: r.actif });
    this.edition.set(true);
  }

  protected utiliser(x: (typeof EXEMPLES)[number]): void {
    this.form.patchValue({ action: x.action, condition: x.condition, message: x.message });
    if (!this.form.controls.nom.value.trim()) this.form.controls.nom.setValue(x.titre);
    this.form.markAsDirty();
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const v = this.form.getRawValue();
    try {
      await this.catalogue.enregistrerRegleValidation({
        id: this.enCours?.id ?? null,
        nom: v.nom.trim(),
        priorite: Math.trunc(Number(v.priorite) || 0),
        actif: v.actif,
        // Le champ de formule vidé donne `null` (audit : l'enregistrement plantait).
        condition: v.condition?.trim() || null,
        action: v.action,
        message: v.message.trim(),
      });
      this.edition.set(false);
      this.notifications.succes($localize`:Règle de validation des devis:Règle « ${v.nom.trim()}:nom: » enregistrée.`);
      await this.charger();
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async basculer(r: RegleValidation): Promise<void> {
    try {
      await this.catalogue.enregistrerRegleValidation({ ...r, actif: !r.actif });
      this.notifications.succes(
        r.actif
          ? $localize`:Règle de validation des devis:Règle « ${r.nom}:nom: » désactivée.`
          : $localize`:Règle de validation des devis:Règle « ${r.nom}:nom: » activée.`,
      );
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async supprimer(r: RegleValidation): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`:Règle de validation des devis:Supprimer la règle « ${r.nom}:nom: » ?`,
      message: $localize`:Règle de validation des devis:Elle n'examinera plus les devis ; les devis déjà finalisés ne changent pas.`,
      libelleConfirmer: $localize`Supprimer`,
      danger: true,
    });
    if (!ok || r.id === null) return;
    try {
      await this.catalogue.supprimerRegleValidation(r.id);
      this.notifications.succes($localize`:Règle de validation des devis:Règle « ${r.nom}:nom: » supprimée.`);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
