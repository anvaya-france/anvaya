import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import {
  CompteMouvemente,
  codeLettrage,
  FiltreEtat,
  MouvementCompte,
  Referentiel,
  periodeParDefaut,
  texteSolde,
  texteTiers,
  tiersSaisi,
} from "../../core/compta/compta.model";
import { ComptaService } from "../../core/compta/compta.service";
import { ExportService, FormatExport } from "../../core/export.service";
import type { Apercu } from "../../core/impression/impression.service";
import { jourIso } from "../../core/reglements/reglements.logique";
import { MenuExportComponent } from "../../shared/compta/menu-export";
import { PeriodeEtatComponent } from "../../shared/compta/periode-etat";
import { IconComponent } from "../../shared/icon.component";
import { ApercuPdfComponent } from "../../shared/impression/apercu-pdf";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { DateAppPipe } from "../../core/i18n/dates";

/**
 * Comptabilité › États › « Consultation de compte » (étape 10C) : les mouvements d'un compte
 * général, d'un client ou d'un fournisseur (ou d'un tiers sur un compte) sur une période, avec le
 * report et le solde progressif. Paramètres d'adresse : `compte`, `client`, `fournisseur`, `du`, `au`.
 */
@Component({
  selector: "app-consultation-compte",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, RouterLink, IconComponent, PageHeaderComponent, PeriodeEtatComponent, MenuExportComponent, ApercuPdfComponent],
  template: `
    <app-page-header
      title="Consultation de compte"
      i18n-title
      subtitle="Les mouvements d'un compte, d'un client ou d'un fournisseur, avec le solde ligne après ligne."
      i18n-subtitle="solde comptable|Sous-titre de la consultation de compte"
    >
      <app-menu-export [desactive]="!resultat()" (exporter)="exporter($event)" />
      <button type="button" class="btn btn-secondary" data-action="apercu-etat" [disabled]="!resultat()" (click)="ouvrirApercu()">
        <app-icon name="printer" class="size-4" />
        <ng-container i18n>Aperçu et impression</ng-container>
      </button>
    </app-page-header>
    <app-periode-etat [(du)]="du" [(au)]="au" [(validees)]="validees" (changer)="charger()">
      <label class="flex flex-col gap-1 text-zinc-600">
        <ng-container i18n="Champ, numéro de compte général">Compte</ng-container>
        <input class="input w-36 font-mono" list="comptes-consultation" autocomplete="off" data-champ="compte" placeholder="512" [value]="compte()" (change)="poserCompte($any($event.target).value)" />
      </label>
      <label class="flex flex-col gap-1 text-zinc-600">
        <ng-container i18n>Client ou fournisseur</ng-container>
        <input class="input w-64" list="tiers-consultation" autocomplete="off" data-champ="tiers" placeholder="Code ou nom" i18n-placeholder [value]="tiersTexte()" (change)="poserTiers($any($event.target).value)" />
      </label>
    </app-periode-etat>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    @if (resultat(); as c) {
      <section class="card overflow-x-auto" data-etat="consultation">
        <div class="flex flex-wrap items-baseline justify-between gap-2 border-b border-zinc-200 px-5 py-3">
          <h2 class="font-semibold text-zinc-900" data-consultation="titre">
            <span class="font-mono">{{ c.numero }}</span> ·
            @if (c.clientId) {
              <a [routerLink]="['/clients', c.clientId]" class="hover:underline">{{ c.libelle }}</a>
            } @else if (c.fournisseurId) {
              <a [routerLink]="['/fournisseurs', c.fournisseurId]" class="hover:underline">{{ c.libelle }}</a>
            } @else {
              {{ c.libelle }}
            }
          </h2>
          <p class="text-sm text-zinc-600" i18n="solde comptable|Solde du compte à la fin de la période">Solde au {{ au() | dateApp: "courte" // i18n(ph="date") }} : <span class="font-semibold tabular-nums text-zinc-900" data-consultation="solde">{{ solde(c.solde) // i18n(ph="solde") }}</span></p>
        </div>
        <table class="data-table">
          <thead>
            <tr>
              <th scope="col" class="w-28" i18n>Date</th>
              <th scope="col" class="w-14" i18n="journal comptable|Colonne, Jnl abrège journal">Jnl</th>
              <th scope="col" class="w-36" i18n="Colonne, pièce comptable">Pièce</th>
              @if (parTiers()) {
                <th scope="col" class="w-24" i18n="Colonne, numéro de compte">Compte</th>
              }
              <th scope="col" i18n="Colonne">Libellé</th>
              <th scope="col" class="w-28" i18n="échéance (date)|Colonne">Échéance</th>
              <th scope="col" class="w-14" i18n="Colonne, Let. abrège lettrage">Let.</th>
              <th scope="col" class="w-32 text-right" i18n="Colonne">Débit</th>
              <th scope="col" class="w-32 text-right" i18n="Colonne">Crédit</th>
              <th scope="col" class="w-36 text-right" i18n="solde comptable|Colonne">Solde</th>
            </tr>
          </thead>
          <tbody>
            <tr class="text-zinc-500" data-consultation="report">
              <td>{{ du() | dateApp: "courte" }}</td>
              <td></td>
              <td></td>
              @if (parTiers()) {
                <td></td>
              }
              <td i18n="solde comptable|Ligne du solde reporté au début de la période">Report au {{ du() | dateApp: "courte" // i18n(ph="date") }}</td>
              <td></td>
              <td></td>
              <td class="text-right tabular-nums">{{ c.report > 0 ? (euros(c.report) | currency: "EUR") : "" }}</td>
              <td class="text-right tabular-nums">{{ c.report < 0 ? (euros(-c.report) | currency: "EUR") : "" }}</td>
              <td class="text-right tabular-nums">{{ solde(c.report) }}</td>
            </tr>
            @for (m of c.mouvements; track $index) {
              <tr [attr.data-mouvement]="m.pieceRef" [class.text-zinc-500]="!m.validee">
                <td>{{ m.date | dateApp: "courte" }}</td>
                <td class="font-mono text-xs">{{ m.journal }}</td>
                <td><a [routerLink]="['/ecritures', m.ecritureId]" class="text-brand-700 hover:underline">{{ m.pieceRef }}</a></td>
                @if (parTiers()) {
                  <td class="font-mono text-xs">{{ m.compte }}</td>
                }
                <td class="text-sm text-zinc-900">
                  {{ m.libelle }}
                  @if (m.tiersCode && !parTiers()) {
                    <span class="ml-1 text-xs text-zinc-500">{{ m.tiersCode }}</span>
                  }
                </td>
                <td class="text-sm">{{ m.echeance ? (m.echeance | dateApp: "courte") : "" }}</td>
                <td class="font-mono text-xs" [class.text-amber-700]="m.lettragePartiel" [attr.data-lettrage]="m.lettrage ?? ''">{{ code(m.lettrage, m.lettragePartiel) }}</td>
                <td class="text-right tabular-nums">{{ m.debit ? (euros(m.debit) | currency: "EUR") : "" }}</td>
                <td class="text-right tabular-nums">{{ m.credit ? (euros(m.credit) | currency: "EUR") : "" }}</td>
                <td class="text-right tabular-nums">{{ solde(m.solde) }}</td>
              </tr>
            } @empty {
              <tr>
                <td [attr.colspan]="parTiers() ? 10 : 9" class="py-8 text-center text-sm text-zinc-500" i18n>Aucun mouvement sur la période.</td>
              </tr>
            }
          </tbody>
          <tfoot>
            <tr class="font-medium">
              <td [attr.colspan]="parTiers() ? 7 : 6" i18n>Total de la période</td>
              <td class="text-right tabular-nums" data-total="debit">{{ euros(c.debit) | currency: "EUR" }}</td>
              <td class="text-right tabular-nums" data-total="credit">{{ euros(c.credit) | currency: "EUR" }}</td>
              <td class="text-right tabular-nums" data-total="solde">{{ solde(c.solde) }}</td>
            </tr>
          </tfoot>
        </table>
        <p class="border-t border-zinc-200 px-5 py-2 text-xs text-zinc-500" i18n="validation des écritures|Aide sous la consultation de compte">
          En gris : écritures pas encore validées. Les comptes de charges et de produits repartent de zéro au début de l'exercice.
        </p>
      </section>
    } @else if (!erreur()) {
      <p class="card px-6 py-12 text-center text-sm text-zinc-500" i18n>Choisissez un compte, un client ou un fournisseur.</p>
    }
    @if (ref(); as r) {
      <datalist id="comptes-consultation">
        @for (c of r.comptes; track c.numero) {
          <option [value]="c.numero">{{ c.numero }} · {{ c.libelle }}</option>
        }
      </datalist>
      <datalist id="tiers-consultation">
        @for (t of r.tiers; track t.genre + t.id) {
          <option [value]="texte(t)">
            @if (t.genre === "client") {
              <ng-container i18n="Genre du tiers dans une liste de choix">Client</ng-container>
            } @else {
              <ng-container i18n="Genre du tiers dans une liste de choix">Fournisseur</ng-container>
            }
          </option>
        }
      </datalist>
    }
    @if (apercu(); as a) {
      <app-apercu-pdf [chargeur]="a" [enregistrable]="true" (fermer)="apercu.set(null)" />
    }
  `,
})
export class ConsultationCompteComponent {
  private readonly service = inject(ComptaService);
  private readonly exports = inject(ExportService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);

