import { Injectable, signal } from "@angular/core";

import { appeler, baseDisponible, versErreurApp } from "../commande";
import {
  ApercuImport,
  ArticleProposable,
  BilanImport,
  CatalogueFournisseur,
  FamilleCatalogue,
  FicheArticleFournisseur,
  ImportCatalogue,
  InfosFichier,
  Lecture,
  PageArticles,
  RechercheArticles,
  ReglageFamille,
  ReglagesImport,
  SaisieCatalogue,
} from "./catalogues-fournisseurs.model";

/** Catalogues fournisseurs (étape C5a) : la liste est petite, leurs articles se cherchent page par page. */
@Injectable({ providedIn: "root" })
export class CataloguesFournisseursService {
  readonly disponible = baseDisponible;
  readonly catalogues = signal<CatalogueFournisseur[]>([]);
  readonly chargement = signal(false);
  readonly erreur = signal<string | null>(null);

  async charger(): Promise<void> {
    if (!this.disponible) return;
    this.chargement.set(true);
    try {
      this.catalogues.set(await appeler<CatalogueFournisseur[]>("lister_catalogues_fournisseurs"));
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  lire(id: number): Promise<CatalogueFournisseur> {
    return appeler<CatalogueFournisseur>("lire_catalogue_fournisseur", { id });
  }

  async enregistrer(catalogue: SaisieCatalogue): Promise<CatalogueFournisseur> {
    const c = await appeler<CatalogueFournisseur>("enregistrer_catalogue_fournisseur", { catalogue });
    await this.charger();
    return c;
  }

  async supprimer(id: number): Promise<void> {
    await appeler<void>("supprimer_catalogue_fournisseur", { id });
    await this.charger();
  }

  imports(id: number): Promise<ImportCatalogue[]> {
    return appeler<ImportCatalogue[]>("lister_imports_catalogue", { id });
  }

  familles(id: number): Promise<FamilleCatalogue[]> {
    return appeler<FamilleCatalogue[]>("lister_familles_catalogue", { id });
  }

  regler(id: number, reglage: ReglageFamille): Promise<FamilleCatalogue[]> {
    return appeler<FamilleCatalogue[]>("regler_famille_fournisseur", { id, reglage });
  }

  chercher(id: number, recherche: RechercheArticles): Promise<PageArticles> {
    return appeler<PageArticles>("chercher_articles_fournisseur", { id, recherche });
  }

  /** Articles des catalogues actifs pour une ligne ou un composant : code exact d'abord. */
  chercherPourLignes(texte: string, limite = 8): Promise<ArticleProposable[]> {
    return appeler<ArticleProposable[]>("chercher_articles_lignes", { texte, limite });
  }

  lireArticle(id: number): Promise<FicheArticleFournisseur> {
    return appeler<FicheArticleFournisseur>("lire_article_fournisseur", { id });
  }

  analyser(id: number, chemin: string, lecture: Lecture | null): Promise<InfosFichier> {
    return appeler<InfosFichier>("analyser_fichier_catalogue", { id, chemin, lecture });
  }

  apercu(id: number, chemin: string, reglages: ReglagesImport, partiel: boolean): Promise<ApercuImport> {
    return appeler<ApercuImport>("apercu_import_catalogue", { id, chemin, reglages, partiel });
  }

  importer(id: number, chemin: string, reglages: ReglagesImport, partiel: boolean, signatureApercu: string): Promise<BilanImport> {
    return appeler<BilanImport>("importer_catalogue", { id, chemin, reglages, partiel, signatureApercu });
  }
}

