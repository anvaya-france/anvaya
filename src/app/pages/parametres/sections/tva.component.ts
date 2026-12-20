import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { versErreurApp } from "../../../core/commande";
import { CATEGORIES_TVA, MOTIFS_EXONERATION, TauxTva, libelleTaux } from "../../../core/parametres/parametres.model";
import { ParametresService } from "../../../core/parametres/parametres.service";
import { versUnites } from "../../../core/calcul/calcul";
import { IconComponent } from "../../../shared/icon.component";
import { ListeComponent } from "../../../shared/liste/liste.component";
import { ActionsLigneDirective, CelluleDirective } from "../../../shared/liste/liste.directives";
import { ColonneListe } from "../../../shared/liste/liste.types";
import { ChampComponent } from "../../../shared/ui/champ";
import { TexteMultilingueComponent } from "../../../shared/ui/texte-multilingue";
import { ChoixCompteComponent } from "../../../shared/ui/choix-compte";
import { ConfirmationService } from "../../../shared/ui/confirmation";
import { appliquerErreurServeur, effacerErreursServeur } from "../../../shared/ui/erreurs";
import { NotificationService } from "../../../shared/ui/notifications";
import { nombreValidator } from "../../../shared/grille-lignes/lignes";
import { versDecimaleLocale } from "../../../core/i18n/nombres";