  protected readonly ref = signal<Referentiel | null>(null);
  protected readonly du = signal("");
  protected readonly au = signal("");
  protected readonly validees = signal(false);
  protected readonly compte = signal("");
  protected readonly clientId = signal<number | null>(null);
  protected readonly fournisseurId = signal<number | null>(null);
  protected readonly resultat = signal<CompteMouvemente | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly apercu = signal<(() => Promise<Apercu>) | null>(null);

  protected readonly euros = euros;
  protected readonly solde = texteSolde;
  protected readonly code = codeLettrage;
  protected readonly texte = texteTiers;
  /** Un tiers sur tous ses comptes : la colonne du compte. */
  protected readonly parTiers = computed(() => !this.compte() && (this.clientId() !== null || this.fournisseurId() !== null));
  protected readonly tiersTexte = computed(() => {
    const t = this.ref()?.tiers.find((x) => (x.genre === "client" ? x.id === this.clientId() : x.id === this.fournisseurId()));
    return t ? texteTiers(t) : "";
  });

  constructor() {
    const q = this.route.snapshot.queryParamMap;
    this.compte.set(q.get("compte") ?? "");
    this.clientId.set(q.get("client") ? Number(q.get("client")) : null);
    this.fournisseurId.set(q.get("fournisseur") ? Number(q.get("fournisseur")) : null);
    void this.demarrer(q.get("du"), q.get("au"));
  }

