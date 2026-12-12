use tauri::State;

use super::model::{ClientDetail, ClientResume, SaisieClient};
use super::repo;
use crate::db::Db;
use crate::error::Resultat;

#[tauri::command]
pub async fn lister_clients(db: State<'_, Db>, inclure_archives: Option<bool>) -> Resultat<Vec<ClientResume>> {
    let conn = db.connexion()?;
    repo::lister(&conn, inclure_archives.unwrap_or(false))
}

#[tauri::command]
pub async fn lire_client(db: State<'_, Db>, id: i64) -> Resultat<ClientDetail> {
    repo::lire(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn creer_client(db: State<'_, Db>, client: SaisieClient) -> Resultat<ClientResume> {
    let mut conn = db.connexion()?;
    repo::creer(&mut conn, client)
}

#[tauri::command]
pub async fn modifier_client(db: State<'_, Db>, id: i64, client: SaisieClient) -> Resultat<ClientDetail> {
    repo::modifier(&mut *db.connexion()?, id, client)
}

#[tauri::command]
pub async fn archiver_client(db: State<'_, Db>, id: i64) -> Resultat<()> {
    let mut conn = db.connexion()?;
    repo::archiver(&mut conn, id)
}

#[tauri::command]
pub async fn restaurer_client(db: State<'_, Db>, id: i64) -> Resultat<()> {
    let mut conn = db.connexion()?;
    repo::restaurer(&mut conn, id)
}
