//! Connexion au serveur SMTP et envoi ; messages d'erreur en français.

use std::time::Duration;

use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};

use super::parametres::{hote_local, ParametresEmail};
use crate::error::{AppError, Resultat};
use crate::tr;

/// Transport SMTP des réglages : SSL (465), STARTTLS (587) ou sans chiffrement (serveur local).
pub fn transport(p: &ParametresEmail, mot_de_passe: Option<String>) -> Resultat<SmtpTransport> {
    let Some(serveur) = p.serveur.as_deref() else {
        return Err(AppError::validation("email", tr!("L'envoi d'emails n'est pas réglé : Préférences › Email.")));
    };
    let mut constructeur = match p.securite.as_str() {
        "ssl" => SmtpTransport::relay(serveur).map_err(|e| AppError::validation("serveur", erreur_fr(&e)))?,
        "starttls" => SmtpTransport::starttls_relay(serveur).map_err(|e| AppError::validation("serveur", erreur_fr(&e)))?,
        _ if hote_local(serveur) => SmtpTransport::builder_dangerous(serveur),
        _ => return Err(AppError::validation("securite", tr!("Un envoi sans chiffrement n'est possible que vers un serveur de ce poste."))),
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
            530 | 534 | 535 => tr!("Identification refusée par le serveur : vérifiez l'identifiant et le mot de passe (Gmail et d'autres demandent un « mot de passe d'application »)."),
            550 | 551 | 553 => tr!("Adresse refusée par le serveur : destinataire inconnu ou adresse d'expédition non autorisée."),
            552 => tr!("Message refusé : trop volumineux pour le serveur."),
            554 => tr!("Message refusé par le serveur."),
            _ if e.is_transient() => tr!("Serveur momentanément indisponible ({code}) : réessayez plus tard.", code = code),
            _ => tr!("Le serveur a refusé l'envoi ({code}).", code = code),
        };
    }
    if e.is_timeout() {
        return tr!("Le serveur ne répond pas : vérifiez le port et le chiffrement (465 avec SSL, 587 avec STARTTLS).");
    }
    // Erreur de connexion : chercher la cause dans la chaîne des erreurs.
    let mut source: Option<&(dyn std::error::Error + 'static)> = std::error::Error::source(e);
    while let Some(s) = source {
        if let Some(io) = s.downcast_ref::<std::io::Error>() {
            match io.kind() {
                std::io::ErrorKind::ConnectionRefused => {
                    return tr!("Connexion refusée : vérifiez le nom du serveur et le port.");
                }
                std::io::ErrorKind::TimedOut => {
                    return tr!("Le serveur ne répond pas : vérifiez le port et le chiffrement (465 avec SSL, 587 avec STARTTLS).");
                }
                _ if io.raw_os_error() == Some(11001) => return tr!("Serveur introuvable : vérifiez son nom."),
                _ => {}
            }
        }
        source = s.source();
    }
    if e.is_client() {
        return tr!("Échange impossible avec le serveur : {e}.", e = e);
    }
    tr!("Connexion sécurisée impossible : vérifiez le serveur, le port et le chiffrement (465 avec SSL, 587 avec STARTTLS).")
}
