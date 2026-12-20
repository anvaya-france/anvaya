import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { formaterDate } from "../../core/i18n/dates";
import type { Apercu } from "../../core/impression/impression.service";
import { jourIso, libelleRetard } from "../../core/reglements/reglements.logique";
import { Debiteur } from "../../core/reglements/reglements.model";
import { ReglementsService } from "../../core/reglements/reglements.service";
import { IconComponent } from "../../shared/icon.component";
import { ApercuPdfComponent } from "../../shared/impression/apercu-pdf";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";

/**
 * Trésorerie › Clients › Débiteurs (OpenConcerto `customer.dept.list`) : à une date, les
 * clients qui doivent quelque chose, le plus échu d'abord, avec leur retard, leur délai moyen de
 * paiement, leur dernier règlement et leur dernière relance. Actions : relevé, encaisser, relancer.
 */
@Component({
  selector: "app-debiteurs",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [CurrencyPipe, RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective, ApercuPdfComponent],
  template: `
    <app-page-header
      title="Débiteurs"
      i18n-title="Titre de la page, clients qui doivent de l'argent"
      subtitle="Clients qui doivent de l'argent, le plus échu d'abord."
      i18n-subtitle="Sous-titre de la page"
    >
      <label class="flex items-center gap-2 text-sm text-zinc-600">
        <ng-container i18n="Date à laquelle l'état est calculé">Au</ng-container>
        <input type="date" class="input w-auto" data-champ="au" [value]="au()" (change)="changerAu($any($event.target).value)" />
      </label>
      <button type="button" class="btn btn-secondary" data-action="apercu-debiteurs" [disabled]="chargement()" (click)="ouvrirApercu()">
        <app-icon name="printer" class="size-4" />
        <ng-container i18n="Bouton">Aperçu et impression</ng-container>
      </button>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <dl class="mb-6 grid gap-4 sm:grid-cols-3" data-debiteurs="totaux">
      <div class="card p-5">
        <dt class="text-sm text-zinc-500" i18n="Total de ce que doivent les clients">Total dû</dt>
        <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="du">{{ euros(totalDu()) | currency }}</dd>
      </div>
      <div class="card p-5">
        <dt class="text-sm text-zinc-500" i18n="Part du reste dû dont l'échéance est passée">Dont échu</dt>
        <dd class="mt-1 text-xl font-semibold text-rose-700 tabular-nums" data-total="echu">{{ euros(totalEchu()) | currency }}</dd>
      </div>
      <div class="card p-5">
        <dt class="text-sm text-zinc-500" i18n="Nombre de clients débiteurs">Débiteurs</dt>
        <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="nombre">{{ debiteurs().length }}</dd>
      </div>
    </dl>
    <app-liste
      cle="debiteurs"
      [titreExport]="titreExport()"
      placeholderRecherche="Client, code, téléphone…"
      i18n-placeholderRecherche
      [colonnes]="colonnes"
      [lignes]="debiteurs()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appCellule="client" let-d>
        <a [routerLink]="['/clients', d.clientId]" [queryParams]="{ onglet: 'compte' }" class="font-medium text-zinc-900 hover:underline" (click)="$event.stopPropagation()">{{ d.clientNom }}</a>
        <p class="font-mono text-xs text-zinc-500">{{ d.clientCode }}</p>
        @if (d.litige) {
          <p class="text-xs font-medium text-rose-700" i18n="Le client conteste une facture">Facture en litige</p>
        }
        @if (d.relancesSuspendues) {
          <p class="text-xs text-zinc-500" i18n="Ce client n'est plus relancé">Relances suspendues</p>
        }
        @if (d.encoursMax !== null && d.solde > d.encoursMax) {
          <p class="text-xs font-medium text-amber-700" i18n="Entre parenthèses, l'encours maximal autorisé pour ce client">Au-delà de l'encours autorisé ({{ euros(d.encoursMax) | currency // i18n(ph="encoursMax") }})</p>
        }
      </ng-template>
      <ng-template appCellule="retardMax" let-d>
        @if (d.retardMax) {
          <span class="text-sm font-medium text-rose-700" [attr.title]="retard(d.retardMax)" i18n="Jours de retard, j abrège jours">{{ d.retardMax // i18n(ph="jours") }} j</span>
        } @else {
          <span class="text-xs text-zinc-400" i18n="Échéance pas encore atteinte">À échoir</span>
        }
      </ng-template>
      <ng-template appCellule="actions" let-d>
        <div class="flex justify-end gap-1">
          <a
            [routerLink]="['/releve-client']"
            [queryParams]="{ client: d.clientId, mode: 'situation', au: au() }"
            class="btn-icon p-1.5"
            [attr.aria-label]="textes.releveDe(d.clientNom)"
            title="Relevé de compte"
            i18n-title="Bouton d'une ligne"
            data-action="releve"
            (click)="$event.stopPropagation()"
          >
            <app-icon name="file-text" class="size-4" />
          </a>
          <a
            [routerLink]="['/encaissements', 'nouveau']"
            [queryParams]="{ client: d.clientId }"
            class="btn-icon p-1.5"
            [attr.aria-label]="textes.encaisser(d.clientNom)"
            title="Enregistrer un règlement"
            i18n-title="règlement client|Bouton d'une ligne"
            data-action="encaisser"
            (click)="$event.stopPropagation()"
          >
            <app-icon name="euro" class="size-4" />
          </a>
          @if (d.echu > 0 && !d.relancesSuspendues) {
            <a
              [routerLink]="['/relances', 'a-faire']"
              [queryParams]="{ client: d.clientId }"
              class="btn-icon p-1.5"
              [attr.aria-label]="textes.relancer(d.clientNom)"
              title="Relancer"
              i18n-title="Bouton d'une ligne"
              data-action="relancer"
              (click)="$event.stopPropagation()"
            >
              <app-icon name="send" class="size-4" />
            </a>
          }
        </div>
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-emerald-50 text-emerald-600">
            <app-icon name="check-circle" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900" i18n="Liste vide">Aucun client ne doit d'argent à cette date</p>
        </div>
      </ng-template>
    </app-liste>
    @if (apercu(); as c) {
      <app-apercu-pdf [chargeur]="c" [enregistrable]="true" (fermer)="apercu.set(null)" />
    }
  `,
})
export class DebiteursComponent {
  private readonly service = inject(ReglementsService);
  private readonly router = inject(Router);

