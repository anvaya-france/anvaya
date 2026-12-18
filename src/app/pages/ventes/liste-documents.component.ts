import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, computed, effect, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { PdpService } from "../../core/pdp/pdp.service";
import {
  DocumentResume,
  INFO_ETAT,
  INFO_ETAT_PLATEFORME,
  INFO_LIVRAISON,
  INFO_TYPE_DOCUMENT,
  TypeDocument,
  libelleEtat,
  libelleNature,
} from "../../core/ventes/ventes.model";
import { VentesService } from "../../core/ventes/ventes.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective, CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { BadgeEtatComponent } from "../../shared/ventes/badge-etat";
import { BadgePaiementComponent } from "../../shared/reglements/badge-paiement";
import { infoPaiement } from "../../core/reglements/reglements.logique";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";

/** Reste à transmettre, ou à corriger après un refus ou un rejet (une facture annulée par un avoir interne est réglée). */
const aTransmettre = (d: DocumentResume) =>
  d.plateforme === "non_transmise" || ((d.plateforme === "refusee" || d.plateforme === "rejetee") && !d.annulee);

/** Ventes › Devis, Commandes, Bons de livraison, Factures, Avoirs : la liste de chaque type de document. */
@Component({
  selector: "app-liste-documents",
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
    BadgeEtatComponent,
    BadgePaiementComponent,
  ],
  template: `
    <app-page-header [title]="previsionnelles() ? textes.previsionnelles : info().pluriel" [subtitle]="sousTitre()">
      <a [routerLink]="[info().route, 'nouveau']" class="btn btn-primary" data-liste="nouveau">
        <app-icon name="plus" class="size-4" />
        {{ info().nouveau }}
      </a>
    </app-page-header>

    @if (erreur(); as message) {
      <div class="mb-4 flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">
        <app-icon name="alert-circle" class="size-5 text-amber-600" />
        <p>{{ message }}</p>
      </div>
    }

    <app-liste
      [cle]="'documents-' + type()"
      [titreExport]="info().pluriel"
      colonneDate="date"
      placeholderRecherche="Numéro, client, objet…"
      i18n-placeholderRecherche
      [colonnes]="colonnes()"
      [lignes]="affiches()"
      [cleLigne]="cle"
      [filtresRapides]="filtres()"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appCellule="numero" let-d>
        <a
          [routerLink]="[info().route, d.id]"
          class="font-mono text-sm font-medium text-zinc-900 hover:text-brand-700 hover:underline"
          data-document-lien
          (click)="$event.stopPropagation()"
          >{{ d.numero ?? textes.brouillon }}</a
        >
      </ng-template>
      <ng-template appCellule="client" let-d>
        <p class="font-medium text-zinc-900">{{ d.clientNom }}</p>
        @if (d.objet) {
          <p class="max-w-xs truncate text-xs text-zinc-500">{{ d.objet }}</p>
        }
      </ng-template>
      <ng-template appCellule="etat" let-d>
        <app-badge-etat [etat]="d.etatAffiche" [type]="d.type" />
      </ng-template>
      <ng-template appCellule="paiement" let-d>
        @if (d.paiement) {
          <app-badge-paiement [paiement]="d.paiement" />
        }
      </ng-template>
      <ng-template appCellule="plateforme" let-d>
        @if (plateforme(d); as p) {
          <span
            class="inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ring-inset"
            [class]="p.badge"
            [attr.data-plateforme]="d.plateforme"
          >
            {{ p.libelle }}
          </span>
        } @else if (d.circuit === "b2c" || d.circuit === "international") {
          <span class="text-xs text-zinc-400" data-plateforme="e_reporting" i18n>E-reporting</span>
        }
      </ng-template>
      <ng-template appCellule="livraison" let-d>
        @if (livraison(d); as l) {
          <span
            class="inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ring-inset"
            [class]="l.badge"
            [attr.data-livraison]="d.livraison"
          >
            {{ l.libelle }}
          </span>
        }
      </ng-template>

      <ng-template appActionsLigne let-d>
        <button
          type="button"
          class="btn-icon"
          [attr.aria-label]="d.numero ? textes.actionsPour(d.numero) : textes.actionsBrouillon"
          [cdkMenuTriggerFor]="menuLigne"
          [cdkMenuTriggerData]="{ $implicit: d }"
        >
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>

      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="file-text" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900">{{ info().textes.aucunPourLeMoment }}</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500">{{ texteVide() }}</p>
          <a [routerLink]="[info().route, 'nouveau']" class="btn btn-primary mt-5">
            <app-icon name="plus" class="size-4" />
            {{ info().textes.creerPremier }}
          </a>
        </div>
      </ng-template>
    </app-liste>

    <ng-template #menuLigne let-d>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="ouvrir" (cdkMenuItemTriggered)="ouvrir(d)">
          <app-icon name="arrow-right" class="size-4 text-zinc-400" />
          <ng-container i18n="Ouvrir la fiche d'un document">Ouvrir</ng-container>
        </button>
        @if (d.modifiable) {
          <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(d)">
            <app-icon name="pencil" class="size-4 text-zinc-400" />
            <ng-container i18n="Modifier un document">Modifier</ng-container>
          </button>
        }
        @if (d.dupliquable) {
          <button cdkMenuItem class="menu-item" data-action="dupliquer" (cdkMenuItemTriggered)="dupliquer(d)">
            <app-icon name="copy" class="size-4 text-zinc-400" />
            <ng-container i18n>Dupliquer</ng-container>
          </button>
        }
        @if (d.supprimable) {
          <button cdkMenuItem class="menu-item text-rose-700" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(d)">
            <app-icon name="trash" class="size-4 text-rose-400" />
            <ng-container i18n="Bouton qui supprime">Supprimer</ng-container>
          </button>
        }
      </div>
    </ng-template>
  `,
})
export class ListeDocumentsComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly service = inject(VentesService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);
  private readonly pdp = inject(PdpService);

  protected readonly type = toSignal(this.route.data.pipe(map((d) => d["type"] as TypeDocument)), { requireSync: true });
  /** Factures prévisionnelles : brouillons créés par l'échéancier. */
  protected readonly previsionnelles = toSignal(this.route.data.pipe(map((d) => !!d["previsionnelles"])), { requireSync: true });
  protected readonly info = computed(() => INFO_TYPE_DOCUMENT[this.type()]);
  protected readonly documents = signal<DocumentResume[]>([]);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly cle = (d: DocumentResume) => d.id;
  protected readonly affiches = computed(() => (this.previsionnelles() ? this.documents().filter((d) => d.previsionnelle) : this.documents()));

  protected readonly textes = {
    previsionnelles: $localize`:Entrée du menu:Factures prévisionnelles`,
    brouillon: $localize`:Document sans numéro:Brouillon`,
    actionsPour: (numero: string) => $localize`:Menu des actions d'un document:Actions pour ${numero}:numero:`,
    actionsBrouillon: $localize`:Menu des actions d'un document sans numéro:Actions pour le brouillon`,
    eReporting: $localize`E-reporting`,
  };

  protected plateforme(d: DocumentResume) {
    return d.plateforme ? INFO_ETAT_PLATEFORME[d.plateforme] : null;
  }

  protected livraison(d: DocumentResume) {
    return d.livraison ? INFO_LIVRAISON[d.livraison] : null;
  }

  protected readonly sousTitre = computed(
    () =>
      ({
        devis: $localize`:accord avec « devis »|Sous-titre de la liste des devis:En cours de rédaction, envoyés en attente de réponse, acceptés ou refusés.`,
        commande_client: $localize`Commandes de vos clients, avec l'avancement de leurs livraisons.`,
        bon_livraison: $localize`Livraisons en préparation ou validées.`,
        facture: this.previsionnelles()
          ? $localize`Factures en brouillon créées par les échéanciers, datées de leur échéance.`
          : $localize`:avoir (document)|Sous-titre de la liste des factures:Brouillons, factures émises (numérotées, inaltérables) et factures annulées par un avoir.`,
        avoir: $localize`:avoir (document)|Sous-titre de la liste des avoirs:Avoirs d'annulation ou partiels, toujours établis depuis une facture émise.`,
      })[this.type()],
  );

  protected readonly texteVide = computed(
    () =>
      ({
        devis: $localize`Choisissez un client, ajoutez les articles de la bibliothèque : prix, TVA et mentions légales sont proposés automatiquement.`,
        commande_client: $localize`Une commande se crée depuis un devis accepté (« Créer la commande »), ou directement ici.`,
        bon_livraison: $localize`Un bon de livraison se crée depuis une commande (« Créer le bon de livraison »), avec les quantités restant à livrer.`,
        facture: $localize`Facturez un devis accepté, une commande ou des bons de livraison, ou créez une facture libre.`,
        avoir: $localize`:avoir (document)|Liste des avoirs vide:Un avoir se crée depuis une facture émise, pour l'annuler ou en créditer une partie.`,
      })[this.type()],
  );

  protected readonly colonnes = computed<ColonneListe<DocumentResume>[]>(() => [
    { id: "numero", libelle: $localize`:Colonne:Numéro`, valeur: (d) => d.numero, masquable: false, largeur: "w-36" },
    { id: "date", libelle: $localize`:Colonne:Date`, type: "date", valeur: (d) => d.date, largeur: "w-28" },
    { id: "client", libelle: $localize`:Colonne:Client`, valeur: (d) => d.clientNom, recherche: (d) => `${d.objet ?? ""} ${d.clientCode}`, masquable: false },
    { id: "objet", libelle: $localize`:Colonne, objet d'un document:Objet`, valeur: (d) => d.objet, visible: false },
    { id: "commercial", libelle: $localize`:Colonne, commercial d'un document:Commercial`, valeur: (d) => d.commercial, visible: false },
    ...(this.type() === "devis"
      ? [{ id: "validite", libelle: $localize`:Colonne, date de validité d'un devis:Validité`, type: "date" as const, valeur: (d: DocumentResume) => d.dateValidite, largeur: "w-28" }]
      : []),
    ...(this.type() === "commande_client"
      ? [{ id: "livraisonPrevue", libelle: $localize`:Colonne:Livraison prévue`, type: "date" as const, valeur: (d: DocumentResume) => d.dateLivraison, largeur: "w-32" }]
      : []),
    ...(this.type() === "bon_livraison"
      ? [{ id: "origine", libelle: $localize`:Colonne:Commande`, valeur: (d: DocumentResume) => d.origine, largeur: "w-32" }]
      : []),
    ...(this.type() === "facture"
      ? [
          { id: "nature", libelle: $localize`:Colonne, nature d'une facture:Nature`, valeur: (d: DocumentResume) => libelleNature(d.nature, d.situationNumero), largeur: "w-32" },
          { id: "echeance", libelle: $localize`:échéance (date)|Colonne:Échéance`, type: "date" as const, valeur: (d: DocumentResume) => d.dateEcheance, largeur: "w-28" },
        ]
      : []),
    ...(this.type() === "avoir"
      ? [
          { id: "origine", libelle: $localize`:Colonne:Facture`, valeur: (d: DocumentResume) => d.origine, largeur: "w-32" },
          { id: "natureAvoir", libelle: $localize`:avoir (document)|Colonne, type d'un avoir:Type`,
            valeur: (d: DocumentResume) =>
              d.natureAvoir === "annulation"
                ? $localize`:avoir (document)|Type d'avoir:Annulation`
                : $localize`:accord avec « avoir »|Type d'avoir:Partiel`, largeur: "w-28" },
        ]
      : []),
    { id: "totalHt", libelle: $localize`:Colonne:Total HT`, type: "montant", valeur: (d) => euros(d.totalHt), total: true, largeur: "w-32" },
    { id: "totalTtc", libelle: $localize`:Colonne:Total TTC`, type: "montant", valeur: (d) => euros(d.totalTtc), total: true, largeur: "w-32" },
    ...(this.type() === "facture"
      ? [{ id: "net", libelle: $localize`:Colonne:Net à payer`, type: "montant" as const, valeur: (d: DocumentResume) => euros(d.netAPayer), total: true, largeur: "w-32", visible: false }]
      : []),
    { id: "etat", libelle: $localize`:Colonne:État`, type: "statut", valeur: (d) => d.etatAffiche, texte: (d) => libelleEtat(d.etatAffiche, d.type), largeur: "w-32" },
    ...(this.type() === "facture"
      ? [
          {
            id: "paiement",
            libelle: $localize`:Colonne:Paiement`,
            type: "statut" as const,
            valeur: (d: DocumentResume) => (d.paiement ? (d.paiement.joursRetard > 0 && d.paiement.reste > 0 ? "en_retard" : d.paiement.etat) : null),
            texte: (d: DocumentResume) => (d.paiement ? infoPaiement(d.paiement).libelle : ""),
            largeur: "w-44",
          },
          { id: "regle", libelle: $localize`:règlement client|Colonne, montant réglé:Réglé`, type: "montant" as const, valeur: (d: DocumentResume) => (d.paiement ? euros(d.paiement.regle) : null), total: true, largeur: "w-32", visible: false },
          { id: "reste", libelle: $localize`:Colonne:Reste à payer`, type: "montant" as const, valeur: (d: DocumentResume) => (d.paiement ? euros(d.paiement.reste) : null), total: true, largeur: "w-32" },
          {
            id: "retard",
            libelle: $localize`:Colonne, retard en jours:Retard (j)`,
            type: "nombre" as const,
            valeur: (d: DocumentResume) => (d.paiement?.joursRetard && d.paiement.reste > 0 ? d.paiement.joursRetard : null),
            largeur: "w-24",
            visible: false,
          },
        ]
      : []),
    ...(this.type() === "facture" || this.type() === "avoir"
      ? [
          {
            id: "plateforme",
            libelle: $localize`:Colonne, état auprès de la plateforme agréée:Plateforme`,
            type: "statut" as const,
            valeur: (d: DocumentResume) => d.plateforme ?? (d.circuit === "b2c" || d.circuit === "international" ? "e_reporting" : null),
            texte: (d: DocumentResume) =>
              d.plateforme ? INFO_ETAT_PLATEFORME[d.plateforme].libelle : d.circuit === "b2c" || d.circuit === "international" ? this.textes.eReporting : "",
            largeur: "w-44",
          },
        ]
      : []),
    ...(this.type() === "commande_client"
      ? [
          {
            id: "livraison",
            libelle: $localize`:Colonne, avancement des livraisons d'une commande:Livraison`,
            type: "statut" as const,
            valeur: (d: DocumentResume) => d.livraison,
            texte: (d: DocumentResume) => (d.livraison ? INFO_LIVRAISON[d.livraison].libelle : ""),
            largeur: "w-40",
          },
        ]
      : []),
  ]);

  protected readonly filtres = computed<FiltreRapide<DocumentResume>[]>(() => [
    { id: "tous", libelle: this.info().textes.tous, filtre: () => true },
    ...(this.type() === "commande_client"
      ? [
          {
            id: "a_livrer",
            libelle: $localize`:Filtre des commandes:À livrer`,
            filtre: (d: DocumentResume) => d.etat === "en_cours" && (d.livraison === "aucune" || d.livraison === "partielle"),
          },
        ]
      : []),
    ...(this.type() === "facture"
      ? [
          { id: "brouillon", libelle: $localize`:État d'un document:Brouillon`, filtre: (d: DocumentResume) => d.etat === "brouillon" },
          { id: "emis", libelle: $localize`:accord avec « facture »|Filtre des factures:Émise`, filtre: (d: DocumentResume) => d.etatAffiche === "emis" },
          { id: "non_payees", libelle: $localize`:accord avec « facture »|Filtre des factures:Non payées`, filtre: (d: DocumentResume) => !!d.paiement && d.paiement.reste > 0 },
          {
            id: "en_retard",
            libelle: $localize`:Filtre des factures:En retard`,
            filtre: (d: DocumentResume) => !!d.paiement && d.paiement.reste > 0 && d.paiement.joursRetard > 0,
          },
          { id: "payees", libelle: $localize`:accord avec « facture »|Filtre des factures:Payées`, filtre: (d: DocumentResume) => !!d.paiement && d.paiement.reste === 0 },
          { id: "annulee", libelle: $localize`:accord avec « facture »|Filtre des factures:Annulée`, filtre: (d: DocumentResume) => d.annulee },
        ]
      : this.info().etats.map((etat) => ({ id: etat, libelle: INFO_ETAT[etat].libelle, filtre: (d: DocumentResume) => d.etat === etat }))),
    ...(this.type() === "facture" || this.type() === "avoir"
      ? [{ id: "a_transmettre", libelle: $localize`:État d'une facture électronique:À transmettre`, filtre: (d: DocumentResume) => aTransmettre(d) }]
      : []),
  ]);

  constructor() {
    effect(() => void this.charger(this.type()));
  }

  private async charger(type: TypeDocument): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    this.chargement.set(true);
    try {
      this.documents.set(await this.service.lister(type));
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
    // Factures et avoirs : statuts de la plateforme (au plus toutes les deux minutes).
    if ((type === "facture" || type === "avoir") && (await this.pdp.actualiserSiBesoin()) && type === this.type()) {
      this.documents.set(await this.service.lister(type));
    }
  }

  protected ouvrir(d: DocumentResume): void {
    void this.router.navigate([this.info().route, d.id]);
  }

  protected modifier(d: DocumentResume): void {
    void this.router.navigate([this.info().route, d.id, "modifier"]);
  }

  protected async dupliquer(d: DocumentResume): Promise<void> {
    try {
      const copie = await this.service.dupliquer(d.id);
      this.notifications.succes(this.info().textes.creeDepuis(copie.numero ?? "", d.numero ?? $localize`ce document`));
      await this.router.navigate([this.info().route, copie.id]);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async supprimer(d: DocumentResume): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: d.numero ? $localize`Supprimer ${d.numero}:numero: ?` : $localize`Supprimer ce brouillon ?`,
      message: $localize`Le document de ${d.clientNom}:client: sera supprimé définitivement. Son numéro ne sera pas réattribué.`,
      libelleConfirmer: $localize`:Bouton qui supprime:Supprimer`,
      danger: true,
    });
    if (!ok) return;
    try {
      await this.service.supprimer(d.id);
      this.notifications.succes(d.numero ? this.info().textes.supprime(d.numero) : $localize`Le brouillon a été supprimé.`);
      await this.charger(this.type());
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
