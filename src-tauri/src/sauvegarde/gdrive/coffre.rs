use std::path::Path;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::model::{
    CONSERVER_DRIVE_DEFAUT, ConfigGoogleDriveSaisie, DOSSIER_DRIVE_DEFAUT, EtatGoogleDrive,
};
use crate::commun::preferences;
use crate::email::coffre;
use crate::error::{AppError, Resultat};
use crate::impression::fichiers::empreinte;
use crate::sauvegarde::chiffrement;

const CLE_PREFERENCE: &str = "sauvegarde.gdrive";

/// Métadonnées non sensibles stockées dans la table `preferences`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrefGdrive {
    pub client_id: Option<String>,
    pub folder_id: Option<String>,
    pub compte_nom: Option<String>,
    pub compte_email: Option<String>,
    #[serde(default)]
    pub auto_sync: bool,
    #[serde(default = "conserver_defaut")]
    pub conserver: usize,
    pub derniere_synchro: Option<String>,
    #[serde(default)]
    pub chiffrement_actif: bool,
}

fn conserver_defaut() -> usize {
    CONSERVER_DRIVE_DEFAUT
}

impl Default for PrefGdrive {
    fn default() -> Self {
        Self {
            client_id: None,
            folder_id: None,
            compte_nom: None,
            compte_email: None,
            auto_sync: false,
            conserver: CONSERVER_DRIVE_DEFAUT,
            derniere_synchro: None,
            chiffrement_actif: false,
        }
    }
}

/// Secrets stockés EXCLUSIVEMENT dans le Gestionnaire d'identifiants de Windows.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretsGdrive {
    pub refresh_token: Option<String>,
    pub access_token: Option<String>,
    /// Timestamp UNIX (secondes) d'expiration du jeton d'accès.
    pub expire_le: Option<u64>,
    pub client_secret: Option<String>,
    /// Phrase secrète / clé de récupération pour le chiffrement `age` des sauvegardes Drive.
    pub phrase_chiffrement: Option<String>,
}

/// Clé de coffre isolée par base (comme SMTP et Clippy).
pub fn cle_coffre(chemin_base: &Path) -> String {
    let base = empreinte(chemin_base.to_string_lossy().as_bytes());
    format!("gdrive#{}", &base[..8])
}

pub fn lire_pref(conn: &Connection) -> Resultat<PrefGdrive> {
    let mut pref = match preferences::lire(conn, CLE_PREFERENCE)? {
        Some(v) => serde_json::from_value::<PrefGdrive>(v).unwrap_or_default(),
        None => PrefGdrive::default(),
    };
    pref.conserver = pref.conserver.clamp(1, 50);
    Ok(pref)
}

pub fn ecrire_pref(conn: &Connection, pref: &PrefGdrive) -> Resultat<()> {
    let v = serde_json::to_value(pref)
        .map_err(|e| AppError::base(crate::tr!("Sérialisation des réglages Google Drive : {erreur}", erreur = e)))?;
    preferences::ecrire(conn, CLE_PREFERENCE, &v)
}

pub fn lire_secrets(chemin_base: &Path) -> Resultat<SecretsGdrive> {
    let Some(brut) = coffre::lire(&cle_coffre(chemin_base))? else {
        return Ok(SecretsGdrive::default());
    };
    Ok(serde_json::from_str(&brut).unwrap_or_default())
}

pub fn ecrire_secrets(chemin_base: &Path, secrets: &SecretsGdrive) -> Resultat<()> {
    let vide = secrets.refresh_token.is_none()
        && secrets.access_token.is_none()
        && secrets.client_secret.is_none()
        && secrets.phrase_chiffrement.is_none();
    let cle = cle_coffre(chemin_base);
    if vide {
        coffre::effacer(&cle)
    } else {
        let json = serde_json::to_string(secrets)
            .map_err(|e| AppError::base(crate::tr!("Sérialisation des jetons Google Drive : {erreur}", erreur = e)))?;
        coffre::ecrire(&cle, &json)
    }
}

/// Identifiant OAuth intégré éventuellement fourni à la compilation d'une build officielle.
fn client_integre() -> Option<(String, Option<String>)> {
    let id = option_env!("ANVAYA_GDRIVE_CLIENT_ID")
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    let secret = option_env!("ANVAYA_GDRIVE_CLIENT_SECRET")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Some((id.to_string(), secret))
}

