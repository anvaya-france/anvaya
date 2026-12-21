//! Destinations hors site : serveurs FTPS et SFTP de l'utilisateur ou de son expert-comptable
//! (docs/sauvegarde.md « Destinations hors site »).
//!
//! Une destination reçoit les sauvegardes de la base, **toujours chiffrées** (format `age`, phrase
//! secrète des sauvegardes hors site, commune avec Google Drive), et/ou les archives fiscales
//! (signées, faites pour être remises : en clair). Le serveur est reconnu par son empreinte,
//! épinglée à la première connexion. Un envoi qui échoue attend et repart plus tard. Les
//! sauvegardes se restaurent depuis la destination (restauration tracée habituelle).
//!
//! Disposition sur le serveur : `<dossier>/<société>/sauvegardes/auto-….sqlite.age` (rotation) et
//! `<dossier>/<société>/archives-fiscales/archive-fiscale-….zip` (jamais supprimées).

pub mod commands;
pub mod ftps;
pub mod model;
pub mod sftp;
pub mod transport;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::Connection;
use serde_json::json;

use self::model::{BilanEnvoi, Destination, EtatDestination, Protocole, ResultatTest, SaisieDestination, SauvegardeDistante, Secrets, CONSERVER_DEFAUT};
use self::transport::{Epinglage, Session, Transport};
use crate::commun::preferences;
use crate::email::coffre;
use crate::error::{AppError, Resultat};
use crate::impression::fichiers::empreinte;
use crate::sauvegarde::chiffrement;
use crate::tr;

const CLE: &str = "sauvegarde.destinations";
/// Délai d'une opération réseau.
pub const DELAI: Duration = Duration::from_secs(30);
/// À la fermeture : ne jamais retenir l'arrêt longtemps (comme Google Drive).
pub const DELAI_FERMETURE: Duration = Duration::from_secs(8);
const EN_ATTENTE_MAX: usize = 20;

// ---------------------------------------------------------------------------
// Enregistrement
// ---------------------------------------------------------------------------

pub fn lire(conn: &Connection) -> Resultat<Vec<Destination>> {
    Ok(preferences::lire(conn, CLE)?.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default())
}

fn ecrire(conn: &Connection, liste: &[Destination]) -> Resultat<()> {
    preferences::ecrire(conn, CLE, &serde_json::to_value(liste).map_err(|e| AppError::base(e.to_string()))?)
}

/// Clé du coffre : par destination et par base (comme Google Drive, SMTP et Clippy).
fn cle_coffre(chemin_base: &Path, id: &str) -> String {
    let base = empreinte(chemin_base.to_string_lossy().as_bytes());
    format!("destination#{id}#{}", &base[..8])
}

