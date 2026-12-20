import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { ActionPrix, LIBELLES_ACTION_PRIX, RegleDePrix } from "../../core/catalogue/catalogue.model";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { versErreurApp } from "../../core/commande";
import { ChampExpressionComponent } from "../../shared/expressions/champ-expression";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ChampComponent } from "../../shared/ui/champ";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { NotificationService } from "../../shared/ui/notifications";
import { Onglet, OngletsComponent } from "../../shared/ui/onglets";
import { ReglesValidationComponent } from "./regles-validation.component";

/** Ce que l'expression d'une action doit donner, en unités courantes. */
const AIDE_VALEUR: Record<ActionPrix, string> = {
  fixer_prix: $localize`:Valeur d'une règle de prix. Les exemples sont des formules, avec un point décimal:Prix unitaire HT en euros, par exemple ${"120"}:exemple: ou ${"85.50"}:exemple2:.`,
  remise_pourcent: $localize`:Valeur d'une règle de prix:Pourcentage de 0 à 100 : 10 pour 10 %.`,
  remise_montant: $localize`:Valeur d'une règle de prix. L'exemple est une formule, avec un point décimal:Montant HT en euros retiré du prix unitaire, par exemple ${"2.50"}:exemple:.`,
  quantite_offerte: $localize`:Valeur d'une règle de prix. « dont N offert(s) » est le libellé de la ligne ajoutée au devis:Nombre d'unités offertes, par exemple ${"floor(quantite / 10)"}:exemple: : une ligne « dont N offert(s) » à 0 €.`,
};

/** Exemple de condition (une formule, non traduite). */
const EXEMPLE_CONDITION = "article.famille = 'QUINCAILLERIE' AND quantite >= 50"; // i18n-ignorer : formule

/** Exemples proposés sous le formulaire ; « Utiliser » les recopie. */
const EXEMPLES: { titre: string; action: ActionPrix; condition: string; expression: string }[] = [
  {
    titre: $localize`:Exemple de règle de prix:−10 % sur la quincaillerie dès 50 pièces`,
    action: "remise_pourcent",
    condition: "'QUINCAILLERIE' IN article.familles AND quantite >= 50", // i18n-ignorer : formule
    expression: "10",
  },
  {
    titre: $localize`:remise de prix|Exemple de règle de prix:Remise croissante selon la quantité`,
    action: "remise_pourcent",
    condition: "article.code = 'VIS-INOX-550'",
    expression: "if(quantite >= 100, 15, if(quantite >= 20, 10, 0))",
  },
  {
    titre: $localize`:Exemple de règle de prix:1 boîte offerte par 10 achetées`,
    action: "quantite_offerte",
    condition: "article.code = 'VIS-INOX-550'",
    expression: "floor(quantite / 10)",
  },
  {
    titre: $localize`:Exemple de règle de prix:Prix fixé pour les collectivités`,
    action: "fixer_prix",
    condition: "client.tarif = 'Collectivités' AND article.code = 'POR-ALV-83'", // i18n-ignorer : formule
    expression: "119",
  },
];

/**
 * Bibliothèque › Référentiel › Règles de prix et de devis : onglet « Prix » (remises et prix fixés selon le client,
 * l'article et la quantité) et onglet « Validation des devis » (étape C7b).
 */
