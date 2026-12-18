import { jourIso } from "../../core/reglements/reglements.logique";
import { ChangeDetectionStrategy, Component, effect, inject, input, signal } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { RouterLink } from "@angular/router";

import { DECIMALES, depuisUnites, versUnites } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { Echeance, NatureFacture } from "../../core/ventes/ventes.model";
import { VentesService } from "../../core/ventes/ventes.service";
import { IconComponent } from "../icon.component";
import { NotificationService } from "../ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";

interface LigneEcheance {
  id: number | null;
  libelle: string;
  nature: NatureFacture;
  /** % (acompte, situation) ou montant TTC en euros (acompte), en texte saisi. */
  valeur: string;
  enMontant: boolean;
  datePrevue: string;
  factureId: number | null;
  factureNumero: string | null;
  factureEtat: Echeance["factureEtat"];
}

const LIBELLES: Record<string, string> = { acompte: "Acompte", situation: "Situation", solde: "Solde" };

/**
 * Échéancier de facturation d'un devis ou d'une commande : acomptes, situations (avancement
 * cumulé visé) et solde à des dates prévues ; « Générer les factures prévisionnelles » crée
 * une facture en brouillon par échéance encore à facturer.
 */
@Component({
  selector: "app-echeancier-document",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, FormsModule, RouterLink, IconComponent],
  template: `
    <div class="card overflow-hidden" data-echeancier>
      <div class="relative overflow-x-auto">
        <table class="w-full min-w-[48rem] text-sm">
          <thead>
            <tr class="border-b border-zinc-200 bg-zinc-50 text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
              <th class="px-3 py-2.5">Libellé</th>
              <th class="w-36 px-3 py-2.5">Nature</th>
              <th class="w-40 px-3 py-2.5">Montant</th>
              <th class="w-40 px-3 py-2.5">Date prévue</th>
              <th class="w-48 px-3 py-2.5">Facture</th>
              <th class="w-10"></th>
            </tr>
          </thead>
          <tbody>
            @for (l of lignes(); track $index; let i = $index) {
              <tr class="border-b border-zinc-100" [attr.data-echeance]="i">
                @if (l.factureId) {
                  <td class="px-3 py-2">{{ l.libelle }}</td>
                  <td class="px-3 py-2">{{ libelles[l.nature] }}</td>
                  <td class="px-3 py-2">{{ texteValeur(l) }}</td>
                  <td class="px-3 py-2">{{ l.datePrevue | dateApp: "moyenne" }}</td>
                  <td class="px-3 py-2">
                    <a [routerLink]="['/factures', l.factureId]" class="font-medium text-zinc-900 hover:underline">
                      {{ l.factureNumero ?? "Prévisionnelle" }}
                    </a>
                    <span class="ml-1 text-xs text-zinc-500">{{ l.factureEtat === "emis" ? "émise" : "brouillon" }}</span>
                  </td>
                  <td></td>
                } @else {
                  <td class="px-1 py-1"><input class="cellule" [(ngModel)]="l.libelle" [disabled]="!modifiable()" aria-label="Libellé" /></td>
                  <td class="px-1 py-1">
                    <select class="cellule" [(ngModel)]="l.nature" [disabled]="!modifiable()" aria-label="Nature">
                      <option value="acompte">Acompte</option>
                      <option value="situation">Situation</option>
                      <option value="solde">Solde</option>
                    </select>
                  </td>
                  <td class="px-1 py-1">
                    @if (l.nature !== "solde") {
                      <span class="flex items-center gap-1">
                        <input class="cellule text-right" inputmode="decimal" [(ngModel)]="l.valeur" [disabled]="!modifiable()" aria-label="Valeur" />
                        @if (l.nature === "acompte") {
                          <select class="cellule w-16" [(ngModel)]="l.enMontant" [disabled]="!modifiable()" aria-label="Unité">
                            <option [ngValue]="false">%</option>
                            <option [ngValue]="true">€</option>
                          </select>
                        } @else {
                          <span class="text-zinc-500">%</span>
                        }
                      </span>
                    }
                  </td>
                  <td class="px-1 py-1"><input type="date" class="cellule" [(ngModel)]="l.datePrevue" [disabled]="!modifiable()" aria-label="Date prévue" /></td>
                  <td class="px-3 py-2 text-xs text-zinc-500">À facturer</td>
                  <td class="px-1 text-right">
                    @if (modifiable()) {
                      <button type="button" class="btn-icon p-1.5" [attr.aria-label]="'Retirer l\\'échéance ' + (i + 1)" (click)="retirer(i)">
                        <app-icon name="trash" class="size-4" />
                      </button>
                    }
                  </td>
                }
              </tr>
            } @empty {
              <tr><td colspan="6" class="px-4 py-8 text-center text-zinc-500">Aucune échéance. Ajoutez un acompte, des situations et le solde.</td></tr>
            }
          </tbody>
        </table>
      </div>
      @if (modifiable() && charge()) {
        <div class="flex flex-wrap justify-between gap-2 border-t border-zinc-200 p-4">
          <button type="button" class="btn btn-secondary" data-echeancier="ajouter" (click)="ajouter()">
            <app-icon name="plus" class="size-4" />
            Échéance
          </button>
          <div class="flex gap-2">
            <button type="button" class="btn btn-secondary" data-echeancier="enregistrer" [disabled]="envoi()" (click)="enregistrer()">Enregistrer</button>
            <button type="button" class="btn btn-primary" data-echeancier="generer" [disabled]="envoi()" (click)="generer()">
              <app-icon name="file-check" class="size-4" />
              Générer les factures prévisionnelles
            </button>
          </div>
        </div>
      }
    </div>
  `,
})
export class EcheancierDocumentComponent {
  private readonly service = inject(VentesService);
  private readonly notifications = inject(NotificationService);

