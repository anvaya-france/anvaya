import { ChangeDetectionStrategy, Component, computed, signal } from "@angular/core";
import { FormArray } from "@angular/forms";

import { RemiseGlobale } from "../../core/calcul/calcul";
import { GrilleLignesComponent } from "../../shared/grille-lignes/grille-lignes.component";
import { GroupeLigne, TvaLigne, creerLigne } from "../../shared/grille-lignes/lignes";
import { PageHeaderComponent } from "../../shared/page-header.component";

/**
 * En test › Grille de lignes : démonstration de la grille de saisie,
 * en attendant le formulaire de devis (phase 4). Disponible en développement seulement.
 */
/** Taux de démonstration, sans identifiant (pourcentage seul). */
const tva = (taux: number): TvaLigne => ({ id: null, taux });

@Component({
  selector: "app-grille-demo",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [GrilleLignesComponent, PageHeaderComponent],
  template: `
    <app-page-header
      title="Grille de lignes"
      i18n-title
      subtitle="Démonstration de la saisie des lignes de document (devis, factures…)."
      i18n-subtitle
    >
      <label class="flex items-center gap-2 text-sm text-zinc-600">
        <ng-container i18n="remise de prix|">Remise globale</ng-container>
        <select class="input w-auto" data-demo="remise" (change)="choisirRemise($any($event.target).value)">
          <option value="aucune" i18n="accord avec « remise »|Aucune remise globale">Aucune</option>
          <option value="5pc">5 %</option>
          <option value="100e">100 €</option>
        </select>
      </label>
    </app-page-header>
    <app-grille-lignes [lignes]="lignes" [remiseGlobale]="remise()" />
    <p class="mt-4 text-xs text-zinc-500" i18n>
      Clavier : Entrée = ligne suivante · Maj+Entrée = retour à la ligne · Alt+↑/↓ = déplacer · Ctrl+Suppr = supprimer.
    </p>
  `,
})
export class GrilleDemoComponent {
  protected readonly lignes = new FormArray<GroupeLigne>([
    creerLigne("titre", tva(2000), { designation: $localize`:Donnée de démonstration:Menuiseries extérieures` }),
    creerLigne("libre", tva(1000), {
      code: "MO-POSE",
      designation: $localize`:Donnée de démonstration:Pose de fenêtre en chêne`,
      quantite: "3",
      unite: "u",
      prixUnitaire: "45,50",
    }),
    creerLigne("libre", tva(2000), { code: "BOI-CHE-27", designation: $localize`:Donnée de démonstration:Chêne massif 27 mm`, quantite: "1", unite: "m²", prixUnitaire: "80" }),
    creerLigne("sous_total"),
    creerLigne("texte", tva(2000), { designation: $localize`:Donnée de démonstration:Fournitures livrées sur chantier.` }),
    creerLigne("libre", tva(550), { designation: $localize`:Donnée de démonstration:Isolation`, quantite: "10", unite: "m²", prixUnitaire: "2,35" }),
  ]);

  private readonly codeRemise = signal("aucune");
  protected readonly remise = computed<RemiseGlobale>(() => {
    switch (this.codeRemise()) {
      case "5pc":
        return { type: "pourcentage", valeur: 500 };
      case "100e":
        return { type: "montant", valeur: 10_000 };
      default:
        return { type: "aucune" };
    }
  });

  protected choisirRemise(code: string): void {
    this.codeRemise.set(code);
  }
}
