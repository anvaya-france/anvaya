//! Commandes Tauri du configurateur (étape C6).

use tauri::State;

use super::exemple::{self, BilanExemple, Exemple, ExempleDisponible};
use super::{evaluer, lister, DemandeConfiguration, EtatConfiguration, ProduitConfigurable};
use crate::db::Db;
use crate::error::Resultat;

#[tauri::command]
pub async fn evaluer_configuration(db: State<'_, Db>, demande: DemandeConfiguration) -> Resultat<EtatConfiguration> {
    evaluer(&*db.connexion()?, &demande)
}

/// Ce qui rend possible une réponse grisée, ou la valeur acceptée la plus proche d'un nombre
/// refusé (`reponse` vide) (étape U1).
#[tauri::command]
pub async fn debloquer_configuration(
    db: State<'_, Db>,
    demande: DemandeConfiguration,
    chemin: String,
    reponse: Option<String>,
) -> Resultat<super::deblocage::ResultatDeblocage> {
    super::deblocage::debloquer(&*db.connexion()?, &demande, &chemin, reponse.as_deref())
}

/// Lit un code de configuration (étape U5) : avec le gabarit de l'article donné, ou, sans
/// article, avec ceux de tous les produits configurables.
#[tauri::command]
pub async fn lire_code_configuration(
    db: State<'_, Db>,
    texte: String,
    article_id: Option<i64>,
    date: Option<String>,
    brouillon: Option<bool>,
) -> Resultat<super::code::CodeLu> {
    super::code::lire_code(&*db.connexion()?, &texte, article_id, date.as_deref(), brouillon.unwrap_or(false))
}

/// Lignes de vente configurées depuis une liste de codes collée (étape U5).
#[tauri::command]
pub async fn preparer_lignes_codes(
    db: State<'_, Db>,
    contexte: crate::ventes::model::ContexteLignes,
    codes: Vec<super::code::CodeColle>,
) -> Resultat<Vec<super::code::LigneDeCode>> {
    super::code::preparer_lignes(&*db.connexion()?, &contexte, &codes)
}

