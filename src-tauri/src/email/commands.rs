//! Commandes email : réglages (SMTP et Microsoft Graph), modèles, préparation et envoi
//! d'un document, journal. L'envoi se fait hors du verrou de la base.

use std::net::TcpListener;
use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use super::envoi::{self, EnvoiEmail, PreparationEnvoi, SaisieEnvoi};
use super::graph::{self, ConfigMicrosoftGraphSaisie, MODE_MICROSOFT_GRAPH, PointsAccesGraph};
use super::modeles::{self, ModeleEmail};
use super::parametres::{self, ParametresEmail};
use crate::commun::{hors_verrou, oauth};
use crate::db::Db;
use crate::societes::Courante;
use crate::error::{AppError, Resultat};
use crate::ventes::model::DocumentDetail;
use crate::ventes::repo;

/// La société ouverte : le chemin de sa base distingue son mot de passe et ses jetons dans le coffre.
pub struct EtatEmail {
    pub courante: Courante,
}

impl EtatEmail {
    pub fn chemin_base(&self) -> PathBuf {
        self.courante.chemin_base()
    }
}

#[tauri::command]
pub async fn lire_parametres_email(db: State<'_, Db>, etat: State<'_, EtatEmail>) -> Resultat<ParametresEmail> {
    parametres::lire(&*db.connexion()?, &etat.chemin_base())
}

#[tauri::command]
pub async fn enregistrer_parametres_email(
    db: State<'_, Db>,
    etat: State<'_, EtatEmail>,
    parametres_saisis: ParametresEmail,
    mot_de_passe: Option<String>,
) -> Resultat<ParametresEmail> {
    parametres::enregistrer(&*db.connexion()?, &etat.chemin_base(), parametres_saisis, mot_de_passe)
}

#[tauri::command]
pub async fn msgraph_enregistrer_config(
    db: State<'_, Db>,
    etat: State<'_, EtatEmail>,
    config: ConfigMicrosoftGraphSaisie,
) -> Resultat<ParametresEmail> {
    let conn = db.connexion()?;
    graph::enregistrer_config(&conn, &etat.chemin_base(), &config)?;
    parametres::lire(&conn, &etat.chemin_base())
}

#[tauri::command]
pub async fn msgraph_connecter(
    app: AppHandle,
    db: State<'_, Db>,
    etat: State<'_, EtatEmail>,
) -> Resultat<ParametresEmail> {
    let _operation = db.operation();
    let (mut pref, mut secrets) = {
        let conn = db.connexion()?;
        (graph::lire_pref(&conn)?, graph::lire_secrets(&etat.chemin_base())?)
    };
    let (client_id, _) = graph::client_effectif(&pref).ok_or_else(|| {
        AppError::validation(
            "email",
            crate::tr!("Saisissez d'abord votre Application (client) ID Microsoft Entra ID pour connecter Outlook."),
        )
    })?;
    let tenant_id = pref.tenant_id.clone();

    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| AppError::base(crate::tr!("Impossible d'ouvrir le port local OAuth : {e}", e = e)))?;
    let port = listener
        .local_addr()
        .map_err(|e| AppError::base(crate::tr!("Adresse locale OAuth illisible : {e}", e = e)))?
        .port();
    // Microsoft Entra ID accepte tout port sur http://localhost pour une appli cliente publique de bureau.
    let redirect_uri = format!("http://localhost:{port}/callback");
    let (verifier, challenge) = oauth::generer_pkce()?;
    let state = oauth::generer_state()?;
    let points = PointsAccesGraph::default();
    let auth_url = graph::construire_url_auth(&points, &tenant_id, &client_id, &redirect_uri, &state, &challenge);

    app.opener()
        .open_url(&auth_url, None::<&str>)
        .map_err(|e| AppError::base(crate::tr!("Impossible d'ouvrir le navigateur système : {e}", e = e)))?;

    let (jeton, profil) = hors_verrou(move || {
        let code = oauth::attendre_callback(listener, &state, oauth::TIMEOUT_OAUTH, "email", "Outlook")?; // i18n-ignorer : nom de marque
        let agent = oauth::agent_http(30);
        let jeton = graph::echanger_code(&agent, &points, &tenant_id, &client_id, &code, &redirect_uri, &verifier)?;
        let profil = graph::lire_profil(&agent, &points, &jeton.access_token).unwrap_or((None, None));
        Ok::<_, AppError>((jeton, profil))
    })
    .await??;

    let refresh = jeton.refresh_token.or_else(|| secrets.refresh_token.clone()).ok_or_else(|| {
        AppError::validation(
            "email",
            crate::tr!("Microsoft n'a pas renvoyé de jeton permanent (refresh_token). Vérifiez que la permission offline_access est autorisée."),
        )
    })?;
    secrets.refresh_token = Some(refresh);
    secrets.access_token = Some(jeton.access_token);
    secrets.expire_le = Some(oauth::maintenant_unix() + jeton.expires_in.unwrap_or(3600));

    pref.mode_envoi = MODE_MICROSOFT_GRAPH.to_string();
    pref.compte_nom = profil.0;
    pref.compte_email = profil.1.clone();

    graph::ecrire_secrets(&etat.chemin_base(), &secrets)?;
    let conn = db.connexion()?;
    graph::ecrire_pref(&conn, &pref)?;
    // Pré-remplir l'adresse d'expédition si elle était encore vide.
    if let Some(email) = profil.1 {
        let _ = conn.execute(
            "UPDATE parametres_email SET expediteur_email = ?1 WHERE id = 1 AND (expediteur_email IS NULL OR trim(expediteur_email) = '')",
            [email.to_lowercase()],
        );
    }
    parametres::lire(&conn, &etat.chemin_base())
}

