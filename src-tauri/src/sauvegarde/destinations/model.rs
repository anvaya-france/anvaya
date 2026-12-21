//! Destinations hors site (FTPS, SFTP) : ce qui est enregistré, ce que voit l'écran.

use serde::{Deserialize, Serialize};

pub const CONSERVER_DEFAUT: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocole {
    Ftps,
    Sftp,
}

fn conserver_defaut() -> usize {
    CONSERVER_DEFAUT
}

fn vrai() -> bool {
    true
}

/// Une destination (préférence `sauvegarde.destinations` de la société, sans aucun secret).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Destination {
    pub id: String,
    pub nom: String,
    pub protocole: Protocole,
    pub hote: String,
    pub port: u16,
    /// FTPS implicite (TLS dès la connexion, port 990) ; sinon explicite (`AUTH TLS`, port 21).
    #[serde(default)]
    pub ftps_implicite: bool,
    pub utilisateur: String,
    /// Dossier distant (absolu), ex. `/anvaya`.
    pub dossier: String,
    /// Les sauvegardes de la base (toujours chiffrées).
    pub sauvegardes: bool,
    /// Les archives fiscales (signées, en clair : faites pour être remises).
    pub archives: bool,
    #[serde(default = "conserver_defaut")]
    pub conserver: usize,
    /// SFTP : fichier de la clé privée (OpenSSH) ; la clé reste dans ce fichier.
    pub cle_privee: Option<String>,
    /// Empreinte du serveur épinglée à la première connexion : clé d'hôte SSH (`SHA256:…`), ou
    /// certificat TLS auto-signé (un certificat reconnu par une autorité n'a pas besoin d'épinglage).
    pub empreinte_serveur: Option<String>,
    #[serde(default = "vrai")]
    pub actif: bool,
    pub derniere_synchro: Option<String>,
    pub derniere_erreur: Option<String>,
    /// Fichiers locaux qui n'ont pas pu partir : renvoyés au prochain envoi.
    #[serde(default)]
    pub en_attente: Vec<String>,
}

/// Secrets d'une destination, dans le coffre Windows seulement.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Secrets {
    pub mot_de_passe: Option<String>,
    /// Phrase de la clé privée SFTP, si elle en a une.
    pub phrase_cle: Option<String>,
}

/// Ce que voit l'écran : la destination, et ce qui est enregistré dans le coffre (jamais sa valeur).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatDestination {
    #[serde(flatten)]
    pub destination: Destination,
    pub mot_de_passe_enregistre: bool,
    pub phrase_cle_enregistree: bool,
}

/// Formulaire « Destination » : mot de passe et phrase vides = inchangés.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieDestination {
    pub id: Option<String>,
    pub nom: String,
    pub protocole: Option<Protocole>,
    pub hote: String,
    pub port: Option<u16>,
    #[serde(default)]
    pub ftps_implicite: bool,
    pub utilisateur: String,
    pub dossier: String,
    #[serde(default)]
    pub sauvegardes: bool,
    #[serde(default)]
    pub archives: bool,
    pub conserver: Option<usize>,
    pub cle_privee: Option<String>,
    pub mot_de_passe: Option<String>,
    pub phrase_cle: Option<String>,
    /// Empreinte vue et confirmée par l'utilisateur après « Tester la connexion ».
    pub empreinte_serveur: Option<String>,
    pub actif: Option<bool>,
}

/// Une sauvegarde présente sur une destination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SauvegardeDistante {
    pub nom: String,
    pub taille: u64,
    /// Date locale `AAAA-MM-JJTHH:MM:SS`, si le serveur la donne.
    pub date: Option<String>,
    pub chiffree: bool,
}

/// Résultat de « Tester la connexion ».
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatTest {
    /// Empreinte du serveur vue pendant le test.
    pub empreinte: Option<String>,
    /// Vrai si elle est déjà épinglée, ou si le certificat est reconnu par une autorité.
    pub connue: bool,
}

/// Bilan d'un envoi, pour l'écran.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanEnvoi {
    pub envoyes: usize,
    pub en_attente: usize,
    pub erreurs: Vec<String>,
}
