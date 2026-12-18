use std::path::PathBuf;

use tauri::State;

use super::contexte;
use super::gemini;
use super::model::{ModeleGemini, ParametresClippy, ParametresClippySaisie, ReponseClippy, RequeteClippy};
use super::parametres;
use crate::db::Db;
use crate::societes::Courante;
use crate::error::{AppError, Resultat};

/// État géré par Tauri pour Clippy : la société ouverte, le dossier des données (la clé Gemini du
/// coffre est partagée par ses sociétés) et un éventuel point de terminaison local (tests).
pub struct EtatClippy {
    /// La société ouverte (les réglages e-mail, Super PDP, Google Drive du contexte).
    pub courante: Courante,
    /// Dossier des données : la clé Gemini est partagée par ses sociétés.
    pub dossier_donnees: PathBuf,
    pub url_api_override: Option<String>,
}

#[tauri::command]
pub async fn lire_parametres_clippy(
    db: State<'_, Db>,
    etat: State<'_, EtatClippy>,
) -> Resultat<ParametresClippy> {
    let conn = db.connexion()?;
    parametres::lire(&conn, &etat.dossier_donnees)
}

#[tauri::command]
pub async fn enregistrer_parametres_clippy(
    db: State<'_, Db>,
    etat: State<'_, EtatClippy>,
    saisie: ParametresClippySaisie,
) -> Resultat<ParametresClippy> {
    let conn = db.connexion()?;
    parametres::enregistrer(&conn, &etat.dossier_donnees, &saisie)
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
        parametres::lire(&conn, &etat.dossier_donnees)?
    };
    let modele_effectif = modele
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&reg.modele)
        .to_string();

    let cle_effective = match cle_api.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => s.to_string(),
        None => parametres::lire_cle_api(&etat.dossier_donnees)?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                AppError::validation(
                    "cleApi",
                    crate::tr!("Aucune clé API Gemini enregistrée. Saisissez votre clé avant de tester."),
                )
            })?,
    };

    let base_url = etat.url_api_override.clone();
    // Appel réseau hors du verrou SQLite et hors du fil principal.
    tauri::async_runtime::spawn_blocking(move || {
        gemini::tester_connexion(base_url.as_deref(), &modele_effectif, &cle_effective)
    })
    .await
    .map_err(|e| AppError::base(crate::tr!("Tâche interrompue : {erreur}", erreur = e)))?
}

/// Modèles Gemini disponibles pour la clé saisie (ou enregistrée).
#[tauri::command]
pub async fn lister_modeles_clippy(etat: State<'_, EtatClippy>, cle_api: Option<String>) -> Resultat<Vec<ModeleGemini>> {
    let cle = match cle_api.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => s.to_string(),
        None => parametres::lire_cle_api(&etat.dossier_donnees)?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| AppError::validation("cleApi", crate::tr!("Aucune clé API Gemini enregistrée.")))?,
    };
    let base_url = etat.url_api_override.clone();
    tauri::async_runtime::spawn_blocking(move || gemini::lister_modeles(base_url.as_deref(), &cle))
        .await
        .map_err(|e| AppError::base(crate::tr!("Tâche interrompue : {erreur}", erreur = e)))?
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
            parametres::lire(&conn, &etat.dossier_donnees)?,
            super::model::ContexteBase {
                nb_societes: crate::societes::Registre::charger(&etat.dossier_donnees).societes.len() as i64,
                ..contexte::lire(&conn, &etat.courante.chemin_base())
            },
        )
    };
    let cle = parametres::lire_cle_api(&etat.dossier_donnees)?
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            AppError::validation(
                "cleApi",
                crate::tr!("Clé API Gemini non configurée. Ajoutez votre clé dans Préférences › Assistant (Clippy)."),
            )
        })?;

    let modele = reg.modele;
    let base_url = etat.url_api_override.clone();
    tauri::async_runtime::spawn_blocking(move || {
        gemini::discuter(base_url.as_deref(), &modele, &cle, &requete, &ctx)
    })
    .await
    .map_err(|e| AppError::base(crate::tr!("Tâche interrompue : {erreur}", erreur = e)))?
}
