//! PDF qui ne sont pas des documents de vente (phase 6) : bordereaux de remise de chèques,
//! reçus de paiement, lettres de relance, relevés de compte envoyés. Archivés dans `fichiers_pieces`
//! (jamais modifiés ni supprimés), copiés dans `Documents\anvaya\<dossier>\<année>\`.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use super::fichiers::empreinte;
use super::VERSION_MODELES;
use crate::error::{AppError, Resultat};
use crate::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypePiece {
    RemiseCheques,
    Recu,
    Relance,
    /// Relevé de compte envoyé par email (rattaché au client).
    Releve,
}

impl TypePiece {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RemiseCheques => "remise_cheques",
            Self::Recu => "recu",
            Self::Relance => "relance",
            Self::Releve => "releve",
        }
    }

    pub fn parse(s: &str) -> Resultat<Self> {
        match s {
            "remise_cheques" => Ok(Self::RemiseCheques),
            "recu" => Ok(Self::Recu),
            "relance" => Ok(Self::Relance),
            "releve" => Ok(Self::Releve),
            _ => Err(AppError::validation("type", tr!("Type de pièce inconnu."))),
        }
    }

    /// Dossier dans le dossier des documents, sous son nom français : `fichiers::copier_dans` le
    /// traduit dans la langue de l'interface, sauf si le dossier français existe déjà.
    pub fn dossier(self) -> &'static str {
        match self {
            Self::RemiseCheques => "Remises de chèques", // i18n-ignorer : nom français du dossier, traduit par `fichiers::dossier_archive`
            Self::Recu => "Reçus de paiement", // i18n-ignorer : nom français du dossier, traduit par `fichiers::dossier_archive`
            Self::Relance => "Relances", // i18n-ignorer : nom français du dossier, traduit par `fichiers::dossier_archive`
            Self::Releve => "Relevés de compte", // i18n-ignorer : nom français du dossier, traduit par `fichiers::dossier_archive`
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FichierPiece {
    pub id: i64,
    pub objet_type: String,
    pub objet_id: i64,
    pub version: i64,
    pub nom_fichier: String,
    pub sha256: String,
    pub taille: i64,
    pub modele: String,
    pub cree_le: String,
}

const COLONNES: &str = "id, objet_type, objet_id, version, nom_fichier, sha256, taille, modele, cree_le";

fn fichier(r: &rusqlite::Row<'_>) -> rusqlite::Result<FichierPiece> {
    Ok(FichierPiece {
        id: r.get(0)?,
        objet_type: r.get(1)?,
        objet_id: r.get(2)?,
        version: r.get(3)?,
        nom_fichier: r.get(4)?,
        sha256: r.get(5)?,
        taille: r.get(6)?,
        modele: r.get(7)?,
        cree_le: r.get(8)?,
    })
}

/// Archive une version du PDF ; une version identique déjà archivée est renvoyée telle quelle.
pub fn stocker(conn: &Connection, t: TypePiece, objet_id: i64, nom: &str, octets: &[u8]) -> Resultat<FichierPiece> {
    let sha = empreinte(octets);
    let existant = conn
        .query_row(
            &format!("SELECT {COLONNES} FROM fichiers_pieces WHERE objet_type = ?1 AND objet_id = ?2 AND sha256 = ?3"),
            params![t.as_str(), objet_id, sha],
            fichier,
        )
        .optional()?;
    if let Some(f) = existant {
        return Ok(f);
    }
    let version: i64 = conn.query_row(
        "SELECT coalesce(max(version), 0) + 1 FROM fichiers_pieces WHERE objet_type = ?1 AND objet_id = ?2",
        params![t.as_str(), objet_id],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO fichiers_pieces (objet_type, objet_id, version, nom_fichier, sha256, taille, contenu, modele)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![t.as_str(), objet_id, version, nom, sha, octets.len() as i64, octets, VERSION_MODELES],
    )?;
    Ok(conn.query_row(&format!("SELECT {COLONNES} FROM fichiers_pieces WHERE id = ?1"), [conn.last_insert_rowid()], fichier)?)
}

/// Le premier PDF archivé d'une pièce : l'original figé (bordereau validé).
pub fn original(conn: &Connection, t: TypePiece, objet_id: i64) -> Resultat<Option<Vec<u8>>> {
    Ok(conn
        .query_row(
            "SELECT contenu FROM fichiers_pieces WHERE objet_type = ?1 AND objet_id = ?2 ORDER BY version LIMIT 1",
            params![t.as_str(), objet_id],
            |r| r.get(0),
        )
        .optional()?)
}

/// Le dernier PDF archivé d'une pièce (relevé de compte : le dernier envoyé), et son nom.
pub fn dernier(conn: &Connection, t: TypePiece, objet_id: i64) -> Resultat<Option<(Vec<u8>, String, String)>> {
    Ok(conn
        .query_row(
            "SELECT contenu, nom_fichier, cree_le FROM fichiers_pieces WHERE objet_type = ?1 AND objet_id = ?2 ORDER BY version DESC LIMIT 1",
            params![t.as_str(), objet_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?)
}

/// Versions archivées d'une pièce, la plus récente d'abord.
#[allow(dead_code)] // onglet « Fichiers » des relances (étape 6C)
pub fn lister(conn: &Connection, t: TypePiece, objet_id: i64) -> Resultat<Vec<FichierPiece>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLONNES} FROM fichiers_pieces WHERE objet_type = ?1 AND objet_id = ?2 ORDER BY version DESC"
    ))?;
    let liste = stmt.query_map(params![t.as_str(), objet_id], fichier)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Le PDF d'une pièce, prêt à afficher ou à enregistrer.
pub struct PdfPiece {
    pub octets: Vec<u8>,
    pub nom: String,
    /// Original archivé qui ne change plus (bordereau validé).
    pub fige: bool,
    pub avertissements: Vec<String>,
    /// Année de la pièce (dossier des documents).
    pub annee: String,
}

/// PDF d'une pièce : l'original archivé s'il est figé, un rendu à jour sinon.
pub fn pdf(conn: &Connection, t: TypePiece, objet_id: i64) -> Resultat<PdfPiece> {
    match t {
        TypePiece::RemiseCheques => crate::reglements::impression::pdf_bordereau(conn, objet_id),
        TypePiece::Recu => crate::reglements::impression::recu(conn, objet_id),
        TypePiece::Relance => crate::relances::lettres::pdf_relance(conn, objet_id),
        TypePiece::Releve => crate::reglements::releves::dernier_envoye(conn, objet_id),
    }
}
