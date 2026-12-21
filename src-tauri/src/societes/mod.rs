//! Plusieurs sociétés (phase 14) : une base SQLite par société, une seule ouverte à la fois.
//!
//! - La base d'avant reste où elle est : c'est la société `principale` (`anvaya.db` du dossier des
//!   données), ses mots de passe, sauvegardes et documents gardent leurs chemins. Une nouvelle
//!   société a son dossier `Societes/<id>/` (sa base, ses sauvegardes par défaut) ; l'identifiant
//!   est tiré au hasard, jamais du nom : renommer une société ne change aucun chemin et ne perd
//!   aucun mot de passe (le coffre de Windows les range par chemin de base).
//! - Le registre `societes.json` du dossier des données liste les sociétés et la dernière ouverte
//!   (celle du prochain démarrage). Le nom et le SIREN y sont une copie, mise à jour à l'ouverture.
//! - Ce qui est propre à une société est dans sa base ; ce qui est partagé : le dossier des
//!   données, le registre et la clé Gemini de Clippy.

pub mod commands;
pub mod copie;
#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};

use crate::db;
use crate::error::{AppError, Resultat};
use crate::sauvegarde::gdrive::model::DOSSIER_DRIVE_DEFAUT;

/// La société d'avant la phase 14, dont la base est `anvaya.db` à la racine du dossier des données.
pub const PRINCIPALE: &str = "principale";
/// Fichier de la base d'une société.
pub const BASE: &str = "anvaya.db";
const REGISTRE: &str = "societes.json";
const DOSSIER_SOCIETES: &str = "Societes"; // i18n-ignorer : nom de dossier
const DOSSIER_RETIREES: &str = "Retirees"; // i18n-ignorer : nom de dossier
const DOSSIER_SAUVEGARDES: &str = "Sauvegardes"; // i18n-ignorer : nom de dossier

/// Nom affiché de la principale tant que sa fiche n'a pas de nom (dans la langue de l'interface
/// au moment de l'ouverture).
pub fn nom_principale() -> String {
    crate::tr!(sens = "société de l'utilisateur"; "Société principale")
}

/// Emplacements de la société ouverte.
#[derive(Debug, Clone, PartialEq)]
pub struct SocieteOuverte {
    pub id: String,
    pub nom: String,
    pub chemin_base: PathBuf,
    /// Dossier des sauvegardes quand la préférence `sauvegarde.dossier` est vide.
    pub dossier_sauvegardes: PathBuf,
    /// Dossier des documents (PDF) quand la préférence `impression.dossier` est vide.
    pub dossier_documents: PathBuf,
    /// Dossier de ses sauvegardes sur Google Drive (deux sociétés sur un même compte ne se mêlent pas).
    pub nom_dossier_drive: String,
}

/// Poignée partagée sur la société ouverte : la base (`Db`) et les états qui lisent ses
/// emplacements (e-mail, Super PDP, sauvegardes, impression, Clippy) en tiennent une copie.
#[derive(Clone)]
pub struct Courante(Arc<RwLock<Arc<SocieteOuverte>>>);

impl Courante {
    pub fn new(societe: SocieteOuverte) -> Self {
        Self(Arc::new(RwLock::new(Arc::new(societe))))
    }

    pub fn lire(&self) -> Arc<SocieteOuverte> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Chemin de la base : il distingue les mots de passe de la société dans le coffre.
    pub fn chemin_base(&self) -> PathBuf {
        self.lire().chemin_base.clone()
    }

    pub(crate) fn remplacer(&self, societe: SocieteOuverte) {
        *self.0.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(societe);
    }
}

