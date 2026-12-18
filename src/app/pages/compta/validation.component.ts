import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { ApercuValidation, BilanValidation, EcartTiers, jusquAuPropose, texteExercice } from "../../core/compta/compta.model";
import { ComptaService } from "../../core/compta/compta.service";
import { nomFichier } from "../../core/dialogues";
import { jourIso } from "../../core/reglements/reglements.logique";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";
import { DateAppPipe, formaterDate } from "../../core/i18n/dates";
import { selonNombre } from "../../core/i18n/pluriel";

/**
 * Comptabilité › Contrôle › « Validation » (étape 10D, docs/comptabilite.md) : ce que validerait
 * « Valider jusqu'au » (écritures par journal, écritures impossibles à faire, concordance des
 * comptes clients et fournisseurs), puis la validation : sauvegarde, numéros définitifs,
 * verrouillage de la période.
 */
@Component({
  selector: "app-validation",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, RouterLink, IconComponent, PageHeaderComponent],
  template: `
    <app-page-header
      title="Validation des écritures"
      i18n-title="validation des écritures|Titre de la page"
      subtitle="Rend les écritures définitives : numéro continu par exercice, plus aucune modification."
      i18n-subtitle="validation des écritures|Sous-titre de la validation"
    >
      <a routerLink="/parametres/exercice" class="btn btn-secondary" i18n="Lien vers les exercices comptables">Exercices</a>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert" data-validation="erreur">{{ message }}</div>
    }
    @if (bilan(); as b) {
      <div class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 p-4 text-sm text-emerald-900" role="status" data-validation="bilan">
        <p class="font-medium" i18n="validation des écritures|Bilan de la validation"
          >{b.validees, plural, one {{{ b.validees }} écriture validée.} other {{{ b.validees }} écritures validées.}}</p
        >
        <ul class="mt-1">
          @for (n of b.numeros; track n.exercice) {
            <li i18n="validation des écritures|Numéros donnés dans un exercice">
              Exercice {{ exercice(n.exercice) // i18n(ph="periode") }} : n° {{ n.premier // i18n(ph="premier") }} à {{ n.dernier // i18n(ph="dernier") }}
            </li>
          }
        </ul>
        @if (b.dateVerrouillage) {
          <p i18n="Verrouillage de la période comptable">Comptabilité verrouillée jusqu'au {{ b.dateVerrouillage | dateApp: "longue" // i18n(ph="date") }}.</p>
        }
        @if (b.sauvegarde) {
          <p class="text-emerald-800" i18n="Le nom du fichier de sauvegarde suit">Sauvegarde faite juste avant : {{ fichier(b.sauvegarde) // i18n(ph="fichier") }}</p>
        }
      </div>
    }

    <section class="card mb-4 flex flex-wrap items-end gap-4 p-5 text-sm">
      <label class="flex flex-col gap-1 text-zinc-600">
        <ng-container i18n="validation des écritures|Champ, date">Valider jusqu'au</ng-container>
        <input type="date" class="input w-auto" data-champ="jusquAu" [max]="aujourdhui" [value]="jusquAu()" (change)="changerDate($any($event.target).value)" />
      </label>
      <label class="flex items-center gap-2 pb-2 text-zinc-700">
        <input type="checkbox" class="size-4 accent-brand-600" data-champ="verrouiller" [checked]="verrouiller()" (change)="verrouiller.set($any($event.target).checked)" />
        <ng-container i18n="Case à cocher de la validation">Verrouiller la période (plus rien ne pourra y être daté)</ng-container>
      </label>
      <button
        type="button"
        class="btn btn-primary ml-auto"
        data-action="valider-ecritures"
        [disabled]="envoi() || !apercu() || apercu()!.bloquantes.length > 0 || (apercu()!.aValider === 0 && !verrouiller())"
        (click)="valider()"
      >
        <app-icon name="lock" class="size-4" />
        <ng-container i18n="validation des écritures|Bouton"
          >{apercu()?.aValider ?? 0, plural, one {Valider {{ apercu()?.aValider ?? 0 }} écriture…} other {Valider {{ apercu()?.aValider ?? 0 }} écritures…}}</ng-container
        >
      </button>
      @if (apercu(); as a) {
        <p class="w-full text-zinc-600" data-validation="verrou">
          @if (a.dateVerrouillage) {
            <ng-container i18n="Verrouillage de la période comptable"
              >Comptabilité verrouillée jusqu'au {{ a.dateVerrouillage | dateApp: "longue" // i18n(ph="date") }}.</ng-container
            >
          } @else {
            <ng-container i18n="Verrouillage de la période comptable">Rien n'est encore verrouillé.</ng-container>
          }
          @if (a.enRetard > 0) {
            <span class="text-amber-800" i18n="validation des écritures|Écritures anciennes pas encore validées">{a.enRetard, plural,
              one {{{ a.enRetard }} écriture d'avant le mois dernier n'est pas encore validée.}
              other {{{ a.enRetard }} écritures d'avant le mois dernier ne sont pas encore validées.}
            }</span>
          }
        </p>
      }
    </section>

    @if (apercu(); as a) {
      @if (a.bloquantes.length) {
        <section class="mb-4 rounded-lg border border-rose-200 bg-rose-50 p-4 text-sm" data-validation="bloquantes">
          <p class="font-medium text-rose-900" i18n="validation des écritures|Titre de la liste des problèmes bloquants, avec leur nombre">
            À corriger avant de valider ({{ a.bloquantes.length // i18n(ph="nombre") }})
          </p>
          <ul class="mt-2 space-y-1 text-rose-800">
            @for (x of a.bloquantes; track $index) {
              <li>
                {{ x.message }}
                @if (x.lien; as l) {
                  <a [routerLink]="l.route" class="ml-1 font-medium underline">{{ l.libelle }}</a>
                }
              </li>
            }
          </ul>
        </section>
      }

      <div class="grid gap-4 lg:grid-cols-2">
        <section class="card overflow-x-auto" data-validation="journaux">
          <h2 class="border-b border-zinc-200 px-5 py-3 font-semibold text-zinc-900" i18n="validation des écritures|Titre de la liste par journal">
            À valider jusqu'au {{ a.jusquAu | dateApp: "longue" // i18n(ph="date") }}
          </h2>
          <table class="data-table">
            <thead>
              <tr>
                <th scope="col" i18n="journal comptable|Colonne">Journal</th>
                <th scope="col" class="text-right" i18n="écriture comptable|Colonne">Écritures</th>
                <th scope="col" class="text-right" i18n="Colonne">Total débit</th>
              </tr>
            </thead>
            <tbody>
              @for (j of a.journaux; track j.journal) {
                <tr [attr.data-journal]="j.journal">
                  <td><span class="font-mono">{{ j.journal }}</span> · {{ j.libelle }}</td>
                  <td class="text-right tabular-nums">{{ j.ecritures }}</td>
                  <td class="text-right tabular-nums">{{ euros(j.debit) | currency: "EUR" }}</td>
                </tr>
              } @empty {
                <tr>
                  <td colspan="3" class="py-8 text-center text-zinc-500" i18n="validation des écritures|Liste vide">Tout est validé jusqu'à cette date.</td>
                </tr>
              }
            </tbody>
          </table>
        </section>

        <section class="card p-5 text-sm" data-validation="concordance">
          <h2 class="font-semibold text-zinc-900" i18n="Comptabilité comparée à la gestion commerciale">Concordance avec la gestion</h2>
          <p class="mt-1 text-zinc-600" i18n="règlement client|Aide de la concordance">Le compte de chaque client et fournisseur comparé à ses factures non payées, avoirs et règlements libres.</p>
          @if (!a.concordance.clients.length && !a.concordance.fournisseurs.length) {
            <p class="mt-3 flex items-center gap-2 text-emerald-700" data-concordance="ok">
              <app-icon name="check-circle" class="size-4" />
              <ng-container i18n>Les comptes des clients et des fournisseurs concordent.</ng-container>
            </p>
          }
          @for (groupe of groupes(a); track groupe.cle) {
            @if (groupe.ecarts.length) {
              <h3 class="mt-4 font-medium text-amber-900">{{ groupe.titre(groupe.ecarts.length) }}</h3>
              <table class="data-table mt-1">
                <thead>
                  <tr>
                    <th scope="col" i18n="Colonne, client ou fournisseur">Tiers</th>
                    <th scope="col" class="text-right" i18n="Colonne, solde en comptabilité">Comptabilité</th>
                    <th scope="col" class="text-right" i18n="Colonne, solde dans la gestion commerciale">Gestion</th>
                    <th scope="col" class="text-right" i18n="Colonne">Écart</th>
                  </tr>
                </thead>
                <tbody>
                  @for (e of groupe.ecarts; track e.id) {
                    <tr [attr.data-ecart]="e.code">
                      <td>
                        <a routerLink="/consultation-compte" [queryParams]="groupe.parametre(e)" class="font-mono text-xs text-brand-700 hover:underline">{{ e.code }}</a>
                      </td>
                      <td class="text-right tabular-nums">{{ euros(e.comptabilite) | currency: "EUR" }}</td>
                      <td class="text-right tabular-nums">{{ euros(e.gestion) | currency: "EUR" }}</td>
                      <td class="text-right font-medium tabular-nums text-amber-800">{{ euros(e.comptabilite - e.gestion) | currency: "EUR" }}</td>
                    </tr>
                  }
                </tbody>
              </table>
            }
          }
          <p class="mt-3 text-xs text-zinc-500" i18n="règlement client|Aide de la concordance">
            Un écart vient souvent d'une écriture saisie sur un compte 411 ou 401, ou d'un règlement enregistré dans l'ancien logiciel.
            Il n'empêche pas de valider.
          </p>
        </section>
      </div>

      @if (a.banques.length) {
        <section class="card mt-4 overflow-x-auto" data-validation="banques">
          <h2 class="border-b border-zinc-200 px-5 py-3 font-semibold text-zinc-900" i18n>Rapprochements bancaires</h2>
          <table class="data-table">
            <thead>
              <tr>
                <th scope="col" i18n="Colonne">Banque</th>
                <th scope="col" i18n="Colonne, date du dernier relevé bancaire">Dernier relevé</th>
                <th scope="col" class="text-right" i18n="Colonne">Opérations à pointer</th>
                <th scope="col" class="text-right" i18n="Colonne">Écart</th>
              </tr>
            </thead>
            <tbody>
              @for (b of a.banques; track b.banqueId) {
                <tr [attr.data-banque]="b.nom">
                  <td><a routerLink="/rapprochement" [queryParams]="{ banque: b.banqueId, vue: 'etat' }" class="text-brand-700 hover:underline">{{ b.nom }}</a></td>
                  <td>{{ b.au | dateApp: "courte" }}</td>
                  <td class="text-right tabular-nums" [class.text-amber-800]="b.aPointer > 0">{{ b.aPointer }}</td>
                  <td class="text-right tabular-nums" [class.text-emerald-700]="b.ecart === 0" [class.text-rose-700]="b.ecart !== null && b.ecart !== 0">
                    {{ b.ecart === null ? "—" : (euros(b.ecart) | currency: "EUR") }}
                  </td>
                </tr>
              }
            </tbody>
          </table>
        </section>
      }

      @if (a.avertissements.length) {
        <section class="mt-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" data-validation="avertissements">
          <p class="font-medium" i18n="Titre de la liste des anomalies, avec leur nombre">À vérifier ({{ a.avertissements.length // i18n(ph="nombre") }})</p>
          <ul class="mt-2 space-y-1">
            @for (x of a.avertissements; track $index) {
              <li>{{ x.message }}</li>
            }
          </ul>
        </section>
      }
    }
  `,
})
export class ValidationComponent {
  private readonly service = inject(ComptaService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);

