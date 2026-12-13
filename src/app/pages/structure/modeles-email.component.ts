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
import { ConfirmationService } from "../../shared/ui/confirmation";
import { appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { NotificationService } from "../../shared/ui/notifications";

/** Paramètres › Modèles d'email : objet et message proposés à l'envoi de chaque type de document. */
@Component({
  selector: "app-modeles-email",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, CdkMenu, CdkMenuItem, CdkMenuTrigger, IconComponent, ListeComponent, ActionsLigneDirective, PageHeaderComponent, ChampComponent],
  template: `
    <app-page-header title="Modèles d'email" subtitle="Objet et message proposés à l'envoi d'un document ; les variables sont remplacées par les valeurs du document.">
      <button type="button" class="btn btn-primary" data-modele="nouveau" (click)="nouveau()">
        <app-icon name="plus" class="size-4" />
        Nouveau modèle
      </button>
    </app-page-header>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-modele="formulaire">
        <app-champ class="sm:col-span-3" libelle="Nom du modèle" requis>
          <input id="modele-nom" class="input" formControlName="nom" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Pour">
          <select id="modele-type" class="input" formControlName="typeDocument">
            <option value="">Tous les documents</option>
            @for (t of types; track t[0]) {
              <option [value]="t[0]">{{ t[1] }}</option>
            }
          </select>
        </app-champ>
        <app-champ class="sm:col-span-6" libelle="Objet" requis>
          <input #objet id="modele-objet" class="input" formControlName="objet" (focus)="cible = 'objet'" />
        </app-champ>
        <app-champ class="sm:col-span-6" libelle="Message" requis>
          <textarea #corps id="modele-corps" rows="9" class="input resize-y font-mono text-sm" formControlName="corps" (focus)="cible = 'corps'"></textarea>
        </app-champ>
        <div class="sm:col-span-6" data-modele="variables">
          <p class="label">Insérer une variable</p>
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
          Modèle proposé par défaut pour ce type de document
        </label>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-3">
          <input type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          Actif
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary">Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)">Annuler</button>
        </div>
      </form>
    }

    <app-liste cle="modeles-email" titreExport="Modèles d'email" [colonnes]="colonnes" [lignes]="service.modeles()" [cleLigne]="cle">
      <ng-template appActionsLigne let-m>
        <button type="button" class="btn-icon" [attr.aria-label]="'Actions pour ' + m.nom" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: m }">
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>
    </app-liste>

    <ng-template #menu let-m>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(m)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> Modifier
        </button>
        <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(m)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> Supprimer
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

  protected readonly types = Object.entries(LIBELLES_TYPE_MODELE) as [TypeModele, string][];
  protected readonly variables = signal<VariableModele[]>([]);
  protected readonly accolades = (nom: string) => `{${nom}}`;
  protected cible: "objet" | "corps" = "corps";
  protected readonly cle = (m: ModeleEmail) => m.id ?? 0;
  protected readonly colonnes: ColonneListe<ModeleEmail>[] = [
    { id: "nom", libelle: "Modèle", valeur: (m) => m.nom, masquable: false },
    { id: "type", libelle: "Pour", valeur: (m) => (m.typeDocument ? LIBELLES_TYPE_MODELE[m.typeDocument] : "Tous les documents") },
    { id: "objet", libelle: "Objet", valeur: (m) => m.objet },
    { id: "defaut", libelle: "Par défaut", valeur: (m) => (m.parDefaut ? "Oui" : "") },
    { id: "actif", libelle: "Statut", type: "statut", valeur: (m) => (m.actif ? "Actif" : "Inactif") },
  ];

  protected readonly edition = signal(false);
  private enCours: ModeleEmail | null = null;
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
    this.enCours = null;
    this.form.reset({ nom: "", typeDocument: "", objet: "", corps: "{formule}\n\n\n\n{signature}", parDefaut: false, actif: true });
    this.edition.set(true);
  }

  protected modifier(m: ModeleEmail): void {
    this.enCours = m;
    this.form.reset({ nom: m.nom, typeDocument: m.typeDocument ?? "", objet: m.objet, corps: m.corps, parDefaut: m.parDefaut, actif: m.actif });
    this.edition.set(true);
  }

  /** Insère la variable à la position du curseur dans l'objet ou le message. */
  protected inserer(nom: string): void {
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
        id: this.enCours?.id ?? null,
        nom: v.nom.trim(),
        typeDocument: v.typeDocument || null,
        objet: v.objet,
        corps: v.corps,
        parDefaut: v.parDefaut,
        actif: v.actif,
        ordre: this.enCours?.ordre ?? 0,
      });
      this.edition.set(false);
      this.notifications.succes(`Modèle « ${v.nom} » enregistré.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async supprimer(m: ModeleEmail): Promise<void> {
    const ok = await this.confirmation.confirmer({ titre: `Supprimer le modèle « ${m.nom} » ?`, message: "Il ne sera plus proposé à l'envoi des documents.", libelleConfirmer: "Supprimer", danger: true });
    if (!ok || m.id === null) return;
    try {
      await this.service.supprimerModele(m.id);
      this.notifications.succes(`Modèle « ${m.nom} » supprimé.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
