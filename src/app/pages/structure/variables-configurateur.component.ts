import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { VariableConfigurateur } from "../../core/configurateur/admin.model";
import { ConfigurateurAdminService } from "../../core/configurateur/admin.service";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { versErreurApp } from "../../core/commande";
import { ChampExpressionComponent } from "../../shared/expressions/champ-expression";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective, CelluleDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ChampComponent } from "../../shared/ui/champ";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { AvecModificationsNonEnregistrees } from "../../shared/ui/garde-modifications";
import { appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { NotificationService } from "../../shared/ui/notifications";

const TYPES: [VariableConfigurateur["type"], string][] = [
  ["nombre", "Nombre"],
  ["texte", "Texte"],
  ["booleen", "Oui / non"],
  ["date", "Date"],
];

/** Bibliothèque › Configurateur › Variables (étape C6b) : valeurs données par les réponses, les articles ou une formule. */
@Component({
  selector: "app-variables-configurateur",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    ReactiveFormsModule,
    CdkMenu,
    CdkMenuItem,
    CdkMenuTrigger,
    IconComponent,
    ListeComponent,
    ActionsLigneDirective,
    CelluleDirective,
    PageHeaderComponent,
    ChampComponent,
    ChampExpressionComponent,
  ],
  template: `
    <app-page-header
      title="Variables du configurateur"
      subtitle="Valeurs lues dans les formules (épaisseur, coefficient…) : données par la réponse choisie, par l'article, par une formule ou par défaut. Les variables « dessin_ » pilotent le dessin."
    >
      <button type="button" class="btn btn-primary" data-variable="nouvelle" (click)="nouvelle()">
        <app-icon name="plus" class="size-4" />
        Nouvelle variable
      </button>
    </app-page-header>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-variable="formulaire">
        <app-champ class="sm:col-span-2" libelle="Code" requis aide="Minuscules, chiffres et _ (ex. epaisseur_dormant).">
          <input id="var-code" class="input font-mono" formControlName="code" autocomplete="off" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Type">
          <select id="var-type" class="input" formControlName="type">
            @for (t of types; track t[0]) {
              <option [value]="t[0]">{{ t[1] }}</option>
            }
          </select>
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Unité">
          <select id="var-unite" class="input" formControlName="uniteId">
            <option [ngValue]="null">-</option>
            @for (u of catalogue.unitesActives(); track u.id) {
              <option [ngValue]="u.id">{{ u.code }} - {{ u.libelle }}</option>
            }
          </select>
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Valeur par défaut">
          <input id="var-defaut" class="input" formControlName="valeurDefaut" />
        </app-champ>
        <app-champ class="sm:col-span-4" libelle="Formule" aide="Vide : la valeur vient des réponses, de l'article ou de la valeur par défaut.">
          <app-champ-expression formControlName="expression" usage="valeur" [lignes]="1" cle="var-expression" libelleAccessible="Formule de la variable" />
        </app-champ>
        <app-champ class="sm:col-span-6" libelle="Description">
          <input id="var-description" class="input" formControlName="description" />
        </app-champ>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary" data-variable="enregistrer">Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)">Annuler</button>
        </div>
      </form>
    }

    <app-liste cle="variables-configurateur" titreExport="Variables du configurateur" [colonnes]="colonnes" [lignes]="variables()" [cleLigne]="cle">
      <ng-template appCellule="code" let-v>
        <span class="font-mono text-sm">{{ v.code }}</span>
        @if (v.dessin) {
          <span class="ml-1.5 rounded-full bg-sky-50 px-2 py-0.5 text-xs text-sky-700 ring-1 ring-sky-200" data-variable-dessin>Dessin</span>
        }
      </ng-template>
      <ng-template appActionsLigne let-v>
        <button type="button" class="btn-icon" [attr.aria-label]="'Actions pour ' + v.code" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: v }">
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>
    </app-liste>
    <ng-template #menu let-v>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(v)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> Modifier
        </button>
        <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(v)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> Supprimer
        </button>
      </div>
    </ng-template>
  `,
})
export class VariablesConfigurateurComponent implements AvecModificationsNonEnregistrees {
  private readonly service = inject(ConfigurateurAdminService);
  protected readonly catalogue = inject(CatalogueService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);

