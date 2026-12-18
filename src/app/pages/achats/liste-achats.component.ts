import { ChangeDetectionStrategy, Component, computed, effect, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { DocumentAchatResume, EtatAchat, INFO_ETAT_ACHAT, INFO_RECEPTION, INFO_TYPE_ACHAT, TypeAchat, libelleEtatAchat } from "../../core/achats/achats.model";
import { AchatsService } from "../../core/achats/achats.service";
import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { PdpService } from "../../core/pdp/pdp.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";

const ETATS: Record<string, EtatAchat[]> = {
  demande_prix: ["brouillon", "envoyee", "acceptee", "refusee"],
  commande_fournisseur: ["brouillon", "envoyee", "cloturee", "annulee"],
  bon_reception: ["brouillon", "valide"],
  facture_fournisseur: ["brouillon", "enregistree"],
  avoir_fournisseur: ["brouillon", "enregistree"],
};

/** Achats › Demandes de prix, Commandes fournisseurs (7A), Réceptions (7B), Factures et avoirs fournisseurs (7C). */
@Component({
  selector: "app-liste-achats",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header [title]="info().pluriel" [subtitle]="sousTitre()">
      <a [routerLink]="[info().route, 'nouveau']" class="btn btn-primary" data-liste="nouveau">
        <app-icon name="plus" class="size-4" />
        {{ info().nouveau }}
      </a>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    @if (type() === "bon_reception" && selection().length) {
      <div class="mb-3 flex flex-wrap items-center gap-3 rounded-lg border border-brand-200 bg-brand-50 px-4 py-2 text-sm" data-achat="selection">
        <span i18n>{selection().length, plural, one {{{ selection().length // i18n(ph="nombre") }} réception cochée} other {{{ selection().length // i18n(ph="nombre") }} réceptions cochées}}</span>
        <button type="button" class="btn btn-primary ml-auto" data-action="facturer_selection" [disabled]="envoi()" (click)="facturerSelection()">
          <app-icon name="file-text" class="size-4" />
          <ng-container i18n>Facturer la sélection</ng-container>
        </button>
      </div>
    }
    <app-liste
      [cle]="'achats-' + type()"
      [titreExport]="info().pluriel"
      colonneDate="date"
      placeholderRecherche="Numéro, fournisseur, objet…"
      i18n-placeholderRecherche
      [colonnes]="colonnes()"
      [lignes]="documents()"
      [cleLigne]="cle"
      [filtresRapides]="filtres()"
      [chargement]="chargement()"
      [ouvrable]="true"
      [selectionnable]="type() === 'bon_reception'"
      (selectionChange)="selection.set($event)"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appCellule="numero" let-d>
        <a [routerLink]="[info().route, d.id]" class="font-mono text-sm font-medium text-zinc-900 hover:underline" data-document-lien (click)="$event.stopPropagation()">{{
          d.numero ?? brouillon
        }}</a>
      </ng-template>
      <ng-template appCellule="fournisseur" let-d>
        <a [routerLink]="['/fournisseurs', d.fournisseurId]" class="font-medium text-zinc-900 hover:underline" (click)="$event.stopPropagation()">{{ d.fournisseurNom }}</a>
        @if (d.objet) {
          <p class="max-w-xs truncate text-xs text-zinc-500">{{ d.objet }}</p>
        }
      </ng-template>
      <ng-template appCellule="reception" let-d>
        @if (reception(d); as r) {
          <span class="inline-flex rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ring-inset" [class]="r.badge" [attr.data-reception]="d.reception">
            {{ r.libelle }}
          </span>
        }
      </ng-template>
      <ng-template appCellule="etat" let-d>
        <span class="inline-flex rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ring-inset" [class]="badge(d)" [attr.data-etat-achat]="d.etat">
          {{ libelle(d) }}
        </span>
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="truck" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900">{{ info().textes.aucunPourLeMoment }}</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500">{{ texteVide() }}</p>
        </div>
      </ng-template>
    </app-liste>
  `,
})
export class ListeAchatsComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly service = inject(AchatsService);

  protected readonly type = toSignal(this.route.data.pipe(map((d) => d["type"] as TypeAchat)), { requireSync: true });
  protected readonly info = computed(() => INFO_TYPE_ACHAT[this.type()]);
  protected readonly documents = signal<DocumentAchatResume[]>([]);
  /** Réceptions cochées (« Facturer la sélection »). */
  protected readonly selection = signal<DocumentAchatResume[]>([]);
  protected readonly envoi = signal(false);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly cle = (d: DocumentAchatResume) => d.id;
  protected readonly brouillon = $localize`:État d'un document:Brouillon`;
  protected readonly badge = (d: DocumentAchatResume) => INFO_ETAT_ACHAT[d.etat].badge;
  protected readonly libelle = (d: DocumentAchatResume) => libelleEtatAchat(d.etat, d.type);
  /** Avancement des réceptions, pour une commande envoyée ou clôturée. */
  protected readonly reception = (d: DocumentAchatResume) =>
    d.reception && d.reception !== "sans_objet" && (d.etat === "envoyee" || d.etat === "cloturee") ? INFO_RECEPTION[d.reception] : null;

  protected readonly sousTitre = computed(
    () =>
      ({
        demande_prix: $localize`Prix et délais demandés à vos fournisseurs ; une demande acceptée devient une commande.`,
        commande_fournisseur: $localize`Ce que vous commandez à vos fournisseurs, depuis un devis ou une commande client, ou directement.`,
        bon_reception: $localize`Ce que vos fournisseurs ont livré, commande par commande ; validée, une réception compte comme reçue.`,
        facture_fournisseur: $localize`Factures de vos fournisseurs : saisies avec leur numéro, enregistrées, à payer à leur échéance.`,
        avoir_fournisseur: $localize`Avoirs de vos fournisseurs : un crédit chez eux, à déduire de vos prochains paiements.`,
      })[this.type() as string] ?? "",
  );
  protected readonly texteVide = computed(
    () =>
      ({
        demande_prix: $localize`Demandez ses prix à un fournisseur : la demande part en PDF par email, sans prix.`,
        commande_fournisseur: $localize`Sur un devis accepté ou une commande client, « Commander aux fournisseurs » prépare une commande par fournisseur.`,
        bon_reception: $localize`Sur une commande envoyée, « Réceptionner » reprend ce qui reste à recevoir ; une livraison sans commande se saisit ici.`,
        facture_fournisseur: $localize`Facturez des réceptions (cochez-les dans Réceptions), une commande, ou saisissez une facture : ses lignes, ou un montant par compte.`,
        avoir_fournisseur: $localize`Sur une facture enregistrée, « Créer un avoir » reprend ses lignes ; un avoir sans facture se saisit ici.`,
      })[this.type() as string] ?? "",
  );

  protected readonly colonnes = computed<ColonneListe<DocumentAchatResume>[]>(() => [
    { id: "numero", libelle: $localize`:Colonne:Numéro`, valeur: (d) => d.numero, masquable: false, largeur: "w-36" },
    { id: "date", libelle: $localize`:Colonne:Date`, type: "date", valeur: (d) => d.date, largeur: "w-28" },
    { id: "fournisseur", libelle: $localize`:Colonne:Fournisseur`, valeur: (d) => d.fournisseurNom, recherche: (d) => `${d.objet ?? ""} ${d.fournisseurCode}`, masquable: false },
    ...(this.type() === "facture_fournisseur" || this.type() === "avoir_fournisseur"
      ? [
          { id: "numeroFournisseur", libelle: $localize`:Colonne, numéro donné par le fournisseur:N° fournisseur`, valeur: (d: DocumentAchatResume) => d.numeroFournisseur, largeur: "w-36" },
          { id: "echeance", libelle: $localize`:échéance (date)|Colonne:Échéance`, type: "date" as const, valeur: (d: DocumentAchatResume) => d.dateEcheance, largeur: "w-28" },
          { id: "commande", libelle: $localize`:Colonne, document pour lequel on achète:Pour`, valeur: (d: DocumentAchatResume) => d.sourceNumero, largeur: "w-40", visible: false },
        ]
      : this.type() === "bon_reception"
      ? [
          { id: "commande", libelle: $localize`:Colonne, commande fournisseur:Commande`, valeur: (d: DocumentAchatResume) => d.sourceNumero, largeur: "w-36" },
          { id: "reference", libelle: $localize`:Colonne, numéro du bon de livraison du fournisseur:Bon de livraison`, valeur: (d: DocumentAchatResume) => d.referenceFournisseur, largeur: "w-36" },
          { id: "origine", libelle: $localize`:Colonne, document pour lequel on achète:Pour`, valeur: (d: DocumentAchatResume) => d.origineVente, largeur: "w-32", visible: false },
        ]
      : [
          { id: "origine", libelle: $localize`:Colonne, document pour lequel on achète:Pour`, valeur: (d: DocumentAchatResume) => d.origineVente, largeur: "w-32" },
          { id: "livraison", libelle: $localize`:Colonne:Livraison souhaitée`, type: "date" as const, valeur: (d: DocumentAchatResume) => d.dateLivraison, largeur: "w-32" },
          { id: "reference", libelle: $localize`:Colonne, référence du fournisseur:Réf. fournisseur`, valeur: (d: DocumentAchatResume) => d.referenceFournisseur, visible: false },
        ]),
    ...(this.type() === "facture_fournisseur" || this.type() === "avoir_fournisseur"
      ? [
          { id: "totalHt", libelle: $localize`:Colonne:Total HT`, type: "montant" as const, valeur: (d: DocumentAchatResume) => euros(d.totalHt), total: true, largeur: "w-32", visible: false },
          { id: "totalTtc", libelle: $localize`:Colonne:Total TTC`, type: "montant" as const, valeur: (d: DocumentAchatResume) => euros(d.totalTtc), total: true, largeur: "w-32" },
          {
            id: "reste",
            libelle: this.type() === "avoir_fournisseur" ? $localize`:Colonne, avoir fournisseur:Reste à imputer` : $localize`:Colonne:Reste à payer`,
            type: "montant" as const,
            valeur: (d: DocumentAchatResume) => (d.reste === null ? null : euros(d.reste)),
            total: true,
            largeur: "w-32",
          },
        ]
      : []),
    ...(this.type() === "commande_fournisseur"
      ? [
          { id: "totalHt", libelle: $localize`:Colonne:Total HT`, type: "montant" as const, valeur: (d: DocumentAchatResume) => euros(d.totalHt), total: true, largeur: "w-32" },
          { id: "totalTtc", libelle: $localize`:Colonne:Total TTC`, type: "montant" as const, valeur: (d: DocumentAchatResume) => euros(d.totalTtc), total: true, largeur: "w-32", visible: false },
          {
            id: "reception",
            libelle: $localize`:Colonne, avancement des réceptions d'une commande:Réception`,
            type: "statut" as const,
            valeur: (d: DocumentAchatResume) => d.reception,
            texte: (d: DocumentAchatResume) => this.reception(d)?.libelle ?? "",
            largeur: "w-44",
          },
        ]
      : []),
    { id: "etat", libelle: $localize`:Colonne:État`, type: "statut", valeur: (d) => d.etat, texte: (d) => libelleEtatAchat(d.etat, d.type), largeur: "w-32" },
  ]);

  protected readonly filtres = computed<FiltreRapide<DocumentAchatResume>[]>(() => [
    { id: "tous", libelle: this.info().textes.tous, filtre: () => true },
    ...(this.type() === "bon_reception"
      ? [{ id: "a_facturer", libelle: $localize`:Onglet de liste, réceptions à facturer:À facturer`, filtre: (d: DocumentAchatResume) => d.facturable }]
      : []),
    ...(this.type() === "commande_fournisseur"
      ? [
          {
            id: "a_recevoir",
            libelle: $localize`:Onglet de liste, commandes à recevoir:À recevoir`,
            filtre: (d: DocumentAchatResume) => d.etat === "envoyee" && (d.reception === "aucune" || d.reception === "partielle"),
          },
        ]
      : []),
    ...(ETATS[this.type()] ?? []).map((etat) => ({ id: etat, libelle: libelleEtatAchat(etat, this.type()), filtre: (d: DocumentAchatResume) => d.etat === etat })),
  ]);

  private readonly pdp = inject(PdpService);

  constructor() {
    effect(() => void this.charger(this.type()));
    // Les factures reçues par la plateforme arrivent aussi en ouvrant les factures fournisseurs (7E).
    if (this.type() === "facture_fournisseur") void this.pdp.synchroniserRecuesSiBesoin();
  }

  private async charger(type: TypeAchat): Promise<void> {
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
  }

  /** « Facturer la sélection » : une facture en brouillon des réceptions cochées. */
  protected async facturerSelection(): Promise<void> {
    this.envoi.set(true);
    try {
      const f = await this.service.facturerReceptions(this.selection().map((d) => d.id));
      await this.router.navigate([INFO_TYPE_ACHAT.facture_fournisseur.route, f.id, "modifier"]);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected ouvrir(d: DocumentAchatResume): void {
    void this.router.navigate([this.info().route, d.id]);
  }
}
