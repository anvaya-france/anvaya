import { ChangeDetectionStrategy, Component, ElementRef, Injector, computed, inject, signal } from "@angular/core";
import { takeUntilDestroyed, toSignal } from "@angular/core/rxjs-interop";
import { FormArray, FormControl, FormGroup, NonNullableFormBuilder, ReactiveFormsModule, Validators } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { CurrencyPipe } from "@angular/common";

import { depuisUnites, versUnites } from "../../core/calcul/calcul";
import { BaremeForm, creerBareme, modeEffectif, reglagesFamille, versSaisieBareme } from "../../core/catalogue/baremes";
import { chemin, optionsIndentees } from "../../core/catalogue/arbre.logique";
import {
  AssociationForm,
  EcoForm,
  ProprieteForm,
  ReferenceForm,
  creerPropriete,
  donneesDeLaFiche,
  proprietesAttendues,
  synchroniserProprietes,
  versSaisieAssociations,
  versSaisieEco,
  versSaisieProprietes,
  versSaisieReferences,
} from "../../core/catalogue/donnees-article";
import {
  ArticleDetail,
  CompteEffectif,
  INFO_NATURE,
  LIBELLES_MODE_PRIX,
  ModePrix,
  NATURES,
  Nature,
  SaisieArticle,
  SaisieFournisseurArticle,
  SaisiePrixParticulier,
} from "../../core/catalogue/catalogue.model";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { ModeleResume } from "../../core/configurateur/admin.model";
import { ConfigurateurAdminService } from "../../core/configurateur/admin.service";
import { coefficientLisible, enEuros, evaluer, pourcent, prixNet } from "../../core/catalogue/calcul-catalogue";
import { depuisComposant } from "../../core/catalogue/recherche-articles";
import { ErreurApp, MESSAGE_HORS_TAURI, versErreurApp } from "../../core/commande";
import { FournisseursService } from "../../core/fournisseurs/fournisseurs.service";
import { ParametresService } from "../../core/parametres/parametres.service";
import { ReferentielsService } from "../../core/tiers/referentiels.service";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ComposantForm, creerComposant, lignesDeCalcul, versComposants } from "../../shared/catalogue/composition";
import { EditeurBaremesComponent } from "../../shared/catalogue/editeur-baremes";
import { EditeurAssociationsComponent } from "../../shared/catalogue/editeur-associations";
import { EditeurCompositionComponent } from "../../shared/catalogue/editeur-composition";
import { EditeurEcoComponent } from "../../shared/catalogue/editeur-eco";
import { EditeurProprietesComponent } from "../../shared/catalogue/editeur-proprietes";
import { EditeurReferencesComponent } from "../../shared/catalogue/editeur-references";
import { ChampComponent } from "../../shared/ui/champ";
import { ChoixCompteComponent } from "../../shared/ui/choix-compte";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { allerALaPremiereErreur, appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { AvecModificationsNonEnregistrees } from "../../shared/ui/garde-modifications";
import { BarreActionsComponent, SectionFormulaireComponent } from "../../shared/ui/mise-en-page";
import { NotificationService } from "../../shared/ui/notifications";

type FournisseurForm = FormGroup<{
  fournisseurId: FormControl<number | null>;
  reference: FormControl<string>;
  prixAchat: FormControl<string>;
  remise: FormControl<string>;
  conditionnement: FormControl<string>;
  delaiJours: FormControl<string>;
  datePrix: FormControl<string>;
}>;

type PrixForm = FormGroup<{
  tarifId: FormControl<number | null>;
  quantiteMin: FormControl<string>;
  type: FormControl<"prix" | "remise">;
  valeur: FormControl<string>;
  debut: FormControl<string>;
  fin: FormControl<string>;
  libelle: FormControl<string>;
}>;

/** Valide un nombre saisi (« 12,5 ») selon ses décimales ; vide permis. */
function nombre(decimales: number) {
  return (c: { value: string }) =>
    !String(c.value ?? "").trim() || versUnites(c.value, decimales) !== null ? null : { nombre: $localize`Nombre invalide (${decimales}:decimales: décimales au plus).` };
}

const texte = (s: string) => s.trim() || null;
const unites = (s: string, d: number) => (s.trim() ? versUnites(s, d) : null);

/** Erreurs sur toute une liste de données d'article : bandeau en haut de page. */
const DONNEES = ["proprietes", "references", "associations", "ecoContributions"];

/** Fiche article : création (`/bibliotheque/nouveau`, `?nature=ouvrage`, `?depuis=:id`) et modification. */
@Component({
  selector: "app-formulaire-article",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    ReactiveFormsModule,
    RouterLink,
    CurrencyPipe,
    IconComponent,
    PageHeaderComponent,
    ChampComponent,
    ChoixCompteComponent,
    SectionFormulaireComponent,
    BarreActionsComponent,
    EditeurCompositionComponent,
    EditeurBaremesComponent,
    EditeurProprietesComponent,
    EditeurReferencesComponent,
    EditeurAssociationsComponent,
    EditeurEcoComponent,
  ],
  templateUrl: "./formulaire-article.component.html",
})
export class FormulaireArticleComponent implements AvecModificationsNonEnregistrees {
  private readonly fb = inject(NonNullableFormBuilder);
  protected readonly catalogue = inject(CatalogueService);
  private readonly parametres = inject(ParametresService);
  private readonly referentiels = inject(ReferentielsService);
  private readonly fournisseursService = inject(FournisseursService);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly configurateur = inject(ConfigurateurAdminService);
  /** Modèles de configuration proposés (étape C6b) : les actifs, plus celui de l'article. */
  protected readonly modelesConfiguration = signal<ModeleResume[]>([]);
  private readonly injector = inject(Injector);
  private readonly host = inject<ElementRef<HTMLElement>>(ElementRef);

