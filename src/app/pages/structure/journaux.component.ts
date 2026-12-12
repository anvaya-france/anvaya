import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { versErreurApp } from "../../core/commande";
import { Journal, LIBELLES_TYPES_JOURNAL, TypeJournal } from "../../core/parametres/parametres.model";
import { ParametresService } from "../../core/parametres/parametres.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ChampComponent } from "../../shared/ui/champ";
import { appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { NotificationService } from "../../shared/ui/notifications";

/** Structure › Gestion des journaux comptables. */
@Component({
  selector: "app-journaux",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, IconComponent, ListeComponent, ActionsLigneDirective, PageHeaderComponent, ChampComponent],
  template: `
    <app-page-header title="Journaux comptables" subtitle="Journaux dans lesquels les écritures sont enregistrées.">
      <button type="button" class="btn btn-primary" (click)="nouveau()">
        <app-icon name="plus" class="size-4" />
        Nouveau journal
      </button>
    </app-page-header>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate>
        <app-champ class="sm:col-span-1" libelle="Code" requis>
          <input id="journal-code" class="input font-mono uppercase" formControlName="code" maxlength="6" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Libellé" requis>
          <input id="journal-libelle" class="input" formControlName="libelle" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Type">
          <select id="journal-type" class="input" formControlName="type">
            @for (t of types; track t[0]) {
              <option [value]="t[0]">{{ t[1] }}</option>
            }
          </select>
        </app-champ>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-6">
          <input type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          Journal actif
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary">Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)">Annuler</button>
        </div>
      </form>
    }

    <app-liste cle="journaux" titreExport="Journaux" [colonnes]="colonnes" [lignes]="journaux()" [cleLigne]="cle">
      <ng-template appActionsLigne let-j>
        <button type="button" class="btn-icon" [attr.aria-label]="'Modifier ' + j.libelle" (click)="modifier(j)">
          <app-icon name="pencil" class="size-4" />
        </button>
      </ng-template>
    </app-liste>
  `,
})
export class JournauxComponent {
  private readonly service = inject(ParametresService);
  private readonly notifications = inject(NotificationService);

  protected readonly types = Object.entries(LIBELLES_TYPES_JOURNAL) as [TypeJournal, string][];
  protected readonly journaux = signal<Journal[]>([]);
  protected readonly cle = (j: Journal) => j.code;
  protected readonly colonnes: ColonneListe<Journal>[] = [
    { id: "code", libelle: "Code", valeur: (j) => j.code, masquable: false, largeur: "w-24" },
    { id: "libelle", libelle: "Libellé", valeur: (j) => j.libelle },
    { id: "type", libelle: "Type", type: "statut", valeur: (j) => j.type, texte: (j) => LIBELLES_TYPES_JOURNAL[j.type] },
    { id: "actif", libelle: "Statut", type: "statut", valeur: (j) => (j.actif ? "Actif" : "Inactif") },
  ];

  protected readonly edition = signal(false);
  protected readonly form = new FormGroup({
    code: new FormControl("", { nonNullable: true, validators: [Validators.required, Validators.pattern(/^[A-Za-z0-9]{1,6}$/)] }),
    libelle: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    type: new FormControl<TypeJournal>("od", { nonNullable: true }),
    actif: new FormControl(true, { nonNullable: true }),
  });

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    if (this.service.disponible) this.journaux.set(await this.service.listerJournaux());
  }

  protected nouveau(): void {
    this.form.reset({ code: "", libelle: "", type: "od", actif: true });
    this.form.controls.code.enable();
    this.edition.set(true);
  }

  protected modifier(j: Journal): void {
    this.form.reset(j);
    this.form.controls.code.disable();
    this.edition.set(true);
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const v = this.form.getRawValue();
    try {
      await this.service.enregistrerJournal({ ...v, code: v.code.toUpperCase() });
      this.edition.set(false);
      await this.charger();
      this.notifications.succes(`Journal ${v.code.toUpperCase()} enregistré.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }
}
