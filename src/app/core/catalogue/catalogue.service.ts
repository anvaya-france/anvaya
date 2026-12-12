import { Injectable, computed, signal } from "@angular/core";
import { convertFileSrc } from "@tauri-apps/api/core";

import { MESSAGE_HORS_TAURI, appeler, baseDisponible, versErreurApp } from "../commande";
import type { Depart } from "./departs";
import {
  ArticleDetail,
  ArticleDuFournisseur,
  ArticleResume,
  DetailPrix,
  EcoContribution,
  FamilleArticle,
  MediaArticle,
  PrixDuCatalogue,
  PrixPropose,
  Propriete,
  RegleDePrix,
  RegleValidation,
  SaisieArticle,
  Unite,
} from "./catalogue.model";

/** Accès au catalogue (commandes Rust de src-tauri/src/catalogue). */
@Injectable({ providedIn: "root" })
export class CatalogueService {
  readonly disponible = baseDisponible;

  readonly unites = signal<Unite[]>([]);
  readonly familles = signal<FamilleArticle[]>([]);
  readonly articles = signal<ArticleResume[]>([]);
  /** Propriétés des articles et barème d'éco-contribution (étape C4a). */
  readonly proprietes = signal<Propriete[]>([]);
  readonly ecoContributions = signal<EcoContribution[]>([]);
  readonly chargement = signal(false);
  readonly erreur = signal<string | null>(null);
  readonly inclureArchives = signal(false);

  readonly unitesActives = computed(() => this.unites().filter((u) => u.actif));

  /** Articles des catalogues fournisseurs déjà rencontrés (choisis, composants d'un ouvrage
   *  ouvert), au format de « Mes articles » : unité, coût et prix en direct (étape C5b). */
  readonly articlesFournisseurs = signal<ReadonlyMap<number, ArticleResume>>(new Map());
  /** « Mes articles » puis les articles fournisseurs connus. */
  readonly articlesEtFournisseurs = computed(() => [...this.articles(), ...this.articlesFournisseurs().values()]);

  connaitreFournisseurs(articles: readonly ArticleResume[]): void {
    if (!articles.length) return;
    this.articlesFournisseurs.update((connus) => {
      const suite = new Map(connus);
      for (const a of articles) suite.set(a.id, a);
      return suite;
    });
  }

