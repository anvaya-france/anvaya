import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormArray, FormControl, FormGroup, ReactiveFormsModule } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";

import { DocumentAchat, INFO_TYPE_ACHAT, LIBELLES_LIEU_LIVRAISON, LieuLivraison, TypeAchat, texteSuiviAchat } from "../../core/achats/achats.model";
import { AchatsService } from "../../core/achats/achats.service";
import { versGroupesAchat, versSaisieLignesAchat } from "../../core/achats/lignes-achat";
import { DECIMALES, depuisUnites } from "../../core/calcul/calcul";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { versErreurApp } from "../../core/commande";
import { FournisseurDetail } from "../../core/fournisseurs/fournisseur.model";
import { FournisseursService } from "../../core/fournisseurs/fournisseurs.service";
import { LANGUES, LangueDocument } from "../../core/i18n/langue";
import { ParametresService } from "../../core/parametres/parametres.service";
import { GrilleLignesComponent, IndicationLigne } from "../../shared/grille-lignes/grille-lignes.component";
import { GroupeLigne, OptionTva, TvaLigne } from "../../shared/grille-lignes/lignes";
import { ArticleResume } from "../../core/catalogue/catalogue.model";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { AvecModificationsNonEnregistrees } from "../../shared/ui/garde-modifications";
import { NotificationService } from "../../shared/ui/notifications";

const aujourdHui = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Création et modification d'une demande de prix, d'une commande fournisseur (7A) ou d'une
 *  réception (7B : date de réception, n° du bon de livraison, ce qui est vraiment arrivé). */
