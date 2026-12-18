//! Fichiers PDF archivés dans la base (table `documents_fichiers`) et copie dans le dossier
//! des documents (`Documents\anvaya\Factures\2026\…`).
//!
//! La base est l'archive (les sauvegardes la contiennent) ; le dossier est une commodité pour
//! retrouver les PDF dans l'Explorateur.

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::VERSION_MODELES;
use crate::error::{AppError, Resultat};
use crate::i18n::{langue_interface, Langue};
use crate::tr;
use crate::ventes::model::DocumentDetail;
use crate::ventes::TypeDocument;

/// Origine d'un fichier archivé (colonne `origine`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origine {
    /// PDF d'une facture ou d'un avoir, produit à l'émission.
    Emission,
    /// PDF d'un document émis avant l'impression, produit une seule fois.
    Reconstitution,
    /// PDF d'un devis à sa finalisation.
    Finalisation,
    /// PDF envoyé par email.
    Envoi,
    Export,
}

impl Origine {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Emission => "emission",
            Self::Reconstitution => "reconstitution",
            Self::Finalisation => "finalisation",
            Self::Envoi => "envoi",
            Self::Export => "export",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FichierDocument {
    pub id: i64,
    pub document_id: i64,
    pub version: i64,
    pub origine: String,
    pub nom_fichier: String,
    pub sha256: String,
    pub taille: i64,
    pub facturx: bool,
    pub modele: String,
    pub cree_le: String,
}

const COLONNES: &str = "id, document_id, version, origine, nom_fichier, sha256, taille, facturx, modele, cree_le";

fn fichier(r: &rusqlite::Row<'_>) -> rusqlite::Result<FichierDocument> {
    Ok(FichierDocument {
        id: r.get(0)?,
        document_id: r.get(1)?,
        version: r.get(2)?,
        origine: r.get(3)?,
        nom_fichier: r.get(4)?,
        sha256: r.get(5)?,
        taille: r.get(6)?,
        facturx: r.get(7)?,
        modele: r.get(8)?,
        cree_le: r.get(9)?,
    })
}

pub fn empreinte(octets: &[u8]) -> String {
    Sha256::digest(octets).iter().map(|o| format!("{o:02x}")).collect()
}

/// Archive une version du PDF d'un document. Une version identique (même empreinte) déjà
/// archivée est renvoyée telle quelle.
pub fn stocker(conn: &Connection, document_id: i64, origine: Origine, nom: &str, octets: &[u8], facturx: bool) -> Resultat<FichierDocument> {
    let sha = empreinte(octets);
    let existant = conn
        .query_row(
            &format!("SELECT {COLONNES} FROM documents_fichiers WHERE document_id = ?1 AND sha256 = ?2"),
            params![document_id, sha],
            fichier,
        )
        .optional()?;
    if let Some(f) = existant {
        return Ok(f);
    }
    let version: i64 = conn.query_row(
        "SELECT coalesce(max(version), 0) + 1 FROM documents_fichiers WHERE document_id = ?1",
        [document_id],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO documents_fichiers (document_id, version, origine, nom_fichier, sha256, taille, contenu, facturx, modele)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![document_id, version, origine.as_str(), nom, sha, octets.len() as i64, octets, facturx, VERSION_MODELES],
    )?;
    Ok(conn.query_row(&format!("SELECT {COLONNES} FROM documents_fichiers WHERE id = ?1"), [conn.last_insert_rowid()], fichier)?)
}

/// Versions archivées d'un document, la plus récente d'abord.
pub fn lister(conn: &Connection, document_id: i64) -> Resultat<Vec<FichierDocument>> {
    let mut stmt = conn.prepare(&format!("SELECT {COLONNES} FROM documents_fichiers WHERE document_id = ?1 ORDER BY version DESC"))?;
    let liste = stmt.query_map([document_id], fichier)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Un fichier archivé et son contenu.
pub fn lire(conn: &Connection, id: i64) -> Resultat<(FichierDocument, Vec<u8>)> {
    conn.query_row(&format!("SELECT {COLONNES}, contenu FROM documents_fichiers WHERE id = ?1"), [id], |r| {
        Ok((fichier(r)?, r.get(10)?))
    })
    .optional()?
    .ok_or_else(|| AppError::validation("fichier", tr!("Ce fichier n'existe pas.")))
}

/// Le PDF figé d'un document émis (émission ou reconstitution), s'il existe.
pub fn fige(conn: &Connection, document_id: i64) -> Resultat<Option<(FichierDocument, Vec<u8>)>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT {COLONNES}, contenu FROM documents_fichiers
                  WHERE document_id = ?1 AND origine IN ('emission', 'reconstitution') ORDER BY version LIMIT 1"
            ),
            [document_id],
            |r| Ok((fichier(r)?, r.get(10)?)),
        )
        .optional()?)
}

