//! Horodatage du journal scellé chez des tiers (option, étape F7 ; docs/conformite.md
//! « Horodatage chez un tiers »).
//!
//! À chaque clôture automatique, à chaque archive fiscale et à la demande, l'empreinte de la tête
//! du journal (32 octets, aucune donnée de vente ni de client) part chez une autorité
//! d'horodatage RFC 3161 (FreeTSA, ou celle choisie) et chez les calendriers OpenTimestamps
//! (blockchain Bitcoin). Le jeton reçu est gardé (table `horodatages`) et scellé au journal
//! (enregistrement `horodatage`) : une réécriture du journal ne peut plus être antidatée.
//!
//! L'option est active par défaut et se règle par société (préférence `conformite.horodatage`) ;
//! chaque décision est scellée. Une société d'essai n'est jamais horodatée, et un build de
//! développement n'envoie rien (les commandes s'arrêtent avant le réseau). Une panne de réseau ne
//! gêne jamais le travail : la demande attend et repart plus tard.

pub mod ots;
pub mod rfc3161;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::scellement;
use super::verification::{Anomalie, Gravite};
use crate::commun::preferences;
use crate::error::{AppError, Resultat};
use crate::impression::fichiers::empreinte as sha256_hex;
use crate::tr;

/// Préférence de la société (dans la base, donc dans ses sauvegardes).
pub const CLE: &str = "conformite.horodatage";
/// Autorité RFC 3161 gratuite utilisée par défaut.
pub const FREETSA: &str = "https://freetsa.org/tsr";
/// Calendriers publics OpenTimestamps (il suffit qu'un seul réponde).
pub const CALENDRIERS: [&str; 3] = ["https://a.pool.opentimestamps.org", "https://b.pool.opentimestamps.org", "https://a.pool.eternitywall.com"];
/// Explorateurs Bitcoin publics : racine de Merkle et heure d'un bloc.
pub const EXPLORATEURS: [&str; 2] = ["https://blockstream.info/api", "https://mempool.space/api"];
/// Une demande en attente depuis plus longtemps est signalée par la vérification.
const ATTENTE_MAX_JOURS: i64 = 7;
/// Une preuve OpenTimestamps n'est relancée qu'après ce délai (le bloc Bitcoin prend 1 à 2 h).
const RELANCE_OTS_MINUTES: i64 = 30;

// ---------------------------------------------------------------------------
// Réglage
// ---------------------------------------------------------------------------

fn vrai() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reglage {
    pub actif: bool,
    /// `defaut` (jamais décidé), `creation`, `assistant` ou `reglage` (Aide › Conformité).
    pub origine: String,
    /// Autre autorité RFC 3161 (URL), en plus de FreeTSA.
    pub autorite: Option<String>,
    /// L'utilisateur a vu ce choix (création, assistant, réglage, ou message d'information).
    pub informe: bool,
    /// La décision est scellée (une société créée l'est à sa première ouverture).
    #[serde(default = "vrai")]
    pub scelle: bool,
}

impl Reglage {
    fn defaut() -> Self {
        Reglage { actif: true, origine: "defaut".into(), autorite: None, informe: false, scelle: true }
    }
}

/// Le réglage de la société ouverte : actif par défaut, jamais pour une société d'essai.
pub fn reglage(conn: &Connection) -> Resultat<Reglage> {
    let mut r = preferences::lire(conn, CLE)?.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_else(Reglage::defaut);
    if scellement::essai(conn)? {
        r.actif = false;
    }
    Ok(r)
}

fn autorite_valide(autorite: Option<&str>) -> Resultat<Option<String>> {
    let Some(a) = autorite.map(str::trim).filter(|a| !a.is_empty()) else { return Ok(None) };
    let ok = (a.starts_with("https://") || a.starts_with("http://")) && a.len() <= 300 && !a.contains(char::is_whitespace);
    if !ok {
        return Err(AppError::validation("autorite", tr!("Adresse d'autorité d'horodatage invalide : saisissez une URL qui commence par https:// ou http://.")));
    }
    Ok(Some(a.to_string()))
}

