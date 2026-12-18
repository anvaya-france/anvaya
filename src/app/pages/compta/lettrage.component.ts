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
import { selonNombre } from "../../core/i18n/pluriel";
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
    <app-page-header
      title="Lettrage"
      i18n-title="Titre de la page"
      subtitle="Rapprochez sur un compte ce qui se solde : factures et règlements, opérations diverses."
      i18n-subtitle="règlement client|Sous-titre du lettrage"
    >
      <button type="button" class="btn btn-secondary" data-action="lettrer-par-montant" [disabled]="!tableau() || envoi()" (click)="parMontant()">
        <app-icon name="check" class="size-4" />
        <ng-container i18n="Bouton qui lettre les lignes de même montant">Lettrer par montant</ng-container>
      </button>
    </app-page-header>
    <section class="card mb-4 flex flex-wrap items-end gap-4 p-4 text-sm">
      <label class="flex flex-col gap-1 text-zinc-600">
        <ng-container i18n="Champ, numéro de compte général">Compte</ng-container>
        <input class="input w-32 font-mono" list="comptes-lettrage" autocomplete="off" data-champ="compte" [value]="compte()" (change)="poserCompte($any($event.target).value)" />
      </label>
      @if (genre(); as g) {
        <label class="flex flex-col gap-1 text-zinc-600">
          @if (g === "client") {
            <ng-container i18n="Champ">Client</ng-container>
          } @else {
            <ng-container i18n="Champ">Fournisseur</ng-container>
          }
          <input class="input w-64" [attr.list]="g === 'client' ? 'clients-lettrage' : 'fournisseurs-lettrage'" autocomplete="off" data-champ="tiers" placeholder="Tous" i18n-placeholder="accord avec « tiers »|Aucun client ou fournisseur choisi" [value]="tiersTexte()" (change)="poserTiers($any($event.target).value)" />
        </label>
      }
      <div class="flex gap-1 pb-0.5" role="group" aria-label="Lignes montrées" i18n-aria-label="Groupe de boutons qui filtre les lignes">
        @for (v of vues; track v.id) {
          <button type="button" class="btn" [class]="vue() === v.id ? 'btn-primary' : 'btn-secondary'" [attr.data-vue]="v.id" [attr.aria-pressed]="vue() === v.id" (click)="changerVue(v.id)">{{ v.libelle }}</button>
        }
      </div>
      @if (tableau(); as t) {
        <p class="ml-auto pb-2 text-zinc-600">
          <ng-container i18n="solde comptable|Solde non lettré du compte"
            >{{ t.compteLibelle // i18n(ph="compte") }} · non lettré :
            <span class="font-semibold tabular-nums text-zinc-900" data-lettrage="solde">{{ solde(t.soldeNonLettre) // i18n(ph="solde") }}</span></ng-container
          >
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
              <th scope="col" class="w-10"><span class="sr-only" i18n="Colonne des cases à cocher">Choisir</span></th>
              <th scope="col" class="w-28" i18n>Date</th>
              <th scope="col" class="w-14" i18n="journal comptable|Colonne, Jnl abrège journal">Jnl</th>
              <th scope="col" class="w-36" i18n="Colonne, pièce comptable">Pièce</th>
              <th scope="col" class="w-28" i18n="Colonne, client ou fournisseur">Tiers</th>
              <th scope="col" i18n="Colonne">Libellé</th>
              <th scope="col" class="w-28" i18n="échéance (date)|Colonne">Échéance</th>
              <th scope="col" class="w-32 text-right" i18n="Colonne">Débit</th>
              <th scope="col" class="w-32 text-right" i18n="Colonne">Crédit</th>
              <th scope="col" class="w-24" i18n="Colonne">Lettrage</th>
            </tr>
          </thead>
          <tbody>
            @for (l of t.lignes; track l.id) {
              <tr [attr.data-ligne-lettrage]="l.pieceRef" [class.bg-brand-50]="choisies().has(l.id)" (click)="basculer(l.id)">
                <td><input type="checkbox" class="size-4 accent-brand-600" [checked]="choisies().has(l.id)" [attr.aria-label]="textes.choisir(l.pieceRef)" (click)="$event.stopPropagation(); basculer(l.id)" /></td>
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
                    <span class="ml-1 text-xs text-zinc-500">
                      @if (l.partiel) {
                        <ng-container i18n="accord avec « lettrage »|Lettrage partiel">partiel</ng-container>
                      }
                      @if (!l.manuel) {
                        · <ng-container i18n="Lettrage automatique, d'après les affectations">auto</ng-container>
                      }
                    </span>
                  }
                </td>
              </tr>
            } @empty {
              <tr>
                <td colspan="10" class="py-10 text-center text-sm text-zinc-500">
                  @if (vue() === "a_lettrer") {
                    <ng-container i18n>Tout est lettré sur ce compte.</ng-container>
                  } @else {
                    <ng-container i18n>Aucune ligne sur ce compte.</ng-container>
                  }
                </td>
              </tr>
            }
          </tbody>
        </table>
      </section>
      <div class="sticky bottom-0 mt-4 flex flex-wrap items-center gap-3 rounded-xl border border-zinc-200 bg-white p-3 text-sm shadow-sm" data-lettrage="selection">
        <span class="text-zinc-600">
          <ng-container i18n="Total des lignes choisies"
            >{selection().length, plural, one {{{ selection().length }} ligne} other {{{ selection().length }} lignes}} · débit
            <span class="tabular-nums">{{ euros(totaux().debit) | currency: "EUR" // i18n(ph="debit") }}</span> · crédit
            <span class="tabular-nums">{{ euros(totaux().credit) | currency: "EUR" // i18n(ph="credit") }}</span></ng-container
          >
          @if (selection().length) {
            ·
            @if (totaux().ecart === 0) {
              <span class="font-medium text-emerald-700" data-lettrage="ecart" i18n="Les lignes choisies se soldent">se soldent</span>
            } @else {
              <span class="font-medium text-amber-700" data-lettrage="ecart" i18n="Écart entre débit et crédit des lignes choisies"
                >écart {{ euros(abs(totaux().ecart)) | currency: "EUR" // i18n(ph="montant") }} (lettrage partiel)</span
              >
            }
          }
        </span>
        @if (actions().raison; as r) {
          <span class="text-rose-700">{{ r }}</span>
        }
        <span class="ml-auto flex gap-2">
          <button type="button" class="btn btn-secondary" data-action="delettrer" [disabled]="envoi() || !actions().delettrer" (click)="delettrer()" i18n="Bouton">Délettrer</button>
          <button type="button" class="btn btn-primary" data-action="lettrer" [disabled]="envoi() || !actions().lettrer" (click)="lettrer()" i18n="Bouton">Lettrer</button>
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
    { id: "a_lettrer", libelle: $localize`:Filtre des lignes pas encore lettrées:À lettrer` },
    { id: "toutes", libelle: $localize`:accord avec « ligne »|Filtre qui montre toutes les lignes:Toutes` },
  ];
  protected readonly textes = {
    choisir: (piece: string) => $localize`:Libellé accessible de la case à cocher d'une ligne:Choisir ${piece}:piece:`,
  };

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
      const code = codeLettrage(r.code, r.partiel);
      if (r.partiel) {
        return selonNombre(r.lignes, {
          one: $localize`:Après un lettrage partiel:Lettrage partiel ${code}:code: (${r.lignes}:lignes: ligne).`,
          other: $localize`:Après un lettrage partiel:Lettrage partiel ${code}:code: (${r.lignes}:lignes: lignes).`,
        });
      }
      return selonNombre(r.lignes, {
        one: $localize`:Après un lettrage:Lettré ${r.code}:code: (${r.lignes}:lignes: ligne).`,
        other: $localize`:Après un lettrage:Lettré ${r.code}:code: (${r.lignes}:lignes: lignes).`,
      });
    });
  }

  protected delettrer(): Promise<void> {
    const ids = this.selection().map((l) => l.id);
    return this.executer(async () => {
      const n = await this.service.delettrer(ids);
      return selonNombre(n, {
        one: $localize`:Après un délettrage:${n}:nombre: ligne délettrée.`,
        other: $localize`:Après un délettrage:${n}:nombre: lignes délettrées.`,
      });
    });
  }

  protected parMontant(): Promise<void> {
    return this.executer(async () => {
      const n = await this.service.lettrerParMontant(this.compte(), this.clientId(), this.fournisseurId());
      if (!n) return $localize`Aucune ligne ne se solde par montant.`;
      return selonNombre(n, {
        one: $localize`:Après Lettrer par montant:${n}:nombre: lettrage par montant.`,
        other: $localize`:Après Lettrer par montant:${n}:nombre: lettrages par montant.`,
      });
    });
  }
}