  /** Charge unités, familles et articles (liste et listes de choix). */
  async charger(inclureArchives = this.inclureArchives()): Promise<void> {
    this.inclureArchives.set(inclureArchives);
    if (!this.disponible) {
      this.erreur.set(MESSAGE_HORS_TAURI);
      return;
    }
    this.chargement.set(true);
    try {
      const [unites, familles, articles, proprietes, eco] = await Promise.all([
        appeler<Unite[]>("lister_unites"),
        appeler<FamilleArticle[]>("lister_familles_articles"),
        appeler<ArticleResume[]>("lister_articles", { inclureArchives }),
        appeler<Propriete[]>("lister_proprietes"),
        appeler<EcoContribution[]>("lister_eco_contributions"),
      ]);
      this.unites.set(unites);
      this.familles.set(familles);
      this.articles.set(articles);
      this.proprietes.set(proprietes);
      this.ecoContributions.set(eco);
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  async chargerReferentiels(): Promise<void> {
    if (!this.disponible) return;
    const [unites, familles, proprietes, eco] = await Promise.all([
      appeler<Unite[]>("lister_unites"),
      appeler<FamilleArticle[]>("lister_familles_articles"),
      appeler<Propriete[]>("lister_proprietes"),
      appeler<EcoContribution[]>("lister_eco_contributions"),
    ]);
    this.unites.set(unites);
    this.familles.set(familles);
    this.proprietes.set(proprietes);
    this.ecoContributions.set(eco);
  }

  // --- Articles ------------------------------------------------------------------
  lire = (id: number) => appeler<ArticleDetail>("lire_article", { id });
  creer = (article: SaisieArticle) => appeler<ArticleDetail>("creer_article", { article });
  modifier = (id: number, article: SaisieArticle) => appeler<ArticleDetail>("modifier_article", { id, article });

  async archiver(id: number): Promise<void> {
    await appeler<void>("archiver_article", { id });
    await this.charger();
  }

  async restaurer(id: number): Promise<void> {
    await appeler<void>("restaurer_article", { id });
    await this.charger();
  }

  /** Catalogue de départ (étapes G2 et G3) ; refusé s'il est déjà installé. */
  async installerDepart(depart: Depart): Promise<{ nom: string; articles: number }> {
    const bilan = await appeler<{ nom: string; articles: number }>("installer_catalogue_depart", { depart });
    await this.charger();
    return bilan;
  }

  async installerExemple(): Promise<{ familles: number; articles: number }> {
    const bilan = await appeler<{ familles: number; articles: number }>("installer_catalogue_exemple");
    await this.charger();
    return bilan;
  }

  proposerPrix = (articleId: number, contexte: { clientId: number | null; tarifId: number | null; date: string | null }, quantite: number) =>
    appeler<PrixPropose>("proposer_prix", { articleId, contexte, quantite });

  listerPrixParticuliers = (tarifId: number | null, enCours: boolean) =>
    appeler<PrixDuCatalogue[]>("lister_prix_particuliers", { tarifId, enCours });

  listerArticlesFournisseur = (fournisseurId: number) =>
    appeler<ArticleDuFournisseur[]>("lister_articles_fournisseur", { fournisseurId });

  // --- Familles et unités -----------------------------------------------------------
  async enregistrerFamille(famille: FamilleArticle): Promise<number> {
    const id = await appeler<number>("enregistrer_famille_article", { famille });
    await this.chargerReferentiels();
    return id;
  }
  async supprimerFamille(id: number): Promise<void> {
    await appeler<void>("supprimer_famille_article", { id });
    await this.chargerReferentiels();
  }
  async enregistrerUnite(unite: Unite): Promise<number> {
    const id = await appeler<number>("enregistrer_unite", { unite });
    await this.chargerReferentiels();
    return id;
  }
  async supprimerUnite(id: number): Promise<void> {
    await appeler<void>("supprimer_unite", { id });
    await this.chargerReferentiels();
  }

  /** Prix proposé et tous les candidats examinés (« Pourquoi ce prix ? »). */
  detaillerPrix = (articleId: number, contexte: { clientId: number | null; tarifId: number | null; date: string | null }, quantite: number) =>
    appeler<DetailPrix>("detailler_prix", { articleId, contexte, quantite });

  // --- Propriétés et éco-contribution (C4a) -------------------------------------------
  async enregistrerPropriete(propriete: Propriete): Promise<number> {
    const id = await appeler<number>("enregistrer_propriete", { propriete });
    await this.chargerReferentiels();
    return id;
  }
  async supprimerPropriete(id: number): Promise<void> {
    await appeler<void>("supprimer_propriete", { id });
    await this.chargerReferentiels();
  }
  async enregistrerEco(ligne: EcoContribution): Promise<number> {
    const id = await appeler<number>("enregistrer_eco_contribution", { ligne });
    await this.chargerReferentiels();
    return id;
  }
  async supprimerEco(id: number): Promise<void> {
    await appeler<void>("supprimer_eco_contribution", { id });
    await this.chargerReferentiels();
  }

  // --- Médias d'un article ----------------------------------------------------------
  /** Adresse d'un média embarqué pour <img> (protocole « media », sans base64). */
  urlMedia = (id: number) => convertFileSrc(String(id), "media");
  ajouterMedia = (articleId: number, chemin: string, role: string | null = null) =>
    appeler<MediaArticle[]>("ajouter_media_article", { articleId, chemin, role });
  ajouterLien = (articleId: number, url: string, nom: string | null, role: string | null) =>
    appeler<MediaArticle[]>("ajouter_lien_article", { articleId, url, nom, role });
  modifierMedia = (articleId: number, mediaId: number, role: string, texteAlternatif: string | null) =>
    appeler<MediaArticle[]>("modifier_media_article", { articleId, mediaId, role, texteAlternatif });
  ordonnerMedias = (articleId: number, medias: number[]) => appeler<MediaArticle[]>("ordonner_medias_article", { articleId, medias });
  retirerMedia = (articleId: number, mediaId: number) => appeler<MediaArticle[]>("retirer_media_article", { articleId, mediaId });
  ouvrirMedia = (mediaId: number) => appeler<void>("ouvrir_media", { mediaId });
  enregistrerMedia = (mediaId: number, chemin: string) => appeler<void>("enregistrer_media", { mediaId, chemin });

  listerRegles = () => appeler<RegleDePrix[]>("lister_regles_prix");
  enregistrerRegle = (regle: RegleDePrix) => appeler<number>("enregistrer_regle_prix", { regle });
  supprimerRegle = (id: number) => appeler<void>("supprimer_regle_prix", { id });
  /** Règles de validation des devis (étape C7b). */
  listerReglesValidation = () => appeler<RegleValidation[]>("lister_regles_validation");
  enregistrerRegleValidation = (regle: RegleValidation) => appeler<number>("enregistrer_regle_validation", { regle });
  supprimerRegleValidation = (id: number) => appeler<void>("supprimer_regle_validation", { id });
}
