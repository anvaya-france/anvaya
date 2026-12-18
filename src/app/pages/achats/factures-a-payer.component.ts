import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { Router, RouterLink } from "@angular/router";

import { EcheanceFournisseur, INFO_TYPE_ACHAT } from "../../core/achats/achats.model";
import { AchatsService } from "../../core/achats/achats.service";
import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { PdpService } from "../../core/pdp/pdp.service";
import { Banque } from "../../core/parametres/parametres.model";
import { ParametresService } from "../../core/parametres/parametres.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { formaterDate } from "../../core/i18n/dates";

const aujourdHui = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};
const dans7Jours = () => {
  const d = new Date();
  d.setDate(d.getDate() + 7);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/**
 * Trésorerie › Fournisseurs › Factures fournisseurs à payer (étape 7D) : les échéances qui
 * restent à payer, les plus anciennes d'abord ; « Payer la sélection » (un fournisseur) ou
 * « Virement SEPA… » (un ou plusieurs fournisseurs, un fichier pour la banque).
 */
@Component({
  selector: "app-factures-a-payer",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [FormsModule, RouterLink, CurrencyPipe, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header title="Factures fournisseurs à payer" i18n-title subtitle="Ce qui reste dû à vos fournisseurs, échéance la plus ancienne d'abord." i18n-subtitle>
      <a routerLink="/paiements-fournisseurs/nouveau" class="btn btn-secondary">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n="règlement fournisseur|Bouton">Nouveau paiement</ng-container>
      </a>
    </app-page-header>

    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-rose-200 bg-rose-50 p-4 text-sm text-rose-800" role="alert" data-a-payer="erreur">{{ message }}</div>
    }

    <div class="mb-4 grid gap-3 sm:grid-cols-3" data-a-payer="totaux">
      <div class="card p-4">
        <p class="text-xs text-zinc-500" i18n>Reste à payer</p>
        <p class="text-xl font-semibold tabular-nums">{{ euros(totaux().total) | currency: "EUR" }}</p>
      </div>
      <div class="card p-4">
        <p class="text-xs text-zinc-500" i18n="Total des factures fournisseurs en retard">En retard</p>
        <p class="text-xl font-semibold text-rose-700 tabular-nums">{{ euros(totaux().retard) | currency: "EUR" }}</p>
      </div>
      <div class="card p-4">
        <p class="text-xs text-zinc-500" i18n>À payer dans les 7 jours</p>
        <p class="text-xl font-semibold tabular-nums">{{ euros(totaux().semaine) | currency: "EUR" }}</p>
      </div>
    </div>

    @if (selection().length) {
      <div class="mb-3 flex flex-wrap items-center gap-3 rounded-lg border border-brand-200 bg-brand-50 px-4 py-2 text-sm" data-a-payer="selection">
        <span i18n="Factures cochées et leur total"
          >{selection().length, plural, one {{{ selection().length // i18n(ph="nombre") }} facture : {{ euros(totalSelection()) | currency: "EUR" // i18n(ph="montant") }}} other {{{ selection().length // i18n(ph="nombre") }} factures : {{ euros(totalSelection()) | currency: "EUR" // i18n(ph="montant") }}}}</span
        >
        <button type="button" class="btn btn-secondary ml-auto" data-action="payer_selection" [disabled]="!unFournisseur()" [title]="unFournisseur() ? '' : titreUnFournisseur" (click)="payer()" i18n>
          Payer la sélection…
        </button>
        <button type="button" class="btn btn-primary" data-action="virement_sepa" (click)="ouvrirVirement()">
          <app-icon name="send" class="size-4" />
          <ng-container i18n="Bouton">Virement SEPA…</ng-container>
        </button>
      </div>
    }

    @if (virement()) {
      <form class="card mb-4 flex flex-wrap items-end gap-4 p-4" data-a-payer="virement" (ngSubmit)="preparerVirement()">
        <label class="block">
          <span class="label" i18n>Banque qui paie</span>
          <select class="input" name="banque" [(ngModel)]="banqueId" data-virement="banque">
            @for (b of banquesAvecIban(); track b.id) {
              <option [ngValue]="b.id">{{ b.nom }}</option>
            }
          </select>
        </label>
        <label class="block">
          <span class="label" i18n="Date d'exécution d'un virement">Date d'exécution</span>
          <input type="date" class="input" name="dateExecution" [(ngModel)]="dateExecution" [min]="aujourdHui" data-virement="date" />
        </label>
        <p class="text-sm text-zinc-600" i18n="Résumé du virement SEPA à préparer">
          {fournisseursSelection(), plural, one {{{ fournisseursSelection() // i18n(ph="nombre") }} fournisseur, {{ euros(totalSelection()) | currency: "EUR" // i18n(ph="montant") }} : un paiement par fournisseur, un fichier pour la banque.} other {{{ fournisseursSelection() // i18n(ph="nombre") }} fournisseurs, {{ euros(totalSelection()) | currency: "EUR" // i18n(ph="montant") }} : un paiement par fournisseur, un fichier pour la banque.}}
        </p>
        <div class="ml-auto flex gap-2">
          <button type="button" class="btn btn-secondary" (click)="virement.set(false)" i18n="bouton annuler|Ferme le formulaire sans rien faire">Annuler</button>
          <button type="submit" class="btn btn-primary" data-action="preparer_virement" [disabled]="envoi() || !banqueId" i18n>Préparer le virement</button>
        </div>
      </form>
    }

    <app-liste
      cle="factures-fournisseurs-a-payer"
      titreExport="Factures fournisseurs à payer"
      i18n-titreExport
      colonneDate="dateEcheance"
      placeholderRecherche="Fournisseur, numéro…"
      i18n-placeholderRecherche
      [colonnes]="colonnes"
      [lignes]="echeances()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
      [selectionnable]="true"
      [ouvrable]="true"
      (selectionChange)="selection.set($event)"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appCellule="dateEcheance" let-e>
        <span [class.font-medium]="e.enRetard" [class.text-rose-700]="e.enRetard">{{ dateCourte(e.dateEcheance) }}</span>
        @if (e.enRetard) {
          <span class="ml-1 inline-flex rounded-full bg-rose-50 px-2 py-0.5 text-xs font-medium text-rose-800 ring-1 ring-rose-600/20 ring-inset" data-retard i18n="accord avec « échéance »|Échéance en retard">En retard</span>
        }
      </ng-template>
      <ng-template appCellule="numero" let-e>
        <a [routerLink]="[routeFactures, e.documentId]" class="font-mono text-sm font-medium text-zinc-900 hover:underline" (click)="$event.stopPropagation()">{{ e.numero }}</a>
      </ng-template>
      <ng-template appCellule="iban" let-e>
        @if (e.iban) {
          <app-icon name="check" class="size-4 text-emerald-600" />
        } @else {
          <span class="text-xs text-zinc-400" title="Pas d'IBAN valide sur la fiche du fournisseur : pas de virement SEPA" i18n-title i18n="accord avec « IBAN »|Pas d'IBAN">aucun</span>
        }
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-emerald-50 text-emerald-600">
            <app-icon name="check-circle" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900" i18n>Rien à payer</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500" i18n>Les factures fournisseurs enregistrées et pas encore payées apparaissent ici.</p>
        </div>
      </ng-template>
    </app-liste>
  `,
})
export class FacturesAPayerComponent {
  private readonly service = inject(AchatsService);
  private readonly parametres = inject(ParametresService);
  private readonly router = inject(Router);

  protected readonly euros = euros;
  protected readonly aujourdHui = aujourdHui();
  protected readonly routeFactures = INFO_TYPE_ACHAT.facture_fournisseur.route;
  protected readonly echeances = signal<EcheanceFournisseur[]>([]);
  protected readonly selection = signal<EcheanceFournisseur[]>([]);
  protected readonly banques = signal<Banque[]>([]);
  protected readonly chargement = signal(true);
  protected readonly envoi = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly virement = signal(false);
  protected banqueId: number | null = null;
  protected dateExecution = aujourdHui();
  protected readonly cle = (e: EcheanceFournisseur) => e.id;
  protected readonly dateCourte = (iso: string) => formaterDate(iso, "courte");
  protected readonly titreUnFournisseur = $localize`Un paiement règle un seul fournisseur.`;

  protected readonly totaux = computed(() => {
    const limite = dans7Jours();
    const liste = this.echeances();
    return {
      total: liste.reduce((t, e) => t + e.reste, 0),
      retard: liste.filter((e) => e.enRetard).reduce((t, e) => t + e.reste, 0),
      semaine: liste.filter((e) => !e.enRetard && e.dateEcheance <= limite).reduce((t, e) => t + e.reste, 0),
    };
  });
  protected readonly totalSelection = computed(() => this.selection().reduce((t, e) => t + e.reste, 0));
  protected readonly fournisseursSelection = computed(() => new Set(this.selection().map((e) => e.fournisseurId)).size);
  protected readonly unFournisseur = computed(() => this.fournisseursSelection() === 1);
  protected readonly banquesAvecIban = computed(() => this.banques().filter((b) => b.actif && !!b.iban));

  protected readonly colonnes: ColonneListe<EcheanceFournisseur>[] = [
    { id: "dateEcheance", libelle: $localize`:échéance (date)|Colonne:Échéance`, type: "date", valeur: (e) => e.dateEcheance, masquable: false, largeur: "w-44" },
    { id: "fournisseur", libelle: $localize`:Colonne:Fournisseur`, valeur: (e) => e.fournisseurNom, masquable: false },
    { id: "numeroFournisseur", libelle: $localize`:Colonne, numéro donné par le fournisseur:N° fournisseur`, valeur: (e) => e.numeroFournisseur, largeur: "w-36" },
    { id: "numero", libelle: $localize`:Colonne, numéro de la facture fournisseur:Facture`, valeur: (e) => e.numero, largeur: "w-36" },
    { id: "dateFacture", libelle: $localize`:Colonne:Date`, type: "date", valeur: (e) => e.dateFacture, largeur: "w-28", visible: false },
    { id: "montant", libelle: $localize`:Colonne:Montant TTC`, type: "montant", valeur: (e) => euros(e.montant), largeur: "w-32", visible: false },
    { id: "reste", libelle: $localize`:Colonne:Reste à payer`, type: "montant", valeur: (e) => euros(e.reste), total: true, largeur: "w-32" },
    { id: "iban", libelle: $localize`:Colonne:IBAN`, valeur: (e) => (e.iban ? $localize`:Valeur de colonne:oui` : $localize`:Valeur de colonne:non`), largeur: "w-16" },
  ];

  protected readonly filtres: FiltreRapide<EcheanceFournisseur>[] = [
    { id: "tous", libelle: $localize`:accord avec « facture fournisseur »|Onglet de liste qui montre toutes les factures fournisseurs:Toutes`, filtre: () => true },
    { id: "en_retard", libelle: $localize`:accord avec « facture fournisseur »|Onglet de liste:En retard`, filtre: (e) => e.enRetard },
    { id: "semaine", libelle: $localize`:Onglet de liste, échéance dans les 7 jours:Dans les 7 jours`, filtre: (e) => !e.enRetard && e.dateEcheance <= dans7Jours() },
  ];

  private readonly pdp = inject(PdpService);

  constructor() {
    void this.charger();
    // Les factures reçues par la plateforme arrivent aussi en ouvrant les factures à payer (7E).
    void this.pdp.synchroniserRecuesSiBesoin();
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      this.chargement.set(false);
      return;
    }
    try {
      const [echeances, banques] = await Promise.all([this.service.echeancesOuvertes(), this.parametres.listerBanques()]);
      this.echeances.set(echeances);
      this.banques.set(banques);
      this.banqueId = banques.find((b) => b.parDefaut && b.iban)?.id ?? banques.find((b) => b.actif && b.iban)?.id ?? null;
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected ouvrir(e: EcheanceFournisseur): void {
    void this.router.navigate([this.routeFactures, e.documentId]);
  }

  /** « Payer la sélection » : le formulaire de paiement, ces factures cochées. */
  protected payer(): void {
    void this.router.navigate(["/paiements-fournisseurs", "nouveau"], { queryParams: { factures: this.selection().map((e) => e.documentId).join(",") } });
  }

  protected ouvrirVirement(): void {
    this.erreur.set(null);
    this.virement.set(true);
  }

  /** Un paiement par fournisseur et le fichier pain.001 : la fiche du virement s'ouvre. */
  protected async preparerVirement(): Promise<void> {
    this.envoi.set(true);
    this.erreur.set(null);
    try {
      const v = await this.service.preparerVirement({
        banqueId: this.banqueId,
        dateExecution: this.dateExecution,
        echeances: this.selection().map((e) => ({ echeanceId: e.id, montant: e.reste })),
      });
      await this.router.navigate(["/virements-sepa", v.id]);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
