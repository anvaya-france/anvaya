import { ChangeDetectionStrategy, Component, input } from "@angular/core";

import { NOM_APPLICATION } from "../core/application";

/**
 * Logo officiel ANVAYA® (emblème bleu + mot-symbole Michroma gras majuscule), à la taille du
 * site de présentation : l'emblème en grand, le nom et le slogan à sa droite. 100 % hors ligne.
 */
@Component({
  selector: "app-anvaya-logo",
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <span class="inline-flex items-center gap-2.5 select-none" [attr.aria-label]="nomApplication + '®'">
      <img src="assets/logo-anvaya.png" alt="" class="h-11 w-auto shrink-0 object-contain" width="39" height="44" />
      @if (!compact()) {
        <!-- Le nom sur l'axe de l'emblème (rangée du milieu, hauteur de l'emblème) ; le slogan
             pend en dessous sans le décentrer. -->
        <span class="grid h-11 min-w-0 grid-rows-[minmax(0,1fr)_auto_minmax(0,1fr)]">
          <span class="anvaya-wordmark row-start-2 text-[15px] text-zinc-900">
            {{ nomApplication }}<sup aria-hidden="true">®</sup>
          </span>
          @if (slogan()) {
            <span class="row-start-3 pt-1.5 text-[10.5px] leading-none font-medium tracking-tight text-zinc-400">{{ slogan() }}</span>
          }
        </span>
      }
    </span>
  `,
})
export class AnvayaLogoComponent {
  protected readonly nomApplication = NOM_APPLICATION;
  readonly compact = input(false);
  /** Sous le nom, à droite de l'emblème (menu latéral). */
  readonly slogan = input<string | null>(null);
}
