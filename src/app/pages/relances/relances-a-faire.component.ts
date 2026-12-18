import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { ActivatedRoute, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import type { Apercu } from "../../core/impression/impression.service";
import { CanalRelance, LIBELLES_CANAL, Proposition, ResultatRelance } from "../../core/relances/relances.model";
import { RelancesService } from "../../core/relances/relances.service";
import { IconComponent } from "../../shared/icon.component";
import { ApercuPdfComponent } from "../../shared/impression/apercu-pdf";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";

/** Une proposition et ce que l'utilisateur en garde. */
interface Ligne {
  proposition: Proposition;
  choisie: boolean;
  canal: CanalRelance;
  note: string;
}

/**
 * Trésorerie › Relances à faire : une relance proposée par client dont le retard atteint
 * le délai d'un niveau. On vérifie (niveau, canal, aperçu), puis « Faire les relances » : les
 * emails partent, les lettres sont prêtes à imprimer ensemble.
 */
@Component({
  selector: "app-relances-a-faire",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, RouterLink, IconComponent, PageHeaderComponent, ApercuPdfComponent],
  template: `
    <app-page-header title="Relances à faire" subtitle="Clients dont le retard atteint le délai d'un niveau de relance (Préférences › Relances).">
      <a routerLink="/relances" class="btn btn-secondary">Historique des relances</a>
      <button type="button" class="btn btn-primary" data-action="generer-relances" [disabled]="envoi() || !choisies().length" (click)="generer()">
        <app-icon name="send" class="size-4" />
        Faire les relances ({{ choisies().length }})
      </button>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }

    @if (resultats().length) {
      <section class="card mb-6 p-5" data-relances="resultats">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <h2 class="text-sm font-semibold text-zinc-900">Relances faites</h2>
          @if (lettres().length) {
            <button type="button" class="btn btn-secondary" data-action="imprimer-lettres" (click)="imprimerLettres()">
              <app-icon name="printer" class="size-4" />
              Imprimer les lettres ({{ lettres().length }})
            </button>
          }
        </div>
        <ul class="mt-3 divide-y divide-zinc-100 text-sm">
          @for (r of resultats(); track $index) {
            <li class="flex flex-wrap items-center justify-between gap-3 py-2" [attr.data-resultat]="r.clientNom">
              <span>
                <span class="font-medium text-zinc-900">{{ r.clientNom }}</span>
                @if (r.relance; as rel) {
                  <span class="ml-2 font-mono text-zinc-600">{{ rel.numero }}</span>
                  <span class="ml-2 text-zinc-500">{{ rel.libelleNiveau }} · {{ canaux[rel.canal] }}</span>
                }
              </span>
              @if (r.relance?.canal === "email") {
                @if (r.relance?.statutEnvoi === "envoye") {
                  <span class="text-emerald-700" data-statut="envoye">Email envoyé</span>
                } @else {
                  <span class="flex items-center gap-2 text-rose-700" data-statut="echec">
                    {{ r.erreur ?? "Email non envoyé" }}
                    <button type="button" class="btn btn-secondary" data-action="renvoyer-relance" (click)="renvoyer(r)">Renvoyer</button>
                  </span>
                }
              } @else if (r.relance?.canal === "lettre") {
                <span class="text-zinc-600" data-statut="lettre">Lettre à imprimer</span>
              } @else if (r.relance) {
                <span class="text-zinc-600" data-statut="telephone">Appel noté</span>
              } @else {
                <span class="text-rose-700" data-statut="refusee">{{ r.erreur }}</span>
              }
            </li>
          }
        </ul>
      </section>
    }

    <section class="card overflow-hidden" data-relances="propositions">
      <table class="w-full text-sm">
        <thead>
          <tr class="border-b border-zinc-200 bg-zinc-50 text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
            <th class="w-0 px-4 py-2"><span class="sr-only">Relancer</span></th>
            <th class="px-4 py-2">Client</th>
            <th class="px-4 py-2">Factures</th>
            <th class="w-44 px-4 py-2">Niveau</th>
            <th class="w-40 px-4 py-2">Canal</th>
            <th class="px-4 py-2 text-right">Restant dû</th>
            <th class="px-4 py-2 text-right">Réclamé</th>
            <th class="w-0 px-4 py-2"><span class="sr-only">Aperçu</span></th>
          </tr>
        </thead>
        <tbody>
          @for (l of lignes(); track l.proposition.clientId) {
            @let p = l.proposition;
            <tr class="border-b border-zinc-100 align-top" [attr.data-proposition]="p.clientNom">
              <td class="px-4 py-3">
                <input type="checkbox" class="size-4 accent-brand-600" [attr.aria-label]="'Relancer ' + p.clientNom" [checked]="l.choisie" (change)="basculer(l)" />
              </td>
              <td class="px-4 py-3">
                <a [routerLink]="['/clients', p.clientId]" class="font-medium text-zinc-900 hover:underline">{{ p.clientNom }}</a>
                @if (p.derniereRelance; as d) {
                  <p class="text-xs text-zinc-500">Dernière relance : {{ d.numero }} du {{ d.date | dateApp: "moyenne" }} (niveau {{ d.niveau }})</p>
                }
                @for (a of p.avertissements; track a) {
                  <p class="text-xs text-amber-700">{{ a }}</p>
                }
              </td>
              <td class="px-4 py-3 text-zinc-600">
                @for (e of p.echeances; track e.echeanceId) {
                  <p>
                    <a [routerLink]="['/factures', e.documentId]" class="font-mono hover:underline">{{ e.numero }}</a>
                    <span class="text-xs text-rose-700"> {{ e.joursRetard }} j</span>
                  </p>
                }
              </td>
              <td class="px-4 py-3">
                <select class="input" data-champ="niveau" (change)="changerNiveau(l, +$any($event.target).value)">
                  @for (n of [1, 2, 3]; track n) {
                    <option [value]="n" [selected]="n === p.niveau">{{ n }}{{ n === p.niveau ? " · " + p.libelleNiveau : "" }}</option>
                  }
                </select>
              </td>
              <td class="px-4 py-3">
                <select class="input" data-champ="canal" (change)="l.canal = $any($event.target).value">
                  <option value="email" [disabled]="!p.email" [selected]="l.canal === 'email'">Email</option>
                  <option value="lettre" [selected]="l.canal === 'lettre'">Lettre</option>
                  <option value="telephone" [selected]="l.canal === 'telephone'">Téléphone</option>
                </select>
                @if (l.canal === "telephone") {
                  <input class="input mt-2" placeholder="Ce qui a été convenu" data-champ="note" [value]="l.note" (input)="l.note = $any($event.target).value" />
                } @else if (l.canal === "email") {
                  <p class="mt-1 truncate text-xs text-zinc-500">{{ p.email }}</p>
                }
              </td>
              <td class="px-4 py-3 text-right tabular-nums">{{ euros(p.totalDu) | currency }}</td>
              <td class="px-4 py-3 text-right tabular-nums">
                <span class="font-semibold">{{ euros(p.totalReclame) | currency }}</span>
                @if (p.penalites + p.indemnites > 0) {
                  <span class="block text-xs text-zinc-500">dont {{ euros(p.penalites + p.indemnites) | currency }} de pénalités</span>
                }
              </td>
              <td class="px-4 py-3">
                <button type="button" class="btn-icon" [attr.aria-label]="'Aperçu de la lettre pour ' + p.clientNom" data-action="apercu" (click)="apercu(p)">
                  <app-icon name="file-text" class="size-5" />
                </button>
              </td>
            </tr>
          } @empty {
            <tr>
              <td colspan="8" class="px-4 py-12 text-center text-zinc-500">
                {{ chargement() ? "Recherche des retards…" : "Aucune relance à faire aujourd'hui." }}
              </td>
            </tr>
          }
        </tbody>
      </table>
    </section>

    @if (chargeur(); as c) {
      <app-apercu-pdf [chargeur]="c" (fermer)="chargeur.set(null)" />
    }
  `,
})
export class RelancesAFaireComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly service = inject(RelancesService);
  private readonly notifications = inject(NotificationService);

  protected readonly euros = euros;
  protected readonly canaux = LIBELLES_CANAL;
  protected readonly lignes = signal<Ligne[]>([]);
  protected readonly resultats = signal<ResultatRelance[]>([]);
  protected readonly chargement = signal(false);
  protected readonly envoi = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly chargeur = signal<(() => Promise<Apercu>) | null>(null);
  /** Incrémenté quand une case change (les lignes sont des objets modifiés sur place). */
  private readonly version = signal(0);
  protected readonly choisies = computed(() => {
    this.version();
    return this.lignes().filter((l) => l.choisie);
  });
  protected readonly lettres = computed(() => this.resultats().filter((r) => r.relance?.canal === "lettre").map((r) => r.relance!.id));

  constructor() {
    void this.charger();
  }

  private ligne(p: Proposition, choisie: boolean): Ligne {
    return { proposition: p, choisie, canal: p.canal, note: "" };
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    this.chargement.set(true);
    try {
      const propositions = await this.service.aFaire();
      const lignes = propositions.map((p) => this.ligne(p, true));
      // « Relancer » depuis la fiche d'un client : sa relance, même si aucun délai n'est atteint.
      const client = Number(this.route.snapshot.queryParamMap.get("client")) || null;
      if (client && !lignes.some((l) => l.proposition.clientId === client)) {
        try {
          lignes.unshift(this.ligne(await this.service.proposition(client), true));
        } catch (e) {
          this.notifications.erreur(versErreurApp(e).message);
        }
      }
      this.lignes.set(lignes);
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected basculer(l: Ligne): void {
    l.choisie = !l.choisie;
    this.version.update((v) => v + 1);
  }

  /** Autre niveau : montants, pénalités et textes recalculés pour ce niveau. */
  protected async changerNiveau(l: Ligne, niveau: number): Promise<void> {
    try {
      const p = await this.service.proposition(l.proposition.clientId, niveau);
      this.lignes.update((liste) => liste.map((x) => (x === l ? { ...this.ligne(p, l.choisie), canal: l.canal === "email" && !p.email ? "lettre" : l.canal, note: l.note } : x)));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected apercu(p: Proposition): void {
    this.chargeur.set(() => this.service.apercuProposition(p.clientId, p.niveau));
  }

  protected async generer(): Promise<void> {
    const demandes = this.choisies().map((l) => ({ clientId: l.proposition.clientId, niveau: l.proposition.niveau, canal: l.canal, note: l.note.trim() || null }));
    this.envoi.set(true);
    try {
      const resultats = await this.service.generer(demandes);
      this.resultats.set(resultats);
      const faites = resultats.filter((r) => r.relance).length;
      if (faites) this.notifications.succes(`${faites} relance${faites > 1 ? "s" : ""} faite${faites > 1 ? "s" : ""}.`);
      if (resultats.some((r) => r.erreur)) this.notifications.erreur("Certaines relances n'ont pas pu être faites ou envoyées : voir le détail.");
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected async renvoyer(r: ResultatRelance): Promise<void> {
    if (!r.relance) return;
    try {
      const rel = await this.service.renvoyer(r.relance.id);
      this.resultats.update((liste) => liste.map((x) => (x === r ? { ...x, relance: rel, erreur: null } : x)));
      this.notifications.succes(`Relance ${rel.numero} envoyée.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected imprimerLettres(): void {
    const ids = this.lettres();
    this.chargeur.set(() => this.service.imprimer(ids));
  }
}
