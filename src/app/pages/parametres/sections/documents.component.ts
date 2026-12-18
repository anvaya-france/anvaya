import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { versErreurApp } from "../../../core/commande";
import { choisirDossier } from "../../../core/dialogues";
import { ImpressionService } from "../../../core/impression/impression.service";
import { ReglagesImpression } from "../../../core/impression/impression.service";
import { ParametresDocuments } from "../../../core/parametres/parametres.model";
import { ParametresService } from "../../../core/parametres/parametres.service";
import { IconComponent } from "../../../shared/icon.component";
import { ChampComponent } from "../../../shared/ui/champ";
import { TexteMultilingueComponent } from "../../../shared/ui/texte-multilingue";
import { appliquerErreurServeur, effacerErreursServeur } from "../../../shared/ui/erreurs";
import { AvecModificationsNonEnregistrees } from "../../../shared/ui/garde-modifications";
import { BarreActionsComponent, SectionFormulaireComponent } from "../../../shared/ui/mise-en-page";
import { NotificationService } from "../../../shared/ui/notifications";

/** Préférences › Documents commerciaux : devis, acomptes, retenue de garantie, mentions, impression. */
@Component({
  selector: "app-param-documents",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, IconComponent, ChampComponent, TexteMultilingueComponent, SectionFormulaireComponent, BarreActionsComponent],
  template: `
    <form [formGroup]="form" (ngSubmit)="enregistrer()" novalidate class="space-y-8">
      <app-section-formulaire titre="Devis et acomptes" i18n-titre description="Valeurs proposées à la création d'un devis." i18n-description>
        <div class="card grid gap-5 p-6 sm:grid-cols-2">
          <app-champ libelle="Validité des devis (jours)" i18n-libelle>
            <input id="validiteDevisJours" type="number" min="1" max="365" class="input" formControlName="validiteDevisJours" />
          </app-champ>
          <app-champ libelle="Acompte demandé (%)" i18n-libelle>
            <input id="acomptePourcent" type="number" min="0" max="100" step="0.01" class="input" formControlName="acomptePourcent" />
          </app-champ>
          @if (vocabulaire().travaux) {
          <label class="flex cursor-pointer gap-3 rounded-lg border border-zinc-200 p-4 sm:col-span-2" data-documents="retenue">
            <input type="checkbox" class="mt-0.5 size-4 accent-brand-600" formControlName="retenueGarantieActive" />
            <span>
              <span class="block text-sm font-medium text-zinc-900" i18n>Retenue de garantie</span>
              <span class="block text-sm text-zinc-500" i18n>
                Proposer une retenue de garantie sur les factures de travaux (5 % au plus, loi du 16 juillet 1971).
              </span>
            </span>
          </label>
          @if (form.controls.retenueGarantieActive.value) {
            <app-champ libelle="Retenue de garantie (%)" i18n-libelle>
              <input id="retenueGarantiePourcent" type="number" min="0" max="5" step="0.01" class="input" formControlName="retenueGarantiePourcent" />
            </app-champ>
          }
          }
        </div>
      </app-section-formulaire>

      <app-section-formulaire titre="Mentions de paiement" i18n-titre description="Imprimées sur les factures, obligatoires entre professionnels." i18n-description>
        <div class="card grid gap-5 p-6">
          <app-champ libelle="Pénalités de retard" i18n-libelle requis aide="Au moins trois fois le taux d'intérêt légal." i18n-aide>
            <app-texte-multilingue table="parametres_documents" [ligneId]="1" champ="penalites_retard" [controle]="form.controls.penalitesRetard" multiligne [lignes]="2">
              <textarea id="penalitesRetard" rows="2" class="input resize-y" formControlName="penalitesRetard"></textarea>
            </app-texte-multilingue>
          </app-champ>
          <label class="flex items-center gap-2 text-sm text-zinc-700">
            <input type="checkbox" class="size-4 accent-brand-600" formControlName="indemniteRecouvrement" />
            <ng-container i18n="Le montant de 40 € est fixé par la loi française">Mentionner l'indemnité forfaitaire de 40 € pour frais de recouvrement (clients professionnels)</ng-container>
          </label>
          <app-champ libelle="Escompte pour paiement anticipé" i18n-libelle>
            <app-texte-multilingue table="parametres_documents" [ligneId]="1" champ="escompte" [controle]="form.controls.escompte">
              <input id="escompte" class="input" formControlName="escompte" />
            </app-texte-multilingue>
          </app-champ>
        </div>
      </app-section-formulaire>

      <app-section-formulaire titre="Textes des documents" i18n-titre description="Mentions libres en bas des devis et des factures." i18n-description>
        <div class="card grid gap-5 p-6">
          <app-champ libelle="Mentions des devis" i18n-libelle>
            <app-texte-multilingue table="parametres_documents" [ligneId]="1" champ="mentions_devis" [controle]="form.controls.mentionsDevis" multiligne>
              <textarea id="mentionsDevis" rows="3" class="input resize-y" formControlName="mentionsDevis"></textarea>
            </app-texte-multilingue>
          </app-champ>
          @if (vocabulaire().travaux) {
          <app-champ
            libelle="Gestion des déchets de chantier"
            i18n-libelle
            aide="Obligatoire sur les devis de travaux : modalités d'enlèvement et de tri, point de collecte, coût. Proposé sur chaque nouveau devis."
            i18n-aide
          >
            <app-texte-multilingue table="parametres_documents" [ligneId]="1" champ="mention_dechets" [controle]="form.controls.mentionDechets" multiligne>
              <textarea
                id="mentionDechets"
                rows="3"
                class="input resize-y"
                formControlName="mentionDechets"
                placeholder="Ex. Déchets triés sur le chantier et évacués par nos soins vers la déchèterie professionnelle de …, coût compris dans le prix."
                i18n-placeholder
                data-documents="dechets"
              ></textarea>
            </app-texte-multilingue>
            @if (texteMetier(); as m) {
              <p aide class="champ-aide" i18n="Aide, le bouton insère le texte type du métier de l'utilisateur">
                <button
                  type="button"
                  class="font-medium text-brand-700 underline underline-offset-2"
                  data-documents="texte-metier"
                  (click)="utiliserTexteMetier(m.dechets)"
                >
                  Texte type de mon métier
                </button>
                ({{ m.libelle // i18n(ph="metier") }}), à compléter du point de collecte.
              </p>
            }
          </app-champ>
          }
          <app-champ libelle="Mentions des factures" i18n-libelle>
            <app-texte-multilingue table="parametres_documents" [ligneId]="1" champ="mentions_facture" [controle]="form.controls.mentionsFacture" multiligne>
              <textarea id="mentionsFacture" rows="3" class="input resize-y" formControlName="mentionsFacture"></textarea>
            </app-texte-multilingue>
          </app-champ>
          <app-champ libelle="Conditions générales de vente" i18n-libelle>
            <app-texte-multilingue table="parametres_documents" [ligneId]="1" champ="conditions_generales" [controle]="form.controls.conditionsGenerales" multiligne [lignes]="6">
              <textarea id="conditionsGenerales" rows="6" class="input resize-y" formControlName="conditionsGenerales"></textarea>
            </app-texte-multilingue>
          </app-champ>
        </div>
      </app-section-formulaire>

      <app-section-formulaire
        titre="Achats"
        i18n-titre="Section des préférences des documents"
        description="Factures fournisseurs : quand proposer de mettre à jour le prix d'achat payé."
        i18n-description
      >
        <div class="card grid gap-5 p-6">
          <app-champ
            libelle="Écart de prix toléré (%)"
            i18n-libelle
            aide="Au-delà, une facture fournisseur enregistrée propose « Mettre à jour le prix d'achat » ; 0 : à la moindre différence."
            i18n-aide="Cite le bouton « Mettre à jour le prix d'achat » de la facture fournisseur"
          >
            <input id="tolerancePrixAchat" type="number" min="0" max="100" step="0.5" class="input w-32" formControlName="tolerancePrixAchat" />
          </app-champ>
        </div>
      </app-section-formulaire>

      <app-section-formulaire
        titre="Impression"
        i18n-titre
        description="PDF des documents : dossier où ils sont copiés, conditions générales imprimées, coordonnées bancaires."
        i18n-description
      >
        <div class="card grid gap-5 p-6">
          <app-champ
            libelle="Dossier des documents"
            i18n-libelle
            aide="Les PDF émis ou finalisés y sont copiés, rangés par type et par année (Factures\\2026…)."
            i18n-aide="« Factures\\2026 » est un exemple de sous-dossier"
          >
            <div class="flex flex-wrap gap-2">
              <input id="dossierImpression" class="input min-w-64 flex-1" [value]="dossierAffiche()" readonly />
              <button type="button" class="btn btn-secondary" data-impression="choisir" (click)="choisirDossierImpression()">
                <app-icon name="folder" class="size-4" />
                <ng-container i18n="Bouton, choisit un dossier">Choisir…</ng-container>
              </button>
              @if (form.controls.dossier.value) {
                <button type="button" class="btn btn-secondary" data-impression="defaut" (click)="dossierParDefaut()" i18n="Bouton, revient au dossier par défaut">Par défaut</button>
              }
            </div>
          </app-champ>
          <label class="flex items-center gap-2 text-sm text-zinc-700">
            <input type="checkbox" class="size-4 accent-brand-600" formControlName="copieAutomatique" />
            <ng-container i18n="avoir (document)|">Copier automatiquement les factures et avoirs émis, et les devis finalisés, dans ce dossier</ng-container>
          </label>
          <fieldset>
            <legend class="label" i18n="Suivi des cases « les devis », « les commandes », « les factures »">Conditions générales de vente imprimées sur</legend>
            <div class="mt-1 flex flex-wrap gap-5 text-sm text-zinc-700">
              <label class="flex items-center gap-2"><input type="checkbox" class="size-4 accent-brand-600" formControlName="cgvDevis" /> <ng-container i18n="Case à cocher après « Conditions générales de vente imprimées sur »">les devis</ng-container></label>
              <label class="flex items-center gap-2"><input type="checkbox" class="size-4 accent-brand-600" formControlName="cgvCommande" /> <ng-container i18n="Case à cocher après « Conditions générales de vente imprimées sur »">les commandes</ng-container></label>
              <label class="flex items-center gap-2"><input type="checkbox" class="size-4 accent-brand-600" formControlName="cgvFacture" /> <ng-container i18n="Case à cocher après « Conditions générales de vente imprimées sur »">les factures</ng-container></label>
            </div>
          </fieldset>
          <label class="flex items-center gap-2 text-sm text-zinc-700">
            <input type="checkbox" class="size-4 accent-brand-600" formControlName="ribSurFactures" />
            <ng-container i18n>Imprimer les coordonnées bancaires (banque par défaut) sur les factures</ng-container>
          </label>
          <label class="flex items-center gap-2 text-sm text-zinc-700">
            <input type="checkbox" class="size-4 accent-brand-600" formControlName="dessinConfigures" data-parametre="dessin-configures" />
            <ng-container i18n>Imprimer le dessin ou la photo des produits configurés sous leur ligne, sur les devis et les commandes</ng-container>
          </label>
        </div>
      </app-section-formulaire>

      <app-barre-actions>
        <button type="submit" class="btn btn-primary">
          <app-icon name="check" class="size-4" />
          <ng-container i18n>Enregistrer</ng-container>
        </button>
      </app-barre-actions>
    </form>
  `,
})
export class DocumentsComponent implements AvecModificationsNonEnregistrees {
  private readonly service = inject(ParametresService);
  /** Retenue de garantie et déchets : travaux du bâtiment seulement (étape G2). */
  protected readonly vocabulaire = this.service.vocabulaire;
  private readonly impression = inject(ImpressionService);
  private readonly notifications = inject(NotificationService);
  private readonly lus = signal<ParametresDocuments | null>(null);
  private readonly dossierDefaut = signal("");

