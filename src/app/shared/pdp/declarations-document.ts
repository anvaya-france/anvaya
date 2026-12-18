import { ChangeDetectionStrategy, Component, effect, inject, input, signal } from "@angular/core";
import { RouterLink } from "@angular/router";

import {
  ElementEreporting,
  INFO_ETAT_DECLARATION,
  LIBELLES_CATEGORIE_TRANSACTION,
  LIBELLES_NATURE_DECLARATION,
  texteMontants,
} from "../../core/pdp/pdp.model";
import { PdpService } from "../../core/pdp/pdp.service";
import { DateAppPipe } from "../../core/i18n/dates";
import { IconComponent } from "../icon.component";

/**
 * Fiche d'une facture, onglet « Règlements » (étape 12C) : ce que ce document déclare à
 * l'administration par la plateforme (vente à un particulier, facture internationale, paiement,
 * statut « Encaissée ») et où en est chaque déclaration. Rien ne s'affiche s'il n'y a rien.
 */
@Component({
  selector: "app-declarations-document",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, RouterLink, IconComponent],
  template: `
    @if (elements().length) {
      <section class="card mt-6 p-5" data-declarations>
        <div class="flex items-center gap-2">
          <app-icon name="landmark" class="size-4 text-zinc-500" />
          <h3 class="font-medium text-zinc-900" i18n>Déclarations à la plateforme</h3>
          <a routerLink="/e-reporting" class="ml-auto text-sm text-brand-700 hover:underline" i18n>E-reporting</a>
        </div>
        <ul class="mt-3 divide-y divide-zinc-100 text-sm">
          @for (e of elements(); track e.cle) {
            <li class="flex flex-wrap items-start gap-x-4 gap-y-1 py-2" [attr.data-declaration]="e.cle">
              <div class="min-w-0 flex-1">
                <p class="font-medium text-zinc-900">
                  {{ libelle(e) }}
                  @if (e.reglement) {
                    <span class="font-normal text-zinc-500">· {{ e.reglement }}</span>
                  }
                </p>
                <p class="text-xs text-zinc-500">{{ e.date | dateApp: "courte" }} · {{ montants(e) }}</p>
              </div>
              <div class="text-right">
                <span class="inline-flex rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ring-inset" [class]="etat(e).badge" [attr.data-etat-declaration]="e.etat">
                  {{ etat(e).libelle }}
                </span>
                @if (e.motif) {
                  <p class="mt-0.5 max-w-xs text-xs text-zinc-500">{{ e.motif }}</p>
                }
              </div>
            </li>
          }
        </ul>
      </section>
    }
  `,
})
export class DeclarationsDocumentComponent {
  private readonly pdp = inject(PdpService);

  readonly documentId = input.required<number>();
  readonly version = input(0);

  protected readonly elements = signal<ElementEreporting[]>([]);
  protected readonly etat = (e: ElementEreporting) => INFO_ETAT_DECLARATION[e.etat];
  protected readonly montants = (e: ElementEreporting) => texteMontants(e.montants, e.nature === "b2c_transaction" || e.nature === "b2bint_facture" || e.nature === "b2bint_facture_achat" ? "baseHt" : "ttc");
  protected readonly libelle = (e: ElementEreporting) => {
    const nature = LIBELLES_NATURE_DECLARATION[e.nature];
    const categorie = e.categorie ? (LIBELLES_CATEGORIE_TRANSACTION[e.categorie] ?? e.categorie) : null;
    if (categorie) {
      return e.regularisation
        ? $localize`:Déclaration d'e-reporting:${nature}:nature: (${categorie}:categorie:), régularisation`
        : $localize`:Déclaration d'e-reporting:${nature}:nature: (${categorie}:categorie:)`;
    }
    return e.regularisation ? $localize`:Déclaration d'e-reporting:${nature}:nature:, régularisation` : nature;
  };

  constructor() {
    effect(() => {
      this.version();
      void this.charger(this.documentId());
    });
  }

  private async charger(id: number): Promise<void> {
    if (!this.pdp.disponible) return;
    try {
      this.elements.set(await this.pdp.ereportingDocument(id));
    } catch {
      this.elements.set([]);
    }
  }
}
