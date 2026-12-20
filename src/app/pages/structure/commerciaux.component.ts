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

/** Paramètres › Commerciaux. */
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
    <app-page-header
      title="Commerciaux"
      i18n-title="Titre de la page"
      subtitle="Les personnes qui suivent vos clients. Elles figureront sur les devis et factures."
      i18n-subtitle="Sous-titre de la page"
    >
      <button type="button" class="btn btn-primary" data-commercial="nouveau" (click)="nouveau()">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n>Nouveau commercial</ng-container>
      </button>
    </app-page-header>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-commercial="formulaire">
        <app-champ class="sm:col-span-1" libelle="Civilité" i18n-libelle>
          <select id="commercial-civilite" class="input px-2" formControlName="civilite">
            <option value="">-</option>
            <option value="M." i18n="Civilité, abréviation de Monsieur">M.</option>
            <option value="Mme" i18n="Civilité, abréviation de Madame">Mme</option>
          </select>
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Prénom" i18n-libelle>
          <input id="commercial-prenom" class="input" formControlName="prenom" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Nom" i18n-libelle="nom de famille|" requis>
          <input id="commercial-nom" class="input" formControlName="nom" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Fonction" i18n-libelle="Fonction d'une personne dans l'entreprise">
          <input id="commercial-fonction" class="input" formControlName="fonction" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Téléphone" i18n-libelle>
          <input id="commercial-telephone" type="tel" class="input" formControlName="telephone" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Mobile" i18n-libelle="Téléphone mobile">
          <input id="commercial-mobile" type="tel" class="input" formControlName="mobile" />
        </app-champ>
        <app-champ class="sm:col-span-4" libelle="Email" i18n-libelle>
          <input id="commercial-email" type="email" class="input" formControlName="email" />
        </app-champ>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-2">
          <input type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          <ng-container i18n="accord avec « commercial »|">Actif</ng-container>
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary" i18n>Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)" i18n="bouton annuler|">Annuler</button>
        </div>
      </form>
    }

    <app-liste cle="commerciaux" titreExport="Commerciaux" i18n-titreExport="Nom du fichier exporté" [colonnes]="colonnes" [lignes]="service.commerciaux()" [cleLigne]="cle">
      <ng-template appActionsLigne let-c>
        <button type="button" class="btn-icon" [attr.aria-label]="textes.actions(nom(c))" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: c }">
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>
    </app-liste>

    <ng-template #menu let-c>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(c)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> <ng-container i18n>Modifier</ng-container>
        </button>
        <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(c)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> <ng-container i18n>Supprimer</ng-container>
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
  protected readonly textes = {
    actions: (nom: string) => $localize`Actions pour ${nom}:nom:`,
  };
  protected readonly cle = (c: Commercial) => c.id ?? 0;
  protected readonly colonnes: ColonneListe<Commercial>[] = [
    { id: "nom", libelle: $localize`:Colonne:Nom`, valeur: (c) => nomCommercial(c), masquable: false },
    { id: "fonction", libelle: $localize`:Colonne, fonction d'une personne:Fonction`, valeur: (c) => c.fonction },
    { id: "email", libelle: $localize`:Colonne:Email`, valeur: (c) => c.email },
    { id: "telephone", libelle: $localize`:Colonne:Téléphone`, valeur: (c) => c.telephone ?? c.mobile },
    { id: "clients", libelle: $localize`:Colonne:Clients suivis`, type: "nombre", valeur: (c) => c.clients },
    {
      id: "actif",
      libelle: $localize`:Colonne:Statut`,
      type: "statut",
      valeur: (c) => (c.actif ? $localize`:accord avec « commercial »|:Actif` : $localize`:accord avec « commercial »|:Inactif`),
    },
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
      this.notifications.succes($localize`:Commercial enregistré:« ${nomCommercial(v)}:nom: » enregistré.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async supprimer(c: Commercial): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Supprimer ce commercial ?`,
      message: $localize`:Suppression d'un commercial:« ${nomCommercial(c)}:nom: » sera supprimé de la liste.`,
      libelleConfirmer: $localize`Supprimer`,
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