@Component({
  selector: "app-editeur-achat",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, RouterLink, IconComponent, PageHeaderComponent, GrilleLignesComponent],
  template: `
    <app-page-header [title]="titre()" [subtitle]="info.libelle">
      <a [routerLink]="retour()" class="btn btn-secondary" i18n="bouton annuler|Quitte l'éditeur sans enregistrer">Annuler</a>
      <button type="button" class="btn btn-primary" data-achat="enregistrer" [disabled]="envoi()" (click)="enregistrer()">
        <app-icon name="check" class="size-4" />
        <ng-container i18n="Bouton">Enregistrer</ng-container>
      </button>
    </app-page-header>

    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-rose-200 bg-rose-50 p-4 text-sm text-rose-800" role="alert" data-achat="erreur">{{ message }}</div>
    }

    <form [formGroup]="form" class="space-y-6" (ngSubmit)="enregistrer()">
      <section class="card grid gap-4 p-5 sm:grid-cols-6">
        <label class="block sm:col-span-3">
          <span class="label" i18n>Fournisseur</span>
          <select id="fournisseur" class="input" formControlName="fournisseurId" (change)="fournisseurChange()" data-achat="fournisseur">
            <option [ngValue]="null" disabled i18n="Liste déroulante sans choix">Choisir…</option>
            @for (f of fournisseursActifs(); track f.id) {
              <option [ngValue]="f.id">{{ f.raisonSociale }}</option>
            }
          </select>
        </label>
        <label class="block sm:col-span-3">
          <span class="label" i18n>Contact</span>
          <select id="contact" class="input" formControlName="contactId">
            <option [ngValue]="null" i18n>Contact principal</option>
            @for (c of contacts(); track c.id) {
              <option [ngValue]="c.id">{{ c.nom }}</option>
            }
          </select>
        </label>
        <label class="block sm:col-span-2">
          @if (reception) {
            <span class="label" i18n>Date de réception</span>
          } @else {
            <span class="label" i18n>Date</span>
          }
          <input id="date" type="date" class="input" formControlName="date" />
        </label>
        @if (!reception) {
          <label class="block sm:col-span-2">
            <span class="label" i18n>Livraison souhaitée le</span>
            <input id="dateLivraison" type="date" class="input" formControlName="dateLivraison" />
          </label>
        }
        <label class="block sm:col-span-2">
          @if (reception) {
            <span class="label" i18n>N° du bon de livraison du fournisseur</span>
          } @else {
            <span class="label" i18n="Référence donnée par le fournisseur">Votre référence (devis du fournisseur…)</span>
          }
          <input id="referenceFournisseur" class="input" formControlName="referenceFournisseur" />
        </label>
        @if (!reception && langueVisible()) {
          <label class="block sm:col-span-2">
            <span class="label" i18n>Langue du document</span>
            <select id="langue" class="input" formControlName="langue" data-achat="langue">
              @for (l of langues; track l.code) {
                <option [ngValue]="l.code">{{ l.nom }}</option>
              }
            </select>
          </label>
        }
        <label class="block sm:col-span-6">
          <span class="label" i18n="Objet d'un document">Objet</span>
          <input id="objet" class="input" formControlName="objet" />
        </label>
        @if (!reception) {
          <fieldset class="sm:col-span-6">
            <legend class="label" i18n>Livraison</legend>
            <div class="flex flex-wrap gap-4 text-sm">
              @for (l of lieux; track l[0]) {
                <label class="flex items-center gap-2">
                  <input type="radio" formControlName="lieuLivraison" [value]="l[0]" [attr.data-lieu]="l[0]" />
                  {{ l[1] }}
                </label>
              }
            </div>
            @if (form.controls.lieuLivraison.value !== "entreprise") {
              <textarea id="adresseLivraison" class="input mt-2" rows="3" formControlName="adresseLivraison" placeholder="Nom, rue, code postal et ville" i18n-placeholder></textarea>
            }
          </fieldset>
        }
      </section>
      @if (reception && fournisseurFige()) {
        <p class="-mt-3 text-sm text-zinc-500" data-achat="aide-reception" i18n>
          Indiquez ce qui est vraiment arrivé : changez les quantités, retirez une ligne si rien n'est venu. Recevoir plus que commandé se confirme à la validation.
        </p>
      }

      <section class="card p-5">
        <app-grille-lignes
          [lignes]="form.controls.lignes"
          [optionsTva]="optionsTva()"
          [tvaParDefaut]="tvaParDefaut()"
          [articles]="catalogue.articles()"
          [fournisseurs]="false"
          [indications]="indications()"
          (articleChoisi)="articleChoisi($event)"
        />
      </section>

      <section class="card grid gap-4 p-5 sm:grid-cols-2">
        <label class="block">
          <span class="label" i18n>Notes imprimées</span>
          <textarea id="notes" class="input" rows="3" formControlName="notes"></textarea>
        </label>
        <label class="block">
          <span class="label" i18n>Notes internes</span>
          <textarea id="notesInternes" class="input" rows="3" formControlName="notesInternes"></textarea>
        </label>
      </section>
    </form>
  `,
})
export class EditeurAchatComponent implements AvecModificationsNonEnregistrees {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly service = inject(AchatsService);
  private readonly fournisseurs = inject(FournisseursService);
  private readonly parametres = inject(ParametresService);
  private readonly notifications = inject(NotificationService);
  protected readonly catalogue = inject(CatalogueService);

  protected readonly type = this.route.snapshot.data["type"] as TypeAchat;
  protected readonly info = INFO_TYPE_ACHAT[this.type];
  protected readonly reception = this.type === "bon_reception";
  private readonly id = Number(this.route.snapshot.paramMap.get("id")) || null;
  protected readonly lieux = Object.entries(LIBELLES_LIEU_LIVRAISON) as [LieuLivraison, string][];
  protected readonly envoi = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly document = signal<DocumentAchat | null>(null);
  protected readonly fournisseur = signal<FournisseurDetail | null>(null);
  private enregistre = false;

  protected readonly form = new FormGroup({
    fournisseurId: new FormControl<number | null>(null),
    contactId: new FormControl<number | null>(null),
    date: new FormControl(aujourdHui(), { nonNullable: true }),
    dateLivraison: new FormControl("", { nonNullable: true }),
    referenceFournisseur: new FormControl("", { nonNullable: true }),
    objet: new FormControl("", { nonNullable: true }),
    lieuLivraison: new FormControl<LieuLivraison>("entreprise", { nonNullable: true }),
    adresseLivraison: new FormControl("", { nonNullable: true }),
    notes: new FormControl("", { nonNullable: true }),
    notesInternes: new FormControl("", { nonNullable: true }),
    /** Langue du document : celle du fournisseur, modifiable tant que le document l'est. */
    langue: new FormControl<LangueDocument>("fr", { nonNullable: true }),
    lignes: new FormArray<GroupeLigne>([]),
  });

