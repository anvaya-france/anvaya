import { CdkMenu, CdkMenuItem, CdkMenuItemCheckbox, CdkMenuTrigger } from "@angular/cdk/menu";
import { CurrencyPipe, DecimalPipe, NgTemplateOutlet } from "@angular/common";
import {
  ChangeDetectionStrategy,
  Component,
  computed,
  contentChild,
  contentChildren,
  effect,
  inject,
  input,
  output,
  signal,
  untracked,
} from "@angular/core";

import { ExportService, FormatExport } from "../../core/export.service";
import { PreferencesService } from "../../core/preferences.service";
import { IconComponent } from "../icon.component";
import { ActionsLigneDirective, CelluleDirective, ListeVideDirective } from "./liste.directives";
import {
  LIBELLES_PERIODE,
  appliquerCriteres,
  calculerTotaux,
  estNumerique,
  filtrerParPeriode,
  filtrerParRecherche,
  operateursPour,
  texteCellule,
  trier,
  typeDe,
} from "./liste.logique";
import {
  CodePeriode,
  ColonneListe,
  Critere,
  FiltreRapide,
  Operateur,
  Periode,
  PreferencesListe,
  Tri,
} from "./liste.types";
import { DateAppPipe } from "../../core/i18n/dates";

const PAR_PAGE = 100;

/**
 * Liste générique, sur le modèle des listes d'OpenConcerto :
 * recherche, critères avancés, période, tri, colonnes affichables,
 * totaux, sélection et export CSV / Excel.
 */
@Component({
  selector: "app-liste",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    DateAppPipe,
    NgTemplateOutlet,
    CurrencyPipe,
    DecimalPipe,
    CdkMenu,
    CdkMenuItem,
    CdkMenuItemCheckbox,
    CdkMenuTrigger,
    IconComponent,
  ],
  host: { class: "card block overflow-hidden" },
  templateUrl: "./liste.component.html",
})
export class ListeComponent<T> {
  private readonly preferences = inject(PreferencesService);
  private readonly exports = inject(ExportService);

  // --- Entrées -------------------------------------------------------------
  readonly colonnes = input.required<ColonneListe<T>[]>();
  readonly lignes = input.required<readonly T[]>();
  readonly cleLigne = input.required<(ligne: T) => string | number>();
  /** Nom de la liste : préférences (`liste.<cle>`) et titre des exports. */
  readonly cle = input.required<string>();
  readonly titreExport = input.required<string>();
  readonly filtresRapides = input<FiltreRapide<T>[]>([]);
  /** Colonne date sur laquelle porte le filtre de période (aucun filtre si absent). */
  readonly colonneDate = input<string | null>(null);
  readonly chargement = input(false);
  readonly selectionnable = input(false);
  readonly ouvrable = input(false);
  readonly placeholderRecherche = input($localize`:Champ de recherche d'une liste:Rechercher…`);
  readonly ouvrir = output<T>();
  /** Lignes cochées (listes sélectionnables), parmi celles affichées par les filtres. */
  readonly selectionChange = output<T[]>();

  private readonly cellules = contentChildren(CelluleDirective);
  protected readonly actionsLigne = contentChild(ActionsLigneDirective);
  protected readonly listeVide = contentChild(ListeVideDirective);

  // --- État ----------------------------------------------------------------
  protected readonly recherche = signal("");
  protected readonly filtreRapide = signal<string | null>(null);
  protected readonly periode = signal<Periode>({ code: "toutes" });
  protected readonly criteres = signal<Critere[]>([]);
  protected readonly panneauCriteres = signal(false);
  protected readonly tri = signal<Tri | null>(null);
  private readonly masqueesUtilisateur = signal<ReadonlySet<string> | null>(null);
  protected readonly limite = signal(PAR_PAGE);
  protected readonly selection = signal<ReadonlySet<string | number>>(new Set());

  protected readonly periodes = Object.entries(LIBELLES_PERIODE) as [CodePeriode, string][];
  protected readonly operateursPour = operateursPour;
  protected readonly typeDe = typeDe;
  protected readonly estNumerique = estNumerique;
  protected readonly texteCellule = texteCellule;

