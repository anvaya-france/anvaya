import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import {
  Centralisateur,
  DetailJournal,
  FiltreEtat,
  LigneCentralisateur,
  LigneJournal,
  bornesMois,
  periodeParDefaut,
  texteMois,
} from "../../core/compta/compta.model";
import { ComptaService } from "../../core/compta/compta.service";
import { ExportService, FormatExport } from "../../core/export.service";
import type { Apercu } from "../../core/impression/impression.service";
import { jourIso } from "../../core/reglements/reglements.logique";
import { MenuExportComponent } from "../../shared/compta/menu-export";
import { PeriodeEtatComponent } from "../../shared/compta/periode-etat";
import { IconComponent } from "../../shared/icon.component";
import { ApercuPdfComponent } from "../../shared/impression/apercu-pdf";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { DateAppPipe } from "../../core/i18n/dates";

/**
 * Comptabilité › États › « Journaux » (étape 10C) : le journal centralisateur (total de chaque
 * journal, mois par mois) ; un double-clic montre le détail d'un journal pour ce mois.
 */
@Component({
  selector: "app-journaux-comptables",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, RouterLink, IconComponent, PageHeaderComponent, PeriodeEtatComponent, ListeComponent, ListeVideDirective, MenuExportComponent, ApercuPdfComponent],
  template: `
    <app-page-header title="Journaux" subtitle="Le total de chaque journal mois par mois, et le détail d'un journal.">
      <button type="button" class="btn btn-secondary" data-action="apercu-etat" [disabled]="!centralisateur()" (click)="ouvrirApercu(null)">
        <app-icon name="printer" class="size-4" />
        Imprimer le centralisateur
      </button>
    </app-page-header>
    <app-periode-etat [(du)]="du" [(au)]="au" [(validees)]="validees" (changer)="charger()" />
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <app-liste
      cle="journal-centralisateur"
      titreExport="Journal centralisateur"
      placeholderRecherche="Journal, mois…"
      [colonnes]="colonnes"
      [lignes]="centralisateur()?.lignes ?? []"
      [cleLigne]="cle"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrirJournal($event)"
    >
      <ng-template appListeVide>
        <p class="px-6 py-16 text-center text-sm text-zinc-500">Aucune écriture sur la période.</p>
      </ng-template>
    </app-liste>

    @if (detail(); as d) {
      <section class="card mt-6 overflow-x-auto" data-etat="journal" [attr.data-journal]="d.journal">
        <div class="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-200 px-5 py-3">
          <h2 class="font-semibold text-zinc-900">Journal {{ d.journal }} · {{ d.libelle }} <span class="font-normal text-zinc-500">· {{ periodeDetail() }}</span></h2>
          <div class="flex gap-2">
            <app-menu-export (exporter)="exporter($event)" />
            <button type="button" class="btn btn-secondary" data-action="apercu-journal" (click)="ouvrirApercu(d.journal)">
              <app-icon name="printer" class="size-4" />
              Imprimer
            </button>
          </div>
        </div>
        <table class="data-table">
          <thead>
            <tr>
              <th scope="col" class="w-28">Date</th>
              <th scope="col" class="w-36">Pièce</th>
              <th scope="col" class="w-28">Compte</th>
              <th scope="col" class="w-28">Tiers</th>
              <th scope="col">Libellé</th>
              <th scope="col" class="w-32 text-right">Débit</th>
              <th scope="col" class="w-32 text-right">Crédit</th>
            </tr>
          </thead>
          <tbody>
            @for (l of d.lignes; track $index) {
              <tr [class.text-zinc-500]="!l.validee" [class.border-t-2]="$index > 0 && d.lignes[$index - 1].ecritureId !== l.ecritureId" [class.border-zinc-300]="$index > 0 && d.lignes[$index - 1].ecritureId !== l.ecritureId">
                <td>{{ l.date | dateApp: "courte" }}</td>
                <td><a [routerLink]="['/ecritures', l.ecritureId]" class="text-brand-700 hover:underline">{{ l.pieceRef }}</a></td>
                <td class="font-mono text-xs" [title]="l.compteLibelle">{{ l.compte }}</td>
                <td class="font-mono text-xs">{{ l.tiersCode ?? "" }}</td>
                <td class="text-sm text-zinc-900">{{ l.libelle }}</td>
                <td class="text-right tabular-nums">{{ l.debit ? (euros(l.debit) | currency: "EUR") : "" }}</td>
                <td class="text-right tabular-nums">{{ l.credit ? (euros(l.credit) | currency: "EUR") : "" }}</td>
              </tr>
            }
          </tbody>
          <tfoot>
            <tr class="font-medium">
              <td colspan="5">Total</td>
              <td class="text-right tabular-nums" data-total="debit">{{ euros(d.debit) | currency: "EUR" }}</td>
              <td class="text-right tabular-nums" data-total="credit">{{ euros(d.credit) | currency: "EUR" }}</td>
            </tr>
          </tfoot>
        </table>
      </section>
    }
    @if (apercu(); as a) {
      <app-apercu-pdf [chargeur]="a" [enregistrable]="true" (fermer)="apercu.set(null)" />
    }
  `,
})
export class JournauxComptablesComponent {
  private readonly service = inject(ComptaService);
  private readonly exports = inject(ExportService);

