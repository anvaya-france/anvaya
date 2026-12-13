import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { emailValidator } from "../../core/clients/validators";
import { versErreurApp } from "../../core/commande";
import { ReferentielsService } from "../../core/tiers/referentiels.service";
import { Commercial, nomCommercial } from "../../core/tiers/tiers.model";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ChampComponent } from "../../shared/ui/champ";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { NotificationService } from "../../shared/ui/notifications";

/** Structure › Liste des commerciaux. */
@Component({
  selector: "app-commerciaux",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    ReactiveFormsModule,
    CdkMenu,
    CdkMenuItem,
    CdkMenuTrigger,
    IconComponent,
    ListeComponent,
    ActionsLigneDirective,
    PageHeaderComponent,
    ChampComponent,
  ],
  template: `
    <app-page-header title="Commerciaux" subtitle="Les personnes qui suivent vos clients. Elles figureront sur les devis et factures.">
      <button type="button" class="btn btn-primary" data-commercial="nouveau" (click)="nouveau()">
        <app-icon name="plus" class="size-4" />
        Nouveau commercial
      </button>
    </app-page-header>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-commercial="formulaire">
        <app-champ class="sm:col-span-1" libelle="Civilité">
          <select id="commercial-civilite" class="input px-2" formControlName="civilite">
            <option value="">-</option>
            <option value="M.">M.</option>
            <option value="Mme">Mme</option>
          </select>
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Prénom">
          <input id="commercial-prenom" class="input" formControlName="prenom" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Nom" requis>
          <input id="commercial-nom" class="input" formControlName="nom" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Fonction">
          <input id="commercial-fonction" class="input" formControlName="fonction" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Téléphone">
          <input id="commercial-telephone" type="tel" class="input" formControlName="telephone" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Mobile">
          <input id="commercial-mobile" type="tel" class="input" formControlName="mobile" />
        </app-champ>
        <app-champ class="sm:col-span-4" libelle="Email">
          <input id="commercial-email" type="email" class="input" formControlName="email" />
        </app-champ>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-2">
          <input type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          Actif
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary">Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)">Annuler</button>
        </div>
      </form>
    }

    <app-liste cle="commerciaux" titreExport="Commerciaux" [colonnes]="colonnes" [lignes]="service.commerciaux()" [cleLigne]="cle">
      <ng-template appActionsLigne let-c>
        <button type="button" class="btn-icon" [attr.aria-label]="'Actions pour ' + nom(c)" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: c }">
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>
    </app-liste>

    <ng-template #menu let-c>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(c)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> Modifier
        </button>
        <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(c)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> Supprimer
        </button>
      </div>
    </ng-template>
  `,
})
export class CommerciauxComponent {
  protected readonly service = inject(ReferentielsService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly nom = nomCommercial;
  protected readonly cle = (c: Commercial) => c.id ?? 0;
  protected readonly colonnes: ColonneListe<Commercial>[] = [
    { id: "nom", libelle: "Nom", valeur: (c) => nomCommercial(c), masquable: false },
    { id: "fonction", libelle: "Fonction", valeur: (c) => c.fonction },
    { id: "email", libelle: "Email", valeur: (c) => c.email },
    { id: "telephone", libelle: "Téléphone", valeur: (c) => c.telephone ?? c.mobile },
    { id: "clients", libelle: "Clients suivis", type: "nombre", valeur: (c) => c.clients },
    { id: "actif", libelle: "Statut", type: "statut", valeur: (c) => (c.actif ? "Actif" : "Inactif") },
  ];

  protected readonly edition = signal(false);
  private enCours: number | null = null;
  protected readonly form = new FormGroup({
    civilite: new FormControl<"" | "M." | "Mme">("", { nonNullable: true }),
    prenom: new FormControl("", { nonNullable: true }),
    nom: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    fonction: new FormControl("", { nonNullable: true }),
    telephone: new FormControl("", { nonNullable: true }),
    mobile: new FormControl("", { nonNullable: true }),
    email: new FormControl("", { nonNullable: true, validators: [emailValidator] }),
    actif: new FormControl(true, { nonNullable: true }),
  });

  constructor() {
    if (this.service.disponible) void this.service.chargerCommerciaux();
  }

  protected nouveau(): void {
    this.enCours = null;
    this.form.reset({ civilite: "", prenom: "", nom: "", fonction: "", telephone: "", mobile: "", email: "", actif: true });
    this.edition.set(true);
  }

  protected modifier(c: Commercial): void {
    this.enCours = c.id;
    this.form.reset({
      civilite: c.civilite ?? "",
      prenom: c.prenom ?? "",
      nom: c.nom,
      fonction: c.fonction ?? "",
      telephone: c.telephone ?? "",
      mobile: c.mobile ?? "",
      email: c.email ?? "",
      actif: c.actif,
    });
    this.edition.set(true);
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const v = this.form.getRawValue();
    const texte = (s: string) => s.trim() || null;
    try {
      await this.service.enregistrerCommercial({
        id: this.enCours,
        civilite: v.civilite || null,
        prenom: texte(v.prenom),
        nom: v.nom.trim(),
        fonction: texte(v.fonction),
        telephone: texte(v.telephone),
        mobile: texte(v.mobile),
        email: texte(v.email),
        actif: v.actif,
        clients: 0,
      });
      this.edition.set(false);
      this.notifications.succes(`« ${nomCommercial(v)} » enregistré.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async supprimer(c: Commercial): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: "Supprimer ce commercial ?",
      message: `« ${nomCommercial(c)} » sera supprimé de la liste.`,
      libelleConfirmer: "Supprimer",
      danger: true,
    });
    if (!ok || c.id === null) return;
    try {
      await this.service.supprimerCommercial(c.id);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
