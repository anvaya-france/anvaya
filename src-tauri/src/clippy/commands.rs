use std::path::PathBuf;

use tauri::State;

use super::contexte;
use super::gemini;
use super::model::{ParametresClippy, ParametresClippySaisie, ReponseClippy, RequeteClippy};
use super::parametres;
use crate::db::Db;
use crate::error::{AppError, Resultat};

/// État géré par Tauri pour Clippy : chemin de base (pour isoler la clé du coffre Windows)
/// et éventuel point de terminaison local en développement/tests.
pub struct EtatClippy {
    pub chemin_base: PathBuf,
    pub url_api_override: Option<String>,
}

#[tauri::command]
pub async fn lire_parametres_clippy(
    db: State<'_, Db>,
    etat: State<'_, EtatClippy>,
) -> Resultat<ParametresClippy> {
    let conn = db.connexion()?;
    parametres::lire(&conn, &etat.chemin_base)
}

#[tauri::command]
pub async fn enregistrer_parametres_clippy(
    db: State<'_, Db>,
    etat: State<'_, EtatClippy>,
    saisie: ParametresClippySaisie,
) -> Resultat<ParametresClippy> {
    let conn = db.connexion()?;
    parametres::enregistrer(&conn, &etat.chemin_base, &saisie)
}

#[tauri::command]
pub async fn tester_clippy(
    db: State<'_, Db>,
    etat: State<'_, EtatClippy>,
    modele: Option<String>,
    cle_api: Option<String>,
) -> Resultat<String> {
    let reg = {
        let conn = db.connexion()?;
        parametres::lire(&conn, &etat.chemin_base)?
    };
    let modele_effectif = modele
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&reg.modele)
        .to_string();

    let cle_effective = match cle_api.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => s.to_string(),
        None => parametres::lire_cle_api(&etat.chemin_base)?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                AppError::validation(
                    "cleApi",
                    "Aucune clé API Gemini enregistrée. Saisissez votre clé avant de tester.",
                )
            })?,
    };

    let base_url = etat.url_api_override.clone();
    // Appel réseau hors du verrou SQLite et hors du fil principal.
    tauri::async_runtime::spawn_blocking(move || {
        gemini::tester_connexion(base_url.as_deref(), &modele_effectif, &cle_effective)
    })
    .await
    .map_err(|e| AppError::base(format!("Tâche interrompue : {e}")))?
}

#[tauri::command]
pub async fn clippy_discuter(
    db: State<'_, Db>,
    etat: State<'_, EtatClippy>,
    requete: RequeteClippy,
) -> Resultat<ReponseClippy> {
    let (reg, ctx) = {
        let conn = db.connexion()?;
        (
            parametres::lire(&conn, &etat.chemin_base)?,
            contexte::lire(&conn, &etat.chemin_base),
        )
    };
    let cle = parametres::lire_cle_api(&etat.chemin_base)?
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            AppError::validation(
                "cleApi",
                "Clé API Gemini non configurée. Ajoutez votre clé dans Préférences › Assistant (Clippy).",
            )
        })?;

    let modele = reg.modele;
    let base_url = etat.url_api_override.clone();
    tauri::async_runtime::spawn_blocking(move || {
        gemini::discuter(base_url.as_deref(), &modele, &cle, &requete, &ctx)
    })
    .await
    .map_err(|e| AppError::base(format!("Tâche interrompue : {e}")))?
}
