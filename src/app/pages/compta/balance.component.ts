import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { Router } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { Balance, FiltreEtat, GenreEtat, LigneBalance, periodeParDefaut } from "../../core/compta/compta.model";
import { ComptaService } from "../../core/compta/compta.service";
import type { Apercu } from "../../core/impression/impression.service";
import { jourIso } from "../../core/reglements/reglements.logique";
import { PeriodeEtatComponent } from "../../shared/compta/periode-etat";
import { IconComponent } from "../../shared/icon.component";
import { ApercuPdfComponent } from "../../shared/impression/apercu-pdf";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { OngletsComponent } from "../../shared/ui/onglets";

const TITRES: Record<GenreEtat, string> = {
  generale: $localize`:balance comptable|Titre de l'état:Balance générale`,
  clients: $localize`:balance comptable|Titre de l'état:Balance des clients`,
  fournisseurs: $localize`:balance comptable|Titre de l'état:Balance des fournisseurs`,
};

/**
 * Comptabilité › États › « Balance » (étape 10C) : pour chaque compte (ou client, ou fournisseur),
 * le solde d'ouverture, les mouvements de la période et le solde de clôture, du côté où ils
 * tombent ; sous-totaux par classe pour la balance générale.
 */
@Component({
  selector: "app-balance",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [CurrencyPipe, IconComponent, PageHeaderComponent, PeriodeEtatComponent, ListeComponent, ListeVideDirective, ApercuPdfComponent, OngletsComponent],
  template: `
    <app-page-header [title]="titre()" subtitle="Soldes d'ouverture, mouvements et soldes de clôture sur la période." i18n-subtitle="solde comptable|Sous-titre de la balance">
      <button type="button" class="btn btn-secondary" data-action="apercu-etat" [disabled]="!balance()" (click)="ouvrirApercu()">
        <app-icon name="printer" class="size-4" />
        <ng-container i18n>Aperçu et impression</ng-container>
      </button>
    </app-page-header>
    <app-onglets class="mb-4" libelle="Balances" i18n-libelle="balance comptable|Libellé accessible des onglets" parametre="genre" [onglets]="onglets" [actif]="genre()" (actifChange)="changerGenre($any($event))" />
    <app-periode-etat [(du)]="du" [(au)]="au" [(validees)]="validees" (changer)="charger()">
      @if (genre() === "generale") {
        <label class="flex flex-col gap-1 text-zinc-600">
          <ng-container i18n="Début d'une plage de numéros de compte">Du compte</ng-container>
          <input class="input w-28 font-mono" data-champ="compteDe" placeholder="1" [value]="compteDe()" (change)="compteDe.set($any($event.target).value.trim()); charger()" />
        </label>
        <label class="flex flex-col gap-1 text-zinc-600">
          <ng-container i18n="Fin d'une plage de numéros de compte">Au compte</ng-container>
          <input class="input w-28 font-mono" data-champ="compteA" placeholder="8" [value]="compteA()" (change)="compteA.set($any($event.target).value.trim()); charger()" />
        </label>
      }
    </app-periode-etat>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <app-liste
      [cle]="'balance-' + genre()"
      [titreExport]="titre()"
      placeholderRecherche="Compte, intitulé…"
      i18n-placeholderRecherche
      [colonnes]="colonnes()"
      [lignes]="balance()?.lignes ?? []"
      [cleLigne]="cle"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appListeVide>
        <p class="px-6 py-16 text-center text-sm text-zinc-500" i18n>Aucun compte mouvementé sur la période.</p>
      </ng-template>
    </app-liste>
    @if (balance(); as b) {
      @if (b.classes.length) {
        <section class="card mt-4 overflow-x-auto" data-balance="classes">
          <table class="data-table">
            <thead>
              <tr>
                <th scope="col" i18n="Classe de comptes du plan comptable">Classe</th>
                <th scope="col" class="text-right" i18n="Colonne, solde d'ouverture au débit">Ouverture débit</th>
                <th scope="col" class="text-right" i18n="Colonne, solde d'ouverture au crédit">Ouverture crédit</th>
                <th scope="col" class="text-right" i18n="Colonne, total des mouvements au débit">Mouvements débit</th>
                <th scope="col" class="text-right" i18n="Colonne, total des mouvements au crédit">Mouvements crédit</th>
                <th scope="col" class="text-right" i18n="solde comptable|Colonne">Solde débiteur</th>
                <th scope="col" class="text-right" i18n="solde comptable|Colonne">Solde créditeur</th>
              </tr>
            </thead>
            <tbody>
              @for (c of b.classes; track c.classe) {
                <tr [attr.data-classe]="c.classe">
                  <td>{{ c.classe }} · {{ c.libelle }}</td>
                  <td class="text-right tabular-nums">{{ euros(c.ouvertureDebit) | currency: "EUR" }}</td>
                  <td class="text-right tabular-nums">{{ euros(c.ouvertureCredit) | currency: "EUR" }}</td>
                  <td class="text-right tabular-nums">{{ euros(c.debit) | currency: "EUR" }}</td>
                  <td class="text-right tabular-nums">{{ euros(c.credit) | currency: "EUR" }}</td>
                  <td class="text-right tabular-nums">{{ euros(c.soldeDebit) | currency: "EUR" }}</td>
                  <td class="text-right tabular-nums">{{ euros(c.soldeCredit) | currency: "EUR" }}</td>
                </tr>
              }
            </tbody>
          </table>
        </section>
      }
      <p class="mt-2 text-xs text-zinc-500" i18n="clôture de l'exercice|Aide sous la balance">
        Les comptes de charges et de produits repartent de zéro au début de l'exercice : tant que l'exercice précédent n'est pas clôturé, les
        soldes d'ouverture ne s'équilibrent pas. Double-cliquez sur un compte pour en voir les mouvements.
      </p>
    }
    @if (apercu(); as a) {
      <app-apercu-pdf [chargeur]="a" [enregistrable]="true" (fermer)="apercu.set(null)" />
    }
  `,
})
export class BalanceComponent {
  private readonly service = inject(ComptaService);
  private readonly router = inject(Router);

