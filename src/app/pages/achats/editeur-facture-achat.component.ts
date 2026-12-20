import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormArray, FormControl, FormGroup, ReactiveFormsModule } from "@angular/forms";
import { DomSanitizer, SafeResourceUrl } from "@angular/platform-browser";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";

import { DocumentAchat, INFO_TYPE_ACHAT, SaisieLigneAchat, TypeAchat, pieceAffichee } from "../../core/achats/achats.model";
import { AchatsService } from "../../core/achats/achats.service";
import { versGroupesAchat, versSaisieLignesAchat } from "../../core/achats/lignes-achat";
import { DECIMALES, LigneCalcul, calculer, depuisUnites, euros, versUnites } from "../../core/calcul/calcul";
import { ArticleResume } from "../../core/catalogue/catalogue.model";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { versErreurApp } from "../../core/commande";
import { choisirFichierAOuvrir, nomFichier } from "../../core/dialogues";
import { FournisseurDetail } from "../../core/fournisseurs/fournisseur.model";
import { FournisseursService } from "../../core/fournisseurs/fournisseurs.service";
import { ImpressionService } from "../../core/impression/impression.service";
import { ParametresService } from "../../core/parametres/parametres.service";
import { GrilleLignesComponent, IndicationLigne } from "../../shared/grille-lignes/grille-lignes.component";
import { GroupeLigne, OptionTva, TvaLigne, versLignesCalcul } from "../../shared/grille-lignes/lignes";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { AvecModificationsNonEnregistrees } from "../../shared/ui/garde-modifications";
import { NotificationService } from "../../shared/ui/notifications";

const aujourdHui = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Une ligne de saisie rapide : un montant HT, un compte, un taux. */
type GroupeRapide = FormGroup<{
  id: FormControl<number | null>;
  designation: FormControl<string>;
  compte: FormControl<string>;
  tauxTvaId: FormControl<number | null>;
  montant: FormControl<string>;
}>;

const FILTRES_PIECE = [{ name: $localize`:Filtre de la fenêtre de choix du fichier:Facture (PDF ou image)`, extensions: ["pdf", "png", "jpg", "jpeg"] }];

/**
 * Saisie d'une facture ou d'un avoir fournisseur (étape 7C) : le numéro et les dates du
 * fournisseur, des lignes facultatives (reprises des réceptions ou saisies) et une saisie rapide
 * (un montant HT par compte et taux : carburant, téléphone, loyer) ; la facture du fournisseur
 * jointe s'affiche à côté.
 */
