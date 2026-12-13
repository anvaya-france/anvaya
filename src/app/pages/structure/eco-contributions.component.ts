import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { depuisUnites, versUnites } from "../../core/calcul/calcul";
import { EcoContribution, Filiere, LIBELLES_FILIERE } from "../../core/catalogue/catalogue.model";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { enEuros } from "../../core/catalogue/calcul-catalogue";
import { versErreurApp } from "../../core/commande";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ChampComponent } from "../../shared/ui/champ";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { NotificationService } from "../../shared/ui/notifications";

/**
 * Bibliothèque › Référentiel › Barème éco-contribution : montants HT par unité publiés par les éco-organismes
 * (Ecomaison, Valobat, ecosystem…), saisis une fois ; changer une ligne change tous les articles
 * qui l'utilisent (les documents déjà faits gardent leurs montants).
 */
@Component({
  selector: "app-eco-contributions",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, CdkMenu, CdkMenuItem, CdkMenuTrigger, IconComponent, ListeComponent, ActionsLigneDirective, PageHeaderComponent, ChampComponent],
  template: `
    <app-page-header
      title="Barème éco-contribution"
      subtitle="Montants HT par unité des filières ameublement, PMCB, DEEE… ; les articles choisissent une ligne du barème."
    >
      <button type="button" class="btn btn-primary" data-eco-bareme="nouvelle" (click)="nouvelle()" [disabled]="!catalogue.disponible">
        <app-icon name="plus" class="size-4" />
        Nouvelle ligne
      </button>
    </app-page-header>

    @if (edition()) {
      <form class="card mb-6 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrer()" novalidate data-eco-bareme="formulaire">
        <app-champ class="sm:col-span-3" libelle="Filière" requis>
          <select id="eco-filiere" class="input" formControlName="filiere">
            @for (f of filieres; track f[0]) {
              <option [value]="f[0]">{{ f[1] }}</option>
            }
          </select>
        </app-champ>
        <app-champ class="sm:col-span-3" libelle="Code de l'éco-organisme" requis>
          <input id="eco-code" class="input font-mono" formControlName="code" />
        </app-champ>
        <app-champ class="sm:col-span-4" libelle="Libellé" requis>
          <input id="eco-libelle" class="input" formControlName="libelle" />
        </app-champ>
        <app-champ class="sm:col-span-2" libelle="Montant HT par unité (€)" requis>
          <input id="eco-montant" class="input text-right" formControlName="montant" inputmode="decimal" />
        </app-champ>
        <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-6">
          <input type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
          Active (proposée sur les articles)
        </label>
        <div class="flex gap-2 sm:col-span-6">
          <button type="submit" class="btn btn-primary">Enregistrer</button>
          <button type="button" class="btn btn-secondary" (click)="edition.set(false)">Annuler</button>
        </div>
      </form>
    }

    @if (!catalogue.disponible) {
      <p class="card p-6 text-sm text-zinc-500">Le barème est disponible dans l'application de bureau.</p>
    } @else {
      <app-liste
        cle="eco-contributions"
        titreExport="Barème éco-contribution"
        [colonnes]="colonnes"
        [lignes]="catalogue.ecoContributions()"
        [cleLigne]="cle"
        [filtresRapides]="filtres"
      >
        <ng-template appActionsLigne let-l>
          <button type="button" class="btn-icon" [attr.aria-label]="'Actions pour ' + l.code" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: l }">
            <app-icon name="more-horizontal" class="size-5" />
          </button>
        </ng-template>
      </app-liste>
    }

    <ng-template #menu let-l>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(l)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> Modifier
        </button>
        <button cdkMenuItem class="menu-item" data-action="basculer" (cdkMenuItemTriggered)="basculer(l)">
          <app-icon name="check-circle" class="size-4 text-zinc-400" /> {{ l.actif ? "Désactiver" : "Activer" }}
        </button>
        <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(l)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> Supprimer
        </button>
      </div>
    </ng-template>
  `,
})
export class EcoContributionsComponent {
  protected readonly catalogue = inject(CatalogueService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly filieres = Object.entries(LIBELLES_FILIERE) as [Filiere, string][];
  protected readonly cle = (l: EcoContribution) => l.id ?? 0;
  protected readonly colonnes: ColonneListe<EcoContribution>[] = [
    { id: "filiere", libelle: "Filière", valeur: (l) => LIBELLES_FILIERE[l.filiere] ?? l.filiere },
    { id: "code", libelle: "Code", valeur: (l) => l.code, masquable: false },
    { id: "libelle", libelle: "Libellé", valeur: (l) => l.libelle },
    { id: "montant", libelle: "Montant HT", type: "montant", decimales: 4, valeur: (l) => enEuros(l.montant) },
    { id: "articles", libelle: "Articles", type: "nombre", valeur: (l) => l.articles },
    { id: "actif", libelle: "Statut", type: "statut", valeur: (l) => (l.actif ? "Active" : "Inactive") },
  ];
  protected readonly filtres: FiltreRapide<EcoContribution>[] = [
    { id: "toutes", libelle: "Toutes", filtre: () => true },
    ...this.filieres.map(([f, libelle]) => ({ id: f, libelle: libelle.split(" (")[0], filtre: (l: EcoContribution) => l.filiere === f })),
  ];

  protected readonly edition = signal(false);
  private enCours: EcoContribution | null = null;
  protected readonly form = new FormGroup({
    filiere: new FormControl<Filiere>("ameublement", { nonNullable: true }),
    code: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    libelle: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    montant: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    actif: new FormControl(true, { nonNullable: true }),
  });

  constructor() {
    if (this.catalogue.disponible) void this.catalogue.chargerReferentiels();
  }

  protected nouvelle(): void {
    this.enCours = null;
    this.form.reset({ filiere: "ameublement", code: "", libelle: "", montant: "", actif: true });
    this.edition.set(true);
  }

  protected modifier(l: EcoContribution): void {
    this.enCours = l;
    this.form.reset({ filiere: l.filiere, code: l.code, libelle: l.libelle, montant: depuisUnites(l.montant, 4), actif: l.actif });
    this.edition.set(true);
  }

  private async sauver(l: EcoContribution, message: string): Promise<boolean> {
    try {
      await this.catalogue.enregistrerEco(l);
      this.notifications.succes(message);
      return true;
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
      return false;
    }
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const v = this.form.getRawValue();
    const montant = versUnites(v.montant, 4);
    if (montant === null) {
      this.form.controls.montant.setErrors({ serveur: "Montant invalide (ex. 0,50)." });
      return;
    }
    const l: EcoContribution = { id: this.enCours?.id ?? null, filiere: v.filiere, code: v.code.trim(), libelle: v.libelle.trim(), montant, actif: v.actif, ordre: 0, articles: 0 };
    if (await this.sauver(l, `Ligne « ${l.code} » enregistrée.`)) this.edition.set(false);
  }

  protected async basculer(l: EcoContribution): Promise<void> {
    await this.sauver({ ...l, actif: !l.actif }, `Ligne « ${l.code} » ${l.actif ? "désactivée" : "activée"}.`);
  }

  protected async supprimer(l: EcoContribution): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: `Supprimer la ligne « ${l.code} » ?`,
      message: "Elle ne sera plus proposée sur les articles.",
      libelleConfirmer: "Supprimer",
      danger: true,
    });
    if (!ok || l.id === null) return;
    try {
      await this.catalogue.supprimerEco(l.id);
      this.notifications.succes(`Ligne « ${l.code} » supprimée.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