// ---------------------------------------------------------------------------
// Registre
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntreeSociete {
    pub id: String,
    /// Chemin de la base, relatif au dossier des données (séparateur `/`).
    pub base: String,
    #[serde(default)]
    pub nom: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub siren: Option<String>,
    /// Dossier des documents choisi à la création (vide : `Documents\anvaya`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dossier_documents: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creee_le: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ouverte_le: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Registre {
    pub version: u32,
    /// Société ouverte au prochain démarrage.
    pub derniere: String,
    pub societes: Vec<EntreeSociete>,
    /// Langue de l'interface (`fr`, `en-GB`, `es-ES`), commune à toutes les sociétés ; absente :
    /// le français (docs/i18n.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub langue: Option<String>,
    /// Nom de l'opérateur de ce poste (conformité anti-fraude) ; absent : le compte Windows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operateur: Option<String>,
}

fn entree_principale() -> EntreeSociete {
    EntreeSociete {
        id: PRINCIPALE.into(),
        base: BASE.into(),
        nom: String::new(),
        siren: None,
        dossier_documents: None,
        creee_le: None,
        ouverte_le: None,
    }
}

impl Default for Registre {
    fn default() -> Self {
        Self { version: 1, derniere: PRINCIPALE.into(), societes: vec![entree_principale()], langue: None, operateur: None }
    }
}

/// Horodatage local `AAAA-MM-JJTHH:MM:SS`.
pub(crate) fn maintenant() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

impl Registre {
    /// Lit le registre. Absent (premier lancement) : la société principale seule. Illisible : il est
    /// mis de côté (`societes.json.illisible`) et refait depuis les dossiers `Societes/<id>/`.
    pub fn charger(dossier_donnees: &Path) -> Registre {
        let chemin = dossier_donnees.join(REGISTRE);
        let mut registre = match fs::read_to_string(&chemin) {
            Err(_) => Registre::default(),
            Ok(texte) => match serde_json::from_str::<Registre>(&texte) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("Registre des sociétés illisible ({e}) : il est refait.");
                    let _ = fs::rename(&chemin, dossier_donnees.join(format!("{REGISTRE}.illisible")));
                    Registre::reconstruire(dossier_donnees)
                }
            },
        };
        if !registre.societes.iter().any(|s| s.id == PRINCIPALE) {
            registre.societes.insert(0, entree_principale());
        }
        if registre.entree(&registre.derniere).is_none() {
            registre.derniere = PRINCIPALE.into();
        }
        registre
    }

    /// La principale et chaque `Societes/<id>/anvaya.db` (le nom sera relu à l'ouverture).
    fn reconstruire(dossier_donnees: &Path) -> Registre {
        let mut registre = Registre::default();
        let mut trouvees: Vec<String> = fs::read_dir(dossier_donnees.join(DOSSIER_SOCIETES))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().join(BASE).is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|id| id != DOSSIER_RETIREES)
            .collect();
        trouvees.sort();
        for id in trouvees {
            registre.societes.push(EntreeSociete {
                base: format!("{DOSSIER_SOCIETES}/{id}/{BASE}"),
                nom: lire_identite(&dossier_donnees.join(DOSSIER_SOCIETES).join(&id).join(BASE)).0.unwrap_or_else(|| id.clone()),
                id,
                ..entree_principale()
            });
        }
        registre
    }

    /// Écrit le registre d'un coup (fichier temporaire puis renommage) : jamais à moitié écrit.
    pub fn enregistrer(&self, dossier_donnees: &Path) -> Resultat<()> {
        fs::create_dir_all(dossier_donnees).map_err(|e| erreur_fichier(dossier_donnees, e))?;
        let chemin = dossier_donnees.join(REGISTRE);
        let temporaire = dossier_donnees.join(format!("{REGISTRE}.tmp"));
        let texte = serde_json::to_string_pretty(self).map_err(|e| AppError::base(crate::tr!("Registre des sociétés : {erreur}", erreur = e)))?;
        fs::write(&temporaire, texte).map_err(|e| erreur_fichier(&temporaire, e))?;
        fs::rename(&temporaire, &chemin).map_err(|e| erreur_fichier(&chemin, e))
    }

    pub fn entree(&self, id: &str) -> Option<&EntreeSociete> {
        self.societes.iter().find(|s| s.id == id)
    }

    fn entree_mut(&mut self, id: &str) -> Option<&mut EntreeSociete> {
        self.societes.iter_mut().find(|s| s.id == id)
    }
}