  protected readonly aujourdhui = jourIso();
  protected readonly jusquAu = signal("");
  protected readonly verrouiller = signal(true);
  protected readonly apercu = signal<ApercuValidation | null>(null);
  protected readonly bilan = signal<BilanValidation | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly envoi = signal(false);

  protected readonly euros = euros;
  protected readonly exercice = texteExercice;
  protected readonly fichier = nomFichier;

  constructor() {
    void this.demarrer();
  }

  protected groupes(a: ApercuValidation): {
    cle: string;
    titre: (n: number) => string;
    ecarts: EcartTiers[];
    parametre: (e: EcartTiers) => Record<string, number>;
  }[] {
    return [
      {
        cle: "clients",
        titre: (n) =>
          selonNombre(n, {
            one: $localize`:Comptes clients qui ne concordent pas avec la gestion:Clients : ${n}:nombre: écart`,
            other: $localize`:Comptes clients qui ne concordent pas avec la gestion:Clients : ${n}:nombre: écarts`,
          }),
        ecarts: a.concordance.clients,
        parametre: (e) => ({ client: e.id }),
      },
      {
        cle: "fournisseurs",
        titre: (n) =>
          selonNombre(n, {
            one: $localize`:Comptes fournisseurs qui ne concordent pas avec la gestion:Fournisseurs : ${n}:nombre: écart`,
            other: $localize`:Comptes fournisseurs qui ne concordent pas avec la gestion:Fournisseurs : ${n}:nombre: écarts`,
          }),
        ecarts: a.concordance.fournisseurs,
        parametre: (e) => ({ fournisseur: e.id }),
      },
    ];
  }