@Component({
  selector: "app-editeur-facture-achat",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, RouterLink, CurrencyPipe, IconComponent, PageHeaderComponent, GrilleLignesComponent],
  template: `
    <app-page-header [title]="titre()" [subtitle]="info.libelle">
      <a [routerLink]="retour()" class="btn btn-secondary" i18n="bouton annuler|Quitte l'éditeur sans enregistrer">Annuler</a>
      <button type="button" class="btn btn-primary" data-achat="enregistrer" [disabled]="envoi()" (click)="enregistrer()">
        <app-icon name="check" class="size-4" />
        <ng-container i18n>Enregistrer le brouillon</ng-container>
      </button>
    </app-page-header>

    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-rose-200 bg-rose-50 p-4 text-sm text-rose-800" role="alert" data-achat="erreur">{{ message }}</div>
    }

    <div class="grid gap-6 xl:grid-cols-5">
      <form [formGroup]="form" class="space-y-6 xl:col-span-3" (ngSubmit)="enregistrer()">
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
            @if (avoir) {
              <span class="label" i18n>N° de l'avoir du fournisseur</span>
            } @else {
              <span class="label" i18n>N° de la facture du fournisseur</span>
            }
            <input id="numeroFournisseur" class="input" formControlName="numeroFournisseur" autocomplete="off" />
          </label>
          <label class="block sm:col-span-2">
            @if (avoir) {
              <span class="label" i18n>Date de l'avoir</span>
            } @else {
              <span class="label" i18n>Date de la facture</span>
            }
            <input id="date" type="date" class="input" formControlName="date" (change)="dateChange()" />
          </label>
          <label class="block sm:col-span-2">
            <span class="label" i18n="accord avec « facture fournisseur »|Date de réception">Reçue le</span>
            <input id="dateReception" type="date" class="input" formControlName="dateReception" />
          </label>
          @if (!avoir) {
            <label class="block sm:col-span-2">
              <span class="label" i18n="échéance (date)|">Échéance</span>
              <input id="dateEcheance" type="date" class="input" formControlName="dateEcheance" (change)="echeanceManuelle = true" />
            </label>
          }
          <label class="block sm:col-span-6">
            <span class="label" i18n="Objet d'un document">Objet</span>
            <input id="objet" class="input" formControlName="objet" />
          </label>
        </section>

        <section class="card p-5">
          <h2 class="mb-3 text-sm font-medium text-zinc-900" i18n>Lignes <span class="font-normal text-zinc-500">(facultatives)</span></h2>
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

        <section class="card p-5" data-achat="saisie-rapide">
          <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
            <h2 class="text-sm font-medium text-zinc-900" i18n>Saisie rapide&nbsp;: <span class="font-normal text-zinc-500">un montant HT par compte et par taux</span></h2>
            <button type="button" class="btn btn-secondary" data-achat="ajouter-montant" (click)="ajouterRapide()">
              <app-icon name="plus" class="size-4" />
              <ng-container i18n>Ajouter un montant</ng-container>
            </button>
          </div>
          @if (form.controls.rapides.length) {
            <table class="w-full text-sm" formArrayName="rapides">
              <thead class="text-left text-xs text-zinc-500">
                <tr>
                  <th class="py-1 pr-2" i18n="Colonne">Libellé</th>
                  <th class="py-1 pr-2" i18n="Colonne, compte comptable">Compte</th>
                  <th class="py-1 pr-2" i18n="Colonne">TVA</th>
                  <th class="py-1 pr-2 text-right" i18n="Colonne">Montant HT (€)</th>
                  <th class="py-1"></th>
                </tr>
              </thead>
              <tbody>
                @for (r of form.controls.rapides.controls; track r; let i = $index) {
                  <tr [formGroupName]="i" [attr.data-rapide]="i">
                    <td class="py-1 pr-2"><input class="input" formControlName="designation" [attr.aria-label]="aria.libelle(i + 1)" placeholder="Carburant, téléphone…" i18n-placeholder /></td>
                    <td class="py-1 pr-2">
                      <select class="input" formControlName="compte" [attr.aria-label]="aria.compte(i + 1)">
                        <option value="" i18n>Compte du fournisseur ou par défaut</option>
                        @for (c of comptesCharge(); track c.numero) {
                          <option [value]="c.numero">{{ c.numero }} {{ c.libelle }}</option>
                        }
                      </select>
                    </td>
                    <td class="py-1 pr-2">
                      <select class="input w-28" formControlName="tauxTvaId" [attr.aria-label]="aria.tva(i + 1)">
                        @for (t of optionsTva(); track t.id) {
                          <option [ngValue]="t.id">{{ t.libelle }}</option>
                        }
                      </select>
                    </td>
                    <td class="py-1 pr-2"><input class="input w-32 text-right" inputmode="decimal" formControlName="montant" [attr.aria-label]="aria.montant(i + 1)" /></td>
                    <td class="py-1 text-right">
                      <button type="button" class="btn-icon p-2" [attr.aria-label]="aria.retirer(i + 1)" (click)="retirerRapide(i)">
                        <app-icon name="x" class="size-4" />
                      </button>
                    </td>
                  </tr>
                }
              </tbody>
            </table>
          } @else {
            <p class="text-sm text-zinc-500" i18n>Pour une facture sans détail (carburant, téléphone, loyer), saisissez ici son montant HT, son compte et sa TVA.</p>
          }
          <dl class="mt-4 ml-auto w-72 space-y-1 text-sm" data-achat="totaux-saisie">
            <div class="flex justify-between"><dt i18n>Total HT, lignes et montants</dt><dd class="tabular-nums">{{ euros(totaux().totalHt) | currency: "EUR" }}</dd></div>
            <div class="flex justify-between text-zinc-600"><dt i18n="Total de la TVA">TVA</dt><dd class="tabular-nums">{{ euros(totaux().totalTva) | currency: "EUR" }}</dd></div>
            <div class="flex justify-between font-semibold"><dt i18n>Total TTC de la facture</dt><dd class="tabular-nums" data-achat="total-ttc">{{ euros(totaux().totalTtc) | currency: "EUR" }}</dd></div>
          </dl>
        </section>

        <section class="card p-5">
          <label class="block">
            <span class="label" i18n>Notes internes</span>
            <textarea id="notesInternes" class="input" rows="2" formControlName="notesInternes"></textarea>
          </label>
        </section>
      </form>

      <aside class="xl:col-span-2" data-achat="piece">
        <section class="card space-y-3 p-5 xl:sticky xl:top-4">
          <div class="flex flex-wrap items-center justify-between gap-2">
            @if (avoir) {
              <h2 class="text-sm font-medium text-zinc-900" i18n>Avoir du fournisseur</h2>
            } @else {
              <h2 class="text-sm font-medium text-zinc-900" i18n>Facture du fournisseur</h2>
            }
            <button type="button" class="btn btn-secondary" data-action="joindre_piece" [disabled]="envoi()" (click)="joindre()">
              <app-icon name="upload" class="size-4" />
              @if (pieceActuelle() || pieceEnAttente()) {
                <ng-container i18n="Remplacer la pièce jointe">Remplacer…</ng-container>
              } @else {
                <ng-container i18n>Joindre (PDF ou image)…</ng-container>
              }
            </button>
          </div>
          @if (pieceEnAttente(); as chemin) {
            <p class="text-sm text-zinc-600" data-achat="piece-en-attente" i18n>{{ nom(chemin) // i18n(ph="fichier") }} : jointe à l'enregistrement du brouillon.</p>
          } @else if (pieceActuelle(); as p) {
            <p class="text-xs text-zinc-500" i18n="Nom et version d'un fichier">{{ p.nomFichier // i18n(ph="fichier") }} (version {{ p.version // i18n(ph="version") }})</p>
            @if (urlPiece(); as u) {
              <iframe [src]="u" class="block h-[70vh] w-full rounded border border-zinc-200 bg-white" title="Facture du fournisseur" i18n-title data-achat="apercu-piece"></iframe>
            }
          } @else {
            <p class="text-sm text-zinc-500" i18n>Joignez le PDF reçu ou une photo de la facture papier : elle s'affiche ici pendant la saisie et reste archivée avec la facture.</p>
          }
        </section>
      </aside>
    </div>
  `,
})
export class EditeurFactureAchatComponent implements AvecModificationsNonEnregistrees {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly service = inject(AchatsService);
  private readonly fournisseurs = inject(FournisseursService);
  private readonly parametres = inject(ParametresService);
  private readonly impression = inject(ImpressionService);
  private readonly sanitizer = inject(DomSanitizer);
  private readonly notifications = inject(NotificationService);
  protected readonly catalogue = inject(CatalogueService);

