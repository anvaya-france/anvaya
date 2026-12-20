import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, effect, inject, input, output, signal } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { RouterLink } from "@angular/router";

import { DECIMALES, depuisUnites, euros, versUnites } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { libelleRetard } from "../../core/reglements/reglements.logique";
import { EcheanceOuverte, LIBELLES_NATURE_ECHEANCE, NatureEcheance } from "../../core/reglements/reglements.model";
import { ReglementsService } from "../../core/reglements/reglements.service";
import { DocumentDetail } from "../../core/ventes/ventes.model";
import { IconComponent } from "../icon.component";
import { NotificationService } from "../ui/notifications";
import { ApercuPdfComponent } from "../impression/apercu-pdf";
import { LIBELLES_CANAL, RelanceResume, SaisieSuiviEcheance } from "../../core/relances/relances.model";
import { RelancesService } from "../../core/relances/relances.service";
import { EcheanceDocument } from "../../core/reglements/reglements.model";
import { DateAppPipe } from "../../core/i18n/dates";

/** Ligne du formulaire d'imputation d'un avoir. */
interface LigneImputation {
  echeanceId: number;
  factureId: number;
  numero: string | null;
  nature: NatureEcheance;
  dateEcheance: string | null;
  /** Ce que l'avoir peut solder sur cette échéance (reste dû + ce qu'il y impute déjà). */
  maximum: number;
  saisie: string;
}

/**
 * Onglet « Règlements » d'une facture émise (échéances et ce qui les a réglées) ou d'un avoir
 * émis (imputations sur les factures, crédit restant au client). Phase 6.
 */