  protected readonly id = Number(this.route.snapshot.paramMap.get("id")) || null;
  private readonly depuis = Number(this.route.snapshot.queryParamMap.get("depuis")) || null;
  protected readonly retour = this.id ? `/bibliotheque/${this.id}` : "/bibliotheque";
  protected readonly natures = NATURES;
  protected readonly libellesMode = LIBELLES_MODE_PRIX;
  protected readonly enEuros = enEuros;
  protected readonly pourcent = pourcent;
  protected readonly coefficientLisible = coefficientLisible;
  protected readonly horsTauri = this.catalogue.disponible ? null : MESSAGE_HORS_TAURI;
  /** Textes calculés du gabarit. */
  protected readonly textes = {
    reprisDuFournisseur: $localize`:Aide du prix d'achat d'un article:Repris du fournisseur principal.`,
    montantInvalide: $localize`Montant invalide (4 décimales au plus).`,
    coefficientDeLaFamille: $localize`:Aide du coefficient d'un article:Vide : celui de la famille.`,
    exempleCoefficient: $localize`:Aide du coefficient d'un article:Ex. 1,35 : prix de vente = coût × 1,35.`,
    coefficientFamille: (coefficient: string) => $localize`:Coefficient repris de la famille, en exemple dans le champ:${coefficient}:coefficient: (famille)`,
    retirerFournisseur: (n: number) => $localize`:Bouton qui retire une ligne de fournisseur:Retirer le fournisseur ${n}:numero:`,
    retirerPrix: (n: number) => $localize`:Bouton qui retire une ligne de liste de prix:Retirer le prix ${n}:numero:`,
    compteActuel: (c: CompteEffectif) => $localize`:Compte comptable utilisé faute de compte propre à l'article:Actuellement : ${c.numero}:numero: ${c.libelle ?? ""}:libelle:`,
  };

