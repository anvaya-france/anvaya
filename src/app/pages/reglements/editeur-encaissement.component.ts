import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, ElementRef, Injector, afterNextRender, computed, effect, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { DECIMALES, depuisUnites, euros, versUnites } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { Banque, MoyenPaiement } from "../../core/parametres/parametres.model";
import { ParametresService } from "../../core/parametres/parametres.service";
import { PLAFOND_ESPECES, bilanSaisie, ecartPossible, libelleRetard, repartirSurEcheances } from "../../core/reglements/reglements.logique";
import { EcheanceOuverte, LIBELLES_NATURE_ECHEANCE, ReglementDetail, SaisieReglement } from "../../core/reglements/reglements.model";
import { ReglementsService } from "../../core/reglements/reglements.service";
import { VentesService } from "../../core/ventes/ventes.service";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { HistoriqueAuditComponent } from "../../shared/tiers/historique-audit";
import { EcrituresSourceComponent } from "../../shared/compta/ecritures-source";
import { ApercuPdfComponent } from "../../shared/impression/apercu-pdf";
import { ChampComponent } from "../../shared/ui/champ";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { allerALaPremiereErreur, appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { BarreActionsComponent, SectionFormulaireComponent } from "../../shared/ui/mise-en-page";
import { NotificationService } from "../../shared/ui/notifications";
import { ChoixClientComponent } from "../../shared/ventes/choix-client";
import { DateAppPipe, formaterDate } from "../../core/i18n/dates";
import { formaterEuros } from "../../core/i18n/nombres";

const aujourdHui = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Montant saisi (texte) → centimes ; vide → 0 ; invalide → null. */
const centimes = (texte: string): number | null => (texte.trim() ? versUnites(texte, DECIMALES.montant) : 0);

/**
 * Encaissement (`/encaissements/nouveau`, `/encaissements/:id`) : client, moyen, montant, puis
 * répartition sur ses échéances (les plus anciennes d'abord), écart toléré, reste au crédit.
 * Depuis une facture (`?client=&facture=`) ou un devis / une commande (`?client=&document=`, acompte).
 */
@Component({
  selector: "app-editeur-encaissement",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    DateAppPipe,
    CurrencyPipe,
    ReactiveFormsModule,
    RouterLink,
    IconComponent,
    PageHeaderComponent,
    ChampComponent,
    ChoixClientComponent,
    SectionFormulaireComponent,
    BarreActionsComponent,
    HistoriqueAuditComponent,
    EcrituresSourceComponent,
    ApercuPdfComponent,
  ],
  template: `
    <a routerLink="/encaissements" class="mb-3 inline-flex items-center gap-1.5 text-sm font-medium text-zinc-500 hover:text-zinc-800">
      <app-icon name="arrow-left" class="size-4" />
      <ng-container i18n="Lien de retour vers la liste des encaissements">Encaissements</ng-container>
    </a>
    <app-page-header [title]="titre()" [subtitle]="sousTitre()">
      @if (existant(); as r) {
        @if (!r.rejete) {
          <button type="button" class="btn btn-secondary" data-action="recu" (click)="recu.set(true)">
            <app-icon name="printer" class="size-4" />
            <ng-container i18n="Bouton qui ouvre l'aperçu du reçu de paiement">Reçu de paiement</ng-container>
          </button>
        }
        @if (r.modifiable && !r.rembourse && !correction()) {
          <button type="button" class="btn btn-secondary" data-action="corriger" (click)="ouvrirCorrection()">
            <app-icon name="pencil" class="size-4" />
            <ng-container i18n="règlement client|Bouton qui ouvre la correction d'un règlement (annulé et remplacé)">Corriger…</ng-container>
          </button>
        }
        @if (r.affectable && !r.rembourse) {
          <button type="button" class="btn btn-secondary text-rose-700" data-action="rejeter" (click)="ouvrirRejet()">
            <app-icon name="rotate-ccw" class="size-4" />
            <ng-container i18n="règlement client|Bouton qui ouvre le formulaire de rejet d'un règlement impayé">Rejeter (impayé)…</ng-container>
          </button>
        }
        @if (r.modifiable && !r.rembourse) {
          <button type="button" class="btn btn-secondary text-rose-700" data-action="annuler-reglement" (click)="annuler(r)">
            <app-icon name="x" class="size-4" />
            <ng-container i18n="règlement client|Bouton qui annule un règlement saisi par erreur">Annuler…</ng-container>
          </button>
        }
      }
    </app-page-header>

    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    @if (rejet(); as rj) {
      <form class="card mb-6 flex flex-wrap items-end gap-4 p-4" data-transition="rejeter" (submit)="$event.preventDefault(); rejeter()">
        <label class="block">
          <span class="label" i18n="accord avec « règlement »|Date du rejet du règlement">Rejeté le</span>
          <input type="date" class="input" name="dateRejet" [max]="aujourdHui" [value]="rj.date" (input)="rj.date = $any($event.target).value" />
        </label>
        <label class="block min-w-64 flex-1">
          <span class="label"><ng-container i18n="Champ, motif du rejet">Motif</ng-container> <span class="text-rose-600" aria-hidden="true">*</span></span>
          <input class="input" name="motifRejet" required maxlength="500" placeholder="ex. Chèque sans provision" i18n-placeholder="Exemple de motif de rejet" [value]="rj.motif" (input)="rj.motif = $any($event.target).value; motifRejetSaisi.set(rj.motif)" />
        </label>
        <button type="submit" class="btn btn-primary bg-rose-600 hover:bg-rose-500" data-action="confirmer-rejet" [disabled]="envoi() || !motifRejetSaisi().trim()" i18n="règlement client|Bouton qui confirme le rejet">Rejeter le règlement</button>
        <button type="button" class="btn btn-secondary" (click)="rejet.set(null)" i18n="bouton annuler|Bouton qui ferme un dialogue sans rien faire">Annuler</button>
        <p class="w-full text-xs text-zinc-500" i18n="règlement client|Aide du formulaire de rejet d'un règlement">Les factures qu'il réglait redeviennent dues. Un rejet est définitif.</p>
      </form>
    }
    @if (correction() && existant(); as r) {
      <div class="card mb-6 space-y-3 border-amber-200 bg-amber-50 p-4" data-transition="corriger">
        <p class="text-sm text-amber-900" i18n="règlement client|Bandeau de la correction d'un règlement">
          Correction du règlement {{ r.numero // i18n(ph="numero") }} : il sera annulé et remplacé par le règlement corrigé, qui prendra un nouveau numéro. Les deux restent dans la liste des encaissements.
        </p>
        <label class="block">
          <span class="label"><ng-container i18n="Champ, motif de la correction d'un règlement">Motif de la correction</ng-container> <span class="text-rose-600" aria-hidden="true">*</span></span>
          <input class="input" name="motifCorrection" required maxlength="500" placeholder="ex. Montant mal saisi" i18n-placeholder="Exemple de motif de correction" [value]="motifCorrection()" (input)="motifCorrection.set($any($event.target).value)" />
        </label>
        <button type="button" class="btn btn-secondary" data-action="abandonner-correction" (click)="fermerCorrection()" i18n="Bouton qui abandonne la correction d'un règlement">Abandonner la correction</button>
      </div>
    }
    @if (existant(); as r) {
      @if (r.remplaceId) {
        <div class="mb-4 flex gap-3 rounded-lg border border-sky-200 bg-sky-50 p-4 text-sm text-sky-900" role="note" data-reglement="corrige">
          <app-icon name="info" class="size-5 text-sky-600" />
          <p i18n="règlement client|Bandeau d'un règlement qui en corrige un autre, annulé">Ce règlement corrige le règlement <a [routerLink]="['/encaissements', r.remplaceId]" class="font-mono font-medium underline">{{ r.remplaceNumero // i18n(ph="numero") }}</a>, annulé.</p>
        </div>
      }
      @if (r.annule) {
        <div class="mb-4 flex gap-3 rounded-lg border border-zinc-300 bg-zinc-100 p-4 text-sm text-zinc-800" role="note" data-reglement="annule">
          <app-icon name="x" class="size-5 text-zinc-500" />
          <div>
            <p i18n="règlement client|Bandeau d'un règlement annulé pour une erreur de saisie, avec le motif">Règlement annulé le {{ r.rejetEnregistreLe | dateApp: "longue" // i18n(ph="date") }} (erreur de saisie) : {{ r.motifRejet // i18n(ph="motif") }}. Il ne compte plus nulle part ; son numéro n'est pas réattribué.</p>
            @if (r.remplaceParId) {
              <p class="mt-1" i18n="règlement client|Lien vers le règlement qui corrige un règlement annulé">Remplacé par le règlement <a [routerLink]="['/encaissements', r.remplaceParId]" class="font-mono font-medium underline" data-reglement="remplace-par">{{ r.remplaceParNumero // i18n(ph="numero") }}</a>.</p>
            }
          </div>
        </div>
      } @else if (r.dateRejet) {
        <div class="mb-4 flex gap-3 rounded-lg border border-rose-200 bg-rose-50 p-4 text-sm text-rose-800" role="note" data-reglement="rejete">
          <app-icon name="x" class="size-5 text-rose-600" />
          <p>
            @if (r.motifRejet) {
              <ng-container i18n="règlement client|Bandeau d'un règlement rejeté, avec le motif du rejet">Règlement rejeté le {{ r.dateRejet | dateApp: "longue" // i18n(ph="dateRejet") }} : {{ r.motifRejet // i18n(ph="motifRejet") }}. Les factures qu'il réglait sont de nouveau dues.</ng-container>
            } @else {
              <ng-container i18n="règlement client|Bandeau d'un règlement rejeté">Règlement rejeté le {{ r.dateRejet | dateApp: "longue" // i18n(ph="dateRejet") }}. Les factures qu'il réglait sont de nouveau dues.</ng-container>
            }
          </p>
        </div>
      } @else if (r.depose) {
        <div class="mb-4 flex gap-3 rounded-lg border border-emerald-200 bg-emerald-50 p-4 text-sm text-emerald-900" role="note" data-reglement="depose">
          <app-icon name="landmark" class="size-5 text-emerald-600" />
          <p i18n="Bandeau d'un chèque remis en banque, entre parenthèses le numéro de la remise">Chèque remis en banque le {{ r.dateRemise | dateApp: "longue" // i18n(ph="dateRemise") }} (<a [routerLink]="['/remises-cheques', r.remiseId]" class="font-mono font-medium underline">{{ r.remiseNumero // i18n(ph="remiseNumero") }}</a>) : il ne se modifie plus, seule sa répartition sur les factures peut changer.</p>
        </div>
      } @else if (r.remiseId) {
        <div class="mb-4 flex gap-3 rounded-lg border border-sky-200 bg-sky-50 p-4 text-sm text-sky-900" role="note" data-reglement="sur-bordereau">
          <app-icon name="landmark" class="size-5 text-sky-600" />
          <p i18n="remise bancaire|Bandeau d'un chèque sur un bordereau en préparation">Ce chèque est sur un <a [routerLink]="['/remises-cheques', r.remiseId]" class="font-medium underline">bordereau de remise en préparation</a>.</p>
        </div>
      } @else if (!r.affectable) {
        <div class="mb-4 flex gap-3 rounded-lg border border-zinc-200 bg-zinc-50 p-4 text-sm text-zinc-700" role="note" data-reglement="verrouille">
          <app-icon name="lock" class="size-5 text-zinc-500" />
          <p i18n="clôture de l'exercice|Bandeau d'un règlement verrouillé">Ce règlement est daté dans un exercice clôturé : il ne se modifie plus.</p>
        </div>
      }
      @if (r.rembourse) {
        <div class="mb-4 rounded-lg border border-zinc-200 bg-zinc-50 p-4 text-sm text-zinc-700" role="note" data-reglement="rembourse" i18n="règlement client|Bandeau, le montant remboursé commence la phrase ; le lien mène à la liste des remboursements">
          {{ euros(r.rembourse) | currency // i18n(ph="rembourse") }} de ce règlement ont été remboursés au client (<a routerLink="/remboursements" class="underline">Remboursements</a>).
        </div>
      }
      @for (a of r.avertissements; track a) {
        <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="note">{{ a }}</div>
      }
    }

    <form class="space-y-8" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-formulaire="encaissement">
      <app-section-formulaire titre="Règlement" i18n-titre="règlement client|Section du formulaire" description="Ce que le client a payé, et comment." i18n-description="Section du formulaire">
        <div class="card grid gap-5 p-6 sm:grid-cols-6">
          <app-champ class="sm:col-span-6" libelle="Client" i18n-libelle="Champ" requis>
            <app-choix-client id="reglement-client" formControlName="clientId" />
          </app-champ>
          <app-champ class="sm:col-span-2" libelle="Date de réception" i18n-libelle="Champ, date de réception du règlement" requis>
            <input id="reglement-date" type="date" class="input" formControlName="date" [max]="aujourdHui" />
          </app-champ>
          <app-champ class="sm:col-span-2" libelle="Moyen de paiement" i18n-libelle="Champ" requis>
            <select id="reglement-moyen" class="input" formControlName="moyen">
              @for (m of moyens(); track m.code) {
                <option [value]="m.code">{{ m.libelle }}</option>
              }
            </select>
          </app-champ>
          <app-champ class="sm:col-span-2" libelle="Montant reçu" i18n-libelle="Champ" requis>
            <div class="relative">
              <input id="reglement-montant" class="input pr-8 text-right tabular-nums" inputmode="decimal" formControlName="montant" />
              <span class="pointer-events-none absolute inset-y-0 right-3 flex items-center text-sm text-zinc-500">€</span>
            </div>
          </app-champ>
          @if (moyen() === "cheque") {
            <app-champ class="sm:col-span-2" libelle="N° du chèque" i18n-libelle="Champ">
              <input id="reglement-reference" class="input" formControlName="reference" />
            </app-champ>
            <app-champ class="sm:col-span-2" libelle="Tireur" i18n-libelle="Champ, personne qui a signé le chèque" aide="Si ce n'est pas le client." i18n-aide="Aide du champ Tireur">
              <input id="reglement-tireur" class="input" formControlName="tireur" />
            </app-champ>
            <app-champ class="sm:col-span-2" libelle="Banque du chèque" i18n-libelle="Champ, banque qui a émis le chèque">
              <input id="reglement-banque-emettrice" class="input" formControlName="banqueEmettrice" />
            </app-champ>
            <app-champ class="sm:col-span-2" libelle="À remettre après le" i18n-libelle="Champ, date avant laquelle le chèque ne doit pas être déposé" aide="Chèque à encaissement différé." i18n-aide="Aide du champ « À remettre après le »">
              <input id="reglement-deposer" type="date" class="input" formControlName="deposerApresLe" />
            </app-champ>
            <p class="self-end text-xs text-zinc-500 sm:col-span-4" i18n="Trésorerie › Banque › Chèques reçus est un chemin du menu">Le chèque attend sa remise en banque : Trésorerie › Banque › Chèques reçus.</p>
          } @else if (moyen() !== "especes") {
            <app-champ class="sm:col-span-3" libelle="Banque qui reçoit" i18n-libelle="Champ, banque de l'entreprise qui reçoit le paiement">
              <select id="reglement-banque" class="input" formControlName="banqueId">
                <option [ngValue]="null">-</option>
                @for (b of banques(); track b.id) {
                  <option [ngValue]="b.id">{{ b.nom }}</option>
                }
              </select>
            </app-champ>
            <app-champ class="sm:col-span-3" libelle="Référence du paiement" i18n-libelle="Champ">
              <input id="reglement-reference" class="input" formControlName="reference" />
            </app-champ>
          }
          @if (especesAuDela()) {
            <p class="rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900 sm:col-span-6" data-reglement="plafond-especes" i18n="Plafond légal des paiements en espèces, le Code monétaire et financier est français">
              Paiement en espèces de plus de 1 000 € : interdit pour un client résidant en France (art. L112-6 du Code monétaire et financier).
            </p>
          }
          @if (documentLie(); as doc) {
            <div class="flex items-center justify-between gap-3 rounded-lg bg-brand-50 px-4 py-3 text-sm text-brand-900 sm:col-span-6" data-reglement="document-lie">
              <span>
                @switch (doc.type) {
                  @case ("commande") {
                    <ng-container i18n="Acompte versé sur une commande">Acompte reçu sur la commande <strong class="font-mono">{{ doc.numero // i18n(ph="numero") }}</strong> : il sera affecté à sa facture d'acompte à l'émission.</ng-container>
                  }
                  @case ("devis") {
                    <ng-container i18n="Acompte versé sur un devis">Acompte reçu sur le devis <strong class="font-mono">{{ doc.numero // i18n(ph="numero") }}</strong> : il sera affecté à sa facture d'acompte à l'émission.</ng-container>
                  }
                  @default {
                    <ng-container i18n="Acompte versé sur une commande ou un devis">Acompte reçu sur le document <strong class="font-mono">{{ doc.numero // i18n(ph="numero") }}</strong> : il sera affecté à sa facture d'acompte à l'émission.</ng-container>
                  }
                }
              </span>
              @if (!grilleVerrouillee()) {
                <button type="button" class="text-xs font-medium underline" (click)="documentLie.set(null)" i18n="Bouton qui détache l'acompte du document">Retirer</button>
              }
            </div>
          }
          <app-champ class="sm:col-span-6" libelle="Remarque" i18n-libelle="Champ">
            <input id="reglement-remarque" class="input" formControlName="remarque" />
          </app-champ>
          @if (existant()?.modifiable && !correction()) {
            <p class="text-xs text-zinc-500 sm:col-span-6" data-reglement="fige" i18n="règlement client|Aide d'un règlement enregistré ; « Corriger… » est le bouton du haut de la page">
              Ce qui a été reçu ne se modifie plus : une erreur se corrige avec « Corriger… » (le règlement est annulé et remplacé), sa répartition sur les factures se change ci-dessous.
            </p>
          }
        </div>
      </app-section-formulaire>

      <app-section-formulaire
        titre="Factures réglées"
        i18n-titre="Section du formulaire"
        description="Répartition du montant sur les échéances du client, les plus anciennes d'abord. Ce qui n'est pas affecté reste au crédit du client."
        i18n-description="ligne d'échéancier|Section du formulaire"
      >
        <div class="card overflow-hidden" data-reglement="affectations">
          <div class="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-200 px-5 py-3">
            <p class="text-sm text-zinc-600">
              @if (echeances().length) {
                <ng-container i18n="ligne d'échéancier|Nombre d'échéances du client à payer">{echeances().length, plural, one {{{ echeances().length }} échéance à payer} other {{{ echeances().length }} échéances à payer}}</ng-container>
              } @else if (form.controls.clientId.value) {
                <ng-container i18n>Aucune facture de ce client ne reste à payer.</ng-container>
              } @else {
                <ng-container i18n>Choisissez le client.</ng-container>
              }
            </p>
            @if (echeances().length && !grilleVerrouillee()) {
              <button type="button" class="btn btn-secondary" data-action="repartir" (click)="repartir()" i18n="Bouton qui répartit le montant sur les échéances">Répartir automatiquement</button>
            }
          </div>
          @if (echeances().length) {
            <table class="w-full text-sm">
              <thead>
                <tr class="border-b border-zinc-200 bg-zinc-50 text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
                  <th class="px-4 py-2" i18n="Colonne">Facture</th>
                  <th class="px-4 py-2" i18n="échéance (date)|Colonne">Échéance</th>
                  <th class="px-4 py-2 text-right" i18n="Colonne">Reste dû</th>
                  <th class="w-40 px-4 py-2 text-right" i18n="Colonne, montant du règlement affecté à l'échéance">Affecté</th>
                  <th class="w-28 px-4 py-2 text-right" i18n="Colonne, écart de règlement">Écart</th>
                </tr>
              </thead>
              <tbody>
                @for (e of echeances(); track e.id) {
                  <tr class="border-b border-zinc-100" [attr.data-echeance]="e.numero + '-' + e.nature">
                    <td class="px-4 py-2">
                      <a [routerLink]="['/factures', e.documentId]" class="font-mono font-medium text-zinc-900 hover:underline">{{ e.numero }}</a>
                      <span class="ml-1 text-xs text-zinc-500">{{ e.dateDocument | dateApp: "moyenne" }}</span>
                      @if (e.nature === "retenue") {
                        <span class="block text-xs text-zinc-500">{{ natures.retenue }}</span>
                      }
                    </td>
                    <td class="px-4 py-2 text-zinc-600">
                      {{ e.dateEcheance | dateApp: "moyenne" }}
                      @if (e.joursRetard) {
                        <span class="block text-xs font-medium text-rose-700">{{ retard(e.joursRetard) }}</span>
                      }
                    </td>
                    <td class="px-4 py-2 text-right tabular-nums">{{ euros(e.reste) | currency }}</td>
                    <td class="px-4 py-2 text-right">
                      <input
                        class="input w-32 text-right tabular-nums"
                        inputmode="decimal"
                        [attr.aria-label]="textes.montantAffecte(e.numero)"
                        [attr.data-affecter]="e.numero + '-' + e.nature"
                        [value]="saisies()[e.id] ?? ''"
                        [disabled]="grilleVerrouillee()"
                        (input)="saisir(e.id, $any($event.target).value)"
                      />
                    </td>
                    <td class="px-4 py-2 text-right">
                      @if (ecartDe(e); as ecart) {
                        <label class="inline-flex items-center gap-1.5 text-xs text-zinc-700" [title]="textes.solderAvecEcart(ecart)">
                          <input type="checkbox" class="size-4 accent-brand-600" [attr.data-ecart]="e.numero" [checked]="ecarts().has(e.id)" [disabled]="grilleVerrouillee()" (change)="basculerEcart(e.id)" />
                          {{ euros(ecart) | currency }}
                        </label>
                      }
                    </td>
                  </tr>
                }
              </tbody>
            </table>
          }
          <dl class="grid gap-2 border-t border-zinc-200 px-5 py-4 text-sm sm:grid-cols-3" data-reglement="bilan">
            <div><dt class="text-zinc-500" i18n>Montant reçu</dt><dd class="font-medium tabular-nums">{{ euros(montant() ?? 0) | currency }}</dd></div>
            <div><dt class="text-zinc-500" i18n>Affecté aux factures</dt><dd class="font-medium tabular-nums" data-bilan="affecte">{{ euros(bilan().affecte) | currency }}</dd></div>
            <div>
              <dt class="text-zinc-500">
                @if (bilan().libre < 0) {
                  <ng-container i18n="Montant affecté au-delà du montant reçu">Affecté en trop</ng-container>
                } @else {
                  <ng-container i18n="Part du règlement qui reste au crédit du client">Au crédit du client</ng-container>
                }
              </dt>
              <dd class="font-semibold tabular-nums" [class]="bilan().libre < 0 ? 'text-rose-700' : bilan().libre > 0 ? 'text-amber-700' : 'text-zinc-900'" data-bilan="libre">
                {{ euros(bilan().libre) | currency }}
              </dd>
            </div>
            @if (excedentPossible() && !grilleVerrouillee()) {
              <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-3">
                <input type="checkbox" class="size-4 accent-brand-600" data-ecart="excedent" [checked]="excedent()" (change)="excedent.set(!excedent())" />
                <ng-container i18n="Case à cocher">Passer le trop-perçu de {{ euros(bilan().libre) | currency // i18n(ph="libre") }} en écart de règlement plutôt que le garder au crédit du client</ng-container>
              </label>
            }
          </dl>
        </div>
      </app-section-formulaire>

      @if (existant(); as r) {
        <app-ecritures-source [sources]="['reglement:' + r.id, 'ouv_reglement:' + r.id]" [version]="version()" />
        <app-section-formulaire titre="Historique" i18n-titre="Section des modifications">
          <div class="card p-6">
            <app-historique-audit entite="reglement" [id]="r.id" [version]="version()" [libelles]="{}" />
          </div>
        </app-section-formulaire>
      }

      @if (correction()) {
        <app-barre-actions>
          <button type="button" class="btn btn-secondary" (click)="fermerCorrection()" i18n="Bouton qui abandonne la correction d'un règlement">Abandonner la correction</button>
          <button type="submit" class="btn btn-primary" data-action="enregistrer-correction" [disabled]="envoi()">
            <app-icon name="check" class="size-4" />
            <ng-container i18n="règlement client|Bouton qui annule le règlement et enregistre le règlement corrigé">Enregistrer la correction</ng-container>
          </button>
        </app-barre-actions>
      } @else if (!grilleVerrouillee()) {
        <app-barre-actions>
          <a [routerLink]="retour()" class="btn btn-secondary" i18n="bouton annuler|Bouton qui ferme un dialogue sans rien faire">Annuler</a>
          <button type="submit" class="btn btn-primary" data-action="enregistrer" [disabled]="envoi()">
            <app-icon name="check" class="size-4" />
            @if (existant()) {
              <ng-container i18n="règlement client|Bouton qui enregistre la répartition d'un règlement sur les factures">Enregistrer la répartition</ng-container>
            } @else {
              <ng-container i18n="règlement client|Bouton">Enregistrer le règlement</ng-container>
            }
          </button>
        </app-barre-actions>
      }
    </form>

    @if (recu() && existant(); as r) {
      <app-apercu-pdf [piece]="{ type: 'recu', id: r.id }" (fermer)="recu.set(false)" />
    }
  `,
})
export class EditeurEncaissementComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly service = inject(ReglementsService);
  private readonly ventes = inject(VentesService);
  private readonly parametres = inject(ParametresService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly hote = inject(ElementRef<HTMLElement>);
  private readonly injector = inject(Injector);

  private readonly idRoute = toSignal(this.route.paramMap.pipe(map((p) => p.get("id"))), { requireSync: true });
  private readonly requete = this.route.snapshot.queryParamMap;
  protected readonly aujourdHui = aujourdHui();
  protected readonly euros = euros;
  protected readonly natures = LIBELLES_NATURE_ECHEANCE;
  protected readonly retard = libelleRetard;
  protected readonly textes = {
    montantAffecte: (facture: string | null) => $localize`:Libellé accessible du montant affecté à une échéance:Montant affecté à ${facture ?? ""}:facture:`,
    solderAvecEcart: (ecart: number) => $localize`:Infobulle, solder une échéance avec un petit écart de règlement:Solder avec un écart de ${formaterEuros(this.euros(ecart))}:montant:`,
  };

  protected readonly existant = signal<ReglementDetail | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly envoi = signal(false);
  protected readonly version = signal(0);
  protected readonly moyens = signal<MoyenPaiement[]>([]);
  protected readonly banques = signal<Banque[]>([]);
  protected readonly echeances = signal<EcheanceOuverte[]>([]);
  /** Montant saisi par échéance (texte). */
  protected readonly saisies = signal<Record<number, string>>({});
  /** Échéances soldées avec un écart. */
  protected readonly ecarts = signal<ReadonlySet<number>>(new Set());
  protected readonly excedent = signal(false);
  private readonly ecartMax = signal(100);
  protected ouvrirRejet(): void {
    this.fermerCorrection();
    this.rejet.set({ date: aujourdHui(), motif: "" });
    this.motifRejetSaisi.set("");
  }

  protected async rejeter(): Promise<void> {
    const r = this.existant();
    const rj = this.rejet();
    if (!r || !rj || !rj.motif.trim()) return;
    this.envoi.set(true);
    try {
      await this.service.rejeter(r.id, rj.date, rj.motif.trim());
      this.notifications.succes($localize`:règlement client|Règlement rejeté:Règlement ${r.numero}:numero: rejeté : les factures qu'il réglait sont de nouveau dues.`);
      this.rejet.set(null);
      this.version.update((v) => v + 1);
      await this.chargerExistant(r.id);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  /** Devis ou commande dont le règlement est l'acompte (`document` : relu d'un règlement enregistré). */
  protected readonly documentLie = signal<{ id: number; numero: string; type: "commande" | "devis" | "document" } | null>(null);
  /** Facture d'où vient la saisie : on y revient après l'enregistrement. */
  private readonly factureOrigine = Number(this.requete.get("facture")) || null;
  /** Opération de relevé d'où vient la saisie (10E) : au retour, elle se pointe. */
  private readonly releveOrigine = Number(this.requete.get("releve")) || null;

  protected readonly form = new FormGroup({
    clientId: new FormControl<number | null>(null, { validators: [Validators.required] }),
    date: new FormControl(aujourdHui(), { nonNullable: true, validators: [Validators.required] }),
    moyen: new FormControl("virement", { nonNullable: true, validators: [Validators.required] }),
    montant: new FormControl("", {
      nonNullable: true,
      validators: [Validators.required, (c) => ((versUnites(c.value, DECIMALES.montant) ?? 0) > 0 ? null : { montant: $localize`:L'exemple suit le format des nombres de la langue:Indiquez un montant positif (ex. 1 250,00).` })],
    }),
    banqueId: new FormControl<number | null>(null),
    reference: new FormControl("", { nonNullable: true }),
    tireur: new FormControl("", { nonNullable: true }),
    banqueEmettrice: new FormControl("", { nonNullable: true }),
    deposerApresLe: new FormControl("", { nonNullable: true }),
    remarque: new FormControl("", { nonNullable: true }),
  });

  /** Valeurs du formulaire, champs désactivés compris (règlement verrouillé). */
  private readonly valeurs = toSignal(this.form.valueChanges.pipe(map(() => this.form.getRawValue())), { initialValue: this.form.getRawValue() });
  protected readonly moyen = computed(() => this.valeurs().moyen);
  protected readonly montant = computed(() => versUnites(this.valeurs().montant ?? "", DECIMALES.montant));
  /** Correction en cours : le règlement sera annulé et remplacé par la saisie. */
  protected readonly correction = signal(false);
  protected readonly motifCorrection = signal("");
  /** Motif du rejet saisi (le bouton attend qu'il soit rempli). */
  protected readonly motifRejetSaisi = signal("");
  /** Sa répartition ne change plus (rejeté, annulé, exercice clos) ; en correction, tout se saisit. */
  protected readonly grilleVerrouillee = computed(() => !!this.existant() && !this.existant()!.affectable && !this.correction());
  /** Aperçu du reçu de paiement. */
  protected readonly recu = signal(false);
  /** Formulaire de rejet ouvert. */
  protected readonly rejet = signal<{ date: string; motif: string } | null>(null);
  protected readonly especesAuDela = computed(() => this.moyen() === "especes" && (this.montant() ?? 0) > PLAFOND_ESPECES);

  protected readonly titre = computed(() => {
    const r = this.existant();
    return r ? $localize`:règlement client|Titre de la page:Règlement ${r.numero}:numero:` : $localize`:règlement client|Titre de la page:Enregistrer un règlement`;
  });
  protected readonly sousTitre = computed(() => {
    const r = this.existant();
    return r
      ? $localize`:Sous-titre d'un règlement, client puis moyen de paiement et date:${r.clientNom}:client: · ${r.moyenLibelle}:moyen: du ${formaterDate(r.date)}:date:`
      : $localize`:Sous-titre d'un nouveau règlement:Encaissement d'un client : virement, chèque, carte, espèces…`;
  });

  /** Montants affectés (centimes) par échéance ; null si une saisie est invalide. */
  private readonly affectations = computed(() => {
    const parts = new Map<number, number>();
    for (const [id, texte] of Object.entries(this.saisies())) {
      const c = centimes(texte);
      if (c === null || c < 0) return null;
      if (c > 0) parts.set(Number(id), c);
    }
    return parts;
  });

  protected readonly bilan = computed(() => {
    const parts = this.affectations();
    const base = bilanSaisie(this.montant() ?? 0, parts ? [...parts.values()] : []);
    return this.excedent() && this.excedentPossible() ? { affecte: base.affecte + base.libre, libre: 0 } : base;
  });

  protected readonly excedentPossible = computed(() => {
    const parts = this.affectations();
    const libre = bilanSaisie(this.montant() ?? 0, parts ? [...parts.values()] : []).libre;
    return !!parts && parts.size > 0 && libre > 0 && libre <= this.ecartMax();
  });

  protected ecartDe(e: EcheanceOuverte): number {
    return ecartPossible(e.reste, this.affectations()?.get(e.id) ?? 0, this.ecartMax());
  }

  protected readonly retour = computed(() => {
    if (this.releveOrigine) return ["/rapprochement"];
    const doc = this.documentLie();
    if (this.factureOrigine) return ["/factures", this.factureOrigine];
    if (doc) return [doc.type === "commande" ? "/commandes" : "/devis", doc.id];
    return ["/encaissements"];
  });

  constructor() {
    void this.chargerReferentiels();
    // Changer de client : ses échéances ouvertes, répartition à refaire.
    this.form.controls.clientId.valueChanges.subscribe((id) => void this.chargerEcheances(id, false));
    effect(() => {
      const id = this.idRoute();
      if (id && id !== "nouveau") void this.chargerExistant(Number(id));
      else void this.preparerNouveau();
    });
  }

  private async chargerReferentiels(): Promise<void> {
    try {
      const [moyens, banques, parametres] = await Promise.all([
        this.parametres.listerMoyens(),
        this.parametres.listerBanques(),
        this.service.lireParametres(),
      ]);
      this.moyens.set(moyens.filter((m) => m.actif || m.code === this.form.controls.moyen.value));
      this.banques.set(banques.filter((b) => b.actif));
      this.ecartMax.set(parametres.ecartMax);
      if (!this.existant() && this.form.controls.banqueId.value === null) {
        this.form.controls.banqueId.setValue(banques.find((b) => b.parDefaut)?.id ?? null);
      }
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  private async preparerNouveau(): Promise<void> {
    const client = Number(this.requete.get("client")) || null;
    const document = Number(this.requete.get("document")) || null;
    if (document) {
      try {
        const d = await this.ventes.lire(document);
        this.documentLie.set({ id: d.id, numero: d.numero ?? "", type: d.type === "commande_client" ? "commande" : "devis" });
      } catch (e) {
        this.erreur.set(versErreurApp(e).message);
      }
    }
    if (client) {
      this.form.controls.clientId.setValue(client, { emitEvent: false });
      await this.chargerEcheances(client, false);
      // Depuis une facture (son reste dû), ou des échéances cochées dans les factures non payées.
      const choisies = new Set((this.requete.get("echeances") ?? "").split(",").filter(Boolean).map(Number));
      if (this.factureOrigine || choisies.size) {
        const siennes = this.echeances().filter((e) =>
          choisies.size ? choisies.has(e.id) : e.documentId === this.factureOrigine && (e.nature === "net" || e.joursRetard > 0),
        );
        const total = siennes.reduce((s, e) => s + e.reste, 0);
        if (total > 0) {
          this.form.controls.montant.setValue(depuisUnites(total, DECIMALES.montant));
          this.saisies.set(Object.fromEntries(siennes.map((e) => [e.id, depuisUnites(e.reste, DECIMALES.montant)])));
          const moyen = siennes[0].moyenPrevu;
          if (moyen && moyen !== "prelevement") this.form.controls.moyen.setValue(moyen);
        }
      }
    }
    this.preremplirDepuisReleve();
  }

  /** Depuis une opération de relevé : montant, date, banque, référence (le reste est à vérifier). */
  private preremplirDepuisReleve(): void {
    if (!this.releveOrigine) return;
    const montant = Number(this.requete.get("montant"));
    if (montant > 0) this.form.controls.montant.setValue(depuisUnites(montant, DECIMALES.montant));
    const date = this.requete.get("date");
    if (date) this.form.controls.date.setValue(date);
    const banque = Number(this.requete.get("banque")) || null;
    if (banque) this.form.controls.banqueId.setValue(banque);
    const reference = this.requete.get("reference");
    if (reference) this.form.controls.reference.setValue(reference);
    const moyen = this.requete.get("moyen");
    if (moyen) this.form.controls.moyen.setValue(moyen);
  }

  private async chargerExistant(id: number): Promise<void> {
    try {
      const r = await this.service.lire(id);
      this.existant.set(r);
      this.form.reset(
        {
          clientId: r.clientId,
          date: r.date,
          moyen: r.moyen,
          montant: depuisUnites(r.montant, DECIMALES.montant),
          banqueId: r.banqueId,
          reference: r.reference ?? "",
          tireur: r.tireur ?? "",
          banqueEmettrice: r.banqueEmettrice ?? "",
          deposerApresLe: r.deposerApresLe ?? "",
          remarque: r.remarque ?? "",
        },
        { emitEvent: false },
      );
      this.documentLie.set(r.documentLieId ? { id: r.documentLieId, numero: r.documentLieNumero ?? "", type: "document" } : null);
      await this.chargerEcheances(r.clientId, true);
      const saisies: Record<number, string> = {};
      const ecarts = new Set<number>();
      const affecte = new Map<number, number>();
      for (const a of r.affectations) {
        if (a.echeanceId === null) continue;
        if (a.ecart) ecarts.add(a.echeanceId);
        else affecte.set(a.echeanceId, (affecte.get(a.echeanceId) ?? 0) + a.montant);
      }
      for (const [echeance, montant] of affecte) saisies[echeance] = depuisUnites(montant, DECIMALES.montant);
      this.saisies.set(saisies);
      this.ecarts.set(ecarts);
      this.excedent.set(r.affectations.some((a) => a.ecart && a.echeanceId === null));
      this.correction.set(false);
      this.appliquerVerrous(r);
      // Moyen et montant affichés : le groupe seul émet (le client ne recharge pas ses échéances).
      this.form.updateValueAndValidity();
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  /** Échéances ouvertes du client ; `garder` : conserver la répartition saisie (relecture). */
  private async chargerEcheances(clientId: number | null, garder: boolean): Promise<void> {
    if (!garder) {
      this.saisies.set({});
      this.ecarts.set(new Set());
      this.excedent.set(false);
    }
    if (!clientId) {
      this.echeances.set([]);
      return;
    }
    try {
      this.echeances.set(await this.service.echeancesOuvertes(clientId, this.existant()?.id ?? null));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected saisir(id: number, texte: string): void {
    this.saisies.update((s) => ({ ...s, [id]: texte }));
    if (!this.ecartDe(this.echeances().find((e) => e.id === id)!)) {
      this.ecarts.update((set) => {
        const copie = new Set(set);
        copie.delete(id);
        return copie;
      });
    }
  }

  protected basculerEcart(id: number): void {
    this.ecarts.update((set) => {
      const copie = new Set(set);
      if (copie.has(id)) copie.delete(id);
      else copie.add(id);
      return copie;
    });
  }

  /** Répartit le montant reçu sur les échéances, les plus anciennes d'abord. */
  protected repartir(): void {
    const parts = repartirSurEcheances(this.echeances(), this.montant() ?? 0);
    this.saisies.set(Object.fromEntries([...parts].map(([id, m]) => [id, depuisUnites(m, DECIMALES.montant)])));
    this.ecarts.set(new Set());
    this.excedent.set(false);
  }

  private saisie(): SaisieReglement | null {
    const v = this.form.getRawValue();
    const parts = this.affectations();
    if (!parts) return null;
    const ecarts = [...this.ecarts()]
      .map((id) => ({ echeanceId: id, montant: this.ecartDe(this.echeances().find((e) => e.id === id)!) }))
      .filter((e) => e.montant > 0);
    const brut = bilanSaisie(this.montant() ?? 0, [...parts.values()]);
    return {
      clientId: v.clientId,
      date: v.date,
      moyen: v.moyen,
      montant: this.montant() ?? 0,
      banqueId: v.moyen === "cheque" || v.moyen === "especes" ? null : v.banqueId,
      reference: v.reference || null,
      tireur: v.tireur || null,
      banqueEmettrice: v.banqueEmettrice || null,
      deposerApresLe: v.deposerApresLe || null,
      documentLieId: this.documentLie()?.id ?? null,
      remarque: v.remarque || null,
      affectations: [...parts].map(([echeanceId, montant]) => ({ echeanceId, montant })),
      ecarts,
      ecartExcedent: this.excedent() && this.excedentPossible() ? brut.libre : 0,
    };
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    const saisie = this.saisie();
    if (this.form.invalid || !saisie) {
      if (!saisie) this.notifications.erreur($localize`Un montant affecté n'est pas un nombre valide.`);
      allerALaPremiereErreur(this.hote.nativeElement, this.injector);
      return;
    }
    if (this.bilan().libre < 0) {
      this.notifications.erreur($localize`Les montants affectés dépassent le montant reçu.`);
      return;
    }
    const existant = this.existant();
    const motif = this.motifCorrection().trim();
    if (existant && this.correction() && !motif) {
      this.notifications.erreur($localize`:règlement client|:Indiquez le motif de la correction.`);
      this.champMotifCorrection()?.focus();
      return;
    }
    this.envoi.set(true);
    try {
      if (existant && this.correction()) {
        const n = await this.service.corriger(existant.id, saisie, motif);
        this.notifications.succes($localize`:règlement client|Règlement corrigé:Règlement ${existant.numero}:ancien: annulé et remplacé par ${n.numero}:nouveau:.`);
        await this.router.navigate(["/encaissements", n.id], { replaceUrl: true });
        return;
      }
      const r = existant ? await this.service.repartir(existant.id, saisie) : await this.service.creer(saisie);
      this.notifications.succes($localize`:règlement client|Règlement enregistré:Règlement ${r.numero}:numero: enregistré.`);
      if (!existant && this.releveOrigine) {
        await this.router.navigate(["/rapprochement"], { queryParams: { banque: this.form.controls.banqueId.value, pointer: this.releveOrigine } });
      } else if (!existant && (this.factureOrigine || this.documentLie())) {
        await this.router.navigate(this.retour());
      } else if (!existant) {
        await this.router.navigate(["/encaissements", r.id], { replaceUrl: true });
      } else {
        this.version.update((v) => v + 1);
        await this.chargerExistant(r.id);
      }
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    } finally {
      this.envoi.set(false);
    }
  }

  /** Champs modifiables : tous pour un nouveau règlement ou une correction ; sinon la remarque et la date de remise d'un chèque pas encore remis. */
  private appliquerVerrous(r: ReglementDetail | null): void {
    if (!r || this.correction()) {
      this.form.enable({ emitEvent: false });
      return;
    }
    this.form.disable({ emitEvent: false });
    if (r.affectable) {
      this.form.controls.remarque.enable({ emitEvent: false });
      if (r.moyen === "cheque" && !r.depose) this.form.controls.deposerApresLe.enable({ emitEvent: false });
    }
  }

  private champMotifCorrection(): HTMLInputElement | null {
    return (this.hote.nativeElement as HTMLElement).querySelector<HTMLInputElement>('input[name="motifCorrection"]');
  }

  protected ouvrirCorrection(): void {
    this.rejet.set(null);
    this.motifCorrection.set("");
    this.correction.set(true);
    this.appliquerVerrous(this.existant());
    afterNextRender(() => this.champMotifCorrection()?.focus(), { injector: this.injector });
  }

  /** Abandonne la correction : le règlement enregistré est relu tel quel. */
  protected fermerCorrection(): void {
    if (!this.correction()) return;
    this.correction.set(false);
    const r = this.existant();
    if (r) void this.chargerExistant(r.id);
  }

  protected async annuler(r: ReglementDetail): Promise<void> {
    const motif = await this.confirmation.demanderMotif({
      titre: $localize`:règlement client|Titre de la confirmation:Annuler le règlement ${r.numero}:numero: ?`,
      message: $localize`:règlement client|Avant l'annulation d'un règlement saisi par erreur:Pour un règlement saisi par erreur : il reste dans la liste des encaissements, ne compte plus nulle part, et son numéro n'est pas réattribué. Les factures qu'il réglait redeviennent dues. Pour un impayé, utilisez plutôt « Rejeter (impayé)… ».`,
      libelleConfirmer: $localize`:règlement client|Bouton qui confirme l'annulation d'un règlement:Annuler le règlement`,
      libelleAnnuler: $localize`:Bouton qui renonce à une annulation:Garder`,
      danger: true,
      motif: { libelle: $localize`:Champ, motif de l'annulation:Motif`, placeholder: $localize`:Exemple de motif d'annulation d'un règlement:ex. Saisi deux fois` },
    });
    if (motif === null) return;
    this.envoi.set(true);
    try {
      await this.service.annuler(r.id, motif);
      this.notifications.succes($localize`:règlement client|Règlement annulé:Règlement ${r.numero}:numero: annulé : les factures qu'il réglait sont de nouveau dues.`);
      this.version.update((v) => v + 1);
      await this.chargerExistant(r.id);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
