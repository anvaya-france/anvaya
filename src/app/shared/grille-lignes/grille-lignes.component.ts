import { CdkDrag, CdkDragDrop, CdkDragHandle, CdkDropList } from "@angular/cdk/drag-drop";
import { CdkConnectedOverlay, CdkOverlayOrigin, ConnectedPosition } from "@angular/cdk/overlay";
import { CurrencyPipe } from "@angular/common";
import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  Injector,
  afterNextRender,
  computed,
  effect,
  inject,
  input,
  output,
  signal,
} from "@angular/core";
import { FormArray, ReactiveFormsModule } from "@angular/forms";

import { RemiseGlobale, TotalTaux, TypeLigne, aUnMontant, calculer, depuisUnites, euros } from "../../core/calcul/calcul";
import { ArticleResume } from "../../core/catalogue/catalogue.model";
import { CataloguesFournisseursService } from "../../core/catalogue/catalogues-fournisseurs.service";
import { RechercheFournisseurs, fusionnerResultats } from "../../core/catalogue/recherche-articles";
import { filtrerArticles } from "../catalogue/choix-article";
import { IconComponent } from "../icon.component";
import { TotauxAffiches, TotauxDocumentComponent } from "../ventes/totaux-document";
import {
  GroupeLigne,
  OptionTva,
  RattachementLigne,
  SuiviAvoir,
  TvaLigne,
  coutTotal,
  creerLigne,
  debutDeGroupe,
  finDeGroupe,
  groupeProtege,
  memeTva,
  nouvelOrdre,
  synchroniserSousLignes,
  totauxEco,
  versLignesCalcul,
} from "./lignes";
import { versDecimaleLocale } from "../../core/i18n/nombres";

/** Information sur une ligne enregistrée (suivi des livraisons), par identifiant de ligne. */
export interface IndicationLigne {
  /** Texte affiché sous la désignation (« Cdé 3 · livré 2 · reste 1 »). */
  texte: string;
  /** Ligne reprise d'un autre document ou déjà livrée : article et unité ne changent plus. */
  articleFige: boolean;
  /** Ligne déjà livrée ou en préparation : elle ne se supprime pas. */
  suppressionInterdite: boolean;
  /** Commande déjà facturée : sa configuration se voit, elle ne se change plus (sa quantité,
   *  si : sixième audit). */
  configurationFigee?: boolean;
}

/** Colonnes saisissables, dans l'ordre de tabulation. */
type Colonne = "code" | "designation" | "quantite" | "unite" | "prixUnitaire" | "remise" | "tauxTva";

/** Taux proposés sans paramétrage (démonstration). */
export const OPTIONS_TVA_SIMPLES: OptionTva[] = [2000, 1000, 550, 0].map((taux) => ({
  id: null,
  taux,
  libelle: $localize`:Pourcentage:${versDecimaleLocale(String(taux / 100))}:valeur: %`,
}));

/** Libellé d'un taux dans les totaux : « TVA 20 % », ou le nom du taux (« Autoliquidation… »). */
export function libelleTotalTva(taux: number, libelle: string | null | undefined): string {
  if (libelle?.startsWith("TVA")) return libelle;
  if (libelle && !/^\d/.test(libelle)) return libelle;
  return $localize`:Ligne de total par taux de TVA:TVA ${versDecimaleLocale(String(taux / 100))}:taux: %`;
}

const POSITIONS: ConnectedPosition[] = [
  { originX: "start", originY: "bottom", overlayX: "start", overlayY: "top", offsetY: 4 },
  { originX: "start", originY: "top", overlayX: "start", overlayY: "bottom", offsetY: -4 },
];

