import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, computed, inject } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { ClientResume, INFO_TYPE, TYPES_CLIENT } from "../../core/clients/client.model";
import { ClientsService } from "../../core/clients/clients.service";
import { versErreurApp } from "../../core/commande";
import { euros, villeEtPays } from "../../core/tiers/tiers.model";
import { initiales } from "../../core/utils";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective, CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";

type LigneClient = ClientResume & { initiales: string };

/** Clients › Clients. */
@Component({
  selector: "app-clients",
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
  templateUrl: "./clients.component.html",
})
export class ClientsComponent {
  protected readonly service = inject(ClientsService);
  private readonly router = inject(Router);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);

  protected readonly info = (c: LigneClient) => INFO_TYPE[c.type];

  protected readonly lignes = computed<LigneClient[]>(() =>
    this.service.clients().map((c) => ({ ...c, initiales: initiales(c.nomAffiche.replace(/^M\. et Mme /, "")) })),
  );

  protected readonly cle = (c: LigneClient) => c.id;
  protected readonly libelleActions = (c: LigneClient) => $localize`Actions pour ${c.nomAffiche}:nom:`;

  protected readonly colonnes: ColonneListe<LigneClient>[] = [
    { id: "nom", libelle: $localize`:Colonne:Nom`, valeur: (c) => c.nomAffiche, recherche: (c) => c.contactPrincipal, masquable: false },
    { id: "code", libelle: $localize`:Colonne:Code`, valeur: (c) => c.code, largeur: "w-28" },
    { id: "type", libelle: $localize`:Colonne:Type`, type: "statut", valeur: (c) => c.type, texte: (c) => INFO_TYPE[c.type].label, visible: false },
    { id: "contact", libelle: $localize`:Colonne:Contact principal`, valeur: (c) => c.contactPrincipal, visible: false },
    { id: "email", libelle: $localize`:Colonne:Email`, valeur: (c) => c.email },
    { id: "telephone", libelle: $localize`:Colonne:Téléphone`, valeur: (c) => c.telephone },
    // Hors de France, le pays suit la ville (« București, Roumanie »).
    { id: "ville", libelle: $localize`:Colonne:Ville`, valeur: (c) => villeEtPays(c.ville, c.pays) },
    { id: "categorie", libelle: $localize`:Colonne:Catégorie comptable`, valeur: (c) => c.categorie, visible: false },
    { id: "commercial", libelle: $localize`:commercial (personne)|Colonne:Commercial`, valeur: (c) => c.commercial, visible: false },
    { id: "encoursMax", libelle: $localize`:Colonne:Plafond d'encours`, valeur: (c) => (c.encoursMax === null ? null : euros(c.encoursMax)), visible: false },
    { id: "creeLe", libelle: $localize`:Colonne:Ajouté le`, type: "date", valeur: (c) => c.creeLe },
  ];

  protected readonly filtres: FiltreRapide<LigneClient>[] = [
    { id: "tous", libelle: $localize`:accord avec « client »|Filtre de liste:Tous`, filtre: () => true },
    ...TYPES_CLIENT.map((t) => ({ id: t.valeur, libelle: t.labelPluriel, filtre: (c: LigneClient) => c.type === t.valeur })),
  ];

  constructor() {
    void this.service.charger();
  }

  protected async archiver(c: LigneClient): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Archiver ce client ?`,
      message: $localize`« ${c.nomAffiche}:nom: » n'apparaîtra plus dans la liste. Ses informations sont conservées et vous pourrez le restaurer à tout moment.`,
      libelleConfirmer: $localize`:Bouton de confirmation:Archiver`,
    });
    if (!ok) return;
    try {
      await this.service.archiver(c.id);
      this.notifications.succes($localize`:accord avec « client »|:« ${c.nomAffiche}:nom: » a été archivé.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async restaurer(c: LigneClient): Promise<void> {
    try {
      await this.service.restaurer(c.id);
      this.notifications.succes($localize`:accord avec « client »|:« ${c.nomAffiche}:nom: » est de nouveau actif.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected ouvrir(c: LigneClient): void {
    void this.router.navigate(["/clients", c.id]);
  }

  protected modifier(c: LigneClient): void {
    void this.router.navigate(["/clients", c.id, "modifier"]);
  }

  protected afficherArchives(afficher: boolean): void {
    void this.service.charger(afficher);
  }
}