  // --- Colonnes ------------------------------------------------------------
  private readonly masqueesParDefaut = computed(
    () => new Set(this.colonnes().filter((c) => c.visible === false).map((c) => c.id)),
  );
  protected readonly masquees = computed(() => this.masqueesUtilisateur() ?? this.masqueesParDefaut());
  protected readonly colonnesVisibles = computed(() => this.colonnes().filter((c) => !this.masquees().has(c.id)));
  protected readonly modelesCellules = computed(
    () => new Map(this.cellules().map((c) => [c.colonne(), c.template])),
  );

  // --- Lignes --------------------------------------------------------------
  /** Lignes après recherche, critères et période (avant l'onglet de filtre rapide). */
  private readonly lignesFiltrees = computed(() => {
    let lignes = filtrerParRecherche(this.lignes(), this.colonnesVisibles(), this.recherche());
    lignes = appliquerCriteres(lignes, this.colonnes(), this.criteres());
    const colonneDate = this.colonnes().find((c) => c.id === this.colonneDate());
    return filtrerParPeriode(lignes, colonneDate, this.periode(), new Date());
  });

  protected readonly onglets = computed(() =>
    this.filtresRapides().map((f) => ({ ...f, nombre: this.lignesFiltrees().filter(f.filtre).length })),
  );

  protected readonly resultats = computed(() => {
    const onglet = this.filtresRapides().find((f) => f.id === this.filtreRapide());
    const lignes = onglet ? this.lignesFiltrees().filter(onglet.filtre) : this.lignesFiltrees();
    const tri = this.tri();
    return tri ? trier(lignes, this.colonnes().find((c) => c.id === tri.colonne), tri.sens) : lignes;
  });

  protected readonly affichees = computed(() => this.resultats().slice(0, this.limite()));
  protected readonly totaux = computed(() => calculerTotaux(this.resultats(), this.colonnesVisibles()));
  protected readonly aDesTotaux = computed(() => this.colonnesVisibles().some((c) => c.total));
  protected readonly nombreCriteres = computed(
    () => this.criteres().filter((c) => c.valeur.trim() || c.operateur === "vide" || c.operateur === "non_vide").length,
  );
  protected readonly filtresActifs = computed(
    () => !!this.recherche().trim() || this.nombreCriteres() > 0 || this.periode().code !== "toutes",
  );
  protected readonly lignesSelectionnees = computed(() => {
    const cle = this.cleLigne();
    return this.resultats().filter((l) => this.selection().has(cle(l)));
  });
  protected readonly toutSelectionne = computed(
    () => this.resultats().length > 0 && this.lignesSelectionnees().length === this.resultats().length,
  );

  constructor() {
    // Réglages enregistrés : colonnes masquées / affichées et tri.
    effect(() => {
      const cle = this.cle();
      untracked(() => {
        void this.preferences.lire<PreferencesListe>(`liste.${cle}`, {}).then((p) => {
          if (p.masquees || p.affichees) {
            const masquees = new Set(this.masqueesParDefaut());
            p.affichees?.forEach((id) => masquees.delete(id));
            p.masquees?.forEach((id) => masquees.add(id));
            this.masqueesUtilisateur.set(masquees);
          }
          if (p.tri) this.tri.set(p.tri);
        });
      });
    });
    // Onglet par défaut : le premier filtre rapide.
    effect(() => {
      const premier = this.filtresRapides()[0]?.id ?? null;
      untracked(() => {
        if (this.filtreRapide() === null) this.filtreRapide.set(premier);
      });
    });
    // La page reçoit les lignes cochées (encaisser une sélection de factures…).
    effect(() => {
      const lignes = this.lignesSelectionnees();
      untracked(() => this.selectionChange.emit(lignes));
    });
    // Revenir à la première page quand les filtres changent.
    effect(() => {
      this.recherche();
      this.criteres();
      this.periode();
      this.filtreRapide();
      untracked(() => this.limite.set(PAR_PAGE));
    });
  }

  // --- Actions -------------------------------------------------------------
  protected trierPar(colonne: ColonneListe<T>): void {
    const actuel = this.tri();
    const suivant: Tri | null =
      actuel?.colonne !== colonne.id
        ? { colonne: colonne.id, sens: "asc" }
        : actuel.sens === "asc"
          ? { colonne: colonne.id, sens: "desc" }
          : null;
    this.tri.set(suivant);
    this.enregistrerPreferences();
  }

