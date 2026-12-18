//! Commandes d'impression : aperçu (servi par le protocole `apercu`), enregistrement et
//! ouverture du PDF, versions archivées, dossier des documents.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::http::{Request, Response};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use super::fichiers::{self, FichierDocument, Origine};
use super::pieces::{self, TypePiece};
use super::{pdf_du_document, PdfDocument};
use crate::commun::audit::{self, ActionAudit};
use crate::commun::preferences;
use crate::db::Db;
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::societes::Courante;
use crate::ventes::model::DocumentDetail;
use crate::ventes::repo;

/// Aperçus récents (jeton → PDF), servis par `http://apercu.localhost/<jeton>`.
const APERCUS_MAX: usize = 10;

pub struct EtatImpression {
    /// La société ouverte : son dossier des documents par défaut (`Documents\anvaya` pour la
    /// principale, `Documents\anvaya\<nom>` pour les autres).
    courante: Courante,
    apercus: Mutex<(u64, Vec<(String, Vec<u8>)>)>,
}

impl EtatImpression {
    pub fn new(courante: Courante) -> Self {
        Self { courante, apercus: Mutex::new((0, Vec::new())) }
    }

    pub fn dossier_defaut(&self) -> PathBuf {
        self.courante.lire().dossier_documents.clone()
    }

    pub(crate) fn garder(&self, id: i64, octets: Vec<u8>) -> String {
        self.garder_fichier(id, octets, "pdf")
    }

    /// Un fichier à afficher : `extension` (pdf, png, jpg) donne son type au protocole `apercu`.
    pub(crate) fn garder_fichier(&self, id: i64, octets: Vec<u8>, extension: &str) -> String {
        let mut apercus = self.apercus.lock().unwrap_or_else(|e| e.into_inner());
        apercus.0 += 1;
        let jeton = format!("{id}-{}.{extension}", apercus.0);
        apercus.1.push((jeton.clone(), octets));
        let surplus = apercus.1.len().saturating_sub(APERCUS_MAX);
        apercus.1.drain(..surplus);
        jeton
    }
}

impl EtatImpression {
    /// Le PDF d'un aperçu récent.
    fn apercu(&self, jeton: &str) -> Option<Vec<u8>> {
        let apercus = self.apercus.lock().unwrap_or_else(|e| e.into_inner());
        apercus.1.iter().find(|(j, _)| j == jeton).map(|(_, octets)| octets.clone())
    }
}

