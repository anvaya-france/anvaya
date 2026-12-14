import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { versErreurApp } from "../../core/commande";
import { Banque, Journal } from "../../core/parametres/parametres.model";
import { ParametresService } from "../../core/parametres/parametres.service";
import { bicValidator, ibanValidator } from "../../core/validation/identifiants";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective, CelluleDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ChampComponent } from "../../shared/ui/champ";
import { ChoixCompteComponent } from "../../shared/ui/choix-compte";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { NotificationService } from "../../shared/ui/notifications";

/** Format lisible d'un IBAN : groupes de 4 caractères. */
export const ibanLisible = (iban: string | null) => (iban ?? "").replace(/(.{4})/g, "$1 ").trim();

/** Trésorerie › Banques. La banque par défaut fournit le RIB des documents. */
@Component({
  selector: "app-banques",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    ReactiveFormsModule,
    CdkMenu,
    CdkMenuItem,
    CdkMenuTrigger,
    IconComponent,
    ListeComponent,
    CelluleDirective,
    ActionsLigneDirective,
    PageHeaderComponent,
    ChampComponent,
    ChoixCompteComponent,
  ],
  template: `
    <app-page-header title="Banques" subtitle="Comptes bancaires de l'entreprise. La banque par défaut figure sur vos factures.">
      <button type="button" class="btn btn-primary" data-banque="nouvelle" (click)="nouvelle()">
        <app-icon name="plus" class="size-4" />
        Nouvelle banque
      </button>
    </app-page-header>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-banque="formulaire">
        <app-champ class="sm:col-span-3" libelle="Nom" requis>
          <input id="banque-nom" class="input" formControlName="nom" placeholder="Ex. Crédit Agricole" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Domiciliation (agence)">
          <input id="banque-domiciliation" class="input" formControlName="domiciliation" />
        </app-champ>
        <app-champ class="sm:col-span-4" libelle="IBAN">
          <input id="iban" class="input font-mono uppercase" formControlName="iban" autocomplete="off" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="BIC">
          <input id="bic" class="input font-mono uppercase" formControlName="bic" autocomplete="off" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Format des virements SEPA" aide="pain.001.001.09 ; .03 si la banque refuse le fichier.">
          <select id="banque-format-sepa" class="input" formControlName="formatSepa">
            <option value="pain.001.001.09">pain.001.001.09 (2019, conseillé)</option>
            <option value="pain.001.001.03">pain.001.001.03 (ancien)</option>
          </select>
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Compte comptable" [aide]="form.controls.compte.value ? null : 'Laissez vide pour créer un sous-compte 5121x.'">
          <app-choix-compte formControlName="compte" cle="banque-compte" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Journal">
          <select id="banque-journal" class="input" formControlName="journal">
            @for (j of journauxBanque(); track j.code) {
              <option [value]="j.code">{{ j.code }} - {{ j.libelle }}</option>
            }
          </select>
        </app-champ>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-3">
          <input type="checkbox" class="size-4 accent-brand-600" formControlName="parDefaut" />
          Banque par défaut (RIB imprimé sur les documents)
        </label>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-3">
          <input type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          Banque active
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary">Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)">Annuler</button>
        </div>
      </form>
    }

    <app-liste cle="banques" titreExport="Banques" [colonnes]="colonnes" [lignes]="banques()" [cleLigne]="cle">
      <ng-template appCellule="nom" let-b>
        <span class="font-medium text-zinc-900">{{ b.nom }}</span>
        @if (b.parDefaut) {
          <span class="ml-2 rounded-full bg-brand-100 px-2 py-0.5 text-xs font-medium text-brand-800">Par défaut</span>
        }
      </ng-template>
      <ng-template appActionsLigne let-b>
        <button type="button" class="btn-icon" [attr.aria-label]="'Actions pour ' + b.nom" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: b }">
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>
    </app-liste>

    <ng-template #menu let-b>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(b)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> Modifier
        </button>
        @if (!b.parDefaut) {
          <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(b)">
            <app-icon name="trash" class="size-4 text-zinc-400" /> Supprimer
          </button>
        }
      </div>
    </ng-template>
  `,
})
export class BanquesComponent {
  private readonly service = inject(ParametresService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly banques = signal<Banque[]>([]);
  private readonly journaux = signal<Journal[]>([]);
  protected readonly journauxBanque = computed(() => this.journaux().filter((j) => j.type === "banque" && j.actif));
  protected readonly cle = (b: Banque) => b.id ?? 0;
  protected readonly colonnes: ColonneListe<Banque>[] = [
    { id: "nom", libelle: "Banque", valeur: (b) => b.nom, masquable: false },
    { id: "iban", libelle: "IBAN", valeur: (b) => ibanLisible(b.iban) },
    { id: "compte", libelle: "Compte", valeur: (b) => b.compte },
    { id: "journal", libelle: "Journal", valeur: (b) => b.journal },
    { id: "actif", libelle: "Statut", type: "statut", valeur: (b) => (b.actif ? "Active" : "Inactive") },
  ];

  protected readonly edition = signal(false);
  private enCours: number | null = null;
  protected readonly form = new FormGroup({
    nom: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    domiciliation: new FormControl("", { nonNullable: true }),
    iban: new FormControl("", { nonNullable: true, validators: [ibanValidator] }),
    bic: new FormControl("", { nonNullable: true, validators: [bicValidator] }),
    compte: new FormControl<string | null>(null),
    journal: new FormControl("BQ", { nonNullable: true }),
    parDefaut: new FormControl(false, { nonNullable: true }),
    actif: new FormControl(true, { nonNullable: true }),
    formatSepa: new FormControl<"pain.001.001.09" | "pain.001.001.03">("pain.001.001.09", { nonNullable: true }),
  });

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) return;
    const [banques, journaux] = await Promise.all([this.service.listerBanques(), this.service.listerJournaux()]);
    this.banques.set(banques);
    this.journaux.set(journaux);
  }

  protected nouvelle(): void {
    this.enCours = null;
    this.form.reset({ nom: "", domiciliation: "", iban: "", bic: "", compte: null, journal: "BQ", parDefaut: false, actif: true, formatSepa: "pain.001.001.09" });
    this.edition.set(true);
  }

  protected modifier(b: Banque): void {
    this.enCours = b.id;
    this.form.reset({
      nom: b.nom,
      domiciliation: b.domiciliation ?? "",
      iban: ibanLisible(b.iban),
      bic: b.bic ?? "",
      compte: b.compte,
      journal: b.journal ?? "BQ",
      parDefaut: b.parDefaut,
      actif: b.actif,
      formatSepa: b.formatSepa ?? "pain.001.001.09",
    });
    this.edition.set(true);
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const v = this.form.getRawValue();
    try {
      await this.service.enregistrerBanque(
        {
          id: this.enCours,
          nom: v.nom,
          domiciliation: v.domiciliation || null,
          iban: v.iban || null,
          bic: v.bic || null,
          compte: v.compte || null,
          journal: v.journal || null,
          parDefaut: v.parDefaut,
          actif: v.actif,
          formatSepa: v.formatSepa,
        },
        !v.compte,
      );
      this.edition.set(false);
      await Promise.all([this.charger(), this.service.chargerComptes()]);
      this.notifications.succes(`Banque « ${v.nom} » enregistrée.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async supprimer(b: Banque): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: "Supprimer cette banque ?",
      message: `La banque « ${b.nom} » sera supprimée. Son compte comptable est conservé.`,
      libelleConfirmer: "Supprimer",
      danger: true,
    });
    if (!ok || b.id === null) return;
    try {
      await this.service.supprimerBanque(b.id);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