  protected readonly du = signal("");
  protected readonly au = signal("");
  protected readonly validees = signal(false);
  protected readonly centralisateur = signal<Centralisateur | null>(null);
  protected readonly detail = signal<DetailJournal | null>(null);
  /** Période du détail : le mois de la ligne ouverte. */
  private readonly bornesDetail = signal<{ du: string; au: string } | null>(null);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly apercu = signal<(() => Promise<Apercu>) | null>(null);

  protected readonly euros = euros;
  protected readonly cle = (l: LigneCentralisateur) => `${l.journal}|${l.mois}`;
  protected readonly colonnes: ColonneListe<LigneCentralisateur>[] = [
    { id: "journal", libelle: "Journal", valeur: (l) => l.journal, largeur: "w-24", masquable: false },
    { id: "intitule", libelle: "Intitulé", valeur: (l) => l.journalLibelle },
    { id: "mois", libelle: "Mois", valeur: (l) => l.mois, texte: (l) => texteMois(l.mois), largeur: "w-40" },
    { id: "ecritures", libelle: "Écritures", type: "nombre", valeur: (l) => l.ecritures, total: true, largeur: "w-28" },
    { id: "debit", libelle: "Débit", type: "montant", valeur: (l) => euros(l.debit), total: true, largeur: "w-36" },
    { id: "credit", libelle: "Crédit", type: "montant", valeur: (l) => euros(l.credit), total: true, largeur: "w-36" },
  ];

  protected readonly periodeDetail = () => {
    const b = this.bornesDetail();
    return b ? texteMois(b.du.slice(0, 7)) : "";
  };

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

  protected async charger(): Promise<void> {
    this.chargement.set(true);
    this.detail.set(null);
    try {
      this.centralisateur.set(await this.service.centralisateur({ du: this.du(), au: this.au(), validees: this.validees() }));
      this.erreur.set(null);
    } catch (e) {
      this.centralisateur.set(null);
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  /** Filtre du détail : le mois ouvert, dans les limites de la période. */
  private filtreDetail(journal: string): FiltreEtat {
    const b = this.bornesDetail() ?? { du: this.du(), au: this.au() };
    return {
      du: b.du < this.du() ? this.du() : b.du,
      au: b.au > this.au() ? this.au() : b.au,
      validees: this.validees(),
      journal,
    };
  }

  protected async ouvrirJournal(l: LigneCentralisateur): Promise<void> {
    this.bornesDetail.set(bornesMois(l.mois));
    try {
      this.detail.set(await this.service.journal(this.filtreDetail(l.journal)));
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected ouvrirApercu(journal: string | null): void {
    const f: FiltreEtat = journal ? this.filtreDetail(journal) : { du: this.du(), au: this.au(), validees: this.validees() };
    this.apercu.set(() => this.service.apercu("journaux", f));
  }

  protected exporter(format: FormatExport): void {
    const d = this.detail();
    if (!d) return;
    const colonnes: ColonneListe<LigneJournal>[] = [
      { id: "date", libelle: "Date", type: "date", valeur: (l) => l.date },
      { id: "piece", libelle: "Pièce", valeur: (l) => l.pieceRef },
      { id: "compte", libelle: "Compte", valeur: (l) => l.compte },
      { id: "intitule", libelle: "Intitulé du compte", valeur: (l) => l.compteLibelle },
      { id: "tiers", libelle: "Tiers", valeur: (l) => l.tiersCode },
      { id: "libelle", libelle: "Libellé", valeur: (l) => l.libelle },
      { id: "debit", libelle: "Débit", type: "montant", valeur: (l) => euros(l.debit) },
      { id: "credit", libelle: "Crédit", type: "montant", valeur: (l) => euros(l.credit) },
    ];
    void this.exports.exporter(format, `Journal ${d.journal} ${this.periodeDetail()}`, colonnes, d.lignes);
  }
}