pub fn lire_secrets(chemin_base: &Path, id: &str) -> Resultat<Secrets> {
    Ok(coffre::lire(&cle_coffre(chemin_base, id))?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

fn ecrire_secrets(chemin_base: &Path, id: &str, s: &Secrets) -> Resultat<()> {
    let cle = cle_coffre(chemin_base, id);
    if s.mot_de_passe.is_none() && s.phrase_cle.is_none() {
        return coffre::effacer(&cle);
    }
    coffre::ecrire(&cle, &serde_json::to_string(s).map_err(|e| AppError::base(e.to_string()))?)
}

/// La phrase secrète des sauvegardes hors site (commune avec Google Drive), si elle existe.
pub fn phrase_hors_site(chemin_base: &Path) -> Option<String> {
    crate::sauvegarde::gdrive::coffre::lire_secrets(chemin_base)
        .ok()
        .and_then(|s| s.phrase_chiffrement)
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
}

pub fn etats(conn: &Connection, chemin_base: &Path) -> Resultat<Vec<EtatDestination>> {
    Ok(lire(conn)?
        .into_iter()
        .map(|d| {
            let s = lire_secrets(chemin_base, &d.id).unwrap_or_default();
            EtatDestination { mot_de_passe_enregistre: s.mot_de_passe.is_some(), phrase_cle_enregistree: s.phrase_cle.is_some(), destination: d }
        })
        .collect())
}

fn invalide(champ: &str, message: String) -> AppError {
    AppError::validation(champ, message)
}

fn identifiant() -> Resultat<String> {
    let mut o = [0u8; 8];
    getrandom::fill(&mut o).map_err(|e| AppError::base(e.to_string()))?;
    Ok(crate::conformite::cles::hex(&o))
}

/// Contrôle la saisie et en fait une destination (sans l'enregistrer).
pub fn depuis_saisie(s: &SaisieDestination, existante: Option<&Destination>, phrase_presente: bool) -> Resultat<Destination> {
    let nom = s.nom.trim();
    if nom.is_empty() || nom.chars().count() > 60 {
        return Err(invalide("nom", tr!("Donnez un nom à cette destination (60 caractères au plus).")));
    }
    let protocole = s.protocole.unwrap_or(Protocole::Sftp);
    let hote = s.hote.trim().trim_start_matches("sftp://").trim_start_matches("ftps://").trim_end_matches('/');
    if hote.is_empty() || hote.contains(char::is_whitespace) || hote.contains('/') {
        return Err(invalide("hote", tr!("Adresse du serveur invalide (ex. sftp.cabinet-comptable.fr).")));
    }
    let port = s.port.unwrap_or(match (protocole, s.ftps_implicite) {
        (Protocole::Sftp, _) => 22,
        (Protocole::Ftps, false) => 21,
        (Protocole::Ftps, true) => 990,
    });
    if port == 0 {
        return Err(invalide("port", tr!("Port invalide.")));
    }
    let utilisateur = s.utilisateur.trim();
    if utilisateur.is_empty() {
        return Err(invalide("utilisateur", tr!("Indiquez l'identifiant de connexion.")));
    }
    let dossier = s.dossier.trim().replace('\\', "/");
    let dossier = if dossier.is_empty() { "/".to_string() } else { dossier };
    if !dossier.starts_with('/') || dossier.split('/').any(|p| p == "..") {
        return Err(invalide("dossier", tr!("Le dossier distant doit être un chemin absolu, ex. /anvaya.")));
    }
    if !s.sauvegardes && !s.archives {
        return Err(invalide("sauvegardes", tr!("Choisissez ce qui part vers cette destination : les sauvegardes, les archives fiscales, ou les deux.")));
    }
    if s.sauvegardes && !phrase_presente {
        return Err(invalide(
            "sauvegardes",
            tr!("Les sauvegardes partent toujours chiffrées : créez d'abord la phrase secrète des sauvegardes hors site."),
        ));
    }
    let conserver = s.conserver.unwrap_or(CONSERVER_DEFAUT);
    if !(1..=50).contains(&conserver) {
        return Err(invalide("conserver", tr!("Indiquez un nombre de sauvegardes gardées entre 1 et 50.")));
    }
    let cle_privee = s.cle_privee.as_deref().map(str::trim).filter(|c| !c.is_empty()).map(String::from);
    if protocole == Protocole::Ftps && cle_privee.is_some() {
        return Err(invalide("clePrivee", tr!("Une clé privée ne sert qu'en SFTP.")));
    }
    if let Some(c) = &cle_privee
        && !Path::new(c).is_file()
    {
        return Err(invalide("clePrivee", tr!("Fichier de clé privée introuvable : {chemin}", chemin = c)));
    }
    let mut d = Destination {
        id: existante.map(|e| e.id.clone()).unwrap_or(identifiant()?),
        nom: nom.into(),
        protocole,
        hote: hote.into(),
        port,
        ftps_implicite: protocole == Protocole::Ftps && s.ftps_implicite,
        utilisateur: utilisateur.into(),
        dossier: dossier.trim_end_matches('/').to_string(),
        sauvegardes: s.sauvegardes,
        archives: s.archives,
        conserver,
        cle_privee,
        empreinte_serveur: None,
        actif: s.actif.unwrap_or(true),
        derniere_synchro: existante.and_then(|e| e.derniere_synchro.clone()),
        derniere_erreur: None,
        en_attente: existante.map(|e| e.en_attente.clone()).unwrap_or_default(),
    };
    // L'empreinte épinglée ne survit pas à un changement de serveur.
    let meme_serveur = existante.is_some_and(|e| e.hote == d.hote && e.port == d.port && e.protocole == d.protocole);
    d.empreinte_serveur = s
        .empreinte_serveur
        .as_deref()
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .map(String::from)
        .or_else(|| meme_serveur.then(|| existante.and_then(|e| e.empreinte_serveur.clone())).flatten());
    Ok(d)
}

/// Ajoute ou modifie une destination ; ses secrets vont dans le coffre.
pub fn enregistrer(conn: &Connection, chemin_base: &Path, s: &SaisieDestination) -> Resultat<EtatDestination> {
    let mut liste = lire(conn)?;
    let existante = s.id.as_deref().and_then(|id| liste.iter().find(|d| d.id == id)).cloned();
    if s.id.is_some() && existante.is_none() {
        return Err(AppError::base(tr!("Destination introuvable.")));
    }
    let d = depuis_saisie(s, existante.as_ref(), phrase_hors_site(chemin_base).is_some())?;
    let mut secrets = lire_secrets(chemin_base, &d.id)?;
    if let Some(m) = s.mot_de_passe.as_deref().filter(|m| !m.is_empty()) {
        secrets.mot_de_passe = Some(m.to_string());
    }
    if let Some(p) = s.phrase_cle.as_deref().filter(|p| !p.is_empty()) {
        secrets.phrase_cle = Some(p.to_string());
    }
    if d.cle_privee.is_none() {
        secrets.phrase_cle = None;
    }
    if secrets.mot_de_passe.is_none() && d.cle_privee.is_none() {
        return Err(invalide("motDePasse", tr!("Indiquez le mot de passe, ou une clé privée (SFTP).")));
    }
    ecrire_secrets(chemin_base, &d.id, &secrets)?;
    match liste.iter_mut().find(|x| x.id == d.id) {
        Some(x) => *x = d.clone(),
        None => liste.push(d.clone()),
    }
    ecrire(conn, &liste)?;
    Ok(EtatDestination { mot_de_passe_enregistre: secrets.mot_de_passe.is_some(), phrase_cle_enregistree: secrets.phrase_cle.is_some(), destination: d })
}

/// Retire une destination et ses secrets (les fichiers déjà envoyés restent sur le serveur).
pub fn supprimer(conn: &Connection, chemin_base: &Path, id: &str) -> Resultat<()> {
    let mut liste = lire(conn)?;
    liste.retain(|d| d.id != id);
    ecrire(conn, &liste)?;
    coffre::effacer(&cle_coffre(chemin_base, id))
}

// ---------------------------------------------------------------------------
// Réseau
// ---------------------------------------------------------------------------

pub(crate) fn empreinte_differente(attendue: &str, vue: &str) -> AppError {
    AppError::validation(
        "empreinteServeur",
        tr!(
            "Le serveur ne présente plus la même empreinte ({vue} au lieu de {attendue}) : rien n'a été envoyé. Si votre comptable ou hébergeur confirme ce changement, testez de nouveau la connexion pour l'accepter.",
            vue = vue,
            attendue = attendue
        ),
    )
}

/// Le dossier de la société sur le serveur : `<dossier>/<nom de la société>`.
pub fn dossier_societe(d: &Destination, societe: &str) -> String {
    // ASCII seulement : les serveurs FTP ne s'accordent pas tous sur l'encodage des noms.
    let mut nom = String::new();
    for c in societe.to_lowercase().chars() {
        match c {
            'à' | 'â' | 'ä' | 'á' => nom.push('a'),
            'é' | 'è' | 'ê' | 'ë' => nom.push('e'),
            'î' | 'ï' | 'í' => nom.push('i'),
            'ô' | 'ö' | 'ó' => nom.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => nom.push('u'),
            'ç' => nom.push('c'),
            'ñ' => nom.push('n'),
            'œ' => nom.push_str("oe"),
            'æ' => nom.push_str("ae"),
            c if c.is_ascii_alphanumeric() => nom.push(c),
            _ => nom.push('-'),
        }
    }
    let nom = nom
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let nom = if nom.is_empty() { "societe".to_string() } else { nom };
    format!("{}/{nom}", d.dossier.trim_end_matches('/'))
}

/// « Tester la connexion » : connexion, dossier, écriture et suppression d'un fichier témoin.
pub fn tester(transport: &dyn Transport, d: &Destination, s: &Secrets, societe: &str, dossier_tmp: &Path) -> Resultat<ResultatTest> {
    let mut session = transport.connecter(d, s, &Epinglage::de(d), DELAI)?;
    let (empreinte, reconnue) = session.empreinte();
    let racine = dossier_societe(d, societe);
    session.creer_dossier(&racine)?;
    let temoin = dossier_tmp.join(format!(".anvaya-test-{}", std::process::id()));
    fs::write(&temoin, b"anvaya").map_err(|e| AppError::base(e.to_string()))?;
    let distant = format!("{racine}/.anvaya-test");
    let r = session.envoyer(&temoin, &distant).and_then(|_| session.supprimer(&distant));
    let _ = fs::remove_file(&temoin);
    r?;
    let connue = reconnue || (d.empreinte_serveur.is_some() && d.empreinte_serveur == empreinte);
    Ok(ResultatTest { empreinte, connue })
}

/// Nature d'un fichier à envoyer, d'après son nom.
fn est_archive(chemin: &Path) -> bool {
    chemin.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"))
}

/// Ajoute un fichier local à envoyer aux destinations concernées (sauvegarde ou archive).
pub fn mettre_en_attente(conn: &Connection, chemin_base: &Path, fichier: &Path) -> Resultat<usize> {
    let archive = est_archive(fichier);
    let phrase = phrase_hors_site(chemin_base).is_some();
    let mut liste = lire(conn)?;
    let mut n = 0;
    for d in liste.iter_mut().filter(|d| d.actif && if archive { d.archives } else { d.sauvegardes && phrase }) {
        let f = fichier.to_string_lossy().into_owned();
        if !d.en_attente.contains(&f) {
            d.en_attente.push(f);
            if d.en_attente.len() > EN_ATTENTE_MAX {
                d.en_attente.remove(0);
            }
            n += 1;
        }
    }
    ecrire(conn, &liste)?;
    Ok(n)
}

/// Ce qu'il faut envoyer, lu dans la base (puis le réseau se fait sans elle).
pub struct Envoi {
    pub destination: Destination,
    pub secrets: Secrets,
}

pub fn a_envoyer(conn: &Connection, chemin_base: &Path) -> Resultat<Vec<Envoi>> {
    Ok(lire(conn)?
        .into_iter()
        .filter(|d| d.actif && !d.en_attente.is_empty())
        .map(|d| Envoi { secrets: lire_secrets(chemin_base, &d.id).unwrap_or_default(), destination: d })
        .collect())
}

/// Le résultat d'un envoi à une destination.
#[derive(Debug, Clone)]
pub struct Resultat1 {
    pub id: String,
    pub envoyes: Vec<String>,
    pub restants: Vec<String>,
    pub erreur: Option<String>,
}

fn envoyer_un(session: &mut dyn Session, d: &Destination, local: &Path, phrase: Option<&str>, racine: &str, dossier_tmp: &Path) -> Resultat<()> {
    let nom = local.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if est_archive(local) {
        let dossier = format!("{racine}/archives-fiscales");
        session.creer_dossier(&dossier)?;
        let cible = format!("{dossier}/{nom}");
        session.envoyer(local, &format!("{cible}.part"))?;
        return session.renommer(&format!("{cible}.part"), &cible);
    }
    // Une sauvegarde : toujours chiffrée.
    let phrase = phrase.ok_or_else(|| AppError::validation("chiffrement", tr!("Phrase secrète des sauvegardes hors site absente : la sauvegarde n'est pas envoyée.")))?;
    let chiffre = dossier_tmp.join(format!(".destination-{}-{nom}.age", std::process::id()));
    chiffrement::chiffrer_fichier(local, &chiffre, phrase)?;
    let dossier = format!("{racine}/sauvegardes");
    let nom_distant = match nom.strip_suffix(".sqlite") {
        Some(s) => format!("{s}{}", chiffrement::EXTENSION_CHIFFREE),
        None => format!("{nom}.age"),
    };
    let cible = format!("{dossier}/{nom_distant}");
    let r = session
        .creer_dossier(&dossier)
        .and_then(|_| session.envoyer(&chiffre, &format!("{cible}.part")))
        .and_then(|_| session.renommer(&format!("{cible}.part"), &cible));
    let _ = fs::remove_file(&chiffre);
    r?;
    // Rotation : seules les `conserver` sauvegardes les plus récentes restent (les noms sont datés).
    let mut presentes: Vec<String> = session.lister(&dossier)?.into_iter().map(|s| s.nom).filter(|n| n.ends_with(".age")).collect();
    presentes.sort();
    let trop = presentes.len().saturating_sub(d.conserver.max(1));
    for ancienne in &presentes[..trop] {
        let _ = session.supprimer(&format!("{dossier}/{ancienne}"));
    }
    Ok(())
}

/// Envoie ce qui attend pour une destination (sans la base).
pub fn executer(transport: &dyn Transport, e: &Envoi, phrase: Option<&str>, societe: &str, dossier_tmp: &Path, delai: Duration) -> Resultat1 {
    let d = &e.destination;
    let mut r = Resultat1 { id: d.id.clone(), envoyes: Vec::new(), restants: Vec::new(), erreur: None };
    let mut session = match transport.connecter(d, &e.secrets, &Epinglage::de(d), delai) {
        Ok(s) => s,
        Err(err) => {
            r.erreur = Some(err.to_string());
            r.restants = d.en_attente.clone();
            return r;
        }
    };
    if d.empreinte_serveur.is_none() && !session.empreinte().1 {
        // Jamais d'envoi vers un serveur dont l'empreinte n'a pas été confirmée.
        r.erreur = Some(tr!("Testez d'abord la connexion pour confirmer l'empreinte du serveur."));
        r.restants = d.en_attente.clone();
        return r;
    }
    let racine = dossier_societe(d, societe);
    for f in &d.en_attente {
        let local = PathBuf::from(f);
        if !local.is_file() {
            continue; // supprimée localement entre-temps (rotation) : rien à renvoyer
        }
        match envoyer_un(session.as_mut(), d, &local, phrase, &racine, dossier_tmp) {
            Ok(()) => r.envoyes.push(f.clone()),
            Err(err) => {
                r.erreur = Some(err.to_string());
                r.restants.push(f.clone());
            }
        }
    }
    r
}

/// Note les résultats ; une archive déposée est tracée au journal d'audit.
pub fn noter(conn: &Connection, resultats: &[Resultat1]) -> Resultat<BilanEnvoi> {
    let tx = conn.unchecked_transaction()?;
    let mut liste = lire(&tx)?;
    let maintenant = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let mut bilan = BilanEnvoi::default();
    for r in resultats {
        let Some(d) = liste.iter_mut().find(|d| d.id == r.id) else { continue };
        // Ce qui est parti, ou n'existe plus en local, n'attend plus ; ce qui a été ajouté entre-temps reste.
        d.en_attente.retain(|f| !r.envoyes.contains(f) && Path::new(f).is_file());
        if !r.envoyes.is_empty() {
            d.derniere_synchro = Some(maintenant.clone());
        }
        d.derniere_erreur = r.erreur.clone();
        bilan.envoyes += r.envoyes.len();
        bilan.en_attente += d.en_attente.len();
        if let Some(e) = &r.erreur {
            bilan.erreurs.push(format!("{} : {e}", d.nom));
        }
        for f in r.envoyes.iter().filter(|f| est_archive(Path::new(f))) {
            let fichier = Path::new(f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            crate::commun::audit::tracer(
                &tx,
                "archive_fiscale",
                0,
                crate::commun::audit::ActionAudit::Modification,
                Some(&json!({ "deposee": fichier, "destination": d.nom, "hote": d.hote, "le": maintenant })),
            )?;
        }
    }
    ecrire(&tx, &liste)?;
    tx.commit()?;
    Ok(bilan)
}

/// À la fermeture d'une société : ce qui attend part, avec un délai court par destination
/// (l'arrêt n'est jamais retenu longtemps ; le reste repartira au prochain démarrage).
pub fn envoyer_a_la_fermeture(conn: &Connection, chemin_base: &Path, societe: &str, dossier_tmp: &Path) {
    let Ok(envois) = a_envoyer(conn, chemin_base) else { return };
    if envois.is_empty() {
        return;
    }
    let phrase = phrase_hors_site(chemin_base);
    let resultats: Vec<Resultat1> = envois.iter().map(|e| executer(&transport::Reseau, e, phrase.as_deref(), societe, dossier_tmp, DELAI_FERMETURE)).collect();
    if let Err(e) = noter(conn, &resultats) {
        eprintln!("Destinations hors site : envoi non noté : {e}");
    }
}

/// Les sauvegardes présentes sur une destination, les plus récentes d'abord.
pub fn lister_distantes(transport: &dyn Transport, d: &Destination, s: &Secrets, societe: &str) -> Resultat<Vec<SauvegardeDistante>> {
    let mut session = transport.connecter(d, s, &Epinglage::de(d), DELAI)?;
    let dossier = format!("{}/sauvegardes", dossier_societe(d, societe));
    let mut liste = session.lister(&dossier).unwrap_or_default();
    liste.retain(|f| f.nom.ends_with(".sqlite.age") || f.nom.ends_with(".sqlite"));
    liste.sort_by(|a, b| b.nom.cmp(&a.nom));
    Ok(liste)
}

/// Télécharge une sauvegarde de la destination vers `local`.
pub fn telecharger(transport: &dyn Transport, d: &Destination, s: &Secrets, societe: &str, nom: &str, local: &Path) -> Resultat<()> {
    if nom.contains('/') || nom.contains('\\') || nom.contains("..") {
        return Err(AppError::base(tr!("Nom de sauvegarde invalide.")));
    }
    let mut session = transport.connecter(d, s, &Epinglage::de(d), DELAI)?;
    session.telecharger(&format!("{}/sauvegardes/{nom}", dossier_societe(d, societe)), local)
}

#[cfg(test)]
mod tests;