  protected readonly du = signal("");
  protected readonly au = signal("");
  protected readonly validees = signal(false);
  protected readonly genre = signal<GenreEtat>("generale");
  protected readonly compteDe = signal("");
  protected readonly compteA = signal("");
  protected readonly balance = signal<Balance | null>(null);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly apercu = signal<(() => Promise<Apercu>) | null>(null);

  protected readonly euros = euros;
  protected readonly cle = (l: LigneBalance) => l.numero;
  protected readonly titre = computed(() => TITRES[this.genre()]);
  protected readonly onglets = [
    { id: "generale", libelle: $localize`:accord avec « balance »|Onglet de la balance générale:Générale` },
    { id: "clients", libelle: $localize`:Onglet de la balance des clients:Clients` },
    { id: "fournisseurs", libelle: $localize`:Onglet de la balance des fournisseurs:Fournisseurs` },
  ];

  protected readonly colonnes = computed<ColonneListe<LigneBalance>[]>(() => [
    { id: "numero", libelle: this.genre() === "generale" ? $localize`:Colonne, numéro de compte:Compte` : $localize`:Colonne, code du client ou du fournisseur:Code`, valeur: (l) => l.numero, largeur: "w-28", masquable: false },
    { id: "libelle", libelle: $localize`:Colonne, intitulé du compte:Intitulé`, valeur: (l) => l.libelle, masquable: false },
    { id: "ouvertureDebit", libelle: $localize`:Colonne, solde d'ouverture au débit:Ouverture débit`, type: "montant", valeur: (l) => euros(l.ouvertureDebit), total: true, largeur: "w-32" },
    { id: "ouvertureCredit", libelle: $localize`:Colonne, solde d'ouverture au crédit:Ouverture crédit`, type: "montant", valeur: (l) => euros(l.ouvertureCredit), total: true, largeur: "w-32" },
    { id: "debit", libelle: $localize`:Colonne, total des mouvements au débit:Mouvements débit`, type: "montant", valeur: (l) => euros(l.debit), total: true, largeur: "w-32" },
    { id: "credit", libelle: $localize`:Colonne, total des mouvements au crédit:Mouvements crédit`, type: "montant", valeur: (l) => euros(l.credit), total: true, largeur: "w-32" },
    { id: "soldeDebit", libelle: $localize`:solde comptable|Colonne:Solde débiteur`, type: "montant", valeur: (l) => euros(l.soldeDebit), total: true, largeur: "w-32" },
    { id: "soldeCredit", libelle: $localize`:solde comptable|Colonne:Solde créditeur`, type: "montant", valeur: (l) => euros(l.soldeCredit), total: true, largeur: "w-32" },
  ]);

  constructor() {
    void this.demarrer();
  }

  private async demarrer(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    try {
      const ref = await this.service.referentiel();
      const p = periodeParDefaut(ref.exercice, jourIso());
      this.du.set(p.du);
      this.au.set(p.au);
      await this.charger();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected changerGenre(genre: GenreEtat): void {
    this.genre.set(genre);
    void this.charger();
  }

  private filtre(): FiltreEtat {
    const general = this.genre() === "generale";
    return {
      du: this.du(),
      au: this.au(),
      validees: this.validees(),
      genre: this.genre(),
      compteDe: general ? this.compteDe() || null : null,
      compteA: general ? this.compteA() || null : null,
    };
  }

  protected async charger(): Promise<void> {
    if (!this.du()) return;
    this.chargement.set(true);
    try {
      this.balance.set(await this.service.balance(this.filtre()));
      this.erreur.set(null);
    } catch (e) {
      this.balance.set(null);
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected ouvrirApercu(): void {
    const f = this.filtre();
    this.apercu.set(() => this.service.apercu("balance", f));
  }

  /** Les mouvements du compte (ou du tiers) sur la même période. */
  protected ouvrir(l: LigneBalance): void {
    void this.router.navigate(["/consultation-compte"], {
      queryParams: {
        compte: l.clientId === null && l.fournisseurId === null ? l.numero : null,
        client: l.clientId,
        fournisseur: l.fournisseurId,
        du: this.du(),
        au: this.au(),
      },
    });
  }
}
