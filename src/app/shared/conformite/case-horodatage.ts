import { ChangeDetectionStrategy, Component, input, output } from "@angular/core";

/**
 * Case « Horodater le journal chez un tiers », avec la note qui dit exactement ce qui part
 * (conformité anti-fraude, étape F7). Cochée par défaut ; dans « Nouvelle société » et dans
 * l'assistant de démarrage. Modifiable ensuite dans Aide › Conformité.
 */
@Component({
  selector: "app-case-horodatage",
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <label class="flex items-start gap-2 text-sm text-zinc-700">
      <input type="checkbox" name="horodatage" class="mt-0.5" data-societes="horodatage" [checked]="actif()" (change)="actifChange.emit($any($event.target).checked)" />
      <span>
        <span class="block font-medium text-zinc-900">
          <ng-container i18n="Case de la création d'une société, horodatage du journal chez un tiers">Horodater le journal chez un tiers</ng-container>
          <span class="font-normal text-zinc-500" i18n="Mention à côté d'une option conseillée"> (recommandé)</span>
        </span>
        <span class="block text-zinc-500" i18n="Note de la case d'horodatage du journal chez un tiers">
          Chaque mois et à chaque archive fiscale, anvaya envoie l'empreinte de son journal scellé (64 caractères, aucune donnée de vente ni de client) à deux services d'horodatage gratuits : FreeTSA et OpenTimestamps (blockchain Bitcoin). Ces services prouvent la date de vos enregistrements, même si l'ordinateur est remplacé. Sans connexion, l'horodatage se fait plus tard. Modifiable dans Aide › Conformité.
        </span>
      </span>
    </label>
  `,
})
export class CaseHorodatageComponent {
  readonly actif = input(true);
  readonly actifChange = output<boolean>();
}
