import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";

import { AvoirDisponible, EcheanceFournisseur, repartirPaiement } from "../../core/achats/achats.model";
import { AchatsService } from "../../core/achats/achats.service";
import { DECIMALES, depuisUnites, euros, versUnites } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { FournisseursService } from "../../core/fournisseurs/fournisseurs.service";
import { Banque, MoyenPaiement } from "../../core/parametres/parametres.model";
import { ParametresService } from "../../core/parametres/parametres.service";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";
import { selonNombre } from "../../core/i18n/pluriel";

const aujourdHui = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Une facture du fournisseur dans le formulaire : cochée ou non, et ce qu'on en règle. */
interface Ligne {
  echeance: EcheanceFournisseur;
  coche: boolean;
  montant: string;
}

/**
 * Trésorerie › Paiements fournisseurs › Nouveau paiement (étape 7D) : les factures du
 * fournisseur à régler, ses avoirs déduits d'abord, puis le paiement (chèque, virement, traite…).
 */
@Component({
  selector: "app-paiement-fournisseur",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, FormsModule, RouterLink, CurrencyPipe, IconComponent, PageHeaderComponent],
  template: `
    <app-page-header
      title="Nouveau paiement fournisseur"
      i18n-title="règlement fournisseur|Titre de page"
      subtitle="Les factures réglées, les avoirs déduits d'abord, puis le paiement."
      i18n-subtitle
    >
      <a routerLink="/factures-fournisseurs-a-payer" class="btn btn-secondary" i18n="bouton annuler|Quitte le formulaire sans enregistrer">Annuler</a>
    </app-page-header>

    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-rose-200 bg-rose-50 p-4 text-sm text-rose-800" role="alert" data-paiement="erreur">{{ message }}</div>
    }

    <form class="space-y-6" (ngSubmit)="enregistrer()">
      <section class="card grid gap-4 p-5 sm:grid-cols-6">
        <label class="block sm:col-span-3">
          <span class="label" i18n>Fournisseur</span>
          <select class="input" name="fournisseur" [(ngModel)]="fournisseurId" (ngModelChange)="fournisseurChange()" data-paiement="fournisseur">
            <option [ngValue]="null" disabled i18n="Liste déroulante sans choix">Choisir…</option>
            @for (f of fournisseurs.fournisseurs(); track f.id) {
              <option [ngValue]="f.id">{{ f.raisonSociale }}</option>
            }
          </select>
        </label>
        <label class="block sm:col-span-3">
          <span class="label" i18n="règlement fournisseur|Date">Date du paiement</span>
          <input type="date" class="input" name="date" [(ngModel)]="date" [max]="aujourdHui" />
        </label>
        <label class="block sm:col-span-2">
          <span class="label" i18n="Moyen de paiement">Moyen</span>
          <select class="input" name="moyen" [(ngModel)]="moyen" data-paiement="moyen">
            @for (m of moyens(); track m.code) {
              <option [value]="m.code">{{ m.libelle }}</option>
            }
          </select>
        </label>
        @if (moyen !== "especes") {
          <label class="block sm:col-span-2">
            <span class="label" i18n>Notre banque</span>
            <select class="input" name="banque" [(ngModel)]="banqueId">
              @for (b of banques(); track b.id) {
                <option [ngValue]="b.id">{{ b.nom }}</option>
              }
            </select>
          </label>
        }
        <label class="block sm:col-span-2">
          @if (moyen === "cheque") {
            <span class="label" i18n>N° du chèque</span>
          } @else {
            <span class="label" i18n="Référence du paiement">Référence</span>
          }
          <input class="input" name="reference" [(ngModel)]="reference" data-paiement="reference" />
        </label>
        @if (moyen === "traite") {
          <label class="block sm:col-span-2">
            <span class="label" i18n="échéance (date)|Traite">Échéance de la traite</span>
            <input type="date" class="input" name="dateDebit" [(ngModel)]="dateDebit" [min]="date" data-paiement="echeance-traite" />
          </label>
        }
      </section>

      <section class="card p-5" data-paiement="factures">
        <h2 class="mb-3 text-sm font-medium text-zinc-900" i18n>Factures à régler</h2>
        @if (lignes().length) {
          <table class="w-full text-sm">
            <thead class="text-left text-xs text-zinc-500">
              <tr>
                <th class="w-8 py-1"></th>
                <th class="py-1 pr-2" i18n="Colonne, numéro de la facture fournisseur">Facture</th>
                <th class="py-1 pr-2" i18n="échéance (date)|Colonne">Échéance</th>
                <th class="py-1 pr-2 text-right" i18n="Colonne">Reste dû</th>
                <th class="py-1 text-right" i18n="Colonne">À régler (€)</th>
              </tr>
            </thead>
            <tbody class="divide-y divide-zinc-100">
              @for (l of lignes(); track l.echeance.id) {
                <tr [attr.data-facture-a-regler]="l.echeance.numeroFournisseur">
                  <td class="py-2"><input type="checkbox" class="size-4 accent-brand-600" [(ngModel)]="l.coche" [name]="'coche' + l.echeance.id" (ngModelChange)="cocher(l)" [attr.aria-label]="aria.regler(l.echeance.numeroFournisseur)" /></td>
                  <td class="py-2 pr-2" i18n="Numéro chez le fournisseur, puis notre numéro">n° {{ l.echeance.numeroFournisseur // i18n(ph="numeroFournisseur") }} <span class="font-mono text-xs text-zinc-500">{{ l.echeance.numero // i18n(ph="numero") }}</span></td>
                  <td class="py-2 pr-2" [class.text-rose-700]="l.echeance.enRetard">{{ l.echeance.dateEcheance | dateApp: "moyenne" }}</td>
                  <td class="py-2 pr-2 text-right tabular-nums">{{ euros(l.echeance.reste) | currency: "EUR" }}</td>
                  <td class="py-2 text-right">
                    <input class="input w-32 text-right" inputmode="decimal" [(ngModel)]="l.montant" [name]="'montant' + l.echeance.id" [disabled]="!l.coche" (ngModelChange)="version.update((v) => v + 1)" [attr.aria-label]="aria.aRegler(l.echeance.numeroFournisseur)" />
                  </td>
                </tr>
              }
            </tbody>
          </table>
        } @else {
          @if (fournisseurId) {
            <p class="text-sm text-zinc-500" i18n>Rien à payer chez ce fournisseur.</p>
          } @else {
            <p class="text-sm text-zinc-500" i18n>Choisissez le fournisseur.</p>
          }
        }
        @if (avoirs().length) {
          <div class="mt-4 rounded-lg border border-emerald-200 bg-emerald-50 p-3 text-sm" data-paiement="avoirs">
            <p class="font-medium text-emerald-900" i18n>Avoirs du fournisseur, déduits d'abord</p>
            @for (a of avoirs(); track a.id) {
              <label class="mt-1 flex items-center gap-2">
                <input type="checkbox" class="size-4 accent-brand-600" [checked]="avoirsCoches().has(a.id)" (change)="cocherAvoir(a.id)" [attr.data-avoir]="a.numeroFournisseur" />
                <ng-container i18n="avoir (document)|Avoir disponible du fournisseur"
                  >Avoir n° {{ a.numeroFournisseur // i18n(ph="numero") }} du {{ a.date | dateApp: "moyenne" // i18n(ph="date") }} : {{ euros(a.libre) | currency: "EUR" // i18n(ph="montant") }} disponibles</ng-container
                >
              </label>
            }
          </div>
        }
        <dl class="mt-4 ml-auto w-80 space-y-1 text-sm" data-paiement="resume">
          <div class="flex justify-between"><dt i18n="Total à régler">À régler</dt><dd class="tabular-nums">{{ euros(resume().aRegler) | currency: "EUR" }}</dd></div>
          @if (resume().avoirs) {
            <div class="flex justify-between text-emerald-700"><dt i18n>Avoirs déduits</dt><dd class="tabular-nums">− {{ euros(resume().avoirs) | currency: "EUR" }}</dd></div>
          }
          <div class="flex justify-between font-semibold"><dt i18n="règlement fournisseur|Total">Montant du paiement</dt><dd class="tabular-nums" data-paiement="montant">{{ euros(resume().montant) | currency: "EUR" }}</dd></div>
        </dl>
      </section>

      <section class="card p-5">
        <label class="block">
          <span class="label" i18n>Remarque</span>
          <input class="input" name="remarque" [(ngModel)]="remarque" />
        </label>
      </section>

      <div class="flex justify-end">
        <button type="submit" class="btn btn-primary" data-paiement="enregistrer" [disabled]="envoi() || !resume().aRegler">
          <app-icon name="check" class="size-4" />
          <ng-container i18n="règlement fournisseur|Bouton">Enregistrer le paiement</ng-container>
        </button>
      </div>
    </form>
  `,
})
export class PaiementFournisseurComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly service = inject(AchatsService);
  private readonly parametres = inject(ParametresService);
  private readonly notifications = inject(NotificationService);
  protected readonly fournisseurs = inject(FournisseursService);

  protected readonly euros = euros;
  protected readonly aujourdHui = aujourdHui();
  protected readonly erreur = signal<string | null>(null);
  protected readonly envoi = signal(false);
  protected readonly moyens = signal<MoyenPaiement[]>([]);
  protected readonly banques = signal<Banque[]>([]);
  protected readonly lignes = signal<Ligne[]>([]);
  protected readonly avoirs = signal<AvoirDisponible[]>([]);
  protected readonly avoirsCoches = signal<ReadonlySet<number>>(new Set());
  /** Change à chaque saisie d'un montant (les lignes sont modifiées sur place). */
  protected readonly version = signal(0);
  protected fournisseurId: number | null = null;
  protected date = aujourdHui();
  protected moyen = "virement";
  protected banqueId: number | null = null;
  protected reference = "";
  protected dateDebit = "";
  protected remarque = "";
  /** Libellés accessibles d'une facture à régler (`n` : son numéro chez le fournisseur). */
  protected readonly aria = {
    regler: (n: string | null) => $localize`:Case à cocher d'une facture fournisseur:Régler ${n ?? ""}:numero:`,
    aRegler: (n: string | null) => $localize`:Montant à régler sur une facture fournisseur:À régler ${n ?? ""}:numero:`,
  };

  /** Ce qu'on règle, les avoirs déduits d'abord, le paiement du reste. */
  protected readonly repartition = computed(() => {
    this.version();
    const aRegler = this.lignes()
      .filter((l) => l.coche)
      .map((l) => ({ echeanceId: l.echeance.id, montant: versUnites(l.montant || "0", DECIMALES.montant) ?? 0 }));
    const avoirs = this.avoirs()
      .filter((a) => this.avoirsCoches().has(a.id))
      .map((a) => ({ avoirId: a.id, libre: a.libre }));
    return { aRegler, ...repartirPaiement(aRegler, avoirs) };
  });
  protected readonly resume = computed(() => {
    const r = this.repartition();
    const aRegler = r.aRegler.reduce((t, a) => t + a.montant, 0);
    return { aRegler, avoirs: r.avoirs.reduce((t, a) => t + a.montant, 0), montant: r.montant };
  });

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    try {
      const [moyens, banques] = await Promise.all([this.parametres.listerMoyens(), this.parametres.listerBanques(), this.fournisseurs.charger(false)]);
      this.moyens.set(moyens.filter((m) => m.actif));
      this.banques.set(banques.filter((b) => b.actif));
      this.banqueId = banques.find((b) => b.parDefaut)?.id ?? banques[0]?.id ?? null;
      // Depuis une opération de relevé (10E) : date, banque et référence de l'opération.
      const q = this.route.snapshot.queryParamMap;
      if (q.get("date")) this.date = q.get("date")!;
      if (Number(q.get("banque"))) this.banqueId = Number(q.get("banque"));
      if (q.get("reference")) this.reference = q.get("reference")!;
      const factures = (this.route.snapshot.queryParamMap.get("factures") ?? "").split(",").map(Number).filter(Boolean);
      const fournisseur = Number(this.route.snapshot.queryParamMap.get("fournisseur")) || null;
      if (factures.length) {
        const toutes = await this.service.echeancesOuvertes();
        const choisies = toutes.filter((e) => factures.includes(e.documentId));
        this.fournisseurId = choisies[0]?.fournisseurId ?? null;
        await this.chargerFournisseur(new Set(choisies.map((e) => e.id)));
      } else if (fournisseur) {
        this.fournisseurId = fournisseur;
        await this.chargerFournisseur(new Set());
      }
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  /** Les factures et avoirs du fournisseur ; `cochees` : échéances choisies d'avance. */
  private async chargerFournisseur(cochees: ReadonlySet<number>): Promise<void> {
    if (!this.fournisseurId) return;
    const [echeances, avoirs] = await Promise.all([this.service.echeancesOuvertes(this.fournisseurId), this.service.avoirsDisponibles(this.fournisseurId)]);
    this.lignes.set(echeances.map((e) => ({ echeance: e, coche: cochees.has(e.id), montant: depuisUnites(e.reste, DECIMALES.montant) })));
    this.avoirs.set(avoirs);
    // Les avoirs se déduisent d'office quand des factures sont choisies.
    this.avoirsCoches.set(new Set(cochees.size ? avoirs.map((a) => a.id) : []));
  }

  protected async fournisseurChange(): Promise<void> {
    try {
      await this.chargerFournisseur(new Set());
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected cocher(l: Ligne): void {
    if (l.coche && !l.montant) l.montant = depuisUnites(l.echeance.reste, DECIMALES.montant);
    this.version.update((v) => v + 1);
  }

  protected cocherAvoir(id: number): void {
    const coches = new Set(this.avoirsCoches());
    if (coches.has(id)) coches.delete(id);
    else coches.add(id);
    this.avoirsCoches.set(coches);
  }

  protected async enregistrer(): Promise<void> {
    const r = this.repartition();
    this.envoi.set(true);
    this.erreur.set(null);
    try {
      const resultat = await this.service.payer({
        fournisseurId: this.fournisseurId,
        date: this.date,
        moyen: this.moyen,
        montant: r.montant,
        banqueId: this.moyen === "especes" ? null : this.banqueId,
        reference: this.reference.trim() || null,
        dateDebit: this.moyen === "traite" ? this.dateDebit || null : null,
        remarque: this.remarque.trim() || null,
        affectations: r.affectations,
        avoirs: r.avoirs,
      });
      const releve = Number(this.route.snapshot.queryParamMap.get("releve")) || null;
      if (resultat.paiement && releve) {
        this.notifications.succes($localize`:règlement fournisseur|Paiement fournisseur enregistré:Paiement ${resultat.paiement.numero}:numero: enregistré.`);
        await this.router.navigate(["/rapprochement"], { queryParams: { banque: this.banqueId, pointer: releve } });
      } else if (resultat.paiement) {
        this.notifications.succes($localize`:règlement fournisseur|Paiement fournisseur enregistré:Paiement ${resultat.paiement.numero}:numero: enregistré.`);
        await this.router.navigate(["/paiements-fournisseurs", resultat.paiement.id]);
      } else {
        const n = resultat.avoirsImputes;
        this.notifications.succes(
          selonNombre(n, {
            one: $localize`${n}:nombre: avoir imputé : les factures sont réglées.`,
            other: $localize`${n}:nombre: avoirs imputés : les factures sont réglées.`,
          }),
        );
        await this.router.navigateByUrl("/factures-fournisseurs-a-payer");
      }
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
