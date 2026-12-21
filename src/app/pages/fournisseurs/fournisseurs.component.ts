import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, inject } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { versErreurApp } from "../../core/commande";
import { FournisseurResume } from "../../core/fournisseurs/fournisseur.model";
import { FournisseursService } from "../../core/fournisseurs/fournisseurs.service";
import { villeEtPays } from "../../core/tiers/tiers.model";
import { initiales } from "../../core/utils";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective, CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";

/** Achats › Fournisseurs. */
@Component({
  selector: "app-fournisseurs",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    RouterLink,
    CdkMenu,
    CdkMenuItem,
    CdkMenuTrigger,
    IconComponent,
    PageHeaderComponent,
    ListeComponent,
    CelluleDirective,
    ActionsLigneDirective,
    ListeVideDirective,
  ],
  template: `
    <app-page-header title="Fournisseurs" i18n-title="Titre de page" subtitle="Négoces, scieries, quincailleries, sous-traitants…" i18n-subtitle>
      <a routerLink="/fournisseurs/nouveau" class="btn btn-primary">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n>Nouveau fournisseur</ng-container>
      </a>
    </app-page-header>

    @if (service.erreur(); as message) {
      <div class="mb-4 flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">
        <app-icon name="alert-circle" class="size-5 text-amber-600" />
        <p>{{ message }}</p>
      </div>
    }

    <app-liste
      cle="fournisseurs"
      titreExport="Fournisseurs"
      i18n-titreExport="Titre de l'export"
      colonneDate="creeLe"
      placeholderRecherche="Nom, code, contact, ville…"
      i18n-placeholderRecherche
      [colonnes]="colonnes"
      [lignes]="service.fournisseurs()"
      [cleLigne]="cle"
      [chargement]="service.chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <label barre class="inline-flex cursor-pointer items-center gap-2 px-1 text-sm text-zinc-600">
        <input
          type="checkbox"
          class="size-4 accent-brand-600"
          data-fournisseurs="archives"
          [checked]="service.inclureArchives()"
          (change)="service.charger($any($event.target).checked)"
        />
        <ng-container i18n="accord avec « fournisseur »|Case à cocher de la liste">Afficher les archivés</ng-container>
      </label>

      <ng-template appCellule="nom" let-f>
        <div class="flex items-center gap-3" [class]="f.archive ? 'opacity-60' : ''">
          <span class="flex size-9 shrink-0 items-center justify-center rounded-full bg-amber-100 text-xs font-semibold text-amber-800">
            {{ initiales(f.raisonSociale) }}
          </span>
          <div>
            <p class="font-medium text-zinc-900"><a
                [routerLink]="['/fournisseurs', f.id]"
                class="hover:text-brand-700 hover:underline"
                (click)="$event.stopPropagation()"
              >{{ f.raisonSociale }}</a>
              @if (f.archive) {
                <span class="ml-1.5 rounded-full bg-zinc-100 px-2 py-0.5 text-xs font-medium text-zinc-600" i18n="accord avec « fournisseur »|Fournisseur archivé">Archivé</span>
              }
            </p>
            @if (f.contactPrincipal) {
              <p class="text-xs text-zinc-500">{{ f.contactPrincipal }}</p>
            }
          </div>
        </div>
      </ng-template>

      <ng-template appActionsLigne let-f>
        <button
          type="button"
          class="btn-icon"
          [attr.aria-label]="actionsPour(f.raisonSociale)"
          [cdkMenuTriggerFor]="menuLigne"
          [cdkMenuTriggerData]="{ $implicit: f }"
        >
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>

      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="truck" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900" i18n>Aucun fournisseur pour le moment</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500" i18n>
            Ajoutez vos fournisseurs et vos sous-traitants pour préparer vos achats.
          </p>
          <a routerLink="/fournisseurs/nouveau" class="btn btn-primary mt-5">
            <app-icon name="plus" class="size-4" />
            <ng-container i18n>Créer mon premier fournisseur</ng-container>
          </a>
        </div>
      </ng-template>
    </app-liste>

    <ng-template #menuLigne let-f>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="ouvrir" (cdkMenuItemTriggered)="ouvrir(f)">
          <app-icon name="arrow-right" class="size-4 text-zinc-400" /> <ng-container i18n="Entrée de menu">Ouvrir</ng-container>
        </button>
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(f)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> <ng-container i18n="Entrée de menu">Modifier</ng-container>
        </button>
        @if (f.archive) {
          <button cdkMenuItem class="menu-item" data-action="restaurer" (cdkMenuItemTriggered)="restaurer(f)">
            <app-icon name="rotate-ccw" class="size-4 text-zinc-400" /> <ng-container i18n="Entrée de menu qui sort une fiche des archives">Restaurer</ng-container>
          </button>
        } @else {
          <button cdkMenuItem class="menu-item" data-action="archiver" (cdkMenuItemTriggered)="archiver(f)">
            <app-icon name="archive" class="size-4 text-zinc-400" /> <ng-container i18n="Entrée de menu">Archiver</ng-container>
          </button>
        }
      </div>
    </ng-template>
  `,
})
export class FournisseursComponent {
  protected readonly service = inject(FournisseursService);
  private readonly router = inject(Router);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);

  protected readonly initiales = initiales;
  protected readonly cle = (f: FournisseurResume) => f.id;
  protected readonly actionsPour = (nom: string) => $localize`:Bouton du menu d'une ligne:Actions pour ${nom}:nom:`;
  protected readonly colonnes: ColonneListe<FournisseurResume>[] = [
    { id: "nom", libelle: $localize`:Colonne:Fournisseur`, valeur: (f) => f.raisonSociale, recherche: (f) => f.contactPrincipal, masquable: false },
    { id: "code", libelle: $localize`:Colonne:Code`, valeur: (f) => f.code, largeur: "w-28" },
    { id: "email", libelle: $localize`:Colonne:Email`, valeur: (f) => f.email },
    { id: "telephone", libelle: $localize`:Colonne:Téléphone`, valeur: (f) => f.telephone },
    // Hors de France, le pays suit la ville (« Hambourg, Allemagne »).
    { id: "ville", libelle: $localize`:Colonne:Ville`, valeur: (f) => villeEtPays(f.ville, f.pays) },
    { id: "categorie", libelle: $localize`:Colonne:Catégorie comptable`, valeur: (f) => f.categorie, visible: false },
    { id: "creeLe", libelle: $localize`:accord avec « fournisseur »|Colonne, date de création:Ajouté le`, type: "date", valeur: (f) => f.creeLe },
  ];

  constructor() {
    void this.service.charger();
  }

  protected ouvrir(f: FournisseurResume): void {
    void this.router.navigate(["/fournisseurs", f.id]);
  }

  protected modifier(f: FournisseurResume): void {
    void this.router.navigate(["/fournisseurs", f.id, "modifier"]);
  }

  protected async archiver(f: FournisseurResume): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Archiver ce fournisseur ?`,
      message: $localize`« ${f.raisonSociale}:nom: » n'apparaîtra plus dans la liste. Ses informations sont conservées et vous pourrez le restaurer.`,
      libelleConfirmer: $localize`:Bouton:Archiver`,
    });
    if (!ok) return;
    try {
      await this.service.archiver(f.id);
      this.notifications.succes($localize`:accord avec « fournisseur »|Fournisseur archivé:« ${f.raisonSociale}:nom: » a été archivé.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async restaurer(f: FournisseurResume): Promise<void> {
    try {
      await this.service.restaurer(f.id);
      this.notifications.succes($localize`:accord avec « fournisseur »|Fournisseur restauré:« ${f.raisonSociale}:nom: » est de nouveau actif.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
