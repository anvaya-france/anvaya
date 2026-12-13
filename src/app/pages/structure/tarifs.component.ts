import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { versErreurApp } from "../../core/commande";
import { ReferentielsService } from "../../core/tiers/referentiels.service";
import { Tarif } from "../../core/tiers/tiers.model";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective, CelluleDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ChampComponent } from "../../shared/ui/champ";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { NotificationService } from "../../shared/ui/notifications";

/** Bibliothèque › Référentiel › Listes de tarifs : listes de prix attribuées aux clients (prix par article en phase 3). */
@Component({
  selector: "app-tarifs",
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
  ],
  template: `
    <app-page-header title="Tarifs" subtitle="Listes de prix attribuées aux clients : professionnels, revendeurs… Les prix par article se règlent dans le catalogue.">
      <button type="button" class="btn btn-primary" data-tarif="nouveau" (click)="nouveau()">
        <app-icon name="plus" class="size-4" />
        Nouveau tarif
      </button>
    </app-page-header>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-tarif="formulaire">
        <app-champ class="sm:col-span-3" libelle="Nom" requis>
          <input id="tarif-nom" class="input" formControlName="nom" placeholder="Ex. Professionnels" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Notes">
          <input id="tarif-notes" class="input" formControlName="notes" />
        </app-champ>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-6">
          <input type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          Tarif actif (proposé dans les fiches clients)
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary">Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)">Annuler</button>
        </div>
      </form>
    }

    <app-liste cle="tarifs" titreExport="Tarifs" [colonnes]="colonnes" [lignes]="service.tarifs()" [cleLigne]="cle">
      <ng-template appCellule="nom" let-t>
        <span class="font-medium text-zinc-900">{{ t.nom }}</span>
      </ng-template>
      <ng-template appActionsLigne let-t>
        <button type="button" class="btn-icon" [attr.aria-label]="'Actions pour ' + t.nom" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: t }">
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>
    </app-liste>

    <ng-template #menu let-t>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(t)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> Modifier
        </button>
        <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(t)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> Supprimer
        </button>
      </div>
    </ng-template>
  `,
})
export class TarifsComponent {
  protected readonly service = inject(ReferentielsService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly cle = (t: Tarif) => t.id ?? 0;
  protected readonly colonnes: ColonneListe<Tarif>[] = [
    { id: "nom", libelle: "Tarif", valeur: (t) => t.nom, masquable: false },
    { id: "notes", libelle: "Notes", valeur: (t) => t.notes },
    { id: "clients", libelle: "Clients", type: "nombre", valeur: (t) => t.clients },
    { id: "actif", libelle: "Statut", type: "statut", valeur: (t) => (t.actif ? "Actif" : "Inactif") },
  ];

  protected readonly edition = signal(false);
  private enCours: number | null = null;
  protected readonly form = new FormGroup({
    nom: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    notes: new FormControl("", { nonNullable: true }),
    actif: new FormControl(true, { nonNullable: true }),
  });

  constructor() {
    if (this.service.disponible) void this.service.chargerTarifs();
  }

  protected nouveau(): void {
    this.enCours = null;
    this.form.reset({ nom: "", notes: "", actif: true });
    this.edition.set(true);
  }

  protected modifier(t: Tarif): void {
    this.enCours = t.id;
    this.form.reset({ nom: t.nom, notes: t.notes ?? "", actif: t.actif });
    this.edition.set(true);
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const v = this.form.getRawValue();
    try {
      await this.service.enregistrerTarif({ id: this.enCours, nom: v.nom, notes: v.notes || null, actif: v.actif, ordre: 0, clients: 0 });
      this.edition.set(false);
      this.notifications.succes(`Tarif « ${v.nom} » enregistré.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async supprimer(t: Tarif): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: "Supprimer ce tarif ?",
      message: `Le tarif « ${t.nom} » sera supprimé.`,
      libelleConfirmer: "Supprimer",
      danger: true,
    });
    if (!ok || t.id === null) return;
    try {
      await this.service.supprimerTarif(t.id);
      this.notifications.succes(`Tarif « ${t.nom} » supprimé.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
