import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";

import { DECIMALES, depuisUnites, euros, versUnites } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { Banque } from "../../core/parametres/parametres.model";
import { ParametresService } from "../../core/parametres/parametres.service";
import { CreditLibre, MOYENS_REMBOURSEMENT } from "../../core/reglements/reglements.model";
import { ReglementsService } from "../../core/reglements/reglements.service";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";

const aujourdHui = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Formulaire de remboursement d'un crédit. */
interface Saisie {
  credit: CreditLibre;
  date: string;
  moyen: string;
  montant: string;
  banqueId: number | null;
  reference: string;
}

/**
 * Trésorerie › Remboursements › « À rembourser » (OpenConcerto `customer.credit.check.create`) :
 * les crédits libres des clients (avoirs non imputés, trop-perçus), à rembourser.
 */
@Component({
  selector: "app-credits-a-rembourser",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, RouterLink, IconComponent, PageHeaderComponent],
  template: `
    <a routerLink="/remboursements" class="mb-3 inline-flex items-center gap-1.5 text-sm font-medium text-zinc-500 hover:text-zinc-800">
      <app-icon name="arrow-left" class="size-4" />
      Remboursements
    </a>
    <app-page-header title="Crédits à rembourser" subtitle="Avoirs non imputés et règlements non affectés, à rendre au client ou à imputer sur une prochaine facture." />
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }

    @if (saisie(); as s) {
      <form class="card mb-6 grid gap-4 p-5 sm:grid-cols-6" data-formulaire="remboursement" (submit)="$event.preventDefault(); rembourser()">
        <p class="text-sm text-zinc-700 sm:col-span-6">
          Rembourser à <strong>{{ s.credit.clientNom }}</strong>
          {{ s.credit.type === "avoir" ? "l'avoir" : "le règlement" }} <span class="font-mono">{{ s.credit.numero }}</span>
          (crédit libre : {{ euros(s.credit.libre) | currency }}).
        </p>
        <label class="block sm:col-span-2">
          <span class="label requis">Date</span>
          <input type="date" class="input" name="date" [max]="aujourdHui" [value]="s.date" (input)="s.date = $any($event.target).value" />
        </label>
        <label class="block sm:col-span-2">
          <span class="label requis">Moyen</span>
          <select class="input" name="moyen" (change)="s.moyen = $any($event.target).value">
            @for (m of moyens; track m.code) {
              <option [value]="m.code" [selected]="m.code === s.moyen">{{ m.libelle }}</option>
            }
          </select>
        </label>
        <label class="block sm:col-span-2">
          <span class="label requis">Montant</span>
          <input class="input text-right tabular-nums" inputmode="decimal" name="montant" [value]="s.montant" (input)="s.montant = $any($event.target).value" />
        </label>
        @if (s.moyen !== "especes") {
          <label class="block sm:col-span-3">
            <span class="label">Banque</span>
            <select class="input" name="banque" (change)="s.banqueId = +$any($event.target).value || null">
              <option value="" [selected]="s.banqueId === null">-</option>
              @for (b of banques(); track b.id) {
                <option [value]="b.id" [selected]="b.id === s.banqueId">{{ b.nom }}</option>
              }
            </select>
          </label>
          <label class="block sm:col-span-3">
            <span class="label">{{ s.moyen === "cheque" ? "N° du chèque" : "Référence du virement" }}</span>
            <input class="input" name="reference" [value]="s.reference" (input)="s.reference = $any($event.target).value" />
          </label>
        }
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary" data-action="enregistrer-remboursement" [disabled]="envoi()">Enregistrer le remboursement</button>
          <button type="button" class="btn btn-secondary" (click)="saisie.set(null)">Annuler</button>
        </div>
      </form>
    }

    <section class="card overflow-hidden" data-credits="liste">
      <table class="w-full text-sm">
        <thead>
          <tr class="border-b border-zinc-200 bg-zinc-50 text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
            <th class="px-4 py-2">Date</th>
            <th class="px-4 py-2">Client</th>
            <th class="px-4 py-2">Crédit</th>
            <th class="px-4 py-2 text-right">Montant</th>
            <th class="px-4 py-2 text-right">Libre</th>
            <th class="w-0 px-4 py-2"><span class="sr-only">Actions</span></th>
          </tr>
        </thead>
        <tbody>
          @for (c of credits(); track c.type + c.id) {
            <tr class="border-b border-zinc-100" [attr.data-credit]="c.numero">
              <td class="px-4 py-2 text-zinc-600">{{ c.date | dateApp: "moyenne" }}</td>
              <td class="px-4 py-2"><a [routerLink]="['/clients', c.clientId]" class="font-medium text-zinc-900 hover:underline">{{ c.clientNom }}</a></td>
              <td class="px-4 py-2">
                @if (c.type === "avoir") {
                  <a [routerLink]="['/avoirs', c.id]" class="hover:underline">Avoir {{ c.numero }}</a>
                } @else {
                  <a [routerLink]="['/encaissements', c.id]" class="font-mono hover:underline">{{ c.numero }}</a>
                  <span class="ml-1 text-xs text-zinc-500">règlement non affecté</span>
                }
              </td>
              <td class="px-4 py-2 text-right tabular-nums text-zinc-600">{{ euros(c.montant) | currency }}</td>
              <td class="px-4 py-2 text-right font-semibold tabular-nums">{{ euros(c.libre) | currency }}</td>
              <td class="px-4 py-2 text-right">
                <button type="button" class="btn btn-secondary whitespace-nowrap" data-action="rembourser" (click)="ouvrir(c)">Rembourser…</button>
              </td>
            </tr>
          } @empty {
            <tr><td colspan="6" class="px-4 py-10 text-center text-zinc-500">Aucun crédit à rembourser.</td></tr>
          }
        </tbody>
      </table>
    </section>
  `,
})
export class CreditsARembourserComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly service = inject(ReglementsService);
  private readonly parametres = inject(ParametresService);
  private readonly notifications = inject(NotificationService);

  protected readonly euros = euros;
  protected readonly moyens = MOYENS_REMBOURSEMENT;
  protected readonly aujourdHui = aujourdHui();
  protected readonly credits = signal<CreditLibre[]>([]);
  protected readonly banques = signal<Banque[]>([]);
  protected readonly saisie = signal<Saisie | null>(null);
  protected readonly envoi = signal(false);
  protected readonly erreur = signal<string | null>(null);

  constructor() {
    void this.charger(true);
  }

  private async charger(depuisAdresse = false): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    try {
      const [credits, banques] = await Promise.all([this.service.creditsClients(), this.parametres.listerBanques()]);
      this.credits.set(credits);
      this.banques.set(banques.filter((b) => b.actif));
      this.erreur.set(null);
      // Arrivée depuis un avoir ou un règlement (`?avoir=`, `?reglement=`) : son formulaire est ouvert.
      if (depuisAdresse) {
        const q = this.route.snapshot.queryParamMap;
        const avoir = Number(q.get("avoir")) || null;
        const reglement = Number(q.get("reglement")) || null;
        const c = credits.find((x) => (x.type === "avoir" && x.id === avoir) || (x.type === "reglement" && x.id === reglement));
        if (c) this.ouvrir(c);
      }
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected ouvrir(c: CreditLibre): void {
    this.saisie.set({
      credit: c,
      date: aujourdHui(),
      moyen: "cheque",
      montant: depuisUnites(c.libre, DECIMALES.montant),
      banqueId: this.banques().find((b) => b.parDefaut)?.id ?? null,
      reference: "",
    });
  }

  protected async rembourser(): Promise<void> {
    const s = this.saisie();
    if (!s) return;
    const montant = versUnites(s.montant, DECIMALES.montant);
    if (!montant || montant <= 0) {
      this.notifications.erreur("Indiquez le montant remboursé (ex. 60,00).");
      return;
    }
    this.envoi.set(true);
    try {
      const r = await this.service.creerRemboursement({
        clientId: s.credit.clientId,
        date: s.date,
        moyen: s.moyen,
        montant,
        banqueId: s.moyen === "especes" ? null : s.banqueId,
        reference: s.reference.trim() || null,
        remarque: null,
        credits: [{ type: s.credit.type, id: s.credit.id, montant }],
      });
      this.notifications.succes(`Remboursement ${r.numero} enregistré.`);
      this.saisie.set(null);
      await this.router.navigate([], { queryParams: {}, replaceUrl: true });
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