/// Type de document dans le nom du fichier, dans la langue du document.
fn type_fichier(d: &DocumentDetail) -> String {
    let langue = d.langue;
    match d.type_document {
        TypeDocument::Devis => tr!(langue, sens = "type de document dans un nom de fichier"; "Devis"),
        TypeDocument::CommandeClient => tr!(langue, sens = "type de document dans un nom de fichier"; "Commande"),
        TypeDocument::BonLivraison => tr!(langue, sens = "type de document dans un nom de fichier"; "Bon de livraison"),
        TypeDocument::Facture => tr!(langue, sens = "type de document dans un nom de fichier"; "Facture"),
        TypeDocument::Avoir => tr!(langue, sens = "avoir (document)"; "Avoir"),
    }
}

/// Dossier d'un type de document dans le dossier des documents (nom français : voir
/// `dossier_archive`).
fn dossier_type(t: TypeDocument) -> &'static str {
    match t {
        TypeDocument::Devis => "Devis", // i18n-ignorer : nom français du dossier, traduit par `dossier_archive`
        TypeDocument::CommandeClient => "Commandes", // i18n-ignorer : nom français du dossier, traduit par `dossier_archive`
        TypeDocument::BonLivraison => "Bons de livraison", // i18n-ignorer : nom français du dossier, traduit par `dossier_archive`
        TypeDocument::Facture => "Factures", // i18n-ignorer : nom français du dossier, traduit par `dossier_archive`
        TypeDocument::Avoir => "Avoirs", // i18n-ignorer : nom français du dossier, traduit par `dossier_archive`
    }
}

/// Nom d'un sous-dossier d'archive dans `langue` (`francais` : son nom français, celui des
/// types de documents et des pièces ; un autre nom reste tel quel).
fn dossier_traduit(langue: Langue, francais: &str) -> String {
    match francais {
        "Devis" => tr!(langue, sens = "dossier des PDF archivés"; "Devis"), // i18n-ignorer : nom français cherché
        "Commandes" => tr!(langue, sens = "dossier des PDF archivés"; "Commandes"), // i18n-ignorer : nom français cherché
        "Bons de livraison" => tr!(langue, sens = "dossier des PDF archivés"; "Bons de livraison"), // i18n-ignorer : nom français cherché
        "Factures" => tr!(langue, sens = "dossier des PDF archivés"; "Factures"), // i18n-ignorer : nom français cherché
        "Avoirs" => tr!(langue, sens = "dossier des PDF archivés"; "Avoirs"), // i18n-ignorer : nom français cherché
        "Remises de chèques" => tr!(langue, sens = "dossier des PDF archivés"; "Remises de chèques"), // i18n-ignorer : nom français cherché
        "Reçus de paiement" => tr!(langue, sens = "dossier des PDF archivés"; "Reçus de paiement"), // i18n-ignorer : nom français cherché
        "Relances" => tr!(langue, sens = "dossier des PDF archivés"; "Relances"), // i18n-ignorer : nom français cherché
        "Relevés de compte" => tr!(langue, sens = "dossier des PDF archivés"; "Relevés de compte"), // i18n-ignorer : nom français cherché
        autre => autre.to_string(),
    }
}

/// Sous-dossier d'archive à utiliser : le dossier français s'il existe déjà (pour ne pas
/// disperser les archives d'avant le changement de langue), sinon son nom dans la langue de
/// l'interface.
pub fn dossier_archive(racine: &Path, francais: &str) -> String {
    dossier_archive_en(langue_interface(), racine, francais)
}

fn dossier_archive_en(langue: Langue, racine: &Path, francais: &str) -> String {
    if racine.join(francais).is_dir() {
        return francais.to_string();
    }
    dossier_traduit(langue, francais)
}

/// Nom de fichier sans caractère interdit par Windows : « Facture FA2026-0001 - Club de voile du Lac.pdf »,
/// dans la langue du document.
pub fn nom_fichier(d: &DocumentDetail) -> String {
    let numero = d.numero.clone().unwrap_or_else(|| tr!(d.langue, sens = "document sans numéro, dans un nom de fichier"; "brouillon"));
    nom_propre(&format!("{} {numero} - {}", type_fichier(d), d.client_nom))
}