  protected readonly form = this.fb.group({
    nature: this.fb.control<Nature>((this.route.snapshot.queryParamMap.get("nature") as Nature) ?? "fourniture"),
    code: [""],
    designation: ["", Validators.required],
    description: [""],
    familleId: new FormControl<number | null>(null),
    modeleConfigurationId: new FormControl<number | null>(null),
    uniteId: new FormControl<number | null>(null, Validators.required),
    /** Vide : le taux de la famille. */
    tauxTvaId: new FormControl<number | null>(null),
    prixAchat: ["", nombre(4)],
    /** « herite » : le mode de la famille. */
    modePrix: this.fb.control<ModePrix | "herite">("fixe"),
    coefficient: ["", nombre(3)],
    prixVente: ["", nombre(4)],
    composants: new FormArray<ComposantForm>([]),
    fournisseurs: new FormArray<FournisseurForm>([]),
    /** Index du fournisseur principal (-1 : aucun). */
    fournisseurPrincipal: [-1],
    prixParticuliers: new FormArray<PrixForm>([]),
    baremesVente: new FormArray<BaremeForm>([]),
    baremesAchat: new FormArray<BaremeForm>([]),
    codeBarre: [""],
    longueur: ["", nombre(0)],
    largeur: ["", nombre(0)],
    epaisseur: ["", nombre(0)],
    perteDefaut: ["", nombre(2)],
    compteVente: new FormControl<string | null>(null),
    compteAchat: new FormControl<string | null>(null),
    notes: [""],
    // Données d'article (C4a) : toutes les lignes sont envoyées, une ligne vide est ignorée.
    proprietes: new FormArray<ProprieteForm>([]),
    references: new FormArray<ReferenceForm>([]),
    associations: new FormArray<AssociationForm>([]),
    ecoContributions: new FormArray<EcoForm>([]),
  });

  protected readonly fiche = signal<ArticleDetail | null>(null);
  protected readonly chargement = signal(true);
  protected readonly envoi = signal(false);
  protected readonly erreurGlobale = signal<string | null>(null);
  private enregistre = false;

  private readonly valeurs = toSignal(this.form.valueChanges, { initialValue: this.form.getRawValue() });
  protected readonly nature = computed(() => (this.valeurs().nature ?? "fourniture") as Nature);
  protected readonly estOuvrage = computed(() => this.nature() === "ouvrage");
  protected readonly titre = computed(() => {
    if (this.id) return this.estOuvrage() ? $localize`:Titre de page, ouvrage:Modifier l'ouvrage` : $localize`:Titre de page:Modifier l'article`;
    return this.estOuvrage() ? $localize`:Titre de page, ouvrage:Nouvel ouvrage` : $localize`:Titre de page:Nouvel article`;
  });
  protected readonly sousTitre = computed(() => {
    const f = this.fiche();
    return f
      ? $localize`:Sous-titre de la fiche d'un article:Code ${f.code}:code: · les champs marqués d'un * sont obligatoires.`
      : $localize`Les champs marqués d'un * sont obligatoires.`;
  });
  /** Réglages hérités de la famille choisie (ou de ses familles parentes). */
  protected readonly reglagesFamille = computed(() => reglagesFamille(this.catalogue.familles(), this.valeurs().familleId ?? null));
  /** Mode et coefficient effectifs : ceux de l'article, sinon ceux de la famille. */
  private readonly effectif = computed(() => {
    const choisi = this.valeurs().modePrix ?? "fixe";
    return modeEffectif(this.reglagesFamille(), choisi === "herite" ? null : choisi, unites(this.valeurs().coefficient ?? "", 3));
  });
  protected readonly mode = computed(() => this.effectif().mode);
  protected readonly modeHerite = computed(() => this.valeurs().modePrix === "herite");
  protected readonly modes = computed<(ModePrix | "herite")[]>(() =>
    this.estOuvrage() ? ["composants", "herite", "coefficient", "fixe"] : ["herite", "fixe", "coefficient"],
  );
  protected readonly libelleHerite = computed(() => {
    const f = this.reglagesFamille();
    if (this.valeurs().familleId === null || this.valeurs().familleId === undefined)
      return $localize`:accord avec « mode de prix »|Mode de prix repris de la famille, sans famille choisie:Hérité de la famille (aucune : prix fixé)`;
    if (f.mode === "coefficient") {
      const coefficient = f.coefficient !== null ? coefficientLisible(f.coefficient) : "?";
      return $localize`:accord avec « mode de prix »|Mode de prix repris de la famille:Hérité de la famille (coût × ${coefficient}:coefficient:)`;
    }
    return $localize`:accord avec « mode de prix »|Mode de prix repris de la famille:Hérité de la famille (prix fixé)`;
  });
  /** Propriétés attendues par la famille choisie (et ses familles parentes). */
  protected readonly attendues = computed(() =>
    proprietesAttendues(this.catalogue.familles(), this.catalogue.proprietes(), this.valeurs().familleId ?? null),
  );
  /** Change quand les lignes de propriétés sont reconstruites (famille changée, fiche chargée). */
  protected readonly versionProprietes = signal(0);