/**
 * Grille de saisie des lignes d'un document (devis, facture…), au clavier :
 * - Tab / Maj+Tab : cellule suivante / précédente ;
 * - Entrée : même colonne, ligne suivante (une ligne est ajoutée en fin de grille) ;
 *   Maj+Entrée : retour à la ligne dans une désignation ;
 * - ↑ / ↓ : ligne précédente / suivante ;
 * - Alt+↑ / Alt+↓ : déplacer la ligne ; Ctrl+Suppr : supprimer la ligne.
 * Avec `articles`, la cellule Code cherche dans le catalogue (code ou désignation) : tant
 * que la liste est ouverte, ↑ ↓ Entrée et Échap la pilotent au lieu de la grille. Dès
 * 3 caractères, les articles des catalogues fournisseurs actifs s'ajoutent sous ceux de
 * « Mes articles », groupés par catalogue (étape C5b).
 * Les lignes se réordonnent aussi par glisser-déposer. Les totaux sont recalculés en direct.
 */
@Component({
  selector: "app-grille-lignes",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    ReactiveFormsModule,
    CdkDropList,
    CdkDrag,
    CdkDragHandle,
    CdkConnectedOverlay,
    CdkOverlayOrigin,
    CurrencyPipe,
    IconComponent,
    TotauxDocumentComponent,
  ],
  templateUrl: "./grille-lignes.component.html",
})
export class GrilleLignesComponent {
  private readonly hote = inject<ElementRef<HTMLElement>>(ElementRef);
  private readonly injector = inject(Injector);
  private readonly cataloguesFournisseurs = inject(CataloguesFournisseursService);
  private readonly rechercheFournisseurs = new RechercheFournisseurs((texte) => this.cataloguesFournisseurs.chercherPourLignes(texte));

  readonly lignes = input.required<FormArray<GroupeLigne>>();
  /** Taux proposés dans la colonne TVA. */
  readonly optionsTva = input<OptionTva[]>(OPTIONS_TVA_SIMPLES);
  /** Taux d'une nouvelle ligne. */
  readonly tvaParDefaut = input<TvaLigne>({ id: null, taux: 2000 });
  /** TVA imposée (catégorie comptable, franchise) : la colonne n'est plus modifiable. */
  readonly tvaVerrouillee = input(false);
  readonly remiseGlobale = input<RemiseGlobale>({ type: "aucune" });
  /** Retenue de garantie, en centièmes de %. */
  readonly retenueGarantie = input(0);
  /** Catalogue pour la recherche dans la cellule Code ; vide : saisie libre. */
  readonly articles = input<readonly ArticleResume[] | null>(null);
  /** Avec `articles` : chercher aussi dans les catalogues fournisseurs actifs. */
  readonly fournisseurs = input(true);
  /** Coût et marge sous les totaux. */
  readonly afficherMarge = input(false);
  /** Suivi des lignes enregistrées, par identifiant de ligne (`meta.id`). */
  readonly indications = input<ReadonlyMap<number, IndicationLigne>>(new Map());
  /** Bon de livraison, facture, avoir : unités offertes et articles obligatoires se saisissent
   *  (ce qui part, ce qui est facturé ou rendu) ; l'éco-contribution reste calculée. */
  readonly sousLignesSaisies = input(false);
  /** Avoir : l'éco-contribution d'une ligne peut être retirée (geste commercial). */
  readonly ecoSupprimable = input(false);
  /** Avoir : suivi des lignes (ligne facturée), par identifiant, pour l'éco-contribution reprise. */
  readonly suivisAvoir = input<ReadonlyMap<number, SuiviAvoir> | null>(null);
  /** Un article vient d'être choisi dans la cellule Code (le document peut ajuster prix et TVA). */
  readonly articleChoisi = output<{ index: number; article: ArticleResume }>();
  /** Une sous-ligne (unités offertes, article obligatoire) a été retirée : offre déclinée. */
  readonly sousLigneRetiree = output<{ parent: string; rattachement: RattachementLigne }>();
  /** Produit configuré (étape C7a) : rouvrir l'assistant, ou voir la configuration (ligne reprise). */
  readonly configurer = output<{ index: number; lectureSeule: boolean }>();
  /** Un texte sans article qui le porte se propose comme code de configuration (étape U5). */
  readonly lectureCodes = input(false);
  /** « Lire comme code de configuration » : le document le relit et ouvre l'assistant. */
  readonly codeSaisi = output<{ index: number; texte: string }>();