  protected readonly type = this.route.snapshot.data["type"] as TypeAchat;
  protected readonly info = INFO_TYPE_ACHAT[this.type];
  protected readonly avoir = this.type === "avoir_fournisseur";
  private readonly id = Number(this.route.snapshot.paramMap.get("id")) || null;
  protected readonly envoi = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly document = signal<DocumentAchat | null>(null);
  protected readonly fournisseur = signal<FournisseurDetail | null>(null);
  /** Fichier choisi avant le premier enregistrement : joint juste après. */
  protected readonly pieceEnAttente = signal<string | null>(null);
  protected readonly urlPiece = signal<SafeResourceUrl | null>(null);
  protected echeanceManuelle = false;
  private enregistre = false;
  protected readonly euros = euros;
  protected readonly nom = nomFichier;
  /** Libellés accessibles d'une ligne de saisie rapide (`n` : son rang). */
  protected readonly aria = {
    libelle: (n: number) => $localize`Libellé du montant ${n}:rang:`,
    compte: (n: number) => $localize`Compte du montant ${n}:rang:`,
    tva: (n: number) => $localize`TVA du montant ${n}:rang:`,
    montant: (n: number) => $localize`Montant HT ${n}:rang:`,
    retirer: (n: number) => $localize`Retirer le montant ${n}:rang:`,
  };