  protected readonly form = new FormGroup({
    validiteDevisJours: new FormControl(30, { nonNullable: true, validators: [Validators.min(1), Validators.max(365)] }),
    acomptePourcent: new FormControl(30, { nonNullable: true, validators: [Validators.min(0), Validators.max(100)] }),
    retenueGarantieActive: new FormControl(false, { nonNullable: true }),
    retenueGarantiePourcent: new FormControl(5, { nonNullable: true, validators: [Validators.min(0), Validators.max(5)] }),
    penalitesRetard: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    indemniteRecouvrement: new FormControl(true, { nonNullable: true }),
    escompte: new FormControl("", { nonNullable: true }),
    mentionsDevis: new FormControl("", { nonNullable: true }),
    mentionDechets: new FormControl("", { nonNullable: true }),
    mentionsFacture: new FormControl("", { nonNullable: true }),
    conditionsGenerales: new FormControl("", { nonNullable: true }),
    cgvDevis: new FormControl(true, { nonNullable: true }),
    cgvCommande: new FormControl(false, { nonNullable: true }),
    cgvFacture: new FormControl(false, { nonNullable: true }),
    ribSurFactures: new FormControl(true, { nonNullable: true }),
    dessinConfigures: new FormControl(true, { nonNullable: true }),
    tolerancePrixAchat: new FormControl(0, { nonNullable: true, validators: [Validators.min(0), Validators.max(100)] }),
    dossier: new FormControl("", { nonNullable: true }),
    copieAutomatique: new FormControl(true, { nonNullable: true }),
  });

