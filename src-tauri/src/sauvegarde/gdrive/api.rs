use std::fs::{self, File};
use std::io;
use std::path::Path;

use serde::Deserialize;
use serde_json::json;

use super::model::{PointsAcces, SauvegardeDrive};
use super::oauth::encoder_url;
use crate::error::{AppError, Resultat};
use crate::sauvegarde::chiffrement::est_nom_chiffre;

const MIME_DOSSIER: &str = "application/vnd.google-apps.folder";
const MIME_SQLITE: &str = "application/x-sqlite3";
const MIME_CHIFFRE: &str = "application/octet-stream";

fn erreur_http(statut: u16, contexte: &str) -> AppError {
    match statut {
        401 => AppError::validation(
            "googleDrive",
            "Session Google Drive expirée ou révoquée : reconnectez votre compte Google Drive.",
        ),
        403 => AppError::validation(
            "googleDrive",
            "Accès refusé par Google Drive (vérifiez que l'API Google Drive est activée et que votre espace n'est pas plein).",
        ),
        404 => AppError::validation(
            "googleDrive",
            format!("{contexte} : élément introuvable sur Google Drive."),
        ),
        429 | 500..=599 => AppError::base(format!(
            "Google Drive est temporairement indisponible (HTTP {statut}). Réessayez dans un instant."
        )),
        _ => AppError::base(format!("{contexte} impossible (HTTP {statut}).")),
    }
}

fn erreur_reseau(contexte: &str, e: impl std::fmt::Display) -> AppError {
    AppError::base(format!(
        "{contexte} : impossible de joindre Google Drive (vérifiez votre connexion Internet). Détail : {e}"
    ))
}

#[derive(Deserialize)]
struct ReponseAbout {
    user: Option<AboutUser>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AboutUser {
    display_name: Option<String>,
    email_address: Option<String>,
}

/// Lit le nom et l'adresse email du compte Google connecté (fonctionne avec le scope minimal `drive.file`).
pub fn lire_utilisateur(
    agent: &ureq::Agent,
    points: &PointsAcces,
    token: &str,
) -> Resultat<(Option<String>, Option<String>)> {
    let url = format!("{}/about?fields=user(displayName,emailAddress)", points.api_base);
    let mut rep = agent
        .get(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| erreur_reseau("Lecture du profil Google Drive", e))?;
    let statut = rep.status().as_u16();
    let texte = rep.body_mut().read_to_string().unwrap_or_default();
    if !(200..300).contains(&statut) {
        return Err(erreur_http(statut, "Lecture du profil Google Drive"));
    }
    let parsed: ReponseAbout = serde_json::from_str(&texte)
        .map_err(|e| AppError::base(format!("Réponse profil Google Drive illisible : {e}")))?;
    Ok((
        parsed.user.as_ref().and_then(|u| u.display_name.clone()),
        parsed.user.as_ref().and_then(|u| u.email_address.clone()),
    ))
}

#[derive(Deserialize)]
struct FichierMeta {
    id: String,
    #[serde(default)]
    trashed: bool,
}

#[derive(Deserialize)]
struct ListeFichiersMeta {
    #[serde(default)]
    files: Vec<FichierMeta>,
}

/// Retourne l'ID du dossier dédié de la société sur Google Drive (`anvaya - Sauvegardes` pour la
/// principale, `anvaya - Sauvegardes - <nom>` pour les autres) ; le crée si absent ou mis à la corbeille.
pub fn assurer_dossier(
    agent: &ureq::Agent,
    points: &PointsAcces,
    token: &str,
    folder_id_existant: Option<&str>,
    nom_dossier: &str,
) -> Resultat<String> {
    if let Some(id) = folder_id_existant.filter(|s| !s.trim().is_empty()) {
        let url = format!("{}/files/{}?fields=id,trashed", points.api_base, encoder_url(id));
        if let Ok(mut rep) = agent
            .get(&url)
            .header("Authorization", &format!("Bearer {token}"))
            .call()
        {
            if (200..300).contains(&rep.status().as_u16()) {
                if let Ok(texte) = rep.body_mut().read_to_string() {
                    if let Ok(meta) = serde_json::from_str::<FichierMeta>(&texte) {
                        if !meta.trashed {
                            return Ok(meta.id);
                        }
                    }
                }
            }
        }
    }

    // Rechercher un dossier anvaya déjà créé précédemment
    let nom_echappe = nom_dossier.replace('\'', "\\'");
    let q = format!("name = '{nom_echappe}' and mimeType = '{MIME_DOSSIER}' and trashed = false");
    let url_search = format!(
        "{}/files?q={}&pageSize=1&fields=files(id,trashed)",
        points.api_base,
        encoder_url(&q)
    );
    let mut rep_search = agent
        .get(&url_search)
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| erreur_reseau("Recherche du dossier Google Drive", e))?;
    let statut_search = rep_search.status().as_u16();
    let texte_search = rep_search.body_mut().read_to_string().unwrap_or_default();
    if !(200..300).contains(&statut_search) {
        return Err(erreur_http(statut_search, "Recherche du dossier Google Drive"));
    }
    if let Ok(liste) = serde_json::from_str::<ListeFichiersMeta>(&texte_search) {
        if let Some(dossier) = liste.files.into_iter().find(|f| !f.trashed) {
            return Ok(dossier.id);
        }
    }