  /** Langues des documents (sans la pseudo-langue de développement). */
  protected readonly langues = LANGUES;
  private readonly langue = toSignal(this.form.controls.langue.valueChanges, { initialValue: this.form.controls.langue.value });
  /** Le choix de la langue ne s'affiche que s'il sert : document ou fournisseur dans une autre langue que le français. */
  protected readonly langueVisible = computed(() => this.langue() !== "fr" || (this.fournisseur()?.langue ?? "fr") !== "fr");

  protected readonly titre = computed(() => {
    const d = this.document();
    return d ? $localize`:Titre de l'éditeur d'un document d'achat:Modifier ${d.numero ?? ""}:numero:` : this.info.nouveau;
  });
  protected readonly retour = computed(() => (this.id ? [this.info.route, this.id] : [this.info.route]));
  /** Réception issue d'une commande : le fournisseur est celui de la commande. */
  protected readonly fournisseurFige = computed(() => !!this.document()?.lignes.some((l) => l.lignePiloteId !== null));
  /** Réception : sous chaque ligne reçue de la commande, le commandé et ce qui est déjà reçu. */
  protected readonly indications = computed(() => {
    const d = this.document();
    const carte = new Map<number, IndicationLigne>();
    if (!d || d.type !== "bon_reception") return carte;
    for (const s of d.suivi) {
      const ligne = d.lignes.find((l) => l.id === s.ligneId);
      if (ligne) carte.set(s.ligneId, { texte: texteSuiviAchat(s, ligne.quantite, true, d.etat === "valide"), articleFige: true, suppressionInterdite: false });
    }
    return carte;
  });
  protected readonly fournisseursActifs = computed(() => this.fournisseurs.fournisseurs().filter((f) => !f.archive || f.id === this.document()?.fournisseurId));
  protected readonly contacts = computed(() =>
    (this.fournisseur()?.contacts ?? [])
      .filter((c) => c.id !== null)
      .map((c) => ({ id: c.id as number, nom: [c.civilite, c.prenom, c.nom].filter(Boolean).join(" ") })),
  );
  protected readonly optionsTva = computed<OptionTva[]>(() => {
    const utilises = new Set(this.document()?.lignes.map((l) => l.tauxTvaId) ?? []);
    return this.parametres
      .tauxTva()
      .filter((t) => t.actif || utilises.has(t.id))
      .map((t) => ({ id: t.id, taux: t.taux, libelle: t.libelleAffiche || t.libelle }));
  });
  protected readonly tvaParDefaut = computed<TvaLigne>(() => {
    const d = this.parametres.tauxTva().find((t) => t.parDefaut);
    return d ? { id: d.id, taux: d.taux } : { id: null, taux: 2000 };
  });

  constructor() {
    void this.charger();
  }

  modificationsNonEnregistrees(): boolean {
    return this.form.dirty && !this.enregistre;
  }

