import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { ClientsService } from "../../core/clients/clients.service";
import type { Apercu } from "../../core/impression/impression.service";
import { debutAnnee, jourIso, libelleRetard, plusJours } from "../../core/reglements/reglements.logique";
import { LIBELLES_NATURE_ECHEANCE, ModeReleve, MouvementReleve, ReleveClient, SituationCompte } from "../../core/reglements/reglements.model";
import { ReglementsService } from "../../core/reglements/reglements.service";
import { EnvoiEmailComponent, SourceEnvoi } from "../../shared/email/envoi-email";
import { IconComponent } from "../../shared/icon.component";
import { ApercuPdfComponent } from "../../shared/impression/apercu-pdf";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ChoixClientComponent } from "../../shared/ventes/choix-client";
import { DateAppPipe } from "../../core/i18n/dates";

const MODES: { mode: ModeReleve; libelle: string; aide: string }[] = [
  { mode: "releve", libelle: "Relevé de compte", aide: "Mouvements d'une période, avec le solde après chacun." },
  { mode: "situation", libelle: "Situation de compte", aide: "Factures restant dues et crédits à une date." },
];

/**
 * Trésorerie › Relevé de compte (OpenConcerto `customer.payment.report`) : le
 * relevé d'une période (solde de départ, factures, avoirs, règlements, rejets, remboursements,
 * écarts) ou la situation du compte à une date. Aperçu, impression, envoi par email.
 */