  protected readonly form = new FormGroup({
    fournisseurId: new FormControl<number | null>(null),
    numeroFournisseur: new FormControl("", { nonNullable: true }),
    date: new FormControl(aujourdHui(), { nonNullable: true }),
    dateReception: new FormControl(aujourdHui(), { nonNullable: true }),
    dateEcheance: new FormControl("", { nonNullable: true }),
    objet: new FormControl("", { nonNullable: true }),
    notesInternes: new FormControl("", { nonNullable: true }),
    lignes: new FormArray<GroupeLigne>([]),
    rapides: new FormArray<GroupeRapide>([]),
  });
  private readonly valeurs = toSignal(this.form.valueChanges, { initialValue: this.form.getRawValue() });

  protected readonly titre = computed(() => {
    const d = this.document();
    if (!d) return this.info.nouveau;
    if (d.numero) return $localize`:Titre de l'éditeur d'un document d'achat:Modifier ${d.numero}:numero:`;
    return this.avoir ? $localize`Modifier l'avoir en brouillon` : $localize`Modifier la facture en brouillon`;
  });
  protected readonly retour = computed(() => (this.id ? [this.info.route, this.id] : [this.info.route]));
  protected readonly fournisseursActifs = computed(() => this.fournisseurs.fournisseurs().filter((f) => !f.archive || f.id === this.document()?.fournisseurId));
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
  /** Comptes de charges (classe 6) et d'immobilisations (classe 2) pour la saisie rapide. */
  protected readonly comptesCharge = computed(() => this.parametres.comptes().filter((c) => c.actif && (c.classe === 6 || c.classe === 2)));
  /** Dernière version de la facture du fournisseur jointe. */
  protected readonly pieceActuelle = computed(() => pieceAffichee(this.document()?.fichiers ?? []));
  /** Sous chaque ligne : ce qui s'écarte de la commande. */
  protected readonly indications = computed(() => {
    const carte = new Map<number, IndicationLigne>();
    for (const c of this.document()?.controles ?? []) {
      const avant = carte.get(c.ligneId)?.texte;
      carte.set(c.ligneId, { texte: avant ? `${avant} ${c.message}` : c.message, articleFige: false, suppressionInterdite: false });
    }
    return carte;
  });
  /** Total des lignes et de la saisie rapide, comme le calcul de Rust. */
  protected readonly totaux = computed(() => {
    this.valeurs();
    const taux = new Map(this.parametres.tauxTva().map((t) => [t.id, t.taux]));
    const rapides: LigneCalcul[] = this.form.controls.rapides.getRawValue().map((r) => ({
      type: "libre",
      montant: versUnites(r.montant || "0", DECIMALES.montant) ?? 0,
      tauxTva: r.tauxTvaId !== null ? (taux.get(r.tauxTvaId) ?? 0) : 0,
      cleTva: r.tauxTvaId,
    }));
    return calculer([...versLignesCalcul(this.form.controls.lignes.getRawValue()), ...rapides]);
  });

  constructor() {
    void this.charger();
  }

  modificationsNonEnregistrees(): boolean {
    return (this.form.dirty || !!this.pieceEnAttente()) && !this.enregistre;
  }