  private async charger(): Promise<void> {
    try {
      await Promise.all([this.fournisseurs.charger(false), this.parametres.chargerTaux(), this.catalogue.charger()]);
      if (this.id) {
        const d = await this.service.lire(this.id);
        this.document.set(d);
        this.form.patchValue({
          fournisseurId: d.fournisseurId,
          contactId: d.contactId,
          date: d.date,
          dateLivraison: d.dateLivraison ?? "",
          referenceFournisseur: d.referenceFournisseur ?? "",
          objet: d.objet ?? "",
          lieuLivraison: d.lieuLivraison,
          adresseLivraison: d.lieuLivraison === "entreprise" ? "" : (d.adresseLivraison ?? ""),
          notes: d.notes ?? "",
          notesInternes: d.notesInternes ?? "",
          langue: d.langue,
        });
        const tva = (id: number | null, taux: number): TvaLigne => ({ id, taux });
        for (const g of versGroupesAchat(d.lignes, (l) => tva(l.tauxTvaId, l.tauxTva))) this.form.controls.lignes.push(g);
        if (this.fournisseurFige()) this.form.controls.fournisseurId.disable();
        await this.chargerFournisseur(d.fournisseurId);
      } else {
        const fournisseur = Number(this.route.snapshot.queryParamMap.get("fournisseur")) || null;
        if (fournisseur) {
          this.form.controls.fournisseurId.setValue(fournisseur);
          await this.chargerFournisseur(fournisseur);
          this.form.controls.langue.setValue(this.fournisseur()?.langue ?? "fr");
        }
      }
      this.form.markAsPristine();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  private async chargerFournisseur(id: number | null): Promise<void> {
    this.fournisseur.set(id ? await this.fournisseurs.lire(id) : null);
  }

  protected async fournisseurChange(): Promise<void> {
    this.form.controls.contactId.setValue(null);
    try {
      await this.chargerFournisseur(this.form.controls.fournisseurId.value);
      // Un autre fournisseur : sa langue est proposée.
      this.form.controls.langue.setValue(this.fournisseur()?.langue ?? "fr");
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  /** Article choisi : la référence, le prix, la remise et le conditionnement de ce fournisseur ; le taux d'achat. */
  protected async articleChoisi(evenement: { index: number; article: ArticleResume }): Promise<void> {
    const ligne = this.form.controls.lignes.at(evenement.index);
    try {
      const p = await this.service.preparerLigne(this.form.controls.fournisseurId.value, evenement.article.id);
      if (ligne.controls.meta.value.articleId !== evenement.article.id || !this.form.controls.lignes.controls.includes(ligne)) return;
      ligne.patchValue({
        code: p.code ?? "",
        description: p.description ?? "",
        unite: p.unite ?? "",
        prixUnitaire: depuisUnites(p.prixUnitaire, DECIMALES.prix),
        remise: p.remise ? depuisUnites(p.remise, DECIMALES.pourcentage) : "",
        tva: { id: p.tauxTvaId, taux: p.tauxTva },
        meta: { ...ligne.controls.meta.value, nature: p.nature, coutUnitaire: null },
      });
      if (p.conditionnement) this.notifications.info($localize`:Conditionnement de l'article chez le fournisseur:${p.designation}:designation: : vendu par ${depuisUnites(p.conditionnement, DECIMALES.quantite)}:quantite: ${p.unite ?? ""}:unite:.`);
      else if (!p.prixDuFournisseur && this.form.controls.fournisseurId.value) this.notifications.info($localize`${p.designation}:designation: : pas de prix connu chez ce fournisseur, prix d'achat de l'article repris.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async enregistrer(): Promise<void> {
    if (this.form.controls.lignes.invalid) {
      this.erreur.set($localize`Des lignes sont invalides : vérifiez les quantités, prix et remises.`);
      return;
    }
    const v = this.form.getRawValue();
    const texte = (t: string) => (t.trim() ? t.trim() : null);
    const saisie = {
      type: this.type,
      fournisseurId: v.fournisseurId,
      date: v.date,
      contactId: v.contactId,
      objet: texte(v.objet),
      referenceFournisseur: texte(v.referenceFournisseur),
      dateLivraison: texte(v.dateLivraison),
      lieuLivraison: v.lieuLivraison,
      adresseLivraison: v.lieuLivraison === "entreprise" ? null : texte(v.adresseLivraison),
      introduction: this.document()?.introduction ?? null,
      notes: texte(v.notes),
      notesInternes: texte(v.notesInternes),
      documentVenteId: this.document()?.documentVenteId ?? null,
      langue: v.langue,
      lignes: versSaisieLignesAchat(this.form.controls.lignes.getRawValue()),
    };
    this.envoi.set(true);
    try {
      const d = this.id ? await this.service.modifier(this.id, saisie) : await this.service.creer(saisie);
      this.enregistre = true;
      this.notifications.succes(this.info.textes.enregistre(d.numero ?? ""));
      await this.router.navigate([this.info.route, d.id]);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
