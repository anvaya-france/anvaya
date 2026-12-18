//! Préférences › Email : serveur SMTP, expéditeur, signature. Le mot de passe est dans le
//! coffre (voir `coffre.rs`), jamais dans la base.

use std::path::Path;
use std::str::FromStr;

use lettre::message::Mailbox;
use rusqlite::{named_params, Connection};
use serde::{Deserialize, Serialize};

use super::coffre;
use super::graph::{self, EtatMicrosoftGraph, MODE_MICROSOFT_GRAPH, MODE_SMTP};
use crate::commun::saisie::texte;
use crate::error::{AppError, Resultat};
use crate::tr;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParametresEmail {
    pub serveur: Option<String>,
    pub port: i64,
    /// ssl (465), starttls (587) ou aucune (serveur local).
    pub securite: String,
    pub utilisateur: Option<String>,
    pub expediteur_email: Option<String>,
    pub expediteur_nom: Option<String>,
    pub repondre_a: Option<String>,
    pub copie_a_moi: bool,
    pub signature: String,
    /// Un mot de passe est rangé dans le gestionnaire d'identifiants (lecture seule).
    #[serde(default)]
    pub mot_de_passe_enregistre: bool,
    /// Serveur et expéditeur renseignés (ou compte Microsoft Graph connecté) : l'envoi est possible (lecture seule).
    #[serde(default)]
    pub configure: bool,
    /// `smtp` (par défaut) ou `microsoft_graph` (Outlook / Microsoft 365).
    #[serde(default = "mode_envoi_defaut")]
    pub mode_envoi: String,
    /// État de connexion Outlook / Microsoft Graph (lecture seule).
    #[serde(default)]
    pub microsoft_graph: EtatMicrosoftGraph,
}

fn mode_envoi_defaut() -> String {
    MODE_SMTP.to_string()
}

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

/// Serveur sur ce poste : seul cas où un envoi sans chiffrement est accepté.
pub fn hote_local(serveur: &str) -> bool {
    matches!(serveur.trim().to_lowercase().as_str(), "localhost" | "127.0.0.1" | "::1" | "[::1]")
}

/// Adresse email (avec ou sans nom) acceptée par le serveur d'envoi.
pub fn adresse(texte: &str) -> Option<Mailbox> {
    Mailbox::from_str(texte.trim()).ok()
}

fn cle_de(p: &ParametresEmail, chemin_base: &Path) -> Option<String> {
    match (p.serveur.as_deref(), p.utilisateur.as_deref()) {
        (Some(s), Some(u)) => Some(coffre::cle(s, u, chemin_base)),
        _ => None,
    }
}

pub fn lire(conn: &Connection, chemin_base: &Path) -> Resultat<ParametresEmail> {
    let mut p = conn.query_row(
        "SELECT serveur, port, securite, utilisateur, expediteur_email, expediteur_nom, repondre_a, copie_a_moi, signature
           FROM parametres_email WHERE id = 1",
        [],
        |r| {
            Ok(ParametresEmail {
                serveur: r.get(0)?,
                port: r.get(1)?,
                securite: r.get(2)?,
                utilisateur: r.get(3)?,
                expediteur_email: r.get(4)?,
                expediteur_nom: r.get(5)?,
                repondre_a: r.get(6)?,
                copie_a_moi: r.get(7)?,
                signature: r.get(8)?,
                ..Default::default()
            })
        },
    )?;
    let pref_graph = graph::lire_pref(conn)?;
    let secrets_graph = graph::lire_secrets(chemin_base)?;
    p.mode_envoi = pref_graph.mode_envoi.clone();
    p.microsoft_graph = graph::construire_etat(&pref_graph, &secrets_graph);
    if p.mode_envoi == MODE_MICROSOFT_GRAPH {
        p.configure = p.microsoft_graph.connecte;
        if p.expediteur_email.is_none() {
            p.expediteur_email = p.microsoft_graph.compte_email.clone();
        }
    } else {
        p.configure = p.serveur.is_some() && p.expediteur_email.is_some();
    }
    p.mot_de_passe_enregistre = match cle_de(&p, chemin_base) {
        Some(cle) => coffre::lire(&cle)?.is_some(),
        None => false,
    };
    Ok(p)
}

/// Mot de passe rangé pour ces réglages.
pub fn mot_de_passe(p: &ParametresEmail, chemin_base: &Path) -> Resultat<Option<String>> {
    match cle_de(p, chemin_base) {
        Some(cle) => coffre::lire(&cle),
        None => Ok(None),
    }
}

