import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { versErreurApp } from "../../core/commande";
import { Compte } from "../../core/parametres/parametres.model";
import { ParametresService } from "../../core/parametres/parametres.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective, CelluleDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ChampComponent } from "../../shared/ui/champ";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { NotificationService } from "../../shared/ui/notifications";

const CLASSES = [
  $localize`:Classe 1 du plan comptable:Capitaux`,
  $localize`:Classe 2 du plan comptable:Immobilisations`,
  $localize`:Classe 3 du plan comptable:Stocks`,
  $localize`:Classe 4 du plan comptable:Tiers`,
  $localize`:Classe 5 du plan comptable:Financiers`,
  $localize`:Classe 6 du plan comptable:Charges`,
  $localize`:classe 7 du plan comptable|Classe 7 du plan comptable:Produits`,
  $localize`:Classe 8 du plan comptable:Spéciaux`,
];

/** Comptabilité › Paramétrage › Plan comptable (PCG 2025 + comptes créés). */
@Component({
  selector: "app-plan-comptable",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    ReactiveFormsModule,
    CdkMenu,
    CdkMenuItem,
    CdkMenuTrigger,
    IconComponent,
    ListeComponent,
    CelluleDirective,
    ActionsLigneDirective,
    PageHeaderComponent,
    ChampComponent,
  ],
  template: `
    <app-page-header
      title="Plan comptable"
      i18n-title="Titre de la page"
      subtitle="Plan comptable général (version 2025) et comptes de l'entreprise."
      i18n-subtitle="Sous-titre de la page"
    >
      <button type="button" class="btn btn-primary" data-compte="nouveau" (click)="nouveau()">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n="Bouton, compte comptable">Nouveau compte</ng-container>
      </button>
    </app-page-header>

    @if (mode()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-compte="formulaire">
        <app-champ class="sm:col-span-2" libelle="Numéro"
          i18n-libelle="Numéro de compte comptable"
          requis
          [aide]="mode() === 'creer' ? textes.aideNumero : null"
        >
          <input id="compte-numero" class="input font-mono" inputmode="numeric" formControlName="numero" />
        </app-champ>
        <app-champ class="sm:col-span-4" libelle="Libellé" i18n-libelle requis>
          <input id="compte-libelle" class="input" formControlName="libelle" />
        </app-champ>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary">
            @if (mode() === "creer") {
              <ng-container i18n>Créer le compte</ng-container>
            } @else {
              <ng-container i18n="Renommer un compte comptable">Renommer</ng-container>
            }
          </button>
          <button type="button" class="btn btn-secondary" (click)="mode.set(null)" i18n="bouton annuler|">Annuler</button>
        </div>
      </form>
    }

    <app-liste
      cle="plan-comptable"
      titreExport="Plan comptable"
      i18n-titreExport="Nom du fichier exporté"
      placeholderRecherche="Numéro ou libellé…"
      i18n-placeholderRecherche="Recherche d'un compte comptable"
      [colonnes]="colonnes"
      [lignes]="service.comptes()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
    >
      <ng-template appCellule="numero" let-c>
        <span class="font-mono" [class]="c.numero.length <= 3 ? 'font-semibold text-zinc-900' : 'text-zinc-700'">{{ c.numero }}</span>
      </ng-template>
      <ng-template appCellule="libelle" let-c>
        <span [class]="c.actif ? '' : 'text-zinc-400 line-through'">{{ c.libelle }}</span>
        @if (c.origine === "utilisateur") {
          <span class="ml-2 rounded-full bg-sky-50 px-2 py-0.5 text-xs font-medium text-sky-800" i18n="accord avec « compte »|Compte créé par l'utilisateur, hors PCG">Créé</span>
        }
      </ng-template>
      <ng-template appActionsLigne let-c>
        <button type="button" class="btn-icon" [attr.aria-label]="textes.actions(c.numero)" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: c }">
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>
    </app-liste>

    <ng-template #menu let-c>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="renommer" (cdkMenuItemTriggered)="renommer(c)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> <ng-container i18n="Renommer un compte comptable">Renommer</ng-container>
        </button>
        <button cdkMenuItem class="menu-item" data-action="actif" (cdkMenuItemTriggered)="basculer(c)">
          <app-icon [name]="c.actif ? 'archive' : 'rotate-ccw'" class="size-4 text-zinc-400" />
          @if (c.actif) {
            <ng-container i18n>Désactiver</ng-container>
          } @else {
            <ng-container i18n>Réactiver</ng-container>
          }
        </button>
        @if (c.origine === "utilisateur") {
          <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(c)">
            <app-icon name="trash" class="size-4 text-zinc-400" /> <ng-container i18n>Supprimer</ng-container>
          </button>
        }
      </div>
    </ng-template>
  `,
})
export class PlanComptableComponent {
  protected readonly service = inject(ParametresService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly textes = {
    actions: (numero: string) => $localize`Actions pour ${numero}:numero:`,
    aideNumero: $localize`:51211 et 5121 sont des numéros de compte du plan comptable français:Sous un compte existant, ex. 51211 sous 5121.`,
  };
  protected readonly cle = (c: Compte) => c.numero;
  protected readonly colonnes: ColonneListe<Compte>[] = [
    { id: "numero", libelle: $localize`:Colonne, numéro de compte:Numéro`, valeur: (c) => c.numero, masquable: false, largeur: "w-32" },
    { id: "libelle", libelle: $localize`:Colonne:Libellé`, valeur: (c) => c.libelle, masquable: false },
    {
      id: "origine",
      libelle: $localize`:Colonne, origine d'un compte comptable:Origine`,
      type: "statut",
      valeur: (c) => (c.origine === "pcg" ? $localize`:Compte venu du plan comptable général:PCG 2025` : $localize`:accord avec « compte »|Compte créé par l'utilisateur, hors PCG:Créé`),
      visible: false,
    },
    {
      id: "actif",
      libelle: $localize`:Colonne:Statut`,
      type: "statut",
      valeur: (c) => (c.actif ? $localize`:accord avec « compte »|:Actif` : $localize`:accord avec « compte »|:Désactivé`),
    },
  ];
  protected readonly filtres: FiltreRapide<Compte>[] = [
    { id: "tous", libelle: $localize`:accord avec « compte »|Filtre rapide, tous les comptes:Tous`, filtre: () => true },
    ...CLASSES.map((nom, i) => ({ id: `classe-${i + 1}`, libelle: `${i + 1} · ${nom}`, filtre: (c: Compte) => c.classe === i + 1 })),
  ];

  protected readonly mode = signal<"creer" | "renommer" | null>(null);
  protected readonly form = new FormGroup({
    numero: new FormControl("", { nonNullable: true, validators: [Validators.required, Validators.pattern(/^[1-8]\d{1,11}$/)] }),
    libelle: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
  });

  constructor() {
    if (this.service.disponible) void this.service.chargerComptes();
  }

  protected nouveau(): void {
    this.form.reset({ numero: "", libelle: "" });
    this.form.controls.numero.enable();
    this.mode.set("creer");
  }

  protected renommer(c: Compte): void {
    this.form.reset({ numero: c.numero, libelle: c.libelle });
    this.form.controls.numero.disable();
    this.mode.set("renommer");
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const v = this.form.getRawValue();
    try {
      if (this.mode() === "creer") await this.service.creerCompte(v.numero, v.libelle);
      else await this.service.renommerCompte(v.numero, v.libelle);
      this.mode.set(null);
      await this.service.chargerComptes();
      this.notifications.succes($localize`:Compte comptable:Compte ${v.numero}:numero: enregistré.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async basculer(c: Compte): Promise<void> {
    try {
      await this.service.changerActifCompte(c.numero, !c.actif);
      await this.service.chargerComptes();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async supprimer(c: Compte): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`:Compte comptable:Supprimer ce compte ?`,
      message: $localize`:Compte comptable:Le compte ${c.numero}:numero: « ${c.libelle}:libelle: » sera supprimé.`,
      libelleConfirmer: $localize`Supprimer`,
      danger: true,
    });
    if (!ok) return;
    try {
      await this.service.supprimerCompte(c.numero);
      await this.service.chargerComptes();
      this.notifications.succes($localize`:Compte comptable:Compte ${c.numero}:numero: supprimé.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
