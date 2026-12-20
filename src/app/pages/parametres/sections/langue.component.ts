import { ChangeDetectionStrategy, Component, inject, isDevMode, signal } from "@angular/core";

import { versErreurApp } from "../../../core/commande";
import { changerLangue } from "../../../core/i18n/chargement";
import { InfoLangue, LANGUES, Langue, PSEUDO_LANGUE, langueCourante } from "../../../core/i18n/langue";
import { SectionFormulaireComponent } from "../../../shared/ui/mise-en-page";
import { NotificationService } from "../../../shared/ui/notifications";

/**
 * Préférences › Langue : la langue de l'interface, commune à toutes les sociétés (docs/i18n.md).
 * La fenêtre se recharge dans la langue choisie. Chaque langue est écrite dans sa propre langue ;
 * la pseudo-langue n'existe qu'en développement.
 */
@Component({
  selector: "app-param-langue",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [SectionFormulaireComponent],
  template: `
    <app-section-formulaire
      titre="Langue de l'interface"
      i18n-titre
      description="Les écrans, les messages et l'assistant Clippy. La fenêtre se recharge dans la langue choisie."
      i18n-description
    >
      <div class="card divide-y divide-zinc-100" role="radiogroup" aria-label="Langue de l'interface" i18n-aria-label>
        @for (l of langues; track l.code) {
          <label class="flex cursor-pointer items-center gap-3 px-5 py-3.5 hover:bg-zinc-50" [attr.data-langue]="l.code">
            <input
              type="radio"
              name="langue"
              class="size-4 accent-brand-600"
              [value]="l.code"
              [checked]="l.code === courante"
              [disabled]="occupe()"
              (change)="choisir(l.code)"
            />
            <span class="text-sm font-medium text-zinc-900" [attr.lang]="l.code === 'qps' ? null : l.code">{{ l.nom }}</span>
          </label>
        }
      </div>
      <p class="mt-3 text-sm text-zinc-500" data-param-langue="aide-documents" i18n>
        La langue de l'interface ne change pas celle des documents envoyés à vos clients et fournisseurs : elle se règle sur
        chaque fiche client ou fournisseur.
      </p>
    </app-section-formulaire>
  `,
})
export class LangueParamComponent {
  private readonly notifications = inject(NotificationService);
  protected readonly courante = langueCourante();
  protected readonly langues: readonly InfoLangue[] = isDevMode() ? [...LANGUES, PSEUDO_LANGUE] : LANGUES;
  protected readonly occupe = signal(false);
  /** Enregistre la langue et recharge la fenêtre (remplacé dans les tests). */
  protected changer: (langue: Langue) => Promise<void> = changerLangue;

  protected async choisir(langue: Langue): Promise<void> {
    if (langue === this.courante) return;
    this.occupe.set(true);
    try {
      await this.changer(langue);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
      this.occupe.set(false);
    }
  }
}
