import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormsModule } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { INFO_TYPE_ACHAT, PaiementDetail } from "../../core/achats/achats.model";
import { AchatsService } from "../../core/achats/achats.service";
import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { EcrituresSourceComponent } from "../../shared/compta/ecritures-source";
import { IconComponent } from "../../shared/icon.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";

const aujourdHui = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Fiche d'un paiement fournisseur (étape 7D) : ce qu'il règle, « Débité le » d'un chèque. */
@Component({
  selector: "app-fiche-paiement-fournisseur",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, FormsModule, RouterLink, CurrencyPipe, IconComponent, EcrituresSourceComponent],
  template: `
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    @if (p(); as p) {
      <div class="mb-6 flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 class="text-2xl font-semibold tracking-tight text-zinc-900">
            @if (p.sens === "remboursement") {
              <ng-container i18n="Titre, remboursement reçu d'un fournisseur et son numéro"
                >Remboursement reçu <span class="font-mono" data-paiement="numero">{{ p.numero // i18n(ph="numero") }}</span></ng-container
              >
            } @else {
              <ng-container i18n="règlement fournisseur|Titre, paiement fournisseur et son numéro"
                >Paiement fournisseur <span class="font-mono" data-paiement="numero">{{ p.numero // i18n(ph="numero") }}</span></ng-container
              >
            }
          </h1>
          <p class="mt-1 text-sm text-zinc-500">
            <a [routerLink]="['/fournisseurs', p.fournisseurId]" class="font-medium text-zinc-700 hover:underline">{{ p.fournisseurNom }}</a>
            · {{ p.date | dateApp: "longue" }} · {{ p.moyenLibelle }}@if (p.reference) {&ngsp;<ng-container i18n="Référence du paiement (n° de chèque…)">n° {{ p.reference // i18n(ph="reference") }}</ng-container>}
          </p>
        </div>
        <div class="flex flex-wrap gap-2">
          @if (p.moyen === "cheque" && p.sens === "paiement") {
            <button type="button" class="btn btn-secondary" data-action="debite_le" (click)="debit.set(true)" i18n="Bouton, date de débit d'un chèque">« Débité le… »</button>
          }
          @if (p.supprimable) {
            <button type="button" class="btn btn-secondary text-rose-700" data-action="supprimer" (click)="supprimer()">
              <app-icon name="trash" class="size-4" />
              <ng-container i18n="Bouton">Supprimer</ng-container>
            </button>
          }
        </div>
      </div>

      @if (debit()) {
        <form class="card mb-6 flex flex-wrap items-end gap-4 p-4" data-paiement="debit" (ngSubmit)="debiter()">
          <label class="block">
            <span class="label" i18n>Le chèque est débité de notre compte le</span>
            <input type="date" class="input" name="dateDebit" [(ngModel)]="dateDebit" [min]="p.date" data-paiement="date-debit" />
          </label>
          <div class="flex gap-2">
            <button type="button" class="btn btn-secondary" (click)="debit.set(false)" i18n="Bouton qui ferme le formulaire sans rien faire">Retour</button>
            <button type="submit" class="btn btn-primary" [disabled]="envoi()" i18n="Bouton">Enregistrer</button>
          </div>
        </form>
      }

      <div class="grid gap-6 lg:grid-cols-3">
        <section class="card p-5 lg:col-span-2">
          @if (p.sens === "remboursement") {
            <h2 class="mb-3 text-sm font-medium text-zinc-900" i18n>Avoir remboursé</h2>
          } @else {
            <h2 class="mb-3 text-sm font-medium text-zinc-900" i18n="Ce que règle le paiement fournisseur">Ce qu'il règle</h2>
          }
          <table class="w-full text-sm" data-paiement="affectations">
            <tbody class="divide-y divide-zinc-100">
              @for (a of p.affectations; track a.id) {
                <tr>
                  <td class="py-2 pr-2">
                    @if (a.documentId) {
                      <ng-container i18n="Facture fournisseur et son numéro chez le fournisseur">Facture n° {{ a.numeroFournisseur // i18n(ph="numero") }}</ng-container>
                      <a [routerLink]="[routeFactures, a.documentId]" class="ml-1 font-mono text-xs text-brand-700 hover:underline">{{ a.factureNumero }}</a>
                    }
                    @if (a.creditType === "avoir") {
                      <span class="text-emerald-700">
                        @if (a.documentId) {
                          &ngsp;<ng-container i18n="avoir (document)|Avoir fournisseur déduit d'une facture"
                            >· avoir <a [routerLink]="[routeAvoirs, a.avoirId]" class="font-mono text-xs hover:underline">{{ a.avoirNumero // i18n(ph="numero") }}</a> déduit</ng-container
                          >
                        } @else {
                          <ng-container i18n="avoir (document)|Avoir fournisseur déduit"
                            >Avoir <a [routerLink]="[routeAvoirs, a.avoirId]" class="font-mono text-xs hover:underline">{{ a.avoirNumero // i18n(ph="numero") }}</a> déduit</ng-container
                          >
                        }
                      </span>
                    }
                  </td>
                  <td class="py-2 text-right tabular-nums">{{ euros(a.montant) | currency: "EUR" }}</td>
                </tr>
              }
            </tbody>
          </table>
        </section>
        <aside class="card space-y-1 p-5 text-sm">
          <p class="flex justify-between"><span i18n>Montant</span><span class="font-semibold tabular-nums" data-paiement="montant">{{ euros(p.montant) | currency: "EUR" }}</span></p>
          @if (p.banque) {
            <p class="flex justify-between text-zinc-600"><span i18n>Banque</span><span>{{ p.banque }}</span></p>
          }
          <p class="flex justify-between text-zinc-600" data-paiement="debite">
            <span i18n="Date de débit d'un chèque">Débité le</span>
            <span>{{ p.dateDebit ? (p.dateDebit | dateApp: "longue") : p.aDebiter ? pasEncore : "-" }}</span>
          </p>
          @if (p.virementNumero) {
            <p class="flex justify-between text-zinc-600">
              <span i18n>Virement SEPA</span>
              <a [routerLink]="['/virements-sepa', p.virementId]" class="font-mono text-brand-700 hover:underline">{{ p.virementNumero }}</a>
            </p>
          }
          @if (p.remarque) {
            <p class="pt-2 text-zinc-600">{{ p.remarque }}</p>
          }
        </aside>
      </div>
      <app-ecritures-source [sources]="[p.virementId ? 'virement:' + p.virementId : 'paiement:' + p.id]" [version]="versionEcritures()" />
    }
  `,
})
export class FichePaiementFournisseurComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly service = inject(AchatsService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);

  protected readonly euros = euros;
  protected readonly routeFactures = INFO_TYPE_ACHAT.facture_fournisseur.route;
  protected readonly routeAvoirs = INFO_TYPE_ACHAT.avoir_fournisseur.route;
  private readonly id = toSignal(this.route.paramMap.pipe(map((p) => Number(p.get("id")))), { requireSync: true });
  protected readonly p = signal<PaiementDetail | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly envoi = signal(false);
  protected readonly debit = signal(false);
  /** L'écriture comptable se relit à chaque rechargement du paiement. */
  protected readonly versionEcritures = signal(0);
  protected dateDebit = aujourdHui();
  protected readonly pasEncore = $localize`:Chèque pas encore débité:pas encore`;

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    try {
      const p = await this.service.lirePaiement(this.id());
      this.p.set(p);
      this.versionEcritures.update((v) => v + 1);
      if (p.dateDebit) this.dateDebit = p.dateDebit;
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected async debiter(): Promise<void> {
    this.envoi.set(true);
    try {
      this.p.set(await this.service.debiter(this.id(), this.dateDebit || null));
      this.debit.set(false);
      this.notifications.succes($localize`Chèque débité.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected async supprimer(): Promise<void> {
    const p = this.p();
    if (!p) return;
    const ok = await this.confirmation.confirmer({
      titre: $localize`Supprimer ${p.numero}:numero: ?`,
      message: $localize`Les factures qu'il réglait redeviennent à payer, et les avoirs déduits avec lui à imputer.`,
      libelleConfirmer: $localize`:Bouton:Supprimer`,
      danger: true,
    });
    if (!ok) return;
    try {
      await this.service.supprimerPaiement(p.id);
      this.notifications.succes($localize`:accord avec « paiement »|Paiement fournisseur supprimé:${p.numero}:numero: supprimé.`);
      await this.router.navigateByUrl("/paiements-fournisseurs");
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
