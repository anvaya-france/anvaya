import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { CompteMouvemente, FiltreEtat, GenreEtat, GrandLivre, periodeParDefaut, texteSolde } from "../../core/compta/compta.model";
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

/** Ligne exportée du grand livre : un compte et un mouvement (ou son report). */
interface LigneExport {
  numero: string;
  intitule: string;
  date: string;
  journal: string;
  piece: string;
  libelle: string;
  debit: number;
  credit: number;
  solde: number;
}

/**
 * Comptabilité › États › « Grand livre » (étape 10C) : pour chaque compte de la plage (ou chaque
 * client, ou chaque fournisseur), le report, les mouvements de la période et le solde.
 */
@Component({
  selector: "app-grand-livre",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, RouterLink, IconComponent, PageHeaderComponent, PeriodeEtatComponent, MenuExportComponent, ApercuPdfComponent],
  template: `
    <app-page-header
      title="Grand livre"
      i18n-title="Titre de l'état comptable"
      subtitle="Chaque compte avec son report, ses mouvements et son solde sur la période."
      i18n-subtitle="solde comptable|Sous-titre du grand livre"
    >
      <app-menu-export [desactive]="!gl()" (exporter)="exporter($event)" />
      <button type="button" class="btn btn-secondary" data-action="apercu-etat" [disabled]="!gl()" (click)="ouvrirApercu()">
        <app-icon name="printer" class="size-4" />
        <ng-container i18n>Aperçu et impression</ng-container>
      </button>
    </app-page-header>
    <app-periode-etat [(du)]="du" [(au)]="au" [(validees)]="validees" (changer)="charger()">
      <label class="flex flex-col gap-1 text-zinc-600">
        <ng-container i18n="Champ, genre des comptes du grand livre">Comptes</ng-container>
        <select class="input w-44" data-champ="genre" (change)="genre.set($any($event.target).value); charger()">
          <option value="generale" [selected]="genre() === 'generale'" i18n="accord avec « compte »|Comptes généraux">Généraux</option>
          <option value="clients" [selected]="genre() === 'clients'" i18n="Comptes des clients">Clients</option>
          <option value="fournisseurs" [selected]="genre() === 'fournisseurs'" i18n="Comptes des fournisseurs">Fournisseurs</option>
        </select>
      </label>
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
    @if (gl(); as g) {
      <section class="card overflow-x-auto" data-etat="grand-livre">
        <table class="data-table">
          <thead>
            <tr>
              <th scope="col" class="w-28" i18n>Date</th>
              <th scope="col" class="w-14" i18n="journal comptable|Colonne, Jnl abrège journal">Jnl</th>
              <th scope="col" class="w-36" i18n="Colonne, pièce comptable">Pièce</th>
              <th scope="col" i18n="Colonne">Libellé</th>
              <th scope="col" class="w-32 text-right" i18n="Colonne">Débit</th>
              <th scope="col" class="w-32 text-right" i18n="Colonne">Crédit</th>
              <th scope="col" class="w-36 text-right" i18n="solde comptable|Colonne">Solde</th>
            </tr>
          </thead>
          @for (c of g.comptes; track c.numero) {
            <tbody [attr.data-compte-gl]="c.numero">
              <tr class="bg-zinc-50">
                <th scope="rowgroup" colspan="7" class="text-left">
                  <a [routerLink]="'/consultation-compte'" [queryParams]="consultation(c)" class="font-semibold text-zinc-900 hover:underline">
                    <span class="font-mono">{{ c.numero }}</span> · {{ c.libelle }}
                  </a>
                </th>
              </tr>
              <tr class="text-zinc-500">
                <td>{{ du() | dateApp: "courte" }}</td>
                <td></td>
                <td></td>
                <td i18n="solde comptable|Ligne du solde reporté au début de la période">Report</td>
                <td class="text-right tabular-nums">{{ c.report > 0 ? (euros(c.report) | currency: "EUR") : "" }}</td>
                <td class="text-right tabular-nums">{{ c.report < 0 ? (euros(-c.report) | currency: "EUR") : "" }}</td>
                <td class="text-right tabular-nums">{{ solde(c.report) }}</td>
              </tr>
              @for (m of c.mouvements; track $index) {
                <tr [class.text-zinc-500]="!m.validee">
                  <td>{{ m.date | dateApp: "courte" }}</td>
                  <td class="font-mono text-xs">{{ m.journal }}</td>
                  <td><a [routerLink]="['/ecritures', m.ecritureId]" class="text-brand-700 hover:underline">{{ m.pieceRef }}</a></td>
                  <td class="text-sm text-zinc-900">
                    {{ m.libelle }}
                    @if (m.tiersCode && genre() === "generale") {
                      <span class="ml-1 text-xs text-zinc-500">{{ m.tiersCode }}</span>
                    }
                  </td>
                  <td class="text-right tabular-nums">{{ m.debit ? (euros(m.debit) | currency: "EUR") : "" }}</td>
                  <td class="text-right tabular-nums">{{ m.credit ? (euros(m.credit) | currency: "EUR") : "" }}</td>
                  <td class="text-right tabular-nums">{{ solde(m.solde) }}</td>
                </tr>
              }
              <tr class="font-medium">
                <td colspan="4" class="text-right" i18n="Total d'un compte">Total {{ c.numero // i18n(ph="compte") }}</td>
                <td class="text-right tabular-nums">{{ euros(c.debit) | currency: "EUR" }}</td>
                <td class="text-right tabular-nums">{{ euros(c.credit) | currency: "EUR" }}</td>
                <td class="text-right tabular-nums" data-solde-gl>{{ solde(c.solde) }}</td>
              </tr>
            </tbody>
          } @empty {
            <tbody>
              <tr>
                <td colspan="7" class="py-8 text-center text-sm text-zinc-500" i18n>Aucun compte mouvementé sur la période.</td>
              </tr>
            </tbody>
          }
          <tfoot>
            <tr class="font-semibold">
              <td colspan="4" i18n="Total du grand livre">{g.comptes.length, plural, one {Total général ({{ g.comptes.length }} compte)} other {Total général ({{ g.comptes.length }} comptes)}}</td>
              <td class="text-right tabular-nums" data-total="debit">{{ euros(g.debit) | currency: "EUR" }}</td>
              <td class="text-right tabular-nums" data-total="credit">{{ euros(g.credit) | currency: "EUR" }}</td>
              <td></td>
            </tr>
          </tfoot>
        </table>
        <p class="border-t border-zinc-200 px-5 py-2 text-xs text-zinc-500" i18n="validation des écritures|Aide sous le grand livre">
          En gris : écritures pas encore validées. Les comptes de charges et de produits repartent de zéro au début de l'exercice.
        </p>
      </section>
    }
    @if (apercu(); as a) {
      <app-apercu-pdf [chargeur]="a" [enregistrable]="true" (fermer)="apercu.set(null)" />
    }
  `,
})
export class GrandLivreComponent {
  private readonly service = inject(ComptaService);
  private readonly exports = inject(ExportService);

