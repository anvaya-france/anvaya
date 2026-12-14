import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { DECIMALES, depuisUnites, versUnites } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { CATEGORIES_TVA, MOTIFS_EXONERATION } from "../../core/parametres/parametres.model";
import { ParametresService } from "../../core/parametres/parametres.service";
import { ReferentielsService } from "../../core/tiers/referentiels.service";
import { CategorieComptable } from "../../core/tiers/tiers.model";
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

/**
 * Comptabilité › Paramétrage › Catégories comptables : régimes de TVA particuliers (autoliquidation,
 * Union européenne, export) et comptes de vente / d'achat propres à certains tiers.
 */
@Component({
  selector: "app-categories-comptables",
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
      title="Catégories comptables"
      subtitle="Attribuées à un client ou un fournisseur, elles imposent un régime de TVA et, si besoin, des comptes de vente ou d'achat."
    >
      <button type="button" class="btn btn-primary" data-categorie="nouvelle" (click)="nouvelle()">
        <app-icon name="plus" class="size-4" />
        Nouvelle catégorie
      </button>
    </app-page-header>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-categorie="formulaire">
        <app-champ class="sm:col-span-6" libelle="Nom" requis>
          <input id="categorie-nom" class="input" formControlName="nom" placeholder="Ex. Export hors UE" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="TVA sur les ventes" aide="Vide : taux habituels de chaque ligne.">
          <select id="categorie-taux-vente" class="input" formControlName="tauxTvaVenteId">
            <option [ngValue]="null">Taux habituels</option>
            @for (t of parametres.tauxActifs(); track t.id) {
              <option [ngValue]="t.id">{{ t.libelle }}</option>
            }
          </select>
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="TVA sur les achats">
          <select id="categorie-taux-achat" class="input" formControlName="tauxTvaAchatId">
            <option [ngValue]="null">Taux habituels</option>
            @for (t of parametres.tauxActifs(); track t.id) {
              <option [ngValue]="t.id">{{ t.libelle }}</option>
            }
          </select>
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Compte de vente" aide="Vide : comptes habituels (classe 7).">
          <app-choix-compte formControlName="compteVente" racine="7" cle="categorie-compte-vente" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Compte d'achat" aide="Vide : comptes habituels (classe 6).">
          <app-choix-compte formControlName="compteAchat" cle="categorie-compte-achat" />
        </app-champ>
        <app-champ class="sm:col-span-6" libelle="Mention sur les documents" aide="Vide : mention du taux de TVA (ex. autoliquidation).">
          <input id="categorie-mention" class="input" formControlName="mention" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Catégorie (facture électronique)" aide="Avec un taux de vente imposé : précise l'export, l'intracommunautaire…">
          <select id="categorie-categorie-tva" class="input" formControlName="categorieTva">
            <option value="">Selon le taux</option>
            @for (c of categoriesTva; track c[0]) {
              <option [value]="c[0]">{{ c[0] }} - {{ c[1] }}</option>
            }
          </select>
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="TVA autoliquidée sur les achats (%)" aide="Fournisseurs de l'Union européenne ou sous-traitants : TVA due par vous, à ce taux.">
          <input id="categorie-taux-autoliquidation" class="input" formControlName="tauxAutoliquidation" inputmode="decimal" />
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Motif d'exonération" aide="Code VATEX (ex. VATEX-EU-IC).">
          <input id="categorie-motif" class="input uppercase" formControlName="codeExoneration" list="categorie-motifs" autocomplete="off" />
          <datalist id="categorie-motifs">
            @for (m of motifs; track m[0]) {
              <option [value]="m[0]">{{ m[1] }}</option>
            }
          </datalist>
        </app-champ>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-3">
          <input type="checkbox" class="size-4 accent-brand-600" formControlName="professionnelsSeulement" />
          Réservée aux clients professionnels
        </label>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-3">
          <input type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          Catégorie active
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary">Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)">Annuler</button>
        </div>
      </form>
    }

    <app-liste cle="categories-comptables" titreExport="Catégories comptables" [colonnes]="colonnes" [lignes]="service.categories()" [cleLigne]="cle">
      <ng-template appCellule="nom" let-k>
        <span class="font-medium text-zinc-900">{{ k.nom }}</span>
        @if (k.professionnelsSeulement) {
          <span class="ml-2 rounded-full bg-zinc-100 px-2 py-0.5 text-xs font-medium text-zinc-600">Professionnels</span>
        }
      </ng-template>
      <ng-template appActionsLigne let-k>
        <button type="button" class="btn-icon" [attr.aria-label]="'Actions pour ' + k.nom" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: k }">
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>
    </app-liste>

    <ng-template #menu let-k>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(k)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> Modifier
        </button>
        <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(k)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> Supprimer
        </button>
      </div>
    </ng-template>
  `,
})
export class CategoriesComptablesComponent {
  protected readonly service = inject(ReferentielsService);
  protected readonly parametres = inject(ParametresService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  private readonly libelleTaux = (id: number | null) =>
    id === null ? null : (this.parametres.tauxTva().find((t) => t.id === id)?.libelle ?? null);

  protected readonly cle = (k: CategorieComptable) => k.id ?? 0;
  protected readonly colonnes: ColonneListe<CategorieComptable>[] = [
    { id: "nom", libelle: "Catégorie", valeur: (k) => k.nom, masquable: false },
    { id: "tauxVente", libelle: "TVA ventes", valeur: (k) => this.libelleTaux(k.tauxTvaVenteId) ?? "Habituelle" },
    { id: "compteVente", libelle: "Compte de vente", valeur: (k) => k.compteVente, visible: false },
    { id: "mention", libelle: "Mention", valeur: (k) => k.mention },
    { id: "categorieTva", libelle: "Facture électronique", valeur: (k) => (k.categorieTva ? `${k.categorieTva} - ${CATEGORIES_TVA[k.categorieTva] ?? ""}` : "Selon le taux") },
    { id: "actif", libelle: "Statut", type: "statut", valeur: (k) => (k.actif ? "Active" : "Inactive") },
  ];

  protected readonly categoriesTva = Object.entries(CATEGORIES_TVA);
  protected readonly motifs = MOTIFS_EXONERATION;
  protected readonly edition = signal(false);
  private enCours: CategorieComptable | null = null;
  protected readonly form = new FormGroup({
    nom: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    tauxTvaVenteId: new FormControl<number | null>(null),
    tauxTvaAchatId: new FormControl<number | null>(null),
    compteVente: new FormControl<string | null>(null),
    compteAchat: new FormControl<string | null>(null),
    mention: new FormControl("", { nonNullable: true }),
    professionnelsSeulement: new FormControl(false, { nonNullable: true }),
    categorieTva: new FormControl("", { nonNullable: true }),
    codeExoneration: new FormControl("", { nonNullable: true }),
    tauxAutoliquidation: new FormControl("20", { nonNullable: true, validators: [Validators.required] }),
    actif: new FormControl(true, { nonNullable: true }),
  });

  constructor() {
    if (this.service.disponible) {
      void this.service.chargerCategories();
      void this.parametres.chargerTaux();
    }
  }

  protected nouvelle(): void {
    this.enCours = null;
    this.form.reset({
      nom: "",
      tauxTvaVenteId: null,
      tauxTvaAchatId: null,
      compteVente: null,
      compteAchat: null,
      mention: "",
      professionnelsSeulement: false,
      categorieTva: "",
      codeExoneration: "",
      tauxAutoliquidation: "20",
      actif: true,
    });
    this.edition.set(true);
  }

  protected modifier(k: CategorieComptable): void {
    this.enCours = k;
    this.form.reset({
      nom: k.nom,
      tauxTvaVenteId: k.tauxTvaVenteId,
      tauxTvaAchatId: k.tauxTvaAchatId,
      compteVente: k.compteVente,
      compteAchat: k.compteAchat,
      mention: k.mention ?? "",
      professionnelsSeulement: k.professionnelsSeulement,
      categorieTva: k.categorieTva ?? "",
      codeExoneration: k.codeExoneration ?? "",
      tauxAutoliquidation: depuisUnites(k.tauxAutoliquidation, DECIMALES.pourcentage),
      actif: k.actif,
    });
    this.edition.set(true);
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const v = this.form.getRawValue();
    try {
      await this.service.enregistrerCategorie({
        id: this.enCours?.id ?? null,
        nom: v.nom.trim(),
        tauxTvaVenteId: v.tauxTvaVenteId,
        tauxTvaAchatId: v.tauxTvaAchatId,
        compteVente: v.compteVente?.trim() || null,
        compteAchat: v.compteAchat?.trim() || null,
        mention: v.mention.trim() || null,
        professionnelsSeulement: v.professionnelsSeulement,
        categorieTva: v.categorieTva || null,
        codeExoneration: v.codeExoneration.trim() || null,
        tauxAutoliquidation: versUnites(v.tauxAutoliquidation, DECIMALES.pourcentage) ?? 2000,
        actif: v.actif,
        ordre: this.enCours?.ordre ?? 0,
        utilise: false,
      });
      this.edition.set(false);
      this.notifications.succes(`Catégorie « ${v.nom} » enregistrée.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async supprimer(k: CategorieComptable): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: "Supprimer cette catégorie ?",
      message: `La catégorie « ${k.nom} » sera supprimée.`,
      libelleConfirmer: "Supprimer",
      danger: true,
    });
    if (!ok || k.id === null) return;
    try {
      await this.service.supprimerCategorie(k.id);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