@Component({
  selector: "app-releve-client",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, FormsModule, RouterLink, IconComponent, PageHeaderComponent, ChoixClientComponent, ApercuPdfComponent, EnvoiEmailComponent],
  template: `
    <app-page-header title="Relevé de compte client" subtitle="Relevé d'une période ou situation du compte à une date, à imprimer ou à envoyer.">
      @if (clientId(); as id) {
        <a [routerLink]="['/clients', id]" [queryParams]="{ onglet: 'compte' }" class="btn btn-secondary">Fiche client</a>
        <button type="button" class="btn btn-secondary" data-action="apercu-releve" [disabled]="!pret()" (click)="ouvrirApercu()">
          <app-icon name="printer" class="size-4" />
          Aperçu et impression
        </button>
        <button type="button" class="btn btn-primary" data-action="envoyer-releve" [disabled]="!pret()" (click)="envoi.set(true)">
          <app-icon name="mail" class="size-4" />
          Envoyer par email
        </button>
      }
    </app-page-header>

    <section class="card mb-6 grid gap-4 p-5 md:grid-cols-[minmax(16rem,1fr)_auto_auto]" data-releve="criteres">
      <label class="block">
        <span class="label">Client</span>
        <app-choix-client idChamp="releve-client" [ngModel]="clientId()" (ngModelChange)="choisirClient($event)" />
      </label>
      <div>
        <span class="label">Présentation</span>
        <div class="flex rounded-lg border border-zinc-200 p-0.5" role="radiogroup" aria-label="Présentation">
          @for (m of modes; track m.mode) {
            <button
              type="button"
              role="radio"
              class="rounded-md px-3 py-1.5 text-sm"
              [class]="mode() === m.mode ? 'bg-brand-600 font-medium text-white' : 'text-zinc-700 hover:bg-zinc-50'"
              [attr.aria-checked]="mode() === m.mode"
              [attr.data-mode]="m.mode"
              [title]="m.aide"
              (click)="changerMode(m.mode)"
            >
              {{ m.libelle }}
            </button>
          }
        </div>
      </div>
      <div class="flex flex-wrap items-end gap-3">
        @if (mode() === "releve") {
          <label class="block">
            <span class="label">Du</span>
            <input type="date" class="input" data-champ="du" [value]="du()" (change)="changerDu($any($event.target).value)" />
          </label>
        }
        <label class="block">
          <span class="label">{{ mode() === "releve" ? "Au" : "Situation au" }}</span>
          <input type="date" class="input" data-champ="au" [value]="au()" (change)="changerAu($any($event.target).value)" />
        </label>
      </div>
    </section>

    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }

    @if (!clientId()) {
      <div class="card flex flex-col items-center px-6 py-16 text-center text-sm text-zinc-500">
        <app-icon name="file-text" class="size-8 text-zinc-300" />
        <p class="mt-3">Choisissez un client pour afficher son relevé.</p>
      </div>
    } @else if (mode() === "releve" && releve(); as r) {
      <dl class="mb-6 grid gap-4 sm:grid-cols-4" data-releve="totaux">
        <div class="card p-5">
          <dt class="text-sm text-zinc-500">Solde au {{ veille() | dateApp: "courte" }}</dt>
          <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="initial">{{ euros(r.soldeInitial) | currency }}</dd>
        </div>
        <div class="card p-5">
          <dt class="text-sm text-zinc-500">Débits de la période</dt>
          <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="debit">{{ euros(r.totalDebit) | currency }}</dd>
        </div>
        <div class="card p-5">
          <dt class="text-sm text-zinc-500">Crédits de la période</dt>
          <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="credit">{{ euros(r.totalCredit) | currency }}</dd>
        </div>
        <div class="card p-5">
          <dt class="text-sm text-zinc-500">Solde au {{ r.au | dateApp: "courte" }}</dt>
          <dd class="mt-1 text-xl font-semibold tabular-nums" [class.text-rose-700]="r.soldeFinal > 0" data-total="final">{{ euros(r.soldeFinal) | currency }}</dd>
          <p class="mt-1 text-xs text-zinc-500">{{ sensSolde(r.soldeFinal) }}</p>
        </div>
      </dl>
      <section class="card overflow-x-auto">
        <table class="w-full text-sm" data-releve="mouvements">
          <thead>
            <tr class="border-b border-zinc-200 bg-zinc-50 text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
              <th class="px-4 py-2">Date</th>
              <th class="px-4 py-2">Pièce</th>
              <th class="px-4 py-2">Libellé</th>
              <th class="px-4 py-2">Échéance</th>
              <th class="px-4 py-2 text-right">Débit</th>
              <th class="px-4 py-2 text-right">Crédit</th>
              <th class="px-4 py-2 text-right">Solde</th>
            </tr>
          </thead>
          <tbody>
            <tr class="border-b border-zinc-100 text-zinc-500">
              <td class="px-4 py-2" colspan="6">Solde au {{ veille() | dateApp: "courte" }}</td>
              <td class="px-4 py-2 text-right tabular-nums">{{ euros(r.soldeInitial) | currency }}</td>
            </tr>
            @for (m of r.mouvements; track $index) {
              <tr class="border-b border-zinc-100" [attr.data-mouvement]="m.nature" [attr.data-numero]="m.numero">
                <td class="px-4 py-2 whitespace-nowrap">{{ m.date | dateApp: "courte" }}</td>
                <td class="px-4 py-2 whitespace-nowrap">
                  @if (lien(m); as l) {
                    <a [routerLink]="l" class="font-mono font-medium text-zinc-900 hover:underline">{{ m.numero }}</a>
                  } @else {
                    <span class="font-mono">{{ m.numero }}</span>
                  }
                </td>
                <td class="px-4 py-2" [class.text-rose-700]="m.nature === 'rejet'">{{ m.libelle }}</td>
                <td class="px-4 py-2 whitespace-nowrap text-zinc-600">{{ m.echeance | dateApp: "courte" }}</td>
                <td class="px-4 py-2 text-right tabular-nums">{{ m.debit ? (euros(m.debit) | currency) : "" }}</td>
                <td class="px-4 py-2 text-right tabular-nums">{{ m.credit ? (euros(m.credit) | currency) : "" }}</td>
                <td class="px-4 py-2 text-right font-medium tabular-nums">{{ euros(m.solde) | currency }}</td>
              </tr>
            } @empty {
              <tr>
                <td class="px-4 py-8 text-center text-zinc-500" colspan="7">Aucun mouvement sur la période.</td>
              </tr>
            }
          </tbody>
        </table>
      </section>
    } @else if (mode() === "situation" && situation(); as s) {
      <dl class="mb-6 grid gap-4 sm:grid-cols-4" data-releve="totaux">
        <div class="card p-5">
          <dt class="text-sm text-zinc-500">Échu</dt>
          <dd class="mt-1 text-xl font-semibold tabular-nums" [class.text-rose-700]="s.echu > 0" data-total="echu">{{ euros(s.echu) | currency }}</dd>
        </div>
        <div class="card p-5">
          <dt class="text-sm text-zinc-500">À échoir</dt>
          <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="a-echoir">{{ euros(s.aEchoir) | currency }}</dd>
        </div>
        <div class="card p-5">
          <dt class="text-sm text-zinc-500">Crédits du client</dt>
          <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="credits">{{ euros(s.credits) | currency }}</dd>
        </div>
        <div class="card p-5">
          <dt class="text-sm text-zinc-500">Solde au {{ s.au | dateApp: "courte" }}</dt>
          <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="final">{{ euros(s.solde) | currency }}</dd>
          <p class="mt-1 text-xs text-zinc-500">{{ sensSolde(s.solde) }}</p>
        </div>
      </dl>
      <section class="card overflow-x-auto">
        <table class="w-full text-sm" data-releve="situation">
          <thead>
            <tr class="border-b border-zinc-200 bg-zinc-50 text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
              <th class="px-4 py-2">Pièce</th>
              <th class="px-4 py-2">Date</th>
              <th class="px-4 py-2">Échéance</th>
              <th class="px-4 py-2 text-right">Montant</th>
              <th class="px-4 py-2 text-right">Reste dû</th>
              <th class="px-4 py-2 text-right">Retard</th>
            </tr>
          </thead>
          <tbody>
            @for (e of s.elements; track e.typeElement + e.id) {
              <tr class="border-b border-zinc-100" [attr.data-element]="e.typeElement" [attr.data-numero]="e.numero">
                <td class="px-4 py-2">
                  @if (e.typeElement === "echeance") {
                    Facture <a [routerLink]="['/factures', e.documentId]" class="font-mono font-medium text-zinc-900 hover:underline">{{ e.numero }}</a>
                    @if (e.nature === "retenue") {
                      <span class="ml-1 text-xs text-zinc-500">{{ natures.retenue }}</span>
                    }
                    @if (e.litige) {
                      <span class="ml-1 text-xs font-medium text-rose-700">En litige</span>
                    }
                  } @else if (e.typeElement === "avoir") {
                    Avoir <a [routerLink]="['/avoirs', e.id]" class="font-mono font-medium text-zinc-900 hover:underline">{{ e.numero }}</a>
                  } @else {
                    Règlement <a [routerLink]="['/encaissements', e.id]" class="font-mono font-medium text-zinc-900 hover:underline">{{ e.numero }}</a>
                    <span class="ml-1 text-xs text-zinc-500">non affecté</span>
                  }
                </td>
                <td class="px-4 py-2 whitespace-nowrap">{{ e.date | dateApp: "courte" }}</td>
                <td class="px-4 py-2 whitespace-nowrap text-zinc-600">{{ e.dateEcheance | dateApp: "courte" }}</td>
                <td class="px-4 py-2 text-right tabular-nums">{{ euros(e.montant) | currency }}</td>
                <td class="px-4 py-2 text-right font-medium tabular-nums">{{ euros(e.reste) | currency }}</td>
                <td class="px-4 py-2 text-right">
                  @if (e.joursRetard) {
                    <span class="font-medium text-rose-700" [title]="retard(e.joursRetard)">{{ e.joursRetard }} j</span>
                  }
                </td>
              </tr>
            } @empty {
              <tr>
                <td class="px-4 py-8 text-center text-zinc-500" colspan="6">Aucune facture restant due ni crédit à cette date.</td>
              </tr>
            }
          </tbody>
        </table>
      </section>
    } @else if (chargement()) {
      <p class="card p-8 text-center text-sm text-zinc-500">Calcul du relevé…</p>
    }

    @if (apercu(); as c) {
      <app-apercu-pdf [chargeur]="c" [enregistrable]="true" (fermer)="apercu.set(null)" />
    }
    @if (envoi() && source(); as src) {
      <app-envoi-email [source]="src" (fermer)="envoi.set(false)" (termine)="envoi.set(false)" />
    }
  `,
})
export class ReleveClientComponent {
  private readonly service = inject(ReglementsService);
  private readonly clients = inject(ClientsService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);