fn erreur_fichier(chemin: &Path, e: impl std::fmt::Display) -> AppError {
    AppError::base(format!("« {} » : {e}", chemin.display()))
}

/// Nom légal et SIREN lus dans une base (en lecture seule ; rien si elle ne se lit pas).
pub(crate) fn lire_identite(chemin_base: &Path) -> (Option<String>, Option<String>) {
    let Ok(conn) = Connection::open_with_flags(chemin_base, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return (None, None);
    };
    identite(&conn)
}

/// Nom légal (avec « EI » pour un entrepreneur individuel) et SIREN de la société d'une base ; tant
/// que l'assistant n'est pas passé, le nom tel qu'il a été saisi à la création.
pub(crate) fn identite(conn: &Connection) -> (Option<String>, Option<String>) {
    match crate::parametres::societe::lire(conn) {
        Ok(s) => {
            let nom = if s.configuree { crate::parametres::societe::nom_legal(&s) } else { s.raison_sociale.trim().to_string() };
            let nom = Some(nom).filter(|n| !n.trim().is_empty());
            let siren = s
                .siret
                .as_deref()
                .map(|siret| siret.chars().filter(char::is_ascii_digit).take(9).collect::<String>())
                .filter(|siren| siren.len() == 9);
            (nom, siren)
        }
        // Une base d'avant la mise à jour : le nom se lit directement.
        Err(_) => (
            conn.query_row("SELECT raison_sociale FROM societe WHERE id = 1", [], |r| r.get::<_, Option<String>>(0))
                .ok()
                .flatten()
                .filter(|n| !n.trim().is_empty()),
            None,
        ),
    }
}

// ---------------------------------------------------------------------------
// Emplacements
// ---------------------------------------------------------------------------

/// Nom de dossier sans caractère interdit par Windows, 60 caractères au plus.
fn nom_de_dossier(brut: &str) -> String {
    let propre: String = brut
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '-' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(60)
        .collect();
    propre.trim_end_matches(['.', ' ']).to_string()
}

/// Où sont les sociétés : le dossier des données et le dossier des documents par défaut.
#[derive(Debug, Clone)]
pub struct Emplacements {
    pub dossier_donnees: PathBuf,
    /// `Documents\anvaya` : celui de la principale, parent de ceux des autres.
    pub documents: PathBuf,
}

impl Emplacements {
    /// Chemin de la base d'une entrée (toujours construit de la même façon : il sert de clé au coffre).
    pub fn chemin_base(&self, entree: &EntreeSociete) -> PathBuf {
        entree
            .base
            .split('/')
            .filter(|p| !p.is_empty() && *p != "." && *p != "..")
            .fold(self.dossier_donnees.clone(), |chemin, partie| chemin.join(partie))
    }

    pub fn societe(&self, entree: &EntreeSociete) -> SocieteOuverte {
        let chemin_base = self.chemin_base(entree);
        let dossier = chemin_base.parent().map(Path::to_path_buf).unwrap_or_else(|| self.dossier_donnees.clone());
        let nom = match entree.nom.trim() {
            "" if entree.id == PRINCIPALE => nom_principale(),
            "" => entree.id.clone(),
            nom => nom.to_string(),
        };
        SocieteOuverte {
            id: entree.id.clone(),
            nom_dossier_drive: if entree.id == PRINCIPALE {
                DOSSIER_DRIVE_DEFAUT.to_string()
            } else {
                format!("{DOSSIER_DRIVE_DEFAUT} - {}", nom_de_dossier(&nom))
            },
            nom,
            dossier_sauvegardes: dossier.join(DOSSIER_SAUVEGARDES),
            dossier_documents: entree.dossier_documents.as_deref().map(PathBuf::from).unwrap_or_else(|| self.documents.clone()),
            chemin_base,
        }
    }

