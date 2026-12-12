use tauri::State;

use super::model::{FournisseurDetail, FournisseurResume, SaisieFournisseur};
use super::repo;
use crate::db::Db;
use crate::error::Resultat;

#[tauri::command]
pub async fn lister_fournisseurs(db: State<'_, Db>, inclure_archives: Option<bool>) -> Resultat<Vec<FournisseurResume>> {
    repo::lister(&*db.connexion()?, inclure_archives.unwrap_or(false))
}

#[tauri::command]
pub async fn lire_fournisseur(db: State<'_, Db>, id: i64) -> Resultat<FournisseurDetail> {
    repo::lire(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn creer_fournisseur(db: State<'_, Db>, fournisseur: SaisieFournisseur) -> Resultat<FournisseurResume> {
    repo::creer(&mut *db.connexion()?, fournisseur)
}

#[tauri::command]
pub async fn modifier_fournisseur(db: State<'_, Db>, id: i64, fournisseur: SaisieFournisseur) -> Resultat<FournisseurDetail> {
    repo::modifier(&mut *db.connexion()?, id, fournisseur)
}

#[tauri::command]
pub async fn archiver_fournisseur(db: State<'_, Db>, id: i64) -> Resultat<()> {
    repo::archiver(&mut *db.connexion()?, id)
}

#[tauri::command]
pub async fn restaurer_fournisseur(db: State<'_, Db>, id: i64) -> Resultat<()> {
    repo::restaurer(&mut *db.connexion()?, id)
}
