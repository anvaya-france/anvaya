import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, inject } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { versErreurApp } from "../../core/commande";
import { FournisseurResume } from "../../core/fournisseurs/fournisseur.model";
import { FournisseursService } from "../../core/fournisseurs/fournisseurs.service";
import { initiales } from "../../core/utils";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective, CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";

/** Gestion › Fournisseurs › Liste des fournisseurs. */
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
    <app-page-header title="Fournisseurs" subtitle="Négoces, scieries, quincailleries, sous-traitants…">
      <a routerLink="/fournisseurs/nouveau" class="btn btn-primary">
        <app-icon name="plus" class="size-4" />
        Nouveau fournisseur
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
      colonneDate="creeLe"
      placeholderRecherche="Nom, code, contact, ville…"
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
        Afficher les archivés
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
                <span class="ml-1.5 rounded-full bg-zinc-100 px-2 py-0.5 text-xs font-medium text-zinc-600">Archivé</span>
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
          [attr.aria-label]="'Actions pour ' + f.raisonSociale"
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
          <p class="mt-4 font-medium text-zinc-900">Aucun fournisseur pour le moment</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500">
            Ajoutez vos fournisseurs et vos sous-traitants pour préparer vos achats.
          </p>
          <a routerLink="/fournisseurs/nouveau" class="btn btn-primary mt-5">
            <app-icon name="plus" class="size-4" />
            Créer mon premier fournisseur
          </a>
        </div>
      </ng-template>
    </app-liste>

    <ng-template #menuLigne let-f>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="ouvrir" (cdkMenuItemTriggered)="ouvrir(f)">
          <app-icon name="arrow-right" class="size-4 text-zinc-400" /> Ouvrir
        </button>
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(f)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> Modifier
        </button>
        @if (f.archive) {
          <button cdkMenuItem class="menu-item" data-action="restaurer" (cdkMenuItemTriggered)="restaurer(f)">
            <app-icon name="rotate-ccw" class="size-4 text-zinc-400" /> Restaurer
          </button>
        } @else {
          <button cdkMenuItem class="menu-item" data-action="archiver" (cdkMenuItemTriggered)="archiver(f)">
            <app-icon name="archive" class="size-4 text-zinc-400" /> Archiver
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
  protected readonly colonnes: ColonneListe<FournisseurResume>[] = [
    { id: "nom", libelle: "Fournisseur", valeur: (f) => f.raisonSociale, recherche: (f) => f.contactPrincipal, masquable: false },
    { id: "code", libelle: "Code", valeur: (f) => f.code, largeur: "w-28" },
    { id: "email", libelle: "Email", valeur: (f) => f.email },
    { id: "telephone", libelle: "Téléphone", valeur: (f) => f.telephone },
    { id: "ville", libelle: "Ville", valeur: (f) => f.ville },
    { id: "categorie", libelle: "Catégorie comptable", valeur: (f) => f.categorie, visible: false },
    { id: "creeLe", libelle: "Ajouté le", type: "date", valeur: (f) => f.creeLe },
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
      titre: "Archiver ce fournisseur ?",
      message: `« ${f.raisonSociale} » n'apparaîtra plus dans la liste. Ses informations sont conservées et vous pourrez le restaurer.`,
      libelleConfirmer: "Archiver",
    });
    if (!ok) return;
    try {
      await this.service.archiver(f.id);
      this.notifications.succes(`« ${f.raisonSociale} » a été archivé.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async restaurer(f: FournisseurResume): Promise<void> {
    try {
      await this.service.restaurer(f.id);
      this.notifications.succes(`« ${f.raisonSociale} » est de nouveau actif.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