    /// Dossier d'une nouvelle société, d'identifiant tiré au hasard (8 caractères).
    fn nouveau_dossier(&self) -> Resultat<(String, PathBuf)> {
        for _ in 0..16 {
            let mut octets = [0u8; 4];
            getrandom::fill(&mut octets).map_err(|e| AppError::base(crate::tr!("Tirage d'un identifiant : {erreur}", erreur = e)))?;
            let id: String = octets.iter().map(|o| format!("{o:02x}")).collect();
            let dossier = self.dossier_donnees.join(DOSSIER_SOCIETES).join(&id);
            if !dossier.exists() && id != PRINCIPALE {
                fs::create_dir_all(&dossier).map_err(|e| erreur_fichier(&dossier, e))?;
                return Ok((id, dossier));
            }
        }
        Err(AppError::base(crate::tr!("Impossible de créer le dossier de la société.")))
    }

    /// Dossier des documents d'une nouvelle société : `Documents\anvaya\<nom>` (un autre s'il est pris).
    fn dossier_documents(&self, nom: &str, id: &str) -> PathBuf {
        let propre = nom_de_dossier(nom);
        let propre = if propre.is_empty() { id.to_string() } else { propre };
        let choisi = self.documents.join(&propre);
        if choisi.exists() { self.documents.join(format!("{propre} - {id}")) } else { choisi }
    }
}

// ---------------------------------------------------------------------------
// Ouverture, création, retrait
// ---------------------------------------------------------------------------

/// Ouvre la base d'une société et la prépare : copie avant une mise à jour du schéma, mise à jour,
/// nettoyage des fichiers joints orphelins, sauvegarde de démarrage si la dernière a plus de 7 jours.
pub fn ouvrir_base(societe: &SocieteOuverte, sauvegarde_demarrage: bool) -> Resultat<Connection> {
    if let Some(parent) = societe.chemin_base.parent() {
        fs::create_dir_all(parent).map_err(|e| erreur_fichier(parent, e))?;
    }
    let existait = societe.chemin_base.exists();
    let mut conn = db::connecter(&societe.chemin_base)?;
    if existait && db::migration_en_attente(&conn)? {
        crate::sauvegarde::sauvegarde_avant_migration(&conn, &societe.dossier_sauvegardes)?;
    }
    db::migrer(&mut conn)?;
    // Toute première base (premier lancement) : ses libellés par défaut dans la langue de l'interface.
    if !existait {
        crate::commun::textes_standard::localiser_nouvelle_societe(&conn, crate::i18n::langue_interface())?;
    }
    // Traductions des textes standard (modèles d'e-mail, relances, mentions…) encore en place.
    if let Err(e) = crate::commun::textes_standard::mettre_en_place(&conn) {
        eprintln!("Traductions des textes standard non posées : {e}");
    }
    // Fichiers joints que plus aucune ligne ne désigne (étape C7b).
    if let Err(e) = crate::configurateur::fichiers::nettoyer(&conn) {
        eprintln!("Nettoyage des fichiers joints impossible : {e}");
    }
    // Opérations sur les prix programmées dont la date est atteinte (étape U6).
    for r in crate::catalogue::operations_prix::appliquer_programmees(&mut conn, Some(&societe.dossier_sauvegardes)) {
        if let Err(e) = r {
            eprintln!("Opération sur les prix programmée non appliquée : {e}");
        }
    }
    // Journal scellé (conformité anti-fraude) : mise en service, changement de version,
    // protections de la base remises. Un échec n'empêche pas d'ouvrir : sans clé, ventes et
    // encaissements seront refusés.
    if let Err(e) = crate::conformite::a_l_ouverture(&mut conn) {
        eprintln!("Journal scellé : {e}");
    }
    // Témoin hors de la base : une base remplacée par une copie plus ancienne est signalée.
    if let Err(e) = crate::conformite::temoin::controler(&conn, &societe.chemin_base) {
        eprintln!("Témoin du journal scellé : {e}");
    }
    // Une base neuve démarre vide : l'assistant propose un catalogue de départ (étape G2).
    if existait
        && sauvegarde_demarrage
        && let Err(e) = crate::sauvegarde::sauvegarde_au_demarrage(&conn, &societe.dossier_sauvegardes)
    {
        eprintln!("Sauvegarde au démarrage impossible : {e}");
    }
    Ok(conn)
}