@Component({
  selector: "app-reglements-document",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, FormsModule, RouterLink, IconComponent, ApercuPdfComponent],
  template: `
    @let d = document();
    @if (d.paiement; as p) {
      <section class="card overflow-hidden" data-reglements="echeances">
        <div class="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-200 px-5 py-3">
          <h2 class="text-sm font-semibold text-zinc-900" i18n="ligne d'échéancier|Titre">Échéances</h2>
          @if (p.reste > 0) {
            <a [routerLink]="['/encaissements', 'nouveau']" [queryParams]="{ client: d.clientId, facture: d.id }" class="btn btn-primary" data-action="encaisser">
              <app-icon name="euro" class="size-4" />
              <ng-container i18n="règlement client|Bouton">Enregistrer un règlement</ng-container>
            </a>
          }
        </div>
        <table class="w-full text-sm">
          <thead>
            <tr class="border-b border-zinc-200 bg-zinc-50 text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
              <th class="px-4 py-2" i18n="ligne d'échéancier|Colonne, nature de l'échéance">Échéance</th>
              <th class="px-4 py-2" i18n="Colonne">Date</th>
              <th class="px-4 py-2 text-right" i18n="Colonne">Montant</th>
              <th class="px-4 py-2 text-right" i18n="Colonne, montant déjà payé">Réglé</th>
              <th class="px-4 py-2 text-right" i18n="Colonne, montant restant dû">Reste</th>
              <th class="w-0 px-4 py-2"><span class="sr-only" i18n="Colonne du suivi d'une échéance">Suivi</span></th>
            </tr>
          </thead>
          <tbody>
            @for (e of p.echeances; track e.id) {
              <tr class="border-b border-zinc-100" [attr.data-echeance]="e.nature">
                <td class="px-4 py-2 text-zinc-900">
                  {{ natures[e.nature] }}
                  @if (e.litige) {
                    <span class="ml-1 rounded-full bg-rose-50 px-2 py-0.5 text-xs font-medium text-rose-800" [title]="e.motifLitige ?? ''" data-suivi="litige" i18n="Pastille d'une échéance contestée par le client">Litige</span>
                  }
                  @if (e.remarque) {
                    <span class="block text-xs text-zinc-500">{{ e.remarque }}</span>
                  }
                </td>
                <td class="px-4 py-2 text-zinc-600">
                  {{ e.dateEcheance | dateApp: "moyenne" }}
                  @if (e.dateReport) {
                    <span class="block text-xs text-sky-700" data-suivi="report">
                      @if (e.motifReport) {
                        <ng-container i18n="Nouvelle date de paiement convenue avec le client, et son motif">Convenu au {{ e.dateReport | dateApp: "moyenne" // i18n(ph="date") }} : {{ e.motifReport // i18n(ph="motif") }}</ng-container>
                      } @else {
                        <ng-container i18n="Nouvelle date de paiement convenue avec le client">Convenu au {{ e.dateReport | dateApp: "moyenne" // i18n(ph="date") }}</ng-container>
                      }
                    </span>
                  }
                  @if (e.joursRetard) {
                    <span class="ml-1 text-xs font-medium text-rose-700">{{ retard(e.joursRetard) }}</span>
                  }
                </td>
                <td class="px-4 py-2 text-right tabular-nums">{{ euros(e.montant) | currency }}</td>
                <td class="px-4 py-2 text-right text-zinc-600 tabular-nums">{{ euros(e.regle) | currency }}</td>
                <td class="px-4 py-2 text-right font-medium tabular-nums" [class]="e.reste ? 'text-zinc-900' : 'text-zinc-400'" data-colonne="reste">
                  {{ euros(e.reste) | currency }}
                </td>
                <td class="px-4 py-2 text-right">
                  @if (e.reste > 0) {
                    <button type="button" class="text-xs font-medium text-brand-700 hover:underline" [attr.data-action]="'suivi-' + e.nature" (click)="ouvrirSuivi(e)" i18n="Bouton qui ouvre le suivi d'une échéance">Suivi…</button>
                  }
                </td>
              </tr>
            } @empty {
              <tr><td colspan="6" class="px-4 py-6 text-center text-zinc-500" i18n>Rien à payer : la facture est entièrement couverte par les acomptes déduits.</td></tr>
            }
          </tbody>
        </table>
        @if (suivi(); as sv) {
          <form class="grid gap-4 border-t border-zinc-200 bg-zinc-50/60 p-5 sm:grid-cols-6" data-formulaire="suivi" (submit)="$event.preventDefault(); enregistrerSuivi()">
            <p class="text-sm font-medium text-zinc-900 sm:col-span-6" i18n="Titre du suivi d'une échéance, suivi de sa nature">Suivi : {{ natures[sv.nature] // i18n(ph="nature") }}</p>
            <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-2">
              <input type="checkbox" class="size-4 accent-brand-600" name="litige" [checked]="sv.saisie.litige" (change)="sv.saisie.litige = $any($event.target).checked" />
              <ng-container i18n="Case à cocher d'une échéance contestée">En litige (plus de relance)</ng-container>
            </label>
            <input class="input sm:col-span-4" name="motifLitige" placeholder="Motif du litige" i18n-placeholder [value]="sv.saisie.motifLitige ?? ''" (input)="sv.saisie.motifLitige = $any($event.target).value" />
            <label class="block sm:col-span-2">
              <span class="label" i18n>Nouvelle date convenue</span>
              <input type="date" class="input" name="dateReport" [value]="sv.saisie.dateReport ?? ''" (input)="sv.saisie.dateReport = $any($event.target).value || null" />
            </label>
            <label class="block sm:col-span-4">
              <span class="label" i18n="Motif du report de l'échéance">Motif</span>
              <input class="input" name="motifReport" placeholder="ex. Accord téléphonique du 12/01" i18n-placeholder="Exemple de motif de report" [value]="sv.saisie.motifReport ?? ''" (input)="sv.saisie.motifReport = $any($event.target).value" />
            </label>
            <label class="block sm:col-span-6">
              <span class="label" i18n>Commentaire</span>
              <input class="input" name="remarque" [value]="sv.saisie.remarque ?? ''" (input)="sv.saisie.remarque = $any($event.target).value" />
            </label>
            <p class="text-xs text-zinc-500 sm:col-span-6" i18n>La date de la facture ne change pas : le retard et les pénalités partent de la date convenue.</p>
            <div class="flex gap-2 sm:col-span-6">
              <button type="submit" class="btn btn-primary" data-action="enregistrer-suivi" [disabled]="envoi()" i18n>Enregistrer le suivi</button>
              <button type="button" class="btn btn-secondary" (click)="suivi.set(null)" i18n="bouton annuler|Bouton qui ferme un dialogue sans rien faire">Annuler</button>
            </div>
          </form>
        }
      </section>

      @if (relances().length) {
        <section class="card mt-6 overflow-hidden" data-reglements="relances">
          <h2 class="border-b border-zinc-200 px-5 py-3 text-sm font-semibold text-zinc-900" i18n="Relances de paiement">Relances</h2>
          <ul class="divide-y divide-zinc-100 text-sm">
            @for (r of relances(); track r.id) {
              <li class="flex flex-wrap items-center justify-between gap-2 px-5 py-2.5" [attr.data-relance]="r.numero">
                <span>
                  <span class="text-zinc-500">{{ r.date | dateApp: "moyenne" }}</span>
                  <span class="ml-2 font-mono font-medium text-zinc-900">{{ r.numero }}</span>
                  <span class="ml-2 text-zinc-600">{{ r.libelleNiveau }} · {{ canaux[r.canal] }}</span>
                </span>
                @if (r.canal !== "telephone") {
                  <button type="button" class="text-xs font-medium text-brand-700 hover:underline" (click)="lettre.set(r.id)" i18n="Bouton qui montre la lettre de relance">Voir la lettre</button>
                }
              </li>
            }
          </ul>
        </section>
      }
      @if (lettre(); as id) {
        <app-apercu-pdf [piece]="{ type: 'relance', id: id }" (fermer)="lettre.set(null)" />
      }

      <section class="card mt-6 overflow-hidden" data-reglements="affectations">
        <h2 class="border-b border-zinc-200 px-5 py-3 text-sm font-semibold text-zinc-900" i18n="règlement client|Titre">Règlements reçus</h2>
        <ul class="divide-y divide-zinc-100 text-sm">
          @for (a of p.affectations; track a.id) {
            <li class="flex flex-wrap items-center justify-between gap-2 px-5 py-2.5" [attr.data-affectation]="a.origine">
              <span>
                <span class="text-zinc-500">{{ a.date | dateApp: "moyenne" }}</span>
                @switch (a.origine) {
                  @case ("reglement") {
                    <a [routerLink]="['/encaissements', a.pieceId]" class="ml-2 font-mono font-medium text-zinc-900 hover:underline">{{ a.pieceNumero }}</a>
                    <span class="ml-1 text-zinc-500">{{ a.moyen }}</span>
                  }
                  @case ("avoir") {
                    <a [routerLink]="['/avoirs', a.pieceId]" class="ml-2 font-medium text-zinc-900 hover:underline" i18n="avoir (document)|Lien vers un avoir">Avoir {{ a.pieceNumero // i18n(ph="numero") }}</a>
                  }
                  @default {
                    <span class="ml-2 text-zinc-700" i18n="règlement client|Petite différence soldée sans paiement">Écart de règlement</span>
                    @if (a.pieceId) {
                      <a [routerLink]="['/encaissements', a.pieceId]" class="ml-1 font-mono text-xs text-zinc-500 hover:underline">({{ a.pieceNumero }})</a>
                    }
                  }
                }
                @if (a.nature === "retenue") {
                  <span class="ml-1 text-xs text-zinc-500">· <ng-container i18n="Nature d'une échéance, en minuscules après un point médian">retenue de garantie</ng-container></span>
                }
              </span>
              <span class="font-medium tabular-nums">{{ euros(a.montant) | currency }}</span>
            </li>
          } @empty {
            <li class="px-5 py-6 text-center text-zinc-500" i18n="règlement client|">Aucun règlement reçu pour cette facture.</li>
          }
        </ul>
      </section>
    }

    @if (d.credit; as c) {
      <section class="card p-5" data-reglements="credit">
        <h2 class="text-sm font-semibold text-zinc-900" i18n="avoir (document)|Titre">Crédit de l'avoir</h2>
        <dl class="mt-3 grid gap-3 text-sm sm:grid-cols-3">
          <div><dt class="text-zinc-500" i18n>Montant TTC</dt><dd class="font-medium tabular-nums">{{ euros(c.montant) | currency }}</dd></div>
          <div><dt class="text-zinc-500" i18n="Montant d'un avoir déduit de factures">Imputé sur des factures</dt><dd class="font-medium tabular-nums">{{ euros(c.impute) | currency }}</dd></div>
          <div>
            <dt class="text-zinc-500" i18n>Crédit restant au client</dt>
            <dd class="font-semibold tabular-nums" [class]="c.libre ? 'text-emerald-700' : 'text-zinc-900'" data-credit="libre">{{ euros(c.libre) | currency }}</dd>
          </div>
        </dl>
        <ul class="mt-4 divide-y divide-zinc-100 rounded-lg border border-zinc-200 text-sm">
          @for (i of c.imputations; track i.id) {
            <li class="flex justify-between px-4 py-2" data-imputation>
              <span>
                <a [routerLink]="['/factures', i.factureId]" class="font-medium text-zinc-900 hover:underline" i18n="Lien vers une facture">Facture {{ i.factureNumero // i18n(ph="numero") }}</a>
                <span class="ml-1 text-xs text-zinc-500">{{ natures[i.nature] }} · {{ i.date | dateApp: "moyenne" }}</span>
              </span>
              <span class="tabular-nums">{{ euros(i.montant) | currency }}</span>
            </li>
          } @empty {
            <li class="px-4 py-3 text-zinc-500" i18n="Avoir déduit d'aucune facture">Imputé sur aucune facture.</li>
          }
        </ul>
        @if (!edition()) {
          <div class="mt-4 flex flex-wrap gap-2">
            <button type="button" class="btn btn-secondary" data-action="imputer" (click)="ouvrirImputation()">
              <app-icon name="pencil" class="size-4" />
              <ng-container i18n="Bouton qui déduit un avoir de factures">Imputer sur des factures…</ng-container>
            </button>
            @if (c.libre > 0) {
              <a [routerLink]="['/remboursements', 'a-faire']" [queryParams]="{ avoir: d.id }" class="btn btn-secondary" data-action="rembourser">
                <app-icon name="rotate-ccw" class="size-4" />
                <ng-container i18n="Bouton qui rembourse le crédit d'un avoir au client">Rembourser…</ng-container>
              </a>
            }
          </div>
        } @else {
          <form class="mt-4 space-y-3" data-formulaire="imputation" (ngSubmit)="enregistrer()">
            <p class="text-sm text-zinc-600" i18n>
              Indiquez ce que l'avoir solde sur chaque facture du client ; le reste du crédit peut être remboursé ou imputé plus tard.
            </p>
            <table class="w-full text-sm">
              <thead>
                <tr class="text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
                  <th class="py-1" i18n="Colonne">Facture</th>
                  <th class="py-1" i18n="échéance (date)|Colonne">Échéance</th>
                  <th class="py-1 text-right" i18n="Colonne, montant maximum imputable">Possible</th>
                  <th class="w-36 py-1 text-right" i18n="Colonne, montant de l'avoir à déduire">Imputer</th>
                </tr>
              </thead>
              <tbody>
                @for (l of lignes(); track l.echeanceId) {
                  <tr class="border-t border-zinc-100" [attr.data-ligne-imputation]="l.numero">
                    <td class="py-1.5 font-mono">{{ l.numero }} <span class="font-sans text-xs text-zinc-500">{{ natures[l.nature] }}</span></td>
                    <td class="py-1.5 text-zinc-600">{{ l.dateEcheance | dateApp: "moyenne" }}</td>
                    <td class="py-1.5 text-right tabular-nums">{{ euros(l.maximum) | currency }}</td>
                    <td class="py-1.5 text-right">
                      <input class="input w-32 text-right tabular-nums" inputmode="decimal" [name]="'imp' + l.echeanceId" [(ngModel)]="l.saisie" aria-label="Montant imputé" i18n-aria-label />
                    </td>
                  </tr>
                } @empty {
                  <tr><td colspan="4" class="py-3 text-zinc-500" i18n>Aucune facture de ce client ne reste à payer.</td></tr>
                }
              </tbody>
            </table>
            <div class="flex gap-2">
              <button type="submit" class="btn btn-primary" [disabled]="envoi()" i18n>Enregistrer les imputations</button>
              <button type="button" class="btn btn-secondary" (click)="edition.set(false)" i18n="bouton annuler|Bouton qui ferme un dialogue sans rien faire">Annuler</button>
            </div>
          </form>
        }
      </section>
    }
  `,
})
export class ReglementsDocumentComponent {
  private readonly service = inject(ReglementsService);
  private readonly notifications = inject(NotificationService);

