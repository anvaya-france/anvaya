import { ChangeDetectionStrategy, Component, inject, isDevMode } from "@angular/core";
import { RouterLink, RouterLinkActive, RouterOutlet } from "@angular/router";

import { PageHeaderComponent } from "../../shared/page-header.component";
import { PagesAffichees } from "../../shared/ui/garde-modifications";

/** Paramètres › Préférences : sous-menu à gauche (comme l'arbre des préférences d'OpenConcerto). */
@Component({
  selector: "app-parametres",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, RouterLinkActive, RouterOutlet, PageHeaderComponent],
  template: `
    <app-page-header
      title="Préférences"
      i18n-title="Titre de la page"
      subtitle="Votre entreprise et les réglages de vos documents."
      i18n-subtitle
    />
    <div class="grid gap-8 lg:grid-cols-[13rem_1fr]">
      <nav class="lg:sticky lg:top-0 lg:self-start" aria-label="Sections des préférences" i18n-aria-label>
        <ul class="flex gap-1 overflow-x-auto lg:flex-col">
          @for (s of sections; track s.route) {
            <li>
              <a
                [routerLink]="s.route"
                routerLinkActive="bg-white text-zinc-900 shadow-xs ring-1 ring-zinc-200"
                ariaCurrentWhenActive="page"
                [attr.data-section]="s.route"
                class="block rounded-lg px-3 py-2 text-sm font-medium whitespace-nowrap text-zinc-600 hover:bg-white hover:text-zinc-900"
              >
                {{ s.libelle }}
              </a>
            </li>
          }
        </ul>
      </nav>
      <div class="min-w-0">
        <router-outlet (activate)="pages.ajouter($event)" (deactivate)="pages.retirer($event)" />
      </div>
    </div>
  `,
})
export class ParametresComponent {
  protected readonly pages = inject(PagesAffichees);
  protected readonly sections = [
    { route: "societe", libelle: $localize`:société de l'utilisateur|Section des préférences:Société` },
    { route: "exercice", libelle: $localize`:Section des préférences, exercice comptable:Exercice` },
    { route: "numerotation", libelle: $localize`:Section des préférences:Numérotation` },
    { route: "tva", libelle: $localize`:Section des préférences:TVA` },
    { route: "reglements", libelle: $localize`:Section des préférences (conditions et moyens de paiement, banques):Règlements` },
    { route: "relances", libelle: $localize`:Section des préférences:Relances` },
    { route: "comptes", libelle: $localize`:Section des préférences:Comptes par défaut` },
    { route: "comptabilite", libelle: $localize`:Section des préférences:Comptabilité` },
    { route: "documents", libelle: $localize`:Section des préférences:Documents commerciaux` },
    { route: "email", libelle: $localize`:Section des préférences:Email` },
    { route: "pdp", libelle: $localize`:Section des préférences:Facture électronique` },
    { route: "assistant", libelle: $localize`:Section des préférences:Assistant (Clippy)` },
    // Langue de l'interface : visible en développement jusqu'à la fin de la traduction (docs/i18n.md).
    ...(isDevMode() ? [{ route: "langue", libelle: $localize`:Section des préférences:Langue` }] : []),
  ];
}
