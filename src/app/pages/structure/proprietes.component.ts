import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormArray, FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { LIBELLES_TYPE_DONNEE, Propriete, TypeDonnee } from "../../core/catalogue/catalogue.model";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { libelleValeur } from "../../core/catalogue/donnees-article";
import { versErreurApp } from "../../core/commande";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ChampComponent } from "../../shared/ui/champ";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { NotificationService } from "../../shared/ui/notifications";
import { versDecimaleLocale, versPointDecimal } from "../../core/i18n/nombres";

type ValeurForm = FormGroup<{ id: FormControl<number | null>; code: FormControl<string>; libelle: FormControl<string>; articles: FormControl<number> }>;

function creerValeur(v: { id: number | null; code: string | null; libelle: string; articles: number } = { id: null, code: null, libelle: "", articles: 0 }): ValeurForm {
  return new FormGroup({
    id: new FormControl<number | null>(v.id),
    code: new FormControl(v.code ?? "", { nonNullable: true }),
    libelle: new FormControl(v.libelle, { nonNullable: true }),
    articles: new FormControl(v.articles, { nonNullable: true }),
  });
}

const reel = (t: string): number | null => {
  const v = versPointDecimal(t.trim().replace(/\s/g, ""));
  return v === "" || Number.isNaN(Number(v)) ? null : Number(v);
};

