import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { PdpService } from "../../core/pdp/pdp.service";
import { FactureRecueResume, INFO_ETAT_RECUE } from "../../core/pdp/reception.model";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";

/**
 * Achats › Documents › « Factures reçues » (étape 7E, docs/facture-electronique.md « Réception ») :
 * les factures que les fournisseurs adressent à l'entreprise par la plateforme, à enregistrer en
 * factures d'achat puis à approuver, mettre en litige ou refuser.
 */
@Component({
  selector: "app-factures-recues",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header title="Factures reçues" i18n-title subtitle="Les factures de vos fournisseurs arrivées par la plateforme de facturation électronique." i18n-subtitle>
      <button type="button" class="btn btn-secondary" data-action="actualiser-recues" [disabled]="!configure() || actualisation()" (click)="actualiser()">
        <app-icon name="rotate-ccw" class="size-4" [class.animate-spin]="actualisation()" />
        <ng-container i18n="Bouton qui relit les factures reçues de la plateforme">Actualiser</ng-container>
      </button>
    </app-page-header>
    @if (configure() === false) {
      <div class="mb-4 flex flex-wrap items-center gap-3 rounded-lg border border-zinc-200 bg-zinc-50 p-4 text-sm text-zinc-700" data-recues="non-configure">
        <p class="flex-1" i18n>Super PDP n'est pas encore configuré : les factures de vos fournisseurs vous attendent sur la plateforme.</p>
        <a routerLink="/parametres/pdp" class="btn btn-secondary" i18n="Chemin de menu, libellés du menu Paramètres">Préférences › Facture électronique</a>
      </div>
    }
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <app-liste
      cle="factures-recues"
      titreExport="Factures reçues"
      i18n-titreExport
      colonneDate="date"
      placeholderRecherche="Fournisseur, numéro, SIREN…"
      i18n-placeholderRecherche
      [colonnes]="colonnes"
      [lignes]="factures()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appCellule="numero" let-f>
        <a [routerLink]="['/factures-recues', f.id]" class="font-mono text-sm font-medium text-zinc-900 hover:underline" (click)="$event.stopPropagation()">{{ f.numero }}</a>
        @if (f.avoir) {
          <span class="ml-1 text-xs text-zinc-500" i18n="avoir (document)|La facture reçue est un avoir">avoir</span>
        }
      </ng-template>
      <ng-template appCellule="fournisseur" let-f>
        <p class="text-sm text-zinc-900">{{ f.fournisseurNom }}</p>
        @if (!f.fournisseurId) {
          <p class="text-xs text-amber-700" data-recue="fournisseur-inconnu" i18n>Fournisseur à créer</p>
        }
      </ng-template>
      <ng-template appCellule="etat" let-f>
        <span class="inline-flex rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ring-inset" [class]="etat(f).badge" [attr.data-etat-recue]="f.etat">
          {{ etat(f).libelle }}
        </span>
        @if (f.documentNumero) {
          <p class="mt-0.5 text-xs text-zinc-500">{{ f.documentNumero }}</p>
        }
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="inbox" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900" i18n>Aucune facture reçue</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500" i18n>Les factures que vos fournisseurs vous adressent par la plateforme apparaissent ici.</p>
        </div>
      </ng-template>
    </app-liste>
  `,
})
export class FacturesRecuesComponent {
  private readonly pdp = inject(PdpService);
  private readonly router = inject(Router);
  private readonly notifications = inject(NotificationService);

  protected readonly factures = signal<FactureRecueResume[]>([]);
  protected readonly chargement = signal(true);
  protected readonly actualisation = signal(false);
  protected readonly configure = signal<boolean | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly cle = (f: FactureRecueResume) => f.id;
  protected readonly etat = (f: FactureRecueResume) => INFO_ETAT_RECUE[f.etat];

  protected readonly colonnes: ColonneListe<FactureRecueResume>[] = [
    { id: "date", libelle: $localize`:Colonne:Date`, type: "date", valeur: (f) => f.dateEmission, largeur: "w-28" },
    { id: "fournisseur", libelle: $localize`:Colonne:Fournisseur`, valeur: (f) => f.fournisseurNom, masquable: false },
    { id: "numero", libelle: $localize`:Colonne:Numéro`, valeur: (f) => f.numero, masquable: false, largeur: "w-40" },
    { id: "total", libelle: $localize`:Colonne:Total TTC`, type: "montant", valeur: (f) => euros(f.avoir ? -f.totalTtc : f.totalTtc), total: true, largeur: "w-32" },
    { id: "echeance", libelle: $localize`:échéance (date)|Colonne:Échéance`, type: "date", valeur: (f) => f.dateEcheance, largeur: "w-28" },
    { id: "etat", libelle: $localize`:Colonne:État`, valeur: (f) => INFO_ETAT_RECUE[f.etat].libelle, largeur: "w-40" },
    { id: "siren", libelle: $localize`:Colonne:SIREN`, valeur: (f) => f.fournisseurSiren, largeur: "w-28", visible: false },
    { id: "statut", libelle: $localize`:Colonne, dernier statut reçu de la plateforme:Dernier statut`, valeur: (f) => f.statut, visible: false },
    { id: "recue", libelle: $localize`:accord avec « facture »|Colonne, date de réception:Reçue le`, type: "date", valeur: (f) => f.recueLe.slice(0, 10), largeur: "w-28", visible: false },
  ];

  protected readonly filtres: FiltreRapide<FactureRecueResume>[] = [
    { id: "a_traiter", libelle: $localize`:Onglet de liste, factures reçues à traiter:À traiter`, filtre: (f) => f.etat === "a_traiter" },
    { id: "toutes", libelle: $localize`:accord avec « facture »|Onglet de liste qui montre toutes les factures:Toutes`, filtre: () => true },
    { id: "en_litige", libelle: $localize`:Onglet de liste, factures reçues en litige:En litige`, filtre: (f) => f.etat === "en_litige" },
    { id: "refusees", libelle: $localize`:accord avec « facture »|Onglet de liste, factures reçues refusées:Refusées`, filtre: (f) => f.etat === "refusee" },
  ];

  constructor() {
    void this.charger(true);
  }

  private async charger(synchroniser: boolean): Promise<void> {
    if (!this.pdp.disponible) {
      this.erreur.set(versErreurApp(null).message);
      this.chargement.set(false);
      return;
    }
    try {
      this.configure.set((await this.pdp.lireParametres()).configure);
      this.factures.set(await this.pdp.listerRecues());
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
    // Au plus toutes les deux minutes : les nouvelles factures arrivent sans bouton.
    if (synchroniser && (await this.pdp.synchroniserRecuesSiBesoin())) await this.charger(false);
  }

  protected async actualiser(): Promise<void> {
    this.actualisation.set(true);
    try {
      const r = await this.pdp.synchroniserRecues();
      if (r.nouvelles === 0) this.notifications.info(r.misesAJour ? $localize`Statuts mis à jour.` : $localize`Aucune nouvelle facture reçue.`);
      await this.charger(false);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.actualisation.set(false);
    }
  }

  protected ouvrir(f: FactureRecueResume): void {
    void this.router.navigate(["/factures-recues", f.id]);
  }
}