/// La société à ouvrir au démarrage : la dernière ouverte ; si sa base a disparu, la principale
/// (avec un avertissement à afficher).
pub fn societe_de_demarrage(emplacements: &Emplacements, registre: &Registre) -> (EntreeSociete, Option<String>) {
    let derniere = registre.entree(&registre.derniere).cloned().unwrap_or_else(entree_principale);
    if derniere.id == PRINCIPALE || emplacements.chemin_base(&derniere).is_file() {
        return (derniere, None);
    }
    let principale = registre.entree(PRINCIPALE).cloned().unwrap_or_else(entree_principale);
    let nom = if derniere.nom.is_empty() { derniere.id.clone() } else { derniere.nom.clone() };
    let message = crate::tr!(
        "La base de « {nom} » est introuvable ({chemin}) : la société principale a été ouverte à la place.",
        nom = nom,
        chemin = emplacements.chemin_base(&derniere).display()
    );
    (principale, Some(message))
}

/// Langue de l'interface au démarrage (docs/i18n.md) : celle du registre. Sans langue au registre :
/// - au tout premier lancement (aucune base de société), la langue du système (`systeme`) si elle
///   est proposée, sinon le français ;
/// - pour une installation d'avant le choix de la langue (des bases existent), le français, comme
///   avant.
///
/// Le choix est écrit dans le registre tout de suite, avant la création de la première base : ses
/// libellés par défaut sont alors écrits dans cette langue (`ouvrir_base`).
pub fn langue_de_demarrage(
    emplacements: &Emplacements,
    registre: &mut Registre,
    systeme: impl FnOnce() -> Option<crate::i18n::Langue>,
) -> crate::i18n::Langue {
    use crate::i18n::Langue;
    if let Some(langue) = registre.langue.as_deref().and_then(Langue::depuis_code) {
        return langue;
    }
    let premier_lancement = !registre.societes.iter().any(|e| emplacements.chemin_base(e).exists());
    let langue = if premier_lancement { systeme().filter(|l| *l != Langue::Pseudo).unwrap_or_default() } else { Langue::Fr };
    registre.langue = Some(langue.code().to_string());
    if let Err(e) = registre.enregistrer(&emplacements.dossier_donnees) {
        eprintln!("Registre des sociétés : {e}");
    }
    langue
}

/// Société encore vierge : assistant de démarrage pas terminé, ni client, ni fournisseur, ni
/// article, ni document, ni écriture.
pub fn societe_vierge(conn: &Connection) -> Resultat<bool> {
    Ok(conn.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM societe WHERE configuree)
            AND NOT EXISTS (SELECT 1 FROM clients)
            AND NOT EXISTS (SELECT 1 FROM fournisseurs)
            AND NOT EXISTS (SELECT 1 FROM articles)
            AND NOT EXISTS (SELECT 1 FROM documents_vente)
            AND NOT EXISTS (SELECT 1 FROM documents_achat)
            AND NOT EXISTS (SELECT 1 FROM ecritures)",
        [],
        |r| r.get(0),
    )?)
}

/// Changement de la langue de l'interface (phase 7) : une société encore vierge (assistant de
/// démarrage en cours) reprend ses libellés par défaut dans la nouvelle langue, s'ils valent encore
/// leur texte par défaut dans l'une des trois langues. Renvoie `true` si elle était vierge.
pub fn relocaliser_si_vierge(conn: &Connection, langue: crate::i18n::Langue) -> Resultat<bool> {
    if !societe_vierge(conn)? {
        return Ok(false);
    }
    crate::commun::textes_standard::localiser_nouvelle_societe(conn, langue)?;
    Ok(true)
}

