//! Restauration tracée (docs/conformite.md « Restauration ») : restaurer une sauvegarde plus
//! ancienne écarte les ventes et les règlements enregistrés depuis. C'est permis (panne, base
//! abîmée, changement d'ordinateur), mais :
//! - une sauvegarde d'une autre société est refusée (« Ajouter depuis une sauvegarde » existe) ;
//! - si des pièces seraient écartées, un motif est demandé ;
//! - après la restauration, les pièces écartées sont recopiées (`pieces_ecartees`) depuis la
//!   copie de sécurité prise juste avant, les compteurs de numérotation ne reculent pas, et la
//!   restauration est scellée avec la tête du journal d'avant.

use std::collections::HashSet;
use std::path::Path;

use rusqlite::{params, Connection, OpenFlags};
use serde::Serialize;
use serde_json::json;

use super::{contenus, scellement, temoin};
use crate::error::{AppError, Resultat};
use crate::impression::fichiers::empreinte;
use crate::tr;

/// Une pièce de la base actuelle absente de la sauvegarde.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PieceEcartee {
    /// `facture`, `avoir`, `encaissement`, `remboursement`.
    #[serde(rename = "type")]
    pub type_piece: String,
    pub numero: String,
    pub date: String,
    pub montant: i64,
    #[serde(skip)]
    id: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyseRestauration {
    /// SIREN de la société ouverte et de la sauvegarde (vides : inconnus).
    pub siren_actuel: Option<String>,
    pub siren_sauvegarde: Option<String>,
    pub meme_societe: bool,
    /// Ventes et règlements que la restauration écarterait.
    pub ecartees: Vec<PieceEcartee>,
}

fn siren(conn: &Connection) -> Option<String> {
    let siret: Option<String> = conn.query_row("SELECT siret FROM societe WHERE id = 1", [], |r| r.get(0)).ok().flatten();
    siret.map(|s| s.chars().filter(char::is_ascii_digit).take(9).collect::<String>()).filter(|s| s.len() == 9)
}

fn table_existe(conn: &Connection, nom: &str) -> bool {
    conn.query_row("SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)", [nom], |r| r.get(0)).unwrap_or(false)
}

/// Numéros des ventes émises et des règlements d'une base.
fn numeros(conn: &Connection) -> Resultat<HashSet<(String, String)>> {
    let mut n: HashSet<(String, String)> = conn
        .prepare("SELECT type, numero FROM documents_vente WHERE type IN ('facture', 'avoir') AND etat = 'emis' AND numero IS NOT NULL")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if table_existe(conn, "reglements_clients") {
        let sens = if conn.prepare("SELECT sens FROM reglements_clients LIMIT 0").is_ok() { "sens" } else { "'encaissement'" };
        let reglements: Vec<(String, String)> = conn
            .prepare(&format!("SELECT {sens}, numero FROM reglements_clients"))?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        n.extend(reglements);
    }
    Ok(n)
}

fn ouvrir_lecture(chemin: &Path) -> Resultat<Connection> {
    Connection::open_with_flags(chemin, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| AppError::validation("fichier", tr!("Ce fichier n'est pas une sauvegarde lisible.")))
}

/// Ce que restaurer `sauvegarde` changerait pour la base ouverte.
pub fn analyser(conn: &Connection, sauvegarde: &Path) -> Resultat<AnalyseRestauration> {
    let sauv = ouvrir_lecture(sauvegarde)?;
    let dans_sauvegarde = numeros(&sauv)?;
    let mut ecartees: Vec<PieceEcartee> = conn
        .prepare(
            "SELECT id, type, numero, date, total_ttc FROM documents_vente
              WHERE type IN ('facture', 'avoir') AND etat = 'emis' AND numero IS NOT NULL
             UNION ALL
             SELECT id, sens, numero, date, montant FROM reglements_clients
             ORDER BY 4, 3",
        )?
        .query_map([], |r| Ok(PieceEcartee { id: r.get(0)?, type_piece: r.get(1)?, numero: r.get(2)?, date: r.get(3)?, montant: r.get(4)? }))?
        .collect::<rusqlite::Result<_>>()?;
    ecartees.retain(|p| !dans_sauvegarde.contains(&(p.type_piece.clone(), p.numero.clone())));
    let (actuel, de_la_sauvegarde) = (siren(conn), siren(&sauv));
    let meme_societe = match (&actuel, &de_la_sauvegarde) {
        (Some(a), Some(b)) => a == b,
        _ => true,
    };
    Ok(AnalyseRestauration { siren_actuel: actuel, siren_sauvegarde: de_la_sauvegarde, meme_societe, ecartees })
}

/// Avant de restaurer : refuse une autre société, demande un motif si des pièces seraient écartées.
pub fn autoriser(analyse: &AnalyseRestauration, motif: Option<&str>) -> Resultat<()> {
    if !analyse.meme_societe {
        return Err(AppError::validation(
            "fichier",
            tr!(
                "Cette sauvegarde est celle d'une autre société (SIREN {siren}) : ajoutez-la plutôt comme une nouvelle société (Paramètres › Sociétés).",
                siren = analyse.siren_sauvegarde.clone().unwrap_or_default()
            ),
        ));
    }
    if !analyse.ecartees.is_empty() && motif.is_none_or(|m| m.trim().is_empty()) {
        return Err(AppError::validation(
            "motif",
            tr!(
                "Cette sauvegarde écarterait des ventes ou des règlements enregistrés depuis ({nombre}) : indiquez le motif de la restauration.",
                nombre = analyse.ecartees.len()
            ),
        ));
    }
    Ok(())
}

