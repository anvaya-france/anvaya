import { CurrencyPipe } from "@angular/common";
import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, computed, effect, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { compterParFamille, descendants } from "../../core/catalogue/arbre.logique";
import { DEPARTS, Depart } from "../../core/catalogue/departs";
import { ArticleResume, INFO_NATURE, NATURES, Propriete } from "../../core/catalogue/catalogue.model";
import { libelleValeur } from "../../core/catalogue/donnees-article";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import type { FamilleCatalogue } from "../../core/catalogue/catalogues-fournisseurs.model";
import { CataloguesFournisseursService } from "../../core/catalogue/catalogues-fournisseurs.service";
import { enEuros } from "../../core/catalogue/calcul-catalogue";
import { versErreurApp } from "../../core/commande";
import { IconComponent } from "../../shared/icon.component";
import { ArbreFamillesComponent, SelectionFamille } from "../../shared/catalogue/arbre-familles";
import { ArticlesCatalogueComponent } from "../../shared/catalogue/articles-catalogue";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective, CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";
import { localeCourante } from "../../core/i18n/langue";

/** Bibliothèque › Articles : familles à gauche, articles et ouvrages à droite. */
@Component({
  selector: "app-bibliotheque",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    CurrencyPipe,
    RouterLink,
    CdkMenu,
    CdkMenuItem,
    CdkMenuTrigger,
    IconComponent,
    PageHeaderComponent,
    ArbreFamillesComponent,
    ArticlesCatalogueComponent,
    ListeComponent,
    CelluleDirective,
    ActionsLigneDirective,
    ListeVideDirective,
  ],
  template: `
    <app-page-header title="Bibliothèque" subtitle="Fournitures, main-d'œuvre et ouvrages, avec leurs prix de revient et de vente.">
      <button type="button" class="btn btn-secondary" data-bibliotheque="ajouter-depart" [cdkMenuTriggerFor]="menuDeparts">
        <app-icon name="download" class="size-4" />
        Catalogue de départ
        <app-icon name="chevron-down" class="size-4" />
      </button>
      <a routerLink="/bibliotheque/nouveau" [queryParams]="{ nature: 'ouvrage' }" class="btn btn-secondary" data-bibliotheque="nouvel-ouvrage">
        <app-icon name="layout-dashboard" class="size-4" />
        Nouvel ouvrage
      </a>
      <a routerLink="/operations-prix" [queryParams]="famillePourPrix()" class="btn btn-secondary" data-bibliotheque="operations-prix">
        <app-icon name="percent" class="size-4" />
        Changer les prix…
      </a>
      <a routerLink="/bibliotheque/nouveau" class="btn btn-primary" data-bibliotheque="nouvel-article">
        <app-icon name="plus" class="size-4" />
        Nouvel article
      </a>
    </app-page-header>

    @if (service.erreur(); as message) {
      <div class="mb-4 flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">
        <app-icon name="alert-circle" class="size-5 text-amber-600" />
        <p>{{ message }}</p>
      </div>
    }

    @if (fournisseurs.catalogues().length) {
      <label class="mb-4 inline-flex items-center gap-2 text-sm text-zinc-600">
        Catalogue
        <select class="input w-auto py-1.5" data-bibliotheque="catalogue" [value]="catalogueChoisi() ?? ''" (change)="changerCatalogue($any($event.target).value)">
          <option value="">Mes articles</option>
          @for (c of fournisseurs.catalogues(); track c.id) {
            <option [value]="c.id">{{ c.nom }} (fournisseur)</option>
          }
        </select>
      </label>
    }

    @if (catalogueChoisi(); as id) {
      <app-articles-catalogue [catalogueId]="id" [familles]="famillesCatalogue()" />
    } @else {
    <div class="grid items-start gap-6 lg:grid-cols-[15rem_1fr]">
      <app-arbre-familles
        [familles]="service.familles()"
        [nombres]="nombres()"
        [sansFamille]="sansFamille()"
        [(selection)]="famille"
      />
      <app-liste
        class="min-w-0"
        cle="articles"
        titreExport="Articles"
        colonneDate="creeLe"
        placeholderRecherche="Code, désignation, référence, fournisseur…"
        [colonnes]="colonnes()"
        [lignes]="lignes()"
        [cleLigne]="cle"
        [filtresRapides]="filtres"
        [chargement]="service.chargement()"
        [ouvrable]="true"
        (ouvrir)="ouvrir($event)"
      >
        <label barre class="inline-flex cursor-pointer items-center gap-2 px-1 text-sm text-zinc-600">
          <input
            type="checkbox"
            class="size-4 accent-brand-600"
            data-articles="archives"
            [checked]="service.inclureArchives()"
            (change)="service.charger($any($event.target).checked)"
          />
          Afficher les archivés
        </label>
        <div barre class="contents">
          @for (p of proprietesFiltrables(); track p.id) {
            <select
              class="input w-auto py-1.5 text-sm"
              [attr.aria-label]="'Filtrer par ' + p.nom"
              [attr.data-filtre-propriete]="p.code"
              [value]="filtresProprietes()[p.code!] ?? ''"
              (change)="filtrerPropriete(p.code!, $any($event.target).value)"
            >
              <option value="">{{ p.nom }} : tous</option>
              @if (p.typeDonnee === "liste") {
                @for (v of p.valeurs; track v.id) {
                  <option [value]="v.code">{{ v.libelle }}</option>
                }
              } @else {
                <option value="true">{{ p.nom }} : oui</option>
                <option value="false">{{ p.nom }} : non</option>
              }
            </select>
          }
        </div>

        <ng-template appCellule="designation" let-a>
          <div class="flex items-center gap-3" [class.opacity-60]="a.statut === 'archive'">
          @if (a.imageId) {
            <img class="size-8 shrink-0 rounded object-cover ring-1 ring-zinc-200" [src]="service.urlMedia(a.imageId)" alt="" loading="lazy" decoding="async" data-vignette />
          }
          <div>
            <p class="font-medium text-zinc-900"><a
                [routerLink]="['/bibliotheque', a.id]"
                class="hover:text-brand-700 hover:underline"
                data-article-lien
                (click)="$event.stopPropagation()"
              >{{ a.designation }}</a>
              @if (a.statut === 'archive') {
                <span class="ml-1.5 rounded-full bg-zinc-100 px-2 py-0.5 text-xs font-medium text-zinc-600">Archivé</span>
              }
              @if (a.configurable) {
                <span class="ml-1.5 rounded-full bg-brand-50 px-2 py-0.5 text-xs font-medium text-brand-800 ring-1 ring-brand-200" data-configurable>Configurable</span>
              }
            </p>
            @if (a.famille) {
              <p class="text-xs text-zinc-500">{{ a.famille }}</p>
            }
          </div>
          </div>
        </ng-template>
        <ng-template appCellule="prixVente" let-a>
          @if (a.configurable) {
            <span class="text-sm text-zinc-500 italic" data-prix="sur-mesure">Sur mesure</span>
          } @else if (a.surDemande) {
            <span class="text-sm text-zinc-500 italic" data-prix="sur-demande">Sur demande</span>
          } @else {
            {{ enEuros(a.prixVente) | currency: "EUR" : "symbol" : "1.2-4" }}
          }
        </ng-template>
        <ng-template appCellule="nature" let-a>
          <span class="rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap" [class]="info(a).badge">{{ info(a).libelle }}</span>
        </ng-template>

        <ng-template appActionsLigne let-a>
          <button
            type="button"
            class="btn-icon"
            [attr.aria-label]="'Actions pour ' + a.designation"
            [cdkMenuTriggerFor]="menuLigne"
            [cdkMenuTriggerData]="{ $implicit: a }"
          >
            <app-icon name="more-horizontal" class="size-5" />
          </button>
        </ng-template>

        <ng-template appListeVide>
          @if (service.articles().length === 0 && !service.chargement()) {
            <div class="flex flex-col items-center px-6 py-16 text-center">
              <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
                <app-icon name="library" class="size-6" />
              </span>
              <p class="mt-4 font-medium text-zinc-900">Votre bibliothèque est vide</p>
              <p class="mt-1 max-w-md text-sm text-zinc-500">
                Créez vos fournitures, votre main-d'œuvre et vos ouvrages, ou partez d'un ou plusieurs catalogues de départ
                (prix indicatifs, à adapter).
              </p>
              <div class="mt-5 flex max-w-2xl flex-wrap justify-center gap-2">
                @for (x of departs; track x.code) {
                  <button
                    type="button"
                    class="btn btn-secondary"
                    [title]="x.description"
                    [attr.data-bibliotheque]="x.code === 'menuiserie' ? 'exemple' : 'exemple-' + x.code"
                    (click)="installerDepart(x.code)"
                  >
                    {{ x.titre }}
                  </button>
                }
                <a routerLink="/bibliotheque/nouveau" class="btn btn-primary">
                  <app-icon name="plus" class="size-4" />
                  Créer mon premier article
                </a>
              </div>
            </div>
          } @else {
            <p class="px-6 py-12 text-center text-sm text-zinc-500">Aucun article dans cette famille.</p>
          }
        </ng-template>
      </app-liste>
    </div>
    }

    <ng-template #menuDeparts>
      <div cdkMenu class="menu max-w-sm">
        @for (x of departs; track x.code) {
          <button cdkMenuItem class="menu-item flex-col items-start" [attr.data-depart]="x.code" (cdkMenuItemTriggered)="installerDepart(x.code)">
            <span class="font-medium text-zinc-900">{{ x.titre }}</span>
            <span class="text-xs text-zinc-500">{{ x.description }}</span>
          </button>
        }
      </div>
    </ng-template>

    <ng-template #menuLigne let-a>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="ouvrir" (cdkMenuItemTriggered)="ouvrir(a)">
          <app-icon name="arrow-right" class="size-4 text-zinc-400" /> Ouvrir
        </button>
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(a)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> Modifier
        </button>
        <button cdkMenuItem class="menu-item" data-action="dupliquer" (cdkMenuItemTriggered)="dupliquer(a)">
          <app-icon name="file-text" class="size-4 text-zinc-400" /> Dupliquer
        </button>
        @if (a.statut === 'archive') {
          <button cdkMenuItem class="menu-item" data-action="restaurer" (cdkMenuItemTriggered)="restaurer(a)">
            <app-icon name="rotate-ccw" class="size-4 text-zinc-400" /> Restaurer
          </button>
        } @else {
          <button cdkMenuItem class="menu-item" data-action="archiver" (cdkMenuItemTriggered)="archiver(a)">
            <app-icon name="archive" class="size-4 text-zinc-400" /> Archiver
          </button>
        }
      </div>
    </ng-template>
  `,
})
export class BibliothequeComponent {
  protected readonly enEuros = enEuros;
  protected readonly service = inject(CatalogueService);
  private readonly router = inject(Router);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);

  protected readonly famille = signal<SelectionFamille>("toutes");
  /** « Changer les prix… » (étape U6) : la famille ouverte devient la sélection de l'opération. */
  protected readonly famillePourPrix = computed(() => {
    const f = this.famille();
    return typeof f === "number" ? { famille: f } : {};
  });
  protected readonly info = (a: ArticleResume) => INFO_NATURE[a.nature];
  protected readonly cle = (a: ArticleResume) => a.id;

  protected readonly nombres = computed(() => compterParFamille(this.service.articles()));
  protected readonly sansFamille = computed(() => this.service.articles().filter((a) => a.familleId === null).length);
  /** Propriétés filtrables (liste, oui/non) : un filtre chacune ; valeur choisie par code. */
  protected readonly proprietesFiltrables = computed(() =>
    this.service.proprietes().filter((p) => p.filtrable && (p.typeDonnee === "liste" || p.typeDonnee === "booleen")),
  );
  protected readonly filtresProprietes = signal<Record<string, string>>({});

  protected readonly lignes = computed(() => {
    const choix = this.famille();
    const filtres = Object.entries(this.filtresProprietes()).filter(([, v]) => v);
    const articles = this.service.articles().filter((a) => filtres.every(([code, v]) => a.proprietes?.[code] === v));
    if (choix === "toutes") return articles;
    if (choix === "sans") return articles.filter((a) => a.familleId === null);
    const familles = descendants(this.service.familles(), choix);
    return articles.filter((a) => a.familleId !== null && familles.has(a.familleId));
  });

  protected filtrerPropriete(code: string, valeur: string): void {
    this.filtresProprietes.update((f) => ({ ...f, [code]: valeur }));
  }

  /** Colonnes, plus une colonne (masquée) par propriété filtrable. */
  protected readonly colonnes = computed<ColonneListe<ArticleResume>[]>(() => [
    ...COLONNES,
    ...this.service
      .proprietes()
      .filter((p) => p.filtrable)
      .map(
        (p: Propriete): ColonneListe<ArticleResume> => ({
          id: `prop-${p.code}`,
          libelle: p.nom,
          valeur: (a) => libelleValeur(p, a.proprietes?.[p.code!]) || null,
          visible: false,
        }),
      ),
  ]);

  protected readonly filtres: FiltreRapide<ArticleResume>[] = FILTRES;

  /** Catalogues fournisseurs (étape C5a) : la Bibliothèque peut les parcourir. */
  protected readonly fournisseurs = inject(CataloguesFournisseursService);
  protected readonly catalogueChoisi = toSignal(inject(ActivatedRoute).queryParamMap.pipe(map((p) => Number(p.get("catalogue")) || null)), {
    initialValue: null,
  });
  protected readonly famillesCatalogue = signal<FamilleCatalogue[]>([]);

  constructor() {
    void this.service.charger();
    void this.fournisseurs.charger();
    effect(() => {
      const id = this.catalogueChoisi();
      this.famillesCatalogue.set([]);
      if (id) void this.fournisseurs.familles(id).then((f) => this.famillesCatalogue.set(f));
    });
  }

  protected changerCatalogue(valeur: string): void {
    void this.router.navigate(["/bibliotheque"], { queryParams: { catalogue: valeur || null } });
  }

  protected ouvrir(a: ArticleResume): void {
    void this.router.navigate(["/bibliotheque", a.id]);
  }

  protected modifier(a: ArticleResume): void {
    void this.router.navigate(["/bibliotheque", a.id, "modifier"]);
  }

  protected dupliquer(a: ArticleResume): void {
    void this.router.navigate(["/bibliotheque/nouveau"], { queryParams: { depuis: a.id } });
  }

  protected async archiver(a: ArticleResume): Promise<void> {
    try {
      const fiche = await this.service.lire(a.id);
      const ouvrages = fiche.utiliseDans.filter((o) => o.statut !== "archive").map((o) => `« ${o.designation} »`);
      const ok = await this.confirmation.confirmer({
        titre: "Archiver cet article ?",
        message: ouvrages.length
          ? `« ${a.designation} » entre dans ${ouvrages.length} ouvrage(s) : ${ouvrages.join(", ")}. Il y restera, mais ne sera plus proposé.`
          : `« ${a.designation} » ne sera plus proposé. Vous pourrez le restaurer à tout moment.`,
        libelleConfirmer: "Archiver",
      });
      if (!ok) return;
      await this.service.archiver(a.id);
      this.notifications.succes(`« ${a.designation} » a été archivé.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async restaurer(a: ArticleResume): Promise<void> {
    try {
      await this.service.restaurer(a.id);
      this.notifications.succes(`« ${a.designation} » est de nouveau proposé.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected readonly departs = DEPARTS;

  /**
   * Ajoute un catalogue de départ à côté des articles existants (refusé s'il est déjà là),
   * après confirmation : le clic seul n'enregistre rien.
   */
  protected async installerDepart(depart: Depart): Promise<void> {
    const info = DEPARTS.find((d) => d.code === depart);
    const titre = info?.titre ?? depart;
    const ok = await this.confirmation.confirmer({
      titre: `Ajouter le catalogue « ${titre} » ?`,
      message:
        `${info ? `${info.description} ` : ""}Ces articles seront enregistrés dans votre bibliothèque, à côté de vos articles ` +
        "existants. Les prix sont indicatifs, à adapter.",
      libelleConfirmer: "Ajouter le catalogue",
    });
    if (!ok) return;
    try {
      const bilan = await this.service.installerDepart(depart);
      this.notifications.succes(`Catalogue « ${bilan.nom} » ajouté : ${bilan.articles} articles.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}

const COLONNES: ColonneListe<ArticleResume>[] = [
  { id: "code", libelle: "Code", valeur: (a) => a.code, largeur: "w-32" },
  {
    id: "designation",
    libelle: "Désignation",
    valeur: (a) => a.designation,
    // Recherche aussi le fournisseur principal, le code-barres et les références.
    recherche: (a) => [a.fournisseurPrincipal, a.codeBarre, ...(a.references ?? [])].filter((x) => x).join(" "),
    masquable: false,
  },
  { id: "famille", libelle: "Famille", valeur: (a) => a.famille, visible: false },
  { id: "nature", libelle: "Nature", type: "statut", valeur: (a) => a.nature, texte: (a) => INFO_NATURE[a.nature].libelle },
  { id: "unite", libelle: "Unité", valeur: (a) => a.unite, largeur: "w-20" },
  { id: "cout", libelle: "Coût HT", type: "montant", decimales: 4, valeur: (a) => enEuros(a.cout) },
  { id: "prixVente", libelle: "Prix HT", type: "montant", decimales: 4, valeur: (a) => (a.surDemande ? null : enEuros(a.prixVente)) },
  { id: "marge", libelle: "Marge %", type: "nombre", valeur: (a) => (a.marge.tauxMarge === null ? null : a.marge.tauxMarge / 100) },
  { id: "tva", libelle: "TVA", valeur: (a) => `${(a.tauxTva / 100).toLocaleString(localeCourante())} %`, visible: false },
  { id: "fournisseur", libelle: "Fournisseur principal", valeur: (a) => a.fournisseurPrincipal, visible: false },
  { id: "codeBarre", libelle: "Code-barres", valeur: (a) => a.codeBarre, visible: false },
  { id: "creeLe", libelle: "Ajouté le", type: "date", valeur: (a) => a.creeLe, visible: false },
];

const FILTRES: FiltreRapide<ArticleResume>[] = [
  { id: "tous", libelle: "Tous", filtre: () => true },
  ...NATURES.filter((n) => n.valeur !== "produit" && n.valeur !== "sous_traitance").map((n) => ({
    id: n.valeur,
    libelle: n.pluriel,
    filtre: (a: ArticleResume) => a.nature === n.valeur,
  })),
];
