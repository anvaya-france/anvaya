import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, ElementRef, inject, signal, viewChild } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { versErreurApp } from "../../core/commande";
import { insererAuCurseur, LIBELLES_TYPE_MODELE, ModeleEmail, TypeModele, VariableModele } from "../../core/email/email.model";
import { EmailService } from "../../core/email/email.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ChampComponent } from "../../shared/ui/champ";
import { TexteMultilingueComponent } from "../../shared/ui/texte-multilingue";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { NotificationService } from "../../shared/ui/notifications";

/** Paramètres › Modèles d'email : objet et message proposés à l'envoi de chaque type de document. */
@Component({
  selector: "app-modeles-email",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, CdkMenu, CdkMenuItem, CdkMenuTrigger, IconComponent, ListeComponent, ActionsLigneDirective, PageHeaderComponent, ChampComponent, TexteMultilingueComponent],
  template: `
    <app-page-header
      title="Modèles d'email"
      i18n-title="Titre de la page"
      subtitle="Objet et message proposés à l'envoi d'un document ; les variables sont remplacées par les valeurs du document."
      i18n-subtitle="Sous-titre de la page"
    >
      <button type="button" class="btn btn-primary" data-modele="nouveau" (click)="nouveau()">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n="modèle de document|Bouton, modèle d'email">Nouveau modèle</ng-container>
      </button>
    </app-page-header>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-modele="formulaire">
        <app-champ class="sm:col-span-3" libelle="Nom du modèle" i18n-libelle="modèle de document|" requis>
          <input id="modele-nom" class="input" formControlName="nom" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Pour" i18n-libelle="Type de document auquel sert le modèle d'email">
          <select id="modele-type" class="input" formControlName="typeDocument">
            <option value="" i18n>Tous les documents</option>
            @for (t of types; track t[0]) {
              <option [value]="t[0]">{{ t[1] }}</option>
            }
          </select>
        </app-champ>
        <app-champ class="sm:col-span-6" libelle="Objet" i18n-libelle="Objet d'un email" requis>
          <app-texte-multilingue table="modeles_email" [ligneId]="enCours()?.id ?? null" champ="objet" [controle]="form.controls.objet" (focusin)="ciblerTraduction($event)">
            <input #objet id="modele-objet" class="input" formControlName="objet" (focus)="cible = 'objet'" />
          </app-texte-multilingue>
        </app-champ>
        <app-champ class="sm:col-span-6" libelle="Message" i18n-libelle="Corps d'un email" requis>
          <app-texte-multilingue
            table="modeles_email"
            [ligneId]="enCours()?.id ?? null"
            champ="corps"
            [controle]="form.controls.corps"
            multiligne
            [lignes]="9"
            [classeChamp]="'font-mono text-sm'"
            (focusin)="ciblerTraduction($event)"
          >
            <textarea #corps id="modele-corps" rows="9" class="input resize-y font-mono text-sm" formControlName="corps" (focus)="cible = 'corps'"></textarea>
          </app-texte-multilingue>
        </app-champ>
        <div class="sm:col-span-6" data-modele="variables">
          <p class="label" i18n>Insérer une variable</p>
          <div class="flex flex-wrap gap-1.5">
            @for (v of variables(); track v.nom) {
              <button type="button" class="rounded-md border border-zinc-200 bg-zinc-50 px-2 py-0.5 font-mono text-xs text-zinc-700 hover:bg-brand-50" [title]="v.description" [attr.data-variable]="v.nom" (mousedown)="$event.preventDefault()" (click)="inserer(v.nom)">
                {{ accolades(v.nom) }}
              </button>
            }
          </div>
        </div>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-3">
          <input type="checkbox" class="size-4 accent-brand-600" formControlName="parDefaut" />
          <ng-container i18n>Modèle proposé par défaut pour ce type de document</ng-container>
        </label>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-3">
          <input type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          <ng-container i18n="accord avec « modèle »|">Actif</ng-container>
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary" i18n>Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)" i18n="bouton annuler|">Annuler</button>
        </div>
      </form>
    }

    <app-liste cle="modeles-email" titreExport="Modèles d'email" i18n-titreExport="Nom du fichier exporté" [colonnes]="colonnes" [lignes]="service.modeles()" [cleLigne]="cle">
      <ng-template appActionsLigne let-m>
        <button type="button" class="btn-icon" [attr.aria-label]="textes.actions(m.nom)" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: m }">
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>
    </app-liste>

    <ng-template #menu let-m>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(m)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> <ng-container i18n>Modifier</ng-container>
        </button>
        <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(m)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> <ng-container i18n>Supprimer</ng-container>
        </button>
      </div>
    </ng-template>
  `,
})
export class ModelesEmailComponent {
  protected readonly service = inject(EmailService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly champObjet = viewChild<ElementRef<HTMLInputElement>>("objet");
  private readonly champCorps = viewChild<ElementRef<HTMLTextAreaElement>>("corps");

  protected readonly textes = {
    actions: (nom: string) => $localize`Actions pour ${nom}:nom:`,
  };
  protected readonly types = Object.entries(LIBELLES_TYPE_MODELE) as [TypeModele, string][];
  protected readonly variables = signal<VariableModele[]>([]);
  protected readonly accolades = (nom: string) => `{${nom}}`;
  protected cible: "objet" | "corps" = "corps";
  protected readonly cle = (m: ModeleEmail) => m.id ?? 0;
  protected readonly colonnes: ColonneListe<ModeleEmail>[] = [
    { id: "nom", libelle: $localize`:Colonne, modèle d'email:Modèle`, valeur: (m) => m.nom, masquable: false },
    {
      id: "type",
      libelle: $localize`:Colonne, type de document auquel sert le modèle d'email:Pour`,
      valeur: (m) => (m.typeDocument ? LIBELLES_TYPE_MODELE[m.typeDocument] : $localize`Tous les documents`),
    },
    { id: "objet", libelle: $localize`:Colonne, objet d'un email:Objet`, valeur: (m) => m.objetAffiche || m.objet },
    { id: "defaut", libelle: $localize`:accord avec « modèle »|Colonne:Par défaut`, valeur: (m) => (m.parDefaut ? $localize`Oui` : "") },
    {
      id: "actif",
      libelle: $localize`:Colonne:Statut`,
      type: "statut",
      valeur: (m) => (m.actif ? $localize`:accord avec « modèle »|:Actif` : $localize`:accord avec « modèle »|:Inactif`),
    },
  ];

  protected readonly edition = signal(false);
  protected readonly enCours = signal<ModeleEmail | null>(null);
  protected readonly form = new FormGroup({
    nom: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    typeDocument: new FormControl<TypeModele | "">("", { nonNullable: true }),
    objet: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    corps: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    parDefaut: new FormControl(false, { nonNullable: true }),
    actif: new FormControl(true, { nonNullable: true }),
  });

  constructor() {
    if (this.service.disponible) {
      void this.service.chargerModeles();
      void this.service.variables().then((v) => this.variables.set(v));
    }
  }

  protected nouveau(): void {
    this.enCours.set(null);
    this.form.reset({ nom: "", typeDocument: "", objet: "", corps: "{formule}\n\n\n\n{signature}", parDefaut: false, actif: true });
    this.edition.set(true);
  }

  protected modifier(m: ModeleEmail): void {
    this.enCours.set(m);
    this.form.reset({ nom: m.nom, typeDocument: m.typeDocument ?? "", objet: m.objet, corps: m.corps, parDefaut: m.parDefaut, actif: m.actif });
    this.edition.set(true);
  }

  /** Traduction (anglais, espagnol) choisie en dernier : elle reçoit les variables insérées. */
  private cibleTraduction: HTMLInputElement | HTMLTextAreaElement | null = null;

  protected ciblerTraduction(e: FocusEvent): void {
    const el = e.target;
    if ((el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) && el.hasAttribute("data-texte-traduit")) this.cibleTraduction = el;
    else if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) this.cibleTraduction = null;
  }