  private readonly dossierChoisi = toSignal(this.form.controls.dossier.valueChanges, { initialValue: "" });
  protected readonly dossierAffiche = computed(() => this.dossierChoisi() || $localize`:Dossier des documents par défaut:${this.dossierDefaut()}:dossier: (par défaut)`);

  /** Métier principal (étape G3) : son texte type de gestion des déchets. */
  protected readonly texteMetier = computed(() => this.service.metiers().find((m) => m.code === this.service.metier()) ?? null);

  constructor() {
    void this.charger();
    void this.service.chargerMetiers();
  }

  protected utiliserTexteMetier(texte: string): void {
    this.form.controls.mentionDechets.setValue(texte);
    this.form.controls.mentionDechets.markAsDirty();
  }

  modificationsNonEnregistrees(): boolean {
    return this.form.dirty;
  }

  private remplir(p: ParametresDocuments, i: ReglagesImpression): void {
    this.lus.set(p);
    this.dossierDefaut.set(i.dossierDefaut);
    this.form.reset({
      ...p,
      acomptePourcent: p.acomptePourcent / 100,
      retenueGarantiePourcent: p.retenueGarantiePourcent / 100,
      tolerancePrixAchat: p.tolerancePrixAchat / 100,
      dossier: i.dossier ?? "",
      copieAutomatique: i.copieAutomatique,
    });
  }