  readonly document = input.required<DocumentDetail>();
  /** Imputations de l'avoir changées : le document est à relire. */
  readonly modifie = output<void>();

  protected readonly natures = LIBELLES_NATURE_ECHEANCE;
  protected readonly euros = euros;
  protected readonly retard = libelleRetard;
  protected readonly edition = signal(false);
  protected readonly envoi = signal(false);
  protected readonly lignes = signal<LigneImputation[]>([]);
  private readonly relancesService = inject(RelancesService);
  protected readonly canaux = LIBELLES_CANAL;
  /** Relances qui comprennent cette facture (phase 6C). */
  protected readonly relances = signal<RelanceResume[]>([]);
  protected readonly lettre = signal<number | null>(null);
  /** Formulaire de suivi d'une échéance ouvert. */
  protected readonly suivi = signal<{ id: number; nature: EcheanceDocument["nature"]; saisie: SaisieSuiviEcheance } | null>(null);

  constructor() {
    effect(() => {
      const d = this.document();
      if (d.paiement && this.relancesService.disponible) {
        void this.relancesService.lister(null, d.id).then((r) => this.relances.set(r), () => this.relances.set([]));
      }
    });
  }

  protected ouvrirSuivi(e: EcheanceDocument): void {
    this.suivi.set({
      id: e.id,
      nature: e.nature,
      saisie: { litige: e.litige, motifLitige: e.motifLitige, dateReport: e.dateReport, motifReport: e.motifReport, remarque: e.remarque },
    });
  }

