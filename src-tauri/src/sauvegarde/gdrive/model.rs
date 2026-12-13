use serde::{Deserialize, Serialize};

pub const DOSSIER_DRIVE_DEFAUT: &str = "anvaya - Sauvegardes";
pub const CONSERVER_DRIVE_DEFAUT: usize = 10;
pub const SCOPE_DRIVE_FILE: &str = "https://www.googleapis.com/auth/drive.file";

/// État affiché dans Paramètres › Sauvegarde › Google Drive (aucun secret exposé).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatGoogleDrive {
    pub configure: bool,
    pub connecte: bool,
    pub compte_nom: Option<String>,
    pub compte_email: Option<String>,
    pub dossier_nom: String,
    pub auto_sync: bool,
    pub conserver: usize,
    pub derniere_synchro: Option<String>,
    pub client_id_masque: Option<String>,
    pub utilise_client_integre: bool,
    pub chiffrement_actif: bool,
    pub cle_chiffrement_enregistree: bool,
}

/// Paramètres enregistrés depuis l'écran Sauvegarde.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigGoogleDriveSaisie {
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    #[serde(default)]
    pub effacer_config: bool,
    pub auto_sync: Option<bool>,
    pub conserver: Option<usize>,
    pub chiffrement_actif: Option<bool>,
    pub phrase_chiffrement: Option<String>,
    #[serde(default)]
    pub effacer_phrase_chiffrement: bool,
}

/// Sauvegarde distante listée dans le dossier Google Drive d'anvaya.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SauvegardeDrive {
    pub id: String,
    pub nom: String,
    pub taille: u64,
    pub date: Option<String>,
    #[serde(default)]
    pub chiffree: bool,
}

/// Points d'accès Google (surchargeables pour les tests unitaires hors ligne).
#[derive(Debug, Clone)]
pub struct PointsAcces {
    pub auth_url: String,
    pub token_url: String,
    pub revoke_url: String,
    pub api_base: String,
    pub upload_base: String,
}

impl Default for PointsAcces {
    fn default() -> Self {
        Self {
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth".to_string(),
            token_url: "https://oauth2.googleapis.com/token".to_string(),
            revoke_url: "https://oauth2.googleapis.com/revoke".to_string(),
            api_base: "https://www.googleapis.com/drive/v3".to_string(),
            upload_base: "https://www.googleapis.com/upload/drive/v3".to_string(),
        }
    }
}