  protected readonly modes = MODES;
  protected readonly natures = LIBELLES_NATURE_ECHEANCE;
  protected readonly euros = euros;
  protected readonly retard = libelleRetard;

  protected readonly clientId = signal<number | null>(null);
  protected readonly mode = signal<ModeReleve>("releve");
  protected readonly du = signal(debutAnnee(jourIso()));
  protected readonly au = signal(jourIso());
  protected readonly releve = signal<ReleveClient | null>(null);
  protected readonly situation = signal<SituationCompte | null>(null);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly apercu = signal<(() => Promise<Apercu>) | null>(null);
  protected readonly envoi = signal(false);

  protected readonly veille = computed(() => plusJours(this.du(), -1));
  /** Le relevé affiché correspond aux critères : on peut l'imprimer ou l'envoyer. */
  protected readonly pret = computed(() => (this.mode() === "releve" ? this.releve() !== null : this.situation() !== null) && !this.chargement());
  /** Envoi du relevé tel qu'il est affiché. */
  protected readonly source = computed<SourceEnvoi | null>(() => {
    const client = this.clientId();
    if (client === null) return null;
    const [mode, du, au] = [this.mode(), this.du(), this.au()];
    return {
      preparer: () => this.service.preparerEnvoiReleve(client, mode, au),
      envoyer: (saisie) => this.service.envoyerReleve(client, mode, mode === "releve" ? du : null, au, saisie),
    };
  });