@Component({
  selector: "app-regles-prix",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    ReactiveFormsModule,
    CdkMenu,
    CdkMenuItem,
    CdkMenuTrigger,
    IconComponent,
    ListeComponent,
    ActionsLigneDirective,
    PageHeaderComponent,
    ChampComponent,
    ChampExpressionComponent,
    OngletsComponent,
    ReglesValidationComponent,
  ],
  template: `
    <app-page-header
      title="Règles de prix et de devis"
      i18n-title="Titre de la page"
      subtitle="Prix : remises et prix fixés selon le client, l'article et la quantité. Validation des devis : ce qui bloque ou signale un devis avant sa finalisation."
      i18n-subtitle="Sous-titre de la page. Prix et Validation des devis sont les noms des onglets"
    >
      @if (onglet() === "prix") {
        <button type="button" class="btn btn-primary" data-regle="nouvelle" (click)="nouvelle()" [disabled]="!catalogue.disponible">
          <app-icon name="plus" class="size-4" />
          <ng-container i18n="Bouton, règle de prix">Nouvelle règle</ng-container>
        </button>
      }
    </app-page-header>
    <app-onglets class="mb-6" libelle="Règles" i18n-libelle="Nom accessible des onglets" [onglets]="onglets" [(actif)]="onglet" />

    @if (onglet() === "validation") {
      <div role="tabpanel" id="panneau-validation" aria-labelledby="onglet-validation">
        <app-regles-validation />
      </div>
    } @else {
    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-regle="formulaire">
        <app-champ class="sm:col-span-4" libelle="Nom de la règle" i18n-libelle requis>
          <input id="regle-nom" class="input" formControlName="nom" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Priorité" i18n-libelle aide="La plus haute est examinée en premier." i18n-aide="accord avec « priorité »|">
          <input id="regle-priorite" type="number" step="1" class="input text-right" formControlName="priorite" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Action" i18n-libelle="Action d'une règle de prix">
          <select id="regle-action" class="input" formControlName="action">
            @for (a of actions; track a[0]) {
              <option [value]="a[0]">{{ a[1] }}</option>
            }
          </select>
        </app-champ>
        <app-champ class="sm:col-span-4" libelle="Valeur" i18n-libelle="Valeur d'une règle de prix" requis [aide]="aideValeur()">
          <app-champ-expression formControlName="expression" usage="nombre" [lignes]="1" cle="regle-expression" libelleAccessible="Valeur de la règle"
            i18n-libelleAccessible
            placeholder="10"
          />
        </app-champ>
        <app-champ class="sm:col-span-6" libelle="Condition"
          i18n-libelle="Condition d'une règle de prix"
          aide="Vide : la règle s'applique à toutes les ventes. Références : quantite, client.code, client.tarif, article.code, article.famille, article.familles, article.nature."
          i18n-aide="Les références (quantite, client.code…) sont des noms de variables de formule, à garder"
        >
          <app-champ-expression formControlName="condition" usage="condition" [lignes]="2" cle="regle-condition" libelleAccessible="Condition de la règle"
            i18n-libelleAccessible
            [placeholder]="exempleCondition" />
        </app-champ>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-6">
          <input id="regle-actif" type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          <ng-container i18n="accord avec « règle »|">Active</ng-container>
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary" i18n>Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)" i18n="bouton annuler|">Annuler</button>
        </div>
        <div class="rounded-lg bg-zinc-50 p-4 text-sm text-zinc-600 sm:col-span-6" data-regle="exemples">
          <p class="font-medium text-zinc-700" i18n="Exemples de règles de prix">Exemples</p>
          <ul class="mt-2 space-y-2">
            @for (x of exemples; track x.titre) {
              <li class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                <span i18n="Exemple de règle de prix, suivi de sa condition">{{ x.titre // i18n(ph="titre") }} :</span>
                <code class="font-mono text-xs text-zinc-800">{{ x.condition }}</code>
                <span class="text-xs">→ {{ libelleAction(x.action) }} <code class="font-mono">{{ x.expression }}</code></span>
                <button type="button" class="text-xs font-medium text-brand-700 hover:underline" (click)="utiliser(x)" i18n="Recopier l'exemple dans le formulaire">Utiliser</button>
              </li>
            }
          </ul>
          <p class="mt-3 text-xs" i18n="« Fixer le prix » et « Quantité offerte » sont des actions de règle de prix ; « dont N offert(s) » est le libellé de la ligne ajoutée">
            « Fixer le prix » remplace le prix de base de la vente : les promotions en %, les listes de prix et la remise du client s'y appliquent.
            Les remises sont un prix candidat de plus : le moins cher l'emporte, elles ne s'ajoutent jamais aux autres remises (mais plusieurs règles de remise se combinent).
            « Quantité offerte » ajoute sur les devis une ligne « dont N offert(s) » à 0 € sous la ligne de l'article (la première règle qui en donne).
          </p>
        </div>
      </form>
    }

    @if (!catalogue.disponible) {
      <p class="card p-6 text-sm text-zinc-500" i18n>Les règles de prix sont disponibles dans l'application de bureau.</p>
    } @else {
      <app-liste cle="regles-prix" titreExport="Règles de prix" i18n-titreExport="Nom du fichier exporté" [colonnes]="colonnes" [lignes]="regles()" [cleLigne]="cle">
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
    }
  `,
})
export class ReglesPrixComponent {
  protected readonly catalogue = inject(CatalogueService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly onglets: Onglet[] = [
    { id: "prix", libelle: $localize`:onglet des règles de prix|:Prix` },
    { id: "validation", libelle: $localize`:Onglet des règles de validation des devis:Validation des devis` },
  ];
  protected readonly onglet = signal("prix");
  protected readonly textes = {
    actions: (nom: string) => $localize`Actions pour ${nom}:nom:`,
  };
  protected readonly actions = Object.entries(LIBELLES_ACTION_PRIX) as [ActionPrix, string][];
  protected readonly exemples = EXEMPLES;
  protected readonly exempleCondition = EXEMPLE_CONDITION;
  protected readonly regles = signal<RegleDePrix[]>([]);
  protected readonly cle = (r: RegleDePrix) => r.id ?? 0;
  protected readonly libelleAction = (a: ActionPrix) => LIBELLES_ACTION_PRIX[a];
  protected readonly colonnes: ColonneListe<RegleDePrix>[] = [
    { id: "nom", libelle: $localize`:Colonne, règle de prix:Règle`, valeur: (r) => r.nom, masquable: false },
    { id: "action", libelle: $localize`:Colonne, action d'une règle de prix:Action`, valeur: (r) => LIBELLES_ACTION_PRIX[r.action] },
    { id: "valeur", libelle: $localize`:Colonne, valeur d'une règle de prix:Valeur`, valeur: (r) => r.expression ?? "" },
    { id: "condition", libelle: $localize`:Colonne, condition d'une règle de prix:Condition`, valeur: (r) => r.condition ?? $localize`:Règle sans condition:Toujours` },
    { id: "priorite", libelle: $localize`:Colonne:Priorité`, type: "nombre", valeur: (r) => r.priorite },
    {
      id: "actif",
      libelle: $localize`:Colonne:Statut`,
      type: "statut",
      valeur: (r) => (r.actif ? $localize`:accord avec « règle »|:Active` : $localize`:accord avec « règle »|:Inactive`),
    },
  ];

  protected readonly edition = signal(false);
  private enCours: RegleDePrix | null = null;
  protected readonly form = new FormGroup({
    nom: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    priorite: new FormControl(0, { nonNullable: true }),
    action: new FormControl<ActionPrix>("remise_pourcent", { nonNullable: true }),
    expression: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    condition: new FormControl("", { nonNullable: true }),
    actif: new FormControl(true, { nonNullable: true }),
  });
  private readonly action = toSignal(this.form.controls.action.valueChanges, { initialValue: this.form.controls.action.value });
  protected readonly aideValeur = computed(
    () =>
      `${AIDE_VALEUR[this.action()]} ${$localize`:L'exemple est une formule, à garder:Peut dépendre de la vente : ${"if(quantite >= 100, 15, 10)"}:exemple:.`}`,
  );

  constructor() {
    if (this.catalogue.disponible) void this.charger();
  }

  private async charger(): Promise<void> {
    try {
      this.regles.set(await this.catalogue.listerRegles());
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected nouvelle(): void {
    this.enCours = null;
    this.form.reset({ nom: "", priorite: 0, action: "remise_pourcent", expression: "", condition: "", actif: true });
    this.edition.set(true);
  }

  protected modifier(r: RegleDePrix): void {
    this.enCours = r;
    this.form.reset({ nom: r.nom, priorite: r.priorite, action: r.action, expression: r.expression ?? "", condition: r.condition ?? "", actif: r.actif });
    this.edition.set(true);
  }

  protected utiliser(x: (typeof EXEMPLES)[number]): void {
    this.form.patchValue({ action: x.action, condition: x.condition, expression: x.expression });
    if (!this.form.controls.nom.value.trim()) this.form.controls.nom.setValue(x.titre);
    this.form.markAsDirty();
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const v = this.form.getRawValue();
    try {
      await this.catalogue.enregistrerRegle({
        id: this.enCours?.id ?? null,
        nom: v.nom.trim(),
        priorite: Math.trunc(Number(v.priorite) || 0),
        actif: v.actif,
        // Le champ de formule vidé donne `null` (audit : l'enregistrement plantait).
        condition: v.condition?.trim() || null,
        action: v.action,
        expression: v.expression?.trim() || null,
        baremeId: this.enCours?.baremeId ?? null,
      });
      this.edition.set(false);
      this.notifications.succes($localize`:Règle de prix:Règle « ${v.nom.trim()}:nom: » enregistrée.`);
      await this.charger();
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async basculer(r: RegleDePrix): Promise<void> {
    try {
      await this.catalogue.enregistrerRegle({ ...r, actif: !r.actif });
      this.notifications.succes(
        r.actif ? $localize`:Règle de prix:Règle « ${r.nom}:nom: » désactivée.` : $localize`:Règle de prix:Règle « ${r.nom}:nom: » activée.`,
      );
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async supprimer(r: RegleDePrix): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`:Règle de prix:Supprimer la règle « ${r.nom}:nom: » ?`,
      message: $localize`:Règle de prix:Elle ne s'appliquera plus aux nouveaux prix ; les documents déjà faits gardent leurs prix.`,
      libelleConfirmer: $localize`Supprimer`,
      danger: true,
    });
    if (!ok || r.id === null) return;
    try {
      await this.catalogue.supprimerRegle(r.id);
      this.notifications.succes($localize`:Règle de prix:Règle « ${r.nom}:nom: » supprimée.`);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