  protected readonly au = signal(jourIso());
  protected readonly debiteurs = signal<Debiteur[]>([]);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly apercu = signal<(() => Promise<Apercu>) | null>(null);
  protected readonly cle = (d: Debiteur) => d.clientId;
  protected readonly euros = euros;
  protected readonly retard = libelleRetard;
  protected readonly titreExport = computed(() => $localize`:Titre du fichier exporté:Débiteurs au ${formaterDate(this.au())}:date:`);
  protected readonly textes = {
    releveDe: (client: string) => $localize`:Libellé accessible du bouton qui ouvre le relevé de compte:Relevé de ${client}:client:`,
    encaisser: (client: string) => $localize`:Libellé accessible du bouton qui enregistre un règlement:Encaisser ${client}:client:`,
    relancer: (client: string) => $localize`:Libellé accessible du bouton qui relance le client:Relancer ${client}:client:`,
  };

  protected readonly totalDu = computed(() => this.debiteurs().reduce((s, d) => s + d.du, 0));
  protected readonly totalEchu = computed(() => this.debiteurs().reduce((s, d) => s + d.echu, 0));

  protected readonly colonnes: ColonneListe<Debiteur>[] = [
    { id: "client", libelle: $localize`:Colonne:Client`, valeur: (d) => d.clientNom, recherche: (d) => `${d.clientCode} ${d.telephone ?? ""} ${d.email ?? ""}`, masquable: false },
    { id: "telephone", libelle: $localize`:Colonne:Téléphone`, valeur: (d) => d.telephone, largeur: "w-36" },
    { id: "du", libelle: $localize`:Colonne, montant dû:Dû`, type: "montant", valeur: (d) => euros(d.du), total: true, largeur: "w-32" },
    { id: "echu", libelle: $localize`:Colonne, montant dû dont l'échéance est passée:Échu`, type: "montant", valeur: (d) => euros(d.echu), total: true, largeur: "w-32" },
    { id: "credits", libelle: $localize`:Colonne, crédits du client pas encore utilisés:Crédits`, type: "montant", valeur: (d) => euros(d.credits), total: true, largeur: "w-28", visible: false },
    { id: "solde", libelle: $localize`:solde comptable|Colonne:Solde`, type: "montant", valeur: (d) => euros(d.solde), total: true, largeur: "w-32", visible: false },
    { id: "nombreFactures", libelle: $localize`:Colonne, nombre de factures dues:Factures`, type: "nombre", valeur: (d) => d.nombreFactures, total: true, largeur: "w-24" },
    { id: "plusAncienne", libelle: $localize`:échéance (date)|Colonne:Plus ancienne échéance`, type: "date", valeur: (d) => d.plusAncienneEcheance, largeur: "w-32" },
    { id: "retardMax", libelle: $localize`:Colonne, plus grand retard en jours:Retard max.`, type: "nombre", valeur: (d) => d.retardMax, largeur: "w-24" },
    { id: "delaiMoyen", libelle: $localize`:Colonne, délai moyen de paiement, j abrège jours:Délai moyen (j)`, type: "nombre", valeur: (d) => d.delaiMoyen, largeur: "w-28" },
    { id: "dernierReglement", libelle: $localize`:règlement client|Colonne, date du dernier règlement:Dernier règlement`, type: "date", valeur: (d) => d.dernierReglement, largeur: "w-32" },
    {
      id: "derniereRelance",
      libelle: $localize`:Colonne:Dernière relance`,
      valeur: (d) =>
        d.derniereRelanceNiveau
          ? $localize`:Niveau et date de la dernière relance:Niveau ${d.derniereRelanceNiveau}:niveau:, ${formaterDate(d.derniereRelanceDate)}:date:`
          : null,
      largeur: "w-40",
    },
    { id: "encoursMax", libelle: $localize`:Colonne, encours maximal autorisé pour le client:Encours autorisé`, type: "montant", valeur: (d) => (d.encoursMax === null ? null : euros(d.encoursMax)), largeur: "w-32", visible: false },
    { id: "actions", libelle: $localize`:Colonne des boutons d'une ligne:Actions`, valeur: () => null, masquable: false, largeur: "w-32" },
  ];