/// Retourne `(client_id, client_secret, utilise_integre)` s'il existe une configuration exploitable.
pub fn client_effectif(
    pref: &PrefGdrive,
    secrets: &SecretsGdrive,
) -> Option<(String, Option<String>, bool)> {
    if let Some(id) = pref.client_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        return Some((id.to_string(), secrets.client_secret.clone(), false));
    }
    client_integre().map(|(id, secret)| (id, secret, true))
}

pub fn masquer_client_id(id: &str) -> String {
    let chars: Vec<char> = id.chars().collect();
    if chars.len() <= 20 {
        return id.to_string();
    }
    let debut: String = chars[..8].iter().collect();
    let fin: String = chars[chars.len() - 12..].iter().collect();
    format!("{debut}…{fin}")
}

pub fn construire_etat(pref: &PrefGdrive, secrets: &SecretsGdrive) -> EtatGoogleDrive {
    let client = client_effectif(pref, secrets);
    let connecte = secrets
        .refresh_token
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let cle_chiffrement_enregistree = secrets
        .phrase_chiffrement
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    EtatGoogleDrive {
        configure: client.is_some(),
        connecte,
        compte_nom: if connecte { pref.compte_nom.clone() } else { None },
        compte_email: if connecte { pref.compte_email.clone() } else { None },
        dossier_nom: DOSSIER_DRIVE_DEFAUT.to_string(),
        auto_sync: pref.auto_sync,
        conserver: pref.conserver.clamp(1, 50),
        derniere_synchro: pref.derniere_synchro.clone(),
        client_id_masque: client.as_ref().map(|(id, _, _)| masquer_client_id(id)),
        utilise_client_integre: client.as_ref().map(|(_, _, i)| *i).unwrap_or(false),
        chiffrement_actif: pref.chiffrement_actif && cle_chiffrement_enregistree,
        cle_chiffrement_enregistree,
    }
}

pub fn enregistrer_config(
    conn: &Connection,
    chemin_base: &Path,
    saisie: &ConfigGoogleDriveSaisie,
) -> Resultat<EtatGoogleDrive> {
    let mut pref = lire_pref(conn)?;
    let mut secrets = lire_secrets(chemin_base)?;

    if let Some(auto_sync) = saisie.auto_sync {
        pref.auto_sync = auto_sync;
    }
    if let Some(conserver) = saisie.conserver {
        if !(1..=50).contains(&conserver) {
            return Err(AppError::validation(
                "conserver",
                crate::tr!("Indiquez un nombre de sauvegardes Google Drive entre 1 et 50."),
            ));
        }
        pref.conserver = conserver;
    }

    if saisie.effacer_config {
        pref.client_id = None;
        pref.folder_id = None;
        pref.compte_nom = None;
        pref.compte_email = None;
        pref.chiffrement_actif = false;
        secrets = SecretsGdrive::default();
    } else {
        if let Some(id) = saisie.client_id.as_deref().map(str::trim) {
            if !id.is_empty() {
                if id.len() < 12 {
                    return Err(AppError::validation(
                        "clientId",
                        crate::tr!("Cet identifiant client OAuth Google semble trop court."),
                    ));
                }
                let change = pref.client_id.as_deref() != Some(id);
                pref.client_id = Some(id.to_string());
                if change {
                    // Un nouveau projet OAuth exige une reconnexion propre.
                    secrets.refresh_token = None;
                    secrets.access_token = None;
                    secrets.expire_le = None;
                    pref.folder_id = None;
                    pref.compte_nom = None;
                    pref.compte_email = None;
                }
            }
        }
        if let Some(secret) = saisie.client_secret.as_deref().map(str::trim) {
            if !secret.is_empty() {
                secrets.client_secret = Some(secret.to_string());
            }
        }
        if saisie.effacer_phrase_chiffrement {
            secrets.phrase_chiffrement = None;
            pref.chiffrement_actif = false;
        }
        if let Some(phrase) = saisie.phrase_chiffrement.as_deref().map(str::trim) {
            if !phrase.is_empty() {
                let valide = chiffrement::valider_phrase(phrase)?;
                secrets.phrase_chiffrement = Some(valide);
            }
        }
        if let Some(actif) = saisie.chiffrement_actif {
            if actif && secrets.phrase_chiffrement.as_deref().map(str::trim).unwrap_or("").is_empty() {
                return Err(AppError::validation(
                    "chiffrement",
                    crate::tr!("Saisissez ou générez d'abord une phrase secrète pour activer le chiffrement Google Drive."),
                ));
            }
            pref.chiffrement_actif = actif;
        }
    }

    ecrire_secrets(chemin_base, &secrets)?;
    ecrire_pref(conn, &pref)?;
    Ok(construire_etat(&pref, &secrets))
}