  protected async enregistrerSuivi(): Promise<void> {
    const sv = this.suivi();
    if (!sv) return;
    this.envoi.set(true);
    try {
      await this.relancesService.modifierSuiviEcheance(sv.id, sv.saisie);
      this.notifications.succes($localize`:ligne d'échéancier|:Suivi de l'échéance enregistré.`);
      this.suivi.set(null);
      this.modifie.emit();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected async ouvrirImputation(): Promise<void> {
    const d = this.document();
    const c = d.credit;
    if (!c) return;
    let ouvertes: EcheanceOuverte[];
    try {
      ouvertes = await this.service.echeancesOuvertes(d.clientId);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
      return;
    }
    const lignes = new Map<number, LigneImputation>();
    for (const i of c.imputations) {
      lignes.set(i.echeanceId, {
        echeanceId: i.echeanceId,
        factureId: i.factureId,
        numero: i.factureNumero,
        nature: i.nature,
        dateEcheance: null,
        maximum: i.montant,
        saisie: depuisUnites(i.montant, DECIMALES.montant),
      });
    }
    for (const e of ouvertes) {
      const existante = lignes.get(e.id);
      if (existante) {
        existante.maximum += e.reste;
        existante.dateEcheance = e.dateEcheance;
      } else {
        lignes.set(e.id, {
          echeanceId: e.id,
          factureId: e.documentId,
          numero: e.numero,
          nature: e.nature,
          dateEcheance: e.dateEcheance,
          maximum: e.reste,
          saisie: "",
        });
      }
    }
    this.lignes.set([...lignes.values()]);
    this.edition.set(true);
  }

  protected async enregistrer(): Promise<void> {
    const imputations = [];
    for (const l of this.lignes()) {
      if (!l.saisie.trim()) continue;
      const montant = versUnites(l.saisie, DECIMALES.montant);
      if (montant === null || montant < 0) {
        this.notifications.erreur($localize`Montant invalide pour la facture ${l.numero ?? ""}:numero:.`);
        return;
      }
      if (montant > 0) imputations.push({ echeanceId: l.echeanceId, montant });
    }
    this.envoi.set(true);
    try {
      await this.service.imputerAvoir(this.document().id, imputations);
      this.notifications.succes($localize`:avoir (document)|:Imputations de l'avoir enregistrées.`);
      this.edition.set(false);
      this.modifie.emit();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
