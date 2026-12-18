import { ChangeDetectionStrategy, Component, computed, inject, input } from "@angular/core";

import { ouvrirLien } from "../../core/externe";
import { ParametresService } from "../../core/parametres/parametres.service";
import { Adresse, Contact, libelleCivilite, libelleTypeAdresse, lignesAdresse } from "../../core/tiers/tiers.model";
import { IconComponent } from "../icon.component";

/** Lien email / téléphone ouvert par le système (le navigateur intégré ne doit pas quitter l'application). */
@Component({
  selector: "app-lien-contact",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [IconComponent],
  template: `
    <button
      type="button"
      class="inline-flex max-w-full items-center gap-1.5 truncate text-sm text-zinc-700 hover:text-brand-700 hover:underline"
      [attr.data-lien]="type()"
      (click)="ouvrir()"
    >
      <app-icon [name]="type() === 'email' ? 'mail' : 'phone'" class="size-3.5 text-zinc-400" />
      {{ valeur() }}
    </button>
  `,
})
export class LienContactComponent {
  readonly type = input.required<"email" | "tel">();
  readonly valeur = input.required<string>();

  protected ouvrir(): void {
    const v = this.valeur();
    void ouvrirLien(this.type() === "email" ? `mailto:${v}` : `tel:${v.replace(/\s+/g, "")}`);
  }
}

/** Carte d'une adresse, avec son type et ses indications « par défaut ». */
@Component({
  selector: "app-carte-adresse",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [IconComponent],
  template: `
    <div class="card h-full p-5" [attr.data-carte-adresse]="adresse().type">
      <div class="mb-2 flex items-center gap-2">
        <app-icon name="map-pin" class="size-4 text-zinc-400" />
        <p class="text-sm font-semibold text-zinc-900">{{ titre() }}</p>
        @if (adresse().parDefaut) {
          <span class="rounded-full bg-brand-100 px-2 py-0.5 text-xs font-medium text-brand-800" i18n="accord avec « adresse »|">Par défaut</span>
        }
      </div>
      @if (adresse().libelle && adresse().type !== "principale") {
        <p class="text-sm font-medium text-zinc-700">{{ adresse().libelle }}</p>
      }
      @for (l of lignes(); track $index) {
        <p class="text-sm text-zinc-600">{{ l }}</p>
      }
    </div>
  `,
})
export class CarteAdresseComponent {
  readonly adresse = input.required<Adresse>();
  protected readonly lignes = computed(() => lignesAdresse(this.adresse()));
  private readonly vocabulaire = inject(ParametresService).vocabulaire;
  protected readonly titre = computed(() => libelleTypeAdresse(this.adresse().type, this.vocabulaire().typeAdresseLivraison));
}

/** Cartes des contacts d'une fiche. */
@Component({
  selector: "app-cartes-contacts",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [IconComponent, LienContactComponent],
  template: `
    @if (contacts().length) {
      <div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
        @for (c of contacts(); track c.id) {
          <div class="card p-5" data-carte-contact>
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0">
                <p class="truncate font-medium text-zinc-900">{{ nom(c) }}</p>
                @if (c.fonction || c.service) {
                  <p class="truncate text-sm text-zinc-500">{{ poste(c) }}</p>
                }
              </div>
              @if (c.principal) {
                <span class="shrink-0 rounded-full bg-brand-100 px-2 py-0.5 text-xs font-medium text-brand-800" i18n="Badge du contact principal">Principal</span>
              }
            </div>
            <div class="mt-3 flex flex-col items-start gap-1">
              @if (c.email) {
                <app-lien-contact type="email" [valeur]="c.email" />
              }
              @if (c.telephone) {
                <app-lien-contact type="tel" [valeur]="c.telephone" />
              }
              @if (c.mobile) {
                <app-lien-contact type="tel" [valeur]="c.mobile" />
              }
            </div>
          </div>
        }
      </div>
    } @else {
      <div class="card flex flex-col items-center px-6 py-10 text-center">
        <app-icon name="users" class="size-6 text-zinc-400" />
        <p class="mt-2 text-sm text-zinc-500" i18n>Aucun contact. Ajoutez-en depuis « Modifier ».</p>
      </div>
    }
  `,
})
export class CartesContactsComponent {
  readonly contacts = input.required<readonly Contact[]>();
  protected readonly nom = (c: Contact) => [libelleCivilite(c.civilite), c.prenom, c.nom].filter(Boolean).join(" ");
  protected readonly poste = (c: Contact) => [c.fonction, c.service].filter(Boolean).join(" · ");
}
