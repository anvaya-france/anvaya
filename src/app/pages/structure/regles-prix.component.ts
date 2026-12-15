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
  fixer_prix: "Prix unitaire HT en euros, par exemple 120 ou 85.50.",
  remise_pourcent: "Pourcentage de 0 à 100 : 10 pour 10 %.",
  remise_montant: "Montant HT en euros retiré du prix unitaire, par exemple 2.50.",
  quantite_offerte: "Nombre d'unités offertes, par exemple floor(quantite / 10) : une ligne « dont N offert(s) » à 0 €.",
};

/** Exemples proposés sous le formulaire ; « Utiliser » les recopie. */
const EXEMPLES: { titre: string; action: ActionPrix; condition: string; expression: string }[] = [
  {
    titre: "−10 % sur la quincaillerie dès 50 pièces",
    action: "remise_pourcent",
    condition: "'QUINCAILLERIE' IN article.familles AND quantite >= 50",
    expression: "10",
  },
  {
    titre: "Remise croissante selon la quantité",
    action: "remise_pourcent",
    condition: "article.code = 'VIS-INOX-550'",
    expression: "if(quantite >= 100, 15, if(quantite >= 20, 10, 0))",
  },
  {
    titre: "1 boîte offerte par 10 achetées",
    action: "quantite_offerte",
    condition: "article.code = 'VIS-INOX-550'",
    expression: "floor(quantite / 10)",
  },
  {
    titre: "Prix fixé pour les collectivités",
    action: "fixer_prix",
    condition: "client.tarif = 'Collectivités' AND article.code = 'POR-ALV-83'",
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
      subtitle="Prix : remises et prix fixés selon le client, l'article et la quantité. Validation des devis : ce qui bloque ou signale un devis avant sa finalisation."
    >
      @if (onglet() === "prix") {
        <button type="button" class="btn btn-primary" data-regle="nouvelle" (click)="nouvelle()" [disabled]="!catalogue.disponible">
          <app-icon name="plus" class="size-4" />
          Nouvelle règle
        </button>
      }
    </app-page-header>
    <app-onglets class="mb-6" libelle="Règles" [onglets]="onglets" [(actif)]="onglet" />

    @if (onglet() === "validation") {
      <div role="tabpanel" id="panneau-validation" aria-labelledby="onglet-validation">
        <app-regles-validation />
      </div>
    } @else {
    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-regle="formulaire">
        <app-champ class="sm:col-span-4" libelle="Nom de la règle" requis>
          <input id="regle-nom" class="input" formControlName="nom" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Priorité" aide="La plus haute est examinée en premier.">
          <input id="regle-priorite" type="number" step="1" class="input text-right" formControlName="priorite" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Action">
          <select id="regle-action" class="input" formControlName="action">
            @for (a of actions; track a[0]) {
              <option [value]="a[0]">{{ a[1] }}</option>
            }
          </select>
        </app-champ>
        <app-champ class="sm:col-span-4" libelle="Valeur" requis [aide]="aideValeur()">
          <app-champ-expression formControlName="expression" usage="nombre" [lignes]="1" cle="regle-expression" libelleAccessible="Valeur de la règle" placeholder="10" />
        </app-champ>
        <app-champ class="sm:col-span-6" libelle="Condition" aide="Vide : la règle s'applique à toutes les ventes. Références : quantite, client.code, client.tarif, article.code, article.famille, article.familles, article.nature.">
          <app-champ-expression formControlName="condition" usage="condition" [lignes]="2" cle="regle-condition" libelleAccessible="Condition de la règle" placeholder="article.famille = 'QUINCAILLERIE' AND quantite >= 50" />
        </app-champ>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-6">
          <input id="regle-actif" type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          Active
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary">Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)">Annuler</button>
        </div>
        <div class="rounded-lg bg-zinc-50 p-4 text-sm text-zinc-600 sm:col-span-6" data-regle="exemples">
          <p class="font-medium text-zinc-700">Exemples</p>
          <ul class="mt-2 space-y-2">
            @for (x of exemples; track x.titre) {
              <li class="flex flex-wrap items-baseline gap-x-3 gap-y-1">
                <span>{{ x.titre }} :</span>
                <code class="font-mono text-xs text-zinc-800">{{ x.condition }}</code>
                <span class="text-xs">→ {{ libelleAction(x.action) }} <code class="font-mono">{{ x.expression }}</code></span>
                <button type="button" class="text-xs font-medium text-brand-700 hover:underline" (click)="utiliser(x)">Utiliser</button>
              </li>
            }
          </ul>
          <p class="mt-3 text-xs">
            « Fixer le prix » remplace le prix de base de la vente : les promotions en %, les listes de prix et la remise du client s'y appliquent.
            Les remises sont un prix candidat de plus : le moins cher l'emporte, elles ne s'ajoutent jamais aux autres remises (mais plusieurs règles de remise se combinent).
            « Quantité offerte » ajoute sur les devis une ligne « dont N offert(s) » à 0 € sous la ligne de l'article (la première règle qui en donne).
          </p>
        </div>
      </form>
    }

    @if (!catalogue.disponible) {
      <p class="card p-6 text-sm text-zinc-500">Les règles de prix sont disponibles dans l'application de bureau.</p>
    } @else {
      <app-liste cle="regles-prix" titreExport="Règles de prix" [colonnes]="colonnes" [lignes]="regles()" [cleLigne]="cle">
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
    }
  `,
})
export class ReglesPrixComponent {
  protected readonly catalogue = inject(CatalogueService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly onglets: Onglet[] = [
    { id: "prix", libelle: "Prix" },
    { id: "validation", libelle: "Validation des devis" },
  ];
  protected readonly onglet = signal("prix");
  protected readonly actions = Object.entries(LIBELLES_ACTION_PRIX) as [ActionPrix, string][];
  protected readonly exemples = EXEMPLES;
  protected readonly regles = signal<RegleDePrix[]>([]);
  protected readonly cle = (r: RegleDePrix) => r.id ?? 0;
  protected readonly libelleAction = (a: ActionPrix) => LIBELLES_ACTION_PRIX[a];
  protected readonly colonnes: ColonneListe<RegleDePrix>[] = [
    { id: "nom", libelle: "Règle", valeur: (r) => r.nom, masquable: false },
    { id: "action", libelle: "Action", valeur: (r) => LIBELLES_ACTION_PRIX[r.action] },
    { id: "valeur", libelle: "Valeur", valeur: (r) => r.expression ?? "" },
    { id: "condition", libelle: "Condition", valeur: (r) => r.condition ?? "Toujours" },
    { id: "priorite", libelle: "Priorité", type: "nombre", valeur: (r) => r.priorite },
    { id: "actif", libelle: "Statut", type: "statut", valeur: (r) => (r.actif ? "Active" : "Inactive") },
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
  protected readonly aideValeur = computed(() => `${AIDE_VALEUR[this.action()]} Peut dépendre de la vente : if(quantite >= 100, 15, 10).`);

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
      this.notifications.succes(`Règle « ${v.nom.trim()} » enregistrée.`);
      await this.charger();
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async basculer(r: RegleDePrix): Promise<void> {
    try {
      await this.catalogue.enregistrerRegle({ ...r, actif: !r.actif });
      this.notifications.succes(`Règle « ${r.nom} » ${r.actif ? "désactivée" : "activée"}.`);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async supprimer(r: RegleDePrix): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: `Supprimer la règle « ${r.nom} » ?`,
      message: "Elle ne s'appliquera plus aux nouveaux prix ; les documents déjà faits gardent leurs prix.",
      libelleConfirmer: "Supprimer",
      danger: true,
    });
    if (!ok || r.id === null) return;
    try {
      await this.catalogue.supprimerRegle(r.id);
      this.notifications.succes(`Règle « ${r.nom} » supprimée.`);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