#[tauri::command]
pub async fn lister_produits_configurables(db: State<'_, Db>) -> Resultat<Vec<ProduitConfigurable>> {
    lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn installer_exemple_configurateur(db: State<'_, Db>, exemple: Option<Exemple>) -> Resultat<BilanExemple> {
    exemple::installer_exemple(&mut *db.connexion()?, exemple.unwrap_or_default())
}

#[tauri::command]
pub async fn lister_exemples_configurateur(db: State<'_, Db>) -> Resultat<Vec<ExempleDisponible>> {
    exemple::lister(&*db.connexion()?)
}

// --- Administration (étape C6b) ------------------------------------------------------------

use super::modeles::{self, ModeleDetail, ModeleResume, SaisieModele};
use super::questions::{self, QuestionDetail, QuestionResume, SaisieQuestion};
use super::variables::{self, Variable};

#[tauri::command]
pub async fn lister_questions(db: State<'_, Db>) -> Resultat<Vec<QuestionResume>> {
    questions::lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn lire_question(db: State<'_, Db>, id: i64) -> Resultat<QuestionDetail> {
    questions::lire(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn enregistrer_question(db: State<'_, Db>, question: SaisieQuestion) -> Resultat<QuestionDetail> {
    questions::enregistrer(&mut *db.connexion()?, question)
}

#[tauri::command]
pub async fn supprimer_question(db: State<'_, Db>, id: i64) -> Resultat<()> {
    questions::supprimer(&mut *db.connexion()?, id)
}

#[tauri::command]
pub async fn ajouter_image_reponse(db: State<'_, Db>, chemin: String) -> Resultat<i64> {
    questions::ajouter_image(&mut *db.connexion()?, std::path::Path::new(&chemin))
}

#[tauri::command]
pub async fn lister_variables(db: State<'_, Db>) -> Resultat<Vec<Variable>> {
    variables::lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_variable(db: State<'_, Db>, variable: Variable) -> Resultat<i64> {
    variables::enregistrer(&mut *db.connexion()?, variable)
}

#[tauri::command]
pub async fn supprimer_variable(db: State<'_, Db>, id: i64) -> Resultat<()> {
    variables::supprimer(&mut *db.connexion()?, id)
}

#[tauri::command]
pub async fn lister_modeles(db: State<'_, Db>) -> Resultat<Vec<ModeleResume>> {
    modeles::lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn lire_modele(db: State<'_, Db>, id: i64) -> Resultat<ModeleDetail> {
    modeles::lire(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn enregistrer_modele(db: State<'_, Db>, modele: SaisieModele) -> Resultat<ModeleDetail> {
    modeles::enregistrer(&mut *db.connexion()?, modele)
}

#[tauri::command]
pub async fn activer_modele(db: State<'_, Db>, id: i64, actif: bool) -> Resultat<()> {
    modeles::activer(&mut *db.connexion()?, id, actif)
}

#[tauri::command]
pub async fn supprimer_modele(db: State<'_, Db>, id: i64) -> Resultat<()> {
    modeles::supprimer(&mut *db.connexion()?, id)
}

// --- Réglages, grille de prix, partage (étape C6b-2) ---------------------------------------

use super::grille::{self, EtatGrille, GrilleDimensions};
use super::reglages::{self, ReglagesArticle};

#[tauri::command]
pub async fn lire_reglages_article(db: State<'_, Db>, article_id: i64) -> Resultat<ReglagesArticle> {
    reglages::lire(&*db.connexion()?, article_id)
}

#[tauri::command]
pub async fn enregistrer_reglages_article(db: State<'_, Db>, article_id: i64, reglages: ReglagesArticle) -> Resultat<ReglagesArticle> {
    reglages::enregistrer(&mut *db.connexion()?, article_id, reglages)
}

#[tauri::command]
pub async fn lire_grille_article(db: State<'_, Db>, article_id: i64) -> Resultat<EtatGrille> {
    grille::lire(&*db.connexion()?, article_id)
}

#[tauri::command]
pub async fn enregistrer_grille_article(db: State<'_, Db>, article_id: i64, grille: GrilleDimensions) -> Resultat<EtatGrille> {
    grille::enregistrer(&mut *db.connexion()?, article_id, grille)
}

use super::partage::{self, BilanExport, BilanImportModele};

#[tauri::command]
pub async fn dupliquer_modele(db: State<'_, Db>, id: i64) -> Resultat<ModeleDetail> {
    partage::dupliquer(&mut *db.connexion()?, id)
}

#[tauri::command]
pub async fn exporter_modele(db: State<'_, Db>, id: i64, chemin: String) -> Resultat<BilanExport> {
    partage::exporter_vers(&*db.connexion()?, id, std::path::Path::new(&chemin))
}

#[tauri::command]
pub async fn importer_modele(db: State<'_, Db>, chemin: String) -> Resultat<BilanImportModele> {
    partage::importer(&mut *db.connexion()?, std::path::Path::new(&chemin))
}

// --- Brouillon, cas de test, publication (étape U2) ----------------------------------------

use super::cas_test::{self, CasTest, ResultatCas, SaisieCasTest};
use super::publication::{self, EtatPublication, VersionModele};

#[tauri::command]
pub async fn etat_publication_modele(db: State<'_, Db>, modele_id: i64) -> Resultat<EtatPublication> {
    publication::etat(&*db.connexion()?, modele_id)
}

#[tauri::command]
pub async fn publier_modele(db: State<'_, Db>, modele_id: i64, date_effet: Option<String>, note: Option<String>) -> Resultat<VersionModele> {
    publication::publier(&mut *db.connexion()?, modele_id, date_effet.as_deref(), note.as_deref())
}

#[tauri::command]
pub async fn republier_version_modele(db: State<'_, Db>, version_id: i64, date_effet: Option<String>, note: Option<String>) -> Resultat<VersionModele> {
    publication::republier(&mut *db.connexion()?, version_id, date_effet.as_deref(), note.as_deref())
}

#[tauri::command]
pub async fn annuler_version_modele(db: State<'_, Db>, version_id: i64) -> Resultat<()> {
    publication::annuler_programmee(&mut *db.connexion()?, version_id)
}

#[tauri::command]
pub async fn lister_cas_test(db: State<'_, Db>, modele_id: i64) -> Resultat<Vec<CasTest>> {
    cas_test::lister(&*db.connexion()?, modele_id)
}

#[tauri::command]
pub async fn enregistrer_cas_test(db: State<'_, Db>, modele_id: i64, cas: SaisieCasTest) -> Resultat<CasTest> {
    cas_test::enregistrer(&mut *db.connexion()?, modele_id, cas)
}

#[tauri::command]
pub async fn supprimer_cas_test(db: State<'_, Db>, id: i64) -> Resultat<()> {
    cas_test::supprimer(&mut *db.connexion()?, id)
}

#[tauri::command]
pub async fn accepter_prix_cas_test(db: State<'_, Db>, id: i64) -> Resultat<CasTest> {
    cas_test::accepter_prix(&mut *db.connexion()?, id)
}

/// Rejoue les cas de test sur le brouillon, ou sur une version publiée.
#[tauri::command]
pub async fn lancer_cas_test(db: State<'_, Db>, modele_id: i64, version_id: Option<i64>) -> Resultat<Vec<ResultatCas>> {
    cas_test::lancer(&*db.connexion()?, modele_id, version_id)
}
