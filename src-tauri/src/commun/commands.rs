use serde_json::Value;
use tauri::State;

use super::audit::{self, EvenementAudit};
use super::numerotation::{self, Sequence};
use super::preferences;
use crate::db::Db;
use crate::error::Resultat;

#[tauri::command]
pub async fn historique_entite(db: State<'_, Db>, entite: String, id: i64) -> Resultat<Vec<EvenementAudit>> {
    let conn = db.connexion()?;
    audit::historique(&conn, &entite, id)
}

#[tauri::command]
pub async fn lire_preference(db: State<'_, Db>, cle: String) -> Resultat<Option<Value>> {
    let conn = db.connexion()?;
    preferences::lire(&conn, &cle)
}

#[tauri::command]
pub async fn ecrire_preference(db: State<'_, Db>, cle: String, valeur: Value) -> Resultat<()> {
    let conn = db.connexion()?;
    preferences::ecrire(&conn, &cle, &valeur)
}

#[tauri::command]
pub async fn lister_sequences(db: State<'_, Db>) -> Resultat<Vec<Sequence>> {
    let conn = db.connexion()?;
    numerotation::lister_sequences(&conn)
}

#[tauri::command]
pub async fn modifier_sequence(
    db: State<'_, Db>,
    cle: String,
    format: String,
    remise_a_zero: String,
    prochain: i64,
) -> Resultat<()> {
    let conn = db.connexion()?;
    numerotation::modifier_sequence(&conn, &cle, &format, &remise_a_zero, prochain)
}

/// Aperçu du numéro `prochain` avec la date du jour.
#[tauri::command]
pub async fn apercu_numero(format: String, prochain: i64) -> Resultat<String> {
    let aujourd_hui = chrono::Local::now().date_naive().format("%Y-%m-%d").to_string();
    numerotation::apercu(&format, prochain, &aujourd_hui)
}
