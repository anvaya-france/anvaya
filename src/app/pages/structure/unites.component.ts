import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { CODES_UNECE, Grandeur, LIBELLES_GRANDEUR, Unite } from "../../core/catalogue/catalogue.model";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { versErreurApp } from "../../core/commande";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ChampComponent } from "../../shared/ui/champ";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { NotificationService } from "../../shared/ui/notifications";

/** Bibliothèque › Référentiel › Unités de vente. */
@Component({
  selector: "app-unites",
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
  ],
  template: `
    <app-page-header
      title="Unités de vente"
      i18n-title="Titre de la page"
      subtitle="Unités des articles : pièce, mètre linéaire, m², m³, heure, forfait…"
      i18n-subtitle="Sous-titre de la page"
    >
      <button type="button" class="btn btn-primary" data-unite="nouvelle" (click)="nouvelle()">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n>Nouvelle unité</ng-container>
      </button>
    </app-page-header>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-unite="formulaire">
        <app-champ class="sm:col-span-1" libelle="Code" i18n-libelle="Code d'une unité" requis>
          <input id="unite-code" class="input" formControlName="code" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Libellé" i18n-libelle requis>
          <input id="unite-libelle" class="input" formControlName="libelle" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Grandeur" i18n-libelle="Grandeur physique mesurée par l'unité (longueur, surface…)">
          <select id="unite-grandeur" class="input" formControlName="grandeur">
            @for (g of grandeurs; track g) {
              <option [value]="g">{{ libellesGrandeur[g] }}</option>
            }
          </select>
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Code UN/ECE"
          i18n-libelle
          aide="Pour la facture électronique : C62 unité, HUR heure, MTK m², LS forfait…"
          i18n-aide="Les codes C62, HUR, MTK, LS sont des codes standard, à garder"
        >
          <input id="unite-code-cefact" class="input uppercase" formControlName="codeCefact" list="codes-unece" autocomplete="off" />
          <datalist id="codes-unece">
            @for (c of codesUnece; track c[0]) {
              <option [value]="c[0]">{{ c[1] }}</option>
            }
          </datalist>
        </app-champ>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-6">
          <input type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          <ng-container i18n>Unité active</ng-container>
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary" i18n>Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)" i18n="bouton annuler|">Annuler</button>
        </div>
      </form>
    }

    <app-liste cle="unites" titreExport="Unités de vente" i18n-titreExport="Nom du fichier exporté" [colonnes]="colonnes" [lignes]="service.unites()" [cleLigne]="cle">
      <ng-template appActionsLigne let-u>
        <button type="button" class="btn-icon" [attr.aria-label]="textes.actions(u.code)" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: u }">
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>
    </app-liste>

    <ng-template #menu let-u>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(u)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> <ng-container i18n>Modifier</ng-container>
        </button>
        <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(u)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> <ng-container i18n>Supprimer</ng-container>
        </button>
      </div>
    </ng-template>
  `,
})
export class UnitesComponent {
  protected readonly service = inject(CatalogueService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly textes = {
    actions: (code: string) => $localize`Actions pour ${code}:code:`,
  };
  protected readonly grandeurs = Object.keys(LIBELLES_GRANDEUR) as Grandeur[];
  protected readonly libellesGrandeur = LIBELLES_GRANDEUR;
  protected readonly codesUnece = CODES_UNECE;
  protected readonly cle = (u: Unite) => u.id ?? 0;
  protected readonly colonnes: ColonneListe<Unite>[] = [
    { id: "code", libelle: $localize`:Colonne:Code`, valeur: (u) => u.code, masquable: false },
    { id: "libelle", libelle: $localize`:Colonne:Libellé`, valeur: (u) => u.libelle },
    { id: "grandeur", libelle: $localize`:Colonne, grandeur physique de l'unité:Grandeur`, valeur: (u) => LIBELLES_GRANDEUR[u.grandeur] },
    { id: "codeCefact", libelle: $localize`:Colonne:Code UN/ECE`, valeur: (u) => u.codeCefact ?? "" },
    { id: "articles", libelle: $localize`:Colonne, nombre d'articles:Articles`, type: "nombre", valeur: (u) => u.articles },
    {
      id: "actif",
      libelle: $localize`:Colonne:Statut`,
      type: "statut",
      valeur: (u) => (u.actif ? $localize`:accord avec « unité »|:Active` : $localize`:accord avec « unité »|:Inactive`),
    },
  ];

  protected readonly edition = signal(false);
  private enCours: number | null = null;
  protected readonly form = new FormGroup({
    code: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    libelle: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    grandeur: new FormControl<Grandeur>("piece", { nonNullable: true }),
    codeCefact: new FormControl("", { nonNullable: true }),
    actif: new FormControl(true, { nonNullable: true }),
  });

  constructor() {
    if (this.service.disponible) void this.service.chargerReferentiels();
  }

  protected nouvelle(): void {
    this.enCours = null;
    this.form.reset({ code: "", libelle: "", grandeur: "piece", codeCefact: "", actif: true });
    this.edition.set(true);
  }

  protected modifier(u: Unite): void {
    this.enCours = u.id;
    this.form.reset({ code: u.code, libelle: u.libelle, grandeur: u.grandeur, codeCefact: u.codeCefact ?? "", actif: u.actif });
    this.edition.set(true);
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const v = this.form.getRawValue();
    try {
      await this.service.enregistrerUnite({ id: this.enCours, ...v, codeCefact: v.codeCefact.trim() || null, ordre: 0, articles: 0 });
      this.edition.set(false);
      this.notifications.succes($localize`Unité « ${v.code}:code: » enregistrée.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async supprimer(u: Unite): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Supprimer cette unité ?`,
      message: $localize`L'unité « ${u.code}:code: » sera supprimée.`,
      libelleConfirmer: $localize`Supprimer`,
      danger: true,
    });
    if (!ok || u.id === null) return;
    try {
      await this.service.supprimerUnite(u.id);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
