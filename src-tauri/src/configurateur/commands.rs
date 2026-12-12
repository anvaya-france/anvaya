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
