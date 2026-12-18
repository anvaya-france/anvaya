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
import { formaterNombre } from "../../core/i18n/nombres";
import { selonNombre } from "../../core/i18n/pluriel";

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
    <app-page-header
      title="Bibliothèque"
      i18n-title
      subtitle="Fournitures, main-d'œuvre et ouvrages, avec leurs prix de revient et de vente."
      i18n-subtitle
    >
      <button type="button" class="btn btn-secondary" data-bibliotheque="ajouter-depart" [cdkMenuTriggerFor]="menuDeparts">
        <app-icon name="download" class="size-4" />
        <ng-container i18n>Catalogue de départ</ng-container>
        <app-icon name="chevron-down" class="size-4" />
      </button>
      <a routerLink="/bibliotheque/nouveau" [queryParams]="{ nature: 'ouvrage' }" class="btn btn-secondary" data-bibliotheque="nouvel-ouvrage">
        <app-icon name="layout-dashboard" class="size-4" />
        <ng-container i18n="Bouton, article composé de fournitures et de main-d'œuvre">Nouvel ouvrage</ng-container>
      </a>
      <a routerLink="/operations-prix" [queryParams]="famillePourPrix()" class="btn btn-secondary" data-bibliotheque="operations-prix">
        <app-icon name="percent" class="size-4" />
        <ng-container i18n>Changer les prix…</ng-container>
      </a>
      <a routerLink="/bibliotheque/nouveau" class="btn btn-primary" data-bibliotheque="nouvel-article">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n>Nouvel article</ng-container>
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
        <ng-container i18n="Choix du catalogue affiché, le sien ou celui d'un fournisseur">Catalogue</ng-container>
        <select class="input w-auto py-1.5" data-bibliotheque="catalogue" [value]="catalogueChoisi() ?? ''" (change)="changerCatalogue($any($event.target).value)">
          <option value="" i18n>Mes articles</option>
          @for (c of fournisseurs.catalogues(); track c.id) {
            <option [value]="c.id" i18n="Catalogue d'un fournisseur">{{ c.nom // i18n(ph="catalogue") }} (fournisseur)</option>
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
        i18n-titreExport
        colonneDate="creeLe"
        placeholderRecherche="Code, désignation, référence, fournisseur…"
        i18n-placeholderRecherche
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
          <ng-container i18n="Case à cocher, articles archivés">Afficher les archivés</ng-container>
        </label>
        <div barre class="contents">
          @for (p of proprietesFiltrables(); track p.id) {
            <select
              class="input w-auto py-1.5 text-sm"
              [attr.aria-label]="aria.filtrerPar(p.nom)"
              [attr.data-filtre-propriete]="p.code"
              [value]="filtresProprietes()[p.code!] ?? ''"
              (change)="filtrerPropriete(p.code!, $any($event.target).value)"
            >
              <option value="" i18n="Filtre sur une propriété d'article, toutes les valeurs">{{ p.nom // i18n(ph="propriete") }} : tous</option>
              @if (p.typeDonnee === "liste") {
                @for (v of p.valeurs; track v.id) {
                  <option [value]="v.code">{{ v.libelle }}</option>
                }
              } @else {
                <option value="true" i18n="Filtre sur une propriété oui ou non">{{ p.nom // i18n(ph="propriete") }} : oui</option>
                <option value="false" i18n="Filtre sur une propriété oui ou non">{{ p.nom // i18n(ph="propriete") }} : non</option>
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
                <span class="ml-1.5 rounded-full bg-zinc-100 px-2 py-0.5 text-xs font-medium text-zinc-600" i18n="accord avec « article »|Badge d'un article archivé">Archivé</span>
              }
              @if (a.configurable) {
                <span class="ml-1.5 rounded-full bg-brand-50 px-2 py-0.5 text-xs font-medium text-brand-800 ring-1 ring-brand-200" data-configurable i18n="Badge d'un article chiffré par le configurateur">Configurable</span>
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
            <span class="text-sm text-zinc-500 italic" data-prix="sur-mesure" i18n="Prix d'un article configurable">Sur mesure</span>
          } @else if (a.surDemande) {
            <span class="text-sm text-zinc-500 italic" data-prix="sur-demande" i18n="Prix d'un article sans prix fixé">Sur demande</span>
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
            [attr.aria-label]="aria.actionsPour(a.designation)"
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
              <p class="mt-4 font-medium text-zinc-900" i18n>Votre bibliothèque est vide</p>
              <p class="mt-1 max-w-md text-sm text-zinc-500" i18n>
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
                  <ng-container i18n>Créer mon premier article</ng-container>
                </a>
              </div>
            </div>
          } @else {
            <p class="px-6 py-12 text-center text-sm text-zinc-500" i18n>Aucun article dans cette famille.</p>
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
          <app-icon name="arrow-right" class="size-4 text-zinc-400" /> <ng-container i18n="Action sur un article">Ouvrir</ng-container>
        </button>
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(a)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> <ng-container i18n="Action sur un article">Modifier</ng-container>
        </button>
        <button cdkMenuItem class="menu-item" data-action="dupliquer" (cdkMenuItemTriggered)="dupliquer(a)">
          <app-icon name="file-text" class="size-4 text-zinc-400" /> <ng-container i18n="Action sur un article">Dupliquer</ng-container>
        </button>
        @if (a.statut === 'archive') {
          <button cdkMenuItem class="menu-item" data-action="restaurer" (cdkMenuItemTriggered)="restaurer(a)">
            <app-icon name="rotate-ccw" class="size-4 text-zinc-400" /> <ng-container i18n="Action sur un article archivé">Restaurer</ng-container>
          </button>
        } @else {
          <button cdkMenuItem class="menu-item" data-action="archiver" (cdkMenuItemTriggered)="archiver(a)">
            <app-icon name="archive" class="size-4 text-zinc-400" /> <ng-container i18n="Action sur un article">Archiver</ng-container>
          </button>
        }
      </div>
    </ng-template>
  `,
})
export class BibliothequeComponent {
  /** Libellés accessibles avec une valeur : `aria-label` interpolé et balisé n'est pas rendu par Angular (docs/i18n.md). */
  protected readonly aria = {
    filtrerPar: (propriete: string | number) => $localize`:Filtre sur une propriété d'article:Filtrer par ${propriete}:propriete:`,
    actionsPour: (designation: string | number) => $localize`:Menu des actions d'un article:Actions pour ${designation}:designation:`,
  };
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
      const designation = a.designation;
      const actifs = fiche.utiliseDans.filter((o) => o.statut !== "archive");
      const n = actifs.length;
      const ouvrages = actifs.map((o) => $localize`:Nom d'un ouvrage cité dans une liste:« ${o.designation}:designation: »`).join(", ");
      const ok = await this.confirmation.confirmer({
        titre: $localize`Archiver cet article ?`,
        message: n
          ? selonNombre(n, {
              one: $localize`« ${designation}:designation: » entre dans ${n}:nombre: ouvrage : ${ouvrages}:ouvrages:. Il y restera, mais ne sera plus proposé.`,
              other: $localize`« ${designation}:designation: » entre dans ${n}:nombre: ouvrages : ${ouvrages}:ouvrages:. Il y restera, mais ne sera plus proposé.`,
            })
          : $localize`« ${designation}:designation: » ne sera plus proposé. Vous pourrez le restaurer à tout moment.`,
        libelleConfirmer: $localize`:Bouton qui confirme l'archivage:Archiver`,
      });
      if (!ok) return;
      await this.service.archiver(a.id);
      this.notifications.succes($localize`« ${designation}:designation: » a été archivé.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async restaurer(a: ArticleResume): Promise<void> {
    try {
      await this.service.restaurer(a.id);
      const designation = a.designation;
      this.notifications.succes($localize`« ${designation}:designation: » est de nouveau proposé.`);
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
      titre: $localize`:Catalogue de départ:Ajouter le catalogue « ${titre}:catalogue: » ?`,
      message: info
        ? $localize`:Catalogue de départ, après la description de son contenu:${info.description}:contenu: Ces articles seront enregistrés dans votre bibliothèque, à côté de vos articles existants. Les prix sont indicatifs, à adapter.`
        : $localize`:Catalogue de départ:Ces articles seront enregistrés dans votre bibliothèque, à côté de vos articles existants. Les prix sont indicatifs, à adapter.`,
      libelleConfirmer: $localize`:Bouton, catalogue de départ:Ajouter le catalogue`,
    });
    if (!ok) return;
    try {
      const bilan = await this.service.installerDepart(depart);
      const nom = bilan.nom;
      const n = bilan.articles;
      this.notifications.succes(
        selonNombre(n, {
          one: $localize`:Catalogue de départ:Catalogue « ${nom}:catalogue: » ajouté : ${n}:nombre: article.`,
          other: $localize`:Catalogue de départ:Catalogue « ${nom}:catalogue: » ajouté : ${n}:nombre: articles.`,
        }),
      );
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}

const COLONNES: ColonneListe<ArticleResume>[] = [
  { id: "code", libelle: $localize`:Colonne:Code`, valeur: (a) => a.code, largeur: "w-32" },
  {
    id: "designation",
    libelle: $localize`:Colonne:Désignation`,
    valeur: (a) => a.designation,
    // Recherche aussi le fournisseur principal, le code-barres et les références.
    recherche: (a) => [a.fournisseurPrincipal, a.codeBarre, ...(a.references ?? [])].filter((x) => x).join(" "),
    masquable: false,
  },
  { id: "famille", libelle: $localize`:Colonne, famille d'articles:Famille`, valeur: (a) => a.famille, visible: false },
  { id: "nature", libelle: $localize`:Colonne, nature d'article:Nature`, type: "statut", valeur: (a) => a.nature, texte: (a) => INFO_NATURE[a.nature].libelle },
  { id: "unite", libelle: $localize`:Colonne:Unité`, valeur: (a) => a.unite, largeur: "w-20" },
  { id: "cout", libelle: $localize`:Colonne:Coût HT`, type: "montant", decimales: 4, valeur: (a) => enEuros(a.cout) },
  { id: "prixVente", libelle: $localize`:Colonne:Prix HT`, type: "montant", decimales: 4, valeur: (a) => (a.surDemande ? null : enEuros(a.prixVente)) },
  { id: "marge", libelle: $localize`:Colonne:Marge %`, type: "nombre", valeur: (a) => (a.marge.tauxMarge === null ? null : a.marge.tauxMarge / 100) },
  { id: "tva", libelle: $localize`:Colonne, taux de TVA:TVA`, valeur: (a) => $localize`:Pourcentage:${formaterNombre(a.tauxTva / 100)}:valeur: %`, visible: false },
  { id: "fournisseur", libelle: $localize`:Colonne:Fournisseur principal`, valeur: (a) => a.fournisseurPrincipal, visible: false },
  { id: "codeBarre", libelle: $localize`:Colonne:Code-barres`, valeur: (a) => a.codeBarre, visible: false },
  { id: "creeLe", libelle: $localize`:Colonne, date de création d'un article:Ajouté le`, type: "date", valeur: (a) => a.creeLe, visible: false },
];

const FILTRES: FiltreRapide<ArticleResume>[] = [
  { id: "tous", libelle: $localize`:Filtre rapide, tous les articles:Tous`, filtre: () => true },
  ...NATURES.filter((n) => n.valeur !== "produit" && n.valeur !== "sous_traitance").map((n) => ({
    id: n.valeur,
    libelle: n.pluriel,
    filtre: (a: ArticleResume) => a.nature === n.valeur,
  })),
];