/** Bibliothèque › Référentiel › Propriétés des articles : essence, classe d'emploi, poids… (étape C4a). */
@Component({
  selector: "app-proprietes",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, CdkMenu, CdkMenuItem, CdkMenuTrigger, IconComponent, ListeComponent, ActionsLigneDirective, PageHeaderComponent, ChampComponent],
  template: `
    <app-page-header
      title="Propriétés des articles"
      i18n-title="Titre de la page"
      subtitle="Caractéristiques des articles (essence, classe d'emploi, poids…) : attendues par les familles, filtrables dans la Bibliothèque, lues dans les formules (article.essence)."
      i18n-subtitle="Sous-titre de la page. article.essence est une variable de formule, à garder"
    >
      <button type="button" class="btn btn-primary" data-propriete="nouvelle" (click)="nouvelle()" [disabled]="!catalogue.disponible">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n="Bouton, propriété d'article">Nouvelle propriété</ng-container>
      </button>
    </app-page-header>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-propriete="formulaire">
        <app-champ class="sm:col-span-3" libelle="Nom" i18n-libelle="Nom d'une propriété d'article" requis>
          <input id="prop-nom" class="input" formControlName="nom" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Code" i18n-libelle="Code d'une propriété d'article" [aide]="textes.aideCode(form.controls.code.value || 'code')">
          <input id="prop-code" class="input font-mono" formControlName="code" autocomplete="off" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Groupe" i18n-libelle="Groupe de propriétés" aide="Regroupe les propriétés sur la fiche (Dimensions, Matériau…)." i18n-aide>
          <input id="prop-groupe" class="input" formControlName="groupe" list="prop-groupes" />
          <datalist id="prop-groupes">
            @for (g of groupes(); track g) {
              <option [value]="g"></option>
            }
          </datalist>
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Type" i18n-libelle="Type de donnée d'une propriété">
          <select id="prop-type" class="input" formControlName="typeDonnee">
            @for (t of types; track t[0]) {
              <option [value]="t[0]">{{ t[1] }}</option>
            }
          </select>
        </app-champ>
        @switch (type()) {
          @case ("nombre") {
            <app-champ class="sm:col-span-2" libelle="Unité" i18n-libelle>
              <select id="prop-unite" class="input" formControlName="uniteId">
                <option [ngValue]="null">-</option>
                @for (u of catalogue.unitesActives(); track u.id) {
                  <option [ngValue]="u.id">{{ u.code }} - {{ u.libelle }}</option>
                }
              </select>
            </app-champ>
            <app-champ class="sm:col-span-2" libelle="Minimum" i18n-libelle>
              <input id="prop-min" class="input text-right" formControlName="valeurMin" inputmode="decimal" />
            </app-champ>
            <app-champ class="sm:col-span-2" libelle="Maximum" i18n-libelle>
              <input id="prop-max" class="input text-right" formControlName="valeurMax" inputmode="decimal" />
            </app-champ>
          }
          @case ("texte") {
            <app-champ class="sm:col-span-2" libelle="Format attendu" i18n-libelle [aide]="textes.aideFormat">
              <input id="prop-format" class="input font-mono" formControlName="regexValidation" />
            </app-champ>
          }
        }
        <app-champ class="sm:col-span-2" libelle="Valeur par défaut" i18n-libelle [aide]="textes.aideDefaut(type())">
          <input id="prop-defaut" class="input" formControlName="valeurDefaut" />
        </app-champ>

        @if (type() === "liste") {
          <div class="space-y-2 sm:col-span-6" data-propriete="valeurs">
            <p class="label" i18n="Valeurs d'une propriété de type liste">Valeurs</p>
            <div formArrayName="valeurs" class="space-y-2">
              @for (v of form.controls.valeurs.controls; track v; let j = $index) {
                <div class="grid items-start gap-3 sm:grid-cols-12" [formGroupName]="j" [attr.data-valeur]="j">
                  <app-champ class="sm:col-span-6" libelle="Libellé" i18n-libelle>
                    <input [id]="'prop-valeur-' + j" class="input" formControlName="libelle" />
                  </app-champ>
                  <app-champ class="sm:col-span-3" libelle="Code" i18n-libelle="Code d'une valeur de liste" aide="Vide : construit." i18n-aide="accord avec « code »|">
                    <input [id]="'prop-valeur-code-' + j" class="input font-mono" formControlName="code" />
                  </app-champ>
                  <p class="mt-8 text-xs text-zinc-500 sm:col-span-2" i18n="Nombre d'articles qui ont cette valeur">{{ v.controls.articles.value // i18n(ph="nombre") }} article(s)</p>
                  <button type="button" class="btn-icon mt-7" [attr.aria-label]="textes.retirerValeur(j + 1)" (click)="retirerValeur(j)">
                    <app-icon name="trash" class="size-4" />
                  </button>
                </div>
              }
            </div>
            <button type="button" class="btn btn-secondary" data-propriete="ajouter-valeur" (click)="ajouterValeur()">
              <app-icon name="plus" class="size-4" />
              <ng-container i18n>Ajouter une valeur</ng-container>
            </button>
          </div>
        }

        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-3">
          <input id="prop-filtrable" type="checkbox" class="size-4 accent-brand-600" formControlName="filtrable" />
          <ng-container i18n="accord avec « propriété »|">Filtrable dans la Bibliothèque</ng-container>
        </label>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-3">
          <input id="prop-obligatoire" type="checkbox" class="size-4 accent-brand-600" formControlName="obligatoire" />
          <ng-container i18n="accord avec « propriété »|">Obligatoire dès qu'une famille l'attend</ng-container>
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary" i18n>Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)" i18n="bouton annuler|">Annuler</button>
        </div>
      </form>
    }

    @if (!catalogue.disponible) {
      <p class="card p-6 text-sm text-zinc-500" i18n>Les propriétés sont disponibles dans l'application de bureau.</p>
    } @else {
      <app-liste cle="proprietes" titreExport="Propriétés des articles"
        i18n-titreExport="Nom du fichier exporté" [colonnes]="colonnes" [lignes]="catalogue.proprietes()" [cleLigne]="cle">
        <ng-template appActionsLigne let-p>
          <button type="button" class="btn-icon" [attr.aria-label]="textes.actions(p.nom)" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: p }">
            <app-icon name="more-horizontal" class="size-5" />
          </button>
        </ng-template>
      </app-liste>
    }

    <ng-template #menu let-p>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(p)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> <ng-container i18n>Modifier</ng-container>
        </button>
        <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(p)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> <ng-container i18n>Supprimer</ng-container>
        </button>
      </div>
    </ng-template>
  `,
})
export class ProprietesComponent {
  protected readonly catalogue = inject(CatalogueService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly textes = {
    actions: (nom: string) => $localize`Actions pour ${nom}:nom:`,
    retirerValeur: (n: number) => $localize`:Valeur d'une propriété de type liste:Retirer la valeur ${n}:numero:`,
    aideCode: (code: string) =>
      $localize`:article.code est une variable de formule, à garder:Se lit dans les formules : article.${code}:code:. Vide : construit à partir du nom.`,
    aideFormat: $localize`:L'exemple est une expression régulière, à garder:Expression régulière, toute la valeur (ex. ${"[A-Z]{2}-[0-9]+"}:exemple:).`,
    aideDefaut: (type: TypeDonnee): string => {
      switch (type) {
        case "liste":
          return $localize`Le code d'une valeur de la liste.`;
        case "booleen":
          return $localize`:true et false sont des valeurs à garder telles quelles:true ou false.`;
        case "date":
          return $localize`:Format de date à saisir, année-mois-jour:aaaa-mm-jj.`;
        default:
          return $localize`:accord avec « valeur »|Valeur par défaut d'une propriété:Proposée sur un nouvel article.`;
      }
    },
  };
  protected readonly types = Object.entries(LIBELLES_TYPE_DONNEE) as [TypeDonnee, string][];
  protected readonly cle = (p: Propriete) => p.id ?? 0;
  protected readonly colonnes: ColonneListe<Propriete>[] = [
    { id: "nom", libelle: $localize`:Colonne:Propriété`, valeur: (p) => p.nom, masquable: false },
    { id: "code", libelle: $localize`:Colonne:Code`, valeur: (p) => p.code },
    { id: "groupe", libelle: $localize`:Colonne, groupe de propriétés:Groupe`, valeur: (p) => p.groupe },
    { id: "type", libelle: $localize`:Colonne:Type`, valeur: (p) => LIBELLES_TYPE_DONNEE[p.typeDonnee] + (p.unite ? ` (${p.unite})` : "") },
    { id: "valeurs", libelle: $localize`:Colonne, valeurs d'une propriété de type liste:Valeurs`, valeur: (p) => p.valeurs.map((v) => v.libelle).join(", ") || null },
    { id: "defaut", libelle: $localize`:accord avec « valeur »|Colonne, valeur par défaut:Par défaut`, valeur: (p) => libelleValeur(p, p.valeurDefaut) || null, visible: false },
    { id: "filtrable", libelle: $localize`:accord avec « propriété »|Colonne:Filtrable`, valeur: (p) => (p.filtrable ? $localize`Oui` : "") },
    { id: "obligatoire", libelle: $localize`:accord avec « propriété »|Colonne:Obligatoire`, valeur: (p) => (p.obligatoire ? $localize`Oui` : "") },
    { id: "articles", libelle: $localize`:Colonne, nombre d'articles:Articles`, type: "nombre", valeur: (p) => p.articles },
    { id: "familles", libelle: $localize`:Colonne, nombre de familles d'articles:Familles`, type: "nombre", valeur: (p) => p.familles },
  ];
  protected readonly groupes = computed(() => [...new Set(this.catalogue.proprietes().map((p) => p.groupe).filter((g): g is string => !!g))]);

  protected readonly edition = signal(false);
  private enCours: Propriete | null = null;
  protected readonly form = new FormGroup({
    nom: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    code: new FormControl("", { nonNullable: true }),
    groupe: new FormControl("", { nonNullable: true }),
    typeDonnee: new FormControl<TypeDonnee>("texte", { nonNullable: true }),
    uniteId: new FormControl<number | null>(null),
    valeurMin: new FormControl("", { nonNullable: true }),
    valeurMax: new FormControl("", { nonNullable: true }),
    regexValidation: new FormControl("", { nonNullable: true }),
    valeurDefaut: new FormControl("", { nonNullable: true }),
    filtrable: new FormControl(false, { nonNullable: true }),
    obligatoire: new FormControl(false, { nonNullable: true }),
    valeurs: new FormArray<ValeurForm>([]),
  });
  protected readonly type = toSignal(this.form.controls.typeDonnee.valueChanges, { initialValue: this.form.controls.typeDonnee.value });

  constructor() {
    if (this.catalogue.disponible) void this.catalogue.chargerReferentiels();
  }

  protected nouvelle(): void {
    this.enCours = null;
    this.form.controls.valeurs.clear();
    this.form.reset({ typeDonnee: "texte" });
    this.edition.set(true);
  }

  protected modifier(p: Propriete): void {
    this.enCours = p;
    this.form.controls.valeurs.clear();
    for (const v of p.valeurs) this.form.controls.valeurs.push(creerValeur(v));
    this.form.reset({
      nom: p.nom,
      code: p.code ?? "",
      groupe: p.groupe ?? "",
      typeDonnee: p.typeDonnee,
      uniteId: p.uniteId,
      valeurMin: p.valeurMin === null ? "" : versDecimaleLocale(String(p.valeurMin)),
      valeurMax: p.valeurMax === null ? "" : versDecimaleLocale(String(p.valeurMax)),
      regexValidation: p.regexValidation ?? "",
      valeurDefaut: p.valeurDefaut ?? "",
      filtrable: p.filtrable,
      obligatoire: p.obligatoire,
      valeurs: p.valeurs.map((v) => ({ id: v.id, code: v.code ?? "", libelle: v.libelle, articles: v.articles })),
    });
    this.edition.set(true);
  }

  protected ajouterValeur(): void {
    this.form.controls.valeurs.push(creerValeur());
    this.form.controls.valeurs.markAsDirty();
  }

  protected retirerValeur(j: number): void {
    this.form.controls.valeurs.removeAt(j);
    this.form.controls.valeurs.markAsDirty();
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const v = this.form.getRawValue();
    for (const [champ, texte] of [["valeurMin", v.valeurMin], ["valeurMax", v.valeurMax]] as const) {
      if (texte.trim() && reel(texte) === null) {
        this.form.controls[champ].setErrors({ serveur: $localize`Nombre invalide (ex. ${versDecimaleLocale("2.5")}:exemple:).` });
        return;
      }
    }
    try {
      await this.catalogue.enregistrerPropriete({
        id: this.enCours?.id ?? null,
        code: v.code.trim() || null,
        nom: v.nom.trim(),
        groupe: v.groupe.trim() || null,
        typeDonnee: v.typeDonnee,
        uniteId: v.typeDonnee === "nombre" ? v.uniteId : null,
        obligatoire: v.obligatoire,
        filtrable: v.filtrable,
        valeurMin: v.typeDonnee === "nombre" ? reel(v.valeurMin) : null,
        valeurMax: v.typeDonnee === "nombre" ? reel(v.valeurMax) : null,
        regexValidation: v.typeDonnee === "texte" ? v.regexValidation.trim() || null : null,
        valeurDefaut: v.valeurDefaut.trim() || null,
        ordre: this.enCours?.ordre ?? 0,
        valeurs: v.typeDonnee === "liste" ? v.valeurs.map((x) => ({ id: x.id, code: x.code.trim() || null, libelle: x.libelle, articles: 0 })) : [],
        unite: null,
        articles: 0,
        familles: 0,
      });
      this.edition.set(false);
      this.notifications.succes($localize`Propriété « ${v.nom.trim()}:nom: » enregistrée.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async supprimer(p: Propriete): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Supprimer la propriété « ${p.nom}:nom: » ?`,
      message: $localize`Les familles qui l'attendent ne la proposeront plus.`,
      libelleConfirmer: $localize`Supprimer`,
      danger: true,
    });
    if (!ok || p.id === null) return;
    try {
      await this.catalogue.supprimerPropriete(p.id);
      this.notifications.succes($localize`Propriété « ${p.nom}:nom: » supprimée.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
