import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, effect, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { Banque } from "../../core/parametres/parametres.model";
import { ParametresService } from "../../core/parametres/parametres.service";
import { RemiseDetail, ReglementResume } from "../../core/reglements/reglements.model";
import { ReglementsService } from "../../core/reglements/reglements.service";
import { IconComponent } from "../../shared/icon.component";
import { ApercuPdfComponent } from "../../shared/impression/apercu-pdf";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { HistoriqueAuditComponent } from "../../shared/tiers/historique-audit";
import { EcrituresSourceComponent } from "../../shared/compta/ecritures-source";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";
import { localeCourante } from "../../core/i18n/langue";
import { DateAppPipe } from "../../core/i18n/dates";

const aujourdHui = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/**
 * Remise de chèques en banque (`/remises-cheques/nouvelle`, `/remises-cheques/:id`) : la banque,
 * la date et les chèques du bordereau ; en préparation il se modifie et se supprime ; validé,
 * il est numéroté, imprimé et ne change plus (OpenConcerto « Chèques à encaisser »).
 */
@Component({
  selector: "app-remise-cheques",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, RouterLink, IconComponent, PageHeaderComponent, ApercuPdfComponent, HistoriqueAuditComponent, EcrituresSourceComponent],
  template: `
    <a routerLink="/remises-cheques" class="mb-3 inline-flex items-center gap-1.5 text-sm font-medium text-zinc-500 hover:text-zinc-800">
      <app-icon name="arrow-left" class="size-4" />
      Remises de chèques
    </a>
    <app-page-header [title]="titre()" [subtitle]="sousTitre()">
      @if (remise(); as r) {
        <button type="button" class="btn btn-secondary" data-action="apercu" (click)="apercu.set(true)">
          <app-icon name="printer" class="size-4" />
          Bordereau PDF
        </button>
        @if (r.etat === "brouillon") {
          <button type="button" class="btn btn-secondary text-rose-700" data-action="supprimer" (click)="supprimer(r)">
            <app-icon name="trash" class="size-4" />
            Supprimer
          </button>
          <button type="button" class="btn btn-primary" data-action="valider-remise" [disabled]="envoi() || modifie()" (click)="valider(r)">
            <app-icon name="check" class="size-4" />
            Valider la remise
          </button>
        }
      }
    </app-page-header>

    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    @for (a of remise()?.avertissements ?? []; track a) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="note">{{ a }}</div>
    }

    @if (validee(); as r) {
      <div class="mb-4 flex gap-3 rounded-lg border border-emerald-200 bg-emerald-50 p-4 text-sm text-emerald-900" role="note" data-remise="validee">
        <app-icon name="check-circle" class="size-5 text-emerald-600" />
        <p>Remise validée le {{ r.valideLe | dateApp: "longue" }} : ses chèques sont remis en banque et ne changent plus.</p>
      </div>
      <dl class="mb-6 grid gap-4 sm:grid-cols-4">
        <div class="card p-4"><dt class="text-sm text-zinc-500">Banque</dt><dd class="mt-1 font-medium">{{ r.banque }}</dd></div>
        <div class="card p-4"><dt class="text-sm text-zinc-500">Date de remise</dt><dd class="mt-1 font-medium">{{ r.date | dateApp: "longue" }}</dd></div>
        <div class="card p-4"><dt class="text-sm text-zinc-500">Chèques</dt><dd class="mt-1 font-medium" data-remise="nombre">{{ r.nombre }}</dd></div>
        <div class="card p-4"><dt class="text-sm text-zinc-500">Total</dt><dd class="mt-1 font-semibold tabular-nums" data-remise="total">{{ euros(r.total) | currency }}</dd></div>
      </dl>
    } @else {
      <form class="card mb-6 flex flex-wrap items-end gap-4 p-4" data-formulaire="remise" (submit)="$event.preventDefault(); enregistrer()">
        <label class="block">
          <span class="label requis">Banque</span>
          <select class="input" data-champ="banque" (change)="banqueId.set(+$any($event.target).value || null); modifie.set(true)">
            <option value="" [selected]="banqueId() === null">-</option>
            @for (b of banques(); track b.id) {
              <option [value]="b.id" [selected]="b.id === banqueId()">{{ b.nom }}</option>
            }
          </select>
        </label>
        <label class="block">
          <span class="label requis">Date de remise</span>
          <input type="date" class="input" data-champ="date" [value]="date()" (input)="date.set($any($event.target).value); modifie.set(true)" />
        </label>
        <label class="block min-w-64 flex-1">
          <span class="label">Remarque</span>
          <input class="input" data-champ="remarque" [value]="remarque()" (input)="remarque.set($any($event.target).value); modifie.set(true)" />
        </label>
        <button type="submit" class="btn btn-primary" data-action="enregistrer" [disabled]="envoi()">
          {{ remise() ? "Enregistrer les changements" : "Créer le bordereau" }}
        </button>
        @if (!banques().length) {
          <p class="w-full text-sm text-amber-800">Aucune banque : ajoutez-en une dans Trésorerie › Banques.</p>
        }
      </form>
    }

    <section class="card overflow-hidden" data-remise="cheques">
      <div class="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-200 px-5 py-3">
        <h2 class="text-sm font-semibold text-zinc-900">
          {{ validee() ? "Chèques remis" : "Chèques à remettre" }}
        </h2>
        @if (!validee() && disponibles().length) {
          <button type="button" class="text-sm font-medium text-brand-700 hover:underline" data-action="tout-selectionner" (click)="toutSelectionner()">
            Tout sélectionner
          </button>
        }
      </div>
      <table class="w-full text-sm">
        <thead>
          <tr class="border-b border-zinc-200 bg-zinc-50 text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
            @if (!validee()) {
              <th class="w-0 px-4 py-2"><span class="sr-only">Remettre</span></th>
            }
            <th class="px-4 py-2">Reçu le</th>
            <th class="px-4 py-2">Client / tireur</th>
            <th class="px-4 py-2">Banque du chèque</th>
            <th class="px-4 py-2">N° du chèque</th>
            <th class="px-4 py-2 text-right">Montant</th>
          </tr>
        </thead>
        <tbody>
          @for (c of lignes(); track c.id) {
            <tr class="border-b border-zinc-100" [class.bg-brand-50]="choisis().has(c.id) && !validee()" [attr.data-cheque]="c.reference ?? c.numero">
              @if (!validee()) {
                <td class="px-4 py-2">
                  <input
                    type="checkbox"
                    class="size-4 accent-brand-600"
                    [attr.aria-label]="'Remettre le chèque ' + (c.reference ?? c.numero)"
                    [checked]="choisis().has(c.id)"
                    [disabled]="differe(c)"
                    (change)="basculer(c.id)"
                  />
                </td>
              }
              <td class="px-4 py-2 text-zinc-600">{{ c.date | dateApp: "moyenne" }}</td>
              <td class="px-4 py-2">
                <a [routerLink]="['/encaissements', c.id]" class="font-medium text-zinc-900 hover:underline">{{ c.clientNom }}</a>
                @if (c.tireur) {
                  <span class="block text-xs text-zinc-500">Tireur : {{ c.tireur }}</span>
                }
                @if (differe(c)) {
                  <span class="block text-xs font-medium text-amber-700">À remettre après le {{ c.deposerApresLe | dateApp: "moyenne" }}</span>
                }
              </td>
              <td class="px-4 py-2 text-zinc-600">{{ c.banqueEmettrice }}</td>
              <td class="px-4 py-2 font-mono text-zinc-700">{{ c.reference }}</td>
              <td class="px-4 py-2 text-right tabular-nums">{{ euros(c.montant) | currency }}</td>
            </tr>
          } @empty {
            <tr><td colspan="6" class="px-4 py-8 text-center text-zinc-500">Aucun chèque n'attend sa remise en banque.</td></tr>
          }
        </tbody>
      </table>
      @if (!validee()) {
        <p class="flex justify-end gap-6 border-t border-zinc-200 px-5 py-3 text-sm" data-remise="selection">
          <span>{{ choisis().size }} chèque{{ choisis().size > 1 ? "s" : "" }}</span>
          <span class="font-semibold tabular-nums">{{ euros(totalChoisi()) | currency }}</span>
        </p>
      }
    </section>

    @if (validee(); as r) {
      <app-ecritures-source [sources]="['remise:' + r.id]" [version]="version()" />
    }
    @if (remise(); as r) {
      <section class="card mt-6 p-6">
        <h2 class="mb-3 text-sm font-semibold text-zinc-900">Historique</h2>
        <app-historique-audit entite="remise_cheques" [id]="r.id" [version]="version()" />
      </section>
    }

    @if (apercu() && remise(); as r) {
      <app-apercu-pdf [piece]="{ type: 'remise_cheques', id: r.id }" (fermer)="apercu.set(false)" />
    }
  `,
})
export class RemiseChequesComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly service = inject(ReglementsService);
  private readonly parametres = inject(ParametresService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  private readonly idRoute = toSignal(this.route.paramMap.pipe(map((p) => p.get("id"))), { requireSync: true });
  protected readonly euros = euros;

  protected readonly remise = signal<RemiseDetail | null>(null);
  protected readonly validee = computed(() => (this.remise()?.etat === "validee" ? this.remise() : null));
  protected readonly disponibles = signal<ReglementResume[]>([]);
  protected readonly choisis = signal<ReadonlySet<number>>(new Set());
  protected readonly banques = signal<Banque[]>([]);
  protected readonly banqueId = signal<number | null>(null);
  protected readonly date = signal(aujourdHui());
  protected readonly remarque = signal("");
  /** Changements pas encore enregistrés : valider attend l'enregistrement. */
  protected readonly modifie = signal(false);
  protected readonly envoi = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly apercu = signal(false);
  protected readonly version = signal(0);

  protected readonly lignes = computed(() => (this.validee() ? this.remise()!.cheques : this.disponibles()));
  protected readonly totalChoisi = computed(() => this.disponibles().filter((c) => this.choisis().has(c.id)).reduce((s, c) => s + c.montant, 0));
  protected readonly titre = computed(() => {
    const r = this.remise();
    return !r ? "Nouvelle remise de chèques" : r.numero ? `Remise de chèques ${r.numero}` : "Remise de chèques en préparation";
  });
  protected readonly sousTitre = computed(() =>
    this.remise()?.etat === "validee"
      ? "Bordereau validé : numéroté, imprimé, ses chèques sont remis en banque."
      : "Choisissez la banque et les chèques ; validez quand le bordereau part à la banque.",
  );

  /** Chèque à encaissement différé dont la date n'est pas atteinte à la date de remise. */
  protected readonly differe = (c: ReglementResume) => !!c.deposerApresLe && c.deposerApresLe > this.date();

  constructor() {
    void this.chargerBanques();
    effect(() => {
      const id = this.idRoute();
      if (id && id !== "nouvelle") void this.charger(Number(id));
      else void this.preparer();
    });
  }

  private async chargerBanques(): Promise<void> {
    try {
      const banques = (await this.parametres.listerBanques()).filter((b) => b.actif);
      this.banques.set(banques);
      if (this.banqueId() === null) this.banqueId.set(banques.find((b) => b.parDefaut)?.id ?? banques[0]?.id ?? null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  private async preparer(): Promise<void> {
    try {
      const disponibles = await this.service.chequesARemettre(null);
      this.disponibles.set(disponibles);
      const demandes = (this.route.snapshot.queryParamMap.get("cheques") ?? "").split(",").filter(Boolean).map(Number);
      this.choisis.set(new Set(demandes.length ? demandes : disponibles.filter((c) => !this.differe(c)).map((c) => c.id)));
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  private async charger(id: number): Promise<void> {
    try {
      const r = await this.service.lireRemise(id);
      this.remise.set(r);
      this.banqueId.set(r.banqueId);
      this.date.set(r.date);
      this.remarque.set(r.remarque ?? "");
      this.modifie.set(false);
      if (r.etat === "brouillon") {
        this.disponibles.set(await this.service.chequesARemettre(id));
        this.choisis.set(new Set(r.cheques.map((c) => c.id)));
      }
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected basculer(id: number): void {
    this.choisis.update((s) => {
      const copie = new Set(s);
      if (copie.has(id)) copie.delete(id);
      else copie.add(id);
      return copie;
    });
    this.modifie.set(true);
  }

  /** Tous les chèques remettables à la date choisie (les différés restent de côté). */
  protected toutSelectionner(): void {
    this.choisis.set(new Set(this.disponibles().filter((c) => !this.differe(c)).map((c) => c.id)));
    this.modifie.set(true);
  }

  protected async enregistrer(): Promise<void> {
    const saisie = { date: this.date(), banqueId: this.banqueId(), remarque: this.remarque().trim() || null, cheques: [...this.choisis()] };
    this.envoi.set(true);
    try {
      const existante = this.remise();
      const r = existante ? await this.service.modifierRemise(existante.id, saisie) : await this.service.creerRemise(saisie);
      this.notifications.succes(existante ? "Bordereau enregistré." : "Bordereau créé : vérifiez-le, puis validez la remise.");
      if (!existante) {
        await this.router.navigate(["/remises-cheques", r.id], { replaceUrl: true });
      } else {
        this.version.update((v) => v + 1);
        await this.charger(r.id);
      }
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected async valider(r: RemiseDetail): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: `Valider la remise de ${r.nombre} chèque${r.nombre > 1 ? "s" : ""} ?`,
      message: `Le bordereau reçoit son numéro et ne change plus ; ses chèques sont remis à ${r.banque} (${this.euros(r.total).toLocaleString(localeCourante(), { style: "currency", currency: "EUR" })}).`,
      libelleConfirmer: "Valider la remise",
    });
    if (!ok) return;
    this.envoi.set(true);
    try {
      const validee = await this.service.validerRemise(r.id);
      this.notifications.succes(`Remise ${validee.numero} validée.`);
      for (const a of validee.avertissements) this.notifications.erreur(a);
      this.version.update((v) => v + 1);
      await this.charger(r.id);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected async supprimer(r: RemiseDetail): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: "Supprimer ce bordereau en préparation ?",
      message: "Ses chèques attendent de nouveau leur remise en banque.",
      libelleConfirmer: "Supprimer",
      danger: true,
    });
    if (!ok) return;
    try {
      await this.service.supprimerRemise(r.id);
      this.notifications.succes("Bordereau supprimé.");
      await this.router.navigateByUrl("/remises-cheques");
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
