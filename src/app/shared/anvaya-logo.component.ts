import { ChangeDetectionStrategy, Component, input } from "@angular/core";

import { NOM_APPLICATION } from "../core/application";

/**
 * Logo officiel ANVAYA® (emblème bleu + mot-symbole Michroma gras majuscule),
 * harmonisé avec le site de présentation et 100 % embarqué hors ligne.
 */
@Component({
  selector: "app-anvaya-logo",
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <span class="inline-flex items-center gap-2.5 select-none" [attr.aria-label]="nomApplication + '®'">
      <img
        src="assets/logo-anvaya.png"
        alt=""
        class="h-7 w-auto shrink-0 object-contain"
        height="28"
      />
      @if (!compact()) {
        <span class="anvaya-wordmark text-[15px] text-zinc-900">
          {{ nomApplication }}<sup aria-hidden="true">®</sup>
        </span>
      }
    </span>
  `,
})
export class AnvayaLogoComponent {
  protected readonly nomApplication = NOM_APPLICATION;
  readonly compact = input(false);
}
