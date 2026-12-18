import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, effect, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { depuisUnites } from "../../core/calcul/calcul";
import { listeVersTexte } from "../../core/catalogue/baremes";
import {
  ArticleDetail,
  BaremeDetail,
  ConditionGrille,
  INFO_NATURE,
  LIBELLES_CHAMPS_ARTICLE,
  LIBELLES_FILIERE,
  LIBELLES_MODE_PRIX,
  LIBELLES_OPERATEUR,
  LIBELLES_SOURCE_COUT,
  LIBELLES_TYPE_ASSOCIATION,
  LIBELLES_TYPE_REFERENCE,
  MediaArticle,
  ProprieteArticle,
} from "../../core/catalogue/catalogue.model";
import { libelleValeur } from "../../core/catalogue/donnees-article";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { coefficientLisible, enEuros, pourcent } from "../../core/catalogue/calcul-catalogue";
import { versErreurApp } from "../../core/commande";
import { initiales } from "../../core/utils";
import { IconComponent } from "../../shared/icon.component";
import { MediasArticleComponent } from "../../shared/catalogue/medias-article";
import { SimulateurPrixComponent } from "../../shared/catalogue/simulateur-prix";
import { EnteteFicheComponent } from "../../shared/tiers/entete-fiche";
import { HistoriqueAuditComponent } from "../../shared/tiers/historique-audit";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";
import { Onglet, OngletsComponent } from "../../shared/ui/onglets";
import { DateAppPipe } from "../../core/i18n/dates";

/** Fiche d'un article ou d'un ouvrage (`/bibliotheque/:id`). */
/** Une ligne du tableau des barèmes : quand elle joue, et ce qu'elle donne. */
interface LigneBaremeAffichee {
  quand: string;
  prix: number | null;
  remise: number | null;
  formule: string | null;
}

/** « client.tarif égal à Collectivités », « quantite entre 2 et 10 », « ouverture dans la liste (ob; fixe) ». */
function conditionLisible(c: ConditionGrille): string {
  const op = LIBELLES_OPERATEUR[c.operateur];
  if (c.operateur === "entre") return `${c.operande} entre ${c.valeur} et ${c.valeurMax ?? "…"}`;
  if (c.operateur === "dans") return `${c.operande} ${op} (${listeVersTexte(c.valeur)})`;
  return `${c.operande} ${op} ${c.valeur}`;
}

