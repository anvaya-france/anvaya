import { Injectable } from "@angular/core";

import { appeler, baseDisponible } from "../commande";
import {
  BilanExport,
  BilanImportModele,
  CasTest,
  EtatGrille,
  EtatPublication,
  GrilleDimensions,
  ModeleDetail,
  ModeleResume,
  QuestionDetail,
  QuestionResume,
  ReglagesArticle,
  ResultatCas,
  SaisieCasTest,
  SaisieModele,
  SaisieQuestion,
  VariableConfigurateur,
  VersionModele,
} from "./admin.model";

/** Administration du configurateur (étape C6b) : questions, variables, modèles. */
@Injectable({ providedIn: "root" })
export class ConfigurateurAdminService {
  readonly disponible = baseDisponible;

  listerQuestions(): Promise<QuestionResume[]> {
    return appeler<QuestionResume[]>("lister_questions");
  }
  lireQuestion(id: number): Promise<QuestionDetail> {
    return appeler<QuestionDetail>("lire_question", { id });
  }
  enregistrerQuestion(question: SaisieQuestion): Promise<QuestionDetail> {
    return appeler<QuestionDetail>("enregistrer_question", { question });
  }
  supprimerQuestion(id: number): Promise<void> {
    return appeler<void>("supprimer_question", { id });
  }
  ajouterImage(chemin: string): Promise<number> {
    return appeler<number>("ajouter_image_reponse", { chemin });
  }

  listerVariables(): Promise<VariableConfigurateur[]> {
    return appeler<VariableConfigurateur[]>("lister_variables");
  }
  enregistrerVariable(variable: VariableConfigurateur): Promise<number> {
    return appeler<number>("enregistrer_variable", { variable });
  }
  supprimerVariable(id: number): Promise<void> {
    return appeler<void>("supprimer_variable", { id });
  }

  listerModeles(): Promise<ModeleResume[]> {
    return appeler<ModeleResume[]>("lister_modeles");
  }
  lireModele(id: number): Promise<ModeleDetail> {
    return appeler<ModeleDetail>("lire_modele", { id });
  }
  enregistrerModele(modele: SaisieModele): Promise<ModeleDetail> {
    return appeler<ModeleDetail>("enregistrer_modele", { modele });
  }
  activerModele(id: number, actif: boolean): Promise<void> {
    return appeler<void>("activer_modele", { id, actif });
  }
  supprimerModele(id: number): Promise<void> {
    return appeler<void>("supprimer_modele", { id });
  }

  // Étape C6b-2 : réglages par article, tableau de prix, partage des modèles.
  lireReglages(articleId: number): Promise<ReglagesArticle> {
    return appeler<ReglagesArticle>("lire_reglages_article", { articleId });
  }
  enregistrerReglages(articleId: number, reglages: ReglagesArticle): Promise<ReglagesArticle> {
    return appeler<ReglagesArticle>("enregistrer_reglages_article", { articleId, reglages });
  }
  lireGrille(articleId: number): Promise<EtatGrille> {
    return appeler<EtatGrille>("lire_grille_article", { articleId });
  }
  enregistrerGrille(articleId: number, grille: GrilleDimensions): Promise<EtatGrille> {
    return appeler<EtatGrille>("enregistrer_grille_article", { articleId, grille });
  }
  dupliquerModele(id: number): Promise<ModeleDetail> {
    return appeler<ModeleDetail>("dupliquer_modele", { id });
  }
  exporterModele(id: number, chemin: string): Promise<BilanExport> {
    return appeler<BilanExport>("exporter_modele", { id, chemin });
  }
  importerModele(chemin: string): Promise<BilanImportModele> {
    return appeler<BilanImportModele>("importer_modele", { chemin });
  }

  // Étape U2 : brouillon, cas de test, publication datée et retour arrière.
  etatPublication(modeleId: number): Promise<EtatPublication> {
    return appeler<EtatPublication>("etat_publication_modele", { modeleId });
  }
  publier(modeleId: number, dateEffet: string | null, note: string | null): Promise<VersionModele> {
    return appeler<VersionModele>("publier_modele", { modeleId, dateEffet, note });
  }
  republier(versionId: number, dateEffet: string | null, note: string | null): Promise<VersionModele> {
    return appeler<VersionModele>("republier_version_modele", { versionId, dateEffet, note });
  }
  annulerVersion(versionId: number): Promise<void> {
    return appeler<void>("annuler_version_modele", { versionId });
  }
  listerCasTest(modeleId: number): Promise<CasTest[]> {
    return appeler<CasTest[]>("lister_cas_test", { modeleId });
  }
  enregistrerCasTest(modeleId: number, cas: SaisieCasTest): Promise<CasTest> {
    return appeler<CasTest>("enregistrer_cas_test", { modeleId, cas });
  }
  supprimerCasTest(id: number): Promise<void> {
    return appeler<void>("supprimer_cas_test", { id });
  }
  accepterPrixCasTest(id: number): Promise<CasTest> {
    return appeler<CasTest>("accepter_prix_cas_test", { id });
  }
  /** Rejoue les cas de test sur le brouillon, ou sur une version publiée. */
  lancerCasTest(modeleId: number, versionId: number | null = null): Promise<ResultatCas[]> {
    return appeler<ResultatCas[]>("lancer_cas_test", { modeleId, versionId });
  }
}
