use std::net::TcpListener;
use std::time::Duration;

use serde::Deserialize;

use super::coffre::SecretsGdrive;
use super::model::{PointsAcces, SCOPE_DRIVE_FILE};
pub use crate::commun::oauth::{
    TIMEOUT_OAUTH, agent_http, encoder_url, generer_pkce, generer_state, maintenant_unix,
};
use crate::error::{AppError, Resultat};

#[derive(Debug, Clone, Deserialize)]
pub struct ReponseJeton {
    pub access_token: String,
    pub expires_in: Option<u64>,
    pub refresh_token: Option<String>,
}

pub fn construire_url_auth(
    points: &PointsAcces,
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    challenge: &str,
) -> String {
    format!(
        "{}?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent&state={}&code_challenge={}&code_challenge_method=S256",
        points.auth_url,
        encoder_url(client_id),
        encoder_url(redirect_uri),
        encoder_url(SCOPE_DRIVE_FILE),
        encoder_url(state),
        encoder_url(challenge),
    )
}

#[cfg(test)]
pub fn parser_callback_http(premiere_ligne: &str) -> Resultat<(String, String)> {
    crate::commun::oauth::parser_callback_http(premiere_ligne, "googleDrive", "Google Drive")
}

pub fn attendre_callback(
    listener: TcpListener,
    state_attendu: &str,
    timeout: Duration,
) -> Resultat<String> {
    crate::commun::oauth::attendre_callback(listener, state_attendu, timeout, "googleDrive", "Google Drive")
}

fn poster_formulaire_token(agent: &ureq::Agent, url: &str, paires: &[(&str, &str)]) -> Resultat<ReponseJeton> {
    let corps = paires
        .iter()
        .map(|(k, v)| format!("{}={}", encoder_url(k), encoder_url(v)))
        .collect::<Vec<_>>()
        .join("&");

    let mut rep = agent
        .post(url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(corps.as_bytes())
        .map_err(|e| AppError::base(crate::tr!("Impossible de joindre Google OAuth : {erreur}", erreur = e)))?;

    let statut = rep.status().as_u16();
    let texte = rep.body_mut().read_to_string().unwrap_or_default();
    if !(200..300).contains(&statut) {
        let msg = if statut == 400 || statut == 401 {
            crate::tr!("Identifiants OAuth Google invalides ou session expirée. Vérifiez votre Client ID / Secret ou reconnectez Google Drive.")
        } else {
            crate::tr!("Erreur temporaire du service d'authentification Google.")
        };
        return Err(AppError::validation("googleDrive", format!("{msg} (HTTP {statut})")));
    }

    serde_json::from_str::<ReponseJeton>(&texte)
        .map_err(|e| AppError::base(crate::tr!("Réponse OAuth Google illisible : {erreur}", erreur = e)))
}

pub fn echanger_code(
    agent: &ureq::Agent,
    points: &PointsAcces,
    client_id: &str,
    client_secret: Option<&str>,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> Resultat<ReponseJeton> {
    let mut paires = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("client_id", client_id),
        ("redirect_uri", redirect_uri),
        ("code_verifier", verifier),
    ];
    if let Some(sec) = client_secret.filter(|s| !s.trim().is_empty()) {
        paires.push(("client_secret", sec));
    }
    poster_formulaire_token(agent, &points.token_url, &paires)
}

pub fn rafraichir_jeton(
    agent: &ureq::Agent,
    points: &PointsAcces,
    client_id: &str,
    client_secret: Option<&str>,
    refresh_token: &str,
) -> Resultat<ReponseJeton> {
    let mut paires = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
        ("client_id", client_id),
    ];
    if let Some(sec) = client_secret.filter(|s| !s.trim().is_empty()) {
        paires.push(("client_secret", sec));
    }
    poster_formulaire_token(agent, &points.token_url, &paires)
}

/// Révocation best-effort (n'empêche jamais la déconnexion locale).
pub fn revoquer_jeton(agent: &ureq::Agent, points: &PointsAcces, token: &str) {
    let corps = format!("token={}", encoder_url(token));
    let _ = agent
        .post(&points.revoke_url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(corps.as_bytes());
}

/// Retourne un `access_token` valide et éventuellement les secrets mis à jour si un rafraîchissement a eu lieu.
pub fn obtenir_access_token_valide(
    agent: &ureq::Agent,
    points: &PointsAcces,
    client_id: &str,
    secrets: &SecretsGdrive,
) -> Resultat<(String, Option<SecretsGdrive>)> {
    let now = maintenant_unix();
    if let (Some(tok), Some(exp)) = (secrets.access_token.as_deref(), secrets.expire_le) {
        if !tok.is_empty() && exp > now + 60 {
            return Ok((tok.to_string(), None));
        }
    }
    let refresh = secrets
        .refresh_token
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            AppError::validation(
                "googleDrive",
                crate::tr!("Aucun compte Google Drive connecté. Cliquez sur « Connecter Google Drive »."),
            )
        })?;

    let rep = rafraichir_jeton(
        agent,
        points,
        client_id,
        secrets.client_secret.as_deref(),
        refresh,
    )?;
    let mut maj = secrets.clone();
    maj.access_token = Some(rep.access_token.clone());
    maj.expire_le = Some(now + rep.expires_in.unwrap_or(3600));
    if let Some(nouveau_refresh) = rep.refresh_token.filter(|s| !s.trim().is_empty()) {
        maj.refresh_token = Some(nouveau_refresh);
    }
    Ok((rep.access_token, Some(maj)))
}
