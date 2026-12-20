import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { versErreurApp } from "../../../core/commande";
import { ExerciceCompta } from "../../../core/compta/compta.model";
import { ComptaService } from "../../../core/compta/compta.service";
import { Exercice } from "../../../core/parametres/parametres.model";
import { ParametresService } from "../../../core/parametres/parametres.service";
import { IconComponent } from "../../../shared/icon.component";
import { ChampComponent } from "../../../shared/ui/champ";
import { appliquerErreurServeur, effacerErreursServeur } from "../../../shared/ui/erreurs";
import { AvecModificationsNonEnregistrees } from "../../../shared/ui/garde-modifications";
import { SectionFormulaireComponent } from "../../../shared/ui/mise-en-page";
import { NotificationService } from "../../../shared/ui/notifications";
import { DateAppPipe, formaterDate } from "../../../core/i18n/dates";

/**
 * Préférences › Exercice : dates de l'exercice en cours ; les exercices avec leurs écritures
 * (validées, dernier numéro) et « Créer l'exercice suivant » (étape 10D).
 */
@Component({
  selector: "app-param-exercice",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, ReactiveFormsModule, IconComponent, ChampComponent, SectionFormulaireComponent],
  template: `
    <div class="space-y-8">
      <app-section-formulaire
        titre="Exercice en cours"
        i18n-titre
        description="Le premier exercice peut durer jusqu'à 24 mois, les suivants 12 mois au plus. La clôture se fera depuis Comptabilité › États › Clôture."
        i18n-description
      >
        <form class="card grid gap-5 p-6 sm:grid-cols-2" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate>
          <app-champ libelle="Début" i18n-libelle="Début de l'exercice" requis>
            <input id="dateDebut" type="date" class="input" formControlName="dateDebut" />
          </app-champ>
          <app-champ libelle="Fin" i18n-libelle="Fin de l'exercice" requis>
            <input id="dateFin" type="date" class="input" formControlName="dateFin" />
          </app-champ>
          <div class="sm:col-span-2">
            <button type="submit" class="btn btn-primary" [disabled]="!courant()">
              <app-icon name="check" class="size-4" />
              <ng-container i18n>Enregistrer</ng-container>
            </button>
          </div>
        </form>
      </app-section-formulaire>

      <app-section-formulaire
        titre="Exercices"
        i18n-titre
        description="Leurs écritures et la dernière numérotée. Les écritures se valident dans Comptabilité › Contrôle › Validation."
        i18n-description
      >
        <div class="card overflow-hidden">
          <table class="data-table" data-exercices="liste">
            <thead>
              <tr>
                <th scope="col" i18n>Période</th>
                <th scope="col" i18n>Statut</th>
                <th scope="col" class="text-right" i18n="écriture comptable|Colonne">Écritures</th>
                <th scope="col" class="text-right" i18n="nombre d'écritures validées|Colonne de la liste des exercices">Validées</th>
                <th scope="col" i18n="Colonne, dernier numéro d'écriture">Dernier n°</th>
              </tr>
            </thead>
            <tbody>
              @for (e of exercices(); track e.id) {
                <tr [attr.data-exercice]="e.dateDebut">
                  <td i18n="Période de l'exercice">Du {{ e.dateDebut | dateApp: "longue" // i18n(ph="debut") }} au {{ e.dateFin | dateApp: "longue" // i18n(ph="fin") }}</td>
                  <td>
                    <span
                      class="rounded-full px-2 py-0.5 text-xs font-medium"
                      [class]="e.cloture ? 'bg-zinc-100 text-zinc-600' : 'bg-emerald-50 text-emerald-800'"
                    >
                      @if (e.cloture) {
                        <ng-container i18n="clôture de l'exercice|Statut de l'exercice">Clôturé</ng-container>
                      } @else {
                        <ng-container i18n="Statut de l'exercice">Ouvert</ng-container>
                      }
                    </span>
                  </td>
                  <td class="text-right tabular-nums">{{ compta(e.id)?.ecritures ?? "" }}</td>
                  <td class="text-right tabular-nums">{{ compta(e.id)?.validees ?? "" }}</td>
                  <td class="font-mono text-xs">{{ compta(e.id)?.dernierNumero ?? "" }}</td>
                </tr>
              }
            </tbody>
          </table>
          <div class="flex flex-wrap items-center gap-3 border-t border-zinc-200 p-4 text-sm">
            @if (verrou(); as v) {
              <span class="text-zinc-600" data-exercices="verrou" i18n>Comptabilité verrouillée jusqu'au {{ v | dateApp: "longue" // i18n(ph="date") }}.</span>
            }
            <button type="button" class="btn btn-secondary ml-auto" data-action="creer-exercice-suivant" (click)="creerSuivant()">
              <app-icon name="plus" class="size-4" />
              <ng-container i18n>Créer l'exercice suivant</ng-container>
            </button>
          </div>
        </div>
      </app-section-formulaire>
    </div>
  `,
})
export class ExerciceComponent implements AvecModificationsNonEnregistrees {
  private readonly service = inject(ParametresService);
  private readonly comptabilite = inject(ComptaService);
  private readonly notifications = inject(NotificationService);

  protected readonly exercices = signal<Exercice[]>([]);
  private readonly exercicesCompta = signal<ExerciceCompta[]>([]);
  protected readonly verrou = signal<string | null>(null);
  protected readonly compta = (id: number) => this.exercicesCompta().find((x) => x.id === id);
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
    this.exercicesCompta.set(await this.comptabilite.exercices());
    this.verrou.set((await this.comptabilite.lireParametres()).dateVerrouillage);
    const c = this.courant();
    if (c) this.form.reset({ dateDebut: c.dateDebut, dateFin: c.dateFin });
  }

  /** L'exercice qui suit le dernier (douze mois). */
  protected async creerSuivant(): Promise<void> {
    try {
      const avant = this.exercices().length;
      await this.comptabilite.creerExerciceSuivant();
      await this.charger();
      const dernier = this.exercices().at(-1);
      if (this.exercices().length > avant && dernier) {
        this.notifications.succes($localize`Exercice créé du ${formaterDate(dernier.dateDebut)}:debut: au ${formaterDate(dernier.dateFin)}:fin:.`);
      }
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async enregistrer(): Promise<void> {
    const c = this.courant();
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (!c || this.form.invalid) return;
    const v = this.form.getRawValue();
    try {
      await this.service.modifierExercice(c.id, v.dateDebut, v.dateFin);
      this.notifications.succes($localize`Dates de l'exercice enregistrées.`);
      await this.charger();
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }
}
