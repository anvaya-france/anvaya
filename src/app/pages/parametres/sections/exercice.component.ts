import { DatePipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { versErreurApp } from "../../../core/commande";
import { Exercice } from "../../../core/parametres/parametres.model";
import { ParametresService } from "../../../core/parametres/parametres.service";
import { IconComponent } from "../../../shared/icon.component";
import { ChampComponent } from "../../../shared/ui/champ";
import { appliquerErreurServeur, effacerErreursServeur } from "../../../shared/ui/erreurs";
import { AvecModificationsNonEnregistrees } from "../../../shared/ui/garde-modifications";
import { SectionFormulaireComponent } from "../../../shared/ui/mise-en-page";
import { NotificationService } from "../../../shared/ui/notifications";

/** Préférences › Exercice : dates de l'exercice comptable en cours. */
@Component({
  selector: "app-param-exercice",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, DatePipe, IconComponent, ChampComponent, SectionFormulaireComponent],
  template: `
    <div class="space-y-8">
      <app-section-formulaire
        titre="Exercice en cours"
        description="Le premier exercice peut durer jusqu'à 24 mois, les suivants 12 mois au plus. La clôture se fera depuis Comptabilité › Clôture."
      >
        <form class="card grid gap-5 p-6 sm:grid-cols-2" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate>
          <app-champ libelle="Début" requis>
            <input id="dateDebut" type="date" class="input" formControlName="dateDebut" />
          </app-champ>
          <app-champ libelle="Fin" requis>
            <input id="dateFin" type="date" class="input" formControlName="dateFin" />
          </app-champ>
          <div class="sm:col-span-2">
            <button type="submit" class="btn btn-primary" [disabled]="!courant()">
              <app-icon name="check" class="size-4" />
              Enregistrer
            </button>
          </div>
        </form>
      </app-section-formulaire>

      <app-section-formulaire titre="Historique" description="Exercices de l'entreprise.">
        <div class="card overflow-hidden">
          <table class="data-table">
            <thead>
              <tr>
                <th scope="col">Période</th>
                <th scope="col">Statut</th>
              </tr>
            </thead>
            <tbody>
              @for (e of exercices(); track e.id) {
                <tr>
                  <td>Du {{ e.dateDebut | date: "d MMMM y" }} au {{ e.dateFin | date: "d MMMM y" }}</td>
                  <td>
                    <span
                      class="rounded-full px-2 py-0.5 text-xs font-medium"
                      [class]="e.cloture ? 'bg-zinc-100 text-zinc-600' : 'bg-emerald-50 text-emerald-800'"
                    >
                      {{ e.cloture ? "Clôturé" : "Ouvert" }}
                    </span>
                  </td>
                </tr>
              }
            </tbody>
          </table>
        </div>
      </app-section-formulaire>
    </div>
  `,
})
export class ExerciceComponent implements AvecModificationsNonEnregistrees {
  private readonly service = inject(ParametresService);
  private readonly notifications = inject(NotificationService);

  protected readonly exercices = signal<Exercice[]>([]);
  protected readonly courant = computed(() => this.exercices().find((e) => !e.cloture) ?? null);
  protected readonly form = new FormGroup({
    dateDebut: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    dateFin: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
  });

  constructor() {
    void this.charger();
  }

  modificationsNonEnregistrees(): boolean {
    return this.form.dirty;
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) return;
    this.exercices.set(await this.service.listerExercices());
    const c = this.courant();
    if (c) this.form.reset({ dateDebut: c.dateDebut, dateFin: c.dateFin });
  }

  protected async enregistrer(): Promise<void> {
    const c = this.courant();
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (!c || this.form.invalid) return;
    const v = this.form.getRawValue();
    try {
      await this.service.modifierExercice(c.id, v.dateDebut, v.dateFin);
      this.notifications.succes("Dates de l'exercice enregistrées.");
      await this.charger();
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }
}