#[tauri::command]
pub async fn msgraph_deconnecter(
    db: State<'_, Db>,
    etat: State<'_, EtatEmail>,
) -> Resultat<ParametresEmail> {
    let conn = db.connexion()?;
    let mut pref = graph::lire_pref(&conn)?;
    pref.compte_nom = None;
    pref.compte_email = None;
    graph::ecrire_secrets(&etat.chemin_base(), &graph::SecretsGraph::default())?;
    graph::ecrire_pref(&conn, &pref)?;
    parametres::lire(&conn, &etat.chemin_base())
}

/// Envoie un email de test à l'adresse d'expédition.
#[tauri::command]
pub async fn tester_email(db: State<'_, Db>, etat: State<'_, EtatEmail>) -> Resultat<String> {
    let _operation = db.operation();
    let (canal, destinataire) = envoi::message_de_test(&*db.connexion()?, &etat.chemin_base())?;
    hors_verrou(move || envoi::envoyer(&canal))
        .await?
        .map_err(|m| AppError::validation("serveur", m))?;
    Ok(destinataire)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Variable {
    pub nom: &'static str,
    pub description: String,
}

#[tauri::command]
pub async fn variables_modeles_email() -> Resultat<Vec<Variable>> {
    Ok(modeles::variables().into_iter().map(|(nom, description)| Variable { nom, description }).collect())
}

#[tauri::command]
pub async fn lister_modeles_email(db: State<'_, Db>) -> Resultat<Vec<ModeleEmail>> {
    modeles::lister(&*db.connexion()?, crate::i18n::langue_interface())
}

#[tauri::command]
pub async fn enregistrer_modele_email(db: State<'_, Db>, modele: ModeleEmail) -> Resultat<i64> {
    modeles::enregistrer(&mut *db.connexion()?, modele)
}

#[tauri::command]
pub async fn supprimer_modele_email(db: State<'_, Db>, id: i64) -> Resultat<()> {
    modeles::supprimer(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn preparer_envoi_document(db: State<'_, Db>, etat: State<'_, EtatEmail>, id: i64, modele_id: Option<i64>) -> Resultat<PreparationEnvoi> {
    envoi::preparer(&*db.connexion()?, &etat.chemin_base(), id, modele_id)
}

/// Envoie le document et son PDF ; l'envoi (réussi ou non) est inscrit au journal.
#[tauri::command]
pub async fn envoyer_document_vente(db: State<'_, Db>, etat: State<'_, EtatEmail>, id: i64, envoi: SaisieEnvoi) -> Resultat<DocumentDetail> {
    let _operation = db.operation();
    let pret = envoi::preparer_message(&*db.connexion()?, &etat.chemin_base(), id, &envoi)?;
    let canal = pret.canal.clone();
    let resultat = hors_verrou(move || envoi::envoyer(&canal)).await?;
    let mut conn = db.connexion()?;
    envoi::journaliser(&mut conn, &pret, resultat.as_ref().err().map(String::as_str))?;
    match resultat {
        Ok(()) => repo::lire(&conn, id),
        Err(message) => Err(AppError::validation("envoi", message)),
    }
}

#[tauri::command]
pub async fn lister_envois_document(db: State<'_, Db>, id: i64) -> Resultat<Vec<EnvoiEmail>> {
    envoi::lister(&*db.connexion()?, id)
}