/// Décision de l'utilisateur (assistant de démarrage ou Aide › Conformité) : enregistrée et scellée.
pub fn definir(conn: &Connection, actif: bool, origine: &str, autorite: Option<&str>) -> Resultat<Reglage> {
    let autorite = autorite_valide(autorite)?;
    if actif && scellement::essai(conn)? {
        return Err(AppError::validation("horodatage", tr!("Une société d'essai n'est pas horodatée chez un tiers.")));
    }
    let r = Reglage { actif, origine: origine.into(), autorite: autorite.clone(), informe: true, scelle: true };
    preferences::ecrire(conn, CLE, &serde_json::to_value(&r).map_err(|e| AppError::base(e.to_string()))?)?;
    scellement::sceller_reglage(conn, "horodatage", json!({ "actif": actif, "origine": origine, "autorite": autorite }))?;
    Ok(r)
}

/// Choix fait dans « Nouvelle société » : noté dans la base neuve, scellé à sa première ouverture.
pub fn noter_a_la_creation(conn: &Connection, actif: bool) -> Resultat<()> {
    let r = Reglage { actif, origine: "creation".into(), autorite: None, informe: true, scelle: false };
    preferences::ecrire(conn, CLE, &serde_json::to_value(&r).map_err(|e| AppError::base(e.to_string()))?)
}

/// À l'ouverture : scelle une décision notée à la création de la société.
pub fn sceller_decision(conn: &Connection) -> Resultat<()> {
    let Some(mut r) = preferences::lire(conn, CLE)?.and_then(|v| serde_json::from_value::<Reglage>(v).ok()) else { return Ok(()) };
    if r.scelle {
        return Ok(());
    }
    scellement::sceller_reglage(conn, "horodatage", json!({ "actif": r.actif, "origine": r.origine, "autorite": r.autorite }))?;
    r.scelle = true;
    preferences::ecrire(conn, CLE, &serde_json::to_value(&r).map_err(|e| AppError::base(e.to_string()))?)
}

/// L'utilisateur a vu le message « horodatage activé par défaut ».
pub fn marquer_informe(conn: &Connection) -> Resultat<()> {
    let mut r = preferences::lire(conn, CLE)?.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_else(Reglage::defaut);
    r.informe = true;
    preferences::ecrire(conn, CLE, &serde_json::to_value(&r).map_err(|e| AppError::base(e.to_string()))?)
}

/// Un build de développement (tests de bout en bout compris) n'envoie jamais rien.
pub fn reseau_autorise() -> bool {
    scellement::build() != "developpement"
}

// ---------------------------------------------------------------------------
// Demandes
// ---------------------------------------------------------------------------

/// Demande l'horodatage de l'enregistrement `numero` auprès de chaque service, si l'option est active.
pub fn planifier(conn: &Connection, numero: i64, empreinte: &str) -> Resultat<usize> {
    let r = reglage(conn)?;
    if !r.actif {
        return Ok(0);
    }
    let mut services: Vec<(&str, String)> = vec![("rfc3161", FREETSA.to_string())];
    if let Some(a) = r.autorite.filter(|a| a != FREETSA) {
        services.push(("rfc3161", a));
    }
    services.push(("opentimestamps", CALENDRIERS.join(" ")));
    let mut n = 0;
    for (service, url) in services {
        n += conn.execute(
            "INSERT OR IGNORE INTO horodatages (numero, empreinte, service, url) VALUES (?1, ?2, ?3, ?4)",
            params![numero, empreinte, service, url],
        )?;
    }
    Ok(n)
}

/// Demande l'horodatage de la tête du journal (après une clôture, une archive, ou à la demande).
pub fn planifier_tete(conn: &Connection) -> Resultat<usize> {
    match scellement::dernier(conn)? {
        Some(d) => planifier(conn, d.numero, &d.empreinte),
        None => Ok(0),
    }
}