/// Note l'ouverture d'une société dans le registre : dernière ouverte, date, nom et SIREN relus.
pub fn noter_ouverture(registre: &mut Registre, id: &str, conn: &Connection) {
    let (nom, siren) = identite(conn);
    registre.derniere = id.to_string();
    if let Some(e) = registre.entree_mut(id) {
        e.ouverte_le = Some(maintenant());
        if let Some(nom) = nom {
            e.nom = nom;
        }
        if siren.is_some() {
            e.siren = siren;
        }
    }
}

/// Relit le nom et le SIREN de la société ouverte (après l'enregistrement de sa fiche) : `true` si
/// le registre a changé.
pub fn actualiser_identite(registre: &mut Registre, id: &str, conn: &Connection) -> bool {
    let (nom, siren) = identite(conn);
    let Some(e) = registre.entree_mut(id) else { return false };
    let avant = e.clone();
    if let Some(nom) = nom {
        e.nom = nom;
    }
    e.siren = siren;
    *e != avant
}

fn nom_valide(nom: &str) -> Resultat<String> {
    let nom = nom.trim();
    if nom.is_empty() {
        return Err(AppError::validation("nom", crate::tr!("Donnez un nom à la société.")));
    }
    if nom.chars().count() > 100 {
        return Err(AppError::validation("nom", crate::tr!("100 caractères au plus.")));
    }
    Ok(nom.to_string())
}

/// Crée une société vide (raccourci des tests).
#[cfg(test)]
pub fn creer_vide(emplacements: &Emplacements, registre: &mut Registre, nom: &str) -> Resultat<EntreeSociete> {
    creer(emplacements, registre, nom, None).map(|(entree, _)| entree)
}

/// Crée une société : son dossier, sa base à jour (le nom pré-rempli dans sa fiche, l'assistant
/// demandera le reste à l'ouverture) et son entrée dans le registre. `depuis` : la base et le nom de
/// la société dont le catalogue et les réglages sont repris (étape 14B). Tout ou rien : en cas
/// d'échec, le dossier est retiré. Les libellés par défaut d'une base neuve (unités, noms des
/// modèles…) sont écrits dans la langue de l'interface ; une copie garde ceux de la source.
pub fn creer(
    emplacements: &Emplacements,
    registre: &mut Registre,
    nom: &str,
    depuis: Option<(&Path, &str)>,
) -> Resultat<(EntreeSociete, Option<copie::BilanCopie>)> {
    creer_en(emplacements, registre, nom, depuis, crate::i18n::langue_interface())
}

/// [`creer`], les libellés par défaut dans `langue`.
pub(crate) fn creer_en(
    emplacements: &Emplacements,
    registre: &mut Registre,
    nom: &str,
    depuis: Option<(&Path, &str)>,
    langue: crate::i18n::Langue,
) -> Resultat<(EntreeSociete, Option<copie::BilanCopie>)> {
    let nom = nom_valide(nom)?;
    let (id, dossier) = emplacements.nouveau_dossier()?;
    let resultat = (|| {
        let mut conn = db::connecter(&dossier.join(BASE))?;
        db::migrer(&mut conn)?;
        conn.execute("UPDATE societe SET raison_sociale = ?1 WHERE id = 1", [&nom])?;
        match depuis {
            Some((source, nom_source)) => copie::copier(&mut conn, source, nom_source).map(Some),
            None => {
                crate::commun::textes_standard::localiser_nouvelle_societe(&conn, langue)?;
                Ok(None)
            }
        }
    })();
    let bilan = match resultat {
        Ok(bilan) => bilan,
        Err(e) => {
            let _ = fs::remove_dir_all(&dossier);
            return Err(e);
        }
    };
    let entree = EntreeSociete {
        base: format!("{DOSSIER_SOCIETES}/{id}/{BASE}"),
        dossier_documents: Some(emplacements.dossier_documents(&nom, &id).to_string_lossy().into_owned()),
        creee_le: Some(maintenant()),
        nom,
        id,
        ..entree_principale()
    };
    registre.societes.push(entree.clone());
    Ok((entree, bilan))
}