  /** Incrémenté à chaque changement des lignes. */
  private readonly version = signal(0);

  protected readonly resultat = computed(() => {
    this.version();
    return calculer(versLignesCalcul(this.lignes().getRawValue()), {
      remiseGlobale: this.remiseGlobale(),
      retenueGarantie: this.retenueGarantie(),
    });
  });

  protected readonly totaux = computed<TotauxAffiches>(() => {
    const r = this.resultat();
    return {
      totalBrutHt: r.totalBrutHt,
      remise: r.remiseGlobale,
      totalDeductionsHt: r.totalDeductionsHt,
      totalHt: r.totalHt,
      totalTva: r.totalTva,
      totalTtc: r.totalTtc,
      retenueGarantie: r.retenueGarantie,
      netAPayer: r.netAPayer,
      taux: r.taux.map((t) => ({ cle: `${t.cleTva}/${t.tauxTva}`, libelle: this.libelleTaux(t), netHt: t.netHt, tva: t.tva })),
      cout: this.afficherMarge() ? (this.version(), coutTotal(this.lignes().getRawValue())) : null,
      ...totauxEco(this.lignes().getRawValue(), r.totauxLignes),
    };
  });

  /** Articles configurables du catalogue (identifiants), pour l'action « Configurer ». */
  private readonly configurables = computed(() => new Set((this.articles() ?? []).filter((a) => a.configurable).map((a) => a.id)));

  protected readonly memeTva = memeTva;
  protected readonly textes = {
    produitConfigure: $localize`Produit configuré : reconfigurez-le, ou supprimez la ligne pour changer d'article.`,
    chercher: $localize`:Recherche d'un article par son code:Chercher…`,
    deplacer: (n: number) => $localize`Déplacer la ligne ${n}:numero:`,
    configurer: (n: number) => $localize`Configurer la ligne ${n}:numero:`,
    voirConfiguration: (n: number) => $localize`Voir la configuration de la ligne ${n}:numero:`,
    supprimer: (n: number) => $localize`Supprimer la ligne ${n}:numero:`,
  };
  protected readonly euros = euros;
  protected readonly positions = POSITIONS;

  /** Recherche d'article en cours dans la cellule Code d'une ligne. */
  protected readonly recherche = signal<{ index: number; texte: string; actif: number } | null>(null);
  protected readonly resultats = computed(() => {
    const r = this.recherche();
    const articles = this.articles();
    if (!r || !articles || !r.texte.trim()) return [];
    return fusionnerResultats(filtrerArticles(articles, r.texte), this.rechercheFournisseurs.pour(`${r.index}|${r.texte}`));
  });

  /** Aucun article ne correspond au texte tapé : il peut se lire comme code de configuration. */
  protected readonly codeLisible = computed(() => {
    const r = this.recherche();
    return this.lectureCodes() && !!r && r.texte.trim().length >= 2 && this.resultats().length === 0;
  });

  constructor() {
    effect((nettoyage) => {
      const abonnement = this.lignes().valueChanges.subscribe(() => {
        this.synchroniser();
        this.version.update((v) => v + 1);
      });
      this.synchroniser();
      this.version.update((v) => v + 1);
      nettoyage(() => abonnement.unsubscribe());
    });
  }

  private libelleTaux(t: TotalTaux): string {
    const option = this.optionsTva().find((o) => memeTva(o, { id: t.cleTva, taux: t.tauxTva }));
    return libelleTotalTva(t.tauxTva, option?.libelle);
  }