  protected sensTri(colonne: ColonneListe<T>): "ascending" | "descending" | null {
    const tri = this.tri();
    if (tri?.colonne !== colonne.id) return null;
    return tri.sens === "asc" ? "ascending" : "descending";
  }

  protected basculerColonne(id: string): void {
    const masquees = new Set(this.masquees());
    if (masquees.has(id)) masquees.delete(id);
    else masquees.add(id);
    this.masqueesUtilisateur.set(masquees);
    this.enregistrerPreferences();
  }

  protected reinitialiserColonnes(): void {
    this.masqueesUtilisateur.set(null);
    this.enregistrerPreferences();
  }

  private enregistrerPreferences(): void {
    const parDefaut = this.masqueesParDefaut();
    const masquees = this.masquees();
    const preferences: PreferencesListe = {
      masquees: [...masquees].filter((id) => !parDefaut.has(id)),
      affichees: [...parDefaut].filter((id) => !masquees.has(id)),
      tri: this.tri(),
    };
    void this.preferences.ecrire(`liste.${this.cle()}`, preferences);
  }

  protected choisirPeriode(code: CodePeriode): void {
    this.periode.update((p) => ({ ...p, code }));
  }

  protected bornePeriode(borne: "du" | "au", valeur: string): void {
    this.periode.update((p) => ({ ...p, [borne]: valeur || undefined }));
  }

  protected ajouterCritere(): void {
    const premiere = this.colonnes()[0];
    this.criteres.update((c) => [...c, { colonne: premiere.id, operateur: operateursPour(typeDe(premiere))[0].code, valeur: "" }]);
    this.panneauCriteres.set(true);
  }

  protected modifierCritere(index: number, modification: Partial<Critere>): void {
    this.criteres.update((liste) =>
      liste.map((c, i) => {
        if (i !== index) return c;
        const nouveau = { ...c, ...modification };
        // Nouvelle colonne : opérateur et valeur adaptés à son type.
        if (modification.colonne && modification.colonne !== c.colonne) {
          const colonne = this.colonnes().find((col) => col.id === modification.colonne)!;
          nouveau.operateur = operateursPour(typeDe(colonne))[0].code;
          nouveau.valeur = "";
        }
        return nouveau;
      }),
    );
  }

  protected retirerCritere(index: number): void {
    this.criteres.update((liste) => liste.filter((_, i) => i !== index));
  }

  protected reinitialiserFiltres(): void {
    this.recherche.set("");
    this.criteres.set([]);
    this.periode.set({ code: "toutes" });
    this.filtreRapide.set(this.filtresRapides()[0]?.id ?? null);
  }

  protected colonneDe(critere: Critere): ColonneListe<T> | undefined {
    return this.colonnes().find((c) => c.id === critere.colonne);
  }

  protected sansValeur(operateur: Operateur): boolean {
    return operateur === "vide" || operateur === "non_vide";
  }

  protected basculerSelection(ligne: T): void {
    const cle = this.cleLigne()(ligne);
    const selection = new Set(this.selection());
    if (selection.has(cle)) selection.delete(cle);
    else selection.add(cle);
    this.selection.set(selection);
  }

  protected basculerTout(): void {
    const cle = this.cleLigne();
    this.selection.set(this.toutSelectionne() ? new Set() : new Set(this.resultats().map(cle)));
  }

  protected deselectionner(): void {
    this.selection.set(new Set());
  }

  protected estSelectionnee(ligne: T): boolean {
    return this.selection().has(this.cleLigne()(ligne));
  }

  /** Format d'un montant : 2 décimales, jusqu'à `decimales` pour un prix unitaire. */
  protected formatMontant(c: ColonneListe<T>): string {
    return `1.2-${Math.max(2, c.decimales ?? 2)}`;
  }

  protected exporter(format: FormatExport): void {
    const lignes = this.lignesSelectionnees().length ? this.lignesSelectionnees() : this.resultats();
    void this.exports.exporter(format, this.titreExport(), this.colonnesVisibles(), lignes);
  }

  protected afficherPlus(): void {
    this.limite.update((l) => l + PAR_PAGE);
  }
}