/// Ajoute une société depuis une sauvegarde (ou la base d'une société retirée, ou venue d'un autre
/// ordinateur) : le fichier est vérifié puis copié dans un nouveau dossier ; il sera mis à jour à
/// sa première ouverture.
pub fn ajouter_depuis_sauvegarde(emplacements: &Emplacements, registre: &mut Registre, chemin: &Path) -> Resultat<EntreeSociete> {
    crate::sauvegarde::verifier_sauvegarde(chemin)?;
    let (nom_lu, siren) = lire_identite(chemin);
    let nom = nom_lu.unwrap_or_else(|| {
        chemin.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Société".into())
    });
    let (id, dossier) = emplacements.nouveau_dossier()?;
    let copie = (|| {
        let source = Connection::open_with_flags(chemin, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        crate::sauvegarde::sauvegarder_vers(&source, &dossier.join(BASE))
    })();
    if let Err(e) = copie {
        let _ = fs::remove_dir_all(&dossier);
        return Err(e);
    }
    // Conformité : l'ajout est noté dans le journal scellé de la nouvelle base, avec la société
    // du registre qui a déjà ce SIREN (deux bases pour une même société).
    let meme_siren = siren.as_deref().and_then(|s| registre.societes.iter().find(|e| e.siren.as_deref() == Some(s)).map(|e| e.nom.clone()));
    if let Err(e) = crate::conformite::restauration::noter_ajout(&dossier.join(BASE), chemin, meme_siren.as_deref()) {
        eprintln!("Journal scellé de la société ajoutée : {e}");
    }
    let entree = EntreeSociete {
        base: format!("{DOSSIER_SOCIETES}/{id}/{BASE}"),
        dossier_documents: Some(emplacements.dossier_documents(&nom, &id).to_string_lossy().into_owned()),
        creee_le: Some(maintenant()),
        siren,
        nom,
        id,
        ..entree_principale()
    };
    registre.societes.push(entree.clone());
    Ok(entree)
}

/// Retire une société de la liste : son dossier va dans `Societes/Retirees/<id>-<date>`, rien
/// n'est supprimé. Jamais la société ouverte, ni la principale. Renvoie le dossier de destination
/// (rien si sa base était déjà introuvable).
pub fn retirer(emplacements: &Emplacements, registre: &mut Registre, id: &str, ouverte: &str) -> Resultat<Option<PathBuf>> {
    if id == ouverte {
        return Err(AppError::validation("societe", crate::tr!("La société ouverte ne se retire pas : ouvrez-en une autre d'abord.")));
    }
    if id == PRINCIPALE {
        return Err(AppError::validation("societe", crate::tr!("La société principale ne se retire pas de la liste.")));
    }
    let entree = registre.entree(id).cloned().ok_or_else(|| AppError::validation("societe", crate::tr!(sens = "société de l'utilisateur"; "Société inconnue.")))?;
    let chemin_base = emplacements.chemin_base(&entree);
    // Conformité : le retrait est noté dans le journal scellé de la société, avant le déplacement.
    if let Err(e) = crate::conformite::restauration::noter_retrait(&chemin_base) {
        eprintln!("Journal scellé de la société retirée : {e}");
    }
    let dossier = chemin_base.parent().map(Path::to_path_buf);
    let destination = match dossier.filter(|d| d.is_dir()) {
        Some(dossier) => {
            let retirees = emplacements.dossier_donnees.join(DOSSIER_SOCIETES).join(DOSSIER_RETIREES);
            fs::create_dir_all(&retirees).map_err(|e| erreur_fichier(&retirees, e))?;
            let destination = retirees.join(format!("{id}-{}", chrono::Local::now().format("%Y%m%d-%H%M%S")));
            fs::rename(&dossier, &destination).map_err(|e| erreur_fichier(&dossier, e))?;
            Some(destination)
        }
        None => None,
    };
    registre.societes.retain(|s| s.id != id);
    Ok(destination)
}
