//! Sauvegarde et restauration de la base (Paramètres › Sauvegarde).
//!
//! - Sauvegarde : `VACUUM INTO`, qui produit une copie cohérente et compacte.
//! - Restauration : le fichier est d'abord vérifié, une copie de sécurité de la base
//!   actuelle est faite, puis la base est remplacée sur place et mise à jour.
//! - Sauvegardes automatiques : à la fermeture si des données ont changé, et au
//!   démarrage si la dernière date de plus de 7 jours ; seules les N dernières sont gardées.

pub mod chiffrement;
pub mod destinations;
pub mod gdrive;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::commun::preferences;
use crate::db::{self, Connexion, Db};
use crate::error::{AppError, Resultat};
use crate::societes::{Courante, SocieteOuverte};

const PREFIXE_AUTO: &str = "auto-";
const PREFIXE_SECURITE: &str = "avant-restauration-";
const PREFIXE_MIGRATION: &str = "avant-mise-a-jour-";
const PREFIXE_IMPORT: &str = "avant-import-";
const PREFIXE_VALIDATION: &str = "avant-validation-";
const PREFIXE_PRIX: &str = "avant-prix-";
const CONSERVER_PAR_DEFAUT: usize = 10;
/// Copies faites avant un import de catalogue gardées (chaque import peut être rejoué).
const CONSERVER_AVANT_IMPORT: usize = 3;
/// Copies faites avant une opération sur les prix gardées (étape U6).
const CONSERVER_AVANT_PRIX: usize = 3;
/// Copies faites avant une validation comptable gardées (une par mois : une année).
const CONSERVER_AVANT_VALIDATION: usize = 12;
const DELAI_SAUVEGARDE_DEMARRAGE: Duration = Duration::from_secs(7 * 24 * 3600);

/// Emplacements, pour les sauvegardes : le dossier des données (fichiers temporaires) et la
/// société ouverte (sa base, son dossier de sauvegardes par défaut, son dossier Google Drive).
pub struct EtatSauvegarde {
    pub dossier_donnees: PathBuf,
    pub courante: Courante,
}

impl EtatSauvegarde {
    pub fn chemin_base(&self) -> PathBuf {
        self.courante.chemin_base()
    }

    /// Dossier des sauvegardes de la société ouverte quand la préférence `sauvegarde.dossier` est vide.
    pub fn sauvegardes_defaut(&self) -> PathBuf {
        self.courante.lire().dossier_sauvegardes.clone()
    }

