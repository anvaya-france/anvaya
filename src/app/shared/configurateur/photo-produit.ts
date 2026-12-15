import { ChangeDetectionStrategy, Component, computed, inject, input } from "@angular/core";

import { CatalogueService } from "../../core/catalogue/catalogue.service";

/** Photo d'un produit configuré (la photo principale de son article, modèle sans dessin) :
 *  une porte, un vélo photographiés par le fabricant. */
@Component({
  selector: "app-photo-produit",
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `<img [src]="url()" [alt]="texte()" class="mx-auto max-h-80 w-full rounded object-contain" data-photo-produit />`,
})
export class PhotoProduitComponent {
  private readonly catalogue = inject(CatalogueService);
  /** Le média de la photo. */
  readonly media = input.required<number>();
  /** Texte alternatif : la désignation du produit. */
  readonly texte = input("");

  protected readonly url = computed(() => this.catalogue.urlMedia(this.media()));
}