  /** Taux proposés pour une ligne : les options, plus son taux actuel s'il n'en fait plus partie. */
  protected options(ligne: GroupeLigne): OptionTva[] {
    const actuel = ligne.controls.tva.value;
    const options = this.optionsTva();
    if (options.some((o) => memeTva(o, actuel))) return options;
    return [...options, { ...actuel, libelle: $localize`:accord avec « taux »|Taux de TVA désactivé:${versDecimaleLocale(String(actuel.taux / 100))}:taux: % (désactivé)` }];
  }

  protected libelleTva(ligne: GroupeLigne): string {
    const tva = ligne.controls.tva.value;
    return this.optionsTva().find((o) => memeTva(o, tva))?.libelle ?? $localize`:Pourcentage:${versDecimaleLocale(String(tva.taux / 100))}:valeur: %`;
  }

  protected totalLigne(i: number): number | null {
    const total = this.resultat().totauxLignes[i];
    return total === null || total === undefined ? null : euros(total);
  }

  /** Sous-lignes alignées sur leur ligne (quantité, TVA, avancement), sans nouvel événement. */
  private synchroniser(): void {
    const avoir = this.suivisAvoir() ?? undefined;
    for (const [i, valeurs] of synchroniserSousLignes(this.lignes().getRawValue(), { avoir })) {
      this.lignes().at(i).patchValue(valeurs, { emitEvent: false });
    }
  }

  /** Rôle de sous-ligne d'une ligne (vide pour une ligne ordinaire). */
  protected rattachement(ligne: GroupeLigne): RattachementLigne | null {
    return ligne.controls.meta.value.rattachement;
  }

  /**
   * Action de configuration d'une ligne de premier niveau (étape C7a) : « configurer » une ligne
   * configurée (ou d'un article configurable) qui se modifie ; « voir » une ligne configurée
   * reprise d'un autre document, ou quand la grille ne cherche pas d'articles.
   */
  protected actionConfiguration(ligne: GroupeLigne): "configurer" | "voir" | null {
    const meta = ligne.controls.meta.value;
    if (meta.rattachement || ligne.controls.type.value !== "article") return null;
    const configurable = !!meta.configuration || (meta.articleId !== null && this.configurables().has(meta.articleId));
    if (!configurable) return null;
    const i = this.indication(ligne);
    if (this.articles() && !i?.articleFige && !i?.configurationFigee) return "configurer";
    return meta.configuration ? "voir" : null;
  }

  /** Éco-contribution et unités offertes : calculées, rien ne s'y saisit. */
  protected calculee(ligne: GroupeLigne): boolean {
    const r = this.rattachement(ligne);
    return r === "eco_contribution" || r === "quantite_offerte";
  }

  ajouter(type: TypeLigne, focaliser = true): void {
    this.lignes().push(creerLigne(type, this.tvaParDefaut()));
    if (focaliser) this.focaliser(this.lignes().length - 1, aUnMontant(type) ? "code" : "designation");
  }

  protected indication(ligne: GroupeLigne): IndicationLigne | null {
    const id = ligne.controls.meta.value.id;
    return id === null ? null : (this.indications().get(id) ?? null);
  }

  /** Quantité saisissable : jamais pour l'éco-contribution ; pour les autres sous-lignes, sur
   *  les bons de livraison, factures et avoirs. */
  protected quantiteFigee(ligne: GroupeLigne): boolean {
    const r = this.rattachement(ligne);
    return r === "eco_contribution" || (!!r && !this.sousLignesSaisies());
  }

  /** Une ligne (et ses sous-lignes) peut-elle être retirée ? */
  protected supprimable(i: number): boolean {
    const ligne = this.lignes().at(i);
    if (!ligne || ligne.controls.type.value === "deduction") return false;
    if (this.rattachement(ligne) === "eco_contribution" && !this.ecoSupprimable()) return false;
    return !groupeProtege(this.lignes().getRawValue(), i, (v) => v.meta.id !== null && !!this.indications().get(v.meta.id)?.suppressionInterdite);
  }