  private async demarrer(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    try {
      const p = await this.service.lireParametres();
      this.jusquAu.set(jusquAuPropose(this.aujourdhui, p.dateVerrouillage));
      await this.charger();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected changerDate(valeur: string): void {
    if (!valeur) return;
    this.jusquAu.set(valeur);
    void this.charger();
  }

  private async charger(): Promise<void> {
    try {
      this.apercu.set(await this.service.apercuValidation(this.jusquAu()));
      this.erreur.set(null);
    } catch (e) {
      this.apercu.set(null);
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected async valider(): Promise<void> {
    const a = this.apercu();
    if (!a) return;
    const date = formaterDate(a.jusquAu);
    const ecarts = a.concordance.clients.length + a.concordance.fournisseurs.length;
    // Des phrases entières, mises bout à bout.
    const phrases = [
      $localize`:validation des écritures|Confirmation de la validation:La validation est définitive : chaque écriture reçoit son numéro et ne change plus (une correction passe par une nouvelle écriture).`,
      this.verrouiller() ? $localize`:Confirmation de la validation, période verrouillée:Plus rien ne pourra être daté du ${date}:date: ou avant.` : null,
      $localize`:Confirmation de la validation:Une sauvegarde de la base est faite juste avant.`,
      ecarts
        ? selonNombre(ecarts, {
            one: $localize`:Confirmation de la validation:Attention : ${ecarts}:nombre: compte de tiers ne concorde pas avec la gestion.`,
            other: $localize`:Confirmation de la validation:Attention : ${ecarts}:nombre: comptes de tiers ne concordent pas avec la gestion.`,
          })
        : null,
    ];
    const ok = await this.confirmation.confirmer({
      titre: selonNombre(a.aValider, {
        one: $localize`:validation des écritures|Titre de la confirmation:Valider ${a.aValider}:nombre: écriture jusqu'au ${date}:date: ?`,
        other: $localize`:validation des écritures|Titre de la confirmation:Valider ${a.aValider}:nombre: écritures jusqu'au ${date}:date: ?`,
      }),
      message: phrases.filter((p) => p !== null).join(" "),
      libelleConfirmer: $localize`:validation des écritures|Bouton qui confirme la validation:Valider`,
      danger: true,
    });
    if (!ok) return;
    this.envoi.set(true);
    try {
      const b = await this.service.valider(a.jusquAu, this.verrouiller());
      this.bilan.set(b);
      this.notifications.succes(
        selonNombre(b.validees, {
          one: $localize`:validation des écritures|Bilan de la validation:${b.validees}:nombre: écriture validée.`,
          other: $localize`:validation des écritures|Bilan de la validation:${b.validees}:nombre: écritures validées.`,
        }),
      );
      await this.charger();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