  /** Libellé du taux de TVA de la famille, s'il y en a un. */
  protected readonly tauxHerite = computed(() => {
    const id = this.reglagesFamille().tauxTvaId;
    const t = id === null ? undefined : this.parametres.tauxTva().find((x) => x.id === id);
    return t ? t.libelleAffiche || t.libelle : null;
  });

  protected readonly optionsFamilles = computed(() => optionsIndentees(this.catalogue.familles().filter((f) => f.actif || f.id === this.fiche()?.familleId)));
  protected readonly unitesProposees = computed(() => this.catalogue.unites().filter((u) => u.actif || u.id === this.fiche()?.uniteId));
  protected readonly tauxProposes = computed(() => this.parametres.tauxTva().filter((t) => t.actif || t.id === this.fiche()?.tauxTvaId));
  protected readonly fournisseursProposes = computed(() => {
    const actuels = new Set(this.fiche()?.fournisseurs.map((f) => f.fournisseurId) ?? []);
    return this.fournisseursService.fournisseurs().filter((f) => !f.archive || actuels.has(f.id));
  });
  protected readonly tarifsProposes = computed(() => {
    const actuels = new Set(this.fiche()?.prixParticuliers.map((p) => p.tarifId) ?? []);
    return this.referentiels.tarifs().filter((t) => t.actif || actuels.has(t.id));
  });

  /** Prix net du fournisseur principal (il fixe le prix d'achat). */
  protected readonly prixPrincipal = computed(() => {
    const v = this.valeurs();
    const i = v.fournisseurPrincipal ?? -1;
    const ligne = i >= 0 ? v.fournisseurs?.[i] : undefined;
    if (!ligne) return null;
    const prix = versUnites(ligne.prixAchat ?? "", 4);
    return prix === null ? null : prixNet(prix, versUnites(ligne.remise || "0", 2) ?? 0);
  });

  /** Coût, prix et marge calculés pendant la saisie (mêmes règles que Rust). */
  protected readonly evaluation = computed(() => {
    const v = this.valeurs();
    const composants = this.estOuvrage()
      ? lignesDeCalcul(this.form.controls.composants.getRawValue(), this.catalogue.articlesEtFournisseurs()).filter((l) => l !== null)
      : [];
    return evaluer({
      prixAchat: this.estOuvrage() ? null : (this.prixPrincipal() ?? unites(v.prixAchat ?? "", 4) ?? 0),
      mode: this.mode(),
      coefficient: this.effectif().coefficient,
      prixVente: unites(v.prixVente ?? "", 4),
      composants,
    });
  });

  constructor() {
    const c = this.form.controls;
    c.nature.valueChanges.pipe(takeUntilDestroyed()).subscribe((n) => this.appliquerNature(n));
    c.familleId.valueChanges.pipe(takeUntilDestroyed()).subscribe((f) => {
      this.proposerDepuisFamille(f);
      this.synchroniserProprietes(f);
    });
    c.fournisseurPrincipal.valueChanges.pipe(takeUntilDestroyed()).subscribe(() => this.verrouillerPrixAchat());
    void this.preparer();
    if (this.configurateur.disponible) void this.configurateur.listerModeles().then((m) => this.modelesConfiguration.set(m));
  }

