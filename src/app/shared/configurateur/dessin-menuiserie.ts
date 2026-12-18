import { ChangeDetectionStrategy, Component, computed, input, output } from "@angular/core";

import { Dessin } from "../../core/configurateur/configurateur.model";
import { Vue, geometrie, teinteRemplissage } from "../../core/configurateur/dessin";
import { selonNombre } from "../../core/i18n/pluriel";

/**
 * Dessin à l'échelle d'une menuiserie configurée (cadre, vantaux, imposte, ouvertures, petits
 * bois, poignée, cotes en mm). Cliquer sur un vantail le sélectionne.
 */
@Component({
  selector: "app-dessin-menuiserie",
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { class: "block" },
  template: `
    @let g = geo();
    <svg [attr.viewBox]="g.viewBox" class="h-auto w-full" role="img" [attr.aria-label]="description()" data-dessin="menuiserie" [attr.data-vue]="vue()">
      <rect [attr.x]="g.dormant.x" [attr.y]="g.dormant.y" [attr.width]="g.dormant.l" [attr.height]="g.dormant.h" [attr.fill]="g.couleur" stroke="#3f3f46" [attr.stroke-width]="g.trait" />
      <rect [attr.x]="g.jour.x" [attr.y]="g.jour.y" [attr.width]="g.jour.l" [attr.height]="g.jour.h" fill="#27272a" fill-opacity="0.12" stroke="#3f3f46" [attr.stroke-width]="g.trait * 0.6" />
      @for (t of g.traverses; track $index) {
        <rect [attr.x]="t.x" [attr.y]="t.y" [attr.width]="t.l" [attr.height]="t.h" [attr.fill]="g.couleur" stroke="#3f3f46" [attr.stroke-width]="g.trait * 0.6" />
      }
      @for (z of g.zones; track $index) {
        <g
          [attr.data-dessin-vantail]="z.rang || null"
          [attr.data-dessin-zone]="z.rang ? null : 'imposte'"
          [class.cursor-pointer]="!!z.chemin"
          (click)="z.chemin && vantailChoisi.emit(z.chemin)"
        >
          @if (z.ouvrant; as o) {
            <rect [attr.x]="o.x" [attr.y]="o.y" [attr.width]="o.l" [attr.height]="o.h" [attr.fill]="g.couleur"
              [attr.stroke]="z.chemin && z.chemin === selection() ? '#d97706' : '#3f3f46'"
              [attr.stroke-width]="z.chemin && z.chemin === selection() ? g.trait * 3 : g.trait * 0.8" />
          }
          <rect [attr.x]="z.vitrage.x" [attr.y]="z.vitrage.y" [attr.width]="z.vitrage.l" [attr.height]="z.vitrage.h"
            [attr.fill]="teinte(z.remplissage, g.couleur)" stroke="#3f3f46" [attr.stroke-width]="g.trait * 0.5" />
          @if (z.remplissage === "vitrage") {
            <line [attr.x1]="z.vitrage.x + z.vitrage.l * 0.15" [attr.y1]="z.vitrage.y + z.vitrage.h * 0.35"
              [attr.x2]="z.vitrage.x + z.vitrage.l * 0.35" [attr.y2]="z.vitrage.y + z.vitrage.h * 0.15"
              stroke="#ffffff" stroke-opacity="0.8" [attr.stroke-width]="g.trait * 2" stroke-linecap="round" />
          } @else if (z.remplissage === "panneau") {
            <rect [attr.x]="z.vitrage.x + 30" [attr.y]="z.vitrage.y + 30" [attr.width]="z.vitrage.l - 60" [attr.height]="z.vitrage.h - 60"
              fill="none" stroke="#000" stroke-opacity="0.25" [attr.stroke-width]="g.trait" />
          }
          @for (c of z.croisillons; track $index) {
            @if (z.remplissage === "panneau") {
              <line [attr.x1]="c.x1" [attr.y1]="c.y1" [attr.x2]="c.x2" [attr.y2]="c.y2" stroke="#000" stroke-opacity="0.3" [attr.stroke-width]="g.trait" />
            } @else {
              <line [attr.x1]="c.x1" [attr.y1]="c.y1" [attr.x2]="c.x2" [attr.y2]="c.y2" [attr.stroke]="g.couleur" stroke-width="26" />
            }
          }
          @for (s of z.symbole; track $index) {
            <line [attr.x1]="s.x1" [attr.y1]="s.y1" [attr.x2]="s.x2" [attr.y2]="s.y2" stroke="#3f3f46" [attr.stroke-width]="g.trait * 0.7"
              [attr.stroke-dasharray]="s.pointille ? g.trait * 6 + ' ' + g.trait * 4 : null" />
          }
          @if (z.poignee; as p) {
            <rect [attr.x]="p.horizontale ? p.x - 60 : p.x - 9" [attr.y]="p.horizontale ? p.y - 9 : p.y - 60"
              [attr.width]="p.horizontale ? 120 : 18" [attr.height]="p.horizontale ? 18 : 120" rx="6" fill="#52525b" />
            @if (p.cle) {
              <circle [attr.cx]="p.horizontale ? p.x + 80 : p.x" [attr.cy]="p.horizontale ? p.y : p.y + 85" r="11" fill="#d4a017" stroke="#52525b" stroke-width="3" />
            }
          }
        </g>
      }
      @for (c of g.cotes; track $index) {
        <g class="text-zinc-500" data-dessin-cote>
          <line [attr.x1]="c.x1" [attr.y1]="c.y1" [attr.x2]="c.x2" [attr.y2]="c.y2" stroke="currentColor" [attr.stroke-width]="g.trait * 0.6" />
          <line [attr.x1]="c.x1" [attr.y1]="c.y1 - (c.vertical ? 0 : g.police * 0.3)" [attr.x2]="c.x1 + (c.vertical ? g.police * 0.3 : 0)" [attr.y2]="c.y1 + (c.vertical ? 0 : g.police * 0.3)" stroke="currentColor" [attr.stroke-width]="g.trait * 0.6" />
          <line [attr.x1]="c.x2" [attr.y1]="c.y2 - (c.vertical ? 0 : g.police * 0.3)" [attr.x2]="c.x2 + (c.vertical ? g.police * 0.3 : 0)" [attr.y2]="c.y2 + (c.vertical ? 0 : g.police * 0.3)" stroke="currentColor" [attr.stroke-width]="g.trait * 0.6" />
          <text [attr.x]="c.tx" [attr.y]="c.ty" [attr.font-size]="g.police" text-anchor="middle" dominant-baseline="middle" fill="currentColor"
            [attr.transform]="c.vertical ? 'rotate(-90 ' + c.tx + ' ' + c.ty + ')' : null">{{ c.texte }}</text>
        </g>
      }
    </svg>
  `,
})
export class DessinMenuiserieComponent {
  readonly dessin = input.required<Dessin>();
  readonly vue = input<Vue>("interieur");
  /** Chemin du vantail sélectionné (« vantaux[2] »). */
  readonly selection = input<string | null>(null);
  readonly vantailChoisi = output<string>();