    pub fn nom_dossier_drive(&self) -> String {
        self.courante.lire().nom_dossier_drive.clone()
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InfoSauvegarde {
    pub nom: String,
    pub chemin: String,
    pub taille: u64,
    /// Date locale `AAAA-MM-JJTHH:MM:SS`, lue dans le nom du fichier.
    pub date: Option<String>,
    /// `automatique`, `avant_restauration`, `avant_mise_a_jour`, `avant_import` ou `avant_validation`.
    pub origine: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InfosBase {
    pub chemin_base: String,
    pub taille: u64,
    pub version_schema: i64,
    pub dossier_sauvegardes: String,
    pub conserver: usize,
    pub derniere_sauvegarde: Option<String>,
}

fn erreur_fichier(chemin: &Path, e: impl std::fmt::Display) -> AppError {
    AppError::base(format!("« {} » : {e}", chemin.display()))
}

/// Horodatage local `AAAA-MM-JJ-HHMMSS`, fourni par SQLite (pas de dépendance de dates).
pub(crate) fn horodatage(conn: &Connection) -> Resultat<String> {
    Ok(conn.query_row("SELECT strftime('%Y-%m-%d-%H%M%S', 'now', 'localtime')", [], |r| r.get(0))?)
}

/// Copie cohérente de la base dans `chemin` (le fichier est remplacé s'il existe).
pub fn sauvegarder_vers(conn: &Connection, chemin: &Path) -> Resultat<()> {
    if let Some(parent) = chemin.parent() {
        fs::create_dir_all(parent).map_err(|e| erreur_fichier(parent, e))?;
    }
    if chemin.exists() {
        fs::remove_file(chemin).map_err(|e| erreur_fichier(chemin, e))?;
    }
    conn.execute("VACUUM INTO ?1", [chemin.to_string_lossy()])?;
    Ok(())
}

/// Vérifie qu'un fichier est une sauvegarde anvaya lisible et pas plus récente que l'application.
pub fn verifier_sauvegarde(chemin: &Path) -> Resultat<i64> {
    let invalide = || {
        AppError::validation(
            "fichier",
            crate::tr!("Ce fichier n'est pas une sauvegarde {application} valide.", application = crate::application::NOM),
        )
    };
    if !chemin.is_file() {
        return Err(AppError::validation("fichier", crate::tr!("Le fichier de sauvegarde est introuvable.")));
    }
    let conn = Connection::open_with_flags(chemin, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|_| invalide())?;
    let integrite: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|_| invalide())?;
    if integrite != "ok" {
        return Err(AppError::validation("fichier", crate::tr!("Ce fichier de sauvegarde est endommagé.")));
    }
    let a_des_clients: bool = conn
        .query_row("SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'clients')", [], |r| r.get(0))
        .map_err(|_| invalide())?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(|_| invalide())?;
    if !a_des_clients || version < 1 {
        return Err(invalide());
    }
    if version > db::version_schema() {
        return Err(AppError::validation(
            "fichier",
            crate::tr!(
                "Cette sauvegarde provient d'une version plus récente de {application} : mettez l'application à jour avant de la restaurer.",
                application = crate::application::NOM
            ),
        ));
    }
    Ok(version)
}

/// Réglages propres à ce poste et à ses connexions, gardés à la restauration.
const PREFERENCES_DU_POSTE: &[&str] = &[
    "sauvegarde.dossier",
    "sauvegarde.conserver",
    "sauvegarde.gdrive",
    "impression.dossier",
    "impression.copieAutomatique",
    "email.graph",
    "pdp.superpdp",
];

/// La connexion d'envoi des emails de ce poste (serveur, port, sécurité, identifiant), s'il en a
/// une : son mot de passe, gardé par le poste, ne part pas vers le serveur d'une sauvegarde venue
/// d'ailleurs. L'expéditeur et la signature restent ceux de la sauvegarde (relecture du sixième
/// audit : un nouveau poste les perdait).
fn parametres_email(conn: &Connection) -> Resultat<Vec<(String, rusqlite::types::Value)>> {
    let ligne: Option<(Option<String>, rusqlite::types::Value, rusqlite::types::Value, rusqlite::types::Value)> = conn
        .query_row("SELECT serveur, port, securite, utilisateur FROM parametres_email WHERE id = 1", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .optional()?;
    Ok(match ligne {
        Some((Some(serveur), port, securite, utilisateur)) if !serveur.trim().is_empty() => vec![
            ("serveur".into(), rusqlite::types::Value::Text(serveur)),
            ("port".into(), port),
            ("securite".into(), securite),
            ("utilisateur".into(), utilisateur),
        ],
        _ => Vec::new(),
    })
}

fn remettre_parametres_email(conn: &Connection, valeurs: Vec<(String, rusqlite::types::Value)>) -> Resultat<()> {
    for (colonne, valeur) in valeurs {
        // Noms de colonnes lus dans le schéma de cette base, jamais dans la sauvegarde.
        conn.execute(&format!("UPDATE parametres_email SET \"{}\" = ?1 WHERE id = 1", colonne.replace('"', "\"\"")), [valeur])?;
    }
    Ok(())
}

/// Remplace la base par la sauvegarde `chemin`, après une copie de sécurité dans `dossier_securite`.
/// Renvoie le chemin de la copie de sécurité.
pub fn restaurer_depuis(conn: &mut Connection, chemin: &Path, dossier_securite: &Path) -> Resultat<PathBuf> {
    verifier_sauvegarde(chemin)?;
    let securite = dossier_securite.join(format!("{PREFIXE_SECURITE}{}.sqlite", horodatage(conn)?));
    sauvegarder_vers(conn, &securite)?;
    // Les réglages de ce poste et de ses connexions (dossiers, Google Drive, messagerie, PDP) :
    // une sauvegarde venue d'ailleurs ne les impose pas (audits : un dossier réseau recevait
    // les données, le chiffrement Drive se désactivait, un serveur SMTP recevait le mot de passe).
    let mut gardees = Vec::new();
    for cle in PREFERENCES_DU_POSTE {
        gardees.push((*cle, preferences::lire(conn, cle)?));
    }
    let email = parametres_email(conn)?;
    conn.restore("main", chemin, None::<fn(rusqlite::backup::Progress)>)?;
    db::migrer(conn)?;
    // Déclencheurs et vues reposés tels que cette version les crée : une base modifiée ne retire
    // pas la protection des factures émises ni du journal (audit).
    db::reposer_declencheurs(conn)?;
    // Traductions des textes standard, comme à l'ouverture d'une base.
    if let Err(e) = crate::commun::textes_standard::mettre_en_place(conn) {
        eprintln!("Traductions des textes standard non posées : {e}");
    }
    for (cle, valeur) in gardees {
        match valeur {
            Some(v) => preferences::ecrire(conn, cle, &v)?,
            None => {
                conn.execute("DELETE FROM preferences WHERE cle = ?1", [cle])?;
            }
        }
    }
    remettre_parametres_email(conn, email)?;
    Ok(securite)
}

/// Restauration tracée (conformité anti-fraude, `conformite::restauration`) : une sauvegarde d'une
/// autre société est refusée ; si des ventes ou des règlements seraient écartés, un motif est
/// exigé ; puis restauration, mise en service du journal si la sauvegarde n'en avait pas, pièces
/// écartées recopiées, compteurs gardés, restauration scellée, témoin à jour.
pub fn restaurer_trace(
    conn: &mut Connection,
    chemin: &Path,
    dossier_securite: &Path,
    motif: Option<&str>,
    chemin_base: Option<&Path>,
) -> Resultat<PathBuf> {
    verifier_sauvegarde(chemin)?;
    let analyse = crate::conformite::restauration::analyser(conn, chemin)?;
    crate::conformite::restauration::autoriser(&analyse, motif)?;
    let securite = restaurer_depuis(conn, chemin, dossier_securite)?;
    crate::conformite::a_l_ouverture(conn)?;
    crate::conformite::restauration::apres(conn, &analyse, chemin, &securite, motif, chemin_base)?;
    Ok(securite)
}

/// Dossier des sauvegardes automatiques : préférence `sauvegarde.dossier`, sinon `defaut` (celui de
/// la société, `Sauvegardes` à côté de sa base).
pub fn dossier_sauvegardes(conn: &Connection, defaut: &Path) -> PathBuf {
    preferences::lire(conn, "sauvegarde.dossier")
        .ok()
        .flatten()
        .and_then(|v| v.as_str().map(str::to_string))
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| defaut.to_path_buf())
}

/// Nombre de sauvegardes automatiques conservées (préférence `sauvegarde.conserver`, de 1 à 100).
fn nombre_a_conserver(conn: &Connection) -> usize {
    preferences::lire(conn, "sauvegarde.conserver")
        .ok()
        .flatten()
        .and_then(|v| v.as_u64())
        .map(|n| (n as usize).clamp(1, 100))
        .unwrap_or(CONSERVER_PAR_DEFAUT)
}

/// `auto-2026-12-10-153012.sqlite` → `2026-12-10T15:30:12`.
fn date_du_nom(nom: &str) -> Option<String> {
    let base = nom.strip_suffix(".sqlite")?;
    let horo = [PREFIXE_AUTO, PREFIXE_SECURITE, PREFIXE_MIGRATION, PREFIXE_IMPORT, PREFIXE_VALIDATION, PREFIXE_PRIX]
        .iter()
        .find_map(|prefixe| base.strip_prefix(prefixe))?;
    let (date, heure) = (horo.get(0..10)?, horo.get(11..17)?);
    if !heure.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(format!("{date}T{}:{}:{}", &heure[0..2], &heure[2..4], &heure[4..6]))
}

/// Sauvegardes automatiques et copies de sécurité, de la plus récente à la plus ancienne.
pub fn lister_sauvegardes(dossier: &Path) -> Vec<InfoSauvegarde> {
    let Ok(entrees) = fs::read_dir(dossier) else {
        return Vec::new();
    };
    let mut liste: Vec<InfoSauvegarde> = entrees
        .flatten()
        .filter_map(|e| {
            let nom = e.file_name().to_string_lossy().into_owned();
            let origine = if nom.starts_with(PREFIXE_AUTO) {
                "automatique"
            } else if nom.starts_with(PREFIXE_SECURITE) {
                "avant_restauration"
            } else if nom.starts_with(PREFIXE_MIGRATION) {
                "avant_mise_a_jour"
            } else if nom.starts_with(PREFIXE_IMPORT) {
                "avant_import"
            } else if nom.starts_with(PREFIXE_VALIDATION) {
                "avant_validation"
            } else if nom.starts_with(PREFIXE_PRIX) {
                "avant_prix"
            } else {
                return None;
            };
            if !nom.ends_with(".sqlite") {
                return None;
            }
            Some(InfoSauvegarde {
                date: date_du_nom(&nom),
                taille: e.metadata().map(|m| m.len()).unwrap_or(0),
                chemin: e.path().to_string_lossy().into_owned(),
                nom,
                origine,
            })
        })
        .collect();
    liste.sort_by(|a, b| b.date.cmp(&a.date).then(b.nom.cmp(&a.nom)));
    liste
}

/// Crée une sauvegarde automatique et supprime les plus anciennes au-delà de N.
pub fn sauvegarde_automatique(conn: &Connection, defaut: &Path) -> Resultat<PathBuf> {
    let dossier = dossier_sauvegardes(conn, defaut);
    let chemin = dossier.join(format!("{PREFIXE_AUTO}{}.sqlite", horodatage(conn)?));
    sauvegarder_vers(conn, &chemin)?;
    let conserver = nombre_a_conserver(conn);
    let automatiques: Vec<InfoSauvegarde> = lister_sauvegardes(&dossier)
        .into_iter()
        .filter(|s| s.origine == "automatique")
        .collect();
    for ancienne in automatiques.iter().skip(conserver) {
        let _ = fs::remove_file(&ancienne.chemin);
    }
    Ok(chemin)
}

/// Avant la mise à jour du schéma d'une base existante : copie conservée (jamais supprimée
/// par la rotation). Si le dossier de sauvegarde choisi est inaccessible (clé USB retirée…),
/// la copie est faite dans le dossier par défaut de la société ; sans copie possible, rien n'est migré.
pub fn sauvegarde_avant_migration(conn: &Connection, defaut: &Path) -> Resultat<PathBuf> {
    let nom = format!("{PREFIXE_MIGRATION}{}.sqlite", horodatage(conn)?);
    let choisi = dossier_sauvegardes(conn, defaut).join(&nom);
    match sauvegarder_vers(conn, &choisi) {
        Ok(()) => Ok(choisi),
        Err(_) => {
            let secours = defaut.join(&nom);
            sauvegarder_vers(conn, &secours)?;
            Ok(secours)
        }
    }
}

/// Avant l'import d'un catalogue fournisseur : copie de la base (les 3 dernières sont gardées).
/// Si le dossier de sauvegarde choisi est inaccessible, la copie va dans le dossier par défaut.
/// Hors de toute transaction (`VACUUM INTO` ne s'y fait pas).
pub fn sauvegarde_avant_import(conn: &Connection, defaut: &Path) -> Resultat<PathBuf> {
    let nom = format!("{PREFIXE_IMPORT}{}.sqlite", horodatage(conn)?);
    let dossier = dossier_sauvegardes(conn, defaut);
    let (dossier, chemin) = match sauvegarder_vers(conn, &dossier.join(&nom)) {
        Ok(()) => (dossier.clone(), dossier.join(&nom)),
        Err(_) => {
            let secours = defaut.to_path_buf();
            sauvegarder_vers(conn, &secours.join(&nom)).map_err(|e| AppError::base(crate::tr!("Copie de sécurité impossible : {erreur}", erreur = e)))?;
            (secours.clone(), secours.join(&nom))
        }
    };
    let imports: Vec<InfoSauvegarde> = lister_sauvegardes(&dossier).into_iter().filter(|s| s.origine == "avant_import").collect();
    for ancienne in imports.iter().skip(CONSERVER_AVANT_IMPORT) {
        let _ = fs::remove_file(&ancienne.chemin);
    }
    Ok(chemin)
}

/// Avant une validation comptable (définitive) : copie de la base, les 12 dernières gardées (la
/// rotation des sauvegardes automatiques ne les touche pas). Si le dossier choisi est inaccessible,
/// la copie va dans le dossier par défaut ; sans copie possible, rien n'est validé. Hors de toute
/// transaction.
pub fn sauvegarde_avant_validation(conn: &Connection, defaut: &Path) -> Resultat<PathBuf> {
    let nom = format!("{PREFIXE_VALIDATION}{}.sqlite", horodatage(conn)?);
    let dossier = dossier_sauvegardes(conn, defaut);
    let (dossier, chemin) = match sauvegarder_vers(conn, &dossier.join(&nom)) {
        Ok(()) => (dossier.clone(), dossier.join(&nom)),
        Err(_) => {
            let secours = defaut.to_path_buf();
            sauvegarder_vers(conn, &secours.join(&nom))?;
            (secours.clone(), secours.join(&nom))
        }
    };
    let copies: Vec<InfoSauvegarde> = lister_sauvegardes(&dossier).into_iter().filter(|s| s.origine == "avant_validation").collect();
    for ancienne in copies.iter().skip(CONSERVER_AVANT_VALIDATION) {
        let _ = fs::remove_file(&ancienne.chemin);
    }
    Ok(chemin)
}

/// Avant une opération sur les prix (étape U6) : copie de la base, les 3 dernières gardées. Si
/// le dossier choisi est inaccessible, la copie va dans le dossier par défaut ; sans copie
/// possible, rien n'est écrit. Hors de toute transaction.
pub fn sauvegarde_avant_prix(conn: &Connection, defaut: &Path, operation: i64) -> Resultat<PathBuf> {
    // Le numéro de l'opération dans le nom : deux opérations appliquées dans la même seconde
    // (à l'ouverture) ont chacune leur copie (audit).
    let nom = format!("{PREFIXE_PRIX}{}-{operation}.sqlite", horodatage(conn)?);
    let dossier = dossier_sauvegardes(conn, defaut);
    let (dossier, chemin) = match sauvegarder_vers(conn, &dossier.join(&nom)) {
        Ok(()) => (dossier.clone(), dossier.join(&nom)),
        Err(_) => {
            let secours = defaut.to_path_buf();
            sauvegarder_vers(conn, &secours.join(&nom))?;
            (secours.clone(), secours.join(&nom))
        }
    };
    // Dans la copie, l'opération n'est pas appliquée : restaurée, la copie ne la réapplique
    // pas à l'ouverture suivante (audit : restaurer pour annuler la refaisait).
    {
        let copie = Connection::open(&chemin)?;
        copie.execute(
            "UPDATE operations_prix SET etat = 'annulee', annulee_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1 AND etat = 'programmee'",
            [operation],
        )?;
    }
    let copies: Vec<InfoSauvegarde> = lister_sauvegardes(&dossier).into_iter().filter(|s| s.origine == "avant_prix").collect();
    for ancienne in copies.iter().skip(CONSERVER_AVANT_PRIX) {
        let _ = fs::remove_file(&ancienne.chemin);
    }
    Ok(chemin)
}

/// Au démarrage : sauvegarde si aucune sauvegarde automatique de moins de 7 jours n'existe.
pub fn sauvegarde_au_demarrage(conn: &Connection, defaut: &Path) -> Resultat<()> {
    let dossier = dossier_sauvegardes(conn, defaut);
    let recente = fs::read_dir(&dossier)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(PREFIXE_AUTO))
        .filter_map(|e| e.metadata().ok()?.modified().ok())
        .any(|date| SystemTime::now().duration_since(date).map(|d| d < DELAI_SAUVEGARDE_DEMARRAGE).unwrap_or(true));
    if !recente {
        sauvegarde_automatique(conn, defaut)?;
    }
    Ok(())
}

/// En fermant une société (changement de société, fermeture de l'application) : sauvegarde si des
/// données ont changé depuis son ouverture, puis envoi sur Google Drive si c'est demandé.
pub fn sauvegarde_de_fermeture(conn: &Connexion<'_>, societe: &SocieteOuverte) {
    if conn.modifiee() {
        match sauvegarde_automatique(conn, &societe.dossier_sauvegardes) {
            Ok(chemin) => {
                gdrive::commands::synchroniser_auto_si_active(conn, &societe.chemin_base, &chemin, 8, &societe.nom_dossier_drive);
                // Destinations hors site (FTPS, SFTP) : la sauvegarde, chiffrée, et ce qui attendait.
                if destinations::mettre_en_attente(conn, &societe.chemin_base, &chemin).is_ok() {
                    let tmp = chemin.parent().map(Path::to_path_buf).unwrap_or_else(std::env::temp_dir);
                    destinations::envoyer_a_la_fermeture(conn, &societe.chemin_base, &societe.nom, &tmp);
                }
            }
            Err(e) => eprintln!("Sauvegarde automatique impossible : {e}"),
        }
    }
}

/// À la fermeture de l'application : sauvegarde de la société ouverte si elle a changé.
pub fn sauvegarde_a_la_fermeture(app: &AppHandle) {
    let Some(db) = app.try_state::<Db>() else { return };
    let Ok(conn) = db.connexion() else { return };
    sauvegarde_de_fermeture(&conn, &db.societe());
}

// ---------------------------------------------------------------------------
// Commandes
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn infos_base(db: State<'_, Db>, etat: State<'_, EtatSauvegarde>) -> Resultat<InfosBase> {
    let conn = db.connexion()?;
    let dossier = dossier_sauvegardes(&conn, &etat.sauvegardes_defaut());
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    Ok(InfosBase {
        chemin_base: etat.chemin_base().to_string_lossy().into_owned(),
        taille: fs::metadata(etat.chemin_base()).map(|m| m.len()).unwrap_or(0),
        version_schema: version,
        derniere_sauvegarde: lister_sauvegardes(&dossier).into_iter().find_map(|s| s.date),
        dossier_sauvegardes: dossier.to_string_lossy().into_owned(),
        conserver: nombre_a_conserver(&conn),
    })
}

#[tauri::command]
pub async fn sauvegarder(db: State<'_, Db>, chemin: String) -> Resultat<()> {
    let conn = db.connexion()?;
    sauvegarder_vers(&conn, Path::new(&chemin))
}

#[tauri::command]
pub async fn sauvegarder_maintenant(db: State<'_, Db>, etat: State<'_, EtatSauvegarde>) -> Resultat<String> {
    let _operation = db.operation();
    let nom_dossier = etat.nom_dossier_drive();
    let (chemin, pref_opt, secrets_opt) = {
        let conn = db.connexion()?;
        let chemin = sauvegarde_automatique(&conn, &etat.sauvegardes_defaut())?;
        // Destinations hors site : la copie attend ; l'écran l'envoie ensuite (hors du verrou).
        if let Err(e) = destinations::mettre_en_attente(&conn, &etat.chemin_base(), &chemin) {
            eprintln!("Destinations hors site : {e}");
        }
        let pref = gdrive::coffre::lire_pref(&conn).ok();
        let secrets = gdrive::coffre::lire_secrets(&etat.chemin_base()).ok();
        (chemin, pref, secrets)
    };

    if let (Some(mut pref), Some(secrets)) = (pref_opt, secrets_opt) {
        if pref.auto_sync && secrets.refresh_token.is_some() {
            let chemin_bg = chemin.clone();
            let pref_bg = pref.clone();
            let nom = chemin
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "anvaya-auto.sqlite".to_string());
            if let Ok(Ok((_, folder_id, secrets_maj))) = tauri::async_runtime::spawn_blocking(move || {
                gdrive::commands::envoyer_copie_vers_drive(
                    &gdrive::model::PointsAcces::default(),
                    &pref_bg,
                    &secrets,
                    &chemin_bg,
                    &nom,
                    &nom_dossier,
                    30,
                )
            })
            .await
            {
                if let Some(maj) = secrets_maj {
                    let _ = gdrive::coffre::ecrire_secrets(&etat.chemin_base(), &maj);
                }
                pref.folder_id = Some(folder_id);
                pref.derniere_synchro = Some(chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string());
                if let Ok(conn) = db.connexion() {
                    let _ = gdrive::coffre::ecrire_pref(&conn, &pref);
                }
            }
        }
    }