  private async preparer(): Promise<void> {
    if (!this.catalogue.disponible) {
      this.chargement.set(false);
      return;
    }
    try {
      await Promise.all([
        this.catalogue.charger(),
        this.parametres.chargerTaux(),
        this.referentiels.chargerTarifs(),
        this.fournisseursService.charger(),
      ]);
      if (this.id || this.depuis) {
        const d = await this.catalogue.lire((this.id ?? this.depuis)!);
        if (this.id) this.fiche.set(d);
        this.remplir(d, !this.id);
      } else {
        this.valeursParDefaut();
      }
      this.form.markAsPristine();
    } catch (e) {
      this.erreurGlobale.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  private valeursParDefaut(): void {
    const c = this.form.controls;
    const nature = c.nature.value;
    c.uniteId.setValue(this.catalogue.unites().find((u) => u.code === (nature === "main_oeuvre" ? "h" : "u"))?.id ?? null);
    c.tauxTvaId.setValue(this.parametres.tauxTva().find((t) => t.parDefaut)?.id ?? null);
    this.appliquerNature(nature);
    this.synchroniserProprietes(c.familleId.value);
  }

  /** Lignes de propriétés de la famille : les attendues s'ajoutent, les vides non attendues s'en vont. */
  private synchroniserProprietes(familleId: number | null, lignes = this.form.controls.proprietes.getRawValue()): void {
    const attendues = proprietesAttendues(this.catalogue.familles(), this.catalogue.proprietes(), familleId);
    const tableau = this.form.controls.proprietes;
    tableau.clear({ emitEvent: false });
    for (const l of synchroniserProprietes(lignes, attendues, this.catalogue.proprietes(), !this.id)) {
      tableau.push(creerPropriete(l.proprieteId, l.valeur, l.ajoutee), { emitEvent: false });
    }
    this.versionProprietes.update((n) => n + 1);
  }

  /** Remplit le formulaire (modification, ou copie pour « Dupliquer »). */
  private remplir(d: ArticleDetail, copie: boolean): void {
    const c = this.form.controls;
    const u = (v: number | null, dec: number) => (v === null ? "" : depuisUnites(v, dec));
    c.composants.clear({ emitEvent: false });
    // Composants fournisseurs : connus pour l'affichage et les calculs en direct (étape C5b).
    this.catalogue.connaitreFournisseurs(d.composants.map(depuisComposant).filter((a) => a !== null));
    for (const k of d.composants) c.composants.push(creerComposant(k), { emitEvent: false });
    c.fournisseurs.clear({ emitEvent: false });
    for (const f of d.fournisseurs) {
      c.fournisseurs.push(
        this.creerFournisseur({
          fournisseurId: f.fournisseurId,
          reference: f.reference,
          prixAchat: f.prixAchat,
          remise: f.remise,
          conditionnement: f.conditionnement,
          delaiJours: f.delaiJours,
          datePrix: f.datePrix,
          principal: f.principal,
        }),
        { emitEvent: false },
      );
    }
    c.prixParticuliers.clear({ emitEvent: false });
    for (const p of d.prixParticuliers) c.prixParticuliers.push(this.creerPrix(p), { emitEvent: false });
    // Une copie (« Dupliquer ») crée ses propres barèmes.
    c.baremesVente.clear({ emitEvent: false });
    c.baremesAchat.clear({ emitEvent: false });
    for (const b of d.baremes) {
      const f = creerBareme(b.sorte, copie ? { ...b, id: undefined, partage: false } : b);
      (b.sorte === "achat" ? c.baremesAchat : c.baremesVente).push(f, { emitEvent: false });
    }
    const donnees = donneesDeLaFiche(d, copie);
    c.references.clear({ emitEvent: false });
    for (const r of donnees.references) c.references.push(r, { emitEvent: false });
    c.associations.clear({ emitEvent: false });
    for (const a of donnees.associations) c.associations.push(a, { emitEvent: false });
    c.ecoContributions.clear({ emitEvent: false });
    for (const e of donnees.eco) c.ecoContributions.push(e, { emitEvent: false });
    this.form.patchValue({
      nature: d.nature,
      code: copie ? "" : d.code,
      // Valeur proposée dans le champ et enregistrée telle quelle : une donnée de l'utilisateur.
      designation: copie ? `${d.designation} (copie)` : d.designation, // i18n-ignorer
      description: d.description ?? "",
      familleId: d.familleId,
      modeleConfigurationId: d.modeleConfigurationId ?? null,
      uniteId: d.uniteId,
      tauxTvaId: d.tauxTvaId,
      prixAchat: u(d.prixAchat, 4),
      modePrix: d.modePrix ?? "herite",
      coefficient: u(d.coefficient, 3),
      prixVente: u(d.prixVente, 4),
      fournisseurPrincipal: d.fournisseurs.findIndex((f) => f.principal),
      codeBarre: d.codeBarre ?? "",
      longueur: d.longueur === null ? "" : String(d.longueur),
      largeur: d.largeur === null ? "" : String(d.largeur),
      epaisseur: d.epaisseur === null ? "" : String(d.epaisseur),
      perteDefaut: d.perteDefaut ? depuisUnites(d.perteDefaut, 2) : "",
      compteVente: d.compteVente,
      compteAchat: d.compteAchat,
      notes: d.notes ?? "",
    });
    this.verrouillerPrixAchat();
    this.synchroniserProprietes(d.familleId, donnees.proprietes.map((p) => ({ ...p, ajoutee: false })));
  }

  /** Un ouvrage est calculé par défaut sur ses composants ; un article simple n'en a pas. */
  private appliquerNature(n: Nature): void {
    const mode = this.form.controls.modePrix;
    if (n === "ouvrage" && !this.id && (mode.value === "fixe" || mode.value === "herite") && mode.pristine) mode.setValue("composants");
    if (n !== "ouvrage" && mode.value === "composants") mode.setValue("fixe");
  }

  /**
   * Nouvel article : la famille donne son mode de prix, son coefficient et sa TVA (hérités,
   * ils suivront ses changements) tant que ces champs n'ont pas été modifiés.
   */
  private proposerDepuisFamille(id: number | null): void {
    if (this.id || id === null) return;
    const f = reglagesFamille(this.catalogue.familles(), id);
    const c = this.form.controls;
    if (f.tauxTvaId !== null && c.tauxTvaId.pristine) c.tauxTvaId.setValue(null);
    if (f.mode !== null && c.modePrix.pristine && c.modePrix.value !== "composants") c.modePrix.setValue("herite");
  }

  /** Le prix d'achat suit le fournisseur principal : champ verrouillé. */
  private verrouillerPrixAchat(): void {
    const c = this.form.controls;
    if (c.fournisseurPrincipal.value >= 0) c.prixAchat.disable({ emitEvent: false });
    else c.prixAchat.enable({ emitEvent: false });
  }

  protected cheminFamille(id: number | null): string {
    return chemin(this.catalogue.familles(), id);
  }

  // --- Fournisseurs ---------------------------------------------------------------

  private creerFournisseur(f: Partial<SaisieFournisseurArticle> = {}): FournisseurForm {
    return new FormGroup({
      fournisseurId: new FormControl<number | null>(f.fournisseurId ?? null),
      reference: new FormControl(f.reference ?? "", { nonNullable: true }),
      prixAchat: new FormControl(f.prixAchat !== null && f.prixAchat !== undefined ? depuisUnites(f.prixAchat, 4) : "", {
        nonNullable: true,
        validators: [nombre(4)],
      }),
      remise: new FormControl(f.remise ? depuisUnites(f.remise, 2) : "", { nonNullable: true, validators: [nombre(2)] }),
      conditionnement: new FormControl(f.conditionnement ? depuisUnites(f.conditionnement, 3) : "", {
        nonNullable: true,
        validators: [nombre(3)],
      }),
      delaiJours: new FormControl(f.delaiJours !== null && f.delaiJours !== undefined ? String(f.delaiJours) : "", {
        nonNullable: true,
        validators: [nombre(0)],
      }),
      datePrix: new FormControl(f.datePrix ?? "", { nonNullable: true }),
    });
  }

  protected ajouterFournisseur(): void {
    const c = this.form.controls;
    c.fournisseurs.push(this.creerFournisseur());
    if (c.fournisseurs.length === 1) c.fournisseurPrincipal.setValue(0);
    c.fournisseurs.markAsDirty();
  }

  protected retirerFournisseur(i: number): void {
    const c = this.form.controls;
    c.fournisseurs.removeAt(i);
    const p = c.fournisseurPrincipal.value;
    if (p === i) c.fournisseurPrincipal.setValue(-1);
    else if (p > i) c.fournisseurPrincipal.setValue(p - 1);
    c.fournisseurs.markAsDirty();
  }

  protected netFournisseur(i: number): number | null {
    const v = this.valeurs().fournisseurs?.[i];
    const prix = v ? versUnites(v.prixAchat ?? "", 4) : null;
    return prix === null ? null : prixNet(prix, versUnites(v?.remise || "0", 2) ?? 0);
  }

  // --- Prix particuliers ------------------------------------------------------------

  private creerPrix(p: Partial<SaisiePrixParticulier> = {}): PrixForm {
    const remise = p.remise !== null && p.remise !== undefined;
    return new FormGroup({
      tarifId: new FormControl<number | null>(p.tarifId ?? null),
      quantiteMin: new FormControl(p.quantiteMin ? depuisUnites(p.quantiteMin, 3) : "", { nonNullable: true, validators: [nombre(3)] }),
      type: new FormControl<"prix" | "remise">(remise ? "remise" : "prix", { nonNullable: true }),
      valeur: new FormControl(remise ? depuisUnites(p.remise!, 2) : p.prix !== null && p.prix !== undefined ? depuisUnites(p.prix, 4) : "", {
        nonNullable: true,
        validators: [Validators.required],
      }),
      debut: new FormControl(p.debut ?? "", { nonNullable: true }),
      fin: new FormControl(p.fin ?? "", { nonNullable: true }),
      libelle: new FormControl(p.libelle ?? "", { nonNullable: true }),
    });
  }

  protected ajouterPrix(): void {
    this.form.controls.prixParticuliers.push(this.creerPrix());
    this.form.controls.prixParticuliers.markAsDirty();
  }

  protected retirerPrix(i: number): void {
    this.form.controls.prixParticuliers.removeAt(i);
    this.form.controls.prixParticuliers.markAsDirty();
  }

  // --- Enregistrement ------------------------------------------------------------------

  modificationsNonEnregistrees(): boolean {
    return this.form.dirty && !this.enregistre;
  }

  protected async enregistrer(): Promise<void> {
    this.erreurGlobale.set(null);
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) {
      allerALaPremiereErreur(this.host.nativeElement, this.injector);
      return;
    }
    const fiche = this.fiche();
    if (fiche?.composants.length && this.nature() !== "ouvrage") {
      const ok = await this.confirmation.confirmer({
        titre: $localize`:Ouvrage, article composé de fournitures et de main-d'œuvre:Changer la nature de cet ouvrage ?`,
        message: $localize`:Ouvrage, article composé de fournitures et de main-d'œuvre:Un article simple n'a pas de composition : les composants de l'ouvrage seront retirés.`,
        libelleConfirmer: $localize`:Bouton qui confirme le changement de nature d'un ouvrage:Changer la nature`,
        danger: true,
      });
      if (!ok) return;
    }
    const { saisie, index } = this.construire();
    this.envoi.set(true);
    try {
      const fiche = this.id ? await this.catalogue.modifier(this.id, saisie) : await this.catalogue.creer(saisie);
      this.enregistre = true;
      this.notifications.succes(
        this.id
          ? $localize`:accord avec « article »|Notification après enregistrement:« ${fiche.designation}:designation: » a été mis à jour.`
          : $localize`:accord avec « article »|Notification après création:« ${fiche.designation}:designation: » a été ajouté à la bibliothèque (${fiche.code}:code:).`,
      );
      void this.catalogue.charger();
      await this.router.navigateByUrl(`/bibliotheque/${fiche.id}`);
    } catch (e) {
      const erreur = e as ErreurApp;
      const defauts: Record<string, string> = { composants: "articleId", fournisseurs: "fournisseurId", prixParticuliers: "valeur" };
      const traduire = (champ: string) => {
        // Erreur sur toute la composition (circulaire, trop profonde) : bandeau en haut de page.
        if (["composants", "fournisseurs", "prixParticuliers", "baremes"].includes(champ)) return "";
        const b = /^baremes\.(\d+)(?:\.(.+))?$/.exec(champ);
        if (b) {
          const k = Number(b[1]);
          const [tableau, ligne] = k < index.baremesVente ? ["baremesVente", k] : ["baremesAchat", k - index.baremesVente];
          const sous = (b[2] ?? "nom")
            .replace(/^(prix|remise)$/, "valeur")
            .replace(/^paliers\.(\d+)\.(prix|remise)$/, "paliers.$1.valeur")
            .replace(/^lignes\.(\d+)\.(prix|remise)$/, "lignes.$1.valeur")
            .replace(/^sorte$/, "nom");
          return `${tableau}.${ligne}.${sous}`;
        }
        const m = /^(composants|fournisseurs|prixParticuliers)\.(\d+)(?:\.(.+))?$/.exec(champ);
        if (!m) return champ;
        const ligne = index[m[1] as "composants" | "fournisseurs" | "prixParticuliers"][Number(m[2])] ?? Number(m[2]);
        const sous = m[3] === "remise" && m[1] === "prixParticuliers" ? "valeur" : (m[3] ?? defauts[m[1]]);
        return `${m[1]}.${ligne}.${sous}`;
      };
      if (appliquerErreurServeur(this.form, erreur, (champ) => (DONNEES.includes(champ) ? "" : traduire(champ)))) {
        allerALaPremiereErreur(this.host.nativeElement, this.injector);
      } else {
        this.erreurGlobale.set(erreur.message);
      }
    } finally {
      this.envoi.set(false);
    }
  }

  private construire(): {
    saisie: SaisieArticle;
    index: { composants: number[]; fournisseurs: number[]; prixParticuliers: number[]; baremesVente: number };
  } {
    const v = this.form.getRawValue();
    const ouvrage = v.nature === "ouvrage";
    const composantsIndex = ouvrage ? v.composants.map((c, i) => (c.articleId !== null ? i : -1)).filter((i) => i >= 0) : [];
    const fournisseursIndex = ouvrage ? [] : v.fournisseurs.map((f, i) => (f.fournisseurId !== null || f.prixAchat.trim() ? i : -1)).filter((i) => i >= 0);
    const prixIndex = v.prixParticuliers.map((p, i) => (p.valeur.trim() || p.tarifId !== null ? i : -1)).filter((i) => i >= 0);
    return {
      index: { composants: composantsIndex, fournisseurs: fournisseursIndex, prixParticuliers: prixIndex, baremesVente: v.baremesVente.length },
      saisie: {
        code: texte(v.code),
        designation: texte(v.designation),
        description: texte(v.description),
        nature: v.nature,
        familleId: v.familleId,
        modeleConfigurationId: v.modeleConfigurationId,
        uniteId: v.uniteId,
        tauxTvaId: v.tauxTvaId,
        prixAchat: ouvrage ? null : (unites(v.prixAchat, 4) ?? 0),
        modePrix: v.modePrix === "herite" ? null : v.modePrix,
        coefficient: this.mode() === "coefficient" ? unites(v.coefficient, 3) : null,
        prixVente: this.mode() === "fixe" ? unites(v.prixVente, 4) : null,
        compteVente: v.compteVente?.trim() || null,
        compteAchat: v.compteAchat?.trim() || null,
        codeBarre: texte(v.codeBarre),
        longueur: unites(v.longueur, 0),
        largeur: unites(v.largeur, 0),
        epaisseur: unites(v.epaisseur, 0),
        perteDefaut: unites(v.perteDefaut, 2),
        notes: texte(v.notes),
        composants: ouvrage ? versComposants(v.composants) : [],
        fournisseurs: fournisseursIndex.map((i) => {
          const f = v.fournisseurs[i];
          return {
            fournisseurId: f.fournisseurId,
            reference: texte(f.reference),
            prixAchat: unites(f.prixAchat, 4),
            remise: unites(f.remise, 2) ?? 0,
            conditionnement: unites(f.conditionnement, 3),
            delaiJours: unites(f.delaiJours, 0),
            datePrix: texte(f.datePrix),
            principal: i === v.fournisseurPrincipal,
          };
        }),
        prixParticuliers: prixIndex.map((i) => {
          const p = v.prixParticuliers[i];
          return {
            tarifId: p.tarifId,
            quantiteMin: unites(p.quantiteMin, 3) ?? 0,
            prix: p.type === "prix" ? unites(p.valeur, 4) : null,
            remise: p.type === "remise" ? unites(p.valeur, 2) : null,
            debut: texte(p.debut),
            fin: texte(p.fin),
            libelle: texte(p.libelle),
          };
        }),
        baremes: [...v.baremesVente, ...(ouvrage ? [] : v.baremesAchat)].map(versSaisieBareme),
        proprietes: versSaisieProprietes(v.proprietes, this.catalogue.proprietes()),
        references: versSaisieReferences(v.references),
        associations: versSaisieAssociations(v.associations),
        // En « somme des composants », l'éco-contribution vient des composants.
        ecoContributions: this.mode() === "composants" ? [] : versSaisieEco(v.ecoContributions),
      },
    };
  }

  protected libelleNature(n: Nature): string {
    return INFO_NATURE[n].libelle;
  }
}
