import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import {
  Referentiel,
  TableauLettrage,
  VueLettrage,
  actionsSelection,
  codeLettrage,
  genreTiers,
  texteSolde,
  texteTiers,
  tiersSaisi,
} from "../../core/compta/compta.model";
import { ComptaService } from "../../core/compta/compta.service";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";

/**
 * Comptabilité › Contrôle › « Lettrage » (étape 10D, docs/comptabilite.md) : les lignes d'un
 * compte (et d'un client ou fournisseur), non lettrées ou lettrées en partie. Les factures et
 * leurs règlements se lettrent d'eux-mêmes d'après les affectations ; on lettre ici le reste.
 * Adresse : `?compte=411&client=3`.
 */
@Component({
  selector: "app-lettrage",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, RouterLink, IconComponent, PageHeaderComponent],
  template: `
    <app-page-header title="Lettrage" subtitle="Rapprochez sur un compte ce qui se solde : factures et règlements, opérations diverses.">
      <button type="button" class="btn btn-secondary" data-action="lettrer-par-montant" [disabled]="!tableau() || envoi()" (click)="parMontant()">
        <app-icon name="check" class="size-4" />
        Lettrer par montant
      </button>
    </app-page-header>
    <section class="card mb-4 flex flex-wrap items-end gap-4 p-4 text-sm">
      <label class="flex flex-col gap-1 text-zinc-600">
        Compte
        <input class="input w-32 font-mono" list="comptes-lettrage" autocomplete="off" data-champ="compte" [value]="compte()" (change)="poserCompte($any($event.target).value)" />
      </label>
      @if (genre(); as g) {
        <label class="flex flex-col gap-1 text-zinc-600">
          {{ g === "client" ? "Client" : "Fournisseur" }}
          <input class="input w-64" [attr.list]="g === 'client' ? 'clients-lettrage' : 'fournisseurs-lettrage'" autocomplete="off" data-champ="tiers" placeholder="Tous" [value]="tiersTexte()" (change)="poserTiers($any($event.target).value)" />
        </label>
      }
      <div class="flex gap-1 pb-0.5" role="group" aria-label="Lignes montrées">
        @for (v of vues; track v.id) {
          <button type="button" class="btn" [class]="vue() === v.id ? 'btn-primary' : 'btn-secondary'" [attr.data-vue]="v.id" [attr.aria-pressed]="vue() === v.id" (click)="changerVue(v.id)">{{ v.libelle }}</button>
        }
      </div>
      @if (tableau(); as t) {
        <p class="ml-auto pb-2 text-zinc-600">
          {{ t.compteLibelle }} · non lettré : <span class="font-semibold tabular-nums text-zinc-900" data-lettrage="solde">{{ solde(t.soldeNonLettre) }}</span>
        </p>
      }
    </section>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert" data-lettrage="erreur">{{ message }}</div>
    }
    @if (tableau(); as t) {
      <section class="card overflow-x-auto" data-etat="lettrage">
        <table class="data-table">
          <thead>
            <tr>
              <th scope="col" class="w-10"><span class="sr-only">Choisir</span></th>
              <th scope="col" class="w-28">Date</th>
              <th scope="col" class="w-14">Jnl</th>
              <th scope="col" class="w-36">Pièce</th>
              <th scope="col" class="w-28">Tiers</th>
              <th scope="col">Libellé</th>
              <th scope="col" class="w-28">Échéance</th>
              <th scope="col" class="w-32 text-right">Débit</th>
              <th scope="col" class="w-32 text-right">Crédit</th>
              <th scope="col" class="w-24">Lettrage</th>
            </tr>
          </thead>
          <tbody>
            @for (l of t.lignes; track l.id) {
              <tr [attr.data-ligne-lettrage]="l.pieceRef" [class.bg-brand-50]="choisies().has(l.id)" (click)="basculer(l.id)">
                <td><input type="checkbox" class="size-4 accent-brand-600" [checked]="choisies().has(l.id)" [attr.aria-label]="'Choisir ' + l.pieceRef" (click)="$event.stopPropagation(); basculer(l.id)" /></td>
                <td>{{ l.date | dateApp: "courte" }}</td>
                <td class="font-mono text-xs">{{ l.journal }}</td>
                <td><a [routerLink]="['/ecritures', l.ecritureId]" class="text-brand-700 hover:underline" (click)="$event.stopPropagation()">{{ l.pieceRef }}</a></td>
                <td class="font-mono text-xs">{{ l.tiersCode ?? "" }}</td>
                <td class="text-sm text-zinc-900">{{ l.libelle }}</td>
                <td class="text-sm">{{ l.echeance ? (l.echeance | dateApp: "courte") : "" }}</td>
                <td class="text-right tabular-nums">{{ l.debit ? (euros(l.debit) | currency: "EUR") : "" }}</td>
                <td class="text-right tabular-nums">{{ l.credit ? (euros(l.credit) | currency: "EUR") : "" }}</td>
                <td class="text-sm" [attr.data-code]="l.lettrage ?? ''">
                  @if (l.lettrage) {
                    <span class="font-mono font-semibold" [class.text-amber-700]="l.partiel">{{ code(l.lettrage, l.partiel) }}</span>
                    <span class="ml-1 text-xs text-zinc-500">{{ l.partiel ? "partiel" : "" }}{{ l.manuel ? "" : " · auto" }}</span>
                  }
                </td>
              </tr>
            } @empty {
              <tr>
                <td colspan="10" class="py-10 text-center text-sm text-zinc-500">
                  {{ vue() === "a_lettrer" ? "Tout est lettré sur ce compte." : "Aucune ligne sur ce compte." }}
                </td>
              </tr>
            }
          </tbody>
        </table>
      </section>
      <div class="sticky bottom-0 mt-4 flex flex-wrap items-center gap-3 rounded-xl border border-zinc-200 bg-white p-3 text-sm shadow-sm" data-lettrage="selection">
        <span class="text-zinc-600">
          {{ selection().length }} ligne{{ selection().length > 1 ? "s" : "" }} ·
          débit <span class="tabular-nums">{{ euros(totaux().debit) | currency: "EUR" }}</span> ·
          crédit <span class="tabular-nums">{{ euros(totaux().credit) | currency: "EUR" }}</span>
          @if (selection().length) {
            ·
            @if (totaux().ecart === 0) {
              <span class="font-medium text-emerald-700" data-lettrage="ecart">se soldent</span>
            } @else {
              <span class="font-medium text-amber-700" data-lettrage="ecart">écart {{ euros(abs(totaux().ecart)) | currency: "EUR" }} (lettrage partiel)</span>
            }
          }
        </span>
        @if (actions().raison; as r) {
          <span class="text-rose-700">{{ r }}</span>
        }
        <span class="ml-auto flex gap-2">
          <button type="button" class="btn btn-secondary" data-action="delettrer" [disabled]="envoi() || !actions().delettrer" (click)="delettrer()">Délettrer</button>
          <button type="button" class="btn btn-primary" data-action="lettrer" [disabled]="envoi() || !actions().lettrer" (click)="lettrer()">Lettrer</button>
        </span>
      </div>
    }
    @if (ref(); as r) {
      <datalist id="comptes-lettrage">
        @for (c of r.comptes; track c.numero) {
          <option [value]="c.numero">{{ c.numero }} · {{ c.libelle }}</option>
        }
      </datalist>
      <datalist id="clients-lettrage">
        @for (t of clients(); track t.id) {
          <option [value]="texte(t)"></option>
        }
      </datalist>
      <datalist id="fournisseurs-lettrage">
        @for (t of fournisseurs(); track t.id) {
          <option [value]="texte(t)"></option>
        }
      </datalist>
    }
  `,
})
export class LettrageComponent {
  private readonly service = inject(ComptaService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly notifications = inject(NotificationService);

  protected readonly ref = signal<Referentiel | null>(null);
  protected readonly compte = signal("411");
  protected readonly clientId = signal<number | null>(null);
  protected readonly fournisseurId = signal<number | null>(null);
  protected readonly vue = signal<VueLettrage>("a_lettrer");
  protected readonly tableau = signal<TableauLettrage | null>(null);
  protected readonly choisies = signal<ReadonlySet<number>>(new Set());
  protected readonly erreur = signal<string | null>(null);
  protected readonly envoi = signal(false);

  protected readonly euros = euros;
  protected readonly abs = Math.abs;
  protected readonly solde = texteSolde;
  protected readonly code = codeLettrage;
  protected readonly texte = texteTiers;
  protected readonly vues: { id: VueLettrage; libelle: string }[] = [
    { id: "a_lettrer", libelle: "À lettrer" },
    { id: "toutes", libelle: "Toutes" },
  ];

  protected readonly genre = computed(() => genreTiers(this.compte()));
  protected readonly clients = computed(() => this.ref()?.tiers.filter((t) => t.genre === "client") ?? []);
  protected readonly fournisseurs = computed(() => this.ref()?.tiers.filter((t) => t.genre === "fournisseur") ?? []);
  protected readonly tiersTexte = computed(() => {
    const t = this.ref()?.tiers.find((x) => (x.genre === "client" ? x.id === this.clientId() : x.id === this.fournisseurId()));
    return t ? texteTiers(t) : "";
  });
  protected readonly selection = computed(() => (this.tableau()?.lignes ?? []).filter((l) => this.choisies().has(l.id)));
  protected readonly totaux = computed(() => {
    const debit = this.selection().reduce((t, l) => t + l.debit, 0);
    const credit = this.selection().reduce((t, l) => t + l.credit, 0);
    return { debit, credit, ecart: debit - credit };
  });
  protected readonly actions = computed(() => actionsSelection(this.selection()));

  constructor() {
    const q = this.route.snapshot.queryParamMap;
    if (q.get("compte")) this.compte.set(q.get("compte")!);
    this.clientId.set(q.get("client") ? Number(q.get("client")) : null);
    this.fournisseurId.set(q.get("fournisseur") ? Number(q.get("fournisseur")) : null);
    void this.demarrer();
  }

  private async demarrer(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    try {
      this.ref.set(await this.service.referentiel());
      await this.charger();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected poserCompte(valeur: string): void {
    const compte = valeur.split("·")[0].trim();
    if (!compte) return;
    if (genreTiers(compte) !== genreTiers(this.compte())) {
      this.clientId.set(null);
      this.fournisseurId.set(null);
    }
    this.compte.set(compte);
    void this.charger();
  }

  protected poserTiers(valeur: string): void {
    const t = tiersSaisi(this.ref()?.tiers ?? [], this.genre(), valeur);
    this.clientId.set(t?.genre === "client" ? t.id : null);
    this.fournisseurId.set(t?.genre === "fournisseur" ? t.id : null);
    void this.charger();
  }

  protected changerVue(vue: VueLettrage): void {
    this.vue.set(vue);
    void this.charger();
  }

  protected basculer(id: number): void {
    const s = new Set(this.choisies());
    if (s.has(id)) s.delete(id);
    else s.add(id);
    this.choisies.set(s);
  }

  protected async charger(): Promise<void> {
    void this.router.navigate([], {
      queryParams: { compte: this.compte(), client: this.clientId(), fournisseur: this.fournisseurId() },
      replaceUrl: true,
    });
    try {
      this.tableau.set(
        await this.service.lettrage({ compte: this.compte(), clientId: this.clientId(), fournisseurId: this.fournisseurId(), vue: this.vue() }),
      );
      this.choisies.set(new Set());
      this.erreur.set(null);
    } catch (e) {
      this.tableau.set(null);
      this.erreur.set(versErreurApp(e).message);
    }
  }

  private async executer(action: () => Promise<string>): Promise<void> {
    this.envoi.set(true);
    try {
      const message = await action();
      this.notifications.succes(message);
      await this.charger();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected lettrer(): Promise<void> {
    const ids = this.selection().map((l) => l.id);
    return this.executer(async () => {
      const r = await this.service.lettrer(ids);
      return r.partiel ? `Lettrage partiel ${codeLettrage(r.code, true)} (${r.lignes} lignes).` : `Lettré ${r.code} (${r.lignes} lignes).`;
    });
  }

  protected delettrer(): Promise<void> {
    const ids = this.selection().map((l) => l.id);
    return this.executer(async () => `${await this.service.delettrer(ids)} ligne(s) délettrée(s).`);
  }

  protected parMontant(): Promise<void> {
    return this.executer(async () => {
      const n = await this.service.lettrerParMontant(this.compte(), this.clientId(), this.fournisseurId());
      return n ? `${n} lettrage${n > 1 ? "s" : ""} par montant.` : "Aucune ligne ne se solde par montant.";
    });
  }
}