  private async charger(): Promise<void> {
    if (this.service.disponible) this.remplir(await this.service.lireDocuments(), await this.impression.reglages());
  }

  protected async choisirDossierImpression(): Promise<void> {
    const dossier = await choisirDossier($localize`:Titre de la fenêtre de choix du dossier:Dossier des documents`);
    if (dossier) {
      this.form.controls.dossier.setValue(dossier);
      this.form.markAsDirty();
    }
  }

  protected dossierParDefaut(): void {
    this.form.controls.dossier.setValue("");
    this.form.markAsDirty();
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    const lus = this.lus();
    effacerErreursServeur(this.form);
    if (this.form.invalid || !lus) return;
    const { dossier, copieAutomatique, ...v } = this.form.getRawValue();
    try {
      const documents = await this.service.enregistrerDocuments({
        ...lus,
        ...v,
        acomptePourcent: Math.round(v.acomptePourcent * 100),
        retenueGarantiePourcent: Math.round(v.retenueGarantiePourcent * 100),
        tolerancePrixAchat: Math.round(v.tolerancePrixAchat * 100),
      });
      const impression = await this.impression.enregistrerReglages({ dossier: dossier || null, dossierDefaut: this.dossierDefaut(), copieAutomatique });
      this.remplir(documents, impression);
      this.notifications.succes($localize`Réglages des documents enregistrés.`);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }
}