/// Après la restauration (base restaurée, mise à jour et mise en service) : pièces écartées
/// recopiées, compteurs remis au plus loin, restauration scellée, témoin mis à jour.
pub fn apres(
    conn: &mut Connection,
    analyse: &AnalyseRestauration,
    sauvegarde: &Path,
    copie_avant: &Path,
    motif: Option<&str>,
    chemin_base: Option<&Path>,
) -> Resultat<()> {
    let avant = ouvrir_lecture(copie_avant)?;
    let tete_avant = temoin::tete(&avant)?;
    let nom = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let empreinte_copie = std::fs::read(copie_avant).map(|o| empreinte(&o)).ok();
    let tx = conn.transaction()?;

    // Les compteurs ne reculent pas : un numéro écarté n'est jamais réattribué.
    let compteurs: Vec<(String, Option<String>, i64)> = avant
        .prepare("SELECT cle, periode, prochain FROM sequences")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (cle, periode, prochain) in compteurs {
        let p = periode.clone().unwrap_or_default();
        tx.execute(
            "UPDATE sequences SET periode = ?2, prochain = ?3
              WHERE cle = ?1 AND (coalesce(periode, '') < ?4 OR (coalesce(periode, '') = ?4 AND prochain < ?3))",
            params![cle, periode, prochain, p],
        )?;
    }

    let numeros: Vec<String> = analyse.ecartees.iter().map(|p| p.numero.clone()).collect();
    let scelle = scellement::sceller(
        &tx,
        "restauration",
        None,
        json!({
            "motif": motif.map(str::trim),
            "sauvegarde": nom(sauvegarde),
            "copieAvant": nom(copie_avant),
            "empreinteCopieAvant": empreinte_copie,
            "teteAvant": tete_avant.map(|t| json!({ "numero": t.numero, "empreinte": t.empreinte })),
            "ecartees": analyse.ecartees.len(),
            "numeros": numeros,
        }),
    )?;
    let le: String = tx.query_row("SELECT horodatage FROM journal_scelle WHERE numero = ?1", [scelle], |r| r.get(0))?;
    for p in &analyse.ecartees {
        let contenu = match p.type_piece.as_str() {
            "facture" | "avoir" => contenus::vente(&avant, p.id)?.map(|(_, c)| c),
            _ => contenus::reglement(&avant, p.id)?.map(|(_, c)| c),
        };
        let annulation = match p.type_piece.as_str() {
            "facture" | "avoir" => None,
            _ => contenus::annulation(&avant, p.id)?.map(|(_, c)| c),
        };
        let contenu = json!({ "piece": contenu, "annulation": annulation });
        tx.execute(
            "INSERT INTO pieces_ecartees (restauration_le, scellement, sauvegarde, copie_avant, type, numero, date, montant, contenu)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![le, scelle, nom(sauvegarde), nom(copie_avant), p.type_piece, p.numero, p.date, p.montant, scellement::canonique(&contenu)],
        )?;
    }
    tx.commit()?;
    if let Some(chemin) = chemin_base {
        temoin::noter(conn, chemin)?;
    }
    Ok(())
}

/// Pièces écartées par les restaurations, les plus récentes d'abord.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LignePieceEcartee {
    pub restauration_le: String,
    pub sauvegarde: String,
    pub copie_avant: String,
    #[serde(rename = "type")]
    pub type_piece: String,
    pub numero: String,
    pub date: Option<String>,
    pub montant: Option<i64>,
}

pub fn lister(conn: &Connection) -> Resultat<Vec<LignePieceEcartee>> {
    Ok(conn
        .prepare("SELECT restauration_le, sauvegarde, copie_avant, type, numero, date, montant FROM pieces_ecartees ORDER BY restauration_le DESC, id")?
        .query_map([], |r| {
            Ok(LignePieceEcartee {
                restauration_le: r.get(0)?,
                sauvegarde: r.get(1)?,
                copie_avant: r.get(2)?,
                type_piece: r.get(3)?,
                numero: r.get(4)?,
                date: r.get(5)?,
                montant: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// Une base ajoutée depuis une sauvegarde (nouvelle société) : c'est noté dans son journal.
pub fn noter_ajout(chemin_base: &Path, fichier: &Path, meme_siren_que: Option<&str>) -> Resultat<()> {
    let mut conn = crate::db::connecter(chemin_base)?;
    crate::db::migrer(&mut conn)?;
    scellement::a_l_ouverture(&mut conn)?;
    scellement::sceller(
        &conn,
        "base_ajoutee",
        None,
        json!({ "fichier": fichier.file_name().map(|n| n.to_string_lossy().into_owned()), "memeSirenQue": meme_siren_que }),
    )?;
    Ok(())
}

/// Une société retirée : c'est noté dans son journal avant que son dossier soit mis de côté.
pub fn noter_retrait(chemin_base: &Path) -> Resultat<()> {
    if !chemin_base.is_file() {
        return Ok(());
    }
    let mut conn = crate::db::connecter(chemin_base)?;
    crate::db::migrer(&mut conn)?;
    scellement::sceller(&conn, "retrait", None, json!({ "base": chemin_base.file_name().map(|n| n.to_string_lossy().into_owned()) }))?;
    Ok(())
}