  protected readonly du = signal("");
  protected readonly au = signal("");
  protected readonly validees = signal(false);
  protected readonly genre = signal<GenreEtat>("generale");
  protected readonly compteDe = signal("");
  protected readonly compteA = signal("");
  protected readonly gl = signal<GrandLivre | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly apercu = signal<(() => Promise<Apercu>) | null>(null);

  protected readonly euros = euros;
  protected readonly solde = texteSolde;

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
    try {
      this.gl.set(await this.service.grandLivre(this.filtre()));
      this.erreur.set(null);
    } catch (e) {
      this.gl.set(null);
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected consultation(c: CompteMouvemente): Record<string, string | number | null> {
    return {
      compte: c.clientId === null && c.fournisseurId === null ? c.numero : null,
      client: c.clientId,
      fournisseur: c.fournisseurId,
      du: this.du(),
      au: this.au(),
    };
  }

  protected ouvrirApercu(): void {
    const f = this.filtre();
    this.apercu.set(() => this.service.apercu("grand-livre", f));
  }

  protected exporter(format: FormatExport): void {
    const g = this.gl();
    if (!g) return;
    const lignes: LigneExport[] = g.comptes.flatMap((c) => [
      { numero: c.numero, intitule: c.libelle, date: this.du(), journal: "", piece: "", libelle: $localize`:solde comptable|Libellé de la ligne du solde reporté, dans l'export:Report`, debit: Math.max(c.report, 0), credit: Math.max(-c.report, 0), solde: c.report },
      ...c.mouvements.map((m) => ({
        numero: c.numero,
        intitule: c.libelle,
        date: m.date,
        journal: m.journal,
        piece: m.pieceRef,
        libelle: m.tiersCode ? `${m.libelle} (${m.tiersCode})` : m.libelle,
        debit: m.debit,
        credit: m.credit,
        solde: m.solde,
      })),
    ]);
    const colonnes: ColonneListe<LigneExport>[] = [
      { id: "numero", libelle: $localize`:Colonne, numéro de compte:Compte`, valeur: (l) => l.numero },
      { id: "intitule", libelle: $localize`:Colonne, intitulé du compte:Intitulé`, valeur: (l) => l.intitule },
      { id: "date", libelle: $localize`:Colonne:Date`, type: "date", valeur: (l) => l.date },
      { id: "journal", libelle: $localize`:journal comptable|Colonne:Journal`, valeur: (l) => l.journal },
      { id: "piece", libelle: $localize`:Colonne, pièce comptable:Pièce`, valeur: (l) => l.piece },
      { id: "libelle", libelle: $localize`:Colonne:Libellé`, valeur: (l) => l.libelle },
      { id: "debit", libelle: $localize`:Colonne:Débit`, type: "montant", valeur: (l) => euros(l.debit) },
      { id: "credit", libelle: $localize`:Colonne:Crédit`, type: "montant", valeur: (l) => euros(l.credit) },
      { id: "solde", libelle: $localize`:solde comptable|Colonne:Solde`, type: "montant", valeur: (l) => euros(l.solde) },
    ];
    void this.exports.exporter(format, $localize`:Titre de l'état comptable:Grand livre`, colonnes, lignes);
  }
}
