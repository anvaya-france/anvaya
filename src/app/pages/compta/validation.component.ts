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
import { DateAppPipe } from "../../core/i18n/dates";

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
    <app-page-header title="Validation des écritures" subtitle="Rend les écritures définitives : numéro continu par exercice, plus aucune modification.">
      <a routerLink="/parametres/exercice" class="btn btn-secondary">Exercices</a>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert" data-validation="erreur">{{ message }}</div>
    }
    @if (bilan(); as b) {
      <div class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 p-4 text-sm text-emerald-900" role="status" data-validation="bilan">
        <p class="font-medium">{{ b.validees }} écriture{{ b.validees > 1 ? "s" : "" }} validée{{ b.validees > 1 ? "s" : "" }}.</p>
        <ul class="mt-1">
          @for (n of b.numeros; track n.exercice) {
            <li>Exercice {{ exercice(n.exercice) }} : n° {{ n.premier }} à {{ n.dernier }}</li>
          }
        </ul>
        @if (b.dateVerrouillage) {
          <p>Comptabilité verrouillée jusqu'au {{ b.dateVerrouillage | dateApp: "longue" }}.</p>
        }
        @if (b.sauvegarde) {
          <p class="text-emerald-800">Sauvegarde faite juste avant : {{ fichier(b.sauvegarde) }}</p>
        }
      </div>
    }

    <section class="card mb-4 flex flex-wrap items-end gap-4 p-5 text-sm">
      <label class="flex flex-col gap-1 text-zinc-600">
        Valider jusqu'au
        <input type="date" class="input w-auto" data-champ="jusquAu" [max]="aujourdhui" [value]="jusquAu()" (change)="changerDate($any($event.target).value)" />
      </label>
      <label class="flex items-center gap-2 pb-2 text-zinc-700">
        <input type="checkbox" class="size-4 accent-brand-600" data-champ="verrouiller" [checked]="verrouiller()" (change)="verrouiller.set($any($event.target).checked)" />
        Verrouiller la période (plus rien ne pourra y être daté)
      </label>
      <button
        type="button"
        class="btn btn-primary ml-auto"
        data-action="valider-ecritures"
        [disabled]="envoi() || !apercu() || apercu()!.bloquantes.length > 0 || (apercu()!.aValider === 0 && !verrouiller())"
        (click)="valider()"
      >
        <app-icon name="lock" class="size-4" />
        Valider {{ apercu()?.aValider ?? 0 }} écriture{{ (apercu()?.aValider ?? 0) > 1 ? "s" : "" }}…
      </button>
      @if (apercu(); as a) {
        <p class="w-full text-zinc-600" data-validation="verrou">
          @if (a.dateVerrouillage) {
            Comptabilité verrouillée jusqu'au {{ a.dateVerrouillage | dateApp: "longue" }}.
          } @else {
            Rien n'est encore verrouillé.
          }
          @if (a.enRetard > 0) {
            <span class="text-amber-800">{{ a.enRetard }} écriture{{ a.enRetard > 1 ? "s" : "" }} d'avant le mois dernier ne sont pas encore validées.</span>
          }
        </p>
      }
    </section>

    @if (apercu(); as a) {
      @if (a.bloquantes.length) {
        <section class="mb-4 rounded-lg border border-rose-200 bg-rose-50 p-4 text-sm" data-validation="bloquantes">
          <p class="font-medium text-rose-900">À corriger avant de valider ({{ a.bloquantes.length }})</p>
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
          <h2 class="border-b border-zinc-200 px-5 py-3 font-semibold text-zinc-900">À valider jusqu'au {{ a.jusquAu | dateApp: "longue" }}</h2>
          <table class="data-table">
            <thead>
              <tr>
                <th scope="col">Journal</th>
                <th scope="col" class="text-right">Écritures</th>
                <th scope="col" class="text-right">Total débit</th>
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
                  <td colspan="3" class="py-8 text-center text-zinc-500">Tout est validé jusqu'à cette date.</td>
                </tr>
              }
            </tbody>
          </table>
        </section>

        <section class="card p-5 text-sm" data-validation="concordance">
          <h2 class="font-semibold text-zinc-900">Concordance avec la gestion</h2>
          <p class="mt-1 text-zinc-600">Le compte de chaque client et fournisseur comparé à ses factures non payées, avoirs et règlements libres.</p>
          @if (!a.concordance.clients.length && !a.concordance.fournisseurs.length) {
            <p class="mt-3 flex items-center gap-2 text-emerald-700" data-concordance="ok">
              <app-icon name="check-circle" class="size-4" />
              Les comptes des clients et des fournisseurs concordent.
            </p>
          }
          @for (groupe of groupes(a); track groupe.titre) {
            @if (groupe.ecarts.length) {
              <h3 class="mt-4 font-medium text-amber-900">{{ groupe.titre }} : {{ groupe.ecarts.length }} écart{{ groupe.ecarts.length > 1 ? "s" : "" }}</h3>
              <table class="data-table mt-1">
                <thead>
                  <tr>
                    <th scope="col">Tiers</th>
                    <th scope="col" class="text-right">Comptabilité</th>
                    <th scope="col" class="text-right">Gestion</th>
                    <th scope="col" class="text-right">Écart</th>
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
          <p class="mt-3 text-xs text-zinc-500">
            Un écart vient souvent d'une écriture saisie sur un compte 411 ou 401, ou d'un règlement enregistré dans l'ancien logiciel.
            Il n'empêche pas de valider.
          </p>
        </section>
      </div>

      @if (a.banques.length) {
        <section class="card mt-4 overflow-x-auto" data-validation="banques">
          <h2 class="border-b border-zinc-200 px-5 py-3 font-semibold text-zinc-900">Rapprochements bancaires</h2>
          <table class="data-table">
            <thead>
              <tr>
                <th scope="col">Banque</th>
                <th scope="col">Dernier relevé</th>
                <th scope="col" class="text-right">Opérations à pointer</th>
                <th scope="col" class="text-right">Écart</th>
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
          <p class="font-medium">À vérifier ({{ a.avertissements.length }})</p>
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

  protected groupes(a: ApercuValidation): { titre: string; ecarts: EcartTiers[]; parametre: (e: EcartTiers) => Record<string, number> }[] {
    return [
      { titre: "Clients", ecarts: a.concordance.clients, parametre: (e) => ({ client: e.id }) },
      { titre: "Fournisseurs", ecarts: a.concordance.fournisseurs, parametre: (e) => ({ fournisseur: e.id }) },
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
    const date = a.jusquAu.split("-").reverse().join("/");
    const ecarts = a.concordance.clients.length + a.concordance.fournisseurs.length;
    const ok = await this.confirmation.confirmer({
      titre: `Valider ${a.aValider} écriture${a.aValider > 1 ? "s" : ""} jusqu'au ${date} ?`,
      message:
        "La validation est définitive : chaque écriture reçoit son numéro et ne change plus (une correction passe par une nouvelle écriture). " +
        (this.verrouiller() ? `Plus rien ne pourra être daté du ${date} ou avant. ` : "") +
        "Une sauvegarde de la base est faite juste avant." +
        (ecarts ? ` Attention : ${ecarts} compte${ecarts > 1 ? "s" : ""} de tiers ne concorde${ecarts > 1 ? "nt" : ""} pas avec la gestion.` : ""),
      libelleConfirmer: "Valider",
      danger: true,
    });
    if (!ok) return;
    this.envoi.set(true);
    try {
      const b = await this.service.valider(a.jusquAu, this.verrouiller());
      this.bilan.set(b);
      this.notifications.succes(`${b.validees} écriture${b.validees > 1 ? "s" : ""} validée${b.validees > 1 ? "s" : ""}.`);
      await this.charger();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