  /** Insère la variable à la position du curseur dans l'objet ou le message. */
  protected inserer(nom: string): void {
    const traduction = this.cibleTraduction;
    if (traduction?.isConnected) {
      const r = insererAuCurseur(traduction.value, traduction.selectionStart ?? traduction.value.length, traduction.selectionEnd ?? traduction.value.length, `{${nom}}`);
      traduction.value = r.valeur;
      traduction.dispatchEvent(new Event("input", { bubbles: true }));
      traduction.focus();
      traduction.setSelectionRange(r.curseur, r.curseur);
      return;
    }
    const element = (this.cible === "objet" ? this.champObjet() : this.champCorps())?.nativeElement;
    const controle = this.form.controls[this.cible];
    const valeur = controle.value;
    const debut = element?.selectionStart ?? valeur.length;
    const fin = element?.selectionEnd ?? valeur.length;
    const r = insererAuCurseur(valeur, debut, fin, `{${nom}}`);
    controle.setValue(r.valeur);
    controle.markAsDirty();
    if (element) {
      element.focus();
      element.setSelectionRange(r.curseur, r.curseur);
    }
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const v = this.form.getRawValue();
    try {
      await this.service.enregistrerModele({
        id: this.enCours()?.id ?? null,
        nom: v.nom.trim(),
        typeDocument: v.typeDocument || null,
        objet: v.objet,
        corps: v.corps,
        parDefaut: v.parDefaut,
        actif: v.actif,
        ordre: this.enCours()?.ordre ?? 0,
      });
      this.edition.set(false);
      this.notifications.succes($localize`:Modèle d'email:Modèle « ${v.nom}:nom: » enregistré.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async supprimer(m: ModeleEmail): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`:Modèle d'email:Supprimer le modèle « ${m.nom}:nom: » ?`,
      message: $localize`:Modèle d'email:Il ne sera plus proposé à l'envoi des documents.`,
      libelleConfirmer: $localize`Supprimer`,
      danger: true,
    });
    if (!ok || m.id === null) return;
    try {
      await this.service.supprimerModele(m.id);
      this.notifications.succes($localize`:Modèle d'email:Modèle « ${m.nom}:nom: » supprimé.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