/// Enregistre les réglages. `mot_de_passe` : `None` garde celui rangé, `Some("")` l'efface,
/// `Some(x)` le remplace. Il suit le serveur et l'identifiant s'ils changent.
pub fn enregistrer(conn: &Connection, chemin_base: &Path, saisie: ParametresEmail, mot_de_passe: Option<String>) -> Resultat<ParametresEmail> {
    let mode_envoi = if saisie.mode_envoi == MODE_MICROSOFT_GRAPH {
        MODE_MICROSOFT_GRAPH
    } else {
        MODE_SMTP
    };
    let serveur = texte(saisie.serveur).map(|s| s.to_lowercase());
    let utilisateur = texte(saisie.utilisateur);
    let expediteur_email = texte(saisie.expediteur_email).map(|s| s.to_lowercase());
    let repondre_a = texte(saisie.repondre_a);
    if mode_envoi == MODE_SMTP {
        if !matches!(saisie.securite.as_str(), "ssl" | "starttls" | "aucune") {
            return erreur("securite", tr!("Type de chiffrement inconnu."));
        }
        if !(1..=65_535).contains(&saisie.port) {
            return erreur("port", tr!("Le port va de 1 à 65535 (465 pour SSL, 587 pour STARTTLS)."));
        }
        if let Some(s) = &serveur {
            if s.contains(char::is_whitespace) || s.contains('/') {
                return erreur("serveur", tr!("Indiquez le nom du serveur seul (ex. smtp.gmail.com)."));
            }
            if saisie.securite == "aucune" && !hote_local(s) {
                return erreur("securite", tr!("Un envoi sans chiffrement n'est possible que vers un serveur de ce poste : choisissez SSL ou STARTTLS."));
            }
            if expediteur_email.is_none() {
                return erreur("expediteurEmail", tr!("Indiquez l'adresse d'expédition."));
            }
        }
    }
    if let Some(e) = &expediteur_email {
        if adresse(e).is_none() {
            return erreur("expediteurEmail", tr!("Adresse email invalide."));
        }
    }
    if let Some(r) = &repondre_a {
        if adresse(r).is_none() {
            return erreur("repondreA", tr!("Adresse email invalide."));
        }
    }
    let nouveau_mdp = mot_de_passe.map(|m| m.trim_end_matches(['\r', '\n']).to_string());
    if mode_envoi == MODE_SMTP && nouveau_mdp.as_deref().is_some_and(|m| !m.is_empty()) && utilisateur.is_none() {
        return erreur("utilisateur", tr!("Indiquez l'identifiant qui accompagne ce mot de passe."));
    }

    // Mémoriser le mode d'envoi choisi (SMTP ou Microsoft Graph).
    let mut pref_graph = graph::lire_pref(conn)?;
    if pref_graph.mode_envoi != mode_envoi {
        pref_graph.mode_envoi = mode_envoi.to_string();
        graph::ecrire_pref(conn, &pref_graph)?;
    }

    // Le mot de passe suit le serveur et l'identifiant.
    let avant = lire(conn, chemin_base)?;
    let ancienne_cle = cle_de(&avant, chemin_base);
    let apres = ParametresEmail { serveur: serveur.clone(), utilisateur: utilisateur.clone(), ..Default::default() };
    let nouvelle_cle = cle_de(&apres, chemin_base);
    let ancien_mdp = match &ancienne_cle {
        Some(c) => coffre::lire(c)?,
        None => None,
    };
    let a_ranger = match nouveau_mdp {
        Some(m) if m.is_empty() => None,
        Some(m) => Some(m),
        None => ancien_mdp,
    };
    if let Some(c) = &ancienne_cle {
        if Some(c) != nouvelle_cle.as_ref() || a_ranger.is_none() {
            coffre::effacer(c)?;
        }
    }
    if let (Some(c), Some(m)) = (&nouvelle_cle, &a_ranger) {
        coffre::ecrire(c, m)?;
    }

    let securite_stockee = if matches!(saisie.securite.as_str(), "ssl" | "starttls" | "aucune") {
        saisie.securite.as_str()
    } else {
        "starttls"
    };
    let port_stocke = saisie.port.clamp(1, 65_535);

    conn.execute(
        "UPDATE parametres_email SET serveur = :serveur, port = :port, securite = :securite, utilisateur = :utilisateur,
                expediteur_email = :expediteur_email, expediteur_nom = :expediteur_nom, repondre_a = :repondre_a,
                copie_a_moi = :copie, signature = :signature
          WHERE id = 1",
        named_params! {
            ":serveur": serveur, ":port": port_stocke, ":securite": securite_stockee, ":utilisateur": utilisateur,
            ":expediteur_email": expediteur_email, ":expediteur_nom": texte(saisie.expediteur_nom),
            ":repondre_a": repondre_a, ":copie": saisie.copie_a_moi, ":signature": saisie.signature.trim_end(),
        },
    )?;
    lire(conn, chemin_base)
}
