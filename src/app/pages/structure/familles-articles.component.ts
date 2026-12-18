import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { FormArray, FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { depuisUnites, versUnites } from "../../core/calcul/calcul";
import { construireArbre, NoeudFamille, optionsIndentees } from "../../core/catalogue/arbre.logique";
import { FamilleArticle } from "../../core/catalogue/catalogue.model";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { coefficientLisible } from "../../core/catalogue/calcul-catalogue";
import { proprietesAttendues } from "../../core/catalogue/donnees-article";
import { versErreurApp } from "../../core/commande";
import { versDecimaleLocale } from "../../core/i18n/nombres";
import { ParametresService } from "../../core/parametres/parametres.service";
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

type LigneFamille = FamilleArticle & { niveau: number; parent: string | null };

type AttendueForm = FormGroup<{ proprieteId: FormControl<number | null>; obligatoire: FormControl<boolean> }>;

function creerAttendue(proprieteId: number | null = null, obligatoire = false): AttendueForm {
  return new FormGroup({
    proprieteId: new FormControl<number | null>(proprieteId),
    obligatoire: new FormControl(obligatoire, { nonNullable: true }),
  });
}

/** Bibliothèque › Référentiel › Familles d'articles : arborescence, comptes hérités, coefficient et TVA proposés. */
@Component({
  selector: "app-familles-articles",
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
    <app-page-header
      title="Familles d'articles"
      i18n-title="Titre de la page"
      subtitle="Les comptes d'une famille s'appliquent à ses articles et sous-familles ; le coefficient et la TVA sont proposés aux nouveaux articles."
      i18n-subtitle="Sous-titre de la page"
    >
      <button type="button" class="btn btn-primary" data-famille-action="nouvelle" (click)="nouvelle(null)">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n="Bouton, famille d'articles">Nouvelle famille</ng-container>
      </button>
    </app-page-header>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-famille-action="formulaire">
        <app-champ class="sm:col-span-4" libelle="Nom" i18n-libelle="Nom d'une famille d'articles" requis>
          <input id="famille-nom" class="input" formControlName="nom" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Code" i18n-libelle="Code d'une famille d'articles" aide="Vide : construit à partir du nom." i18n-aide>
          <input id="famille-code" class="input uppercase" formControlName="code" autocomplete="off" />
        </app-champ>
        <app-champ class="sm:col-span-6" libelle="Famille parente" i18n-libelle>
          <select id="famille-parent" class="input" formControlName="parentId">
            <option [ngValue]="null" i18n>- Aucune (famille principale) -</option>
            @for (o of parents(); track o.id) {
              <option [ngValue]="o.id">{{ o.libelle }}</option>
            }
          </select>
        </app-champ>
        <p class="text-sm text-zinc-500 sm:col-span-6" i18n>
          Mode de prix, coefficient et TVA valent pour les articles de la famille (et de ses sous-familles) qui ne fixent pas les leurs.
        </p>
        <app-champ class="sm:col-span-2" libelle="Mode de prix" i18n-libelle>
          <select id="famille-mode" class="input" formControlName="modePrix">
            <option [ngValue]="null" i18n="Mode de prix hérité de la famille parente">Celui de la famille parente</option>
            <option value="fixe" i18n="Mode de prix d'un article">Prix fixe</option>
            <option value="coefficient" i18n="Mode de prix d'un article">Coût × coefficient</option>
          </select>
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Coefficient" i18n-libelle [aide]="textes.aideCoefficient">
          <input id="famille-coef" class="input text-right" formControlName="coefficient" inputmode="decimal" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="TVA" i18n-libelle>
          <select id="famille-tva" class="input" formControlName="tauxTvaId">
            <option [ngValue]="null" i18n="TVA héritée de la famille parente">Celle de la famille parente</option>
            @for (t of parametres.tauxActifs(); track t.id) {
              <option [ngValue]="t.id">{{ t.libelle }}</option>
            }
          </select>
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Compte de vente" i18n-libelle>
          <app-choix-compte formControlName="compteVente" racine="7" cle="famille-compte-vente" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Compte d'achat" i18n-libelle>
          <app-choix-compte formControlName="compteAchat" cle="famille-compte-achat" />
        </app-champ>
        <div class="space-y-3 sm:col-span-6" data-famille="proprietes">
          <p class="label" i18n>Propriétés attendues</p>
          <p class="text-xs text-zinc-500" i18n="accord avec « propriété »|">
            Proposées sur les articles de la famille et de ses sous-familles ; obligatoires : leur valeur doit être indiquée.
          </p>
          @if (heritees().length) {
            <p class="text-sm text-zinc-600" data-famille="heritees">
              <ng-container i18n="accord avec « propriété »|Propriétés héritées des familles parentes">Héritées :</ng-container>
              @for (h of heritees(); track h.proprieteId; let dernier = $last) {
                @if (h.obligatoire) {
                  <ng-container i18n="Propriété obligatoire héritée d'une famille parente"
                    >{{ nomPropriete(h.proprieteId) // i18n(ph="propriete") }} (obligatoire) - {{ h.famille // i18n(ph="famille") }}</ng-container
                  >
                } @else {
                  {{ nomPropriete(h.proprieteId) }} - {{ h.famille }}
                }
                @if (!dernier) {
                  ·
                }
              }
            </p>
          }
          <div formArrayName="proprietes" class="space-y-2">
            @for (a of form.controls.proprietes.controls; track a; let i = $index) {
              <div class="flex items-center gap-3" [formGroupName]="i" [attr.data-attendue]="i">
                <app-champ class="flex-1" libelle="Propriété" i18n-libelle>
                  <select [id]="'famille-prop-' + i" class="input" formControlName="proprieteId">
                    <option [ngValue]="null">-</option>
                    @for (p of service.proprietes(); track p.id) {
                      <option [ngValue]="p.id">{{ p.nom }}</option>
                    }
                  </select>
                </app-champ>
                <label class="mt-6 flex items-center gap-2 text-sm text-zinc-700">
                  <input [id]="'famille-prop-oblig-' + i" type="checkbox" class="size-4 accent-brand-600" formControlName="obligatoire" />
                  <ng-container i18n="accord avec « propriété »|">Obligatoire</ng-container>
                </label>
                <button type="button" class="btn-icon mt-6" [attr.aria-label]="textes.retirer(i + 1)" (click)="retirerAttendue(i)">
                  <app-icon name="trash" class="size-4" />
                </button>
              </div>
            }
          </div>
          <button type="button" class="btn btn-secondary" data-famille="ajouter-propriete" [disabled]="!service.proprietes().length" (click)="ajouterAttendue()">
            <app-icon name="plus" class="size-4" />
            <ng-container i18n>Ajouter une propriété attendue</ng-container>
          </button>
        </div>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-6">
          <input type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          <ng-container i18n>Famille active (proposée dans les fiches articles)</ng-container>
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary" i18n>Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)" i18n="bouton annuler|">Annuler</button>
        </div>
      </form>
    }

    <app-liste cle="familles-articles" titreExport="Familles d'articles"
      i18n-titreExport="Nom du fichier exporté" [colonnes]="colonnes" [lignes]="lignes()" [cleLigne]="cle">
      <ng-template appCellule="nom" let-f>
        <span [style.padding-left.rem]="f.niveau * 1.25" class="font-medium" [class]="f.actif ? 'text-zinc-900' : 'text-zinc-400'">
          @if (f.niveau) {
            <span class="text-zinc-300">└ </span>
          }
          {{ f.nom }}
        </span>
      </ng-template>
      <ng-template appActionsLigne let-f>
        <button type="button" class="btn-icon" [attr.aria-label]="textes.actions(f.nom)" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: f }">
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>
    </app-liste>

    <ng-template #menu let-f>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(f)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> <ng-container i18n>Modifier</ng-container>
        </button>
        <button cdkMenuItem class="menu-item" data-action="sous-famille" (cdkMenuItemTriggered)="nouvelle(f.id)">
          <app-icon name="plus" class="size-4 text-zinc-400" /> <ng-container i18n>Nouvelle sous-famille</ng-container>
        </button>
        <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(f)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> <ng-container i18n>Supprimer</ng-container>
        </button>
      </div>
    </ng-template>
  `,
})
export class FamillesArticlesComponent {
  protected readonly service = inject(CatalogueService);
  protected readonly parametres = inject(ParametresService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly textes = {
    actions: (nom: string) => $localize`Actions pour ${nom}:nom:`,
    retirer: (n: number) => $localize`Retirer la propriété attendue ${n}:numero:`,
    aideCoefficient: $localize`Ex. ${versDecimaleLocale("1.35")}:coefficient: (prix de vente = coût × ${versDecimaleLocale("1.35")}:coefficient:).`,
  };
  /** Familles dans l'ordre de l'arbre, avec leur niveau. */
  protected readonly lignes = computed<LigneFamille[]>(() => {
    const familles = this.service.familles();
    const lignes: LigneFamille[] = [];
    const parcourir = (noeuds: NoeudFamille<FamilleArticle>[], parent: string | null) => {
      for (const n of noeuds) {
        lignes.push({ ...n.famille, niveau: n.niveau, parent });
        parcourir(n.enfants, n.famille.nom);
      }
    };
    parcourir(construireArbre(familles), null);
    return lignes;
  });
  protected readonly cle = (f: LigneFamille) => f.id ?? 0;
  protected readonly colonnes: ColonneListe<LigneFamille>[] = [
    { id: "nom", libelle: $localize`:Colonne, famille d'articles:Famille`, valeur: (f) => f.nom, masquable: false },
    { id: "code", libelle: $localize`:Colonne:Code`, valeur: (f) => f.code },
    { id: "parent", libelle: $localize`:Colonne:Famille parente`, valeur: (f) => f.parent, visible: false },
    { id: "articles", libelle: $localize`:Colonne, nombre d'articles:Articles`, type: "nombre", valeur: (f) => f.articles },
    { id: "coefficient", libelle: $localize`:Colonne:Coefficient`, valeur: (f) => (f.coefficient ? coefficientLisible(f.coefficient) : null) },
    { id: "compteVente", libelle: $localize`:Colonne:Compte de vente`, valeur: (f) => f.compteVente },
    { id: "compteAchat", libelle: $localize`:Colonne:Compte d'achat`, valeur: (f) => f.compteAchat },
    {
      id: "actif",
      libelle: $localize`:Colonne:Statut`,
      type: "statut",
      valeur: (f) => (f.actif ? $localize`:accord avec « famille »|:Active` : $localize`:accord avec « famille »|:Inactive`),
    },
  ];

  protected readonly edition = signal(false);
  private readonly enCours = signal<number | null>(null);
  protected readonly parents = computed(() => optionsIndentees(this.service.familles(), this.enCours()));
  protected readonly form = new FormGroup({
    nom: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    code: new FormControl("", { nonNullable: true }),
    parentId: new FormControl<number | null>(null),
    modePrix: new FormControl<"fixe" | "coefficient" | null>(null),
    coefficient: new FormControl("", { nonNullable: true }),
    tauxTvaId: new FormControl<number | null>(null),
    compteVente: new FormControl<string | null>(null),
    compteAchat: new FormControl<string | null>(null),
    actif: new FormControl(true, { nonNullable: true }),
    proprietes: new FormArray<AttendueForm>([]),
  });
  private readonly parent = signal<number | null>(null);
  /** Propriétés attendues par les familles parentes (lecture seule). */
  protected readonly heritees = computed(() => proprietesAttendues(this.service.familles(), this.service.proprietes(), this.parent()));

  constructor() {
    this.form.controls.parentId.valueChanges.subscribe((p) => this.parent.set(p));
    if (this.service.disponible) {
      void this.service.chargerReferentiels();
      void this.parametres.chargerTaux();
    }
  }

  protected nouvelle(parent: number | null): void {
    this.enCours.set(null);
    this.form.controls.proprietes.clear();
    this.form.reset({ nom: "", code: "", parentId: parent, modePrix: null, coefficient: "", tauxTvaId: null, compteVente: null, compteAchat: null, actif: true });
    this.parent.set(parent);
    this.edition.set(true);
  }

  protected modifier(f: FamilleArticle): void {
    this.enCours.set(f.id);
    this.form.reset({
      nom: f.nom,
      code: f.code ?? "",
      parentId: f.parentId,
      modePrix: f.modePrix === "composants" ? null : f.modePrix,
      coefficient: f.coefficient ? depuisUnites(f.coefficient, 3) : "",
      tauxTvaId: f.tauxTvaId,
      compteVente: f.compteVente,
      compteAchat: f.compteAchat,
      actif: f.actif,
    });
    this.form.controls.proprietes.clear();
    for (const a of f.proprietes ?? []) this.form.controls.proprietes.push(creerAttendue(a.proprieteId, a.obligatoire));
    this.parent.set(f.parentId);
    this.edition.set(true);
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const v = this.form.getRawValue();
    const coefficient = v.coefficient.trim() ? versUnites(v.coefficient, 3) : null;
    if (v.coefficient.trim() && coefficient === null) {
      this.form.controls.coefficient.setErrors({ serveur: $localize`Coefficient invalide (ex. ${versDecimaleLocale("1.35")}:exemple:).` });
      return;
    }
    try {
      await this.service.enregistrerFamille({
        id: this.enCours(),
        parentId: v.parentId,
        code: v.code.trim().toUpperCase() || null,
        nom: v.nom.trim(),
        compteVente: v.compteVente?.trim() || null,
        compteAchat: v.compteAchat?.trim() || null,
        tauxTvaId: v.tauxTvaId,
        modePrix: v.modePrix,
        coefficient,
        actif: v.actif,
        ordre: 0,
        articles: 0,
        enfants: 0,
        proprietes: v.proprietes
          .filter((a) => a.proprieteId !== null)
          .map((a) => ({ proprieteId: a.proprieteId!, obligatoire: a.obligatoire })),
      });
      this.edition.set(false);
      this.notifications.succes($localize`Famille « ${v.nom.trim()}:nom: » enregistrée.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected nomPropriete(id: number): string {
    return this.service.proprietes().find((p) => p.id === id)?.nom ?? "?";
  }

  protected ajouterAttendue(): void {
    this.form.controls.proprietes.push(creerAttendue());
    this.form.controls.proprietes.markAsDirty();
  }

  protected retirerAttendue(i: number): void {
    this.form.controls.proprietes.removeAt(i);
    this.form.controls.proprietes.markAsDirty();
  }

  protected async supprimer(f: FamilleArticle): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Supprimer cette famille ?`,
      message: $localize`La famille « ${f.nom}:nom: » sera supprimée.`,
      libelleConfirmer: $localize`Supprimer`,
      danger: true,
    });
    if (!ok || f.id === null) return;
    try {
      await this.service.supprimerFamille(f.id);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
