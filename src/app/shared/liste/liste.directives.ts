import { Directive, TemplateRef, inject, input } from "@angular/core";

/** Rendu personnalisé d'une colonne : `<ng-template appCellule="nom" let-ligne>…</ng-template>`. */
@Directive({ selector: "ng-template[appCellule]" })
export class CelluleDirective {
  readonly colonne = input.required<string>({ alias: "appCellule" });
  readonly template = inject(TemplateRef);
}

/** Actions en bout de ligne : `<ng-template appActionsLigne let-ligne>…</ng-template>`. */
@Directive({ selector: "ng-template[appActionsLigne]" })
export class ActionsLigneDirective {
  readonly template = inject(TemplateRef);
}

/** Affichage quand la liste est vide (avant tout filtre) : `<ng-template appListeVide>`. */
@Directive({ selector: "ng-template[appListeVide]" })
export class ListeVideDirective {
  readonly template = inject(TemplateRef);
}