  protected readonly filtres: FiltreRapide<Debiteur>[] = [
    { id: "tous", libelle: $localize`:accord avec « débiteur »|Filtre qui montre tous les débiteurs:Tous`, filtre: () => true },
    { id: "echus", libelle: $localize`:Filtre, clients qui ont un montant échu:Échu`, filtre: (d) => d.echu > 0 },
    { id: "plus_30", libelle: $localize`:Filtre, clients qui ont un retard de plus de 30 jours:Plus de 30 jours`, filtre: (d) => d.retardMax > 30 },
    { id: "plus_90", libelle: $localize`:Filtre, clients qui ont un retard de plus de 90 jours:Plus de 90 jours`, filtre: (d) => d.retardMax > 90 },
    { id: "litige", libelle: $localize`:Facture contestée par le client:En litige`, filtre: (d) => d.litige },
    { id: "encours", libelle: $localize`:Filtre, clients au-delà de leur encours autorisé:Encours dépassé`, filtre: (d) => d.encoursMax !== null && d.solde > d.encoursMax },
  ];

  constructor() {
    void this.charger();
  }

  protected changerAu(au: string): void {
    if (!au) return;
    this.au.set(au);
    void this.charger();
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    this.chargement.set(true);
    try {
      this.debiteurs.set(await this.service.debiteurs(this.au()));
      this.erreur.set(null);
    } catch (e) {
      this.debiteurs.set([]);
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected ouvrirApercu(): void {
    const au = this.au();
    this.apercu.set(() => this.service.apercuDebiteurs(au));
  }

  protected ouvrir(d: Debiteur): void {
    void this.router.navigate(["/clients", d.clientId], { queryParams: { onglet: "compte" } });
  }
}