  readonly documentId = input.required<number>();
  readonly modifiable = input(true);

  protected readonly lignes = signal<LigneEcheance[]>([]);
  protected readonly envoi = signal(false);
  /** Les boutons n'apparaissent qu'une fois l'échéancier lu : une ligne ajoutée avant serait écrasée. */
  protected readonly charge = signal(false);
  protected readonly libelles = LIBELLES;

  constructor() {
    effect(() => void this.charger(this.documentId()));
  }

  private async charger(id: number): Promise<void> {
    this.charge.set(false);
    try {
      this.remplir(await this.service.lireEcheancier(id));
      this.charge.set(true);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  private remplir(echeances: Echeance[]): void {
    this.lignes.set(
      echeances.map((e) => ({
        id: e.id,
        libelle: e.libelle,
        nature: e.nature,
        valeur:
          e.montantTtc !== null ? depuisUnites(e.montantTtc, DECIMALES.montant) : e.pourcent !== null ? depuisUnites(e.pourcent, DECIMALES.pourcentage) : "",
        enMontant: e.montantTtc !== null,
        datePrevue: e.datePrevue,
        factureId: e.factureId,
        factureNumero: e.factureNumero,
        factureEtat: e.factureEtat,
      })),
    );
  }

  protected texteValeur(l: LigneEcheance): string {
    if (l.nature === "solde") return "Reste";
    return l.enMontant ? `${l.valeur} € TTC` : `${l.valeur} %`;
  }

  protected ajouter(): void {
    // La date du jour en heure locale (audit : toISOString donnait la veille après minuit).
    const aujourd = jourIso();
    this.lignes.update((l) => [
      ...l,
      { id: null, libelle: "", nature: l.length ? "situation" : "acompte", valeur: "", enMontant: false, datePrevue: aujourd, factureId: null, factureNumero: null, factureEtat: null },
    ]);
  }

  protected retirer(i: number): void {
    this.lignes.update((l) => l.filter((_, j) => j !== i));
  }

  private versEcheances(): Echeance[] {
    return this.lignes().map((l) => ({
      id: l.id,
      libelle: l.libelle,
      nature: l.nature,
      pourcent: l.nature !== "solde" && !l.enMontant ? versUnites(l.valeur, DECIMALES.pourcentage) : null,
      montantTtc: l.nature === "acompte" && l.enMontant ? versUnites(l.valeur, DECIMALES.montant) : null,
      datePrevue: l.datePrevue,
      conditionPaiementId: null,
      factureId: l.factureId,
      factureNumero: l.factureNumero,
      factureEtat: l.factureEtat,
    }));
  }

  protected async enregistrer(): Promise<boolean> {
    this.envoi.set(true);
    try {
      this.remplir(await this.service.enregistrerEcheancier(this.documentId(), this.versEcheances()));
      this.notifications.succes("Échéancier enregistré.");
      return true;
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
      return false;
    } finally {
      this.envoi.set(false);
    }
  }

  protected async generer(): Promise<void> {
    if (!(await this.enregistrer())) return;
    this.envoi.set(true);
    try {
      this.remplir(await this.service.genererPrevisionnelles(this.documentId()));
      this.notifications.succes("Factures prévisionnelles créées (brouillons datés).");
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