    Ok(chemin.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn restaurer(db: State<'_, Db>, etat: State<'_, EtatSauvegarde>, chemin: String, motif: Option<String>) -> Resultat<String> {
    let mut conn = db.connexion()?;
    let dossier = dossier_sauvegardes(&conn, &etat.sauvegardes_defaut());
    let securite = restaurer_trace(&mut conn, Path::new(&chemin), &dossier, motif.as_deref(), Some(&etat.chemin_base()))?;
    Ok(securite.to_string_lossy().into_owned())
}

/// Ce que restaurer ce fichier changerait : même société ? ventes et règlements écartés ?
#[tauri::command]
pub async fn analyser_restauration(db: State<'_, Db>, chemin: String) -> Resultat<crate::conformite::restauration::AnalyseRestauration> {
    verifier_sauvegarde(Path::new(&chemin))?;
    crate::conformite::restauration::analyser(&*db.connexion()?, Path::new(&chemin))
}

/// Ventes et règlements écartés par des restaurations.
#[tauri::command]
pub async fn lister_pieces_ecartees(db: State<'_, Db>) -> Resultat<Vec<crate::conformite::restauration::LignePieceEcartee>> {
    crate::conformite::restauration::lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn lister_sauvegardes_auto(db: State<'_, Db>, etat: State<'_, EtatSauvegarde>) -> Resultat<Vec<InfoSauvegarde>> {
    let conn = db.connexion()?;
    Ok(lister_sauvegardes(&dossier_sauvegardes(&conn, &etat.sauvegardes_defaut())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct DossierTemp(PathBuf);
    impl DossierTemp {
        fn new(nom: &str) -> Self {
            let d = std::env::temp_dir().join(format!("anvaya-test-{}-{nom}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            Self(d)
        }
    }
    impl Drop for DossierTemp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn noms_clients(conn: &Connection) -> Vec<String> {
        let mut stmt = conn.prepare("SELECT nom FROM clients ORDER BY id").unwrap();
        stmt.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect()
    }

    fn creer(conn: &mut Connection, nom: &str) {
        conn.execute(
            "INSERT INTO clients (code, type, nom, compte_collectif) VALUES ('T-' || ?1, 'particulier', ?1, '411')",
            [nom],
        )
        .unwrap();
    }

    #[test]
    fn sauvegarder_puis_restaurer() {
        let dossier = DossierTemp::new("restaurer");
        let mut conn = db::ouvrir(&dossier.0.join("base.db")).unwrap();
        creer(&mut conn, "Avant");
        let sauvegarde = dossier.0.join("copie.sqlite");
        sauvegarder_vers(&conn, &sauvegarde).unwrap();
        assert_eq!(verifier_sauvegarde(&sauvegarde).unwrap(), db::version_schema());

        creer(&mut conn, "Après");
        let securite = restaurer_depuis(&mut conn, &sauvegarde, &dossier.0.join("Sauvegardes")).unwrap();
        assert_eq!(noms_clients(&conn), ["Avant"]);

        // La copie de sécurité contient l'état d'avant la restauration.
        let copie = Connection::open(&securite).unwrap();
        assert_eq!(noms_clients(&copie), ["Avant", "Après"]);
        // La connexion reste utilisable après la restauration.
        creer(&mut conn, "Ensuite");
        assert_eq!(noms_clients(&conn), ["Avant", "Ensuite"]);
    }

    #[test]
    fn fichiers_refuses() {
        let dossier = DossierTemp::new("refus");
        let texte = dossier.0.join("notes.sqlite");
        fs::write(&texte, "ceci n'est pas une base").unwrap();
        assert!(verifier_sauvegarde(&texte).is_err());
        assert!(verifier_sauvegarde(&dossier.0.join("absent.sqlite")).is_err());

        let etrangere = dossier.0.join("autre.sqlite");
        Connection::open(&etrangere).unwrap().execute_batch("CREATE TABLE t (x); PRAGMA user_version = 1;").unwrap();
        assert!(verifier_sauvegarde(&etrangere).is_err());

        let future = dossier.0.join("future.sqlite");
        Connection::open(&future)
            .unwrap()
            .execute_batch("CREATE TABLE clients (id INTEGER); PRAGMA user_version = 99;")
            .unwrap();
        let erreur = verifier_sauvegarde(&future).unwrap_err().to_string();
        assert!(erreur.contains("plus récente"), "{erreur}");
    }

    #[test]
    fn copie_avant_mise_a_jour() {
        let dossier = DossierTemp::new("migration");
        let chemin_base = dossier.0.join("base.db");
        {
            // Base en version 1, comme un ancien fichier jamais ouvert depuis.
            let conn = Connection::open(&chemin_base).unwrap();
            conn.execute_batch(include_str!("../../migrations/0001_clients.sql")).unwrap();
            conn.pragma_update(None, "user_version", 1).unwrap();
        }
        let mut conn = db::connecter(&chemin_base).unwrap();
        assert!(db::migration_en_attente(&conn).unwrap());
        let copie = sauvegarde_avant_migration(&conn, &dossier.0.join("Sauvegardes")).unwrap();
        db::migrer(&mut conn).unwrap();
        assert!(!db::migration_en_attente(&conn).unwrap());

        assert_eq!(verifier_sauvegarde(&copie).unwrap(), 1, "la copie garde l'ancienne version");
        let liste = lister_sauvegardes(&dossier.0.join("Sauvegardes"));
        assert_eq!(liste.len(), 1);
        assert_eq!(liste[0].origine, "avant_mise_a_jour");
        assert!(liste[0].date.is_some());
    }

    #[test]
    fn rotation_et_dossier_personnalise() {
        let dossier = DossierTemp::new("rotation");
        let conn = db::ouvrir(&dossier.0.join("base.db")).unwrap();
        let perso = dossier.0.join("OneDrive");
        preferences::ecrire(&conn, "sauvegarde.dossier", &json!(perso.to_string_lossy())).unwrap();
        preferences::ecrire(&conn, "sauvegarde.conserver", &json!(2)).unwrap();
        for nom in ["auto-2026-01-01-100000.sqlite", "auto-2026-02-01-100000.sqlite", "avant-restauration-2025-12-01-090000.sqlite"] {
            fs::create_dir_all(&perso).unwrap();
            fs::write(perso.join(nom), "x").unwrap();
        }
        sauvegarde_automatique(&conn, &dossier.0.join("Sauvegardes")).unwrap();

        let liste = lister_sauvegardes(&perso);
        let automatiques: Vec<&InfoSauvegarde> = liste.iter().filter(|s| s.origine == "automatique").collect();
        assert_eq!(automatiques.len(), 2, "{liste:?}");
        assert_eq!(automatiques[1].nom, "auto-2026-02-01-100000.sqlite");
        assert!(liste.iter().any(|s| s.origine == "avant_restauration"), "les copies de sécurité ne sont pas supprimées");
        assert_eq!(date_du_nom("auto-2026-02-01-100000.sqlite").as_deref(), Some("2026-02-01T10:00:00"));
        assert_eq!(date_du_nom("avant-restauration-2025-12-01-090000.sqlite").as_deref(), Some("2025-12-01T09:00:00"));
    }

    #[test]
    fn copies_avant_import() {
        let dossier = DossierTemp::new("import");
        let conn = db::ouvrir(&dossier.0.join("base.db")).unwrap();
        let sauvegardes = dossier.0.join("Sauvegardes");
        fs::create_dir_all(&sauvegardes).unwrap();
        for nom in ["avant-import-2026-01-01-100000.sqlite", "avant-import-2026-02-01-100000.sqlite", "avant-import-2026-03-01-100000.sqlite"] {
            fs::write(sauvegardes.join(nom), "x").unwrap();
        }
        let copie = sauvegarde_avant_import(&conn, &sauvegardes).unwrap();
        assert!(verifier_sauvegarde(&copie).is_ok());
        let imports: Vec<InfoSauvegarde> = lister_sauvegardes(&sauvegardes).into_iter().filter(|s| s.origine == "avant_import").collect();
        assert_eq!(imports.len(), 3, "les 3 dernières");
        assert!(!imports.iter().any(|s| s.nom == "avant-import-2026-01-01-100000.sqlite"));
        assert_eq!(date_du_nom("avant-import-2026-02-01-100000.sqlite").as_deref(), Some("2026-02-01T10:00:00"));
    }
}
