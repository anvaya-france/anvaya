use std::fs::{self, File};
use std::io;
use std::path::Path;

use serde::Deserialize;
use serde_json::json;

use super::model::{PointsAcces, SauvegardeDrive};
use super::oauth::encoder_url;
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::sauvegarde::chiffrement::est_nom_chiffre;

const MIME_DOSSIER: &str = "application/vnd.google-apps.folder";
const MIME_SQLITE: &str = "application/x-sqlite3";
const MIME_CHIFFRE: &str = "application/octet-stream";

/// Appel à l'API Google Drive, nommé dans les messages d'erreur.
#[derive(Debug, Clone, Copy)]
enum Appel {
    Profil,
    RechercheDossier,
    CreationDossier,
    InitialisationEnvoi,
    Televersement,
    Liste,
    Telechargement,
    Suppression,
}

impl Appel {
    /// Nom de l'opération, en tête d'un message (« Lecture du profil Google Drive : … »).
    fn libelle(self) -> String {
        match self {
            Appel::Profil => tr!("Lecture du profil Google Drive"),
            Appel::RechercheDossier => tr!("Recherche du dossier Google Drive"),
            Appel::CreationDossier => tr!("Création du dossier Google Drive"),
            Appel::InitialisationEnvoi => tr!("Initialisation de l'envoi Google Drive"),
            Appel::Televersement => tr!("Téléversement vers Google Drive"),
            Appel::Liste => tr!("Liste des sauvegardes Google Drive"),
            Appel::Telechargement => tr!("Téléchargement depuis Google Drive"),
            Appel::Suppression => tr!("Suppression sur Google Drive"),
        }
    }

    /// Échec de l'opération, avec le statut HTTP reçu.
    fn echec(self, statut: u16) -> String {
        match self {
            Appel::Profil => tr!("Lecture du profil Google Drive impossible (HTTP {statut}).", statut = statut),
            Appel::RechercheDossier => tr!("Recherche du dossier Google Drive impossible (HTTP {statut}).", statut = statut),
            Appel::CreationDossier => tr!("Création du dossier Google Drive impossible (HTTP {statut}).", statut = statut),
            Appel::InitialisationEnvoi => {
                tr!("Initialisation de l'envoi Google Drive impossible (HTTP {statut}).", statut = statut)
            }
            Appel::Televersement => tr!("Téléversement vers Google Drive impossible (HTTP {statut}).", statut = statut),
            Appel::Liste => tr!("Liste des sauvegardes Google Drive impossible (HTTP {statut}).", statut = statut),
            Appel::Telechargement => tr!("Téléchargement depuis Google Drive impossible (HTTP {statut}).", statut = statut),
            Appel::Suppression => tr!("Suppression sur Google Drive impossible (HTTP {statut}).", statut = statut),
        }
    }
}

fn erreur_http(statut: u16, appel: Appel) -> AppError {
    match statut {
        401 => AppError::validation(
            "googleDrive",
            tr!("Session Google Drive expirée ou révoquée : reconnectez votre compte Google Drive."),
        ),
        403 => AppError::validation(
            "googleDrive",
            tr!("Accès refusé par Google Drive (vérifiez que l'API Google Drive est activée et que votre espace n'est pas plein)."),
        ),
        404 => AppError::validation(
            "googleDrive",
            tr!("{operation} : élément introuvable sur Google Drive.", operation = appel.libelle()),
        ),
        429 | 500..=599 => AppError::base(tr!(
            "Google Drive est temporairement indisponible (HTTP {statut}). Réessayez dans un instant.",
            statut = statut
        )),
        _ => AppError::base(appel.echec(statut)),
    }
}

