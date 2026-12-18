import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { LIBELLES_CANAL, LIBELLES_STATUT_ENVOI, RelanceResume } from "../../core/relances/relances.model";
import { RelancesService } from "../../core/relances/relances.service";
import { IconComponent } from "../../shared/icon.component";
import { ApercuPdfComponent } from "../../shared/impression/apercu-pdf";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";

/** Trésorerie › Relances envoyées (OpenConcerto `customer.payment.followup.list`) : relances faites, figées. */
@Component({
  selector: "app-liste-relances",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective, ApercuPdfComponent],
  template: `
    <app-page-header
      title="Relances"
      i18n-title="Titre de la page des relances de paiement envoyées"
      subtitle="Rappels, relances et mises en demeure faites, par lettre, email ou téléphone."
      i18n-subtitle
    >
      <a routerLink="/relances/a-faire" class="btn btn-primary" data-liste="nouveau">
        <app-icon name="send" class="size-4" />
        <ng-container i18n="Bouton vers les relances de paiement à préparer">Relances à faire</ng-container>
      </a>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <app-liste
      cle="relances"
      titreExport="Relances"
      i18n-titreExport="Titre du fichier exporté"
      colonneDate="date"
      placeholderRecherche="Numéro, client, facture…"
      i18n-placeholderRecherche
      [colonnes]="colonnes"
      [lignes]="relances()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appCellule="numero" let-r>
        <span class="font-mono text-sm font-medium text-zinc-900" data-relance-numero>{{ r.numero }}</span>
      </ng-template>
      <ng-template appCellule="client" let-r>
        <a [routerLink]="['/clients', r.clientId]" class="font-medium text-zinc-900 hover:underline" (click)="$event.stopPropagation()">{{ r.clientNom }}</a>
      </ng-template>
      <ng-template appCellule="envoi" let-r>
        @if (r.statutEnvoi === "echec") {
          <button type="button" class="text-sm font-medium text-rose-700 hover:underline" data-action="renvoyer-relance" [title]="r.erreurEnvoi ?? ''" (click)="$event.stopPropagation(); renvoyer(r)" i18n="Bouton qui renvoie un email de relance en échec">Échec : renvoyer</button>
        } @else if (r.statutEnvoi) {
          <span class="text-sm text-zinc-600">{{ libelleStatut(r) }}</span>
        }
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="mail" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900" i18n>Aucune relance faite</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500" i18n="Le chemin de menu reprend les libellés traduits">« Relances à faire » propose les clients en retard d'après les délais de Préférences › Relances.</p>
        </div>
      </ng-template>
    </app-liste>

    @if (vue(); as r) {
      <app-apercu-pdf [piece]="{ type: 'relance', id: r.id }" (fermer)="vue.set(null)" />
    }
  `,
})
export class ListeRelancesComponent {
  private readonly service = inject(RelancesService);
  private readonly notifications = inject(NotificationService);

  protected readonly relances = signal<RelanceResume[]>([]);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly vue = signal<RelanceResume | null>(null);
  protected readonly libelleStatut = (r: RelanceResume) => (r.statutEnvoi ? LIBELLES_STATUT_ENVOI[r.statutEnvoi] : "");
  protected readonly cle = (r: RelanceResume) => r.id;

  protected readonly colonnes: ColonneListe<RelanceResume>[] = [
    { id: "date", libelle: $localize`:Colonne:Date`, type: "date", valeur: (r) => r.date, largeur: "w-28" },
    { id: "numero", libelle: $localize`:Colonne:Numéro`, valeur: (r) => r.numero, masquable: false, largeur: "w-32" },
    { id: "client", libelle: $localize`:Colonne:Client`, valeur: (r) => r.clientNom, recherche: (r) => r.clientCode, masquable: false },
    { id: "niveau", libelle: $localize`:Colonne, niveau de la relance:Niveau`, type: "statut", valeur: (r) => `${r.niveau}. ${r.libelleNiveau}`, largeur: "w-44" },
    { id: "canal", libelle: $localize`:Colonne, canal de la relance:Canal`, type: "statut", valeur: (r) => LIBELLES_CANAL[r.canal], largeur: "w-28" },
    { id: "factures", libelle: $localize`:Colonne:Factures`, valeur: (r) => r.factures.join(", ") },
    { id: "totalDu", libelle: $localize`:Colonne:Restant dû`, type: "montant", valeur: (r) => euros(r.totalDu), largeur: "w-32", visible: false },
    { id: "totalReclame", libelle: $localize`:Colonne, montant réclamé par la relance:Réclamé`, type: "montant", valeur: (r) => euros(r.totalReclame), largeur: "w-32" },
    { id: "envoi", libelle: $localize`:Colonne, état de l'envoi de la relance:Envoi`, valeur: (r) => (r.statutEnvoi ? LIBELLES_STATUT_ENVOI[r.statutEnvoi] : null), largeur: "w-40" },
  ];

  protected readonly filtres: FiltreRapide<RelanceResume>[] = [
    { id: "toutes", libelle: $localize`:accord avec « relance »|Filtre qui montre toutes les relances:Toutes`, filtre: () => true },
    { id: "mises_en_demeure", libelle: $localize`:Filtre de la liste des relances:Mises en demeure`, filtre: (r) => r.niveau === 3 },
    { id: "echecs", libelle: $localize`:Filtre de la liste des relances:Emails en échec`, filtre: (r) => r.statutEnvoi === "echec" },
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
      this.relances.set(await this.service.lister());
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  /** La lettre (aussi pour un email) ; un appel n'en a pas. */
  protected ouvrir(r: RelanceResume): void {
    if (r.canal === "telephone") {
      this.notifications.erreur($localize`Une relance par téléphone n'a pas de lettre.`);
      return;
    }
    this.vue.set(r);
  }

  protected async renvoyer(r: RelanceResume): Promise<void> {
    try {
      const rel = await this.service.renvoyer(r.id);
      this.notifications.succes($localize`Relance ${rel.numero}:numero: envoyée.`);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