  /** Supprime une ligne et ses sous-lignes ; une éco-contribution ne se retire pas seule (sauf sur un avoir). */
  protected supprimer(i: number): void {
    if (!this.supprimable(i)) return;
    const ligne = this.lignes().at(i);
    const meta = ligne.controls.meta.value;
    const fin = finDeGroupe(this.lignes().getRawValue(), i);
    for (let k = fin - 1; k > i; k--) this.lignes().removeAt(k, { emitEvent: false });
    this.lignes().removeAt(i);
    if (meta.rattachement && meta.rattachement !== "eco_contribution" && meta.parent) {
      this.sousLigneRetiree.emit({ parent: meta.parent, rattachement: meta.rattachement });
    }
  }

  /** Applique un nouvel ordre des lignes (positions) en une fois. */
  private reordonner(ordre: number[]): void {
    const lignes = this.lignes();
    const controles = ordre.map((k) => lignes.at(k));
    if (controles.every((c, k) => c === lignes.at(k))) return;
    lignes.clear({ emitEvent: false });
    controles.forEach((c, k) => lignes.insert(k, c, { emitEvent: k === controles.length - 1 }));
  }

  /** Déplace le groupe (ligne et sous-lignes) de la ligne `i` d'un groupe vers le haut ou le bas ; rend sa nouvelle position. */
  protected deplacer(i: number, sens: -1 | 1): number {
    const v = this.lignes().getRawValue();
    const debut = debutDeGroupe(v, i);
    const fin = finDeGroupe(v, debut);
    const positions = v.map((_, k) => k);
    if (sens < 0) {
      if (debut === 0) return i;
      const precedent = debutDeGroupe(v, debut - 1);
      this.reordonner([...positions.slice(0, precedent), ...positions.slice(debut, fin), ...positions.slice(precedent, debut), ...positions.slice(fin)]);
      return precedent + (i - debut);
    }
    if (fin >= v.length) return i;
    const suivant = finDeGroupe(v, fin);
    this.reordonner([...positions.slice(0, debut), ...positions.slice(fin, suivant), ...positions.slice(debut, fin), ...positions.slice(suivant)]);
    return debut + (suivant - fin) + (i - debut);
  }

  protected deposer(evenement: CdkDragDrop<unknown>): void {
    if (evenement.previousIndex === evenement.currentIndex) return;
    this.reordonner(nouvelOrdre(this.lignes().getRawValue(), evenement.previousIndex, evenement.currentIndex));
  }

  // --- Recherche d'article dans la cellule Code --------------------------------

  protected rechercher(i: number, texte: string): void {
    const ligne = this.lignes().at(i);
    // Un produit configuré garde son code : une frappe effaçait sa configuration et ses
    // sous-lignes (audit) ; on le reconfigure, ou on supprime la ligne.
    if (!this.articles() || this.indication(ligne)?.articleFige || this.rattachement(ligne) || ligne.controls.meta.value.configuration) return;
    if (ligne.controls.type.value === "article") {
      // Le code ne correspond plus à l'article : la ligne devient une ligne libre, sans ses sous-lignes.
      const fin = finDeGroupe(this.lignes().getRawValue(), i);
      for (let k = fin - 1; k > i; k--) this.lignes().removeAt(k, { emitEvent: false });
      ligne.patchValue({ type: "libre", meta: { ...ligne.controls.meta.value, articleId: null, nature: null, configuration: null } });
    }
    this.recherche.set({ index: i, texte, actif: 0 });
    if (this.fournisseurs()) this.rechercheFournisseurs.demander(`${i}|${texte}`, texte);
  }

