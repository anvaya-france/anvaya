import { ChangeDetectionStrategy, Component, computed, inject, input } from "@angular/core";

import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { Visuel } from "../../core/configurateur/configurateur.model";
import { symboleOuverture } from "../../core/configurateur/dessin";

/** Visuel d'une vignette de réponse : image, pictogramme d'ouverture, vantaux ou couleur. */
@Component({
  selector: "app-visuel-reponse",
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { class: "flex h-16 items-center justify-center" },
  template: `
    @switch (visuel().genre) {
      @case ("image") {
        <img [src]="image()" alt="" class="h-16 w-full rounded object-cover" />
      }
      @case ("couleur") {
        <span class="size-12 rounded-full ring-1 ring-black/10 ring-inset" [style.background]="couleur()" data-visuel="couleur"></span>
      }
      @case ("ouverture") {
        <svg viewBox="0 0 60 80" class="h-16" aria-hidden="true" data-visuel="ouverture">
          <rect x="2" y="2" width="56" height="76" fill="#f4f4f5" stroke="#52525b" stroke-width="3" />
          <rect x="9" y="9" width="42" height="62" fill="#dbeafe" stroke="#52525b" stroke-width="1.5" />
          @for (t of traits(); track $index) {
            <line [attr.x1]="t.x1" [attr.y1]="t.y1" [attr.x2]="t.x2" [attr.y2]="t.y2" stroke="#3f3f46" stroke-width="2" [attr.stroke-dasharray]="t.pointille ? '4 3' : null" />
          }
        </svg>
      }
      @case ("vantaux") {
        <svg [attr.viewBox]="'0 0 ' + (nombre() * 34 + 6) + ' 80'" class="h-16" aria-hidden="true" data-visuel="vantaux">
          <rect x="1.5" y="1.5" [attr.width]="nombre() * 34 + 3" height="77" fill="#f4f4f5" stroke="#52525b" stroke-width="3" />
          @for (i of rangs(); track i) {
            <rect [attr.x]="5 + i * 34" y="5" width="30" height="70" fill="#dbeafe" stroke="#52525b" stroke-width="1.5" />
          }
        </svg>
      }
    }
  `,
})
export class VisuelReponseComponent {
  private readonly catalogue = inject(CatalogueService);
  readonly visuel = input.required<Visuel>();

  protected readonly image = computed(() => {
    const v = this.visuel();
    return v.genre === "image" ? this.catalogue.urlMedia(v.mediaId) : "";
  });
  protected readonly couleur = computed(() => {
    const v = this.visuel();
    return v.genre === "couleur" ? v.couleur : "transparent";
  });
  protected readonly traits = computed(() => {
    const v = this.visuel();
    return v.genre === "ouverture" ? symboleOuverture(v.ouverture, { x: 9, y: 9, l: 42, h: 62 }) : [];
  });
  protected readonly nombre = computed(() => {
    const v = this.visuel();
    return v.genre === "vantaux" ? v.nombre : 1;
  });
  protected readonly rangs = computed(() => Array.from({ length: this.nombre() }, (_, i) => i));
}