/// Une demande à traiter.
#[derive(Debug, Clone)]
pub struct Demande {
    pub id: i64,
    pub numero: i64,
    pub empreinte: String,
    pub service: String,
    pub url: String,
    pub etat: String,
    pub jeton: Option<Vec<u8>>,
    pub detail: Value,
}

/// Les demandes à envoyer, ou à compléter (preuve OpenTimestamps provisoire depuis 30 min).
pub fn a_traiter(conn: &Connection) -> Resultat<Vec<Demande>> {
    if !reglage(conn)?.actif {
        return Ok(Vec::new());
    }
    Ok(conn
        .prepare(&format!(
            "SELECT id, numero, empreinte, service, url, etat, jeton, detail FROM horodatages
              WHERE etat = 'en_attente'
                 OR (etat = 'provisoire' AND julianday(obtenu_le) <= julianday('now') - {RELANCE_OTS_MINUTES} / 1440.0)
              ORDER BY id LIMIT 12"
        ))?
        .query_map([], |r| {
            Ok(Demande {
                id: r.get(0)?,
                numero: r.get(1)?,
                empreinte: r.get(2)?,
                service: r.get(3)?,
                url: r.get(4)?,
                etat: r.get(5)?,
                jeton: r.get(6)?,
                detail: r.get::<_, Option<String>>(7)?.and_then(|d| serde_json::from_str(&d).ok()).unwrap_or(Value::Null),
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// Le réseau, injecté (faux client dans les tests).
pub trait Http {
    /// Corps de la réponse ; une réponse autre que 2xx est une erreur.
    fn post(&self, url: &str, type_contenu: &str, accepte: &str, corps: &[u8]) -> Result<Vec<u8>, String>;
    /// `None` pour un 404 (preuve pas encore prête).
    fn get(&self, url: &str, accepte: &str) -> Result<Option<Vec<u8>>, String>;
}

/// Le client de l'application : `ureq`, 15 s par requête, User-Agent générique.
pub struct Reseau(ureq::Agent);

impl Reseau {
    pub fn nouveau() -> Self {
        Reseau(crate::commun::oauth::agent_http(15))
    }
}

fn agent_utilisateur() -> String {
    format!("anvaya/{}", scellement::version())
}

impl Http for Reseau {
    fn post(&self, url: &str, type_contenu: &str, accepte: &str, corps: &[u8]) -> Result<Vec<u8>, String> {
        let mut rep = self
            .0
            .post(url)
            .header("Content-Type", type_contenu) // i18n-ignorer : en-tête HTTP
            .header("Accept", accepte) // i18n-ignorer : en-tête HTTP
            .header("User-Agent", &agent_utilisateur()) // i18n-ignorer : en-tête HTTP
            .send(corps)
            .map_err(|e| e.to_string())?;
        let statut = rep.status().as_u16();
        if !(200..300).contains(&statut) {
            return Err(format!("HTTP {statut}"));
        }
        rep.body_mut().read_to_vec().map_err(|e| e.to_string())
    }

    fn get(&self, url: &str, accepte: &str) -> Result<Option<Vec<u8>>, String> {
        let mut rep = self
            .0
            .get(url)
            .header("Accept", accepte) // i18n-ignorer : en-tête HTTP
            .header("User-Agent", &agent_utilisateur()) // i18n-ignorer : en-tête HTTP
            .call()
            .map_err(|e| e.to_string())?;
        match rep.status().as_u16() {
            404 => Ok(None),
            s if (200..300).contains(&s) => rep.body_mut().read_to_vec().map(Some).map_err(|e| e.to_string()),
            s => Err(format!("HTTP {s}")),
        }
    }
}

/// Ce que le réseau a donné pour une demande.
#[derive(Debug, Clone)]
pub enum Reponse {
    Rfc3161 { jeton: Vec<u8>, lu: rfc3161::Jeton },
    OtsProvisoire { fichier: Vec<u8>, calendriers: Vec<String> },
    OtsConfirme { fichier: Vec<u8>, hauteur: u64, bloc: String, date: String },
    /// Rien de nouveau (bloc Bitcoin pas encore là).
    Inchangee,
    /// Panne : la demande repartira plus tard.
    Reseau(String),
    /// Refus définitif (statut refusé, empreinte différente, bloc qui ne correspond pas).
    Refus(String),
}

const ACCEPTE_OTS: &str = "application/vnd.opentimestamps.v1";

fn octets_empreinte(empreinte: &str) -> Option<[u8; 32]> {
    let v: Vec<u8> = (0..empreinte.len()).step_by(2).map(|i| u8::from_str_radix(empreinte.get(i..i + 2)?, 16).ok()).collect::<Option<_>>()?;
    v.try_into().ok()
}

/// Le bloc Bitcoin `hauteur` a-t-il pour racine de Merkle `racine` (octets de la preuve) ?
/// `Ok((hash du bloc, heure))`, `Err(Some(_))` s'il ne correspond pas, `Err(None)` hors ligne.
pub fn verifier_bloc(http: &dyn Http, hauteur: u64, racine: &[u8]) -> Result<(String, String), Option<String>> {
    for base in EXPLORATEURS {
        let Ok(Some(hash)) = http.get(&format!("{base}/block-height/{hauteur}"), "text/plain") else { continue };
        let hash = String::from_utf8_lossy(&hash).trim().to_string();
        let Ok(Some(bloc)) = http.get(&format!("{base}/block/{hash}"), "application/json") else { continue };
        let Ok(bloc) = serde_json::from_slice::<Value>(&bloc) else { continue };
        let Some(merkle) = bloc["merkle_root"].as_str().and_then(octets_empreinte) else { continue };
        let attendue: Vec<u8> = merkle.iter().rev().copied().collect();
        if attendue != racine {
            return Err(Some(format!("le bloc {hauteur} n'a pas la racine de Merkle de la preuve"))); // i18n-ignorer : détail technique
        }
        let date = bloc["timestamp"]
            .as_i64()
            .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
            .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
            .unwrap_or_default();
        return Ok((hash, date));
    }
    Err(None)
}

/// Envoie une demande (sans la base : la connexion reste libre pendant le réseau).
pub fn obtenir(d: &Demande, http: &dyn Http) -> Reponse {
    let Some(empreinte) = octets_empreinte(&d.empreinte) else { return Reponse::Refus("empreinte illisible".into()) }; // i18n-ignorer : détail technique
    match (d.service.as_str(), d.etat.as_str()) {
        ("rfc3161", _) => {
            let mut alea = [0u8; 8];
            if getrandom::fill(&mut alea).is_err() {
                return Reponse::Reseau("tirage du nonce impossible".into()); // i18n-ignorer : détail technique
            }
            let nonce = rfc3161::nonce(alea);
            let jeton = match http.post(&d.url, "application/timestamp-query", "application/timestamp-reply", &rfc3161::requete(&empreinte, &nonce)) {
                Ok(j) => j,
                Err(e) => return Reponse::Reseau(e),
            };
            match rfc3161::lire_reponse(&jeton) {
                Ok(lu) if lu.empreinte != empreinte => Reponse::Refus("l'autorité a horodaté une autre empreinte".into()), // i18n-ignorer : détail technique
                Ok(lu) if lu.nonce.as_deref().is_some_and(|n| n != nonce) => Reponse::Refus("nonce différent de la demande".into()), // i18n-ignorer : détail technique
                Ok(lu) => Reponse::Rfc3161 { jeton, lu },
                Err(e) if e.starts_with("demande refusée") => Reponse::Refus(e),
                Err(e) => Reponse::Reseau(e),
            }
        }
        ("opentimestamps", "en_attente") => {
            let mut preuve = ots::Preuve::default();
            let mut calendriers = Vec::new();
            let mut erreurs = Vec::new();
            for cal in d.url.split_whitespace() {
                match http.post(&format!("{cal}/digest"), "application/x-www-form-urlencoded", ACCEPTE_OTS, &empreinte).and_then(|o| ots::lire(&o, &empreinte)) {
                    Ok(p) => {
                        ots::fusionner(&mut preuve, p);
                        calendriers.push(cal.to_string());
                    }
                    Err(e) => erreurs.push(format!("{cal} : {e}")),
                }
            }
            if calendriers.is_empty() {
                return Reponse::Reseau(erreurs.join(" ; "));
            }
            Reponse::OtsProvisoire { fichier: ots::fichier(&empreinte, &preuve), calendriers }
        }
        ("opentimestamps", _) => {
            let Some((lue, mut preuve)) = d.jeton.as_deref().and_then(|j| ots::lire_fichier(j).ok()) else {
                return Reponse::Refus("preuve provisoire illisible".into()); // i18n-ignorer : détail technique
            };
            if lue != empreinte {
                return Reponse::Refus("la preuve ne porte pas sur l'empreinte demandée".into()); // i18n-ignorer : détail technique
            }
            let mut erreur = None;
            for (msg, uri) in ots::en_attente(&preuve, &empreinte) {
                match http.get(&format!("{uri}/timestamp/{}", super::cles::hex(&msg)), ACCEPTE_OTS) {
                    Ok(Some(o)) => match ots::lire(&o, &msg) {
                        Ok(c) => {
                            ots::completer(&mut preuve, &empreinte, &msg, &uri, c);
                        }
                        Err(e) => erreur = Some(e),
                    },
                    Ok(None) => {}
                    Err(e) => erreur = Some(e),
                }
            }
            let Some((hauteur, racine)) = ots::bitcoin(&preuve, &empreinte).into_iter().next() else {
                return erreur.map_or(Reponse::Inchangee, Reponse::Reseau);
            };
            match verifier_bloc(http, hauteur, &racine) {
                Ok((bloc, date)) => Reponse::OtsConfirme { fichier: ots::fichier(&empreinte, &preuve), hauteur, bloc, date },
                Err(Some(e)) => Reponse::Refus(e),
                Err(None) => Reponse::Reseau("explorateur Bitcoin injoignable".into()), // i18n-ignorer : détail technique
            }
        }
        _ => Reponse::Refus("service inconnu".into()), // i18n-ignorer : détail technique
    }
}

fn maintenant(conn: &Connection) -> Resultat<String> {
    Ok(conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |r| r.get(0))?)
}

/// Garde la réponse : jeton, état, et un enregistrement scellé `horodatage` pour chaque jeton
/// obtenu. Vrai si un jeton a été obtenu.
pub fn enregistrer(conn: &Connection, d: &Demande, reponse: Reponse) -> Resultat<bool> {
    let tx = conn.unchecked_transaction()?;
    let maintenant = maintenant(&tx)?;
    let sceller = |etat: &str, jeton: &[u8], date: Option<&str>, detail: Value| -> Resultat<()> {
        tx.execute(
            "UPDATE horodatages SET etat = ?2, jeton = ?3, obtenu_le = ?4, date_attestee = ?5, detail = ?6, derniere_erreur = NULL WHERE id = ?1",
            params![d.id, etat, jeton, maintenant, date, detail.to_string()],
        )?;
        scellement::sceller(
            &tx,
            "horodatage",
            None,
            json!({
                "ligne": d.id, "numero": d.numero, "empreinte": d.empreinte, "service": d.service, "url": d.url,
                "etat": etat, "dateAttestee": date, "sha256Jeton": sha256_hex(jeton), "detail": detail,
            }),
        )?;
        Ok(())
    };
    let obtenu = match reponse {
        Reponse::Rfc3161 { jeton, lu } => {
            sceller("confirme", &jeton, Some(&lu.date), json!({ "autorite": lu.autorite, "certificat": lu.certificat }))?;
            true
        }
        Reponse::OtsProvisoire { fichier, calendriers } => {
            sceller("provisoire", &fichier, None, json!({ "calendriers": calendriers }))?;
            true
        }
        Reponse::OtsConfirme { fichier, hauteur, bloc, date } => {
            let calendriers = d.detail.get("calendriers").cloned().unwrap_or(Value::Null);
            sceller("confirme", &fichier, Some(&date), json!({ "calendriers": calendriers, "hauteur": hauteur, "bloc": bloc }))?;
            true
        }
        Reponse::Inchangee => false,
        Reponse::Reseau(e) => {
            tx.execute("UPDATE horodatages SET tentatives = tentatives + 1, derniere_erreur = ?2 WHERE id = ?1", params![d.id, e])?;
            false
        }
        Reponse::Refus(e) => {
            tx.execute("UPDATE horodatages SET etat = 'echec', tentatives = tentatives + 1, derniere_erreur = ?2 WHERE id = ?1", params![d.id, e])?;
            false
        }
    };
    tx.commit()?;
    Ok(obtenu)
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bilan {
    /// Faux dans un build de développement, ou option coupée : rien n'est parti.
    pub envoye: bool,
    pub obtenus: i64,
    pub en_attente: i64,
}

/// Compte ce qui attend encore.
pub fn compter_en_attente(conn: &Connection) -> Resultat<i64> {
    Ok(conn.query_row("SELECT count(*) FROM horodatages WHERE etat IN ('en_attente', 'provisoire')", [], |r| r.get(0))?)
}

/// Tout en une fois, sur la même connexion (tests ; l'application sépare réseau et base).
#[cfg(test)]
pub fn traiter(conn: &Connection, http: &dyn Http) -> Resultat<Bilan> {
    let mut bilan = Bilan { envoye: true, ..Bilan::default() };
    for d in a_traiter(conn)? {
        if enregistrer(conn, &d, obtenir(&d, http))? {
            bilan.obtenus += 1;
        }
    }
    bilan.en_attente = compter_en_attente(conn)?;
    Ok(bilan)
}

// ---------------------------------------------------------------------------
// État pour l'écran
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneHorodatage {
    pub id: i64,
    pub numero: i64,
    pub service: String,
    pub url: String,
    pub etat: String,
    pub demande_le: String,
    pub date_attestee: Option<String>,
    pub tentatives: i64,
    pub derniere_erreur: Option<String>,
    pub detail: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatHorodatage {
    pub actif: bool,
    pub origine: String,
    pub autorite: Option<String>,
    pub informe: bool,
    pub en_attente: i64,
    pub echecs: i64,
    /// Date attestée du dernier horodatage confirmé.
    pub dernier: Option<String>,
    /// Dans un build de développement, rien n'est envoyé.
    pub reseau: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lignes: Option<Vec<LigneHorodatage>>,
}

pub fn etat(conn: &Connection, avec_lignes: bool) -> Resultat<EtatHorodatage> {
    let r = reglage(conn)?;
    let echecs: i64 = conn.query_row("SELECT count(*) FROM horodatages WHERE etat = 'echec'", [], |r| r.get(0))?;
    let dernier: Option<String> = conn.query_row("SELECT max(date_attestee) FROM horodatages WHERE etat = 'confirme'", [], |r| r.get(0))?;
    let lignes = if avec_lignes {
        Some(
            conn.prepare(
                "SELECT id, numero, service, url, etat, demande_le, date_attestee, tentatives, derniere_erreur, detail
                   FROM horodatages ORDER BY id DESC LIMIT 20",
            )?
            .query_map([], |l| {
                Ok(LigneHorodatage {
                    id: l.get(0)?,
                    numero: l.get(1)?,
                    service: l.get(2)?,
                    url: l.get(3)?,
                    etat: l.get(4)?,
                    demande_le: l.get(5)?,
                    date_attestee: l.get(6)?,
                    tentatives: l.get(7)?,
                    derniere_erreur: l.get(8)?,
                    detail: l.get::<_, Option<String>>(9)?.and_then(|d| serde_json::from_str(&d).ok()).unwrap_or(Value::Null),
                })
            })?
            .collect::<rusqlite::Result<_>>()?,
        )
    } else {
        None
    };
    Ok(EtatHorodatage {
        actif: r.actif,
        origine: r.origine,
        autorite: r.autorite,
        informe: r.informe,
        en_attente: compter_en_attente(conn)?,
        echecs,
        dernier,
        reseau: reseau_autorise(),
        lignes,
    })
}

// ---------------------------------------------------------------------------
// Vérification
// ---------------------------------------------------------------------------

fn anomalie(gravite: Gravite, code: &str, numero: Option<i64>, message: String) -> Anomalie {
    Anomalie { gravite, code: code.into(), numero, message }
}

/// Contrôles sans réseau. Rapide : les demandes trop longtemps en attente. Complet : chaque jeton
/// face à son enregistrement scellé, à l'empreinte du journal, et le certificat de l'autorité.
pub fn controler(conn: &Connection, complete: bool) -> Resultat<Vec<Anomalie>> {
    let mut anomalies = Vec::new();
    if reglage(conn)?.actif {
        let anciennes: i64 = conn.query_row(
            &format!(
                "SELECT count(*) FROM horodatages WHERE etat IN ('en_attente', 'provisoire')
                  AND julianday(demande_le) < julianday('now') - {ATTENTE_MAX_JOURS}"
            ),
            [],
            |r| r.get(0),
        )?;
        if anciennes > 0 {
            anomalies.push(anomalie(
                Gravite::Avertissement,
                "horodatage_absent",
                None,
                tr!("Horodatages en attente depuis plus de sept jours : {nombre}. Vérifiez la connexion à Internet, puis « Horodater maintenant ».", nombre = anciennes),
            ));
        }
    }
    if !complete {
        return Ok(anomalies);
    }
    let lignes: Vec<(i64, i64, String, String, String, Vec<u8>, Option<String>)> = conn
        .prepare("SELECT id, numero, empreinte, service, url, jeton, detail FROM horodatages WHERE jeton IS NOT NULL ORDER BY id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut certificats: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for (id, numero, empreinte, service, url, jeton, detail) in lignes {
        let n = Some(numero);
        let scelle: Option<String> = conn
            .query_row(
                "SELECT json_extract(contenu, '$.sha256Jeton') FROM journal_scelle
                  WHERE type = 'horodatage' AND json_extract(contenu, '$.ligne') = ?1 ORDER BY numero DESC LIMIT 1",
                [id],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        if scelle.as_deref() != Some(sha256_hex(&jeton).as_str()) {
            anomalies.push(anomalie(Gravite::Erreur, "horodatage_altere", n, tr!("Horodatage de l'enregistrement {numero} : le jeton ne correspond plus à celui qui a été scellé.", numero = numero)));
            continue;
        }
        let porte = match service.as_str() {
            "rfc3161" => rfc3161::lire_reponse(&jeton).map(|j| super::cles::hex(&j.empreinte)),
            _ => ots::lire_fichier(&jeton).map(|(e, _)| super::cles::hex(&e)),
        };
        if porte.as_deref() != Ok(empreinte.as_str()) {
            anomalies.push(anomalie(Gravite::Erreur, "horodatage_altere", n, tr!("Horodatage de l'enregistrement {numero} : le jeton ne porte pas sur l'empreinte demandée.", numero = numero)));
            continue;
        }
        let au_journal: Option<String> = conn.query_row("SELECT empreinte FROM journal_scelle WHERE numero = ?1", [numero], |r| r.get(0)).optional()?;
        if au_journal.as_deref() != Some(empreinte.as_str()) {
            anomalies.push(anomalie(
                Gravite::Erreur,
                "horodatage_altere",
                n,
                tr!("Enregistrement {numero} : il n'est plus celui qu'un tiers a horodaté ; le journal a été réécrit.", numero = numero),
            ));
        }
        if service == "rfc3161"
            && let Some(c) = detail.as_deref().and_then(|d| serde_json::from_str::<Value>(d).ok()).and_then(|d| d["certificat"].as_str().map(String::from))
        {
            match certificats.get(&url) {
                Some(avant) if *avant != c => anomalies.push(anomalie(
                    Gravite::Avertissement,
                    "horodatage_certificat",
                    n,
                    tr!("L'autorité d'horodatage {url} a changé de certificat à l'enregistrement {numero} : vérifiez-le avec OpenSSL.", url = url, numero = numero),
                )),
                _ => {}
            }
            certificats.insert(url, c);
        }
    }
    Ok(anomalies)
}

/// Les preuves OpenTimestamps confirmées, à revérifier en ligne : (numéro, fichier).
pub fn preuves_confirmees(conn: &Connection) -> Resultat<Vec<(i64, Vec<u8>)>> {
    Ok(conn
        .prepare("SELECT numero, jeton FROM horodatages WHERE service = 'opentimestamps' AND etat = 'confirme' AND jeton IS NOT NULL ORDER BY id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Revérifie en ligne chaque preuve confirmée face à son bloc Bitcoin (sans la base).
pub fn controler_en_ligne(preuves: &[(i64, Vec<u8>)], http: &dyn Http) -> Vec<Anomalie> {
    let mut anomalies = Vec::new();
    let mut hors_ligne = false;
    for (numero, fichier) in preuves {
        let Ok((e, p)) = ots::lire_fichier(fichier) else { continue };
        for (hauteur, racine) in ots::bitcoin(&p, &e) {
            match verifier_bloc(http, hauteur, &racine) {
                Ok(_) => {}
                Err(Some(_)) => anomalies.push(anomalie(
                    Gravite::Erreur,
                    "horodatage_altere",
                    Some(*numero),
                    tr!("Horodatage de l'enregistrement {numero} : la preuve ne correspond pas au bloc Bitcoin {hauteur}.", numero = numero, hauteur = hauteur),
                )),
                Err(None) => hors_ligne = true,
            }
        }
    }
    if hors_ligne {
        anomalies.push(anomalie(
            Gravite::Avertissement,
            "horodatage_non_verifie",
            None,
            tr!("Les preuves Bitcoin n'ont pas pu être revérifiées en ligne (pas de connexion) : seule leur forme a été contrôlée."),
        ));
    }
    anomalies
}

// ---------------------------------------------------------------------------
// Archive fiscale
// ---------------------------------------------------------------------------

/// Les jetons de l'archive des enregistrements `du..=au` du journal : ceux qui horodatent un de
/// ces enregistrements, et ceux qui y ont été scellés (une preuve confirmée après la période
/// précédente). (nom de fichier, octets, description).
pub fn pour_archive(conn: &Connection, du: i64, au: i64) -> Resultat<Vec<(String, Vec<u8>, Value)>> {
    let lignes: Vec<(i64, i64, String, String, String, String, Option<String>, Vec<u8>)> = conn
        .prepare(
            "SELECT id, numero, empreinte, service, url, etat, date_attestee, jeton FROM horodatages
              WHERE jeton IS NOT NULL
                AND (numero BETWEEN ?1 AND ?2
                     OR id IN (SELECT json_extract(contenu, '$.ligne') FROM journal_scelle
                                WHERE type = 'horodatage' AND numero BETWEEN ?1 AND ?2))
              ORDER BY numero, id",
        )?
        .query_map([du, au], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(lignes
        .into_iter()
        .map(|(id, numero, empreinte, service, url, etat, date, jeton)| {
            let nom = match service.as_str() {
                "rfc3161" => format!("horodatages/{numero}-{id}-rfc3161.tsr"),
                _ => format!("horodatages/{numero}-{id}.ots"),
            };
            let description = json!({ "fichier": nom, "numero": numero, "empreinte": empreinte, "service": service, "url": url, "etat": etat, "dateAttestee": date });
            (nom, jeton, description)
        })
        .collect())
}

/// Contrôle d'un jeton d'archive : il porte bien sur l'empreinte annoncée.
pub fn jeton_porte_sur(service: &str, jeton: &[u8], empreinte: &str) -> bool {
    match service {
        "rfc3161" => rfc3161::lire_reponse(jeton).is_ok_and(|j| super::cles::hex(&j.empreinte) == empreinte),
        _ => ots::lire_fichier(jeton).is_ok_and(|(e, _)| super::cles::hex(&e) == empreinte),
    }
}

#[cfg(test)]
mod tests;