fn erreur_reseau(appel: Appel, e: impl std::fmt::Display) -> AppError {
    AppError::base(tr!(
        "{operation} : impossible de joindre Google Drive (vérifiez votre connexion Internet). Détail : {erreur}",
        operation = appel.libelle(),
        erreur = e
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
        .header("Authorization", &format!("Bearer {token}")) // i18n-ignorer : en-tête HTTP
        .call()
        .map_err(|e| erreur_reseau(Appel::Profil, e))?;
    let statut = rep.status().as_u16();
    let texte = rep.body_mut().read_to_string().unwrap_or_default();
    if !(200..300).contains(&statut) {
        return Err(erreur_http(statut, Appel::Profil));
    }
    let parsed: ReponseAbout = serde_json::from_str(&texte)
        .map_err(|e| AppError::base(tr!("Réponse profil Google Drive illisible : {erreur}", erreur = e)))?;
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
            .header("Authorization", &format!("Bearer {token}")) // i18n-ignorer : en-tête HTTP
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
    // i18n-ignorer : requête Drive
    let q = format!("name = '{nom_echappe}' and mimeType = '{MIME_DOSSIER}' and trashed = false");
    let url_search = format!(
        "{}/files?q={}&pageSize=1&fields=files(id,trashed)",
        points.api_base,
        encoder_url(&q)
    );
    let mut rep_search = agent
        .get(&url_search)
        .header("Authorization", &format!("Bearer {token}")) // i18n-ignorer : en-tête HTTP
        .call()
        .map_err(|e| erreur_reseau(Appel::RechercheDossier, e))?;
    let statut_search = rep_search.status().as_u16();
    let texte_search = rep_search.body_mut().read_to_string().unwrap_or_default();
    if !(200..300).contains(&statut_search) {
        return Err(erreur_http(statut_search, Appel::RechercheDossier));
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
        .header("Authorization", &format!("Bearer {token}")) // i18n-ignorer : en-tête HTTP
        .send_json(&payload)
        .map_err(|e| erreur_reseau(Appel::CreationDossier, e))?;
    let statut_create = rep_create.status().as_u16();
    let texte_create = rep_create.body_mut().read_to_string().unwrap_or_default();
    if !(200..300).contains(&statut_create) {
        return Err(erreur_http(statut_create, Appel::CreationDossier));
    }
    let meta: FichierMeta = serde_json::from_str(&texte_create)
        .map_err(|e| AppError::base(tr!("Réponse création dossier Drive illisible : {erreur}", erreur = e)))?;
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
        .map_err(|e| AppError::base(tr!("Lecture de la copie locale impossible : {erreur}", erreur = e)))?;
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
        .header("Authorization", &format!("Bearer {token}")) // i18n-ignorer : en-tête HTTP
        .header("X-Upload-Content-Type", mime)
        .header("X-Upload-Content-Length", &longueur)
        .send_json(&meta)
        .map_err(|e| erreur_reseau(Appel::InitialisationEnvoi, e))?;
    let statut_init = rep_init.status().as_u16();
    if !(200..300).contains(&statut_init) {
        return Err(erreur_http(statut_init, Appel::InitialisationEnvoi));
    }
    let location = rep_init
        .headers()
        .get("Location")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .ok_or_else(|| {
            AppError::base(tr!("Google Drive n'a pas renvoyé d'URL de téléversement (en-tête Location absent)."))
        })?;

    // Étape 2 : envoyer le contenu binaire (SQLite ou chiffré age)
    let mut rep_put = agent
        .put(&location)
        .header("Content-Type", mime)
        .send(&octets[..])
        .map_err(|e| erreur_reseau(Appel::Televersement, e))?;
    let statut_put = rep_put.status().as_u16();
    let texte_put = rep_put.body_mut().read_to_string().unwrap_or_default();
    if !(200..300).contains(&statut_put) {
        return Err(erreur_http(statut_put, Appel::Televersement));
    }
    let item: DriveFileItem = serde_json::from_str(&texte_put)
        .map_err(|e| AppError::base(tr!("Réponse de téléversement Drive illisible : {erreur}", erreur = e)))?;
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
        // i18n-ignorer : requête Drive
        "'{folder_id}' in parents and trashed = false and mimeType != '{MIME_DOSSIER}'"
    );
    let url = format!(
        "{}/files?q={}&orderBy=modifiedTime%20desc&pageSize=100&fields=files(id,name,size,modifiedTime)",
        points.api_base,
        encoder_url(&q)
    );
    let mut rep = agent
        .get(&url)
        .header("Authorization", &format!("Bearer {token}")) // i18n-ignorer : en-tête HTTP
        .call()
        .map_err(|e| erreur_reseau(Appel::Liste, e))?;
    let statut = rep.status().as_u16();
    let texte = rep.body_mut().read_to_string().unwrap_or_default();
    if !(200..300).contains(&statut) {
        return Err(erreur_http(statut, Appel::Liste));
    }
    let liste: DriveFileList = serde_json::from_str(&texte)
        .map_err(|e| AppError::base(tr!("Liste Google Drive illisible : {erreur}", erreur = e)))?;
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
        .header("Authorization", &format!("Bearer {token}")) // i18n-ignorer : en-tête HTTP
        .call()
        .map_err(|e| erreur_reseau(Appel::Telechargement, e))?;
    let statut = rep.status().as_u16();
    if !(200..300).contains(&statut) {
        return Err(erreur_http(statut, Appel::Telechargement));
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AppError::base(tr!("Création du dossier temporaire impossible : {erreur}", erreur = e)))?;
    }
    let mut fichier = File::create(destination)
        .map_err(|e| AppError::base(tr!("Création du fichier temporaire impossible : {erreur}", erreur = e)))?;
    let mut lecteur = rep.body_mut().as_reader();
    io::copy(&mut lecteur, &mut fichier)
        .map_err(|e| AppError::base(tr!("Écriture de la sauvegarde téléchargée impossible : {erreur}", erreur = e)))?;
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
        .header("Authorization", &format!("Bearer {token}")) // i18n-ignorer : en-tête HTTP
        .call()
        .map_err(|e| erreur_reseau(Appel::Suppression, e))?;
    let statut = rep.status().as_u16();
    if !(200..300).contains(&statut) && statut != 404 {
        return Err(erreur_http(statut, Appel::Suppression));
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