    // Créer le dossier dédié
    let url_create = format!("{}/files?fields=id", points.api_base);
    let payload = json!({
        "name": nom_dossier,
        "mimeType": MIME_DOSSIER,
    });
    let mut rep_create = agent
        .post(&url_create)
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(&payload)
        .map_err(|e| erreur_reseau("Création du dossier Google Drive", e))?;
    let statut_create = rep_create.status().as_u16();
    let texte_create = rep_create.body_mut().read_to_string().unwrap_or_default();
    if !(200..300).contains(&statut_create) {
        return Err(erreur_http(statut_create, "Création du dossier Google Drive"));
    }
    let meta: FichierMeta = serde_json::from_str(&texte_create)
        .map_err(|e| AppError::base(format!("Réponse création dossier Drive illisible : {e}")))?;
    Ok(meta.id)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DriveFileItem {
    id: String,
    name: String,
    size: Option<String>,
    modified_time: Option<String>,
}

impl From<DriveFileItem> for SauvegardeDrive {
    fn from(f: DriveFileItem) -> Self {
        let chiffree = est_nom_chiffre(&f.name);
        Self {
            id: f.id,
            nom: f.name,
            taille: f.size.and_then(|s| s.parse::<u64>().ok()).unwrap_or(0),
            date: f.modified_time,
            chiffree,
        }
    }
}

#[derive(Deserialize)]
struct DriveFileList {
    #[serde(default)]
    files: Vec<DriveFileItem>,
}

/// Téléverse une sauvegarde SQLite via upload resumable (fiable quelle que soit la taille de la base).
pub fn televerser_sauvegarde(
    agent: &ureq::Agent,
    points: &PointsAcces,
    token: &str,
    folder_id: &str,
    chemin_local: &Path,
    nom_distant: &str,
) -> Resultat<SauvegardeDrive> {
    let octets = fs::read(chemin_local)
        .map_err(|e| AppError::base(format!("Lecture de la copie locale impossible : {e}")))?;
    let longueur = octets.len().to_string();
    let mime = if est_nom_chiffre(nom_distant) { MIME_CHIFFRE } else { MIME_SQLITE };

    // Étape 1 : initier la session resumable
    let url_init = format!(
        "{}/files?uploadType=resumable&fields=id,name,size,modifiedTime",
        points.upload_base
    );
    let meta = json!({
        "name": nom_distant,
        "parents": [folder_id],
    });
    let rep_init = agent
        .post(&url_init)
        .header("Authorization", &format!("Bearer {token}"))
        .header("X-Upload-Content-Type", mime)
        .header("X-Upload-Content-Length", &longueur)
        .send_json(&meta)
        .map_err(|e| erreur_reseau("Initialisation de l'envoi Google Drive", e))?;
    let statut_init = rep_init.status().as_u16();
    if !(200..300).contains(&statut_init) {
        return Err(erreur_http(statut_init, "Initialisation de l'envoi Google Drive"));
    }
    let location = rep_init
        .headers()
        .get("Location")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .ok_or_else(|| {
            AppError::base("Google Drive n'a pas renvoyé d'URL de téléversement (en-tête Location absent).")
        })?;

    // Étape 2 : envoyer le contenu binaire (SQLite ou chiffré age)
    let mut rep_put = agent
        .put(&location)
        .header("Content-Type", mime)
        .send(&octets[..])
        .map_err(|e| erreur_reseau("Téléversement vers Google Drive", e))?;
    let statut_put = rep_put.status().as_u16();
    let texte_put = rep_put.body_mut().read_to_string().unwrap_or_default();
    if !(200..300).contains(&statut_put) {
        return Err(erreur_http(statut_put, "Téléversement vers Google Drive"));
    }
    let item: DriveFileItem = serde_json::from_str(&texte_put)
        .map_err(|e| AppError::base(format!("Réponse de téléversement Drive illisible : {e}")))?;
    Ok(item.into())
}

/// Liste les sauvegardes stockées dans le dossier dédié (de la plus récente à la plus ancienne).
pub fn lister_sauvegardes(
    agent: &ureq::Agent,
    points: &PointsAcces,
    token: &str,
    folder_id: &str,
) -> Resultat<Vec<SauvegardeDrive>> {
    let q = format!(
        "'{folder_id}' in parents and trashed = false and mimeType != '{MIME_DOSSIER}'"
    );
    let url = format!(
        "{}/files?q={}&orderBy=modifiedTime%20desc&pageSize=100&fields=files(id,name,size,modifiedTime)",
        points.api_base,
        encoder_url(&q)
    );
    let mut rep = agent
        .get(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| erreur_reseau("Liste des sauvegardes Google Drive", e))?;
    let statut = rep.status().as_u16();
    let texte = rep.body_mut().read_to_string().unwrap_or_default();
    if !(200..300).contains(&statut) {
        return Err(erreur_http(statut, "Liste des sauvegardes Google Drive"));
    }
    let liste: DriveFileList = serde_json::from_str(&texte)
        .map_err(|e| AppError::base(format!("Liste Google Drive illisible : {e}")))?;
    Ok(liste.files.into_iter().map(Into::into).collect())
}

/// Télécharge une sauvegarde Google Drive vers `destination`.
pub fn telecharger_sauvegarde(
    agent: &ureq::Agent,
    points: &PointsAcces,
    token: &str,
    file_id: &str,
    destination: &Path,
) -> Resultat<()> {
    let url = format!("{}/files/{}?alt=media", points.api_base, encoder_url(file_id));
    let mut rep = agent
        .get(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| erreur_reseau("Téléchargement depuis Google Drive", e))?;
    let statut = rep.status().as_u16();
    if !(200..300).contains(&statut) {
        return Err(erreur_http(statut, "Téléchargement depuis Google Drive"));
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AppError::base(format!("Création du dossier temporaire impossible : {e}")))?;
    }
    let mut fichier = File::create(destination)
        .map_err(|e| AppError::base(format!("Création du fichier temporaire impossible : {e}")))?;
    let mut lecteur = rep.body_mut().as_reader();
    io::copy(&mut lecteur, &mut fichier)
        .map_err(|e| AppError::base(format!("Écriture de la sauvegarde téléchargée impossible : {e}")))?;
    Ok(())
}

pub fn supprimer_sauvegarde(
    agent: &ureq::Agent,
    points: &PointsAcces,
    token: &str,
    file_id: &str,
) -> Resultat<()> {
    let url = format!("{}/files/{}", points.api_base, encoder_url(file_id));
    let rep = agent
        .delete(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| erreur_reseau("Suppression sur Google Drive", e))?;
    let statut = rep.status().as_u16();
    if !(200..300).contains(&statut) && statut != 404 {
        return Err(erreur_http(statut, "Suppression sur Google Drive"));
    }
    Ok(())
}

/// Garde uniquement les `conserver` sauvegardes les plus récentes dans le dossier Drive.
pub fn appliquer_rotation(
    agent: &ureq::Agent,
    points: &PointsAcces,
    token: &str,
    folder_id: &str,
    conserver: usize,
) -> Resultat<usize> {
    let liste = lister_sauvegardes(agent, points, token, folder_id)?;
    let mut supprimees = 0;
    for ancienne in liste.iter().skip(conserver.max(1)) {
        if supprimer_sauvegarde(agent, points, token, &ancienne.id).is_ok() {
            supprimees += 1;
        }
    }
    Ok(supprimees)
}