@Component({
  selector: "app-fiche-article",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    DateAppPipe,
    CurrencyPipe,
    RouterLink,
    IconComponent,
    EnteteFicheComponent,
    OngletsComponent,
    HistoriqueAuditComponent,
    SimulateurPrixComponent,
    MediasArticleComponent,
  ],
  templateUrl: "./fiche-article.component.html",
})
export class FicheArticleComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly service = inject(CatalogueService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);

  protected readonly id = toSignal(this.route.paramMap.pipe(map((p) => Number(p.get("id")))), { requireSync: true });
  protected readonly fiche = signal<ArticleDetail | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly onglet = signal("informations");
  protected readonly version = signal(0);

  protected readonly enEuros = enEuros;
  protected readonly pourcent = pourcent;
  protected readonly coefficientLisible = coefficientLisible;
  protected readonly libellesMode = LIBELLES_MODE_PRIX;
  protected readonly libellesSourceCout = LIBELLES_SOURCE_COUT;
  protected readonly libellesChamps = LIBELLES_CHAMPS_ARTICLE;
  protected readonly libellesReference = LIBELLES_TYPE_REFERENCE;
  protected readonly libellesAssociation = LIBELLES_TYPE_ASSOCIATION;
  protected readonly libellesFiliere = LIBELLES_FILIERE;
  protected readonly qte = (q: number) => depuisUnites(q, 3);
  protected readonly pct = (p: number) => depuisUnites(p, 2);

  /** Barèmes de vente (prix pour tous) puis d'achat. */
  protected readonly groupesBaremes = computed(() => {
    const baremes = this.fiche()?.baremes ?? [];
    return [
      { sorte: "vente", titre: "Prix pour tous les clients", baremes: baremes.filter((b) => b.sorte === "vente") },
      { sorte: "achat", titre: "Barèmes d'achat", baremes: baremes.filter((b) => b.sorte === "achat") },
    ];
  });

  /** Lignes d'un barème : ses lignes de grille, ses paliers, sinon son prix ou sa remise. */
  protected lignesBareme(b: BaremeDetail, unite: string | null): LigneBaremeAffichee[] {
    if (b.lignes.length) {
      return b.lignes.map((l) => ({
        quand: l.conditions.length ? l.conditions.map(conditionLisible).join(" et ") : "toujours",
        prix: l.formule ? null : l.prix,
        remise: l.remise,
        formule: l.formule ? (l.prix !== null ? `${l.formule} (prix_base ${depuisUnites(l.prix, 4)} €)` : l.formule) : null,
      }));
    }
    if (b.paliers.length) {
      return b.paliers.map((p) => ({ quand: `dès ${this.qte(p.quantiteMin)} ${unite ?? ""}`.trim(), prix: p.prix, remise: p.remise, formule: null }));
    }
    return [{ quand: "-", prix: b.prix, remise: b.remise, formule: null }];
  }

  protected readonly info = computed(() => {
    const f = this.fiche();
    return f ? INFO_NATURE[f.nature] : null;
  });
  protected readonly initiales = computed(() => initiales(this.fiche()?.designation ?? ""));
  /** Image principale embarquée, à la place des initiales. */
  protected readonly imagePrincipale = computed(() => {
    const m = this.fiche()?.medias.find((x) => x.role === "principal" && !x.url);
    return m ? this.service.urlMedia(m.mediaId) : null;
  });
  /** Propriétés regroupées (sans groupe d'abord). */
  protected readonly groupesProprietes = computed(() => {
    const groupes = new Map<string, ProprieteArticle[]>();
    for (const p of this.fiche()?.proprietes ?? []) groupes.set(p.groupe ?? "", [...(groupes.get(p.groupe ?? "") ?? []), p]);
    return [...groupes.entries()].map(([nom, proprietes]) => ({ nom, proprietes }));
  });
  protected readonly onglets = computed<Onglet[]>(() => {
    const f = this.fiche();
    if (!f) return [];
    return [
      { id: "informations", libelle: "Informations" },
      ...(f.nature === "ouvrage" ? [{ id: "composition", libelle: "Composition", nombre: f.composants.length }] : []),
      { id: "prix", libelle: "Prix", nombre: f.prixParticuliers.length + f.baremes.length },
      ...(f.nature === "ouvrage" ? [] : [{ id: "fournisseurs", libelle: "Fournisseurs", nombre: f.fournisseurs.length }]),
      { id: "utilise", libelle: "Utilisé dans", nombre: f.utiliseDans.length },
      { id: "medias", libelle: "Médias", nombre: f.medias.length },
      { id: "lies", libelle: "Articles liés", nombre: f.associations.length + f.lieesDepuis.length },
      { id: "historique", libelle: "Historique" },
    ];
  });

  constructor() {
    effect(() => {
      void this.charger(this.id());
    });
  }

  private async charger(id: number): Promise<void> {
    try {
      this.fiche.set(await this.service.lire(id));
      this.erreur.set(null);
    } catch (e) {
      this.fiche.set(null);
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected valeurLisible(p: ProprieteArticle): string {
    if (p.typeDonnee === "liste") return p.libelle ?? p.valeur ?? "";
    return libelleValeur({ typeDonnee: p.typeDonnee, valeurs: [], unite: p.unite }, p.valeur);
  }

  /** Médias changés depuis l'onglet : la fiche et l'historique suivent. */
  protected mediasChanges(medias: MediaArticle[]): void {
    const f = this.fiche();
    if (f) this.fiche.set({ ...f, medias });
    this.version.update((v) => v + 1);
  }

  protected dimensions(f: ArticleDetail): string {
    return [f.longueur, f.largeur, f.epaisseur].filter((d) => d !== null).join(" × ");
  }

  protected origineCompte(origine: string, source: string | null): string {
    if (origine === "article") return "propre à l'article";
    if (origine === "famille") return `hérité de la famille « ${source} »`;
    return "compte par défaut de la nature";
  }

  protected async archiver(): Promise<void> {
    const f = this.fiche();
    if (!f) return;
    const ouvrages = f.utiliseDans.filter((o) => o.statut !== "archive").map((o) => `« ${o.designation} »`);
    const ok = await this.confirmation.confirmer({
      titre: "Archiver cet article ?",
      message: ouvrages.length
        ? `« ${f.designation} » entre dans ${ouvrages.length} ouvrage(s) : ${ouvrages.join(", ")}. Il y restera, mais ne sera plus proposé.`
        : `« ${f.designation} » ne sera plus proposé. Vous pourrez le restaurer à tout moment.`,
      libelleConfirmer: "Archiver",
    });
    if (ok) await this.changerArchive(() => this.service.archiver(f.id), `« ${f.designation} » a été archivé.`);
  }

  protected async restaurer(): Promise<void> {
    const f = this.fiche();
    if (f) await this.changerArchive(() => this.service.restaurer(f.id), `« ${f.designation} » est de nouveau proposé.`);
  }

  private async changerArchive(action: () => Promise<void>, message: string): Promise<void> {
    try {
      await action();
      await this.charger(this.id());
      this.version.update((v) => v + 1);
      this.notifications.succes(message);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
