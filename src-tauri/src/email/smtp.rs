//! Connexion au serveur SMTP et envoi ; messages d'erreur en français.

use std::time::Duration;

use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};

use super::parametres::{hote_local, ParametresEmail};
use crate::error::{AppError, Resultat};

/// Transport SMTP des réglages : SSL (465), STARTTLS (587) ou sans chiffrement (serveur local).
pub fn transport(p: &ParametresEmail, mot_de_passe: Option<String>) -> Resultat<SmtpTransport> {
    let Some(serveur) = p.serveur.as_deref() else {
        return Err(AppError::validation("email", "L'envoi d'emails n'est pas réglé : Préférences › Email."));
    };
    let mut constructeur = match p.securite.as_str() {
        "ssl" => SmtpTransport::relay(serveur).map_err(|e| AppError::validation("serveur", erreur_fr(&e)))?,
        "starttls" => SmtpTransport::starttls_relay(serveur).map_err(|e| AppError::validation("serveur", erreur_fr(&e)))?,
        _ if hote_local(serveur) => SmtpTransport::builder_dangerous(serveur),
        _ => return Err(AppError::validation("securite", "Un envoi sans chiffrement n'est possible que vers un serveur de ce poste.")),
    }
    .port(p.port as u16)
    .timeout(Some(Duration::from_secs(30)));
    if let Some(utilisateur) = p.utilisateur.as_deref() {
        constructeur = constructeur.credentials(Credentials::new(utilisateur.to_string(), mot_de_passe.unwrap_or_default()));
    }
    Ok(constructeur.build())
}

/// Envoie le message ; l'erreur, en français.
pub fn envoyer(transport: &SmtpTransport, message: &Message) -> Result<(), String> {
    transport.send(message).map(|_| ()).map_err(|e| erreur_fr(&e))
}

/// Message en français d'une erreur SMTP.
pub fn erreur_fr(e: &lettre::transport::smtp::Error) -> String {
    if let Some(code) = e.status() {
        let code = u16::from(code);
        return match code {
            530 | 534 | 535 => "Identification refusée par le serveur : vérifiez l'identifiant et le mot de passe (Gmail et d'autres demandent un « mot de passe d'application »).".into(),
            550 | 551 | 553 => "Adresse refusée par le serveur : destinataire inconnu ou adresse d'expédition non autorisée.".into(),
            552 => "Message refusé : trop volumineux pour le serveur.".into(),
            554 => "Message refusé par le serveur.".into(),
            _ if e.is_transient() => format!("Serveur momentanément indisponible ({code}) : réessayez plus tard."),
            _ => format!("Le serveur a refusé l'envoi ({code})."),
        };
    }
    if e.is_timeout() {
        return "Le serveur ne répond pas : vérifiez le port et le chiffrement (465 avec SSL, 587 avec STARTTLS).".into();
    }
    // Erreur de connexion : chercher la cause dans la chaîne des erreurs.
    let mut source: Option<&(dyn std::error::Error + 'static)> = std::error::Error::source(e);
    while let Some(s) = source {
        if let Some(io) = s.downcast_ref::<std::io::Error>() {
            match io.kind() {
                std::io::ErrorKind::ConnectionRefused => {
                    return "Connexion refusée : vérifiez le nom du serveur et le port.".into();
                }
                std::io::ErrorKind::TimedOut => {
                    return "Le serveur ne répond pas : vérifiez le port et le chiffrement (465 avec SSL, 587 avec STARTTLS).".into();
                }
                _ if io.raw_os_error() == Some(11001) => return "Serveur introuvable : vérifiez son nom.".into(),
                _ => {}
            }
        }
        source = s.source();
    }
    if e.is_client() {
        return format!("Échange impossible avec le serveur : {e}.");
    }
    "Connexion sécurisée impossible : vérifiez le serveur, le port et le chiffrement (465 avec SSL, 587 avec STARTTLS).".into()
}