  private async charger(): Promise<void> {
    try {
      await Promise.all([this.fournisseurs.charger(false), this.parametres.chargerTaux(), this.parametres.chargerComptes(), this.catalogue.charger()]);
      if (this.id) {
        const d = await this.service.lire(this.id);
        this.document.set(d);
        this.form.patchValue({
          fournisseurId: d.fournisseurId,
          numeroFournisseur: d.numeroFournisseur ?? "",
          date: d.date,
          dateReception: d.dateReception ?? "",
          dateEcheance: d.dateEcheance ?? "",
          objet: d.objet ?? "",
          notesInternes: d.notesInternes ?? "",
        });
        const tva = (id: number | null, taux: number): TvaLigne => ({ id, taux });
        for (const g of versGroupesAchat(
          d.lignes.filter((l) => l.montant === null),
          (l) => tva(l.tauxTvaId, l.tauxTva),
        ))
          this.form.controls.lignes.push(g);
        for (const l of d.lignes.filter((x) => x.montant !== null)) {
          this.form.controls.rapides.push(this.groupeRapide(l.id, l.designation, l.compteAchat ?? "", l.tauxTvaId, depuisUnites(l.montant ?? 0, DECIMALES.montant)));
        }
        if (d.lignes.some((l) => l.ligneSourceId !== null)) this.form.controls.fournisseurId.disable();
        await this.chargerFournisseur(d.fournisseurId);
        await this.afficherPiece();
      } else {
        const fournisseur = Number(this.route.snapshot.queryParamMap.get("fournisseur")) || null;
        if (fournisseur) {
          this.form.controls.fournisseurId.setValue(fournisseur);
          await this.chargerFournisseur(fournisseur);
          await this.calculerEcheance();
        }
      }
      this.form.markAsPristine();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  private groupeRapide(id: number | null, designation: string, compte: string, tauxTvaId: number | null, montant: string): GroupeRapide {
    return new FormGroup({
      id: new FormControl<number | null>(id),
      designation: new FormControl(designation, { nonNullable: true }),
      compte: new FormControl(compte, { nonNullable: true }),
      tauxTvaId: new FormControl<number | null>(tauxTvaId),
      montant: new FormControl(montant, { nonNullable: true }),
    });
  }

  protected ajouterRapide(): void {
    const compte = this.fournisseur()?.compteCharge ?? "";
    this.form.controls.rapides.push(this.groupeRapide(null, "", compte, this.tvaParDefaut().id, ""));
    this.form.markAsDirty();
  }

  protected retirerRapide(i: number): void {
    this.form.controls.rapides.removeAt(i);
    this.form.markAsDirty();
  }

  private async chargerFournisseur(id: number | null): Promise<void> {
    this.fournisseur.set(id ? await this.fournisseurs.lire(id) : null);
  }

  /** Échéance d'après les conditions du fournisseur, tant qu'elle n'a pas été changée à la main. */
  private async calculerEcheance(): Promise<void> {
    const { fournisseurId, date } = this.form.getRawValue();
    if (this.avoir || this.echeanceManuelle || !fournisseurId || !date) return;
    try {
      this.form.controls.dateEcheance.setValue((await this.service.echeanceFacture(fournisseurId, date)) ?? "");
    } catch {
      /* l'échéance se calculera à l'enregistrement */
    }
  }

  protected async fournisseurChange(): Promise<void> {
    try {
      await this.chargerFournisseur(this.form.controls.fournisseurId.value);
      await this.calculerEcheance();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected dateChange(): void {
    void this.calculerEcheance();
  }

  private async afficherPiece(): Promise<void> {
    const p = this.pieceActuelle();
    if (!p) {
      this.urlPiece.set(null);
      return;
    }
    const a = await this.service.apercuFichier(p.id);
    this.urlPiece.set(this.sanitizer.bypassSecurityTrustResourceUrl(this.impression.urlApercu(a.jeton)));
  }

  /** Joint la facture du fournisseur : tout de suite si le brouillon existe, sinon à son enregistrement. */
  protected async joindre(): Promise<void> {
    const chemin = await choisirFichierAOuvrir({
      titre: this.avoir ? $localize`:Titre de la fenêtre de choix du fichier:Avoir du fournisseur` : $localize`:Titre de la fenêtre de choix du fichier:Facture du fournisseur`,
      filtres: FILTRES_PIECE,
    });
    if (!chemin) return;
    if (!this.id) {
      this.pieceEnAttente.set(chemin);
      return;
    }
    this.envoi.set(true);
    try {
      this.document.set(await this.service.joindrePiece(this.id, chemin));
      await this.afficherPiece();
      this.notifications.succes($localize`:accord avec « facture »|Facture du fournisseur jointe:${nomFichier(chemin)}:fichier: jointe.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  /** Article choisi : la référence, le prix, la remise de ce fournisseur ; le taux d'achat. */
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
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  private lignesRapides(): SaisieLigneAchat[] | null {
    const lignes: SaisieLigneAchat[] = [];
    for (const [i, r] of this.form.controls.rapides.getRawValue().entries()) {
      const montant = versUnites(r.montant, DECIMALES.montant);
      if (montant === null || !r.designation.trim()) {
        this.erreur.set($localize`Saisie rapide, montant ${i + 1}:rang: : indiquez un libellé et un montant HT.`);
        return null;
      }
      lignes.push({
        id: r.id,
        type: "libre",
        articleId: null,
        code: null,
        designation: r.designation.trim(),
        description: null,
        unite: null,
        nature: null,
        quantite: 0,
        prixUnitaire: 0,
        remise: 0,
        tauxTvaId: r.tauxTvaId,
        montant,
        compteAchat: r.compte || null,
      });
    }
    return lignes;
  }

  protected async enregistrer(): Promise<void> {
    if (this.form.controls.lignes.invalid) {
      this.erreur.set($localize`Des lignes sont invalides : vérifiez les quantités, prix et remises.`);
      return;
    }
    const rapides = this.lignesRapides();
    if (!rapides) return;
    const v = this.form.getRawValue();
    const texte = (t: string) => (t.trim() ? t.trim() : null);
    const d = this.document();
    const saisie = {
      type: this.type,
      fournisseurId: v.fournisseurId,
      date: v.date,
      contactId: d?.contactId ?? null,
      objet: texte(v.objet),
      referenceFournisseur: null,
      dateLivraison: null,
      lieuLivraison: d?.lieuLivraison ?? ("entreprise" as const),
      adresseLivraison: d && d.lieuLivraison !== "entreprise" ? d.adresseLivraison : null,
      introduction: null,
      notes: d?.notes ?? null,
      notesInternes: texte(v.notesInternes),
      documentVenteId: d?.documentVenteId ?? null,
      numeroFournisseur: texte(v.numeroFournisseur),
      dateReception: texte(v.dateReception),
      dateEcheance: this.avoir ? null : texte(v.dateEcheance),
      lignes: [...versSaisieLignesAchat(this.form.controls.lignes.getRawValue()), ...rapides],
    };
    this.envoi.set(true);
    this.erreur.set(null);
    try {
      let enregistre = this.id ? await this.service.modifier(this.id, saisie) : await this.service.creer(saisie);
      const piece = this.pieceEnAttente();
      if (piece) {
        try {
          enregistre = await this.service.joindrePiece(enregistre.id, piece);
        } catch (e) {
          this.notifications.erreur($localize`Brouillon enregistré, mais la facture n'a pas pu être jointe : ${versErreurApp(e).message}:erreur:`);
        }
      }
      this.enregistre = true;
      this.notifications.succes(
        this.avoir
          ? $localize`Avoir en brouillon : vérifiez-le, puis « Enregistrer l'avoir ».`
          : $localize`Facture en brouillon : vérifiez-la, puis « Enregistrer la facture ».`,
      );
      await this.router.navigate([this.info.route, enregistre.id]);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
