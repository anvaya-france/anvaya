import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, effect, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { Ecriture, LIBELLES_ORIGINE, codeLettrage, etatEcriture, texteExercice } from "../../core/compta/compta.model";
import { ComptaService } from "../../core/compta/compta.service";
import { IconComponent } from "../../shared/icon.component";
import { DateAppPipe } from "../../core/i18n/dates";

/** Fiche d'une écriture comptable (étape 10A) : ses lignes, sa pièce, son état. */
@Component({
  selector: "app-fiche-ecriture",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, RouterLink, CurrencyPipe, IconComponent],
  template: `
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    @if (e(); as e) {
      <div class="mb-6">
        @if (e.origine === "manuelle" && !e.validee) {
          <a [routerLink]="['/ecritures', e.id, 'modifier']" class="btn btn-secondary float-right" data-action="modifier-ecriture">
            <app-icon name="pencil" class="size-4" />
            Modifier
          </a>
        }
        <p class="text-sm text-zinc-500"><a routerLink="/ecritures" class="hover:underline">Écritures comptables</a></p>
        <h1 class="text-2xl font-semibold tracking-tight text-zinc-900">
          {{ e.libelle }}
          <span class="ml-2 inline-flex rounded-full px-2 py-0.5 align-middle text-xs font-medium ring-1 ring-inset" [class]="etat(e).badge" data-ecriture="etat">{{ etat(e).libelle }}</span>
        </h1>
        <p class="mt-1 text-sm text-zinc-500">
          Journal <span class="font-mono" data-ecriture="journal">{{ e.journal }}</span> · {{ e.date | dateApp: "longue" }} · pièce {{ e.pieceRef }}
          @if (e.numero) {
            · n° {{ e.numero }}
          }
        </p>
      </div>

      <dl class="card mb-6 grid grid-cols-[10rem_1fr] gap-x-4 gap-y-1.5 p-5 text-sm text-zinc-600">
        <dt>Origine</dt>
        <dd class="text-zinc-900">
          {{ origine(e) }}
          @if (e.lien; as l) {
            · <a [routerLink]="l.route" class="font-medium text-brand-700 hover:underline" data-ecriture="source">{{ l.libelle }}</a>
          }
        </dd>
        <dt>Date de la pièce</dt>
        <dd>{{ e.pieceDate | dateApp: "longue" }}</dd>
        <dt>Exercice</dt>
        <dd>{{ exercice(e) }}</dd>
        @if (e.contrepassationDe) {
          <dt>Contre-passe</dt>
          <dd><a [routerLink]="['/ecritures', e.contrepassationDe]" class="text-brand-700 hover:underline">l'écriture validée</a></dd>
        }
        <dt>État</dt>
        <dd>
          @if (e.valideeLe) {
            Validée le {{ e.valideeLe | dateApp: "longue" }} : elle ne change plus.
          } @else if (e.origine === "auto") {
            Provisoire : tenue à jour d'après sa pièce jusqu'à sa validation.
          } @else {
            Provisoire : modifiable ou supprimable jusqu'à sa validation.
          }
        </dd>
      </dl>

      <section class="card overflow-x-auto">
        <table class="data-table" data-ecriture="lignes">
          <thead>
            <tr>
              <th scope="col">Compte</th>
              <th scope="col">Tiers</th>
              <th scope="col">Libellé</th>
              <th scope="col">Échéance</th>
              <th scope="col">Let.</th>
              <th scope="col" class="text-right">Débit</th>
              <th scope="col" class="text-right">Crédit</th>
            </tr>
          </thead>
          <tbody>
            @for (l of e.lignes; track l.id) {
              <tr [attr.data-compte]="l.compte">
                <td>
                  <a routerLink="/consultation-compte" [queryParams]="{ compte: l.compte, du: debutExercice(e), au: finExercice(e) }" class="font-mono hover:underline" title="Consulter le compte">{{ l.compte }}</a>
                  <span class="ml-1 text-xs text-zinc-500">{{ l.compteLibelle }}</span>
                </td>
                <td>
                  @if (l.tiersCode) {
                    <span class="font-mono text-xs">{{ l.tiersCode }}</span> <span class="ml-1 text-xs text-zinc-500">{{ l.tiersNom }}</span>
                  }
                </td>
                <td class="text-sm">{{ l.libelle }}</td>
                <td class="text-sm">{{ l.echeance ? (l.echeance | dateApp: "courte") : "" }}</td>
                <td class="font-mono text-xs" [class.text-amber-700]="l.lettragePartiel" [attr.data-lettrage]="l.lettrage ?? ''">{{ code(l.lettrage, l.lettragePartiel) }}</td>
                <td class="text-right tabular-nums">{{ l.debit ? (euros(l.debit) | currency: "EUR") : "" }}</td>
                <td class="text-right tabular-nums">{{ l.credit ? (euros(l.credit) | currency: "EUR") : "" }}</td>
              </tr>
            }
          </tbody>
          <tfoot>
            <tr class="font-medium">
              <td colspan="5">Total</td>
              <td class="text-right tabular-nums" data-ecriture="total-debit">{{ euros(totaux().debit) | currency: "EUR" }}</td>
              <td class="text-right tabular-nums">{{ euros(totaux().credit) | currency: "EUR" }}</td>
            </tr>
          </tfoot>
        </table>
      </section>
    }
  `,
})
export class FicheEcritureComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly service = inject(ComptaService);

  protected readonly id = toSignal(this.route.paramMap.pipe(map((p) => Number(p.get("id")))), { requireSync: true });
  protected readonly e = signal<Ecriture | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly euros = euros;
  protected readonly etat = etatEcriture;
  protected readonly code = codeLettrage;
  protected readonly exercice = (e: Ecriture) => texteExercice(e.exercice);
  protected readonly debutExercice = (e: Ecriture) => e.exercice.split("|")[0];
  protected readonly finExercice = (e: Ecriture) => e.exercice.split("|")[1];
  protected readonly origine = (e: Ecriture) => (e.role === "contrepassation" ? "Contre-passation automatique" : LIBELLES_ORIGINE[e.origine]);
  protected readonly totaux = computed(() => {
    const l = this.e()?.lignes ?? [];
    return { debit: l.reduce((t, x) => t + x.debit, 0), credit: l.reduce((t, x) => t + x.credit, 0) };
  });

  constructor() {
    effect(() => void this.charger(this.id()));
  }

  private async charger(id: number): Promise<void> {
    try {
      this.e.set(await this.service.lire(id));
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }
}
