//! Témoin hors de la base : la tête du journal scellé (numéro, empreinte) est recopiée dans le
//! gestionnaire d'identifiants de Windows et dans un fichier à côté de la base. Une base remplacée
//! à la main par une copie plus ancienne, ou dont la fin du journal a été retirée, est en retard
//! sur son témoin : c'est scellé à l'ouverture (`regression_detectee`).
//!
//! Le témoin est écrit après chaque commande qui a fait avancer le journal (garde de connexion,
//! `db.rs`), donc jamais en avance sur une transaction annulée : il ne peut que retarder, jamais
//! donner une fausse alerte.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::email::coffre;
use crate::error::Resultat;
use crate::impression::fichiers::empreinte;

/// Fichier du témoin, à côté de la base.
pub const FICHIER: &str = "temoin-scellement.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Temoin {
    pub numero: i64,
    pub empreinte: String,
}

fn entree(chemin_base: &Path) -> String {
    format!("temoin#{}", &empreinte(chemin_base.to_string_lossy().as_bytes())[..8])
}

fn fichier(chemin_base: &Path) -> PathBuf {
    chemin_base.parent().map(|d| d.join(FICHIER)).unwrap_or_else(|| PathBuf::from(FICHIER))
}

/// Tête du journal de la base.
pub fn tete(conn: &Connection) -> Resultat<Option<Temoin>> {
    Ok(conn
        .query_row("SELECT numero, empreinte FROM journal_scelle ORDER BY numero DESC LIMIT 1", [], |r| {
            Ok(Temoin { numero: r.get(0)?, empreinte: r.get(1)? })
        })
        .optional()?)
}

/// Le témoin le plus avancé des deux (coffre, fichier) : effacer l'un ne suffit pas.
pub fn lire(chemin_base: &Path) -> Option<Temoin> {
    let du_coffre = coffre::lire(&entree(chemin_base)).ok().flatten().and_then(|t| serde_json::from_str::<Temoin>(&t).ok());
    let du_fichier = fs::read_to_string(fichier(chemin_base)).ok().and_then(|t| serde_json::from_str::<Temoin>(&t).ok());
    match (du_coffre, du_fichier) {
        (Some(a), Some(b)) => Some(if a.numero >= b.numero { a } else { b }),
        (a, b) => a.or(b),
    }
}

/// Recopie la tête du journal dans le témoin (coffre et fichier, écrit d'un coup).
pub fn noter(conn: &Connection, chemin_base: &Path) -> Resultat<Option<i64>> {
    let Some(t) = tete(conn)? else { return Ok(None) };
    let texte = serde_json::to_string(&t).unwrap_or_default();
    if let Err(e) = coffre::ecrire(&entree(chemin_base), &texte) {
        eprintln!("Témoin du journal scellé (coffre) : {e}");
    }
    let chemin = fichier(chemin_base);
    let temporaire = chemin.with_extension("json.tmp");
    if fs::write(&temporaire, &texte).and_then(|_| fs::rename(&temporaire, &chemin)).is_err() {
        eprintln!("Témoin du journal scellé (fichier) non écrit : {}", chemin.display());
    }
    Ok(Some(t.numero))
}

/// À l'ouverture : la base est-elle en retard sur son témoin, ou a-t-elle un autre enregistrement
/// au numéro du témoin ? Si oui, c'est scellé. Le témoin reprend ensuite la tête de la base.
pub fn controler(conn: &Connection, chemin_base: &Path) -> Resultat<bool> {
    let Some(temoin) = lire(chemin_base) else {
        noter(conn, chemin_base)?;
        return Ok(false);
    };
    let tete = tete(conn)?;
    let au_numero: Option<String> =
        conn.query_row("SELECT empreinte FROM journal_scelle WHERE numero = ?1", [temoin.numero], |r| r.get(0)).optional()?;
    let regression = match &au_numero {
        None => true,
        Some(e) => *e != temoin.empreinte,
    };
    if regression {
        super::scellement::sceller(
            conn,
            "regression_detectee",
            None,
            json!({
                "temoin": { "numero": temoin.numero, "empreinte": temoin.empreinte },
                "base": tete.map(|t| json!({ "numero": t.numero, "empreinte": t.empreinte })),
                "enregistrementDifferent": au_numero.is_some(),
            }),
        )?;
    }
    noter(conn, chemin_base)?;
    Ok(regression)
}