/// Protocole `apercu` : le PDF d'un aperçu, affiché par la visionneuse PDF de WebView2.
pub fn protocole_apercu(app: &AppHandle, requete: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let jeton = requete.uri().path().trim_start_matches('/').to_string();
    let etat = app.state::<EtatImpression>();
    let apercus = etat.apercus.lock().unwrap_or_else(|e| e.into_inner());
    match apercus.1.iter().find(|(j, _)| *j == jeton) {
        Some((_, octets)) => {
            // Facture reçue de la plateforme en CII ou UBL (7E) : montrée comme du texte, dans
            // un document sans scripts (audit : un XML reçu pouvait porter un script XHTML et
            // atteindre les commandes de l'application).
            let xml = jeton.ends_with(".xml");
            let mut r = Response::builder()
                .header(
                    "Content-Type",
                    if jeton.ends_with(".png") {
                        "image/png"
                    } else if jeton.ends_with(".jpg") {
                        "image/jpeg"
                    } else if xml {
                        "text/plain; charset=utf-8"
                    } else {
                        "application/pdf"
                    },
                )
                .header("Content-Disposition", "inline")
                .header("X-Content-Type-Options", "nosniff");
            if xml {
                r = r.header("Content-Security-Policy", "sandbox; default-src 'none'");
            }
            r.body(octets.clone()).unwrap_or_default()
        }
        None => Response::builder().status(404).body(Vec::new()).unwrap_or_default(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReglagesImpression {
    /// Dossier des documents choisi ; vide : le dossier par défaut.
    pub dossier: Option<String>,
    #[serde(default)]
    pub dossier_defaut: String,
    /// Copier automatiquement les PDF émis ou finalisés dans le dossier des documents.
    pub copie_automatique: bool,
}

const CLE_DOSSIER: &str = "impression.dossier";
const CLE_COPIE: &str = "impression.copieAutomatique";

pub fn reglages(conn: &Connection, etat: &EtatImpression) -> Resultat<ReglagesImpression> {
    let dossier = preferences::lire(conn, CLE_DOSSIER)?.and_then(|v| v.as_str().map(String::from)).filter(|d| !d.trim().is_empty());
    let copie = preferences::lire(conn, CLE_COPIE)?.and_then(|v| v.as_bool()).unwrap_or(true);
    Ok(ReglagesImpression { dossier, dossier_defaut: etat.dossier_defaut().display().to_string(), copie_automatique: copie })
}

fn racine(r: &ReglagesImpression, etat: &EtatImpression) -> PathBuf {
    r.dossier.as_ref().map(PathBuf::from).unwrap_or_else(|| etat.dossier_defaut())
}

/// Copie le PDF figé d'un document (émis, finalisé) dans le dossier des documents si la copie
/// automatique est active. Renvoie un avertissement si la copie échoue : elle ne bloque rien.
pub fn copier_si_demande(conn: &Connection, etat: &EtatImpression, d: &DocumentDetail) -> Option<String> {
    let essai = || -> Resultat<()> {
        let r = reglages(conn, etat)?;
        if r.copie_automatique {
            let pdf = pdf_du_document(conn, d.id)?;
            fichiers::copier_vers_dossier(&racine(&r, etat), d, &pdf.octets)?;
        }
        Ok(())
    };
    essai().err().map(|e| tr!("Le PDF n'a pas été copié dans le dossier des documents : {erreur}", erreur = e))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Apercu {
    pub jeton: String,
    pub nom: String,
    /// PDF figé (facture ou avoir émis) : c'est l'original, il ne change plus.
    pub fige: bool,
    pub avertissements: Vec<String>,
}

#[tauri::command]
pub async fn apercu_document_vente(db: State<'_, Db>, etat: State<'_, EtatImpression>, id: i64) -> Resultat<Apercu> {
    let PdfDocument { octets, nom, fige, avertissements } = pdf_du_document(&*db.connexion()?, id)?;
    Ok(Apercu { jeton: etat.garder(id, octets), nom, fige, avertissements })
}

fn ecrire(chemin: &Path, octets: &[u8]) -> Resultat<()> {
    std::fs::write(chemin, octets).map_err(|e| fichiers::erreur_fichier(chemin, e))
}

/// Enregistre le PDF sous le chemin choisi ; la version est archivée (sauf PDF déjà figé).
#[tauri::command]
pub async fn enregistrer_pdf_document_vente(db: State<'_, Db>, id: i64, chemin: String) -> Resultat<()> {
    let mut conn = db.connexion()?;
    let pdf = pdf_du_document(&conn, id)?;
    ecrire(Path::new(&chemin), &pdf.octets)?;
    let tx = conn.transaction()?;
    let d = repo::lire(&tx, id)?;
    let fichier = if pdf.fige { None } else { Some(fichiers::stocker(&tx, id, Origine::Export, &pdf.nom, &pdf.octets, false)?) };
    audit::tracer(
        &tx,
        d.type_document.as_str(),
        id,
        ActionAudit::Validation,
        Some(&json!({ "action": "exporter_pdf", "fichier": pdf.nom, "version": fichier.map(|f| f.version) })),
    )?;
    tx.commit()?;
    Ok(())
}

/// Écrit le PDF dans le dossier des documents et l'ouvre avec la visionneuse PDF de Windows.
#[tauri::command]
pub async fn ouvrir_pdf_document_vente(app: AppHandle, db: State<'_, Db>, etat: State<'_, EtatImpression>, id: i64) -> Resultat<String> {
    let chemin = {
        let conn = db.connexion()?;
        let pdf = pdf_du_document(&conn, id)?;
        let d = repo::lire(&conn, id)?;
        let r = reglages(&conn, &etat)?;
        fichiers::copier_vers_dossier(&racine(&r, &etat), &d, &pdf.octets)?
    };
    app.opener()
        .open_path(chemin.display().to_string(), None::<&str>)
        .map_err(|e| AppError::validation("pdf", tr!("Le PDF n'a pas pu être ouvert : {erreur}", erreur = e)))?;
    Ok(chemin.display().to_string())
}

#[tauri::command]
pub async fn lister_fichiers_document(db: State<'_, Db>, id: i64) -> Resultat<Vec<FichierDocument>> {
    fichiers::lister(&*db.connexion()?, id)
}

/// Enregistre une version archivée sous le chemin choisi.
#[tauri::command]
pub async fn enregistrer_fichier_archive(db: State<'_, Db>, id: i64, chemin: String) -> Resultat<()> {
    let (_, octets) = fichiers::lire(&*db.connexion()?, id)?;
    ecrire(Path::new(&chemin), &octets)
}

#[tauri::command]
pub async fn lire_reglages_impression(db: State<'_, Db>, etat: State<'_, EtatImpression>) -> Resultat<ReglagesImpression> {
    reglages(&*db.connexion()?, &etat)
}

#[tauri::command]
pub async fn enregistrer_reglages_impression(
    db: State<'_, Db>,
    etat: State<'_, EtatImpression>,
    reglages_saisis: ReglagesImpression,
) -> Resultat<ReglagesImpression> {
    let conn = db.connexion()?;
    let dossier = reglages_saisis.dossier.map(|d| d.trim().to_string()).filter(|d| !d.is_empty());
    if let Some(d) = &dossier {
        if !Path::new(d).is_absolute() {
            return Err(AppError::validation("dossier", tr!("Choisissez un dossier complet (avec sa lettre de lecteur).")));
        }
    }
    preferences::ecrire(&conn, CLE_DOSSIER, &dossier.map(Value::String).unwrap_or(Value::Null))?;
    preferences::ecrire(&conn, CLE_COPIE, &Value::Bool(reglages_saisis.copie_automatique))?;
    reglages(&conn, &etat)
}

// --- Pièces (phase 6) : bordereaux de remise, reçus de paiement -------------------------------

/// Copie le PDF d'une pièce dans `<dossier des documents>/<dossier>/<année>/` si la copie
/// automatique est active ; renvoie un avertissement si la copie échoue (elle ne bloque rien).
pub fn copier_piece_si_demande(conn: &Connection, etat: &EtatImpression, t: TypePiece, id: i64) -> Option<String> {
    let essai = || -> Resultat<()> {
        let r = reglages(conn, etat)?;
        if r.copie_automatique {
            let pdf = pieces::pdf(conn, t, id)?;
            fichiers::copier_dans(&racine(&r, etat), t.dossier(), &pdf.annee, &pdf.nom, &pdf.octets)?;
        }
        Ok(())
    };
    essai().err().map(|e| tr!("Le PDF n'a pas été copié dans le dossier des documents : {erreur}", erreur = e))
}

#[tauri::command]
pub async fn apercu_piece(db: State<'_, Db>, etat: State<'_, EtatImpression>, type_piece: String, id: i64) -> Resultat<Apercu> {
    let t = TypePiece::parse(&type_piece)?;
    let pdf = pieces::pdf(&*db.connexion()?, t, id)?;
    Ok(Apercu { jeton: etat.garder(id, pdf.octets), nom: pdf.nom, fige: pdf.fige, avertissements: pdf.avertissements })
}

/// Enregistre le PDF d'un aperçu (relevé, balance âgée…) sous le chemin choisi. Rien n'est
/// archivé : ces états se recalculent à la demande.
#[tauri::command]
pub async fn enregistrer_apercu(etat: State<'_, EtatImpression>, jeton: String, chemin: String) -> Resultat<()> {
    let octets = etat.apercu(&jeton).ok_or_else(|| AppError::validation("jeton", tr!("Cet aperçu n'est plus disponible : rouvrez-le.")))?;
    ecrire(Path::new(&chemin), &octets)
}

/// Enregistre le PDF d'une pièce sous le chemin choisi ; la version remise est archivée.
#[tauri::command]
pub async fn enregistrer_pdf_piece(db: State<'_, Db>, type_piece: String, id: i64, chemin: String) -> Resultat<()> {
    let t = TypePiece::parse(&type_piece)?;
    let conn = db.connexion()?;
    let pdf = pieces::pdf(&conn, t, id)?;
    ecrire(Path::new(&chemin), &pdf.octets)?;
    if !pdf.fige {
        pieces::stocker(&conn, t, id, &pdf.nom, &pdf.octets)?;
    }
    Ok(())
}

/// Écrit le PDF d'une pièce dans le dossier des documents et l'ouvre avec le lecteur PDF.
#[tauri::command]
pub async fn ouvrir_pdf_piece(app: AppHandle, db: State<'_, Db>, etat: State<'_, EtatImpression>, type_piece: String, id: i64) -> Resultat<String> {
    let t = TypePiece::parse(&type_piece)?;
    let chemin = {
        let conn = db.connexion()?;
        let pdf = pieces::pdf(&conn, t, id)?;
        if !pdf.fige {
            pieces::stocker(&conn, t, id, &pdf.nom, &pdf.octets)?;
        }
        let r = reglages(&conn, &etat)?;
        fichiers::copier_dans(&racine(&r, &etat), t.dossier(), &pdf.annee, &pdf.nom, &pdf.octets)?
    };
    app.opener()
        .open_path(chemin.display().to_string(), None::<&str>)
        .map_err(|e| AppError::validation("pdf", tr!("Le PDF n'a pas pu être ouvert : {erreur}", erreur = e)))?;
    Ok(chemin.display().to_string())
}

/// Aperçu d'un modèle d'impression en cours d'édition, sur un document ou sur un exemple.
#[tauri::command]
pub async fn apercu_modele_impression(
    db: State<'_, Db>,
    etat: State<'_, EtatImpression>,
    reglages: super::modeles::ReglagesModele,
    charte: super::modeles::SaisieCharte,
    exemple: super::exemples::ExempleApercu,
) -> Resultat<Apercu> {
    let (octets, nom, avertissements) = super::exemples::apercu(&*db.connexion()?, reglages, &charte, &exemple)?;
    Ok(Apercu { jeton: etat.garder(0, octets), nom, fige: false, avertissements })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentApercu {
    pub id: i64,
    pub libelle: String,
}

/// Documents proposés pour l'aperçu d'un modèle : les 10 derniers du type donné.
#[tauri::command]
pub async fn documents_apercu_modele(db: State<'_, Db>, type_document: String) -> Resultat<Vec<DocumentApercu>> {
    Ok(super::exemples::documents(&*db.connexion()?, &type_document)?.into_iter().map(|(id, libelle)| DocumentApercu { id, libelle }).collect())
}