  protected readonly types = TYPES;
  protected readonly variables = signal<VariableConfigurateur[]>([]);
  protected readonly edition = signal(false);
  private enCours: number | null = null;
  protected readonly cle = (v: VariableConfigurateur) => v.id ?? 0;
  protected readonly colonnes: ColonneListe<VariableConfigurateur>[] = [
    { id: "code", libelle: "Code", valeur: (v) => v.code, masquable: false },
    { id: "type", libelle: "Type", valeur: (v) => TYPES.find((t) => t[0] === v.type)?.[1] ?? v.type },
    { id: "valeur", libelle: "Valeur", valeur: (v) => v.expression ?? v.valeurDefaut },
    { id: "description", libelle: "Description", valeur: (v) => v.description },
    { id: "reponses", libelle: "Réponses", type: "nombre", valeur: (v) => v.reponses || null },
    { id: "formules", libelle: "Formules", type: "nombre", valeur: (v) => v.formules || null },
  ];
  protected readonly form = new FormGroup({
    code: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    type: new FormControl<VariableConfigurateur["type"]>("nombre", { nonNullable: true }),
    uniteId: new FormControl<number | null>(null),
    valeurDefaut: new FormControl("", { nonNullable: true }),
    expression: new FormControl("", { nonNullable: true }),
    description: new FormControl("", { nonNullable: true }),
  });

  constructor() {
    if (this.catalogue.disponible) void this.catalogue.chargerReferentiels();
    void this.charger();
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) return;
    this.variables.set(await this.service.listerVariables());
  }

  protected async nouvelle(): Promise<void> {
    // Comme « Modifier » : la saisie en cours ne se perd pas sans prévenir (audit).
    if (this.modificationsNonEnregistrees() && !(await this.abandonner())) return;
    this.enCours = null;
    this.form.reset({ type: "nombre" });
    this.edition.set(true);
  }

  private abandonner(): Promise<boolean> {
    return this.confirmation.confirmer({
      titre: "Abandonner la modification en cours ?",
      message: "La variable que vous modifiez n'est pas enregistrée.",
      libelleConfirmer: "Abandonner",
      libelleAnnuler: "Continuer la saisie",
      danger: true,
    });
  }

  /** Une variable en cours de modification (audit : quitter la page la perdait). */
  modificationsNonEnregistrees(): boolean {
    return this.edition() && this.form.dirty;
  }

  protected async modifier(v: VariableConfigurateur): Promise<void> {
    // « Modifier » une autre ligne remplaçait la saisie en cours sans prévenir (audit).
    if (this.modificationsNonEnregistrees() && v.id !== this.enCours && !(await this.abandonner())) return;
    this.enCours = v.id;
    this.form.reset({
      code: v.code,
      type: v.type,
      uniteId: v.uniteId,
      valeurDefaut: v.valeurDefaut ?? "",
      expression: v.expression ?? "",
      description: v.description ?? "",
    });
    this.edition.set(true);
  }

  protected async enregistrer(): Promise<void> {
    effacerErreursServeur(this.form);
    if (this.form.invalid) {
      this.form.markAllAsTouched();
      return;
    }
    const v = this.form.getRawValue();
    // Le champ de formule vidé donne `null` (audit : l'enregistrement plantait).
    const texte = (t: string | null | undefined) => t?.trim() || null;
    try {
      await this.service.enregistrerVariable({
        id: this.enCours,
        code: v.code.trim(),
        type: v.type,
        uniteId: v.uniteId,
        valeurDefaut: texte(v.valeurDefaut),
        expression: texte(v.expression),
        description: texte(v.description),
      });
      this.notifications.succes(`Variable « ${v.code.trim()} » enregistrée.`);
      this.edition.set(false);
      await this.charger();
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async supprimer(v: VariableConfigurateur): Promise<void> {
    const ok = await this.confirmation.confirmer({ titre: `Supprimer la variable « ${v.code} » ?`, message: "Elle n'est utilisée par aucune formule ni réponse.", libelleConfirmer: "Supprimer", danger: true });
    if (!ok || v.id === null) return;
    try {
      await this.service.supprimerVariable(v.id);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
