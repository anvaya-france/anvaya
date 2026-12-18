import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";

import { versErreurApp } from "../../core/commande";
import { ouvrirLien } from "../../core/externe";
import { ReferentielsService } from "../../core/tiers/referentiels.service";
import { ContactResume, TypeTiers, libelleCivilite } from "../../core/tiers/tiers.model";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective, CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";

const TEXTES: Record<
  TypeTiers,
  { titre: string; sousTitre: string; proprietaire: string; ouvrirFiche: string; route: string; vide: string }
> = {
  client: {
    titre: $localize`Contacts`,
    sousTitre: $localize`Les personnes à contacter chez vos clients (entreprises, collectivités, associations, copropriétés).`,
    proprietaire: $localize`:Colonne:Client`,
    ouvrirFiche: $localize`Ouvrir la fiche client`,
    route: "/clients",
    vide: $localize`Les contacts s'ajoutent depuis la fiche d'un client professionnel.`,
  },
  fournisseur: {
    titre: $localize`Contacts fournisseurs`,
    sousTitre: $localize`Les personnes à contacter chez vos fournisseurs.`,
    proprietaire: $localize`:Colonne:Fournisseur`,
    ouvrirFiche: $localize`Ouvrir la fiche fournisseur`,
    route: "/fournisseurs",
    vide: $localize`Les contacts s'ajoutent depuis la fiche d'un fournisseur.`,
  },
};

/** Clients › Contacts / Achats › Contacts fournisseurs (route data `tiers`). */
@Component({
  selector: "app-contacts",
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
    <app-page-header [title]="textes.titre" [subtitle]="textes.sousTitre" />

    @if (erreur(); as message) {
      <div class="mb-4 flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">
        <app-icon name="alert-circle" class="size-5 text-amber-600" />
        <p>{{ message }}</p>
      </div>
    }

    <app-liste
      [cle]="'contacts-' + tiers"
      [titreExport]="textes.titre"
      placeholderRecherche="Nom, société, fonction, email…"
      i18n-placeholderRecherche
      [colonnes]="colonnes"
      [lignes]="contacts()"
      [cleLigne]="cle"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <label barre class="inline-flex cursor-pointer items-center gap-2 px-1 text-sm text-zinc-600">
        <input
          type="checkbox"
          class="size-4 accent-brand-600"
          data-contacts="archives"
          [checked]="inclureArchives()"
          (change)="inclureArchives.set($any($event.target).checked); charger()"
        />
        <ng-container i18n>Inclure les fiches archivées</ng-container>
      </label>

      <ng-template appCellule="nom" let-c>
        <p class="font-medium text-zinc-900">
          {{ nom(c) }}
          @if (c.principal) {
            <span class="ml-1.5 rounded-full bg-brand-100 px-2 py-0.5 text-xs font-medium text-brand-800" i18n="Badge du contact principal">Principal</span>
          }
        </p>
      </ng-template>
      <ng-template appCellule="proprietaire" let-c>
        <a
          [routerLink]="[textes.route, c.proprietaireId]"
          [queryParams]="{ onglet: 'contacts' }"
          class="text-zinc-700 hover:text-brand-700 hover:underline"
          [class.opacity-60]="c.proprietaireArchive"
          data-contact-proprietaire
          (click)="$event.stopPropagation()"
          >{{ c.proprietaireNom }}</a
        >
        <span class="ml-1 font-mono text-xs text-zinc-400">{{ c.proprietaireCode }}</span>
      </ng-template>

      <ng-template appActionsLigne let-c>
        <button
          type="button"
          class="btn-icon"
          [attr.aria-label]="libelleActions(c)"
          [cdkMenuTriggerFor]="menu"
          [cdkMenuTriggerData]="{ $implicit: c }"
        >
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>

      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <app-icon name="users" class="size-6 text-zinc-400" />
          <p class="mt-3 font-medium text-zinc-900" i18n>Aucun contact</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500">{{ textes.vide }}</p>
        </div>
      </ng-template>
    </app-liste>

    <ng-template #menu let-c>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="ouvrir" (cdkMenuItemTriggered)="ouvrir(c)">
          <app-icon name="arrow-right" class="size-4 text-zinc-400" /> {{ textes.ouvrirFiche }}
        </button>
        @if (c.email) {
          <button cdkMenuItem class="menu-item" data-action="email" (cdkMenuItemTriggered)="envoyerEmail(c)">
            <app-icon name="mail" class="size-4 text-zinc-400" />&ngsp;<ng-container i18n>Envoyer un email</ng-container>
          </button>
        }
      </div>
    </ng-template>
  `,
})
export class ContactsComponent {
  private readonly referentiels = inject(ReferentielsService);
  private readonly router = inject(Router);

  protected readonly tiers: TypeTiers = inject(ActivatedRoute).snapshot.data["tiers"] ?? "client";
  protected readonly textes = TEXTES[this.tiers];

  protected readonly contacts = signal<ContactResume[]>([]);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly inclureArchives = signal(false);

  protected readonly nom = (c: ContactResume) => [libelleCivilite(c.civilite), c.prenom, c.nom].filter(Boolean).join(" ");
  protected readonly libelleActions = (c: ContactResume) => $localize`Actions pour ${this.nom(c)}:nom:`;
  protected readonly cle = (c: ContactResume) => c.id;
  protected readonly colonnes: ColonneListe<ContactResume>[] = [
    { id: "nom", libelle: $localize`:Colonne:Nom`, valeur: (c) => [c.nom, c.prenom].filter(Boolean).join(" "), recherche: (c) => c.prenom, masquable: false },
    { id: "proprietaire", libelle: this.textes.proprietaire, valeur: (c) => c.proprietaireNom, recherche: (c) => c.proprietaireCode },
    { id: "fonction", libelle: $localize`:Colonne:Fonction`, valeur: (c) => c.fonction },
    { id: "service", libelle: $localize`:Colonne:Service`, valeur: (c) => c.service, visible: false },
    { id: "email", libelle: $localize`:Colonne:Email`, valeur: (c) => c.email },
    { id: "telephone", libelle: $localize`:Colonne:Téléphone`, valeur: (c) => c.telephone },
    { id: "mobile", libelle: $localize`:Colonne:Mobile`, valeur: (c) => c.mobile },
  ];


  constructor() {
    void this.charger();
  }

  protected async charger(): Promise<void> {
    if (!this.referentiels.disponible) return;
    this.chargement.set(true);
    try {
      this.contacts.set(await this.referentiels.listerContacts(this.tiers, this.inclureArchives()));
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected ouvrir(c: ContactResume): void {
    void this.router.navigate([this.textes.route, c.proprietaireId], { queryParams: { onglet: "contacts" } });
  }

  protected envoyerEmail(c: ContactResume): void {
    if (c.email) void ouvrirLien(`mailto:${c.email}`);
  }
}