  protected clavierCode(e: KeyboardEvent, i: number): void {
    const r = this.recherche();
    const n = this.resultats().length;
    if (r?.index === i && e.key === "Enter" && this.codeLisible()) {
      e.preventDefault();
      e.stopPropagation();
      this.lireCode(i);
      return;
    }
    if (!r || r.index !== i || !n) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      this.recherche.set({ ...r, actif: (r.actif + (e.key === "ArrowDown" ? 1 : n - 1)) % n });
    } else if (e.key === "Enter") {
      this.choisirArticle(i, this.resultats()[r.actif].article);
    } else if (e.key === "Escape") {
      this.fermerRecherche();
    } else {
      return;
    }
    e.preventDefault();
    e.stopPropagation();
  }

  /** Le texte tapé, lu comme code de configuration par le document (étape U5). */
  protected lireCode(i: number): void {
    const texte = this.recherche()?.texte.trim();
    this.fermerRecherche();
    if (texte) this.codeSaisi.emit({ index: i, texte });
  }

  protected fermerRecherche(): void {
    this.recherche.set(null);
    this.rechercheFournisseurs.annuler();
  }

  protected choisirArticle(i: number, a: ArticleResume): void {
    const ligne = this.lignes().at(i);
    const tva = this.tvaVerrouillee()
      ? this.tvaParDefaut()
      : (this.optionsTva().find((o) => o.taux === a.tauxTva) ?? ligne.controls.tva.value);
    // Un article configurable n'a pas de prix catalogue : l'assistant le donne (étape C7a).
    ligne.patchValue({
      type: "article",
      code: a.code,
      designation: a.designation,
      unite: a.unite,
      prixUnitaire: a.configurable ? "" : depuisUnites(a.prixVente, 4),
      remise: "",
      tva,
      meta: { ...ligne.controls.meta.value, articleId: a.id, nature: a.nature, coutUnitaire: a.configurable ? null : a.cout, configuration: null },
    });
    this.fermerRecherche();
    this.articleChoisi.emit({ index: i, article: a });
    this.focaliser(i, "quantite");
  }

  // --- Clavier ----------------------------------------------------------------

  protected clavier(evenement: KeyboardEvent): void {
    const cible = evenement.target as HTMLElement;
    const colonne = cible.dataset["col"] as Colonne | undefined;
    const i = Number(cible.dataset["ligne"]);
    if (!colonne || Number.isNaN(i)) return;
    const nombre = this.lignes().length;
    const haut = evenement.key === "ArrowUp";
    const bas = evenement.key === "ArrowDown";

    if (evenement.altKey && (haut || bas)) {
      evenement.preventDefault();
      // Une ligne se déplace avec ses sous-lignes, d'un groupe à la fois.
      this.focaliser(this.deplacer(i, haut ? -1 : 1), colonne);
    } else if (evenement.ctrlKey && evenement.key === "Delete") {
      evenement.preventDefault();
      this.supprimer(i);
      const reste = this.lignes().length;
      if (reste > 0) this.focaliser(Math.min(i, reste - 1), colonne);
    } else if (evenement.key === "Enter" && !evenement.shiftKey && !evenement.ctrlKey && !evenement.altKey) {
      evenement.preventDefault();
      if (i === nombre - 1) this.ajouter("libre", false);
      this.focaliser(i + 1, colonne);
    } else if ((haut || bas) && cible.tagName === "INPUT") {
      evenement.preventDefault();
      const j = i + (haut ? -1 : 1);
      if (j >= 0 && j < nombre) this.focaliser(j, colonne);
    }
  }

  /** Donne le focus à une cellule (ou à la désignation si la ligne n'a pas cette colonne). */
  private focaliser(i: number, colonne: Colonne): void {
    afterNextRender(
      () => {
        const hote = this.hote.nativeElement;
        const el =
          hote.querySelector<HTMLInputElement>(`[data-ligne="${i}"][data-col="${colonne}"]`) ??
          hote.querySelector<HTMLInputElement>(`[data-ligne="${i}"][data-col="designation"]`);
        el?.focus();
        if (el instanceof HTMLInputElement) el.select();
      },
      { injector: this.injector },
    );
  }
}
