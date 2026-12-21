import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { RemboursementResume } from "../../core/reglements/reglements.model";
import { ReglementsService } from "../../core/reglements/reglements.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective, CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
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
  imports: [RouterLink, CdkMenu, CdkMenuItem, CdkMenuTrigger, IconComponent, PageHeaderComponent, ListeComponent, ActionsLigneDirective, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header
      title="Remboursements"
      i18n-title="Titre de la page"
      subtitle="Ce qui a été rendu aux clients sur leurs avoirs et trop-perçus."
      i18n-subtitle="avoir (document)|Sous-titre de la page"
    >
      <a routerLink="/remboursements/a-faire" class="btn btn-primary" data-liste="nouveau">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n="Bouton">Rembourser un crédit</ng-container>
      </a>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <app-liste
      cle="remboursements"
      titreExport="Remboursements"
      i18n-titreExport="Titre du fichier exporté"
      colonneDate="date"
      placeholderRecherche="Numéro, client, avoir…"
      i18n-placeholderRecherche="avoir (document)|Recherche dans la liste"
      [colonnes]="colonnes"
      [lignes]="remboursements()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
    >
      <ng-template appCellule="etat" let-r>
        @if (r.annule) {
          <span class="inline-flex items-center gap-1.5 rounded-full bg-zinc-100 px-2 py-0.5 text-xs font-medium whitespace-nowrap text-zinc-700 ring-1 ring-zinc-500/20 ring-inset" [title]="r.motifAnnulation ?? ''" data-etat-remboursement="annule">
            <span class="size-1.5 rounded-full bg-zinc-400"></span>
            <ng-container i18n="accord avec « remboursement »|État d'un remboursement saisi par erreur">Annulé</ng-container>
          </span>
        }
      </ng-template>
      <ng-template appActionsLigne let-r>
        @if (r.modifiable) {
          <button type="button" class="btn-icon" [attr.aria-label]="textes.actionsPour(r.numero)" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: r }">
            <app-icon name="more-horizontal" class="size-5" />
          </button>
        }
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="rotate-ccw" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900" i18n="Liste vide">Aucun remboursement</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500" i18n="avoir (document)|Aide de la liste vide, cite le bouton « Rembourser un crédit »">Un avoir non imputé ou un trop-perçu peut être rendu au client depuis « Rembourser un crédit ».</p>
        </div>
      </ng-template>
    </app-liste>

    <ng-template #menu let-r>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item text-rose-700" data-action="annuler-remboursement" (cdkMenuItemTriggered)="annuler(r)">
          <app-icon name="x" class="size-4 text-rose-400" /> <ng-container i18n="Entrée du menu d'une ligne, annule un remboursement saisi par erreur">Annuler…</ng-container>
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

  protected readonly textes = {
    actionsPour: (numero: string) => $localize`:Libellé accessible du bouton de menu d'une ligne:Actions pour ${numero}:numero:`,
  };

  protected readonly colonnes: ColonneListe<RemboursementResume>[] = [
    { id: "date", libelle: $localize`:Colonne:Date`, type: "date", valeur: (r) => r.date, largeur: "w-28" },
    { id: "numero", libelle: $localize`:Colonne:Numéro`, valeur: (r) => r.numero, masquable: false, largeur: "w-36" },
    { id: "client", libelle: $localize`:Colonne:Client`, valeur: (r) => r.clientNom, recherche: (r) => r.clientCode, masquable: false },
    { id: "credits", libelle: $localize`:Colonne, avoirs et règlements remboursés:Crédits remboursés`, valeur: (r) => r.credits.join(", ") },
    { id: "moyen", libelle: $localize`:Colonne, moyen de paiement:Moyen`, type: "statut", valeur: (r) => r.moyenLibelle, largeur: "w-32" },
    { id: "reference", libelle: $localize`:Colonne:Référence`, valeur: (r) => r.reference, largeur: "w-32" },
    { id: "banque", libelle: $localize`:Colonne:Banque`, valeur: (r) => r.banque, visible: false },
    { id: "montant", libelle: $localize`:Colonne:Montant`, type: "montant", valeur: (r) => euros(r.montant), total: true, largeur: "w-32" },
    {
      id: "etat",
      libelle: $localize`:Colonne:État`,
      type: "statut",
      valeur: (r) => (r.annule ? "annule" : null),
      texte: (r) => (r.annule ? this.annule : ""),
      largeur: "w-28",
    },
  ];
  private readonly annule = $localize`:accord avec « remboursement »|État d'un remboursement saisi par erreur:Annulé`;

  protected readonly filtres: FiltreRapide<RemboursementResume>[] = [
    { id: "valables", libelle: $localize`:accord avec « remboursement »|Filtre, remboursements non annulés:En vigueur`, filtre: (r) => !r.annule },
    { id: "cheques", libelle: $localize`:avoir (document)|Filtre, remboursements par chèque:Chèques d'avoir`, filtre: (r) => r.moyen === "cheque" && !r.annule },
    { id: "virements", libelle: $localize`:Filtre, remboursements par virement:Virements`, filtre: (r) => r.moyen === "virement" && !r.annule },
    { id: "annules", libelle: $localize`:accord avec « remboursement »|Filtre, remboursements annulés:Annulés`, filtre: (r) => r.annule },
    { id: "tous", libelle: $localize`:accord avec « remboursement »|Filtre qui montre tous les remboursements:Tous`, filtre: () => true },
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

  protected async annuler(r: RemboursementResume): Promise<void> {
    const motif = await this.confirmation.demanderMotif({
      titre: $localize`Annuler le remboursement ${r.numero}:numero: ?`,
      message: $localize`Pour un remboursement saisi par erreur : il reste dans la liste, ne compte plus, et le crédit de ${r.clientNom}:client: redevient libre. Son numéro n'est pas réattribué.`,
      libelleConfirmer: $localize`:Bouton qui confirme l'annulation d'un remboursement:Annuler le remboursement`,
      libelleAnnuler: $localize`:Bouton qui renonce à une annulation:Garder`,
      danger: true,
      motif: { libelle: $localize`:Champ, motif de l'annulation:Motif`, placeholder: $localize`:Exemple de motif d'annulation d'un remboursement:ex. Chèque jamais envoyé` },
    });
    if (motif === null) return;
    try {
      await this.service.annulerRemboursement(r.id, motif);
      this.notifications.succes($localize`Remboursement ${r.numero}:numero: annulé : le crédit est de nouveau libre.`);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