  protected readonly geo = computed(() => geometrie(this.dessin(), this.vue()));
  protected readonly teinte = teinteRemplissage;
  protected readonly description = computed(() => {
    const d = this.dessin();
    const n = d.vantaux.length;
    const largeur = Math.round(d.largeur);
    const hauteur = Math.round(d.hauteur);
    // Description accessible du dessin : une phrase par vue et par nombre de vantaux.
    if (this.vue() === "interieur") {
      return selonNombre(n, {
        one: $localize`:Description accessible du dessin d'une fenêtre:Menuiserie de ${largeur}:largeur: × ${hauteur}:hauteur: mm, ${n}:nombre: vantail, vue de l'intérieur`,
        other: $localize`:Description accessible du dessin d'une fenêtre:Menuiserie de ${largeur}:largeur: × ${hauteur}:hauteur: mm, ${n}:nombre: vantaux, vue de l'intérieur`,
      });
    }
    return selonNombre(n, {
      one: $localize`:Description accessible du dessin d'une fenêtre:Menuiserie de ${largeur}:largeur: × ${hauteur}:hauteur: mm, ${n}:nombre: vantail, vue de l'extérieur`,
      other: $localize`:Description accessible du dessin d'une fenêtre:Menuiserie de ${largeur}:largeur: × ${hauteur}:hauteur: mm, ${n}:nombre: vantaux, vue de l'extérieur`,
    });
  });
}
