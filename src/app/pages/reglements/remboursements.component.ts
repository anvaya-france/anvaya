import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { RemboursementResume } from "../../core/reglements/reglements.model";
import { ReglementsService } from "../../core/reglements/reglements.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";

/**
 * Trésorerie › Remboursements (OpenConcerto `customer.credit.check.list`) : les
 * remboursements faits aux clients sur leurs crédits (avoirs, trop-perçus), par chèque,
 * virement ou espèces.
 */
@Component({
  selector: "app-remboursements",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, CdkMenu, CdkMenuItem, CdkMenuTrigger, IconComponent, PageHeaderComponent, ListeComponent, ActionsLigneDirective, ListeVideDirective],
  template: `
    <app-page-header title="Remboursements" subtitle="Ce qui a été rendu aux clients sur leurs avoirs et trop-perçus.">
      <a routerLink="/remboursements/a-faire" class="btn btn-primary" data-liste="nouveau">
        <app-icon name="plus" class="size-4" />
        Rembourser un crédit
      </a>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <app-liste
      cle="remboursements"
      titreExport="Remboursements"
      colonneDate="date"
      placeholderRecherche="Numéro, client, avoir…"
      [colonnes]="colonnes"
      [lignes]="remboursements()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
    >
      <ng-template appActionsLigne let-r>
        @if (r.modifiable) {
          <button type="button" class="btn-icon" [attr.aria-label]="'Actions pour ' + r.numero" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: r }">
            <app-icon name="more-horizontal" class="size-5" />
          </button>
        }
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="rotate-ccw" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900">Aucun remboursement</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500">Un avoir non imputé ou un trop-perçu peut être rendu au client depuis « Rembourser un crédit ».</p>
        </div>
      </ng-template>
    </app-liste>

    <ng-template #menu let-r>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item text-rose-700" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(r)">
          <app-icon name="trash" class="size-4 text-rose-400" /> Supprimer
        </button>
      </div>
    </ng-template>
  `,
})
export class RemboursementsComponent {
  private readonly service = inject(ReglementsService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly remboursements = signal<RemboursementResume[]>([]);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly cle = (r: RemboursementResume) => r.id;

  protected readonly colonnes: ColonneListe<RemboursementResume>[] = [
    { id: "date", libelle: "Date", type: "date", valeur: (r) => r.date, largeur: "w-28" },
    { id: "numero", libelle: "Numéro", valeur: (r) => r.numero, masquable: false, largeur: "w-36" },
    { id: "client", libelle: "Client", valeur: (r) => r.clientNom, recherche: (r) => r.clientCode, masquable: false },
    { id: "credits", libelle: "Crédits remboursés", valeur: (r) => r.credits.join(", ") },
    { id: "moyen", libelle: "Moyen", type: "statut", valeur: (r) => r.moyenLibelle, largeur: "w-32" },
    { id: "reference", libelle: "Référence", valeur: (r) => r.reference, largeur: "w-32" },
    { id: "banque", libelle: "Banque", valeur: (r) => r.banque, visible: false },
    { id: "montant", libelle: "Montant", type: "montant", valeur: (r) => euros(r.montant), total: true, largeur: "w-32" },
  ];

  protected readonly filtres: FiltreRapide<RemboursementResume>[] = [
    { id: "tous", libelle: "Tous", filtre: () => true },
    { id: "cheques", libelle: "Chèques d'avoir", filtre: (r) => r.moyen === "cheque" },
    { id: "virements", libelle: "Virements", filtre: (r) => r.moyen === "virement" },
  ];

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    this.chargement.set(true);
    try {
      this.remboursements.set(await this.service.listerRemboursements());
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected async supprimer(r: RemboursementResume): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: `Supprimer le remboursement ${r.numero} ?`,
      message: `Le crédit de ${r.clientNom} redevient libre. Son numéro ne sera pas réattribué.`,
      libelleConfirmer: "Supprimer",
      danger: true,
    });
    if (!ok) return;
    try {
      await this.service.supprimerRemboursement(r.id);
      this.notifications.succes(`Remboursement ${r.numero} supprimé.`);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