  constructor() {
    void this.clients.charger();
    const q = this.route.snapshot.queryParamMap;
    const client = Number(q.get("client"));
    if (q.get("mode") === "situation") this.mode.set("situation");
    if (q.get("au")) this.au.set(q.get("au")!);
    if (q.get("du")) this.du.set(q.get("du")!);
    if (client) {
      this.clientId.set(client);
      void this.charger();
    }
  }

  protected choisirClient(id: number | null): void {
    this.clientId.set(id);
    this.memoriser();
    void this.charger();
  }

  protected changerMode(mode: ModeReleve): void {
    this.mode.set(mode);
    this.memoriser();
    void this.charger();
  }

  protected changerDu(du: string): void {
    if (!du) return;
    this.du.set(du);
    void this.charger();
  }

  protected changerAu(au: string): void {
    if (!au) return;
    this.au.set(au);
    void this.charger();
  }

  /** Client et présentation dans l'adresse (retour arrière, lien depuis la fiche client). */
  private memoriser(): void {
    void this.router.navigate([], {
      queryParams: { client: this.clientId(), mode: this.mode() === "situation" ? "situation" : null },
      replaceUrl: true,
    });
  }

  private async charger(): Promise<void> {
    const client = this.clientId();
    this.releve.set(null);
    this.situation.set(null);
    this.erreur.set(null);
    if (client === null) return;
    this.chargement.set(true);
    try {
      if (this.mode() === "releve") {
        this.releve.set(await this.service.releve(client, this.du(), this.au()));
      } else {
        this.situation.set(await this.service.situationCompte(client, this.au()));
      }
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected ouvrirApercu(): void {
    const client = this.clientId();
    if (client === null) return;
    const [mode, du, au] = [this.mode(), this.du(), this.au()];
    this.apercu.set(() => this.service.apercuReleve(client, mode, mode === "releve" ? du : null, au));
  }

  /** Lien vers la pièce d'un mouvement. */
  protected lien(m: MouvementReleve): unknown[] | null {
    if (m.pieceId === null) return null;
    switch (m.nature) {
      case "facture":
        return ["/factures", m.pieceId];
      case "avoir":
        return ["/avoirs", m.pieceId];
      case "remboursement":
        return ["/remboursements"];
      default:
        return ["/encaissements", m.pieceId];
    }
  }

  protected sensSolde(solde: number): string {
    return solde > 0 ? "Le client vous doit" : solde < 0 ? "Vous devez au client" : "Compte soldé";
  }
}