/// Nom de fichier `<brut>.pdf` sans caractère interdit par Windows, 120 caractères au plus.
pub fn nom_propre(brut: &str) -> String {
    let mut propre: String = brut
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '-' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if propre.chars().count() > 120 {
        propre = propre.chars().take(120).collect();
    }
    let propre = propre.trim_end_matches(['.', ' ']).to_string();
    format!("{propre}.pdf")
}

/// Copie le PDF dans `<racine>/<Type>/<année>/<nom>`. Un fichier différent du même nom est
/// d'abord rangé dans `<année>/Historique/<nom> (vN).pdf`. Renvoie le chemin écrit.
pub fn copier_vers_dossier(racine: &Path, d: &DocumentDetail, octets: &[u8]) -> Resultat<PathBuf> {
    copier_dans(racine, dossier_type(d.type_document), d.date.get(0..4).unwrap_or("0000"), &nom_fichier(d), octets)
}

/// Copie `octets` dans `<racine>/<sous_dossier>/<annee>/<nom>` (même règle d'historique).
/// `sous_dossier` est le nom français ; il est traduit dans la langue de l'interface, sauf si le
/// dossier français existe déjà (`dossier_archive`).
pub fn copier_dans(racine: &Path, sous_dossier: &str, annee: &str, nom: &str, octets: &[u8]) -> Resultat<PathBuf> {
    let dossier = racine.join(dossier_archive(racine, sous_dossier)).join(annee);
    std::fs::create_dir_all(&dossier).map_err(|e| erreur_fichier(&dossier, e))?;
    let chemin = dossier.join(nom);
    if chemin.exists() {
        let actuel = std::fs::read(&chemin).map_err(|e| erreur_fichier(&chemin, e))?;
        if actuel == octets {
            return Ok(chemin);
        }
        let historique = dossier.join("Historique");
        std::fs::create_dir_all(&historique).map_err(|e| erreur_fichier(&historique, e))?;
        let base = chemin.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mut n = 1;
        let mut ancien = historique.join(format!("{base} (v{n}).pdf"));
        while ancien.exists() {
            n += 1;
            ancien = historique.join(format!("{base} (v{n}).pdf"));
        }
        std::fs::rename(&chemin, &ancien).map_err(|e| erreur_fichier(&chemin, e))?;
    }
    std::fs::write(&chemin, octets).map_err(|e| erreur_fichier(&chemin, e))?;
    Ok(chemin)
}

pub fn erreur_fichier(chemin: &Path, e: std::io::Error) -> AppError {
    AppError::validation("chemin", tr!("Impossible d'écrire « {chemin} » : {erreur}", chemin = chemin.display(), erreur = e))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les sous-dossiers prennent la langue de l'interface, mais un dossier français déjà là est
    /// réutilisé (les archives ne se dispersent pas).
    #[test]
    fn sous_dossier_traduit_sauf_dossier_francais_existant() {
        let racine = std::env::temp_dir().join(format!("anvaya-dossiers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&racine);
        std::fs::create_dir_all(&racine).unwrap();
        assert_eq!(dossier_archive_en(Langue::Pseudo, &racine, "Factures"), crate::i18n::pseudo("Factures"));
        assert_eq!(dossier_archive_en(Langue::Pseudo, &racine, "Reçus de paiement"), crate::i18n::pseudo("Reçus de paiement"));
        assert_eq!(dossier_archive_en(Langue::Pseudo, &racine, "Autre"), "Autre");
        assert_eq!(dossier_archive_en(Langue::Fr, &racine, "Bons de livraison"), "Bons de livraison");
        std::fs::create_dir_all(racine.join("Factures").join("2025")).unwrap();
        assert_eq!(dossier_archive_en(Langue::Pseudo, &racine, "Factures"), "Factures", "dossier français existant réutilisé");
        assert_eq!(dossier_archive_en(Langue::Pseudo, &racine, "Devis"), crate::i18n::pseudo("Devis"));
        // La copie écrit dans le dossier existant.
        let chemin = copier_dans(&racine, "Factures", "2026", "F1.pdf", b"%PDF-1").unwrap();
        assert!(chemin.starts_with(racine.join("Factures").join("2026")), "{}", chemin.display());
        std::fs::remove_dir_all(&racine).unwrap();
    }
}