  private async demarrer(du: string | null, au: string | null): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    try {
      const ref = await this.service.referentiel();
      this.ref.set(ref);
      const p = periodeParDefaut(ref.exercice, jourIso());
      this.du.set(du ?? p.du);
      this.au.set(au ?? p.au);
      await this.charger();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected poserCompte(valeur: string): void {
    this.compte.set(valeur.split("·")[0].trim());
    void this.charger();
  }

  protected poserTiers(valeur: string): void {
    const t = tiersSaisi(this.ref()?.tiers ?? [], null, valeur);
    this.clientId.set(t?.genre === "client" ? t.id : null);
    this.fournisseurId.set(t?.genre === "fournisseur" ? t.id : null);
    void this.charger();
  }

  private filtre(): FiltreEtat {
    return {
      du: this.du(),
      au: this.au(),
      validees: this.validees(),
      compte: this.compte() || null,
      clientId: this.clientId(),
      fournisseurId: this.fournisseurId(),
    };
  }

  protected async charger(): Promise<void> {
    const f = this.filtre();
    void this.router.navigate([], {
      queryParams: { compte: f.compte, client: f.clientId, fournisseur: f.fournisseurId, du: f.du, au: f.au },
      replaceUrl: true,
    });
    if (!f.compte && f.clientId === null && f.fournisseurId === null) {
      this.resultat.set(null);
      return;
    }
    try {
      this.resultat.set(await this.service.consultation(f));
      this.erreur.set(null);
    } catch (e) {
      this.resultat.set(null);
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected ouvrirApercu(): void {
    const f = this.filtre();
    this.apercu.set(() => this.service.apercu("consultation", f));
  }

  protected exporter(format: FormatExport): void {
    const c = this.resultat();
    if (!c) return;
    const colonnes: ColonneListe<MouvementCompte>[] = [
      { id: "date", libelle: $localize`:Colonne:Date`, type: "date", valeur: (m) => m.date },
      { id: "journal", libelle: $localize`:journal comptable|Colonne:Journal`, valeur: (m) => m.journal },
      { id: "piece", libelle: $localize`:Colonne, pièce comptable:Pièce`, valeur: (m) => m.pieceRef },
      { id: "compte", libelle: $localize`:Colonne, numéro de compte:Compte`, valeur: (m) => m.compte },
      { id: "tiers", libelle: $localize`:Colonne, client ou fournisseur:Tiers`, valeur: (m) => m.tiersCode },
      { id: "libelle", libelle: $localize`:Colonne:Libellé`, valeur: (m) => m.libelle },
      { id: "echeance", libelle: $localize`:échéance (date)|Colonne:Échéance`, type: "date", valeur: (m) => m.echeance },
      { id: "lettrage", libelle: $localize`:Colonne:Lettrage`, valeur: (m) => codeLettrage(m.lettrage, m.lettragePartiel) },
      { id: "debit", libelle: $localize`:Colonne:Débit`, type: "montant", valeur: (m) => euros(m.debit) },
      { id: "credit", libelle: $localize`:Colonne:Crédit`, type: "montant", valeur: (m) => euros(m.credit) },
      { id: "solde", libelle: $localize`:solde comptable|Colonne:Solde`, type: "montant", valeur: (m) => euros(m.solde) },
    ];
    const report: MouvementCompte = {
      ecritureId: 0,
      date: this.du(),
      journal: "",
      pieceRef: "",
      compte: c.numero,
      tiersCode: null,
      libelle: $localize`:solde comptable|Libellé de la ligne du solde reporté, dans l'export:Report`,
      debit: Math.max(c.report, 0),
      credit: Math.max(-c.report, 0),
      solde: c.report,
      echeance: null,
      validee: true,
      lettrage: null,
      lettragePartiel: false,
    };
    void this.exports.exporter(format, $localize`:Titre et nom du fichier exporté:Compte ${c.numero}:numero:`, colonnes, [report, ...c.mouvements]);
  }
}