/** Préférences › TVA : taux, comptes et mentions. */
@Component({
  selector: "app-param-tva",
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
    ChampComponent,
    ChoixCompteComponent,
    TexteMultilingueComponent,
  ],
  template: `
    <div class="mb-4 flex justify-end">
      <button type="button" class="btn btn-primary" data-tva="nouveau" (click)="nouveau()">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n>Nouveau taux</ng-container>
      </button>
    </div>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-tva="formulaire">
        <app-champ class="sm:col-span-4" libelle="Libellé" i18n-libelle="Libellé du taux de TVA" requis>
          <app-texte-multilingue table="taux_tva" [ligneId]="enCours()" champ="libelle" [controle]="form.controls.libelle">
            <input id="tva-libelle" class="input" formControlName="libelle" />
          </app-texte-multilingue>
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Taux (%)" i18n-libelle requis>
          <input id="tva-taux" class="input" inputmode="decimal" formControlName="taux" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Compte de TVA collectée" i18n-libelle>
          <app-choix-compte formControlName="compteCollecte" cle="tva-collecte" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Compte de TVA déductible" i18n-libelle>
          <app-choix-compte formControlName="compteDeductible" cle="tva-deductible" />
        </app-champ>
        <app-champ class="sm:col-span-6" libelle="Mention sur les documents" i18n-libelle aide="Ex. mention d'autoliquidation ou d'exonération." i18n-aide>
          <app-texte-multilingue table="taux_tva" [ligneId]="enCours()" champ="mention" [controle]="form.controls.mention">
            <input id="tva-mention" class="input" formControlName="mention" />
          </app-texte-multilingue>
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Catégorie (facture électronique)" i18n-libelle aide="Vide : taux normal ou réduit si le taux est positif, exonération sinon." i18n-aide>
          <select id="tva-categorie" class="input" formControlName="categorieTva">
            <option value="" i18n="Catégorie de TVA déduite du taux">Selon le taux</option>
            @for (c of categories; track c[0]) {
              <option [value]="c[0]">{{ c[0] }} - {{ c[1] }}</option>
            }
          </select>
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Motif d'exonération" i18n-libelle aide="Code VATEX des taux à 0 %." i18n-aide>
          <input id="tva-motif" class="input uppercase" formControlName="codeExoneration" list="motifs-exoneration" autocomplete="off" />
          <datalist id="motifs-exoneration">
            @for (m of motifs; track m[0]) {
              <option [value]="m[0]">{{ m[1] }}</option>
            }
          </datalist>
        </app-champ>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-6">
          <input type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          <ng-container i18n>Taux actif (proposé dans les documents)</ng-container>
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary" i18n>Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)" i18n="bouton annuler|Ferme le formulaire sans enregistrer">Annuler</button>
        </div>
      </form>
    }

    <app-liste cle="taux-tva" titreExport="Taux de TVA" i18n-titreExport="liste des taux de TVA|Nom du fichier exporté" [colonnes]="colonnes" [lignes]="service.tauxTva()" [cleLigne]="cle">
      <ng-template appCellule="libelle" let-t>
        <span class="font-medium text-zinc-900">{{ t.libelleAffiche || t.libelle }}</span>
        @if (t.parDefaut) {
          <span class="ml-2 rounded-full bg-brand-100 px-2 py-0.5 text-xs font-medium text-brand-800" i18n="Taux de TVA par défaut">Par défaut</span>
        }
        @if (!t.actif) {
          <span class="ml-2 rounded-full bg-zinc-100 px-2 py-0.5 text-xs font-medium text-zinc-600" i18n="accord avec « taux »|">Inactif</span>
        }
      </ng-template>
      <ng-template appActionsLigne let-t>
        <button type="button" class="btn-icon" [attr.aria-label]="aria.actionsPour(t.libelleAffiche || t.libelle)" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: t }">
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>
    </app-liste>

    <ng-template #menu let-t>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(t)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> <ng-container i18n="Action sur un taux de TVA">Modifier</ng-container>
        </button>
        @if (!t.parDefaut && t.actif) {
          <button cdkMenuItem class="menu-item" data-action="defaut" (cdkMenuItemTriggered)="parDefaut(t)">
            <app-icon name="check" class="size-4 text-zinc-400" /> <ng-container i18n="Action, rendre ce taux de TVA par défaut">Taux par défaut</ng-container>
          </button>
        }
        @if (!t.parDefaut) {
          <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(t)">
            <app-icon name="trash" class="size-4 text-zinc-400" /> <ng-container i18n="Action sur un taux de TVA">Supprimer</ng-container>
          </button>
        }
      </div>
    </ng-template>
  `,
})
export class TvaComponent {
  /** Libellés accessibles avec une valeur : `aria-label` interpolé et balisé n'est pas rendu par Angular (docs/i18n.md). */
  protected readonly aria = {
    actionsPour: (libelle: string | number) => $localize`:Menu des actions d'un taux de TVA:Actions pour ${libelle}:libelle:`,
  };
  protected readonly service = inject(ParametresService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly cle = (t: TauxTva) => t.id;
  protected readonly colonnes: ColonneListe<TauxTva>[] = [
    { id: "libelle", libelle: $localize`:Colonne:Libellé`, valeur: (t) => t.libelleAffiche || t.libelle, masquable: false },
    { id: "taux", libelle: $localize`:Colonne, taux de TVA:Taux`, type: "statut", valeur: (t) => t.taux, texte: (t) => libelleTaux(t.taux) },
    { id: "collecte", libelle: $localize`:Colonne:TVA collectée`, valeur: (t) => t.compteCollecte },
    { id: "deductible", libelle: $localize`:Colonne:TVA déductible`, valeur: (t) => t.compteDeductible },
    { id: "mention", libelle: $localize`:Colonne, mention imprimée sur les documents:Mention`, valeur: (t) => t.mention, visible: false },
    { id: "categorie", libelle: $localize`:Colonne:Catégorie (facture électronique)`, valeur: (t) => `${t.categorieTva} - ${CATEGORIES_TVA[t.categorieTva] ?? ""}` },
    { id: "motif", libelle: $localize`:Colonne:Motif d'exonération`, valeur: (t) => t.codeExoneration ?? "", visible: false },
  ];
  protected readonly categories = Object.entries(CATEGORIES_TVA);
  protected readonly motifs = MOTIFS_EXONERATION;

  protected readonly edition = signal(false);
  protected readonly enCours = signal<number | null>(null);
  protected readonly form = new FormGroup({
    libelle: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    taux: new FormControl("", { nonNullable: true, validators: [Validators.required, nombreValidator(2, 0, 100)] }),
    compteCollecte: new FormControl<string | null>("44571"),
    compteDeductible: new FormControl<string | null>("44566"),
    mention: new FormControl("", { nonNullable: true }),
    categorieTva: new FormControl("", { nonNullable: true }),
    codeExoneration: new FormControl("", { nonNullable: true }),
    actif: new FormControl(true, { nonNullable: true }),
  });

  constructor() {
    if (this.service.disponible) void this.service.chargerTaux();
  }

  protected nouveau(): void {
    this.enCours.set(null);
    this.form.reset({ libelle: "", taux: "", compteCollecte: "44571", compteDeductible: "44566", mention: "", categorieTva: "", codeExoneration: "", actif: true });
    this.edition.set(true);
  }

  protected modifier(t: TauxTva): void {
    this.enCours.set(t.id);
    this.form.reset({
      libelle: t.libelle,
      taux: versDecimaleLocale(String(t.taux / 100)),
      compteCollecte: t.compteCollecte,
      compteDeductible: t.compteDeductible,
      mention: t.mention ?? "",
      categorieTva: t.categorieTva,
      codeExoneration: t.codeExoneration ?? "",
      actif: t.actif,
    });
    this.edition.set(true);
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const v = this.form.getRawValue();
    try {
      await this.service.enregistrerTaux({
        id: this.enCours(),
        libelle: v.libelle,
        taux: versUnites(v.taux, 2) ?? 0,
        compteCollecte: v.compteCollecte,
        compteDeductible: v.compteDeductible,
        mention: v.mention || null,
        categorieTva: v.categorieTva || null,
        codeExoneration: v.codeExoneration.trim() || null,
        actif: v.actif,
      });
      this.edition.set(false);
      this.notifications.succes($localize`Taux « ${v.libelle}:libelle: » enregistré.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async parDefaut(t: TauxTva): Promise<void> {
    try {
      await this.service.definirTauxParDefaut(t.id);
      this.notifications.succes($localize`« ${t.libelleAffiche || t.libelle}:libelle: » est maintenant le taux par défaut.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async supprimer(t: TauxTva): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Supprimer ce taux ?`,
      message: $localize`Le taux « ${t.libelleAffiche || t.libelle}:libelle: » sera supprimé. Un taux déjà utilisé ne peut être que désactivé.`,
      libelleConfirmer: $localize`:Bouton:Supprimer`,
      danger: true,
    });
    if (!ok) return;
    try {
      await this.service.supprimerTaux(t.id);
      this.notifications.succes($localize`Taux « ${t.libelleAffiche || t.libelle}:libelle: » supprimé.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
