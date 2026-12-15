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
    titre: "Marge trop faible",
    action: "bloquer",
    condition: "ligne.taux_marque < 15",
    message: "Marge de {round(ligne.taux_marque, 1)} % : 15 % au moins.",
  },
  { titre: "Grosse remise", action: "avertir", condition: "ligne.remise > 20", message: "Remise de {ligne.remise} % : à faire valider." },
  {
    titre: "Devis important",
    action: "avertir",
    condition: "document.total_ht > 10000",
    message: "Devis de {round(document.total_ht, 0)} € HT : à faire valider.",
  },
  {
    titre: "Mélèze grande largeur",
    action: "avertir",
    condition: "essence = 'meleze' AND largeur > 2000",
    message: "{label(essence)} en {largeur} mm : vérifier le débit.",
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
      <p class="max-w-3xl text-sm text-zinc-600">
        Avant la finalisation d'un devis, chaque règle active examine le devis, ou chacune de ses lignes si elle lit une ligne, un article ou
        les réponses d'un produit configuré. « Bloquer » empêche la finalisation ; « Avertir » ajoute un point d'attention.
      </p>
      <button type="button" class="btn btn-primary" data-regle-validation="nouvelle" (click)="nouvelle()" [disabled]="!catalogue.disponible">
        <app-icon name="plus" class="size-4" />
        Nouvelle règle
      </button>
    </div>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-regle-validation="formulaire">
        <app-champ class="sm:col-span-4" libelle="Nom de la règle" requis>
          <input id="validation-nom" class="input" formControlName="nom" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Priorité" aide="Ordre des messages : la plus haute d'abord.">
          <input id="validation-priorite" type="number" step="1" class="input text-right" formControlName="priorite" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Action">
          <select id="validation-action" class="input" formControlName="action">
            @for (a of actions; track a[0]) {
              <option [value]="a[0]">{{ a[1] }}</option>
            }
          </select>
        </app-champ>
        <app-champ
          class="sm:col-span-4"
          libelle="Message"
          requis
          aide="Ce qui bloque ou ce qu'il faut vérifier ; des {formules} entre accolades donnent des valeurs, ex. {ligne.remise}."
        >
          <input id="validation-message" class="input" formControlName="message" placeholder="Remise de {ligne.remise} % : à faire valider." />
        </app-champ>
        <app-champ
          class="sm:col-span-6"
          libelle="Condition"
          aide="Vide : toujours vraie. Références : ligne.prix_unitaire, ligne.remise, ligne.total_ht, ligne.taux_marque, ligne.taux_marge, document.total_ht, document.remise, document.taux_marque, document.taux_marge, quantite, client.code, client.tarif, article.…, réponses d'un produit configuré."
        >
          <app-champ-expression
            formControlName="condition"
            usage="condition"
            [validation]="true"
            [lignes]="2"
            cle="validation-condition"
            libelleAccessible="Condition de la règle"
            placeholder="ligne.taux_marque < 15"
          />
        </app-champ>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-6">
          <input id="validation-actif" type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          Active
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary">Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)">Annuler</button>
        </div>
        <div class="rounded-lg bg-zinc-50 p-4 text-sm text-zinc-600 sm:col-span-6" data-regle-validation="exemples">
          <p class="font-medium text-zinc-700">Exemples</p>
          <ul class="mt-2 space-y-2">
            @for (x of exemples; track x.titre) {
              <li class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                <span>{{ x.titre }} :</span>
                <code class="font-mono text-xs text-zinc-800">{{ x.condition }}</code>
                <span class="text-xs">→ {{ libelleAction(x.action) }} « {{ x.message }} »</span>
                <button type="button" class="text-xs font-medium text-brand-700 hover:underline" (click)="utiliser(x)">Utiliser</button>
              </li>
            }
          </ul>
          <p class="mt-3 text-xs">
            Taux de marque = marge ÷ prix de vente net ; taux de marge = marge ÷ coût (vides sans coût). Une condition qui ne s'évalue pas est
            considérée comme fausse.
          </p>
        </div>
      </form>
    }

    @if (!catalogue.disponible) {
      <p class="card p-6 text-sm text-zinc-500">Les règles de validation des devis sont disponibles dans l'application de bureau.</p>
    } @else {
      <app-liste cle="regles-validation" titreExport="Règles de validation des devis" [colonnes]="colonnes" [lignes]="regles()" [cleLigne]="cle">
        <ng-template appActionsLigne let-r>
          <button type="button" class="btn-icon" [attr.aria-label]="'Actions pour ' + r.nom" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: r }">
            <app-icon name="more-horizontal" class="size-5" />
          </button>
        </ng-template>
      </app-liste>
    }

    <ng-template #menu let-r>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(r)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> Modifier
        </button>
        <button cdkMenuItem class="menu-item" data-action="basculer" (cdkMenuItemTriggered)="basculer(r)">
          <app-icon name="check-circle" class="size-4 text-zinc-400" /> {{ r.actif ? "Désactiver" : "Activer" }}
        </button>
        <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(r)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> Supprimer
        </button>
      </div>
    </ng-template>
  `,
})
export class ReglesValidationComponent {
  protected readonly catalogue = inject(CatalogueService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly actions = Object.entries(LIBELLES_ACTION_VALIDATION) as [ActionValidation, string][];
  protected readonly exemples = EXEMPLES;
  protected readonly regles = signal<RegleValidation[]>([]);
  protected readonly cle = (r: RegleValidation) => r.id ?? 0;
  protected readonly libelleAction = (a: ActionValidation) => LIBELLES_ACTION_VALIDATION[a];
  protected readonly colonnes: ColonneListe<RegleValidation>[] = [
    { id: "nom", libelle: "Règle", valeur: (r) => r.nom, masquable: false },
    { id: "action", libelle: "Action", valeur: (r) => LIBELLES_ACTION_VALIDATION[r.action] },
    { id: "message", libelle: "Message", valeur: (r) => r.message },
    { id: "condition", libelle: "Condition", valeur: (r) => r.condition ?? "Toujours" },
    { id: "priorite", libelle: "Priorité", type: "nombre", valeur: (r) => r.priorite },
    { id: "actif", libelle: "Statut", type: "statut", valeur: (r) => (r.actif ? "Active" : "Inactive") },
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
      this.notifications.succes(`Règle « ${v.nom.trim()} » enregistrée.`);
      await this.charger();
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async basculer(r: RegleValidation): Promise<void> {
    try {
      await this.catalogue.enregistrerRegleValidation({ ...r, actif: !r.actif });
      this.notifications.succes(`Règle « ${r.nom} » ${r.actif ? "désactivée" : "activée"}.`);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async supprimer(r: RegleValidation): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: `Supprimer la règle « ${r.nom} » ?`,
      message: "Elle n'examinera plus les devis ; les devis déjà finalisés ne changent pas.",
      libelleConfirmer: "Supprimer",
      danger: true,
    });
    if (!ok || r.id === null) return;
    try {
      await this.catalogue.supprimerRegleValidation(r.id);
      this.notifications.succes(`Règle « ${r.nom} » supprimée.`);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
