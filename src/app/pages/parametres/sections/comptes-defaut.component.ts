import { ChangeDetectionStrategy, Component, inject } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { versErreurApp } from "../../../core/commande";
import { GROUPES_COMPTES_DEFAUT } from "../../../core/parametres/parametres.model";
import { ParametresService } from "../../../core/parametres/parametres.service";
import { IconComponent } from "../../../shared/icon.component";
import { ChampComponent } from "../../../shared/ui/champ";
import { ChoixCompteComponent } from "../../../shared/ui/choix-compte";
import { appliquerErreurServeur, effacerErreursServeur } from "../../../shared/ui/erreurs";
import { AvecModificationsNonEnregistrees } from "../../../shared/ui/garde-modifications";
import { BarreActionsComponent, SectionFormulaireComponent } from "../../../shared/ui/mise-en-page";
import { NotificationService } from "../../../shared/ui/notifications";

/** Préférences › Comptes par défaut (équivalent de PREFS_COMPTE d'OpenConcerto). */
@Component({
  selector: "app-param-comptes-defaut",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, IconComponent, ChampComponent, ChoixCompteComponent, SectionFormulaireComponent, BarreActionsComponent],
  template: `
    <form [formGroup]="form" (ngSubmit)="enregistrer()" novalidate class="space-y-8">
      @for (g of groupes; track g.titre) {
        <app-section-formulaire [titre]="g.titre" description="Comptes utilisés par les écritures automatiques." i18n-description>
          <div class="card grid gap-5 p-6">
            @for (c of g.comptes; track c.cle) {
              <app-champ [libelle]="c.libelle">
                <app-choix-compte [formControlName]="c.cle" [cle]="c.cle" [libelleAccessible]="c.libelle" />
              </app-champ>
            }
          </div>
        </app-section-formulaire>
      }
      <app-barre-actions>
        <button type="submit" class="btn btn-primary">
          <app-icon name="check" class="size-4" />
          <ng-container i18n>Enregistrer</ng-container>
        </button>
      </app-barre-actions>
    </form>
  `,
})
export class ComptesDefautComponent implements AvecModificationsNonEnregistrees {
  private readonly service = inject(ParametresService);
  private readonly notifications = inject(NotificationService);

  protected readonly groupes = GROUPES_COMPTES_DEFAUT;
  protected readonly form = new FormGroup(
    Object.fromEntries(
      GROUPES_COMPTES_DEFAUT.flatMap((g) => g.comptes).map((c) => [c.cle, new FormControl<string | null>(null, [Validators.required])]),
    ),
  );

  constructor() {
    void this.charger();
  }

  modificationsNonEnregistrees(): boolean {
    return this.form.dirty;
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) return;
    const defauts = await this.service.listerComptesDefaut();
    this.form.reset(Object.fromEntries(defauts.map((d) => [d.cle, d.compte])));
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const defauts = Object.entries(this.form.getRawValue()).map(([cle, compte]) => ({ cle, compte: compte ?? "" }));
    try {
      await this.service.enregistrerComptesDefaut(defauts);
      this.form.markAsPristine();
      this.notifications.succes($localize`Comptes par défaut enregistrés.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }
}
