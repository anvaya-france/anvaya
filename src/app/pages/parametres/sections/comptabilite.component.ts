import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";
import { RouterLink } from "@angular/router";

import { versErreurApp } from "../../../core/commande";
import { ParametresCompta } from "../../../core/compta/compta.model";
import { ComptaService } from "../../../core/compta/compta.service";
import { Journal } from "../../../core/parametres/parametres.model";
import { ParametresService } from "../../../core/parametres/parametres.service";
import { IconComponent } from "../../../shared/icon.component";
import { ChampComponent } from "../../../shared/ui/champ";
import { appliquerErreurServeur, effacerErreursServeur } from "../../../shared/ui/erreurs";
import { AvecModificationsNonEnregistrees } from "../../../shared/ui/garde-modifications";
import { BarreActionsComponent, SectionFormulaireComponent } from "../../../shared/ui/mise-en-page";
import { NotificationService } from "../../../shared/ui/notifications";
import { DateAppPipe } from "../../../core/i18n/dates";

/** Journaux des écritures automatiques : champ du formulaire, libellé, type de journal attendu. */
const JOURNAUX = [
  { cle: "journalVentes", libelle: $localize`:journal comptable|Journal des écritures automatiques:Ventes (factures, avoirs)`, type: "ventes" },
  { cle: "journalAchats", libelle: $localize`:journal comptable|Journal des écritures automatiques:Achats (factures fournisseurs)`, type: "achats" },
  { cle: "journalBanque", libelle: $localize`:journal comptable|Journal des écritures automatiques:Banque (si la banque n'a pas son journal)`, type: "banque" },
  { cle: "journalCaisse", libelle: $localize`:journal comptable|Journal des écritures automatiques:Caisse (espèces)`, type: "caisse" },
  { cle: "journalOd", libelle: $localize`:journal comptable|Journal des écritures automatiques:Opérations diverses (écarts, TVA sur encaissements)`, type: "od" },
  { cle: "journalOuverture", libelle: $localize`:journal comptable|Journal des écritures automatiques:À-nouveaux et ouverture`, type: "an" },
] as const;

type CleJournal = (typeof JOURNAUX)[number]["cle"];

/** Préférences › Comptabilité (étape 10A) : début de la comptabilité dans anvaya, journaux. */
@Component({
  selector: "app-param-comptabilite",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, ReactiveFormsModule, RouterLink, IconComponent, ChampComponent, SectionFormulaireComponent, BarreActionsComponent],
  template: `
    <form [formGroup]="form" (ngSubmit)="enregistrer()" novalidate class="space-y-8">
      <app-section-formulaire
        titre="Début de la comptabilité dans anvaya"
        i18n-titre
        description="Les pièces datées d'avant (factures, règlements…) restent dans votre ancien logiciel : anvaya ne les comptabilise pas."
        i18n-description
      >
        <div class="card grid gap-5 p-6">
          <app-champ libelle="Comptabilité tenue dans anvaya à partir du" i18n-libelle requis>
            <input id="debut" type="date" class="input" formControlName="debut" />
          </app-champ>
          @if (parametres()?.debutFige) {
            <p class="text-sm text-zinc-500" i18n>Des écritures sont validées : ce début ne change plus.</p>
          }
          @if (parametres()?.dateVerrouillage; as v) {
            <p class="text-sm text-zinc-600" data-compta="verrou" i18n>Comptabilité validée jusqu'au {{ v | dateApp: "longue" // i18n(ph="date") }} : rien ne peut plus être daté de ce jour ou avant.</p>
          }
          <p class="text-sm text-zinc-500" i18n="Le lien reprend le chemin du menu">
            La date de verrouillage avance en validant les écritures :
            <a routerLink="/validation-ecritures" class="text-brand-700 hover:underline">Comptabilité › Contrôle › Validation</a>.
          </p>
          <p class="text-sm text-zinc-500" i18n="Le lien reprend le nom de la section des préférences">
            La TVA des services attend l'encaissement en 44574 (et 44564 pour les achats) : comptes dans
            <a routerLink="/parametres/comptes" class="text-brand-700 hover:underline">Comptes par défaut</a>.
          </p>
        </div>
      </app-section-formulaire>

      <app-section-formulaire
        titre="Journaux des écritures automatiques"
        i18n-titre="journal comptable|"
        description="Une banque peut avoir son propre journal (Trésorerie › Banque › Banques)."
        i18n-description="journal comptable|"
      >
        <div class="card grid gap-5 p-6 sm:grid-cols-2">
          @for (j of journaux; track j.cle) {
            <app-champ [libelle]="j.libelle" requis>
              <select class="input" [id]="j.cle" [formControlName]="j.cle">
                @for (o of choix(j.type); track o.code) {
                  <option [value]="o.code">{{ o.code }} - {{ o.libelle }}</option>
                }
              </select>
            </app-champ>
          }
        </div>
      </app-section-formulaire>

      <app-barre-actions>
        <button type="submit" class="btn btn-primary" data-action="enregistrer">
          <app-icon name="check" class="size-4" />
          <ng-container i18n>Enregistrer</ng-container>
        </button>
      </app-barre-actions>
    </form>
  `,
})
export class ComptabiliteParamComponent implements AvecModificationsNonEnregistrees {
  private readonly service = inject(ComptaService);
  private readonly parametresService = inject(ParametresService);
  private readonly notifications = inject(NotificationService);

  protected readonly journaux = JOURNAUX;
  protected readonly parametres = signal<ParametresCompta | null>(null);
  private readonly listeJournaux = signal<Journal[]>([]);
  protected readonly form = new FormGroup({
    debut: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    journalVentes: new FormControl("", { nonNullable: true }),
    journalAchats: new FormControl("", { nonNullable: true }),
    journalBanque: new FormControl("", { nonNullable: true }),
    journalCaisse: new FormControl("", { nonNullable: true }),
    journalOd: new FormControl("", { nonNullable: true }),
    journalOuverture: new FormControl("", { nonNullable: true }),
  });

  protected readonly choix = (type: string) => this.listeJournaux().filter((j) => j.type === type && j.actif);

  constructor() {
    void this.charger();
  }

  modificationsNonEnregistrees(): boolean {
    return this.form.dirty;
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) return;
    try {
      const [p, journaux] = await Promise.all([this.service.lireParametres(), this.parametresService.listerJournaux()]);
      this.listeJournaux.set(journaux);
      this.remplir(p);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  private remplir(p: ParametresCompta): void {
    this.parametres.set(p);
    this.form.reset({
      debut: p.debut,
      journalVentes: p.journalVentes,
      journalAchats: p.journalAchats,
      journalBanque: p.journalBanque,
      journalCaisse: p.journalCaisse,
      journalOd: p.journalOd,
      journalOuverture: p.journalOuverture,
    });
    if (p.debutFige) this.form.controls.debut.disable();
    else this.form.controls.debut.enable();
  }

  protected async enregistrer(): Promise<void> {
    const p = this.parametres();
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (!p || this.form.invalid) return;
    const v = this.form.getRawValue();
    const journaux = Object.fromEntries(JOURNAUX.map((j) => [j.cle, v[j.cle as CleJournal]])) as Pick<ParametresCompta, CleJournal>;
    try {
      this.remplir(await this.service.enregistrerParametres({ ...p, debut: v.debut, ...journaux }));
      this.notifications.succes($localize`Préférences de la comptabilité enregistrées.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }
}
