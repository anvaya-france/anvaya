//! Remises d'un client sur un article ou une famille d'articles (sous-familles comprises).
//! Saisies dans la fiche client, enregistrées dans la même transaction que le client.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};

use super::familles;
use crate::tr;
use crate::error::{AppError, Resultat};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemiseClient {
    pub article_id: Option<i64>,
    pub famille_id: Option<i64>,
    /// Centièmes de % (10 % → 1000).
    pub remise: i64,
    /// « Code - désignation » ou chemin de la famille (lecture seule).
    #[serde(default, skip_deserializing)]
    pub libelle: Option<String>,
}

fn erreur<T>(champ: String, message: String) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

/// Champs en erreur : `remises.<i>.cible`, `remises.<i>.remise`.
pub fn valider(remises: &[RemiseClient]) -> Resultat<()> {
    let mut vus = HashSet::new();
    for (i, r) in remises.iter().enumerate() {
        if r.article_id.is_some() == r.famille_id.is_some() {
            return erreur(format!("remises.{i}.cible"), tr!("Choisissez un article ou une famille."));
        }
        if !(1..=10_000).contains(&r.remise) {
            return erreur(format!("remises.{i}.remise"), tr!("La remise va de 0,01 à 100 %."));
        }
        if !vus.insert((r.article_id, r.famille_id)) {
            return erreur(format!("remises.{i}.cible"), tr!("Cette remise figure déjà dans la liste."));
        }
    }
    Ok(())
}

/// Remplace les remises d'un client (déjà validées).
pub fn enregistrer(tx: &Transaction<'_>, client_id: i64, remises: &[RemiseClient]) -> Resultat<()> {
    for (i, r) in remises.iter().enumerate() {
        let (table, id) = match (r.article_id, r.famille_id) {
            (Some(a), _) => ("articles", a),
            (_, Some(f)) => ("familles_articles", f),
            _ => continue,
        };
        // Cible du catalogue propre (les familles liées portent les remises à l'étape C5b).
        let existe: bool = tx.query_row(
            &format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE id = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre'))"),
            [id],
            |r| r.get(0),
        )?;
        if !existe {
            return erreur(format!("remises.{i}.cible"), tr!("Cet article ou cette famille n'existe pas."));
        }
    }
    tx.execute("DELETE FROM remises_clients WHERE client_id = ?1", [client_id])?;
    for r in remises {
        tx.execute(
            "INSERT INTO remises_clients (client_id, article_id, famille_id, remise) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![client_id, r.article_id, r.famille_id, r.remise],
        )?;
    }
    Ok(())
}

/// Remises d'un client, dans l'ordre de saisie.
pub fn lire(conn: &Connection, client_id: i64) -> Resultat<Vec<RemiseClient>> {
    let mut stmt = conn.prepare(
        "SELECT r.article_id, r.famille_id, r.remise, a.code || ' - ' || a.designation
           FROM remises_clients r LEFT JOIN articles a ON a.id = r.article_id
          WHERE r.client_id = ?1 ORDER BY r.id",
    )?;
    let mut liste = stmt
        .query_map([client_id], |r| {
            Ok(RemiseClient { article_id: r.get(0)?, famille_id: r.get(1)?, remise: r.get(2)?, libelle: r.get(3)? })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for r in &mut liste {
        if let Some(f) = r.famille_id {
            r.libelle = Some(familles::chemin(conn, f)?);
        }
    }
    Ok(liste)
}

/// Remise d'un client pour un article : celle de l'article, sinon celle de sa famille,
/// sinon celle d'une famille parente ; pour un article d'un catalogue fournisseur, celle de sa
/// famille liée ou d'une de ses parentes (étape C5b). Renvoie la remise et son libellé entier
/// (« Remise client sur l'article », « Remise client sur la famille « X » »).
pub fn remise_pour(conn: &Connection, client_id: i64, article_id: i64) -> Resultat<Option<(i64, String)>> {
    let sur_article: Option<i64> = conn
        .query_row(
            "SELECT remise FROM remises_clients WHERE client_id = ?1 AND article_id = ?2",
            [client_id, article_id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(remise) = sur_article {
        return Ok(Some((remise, tr!("Remise client sur l'article"))));
    }
    let famille: Option<i64> = match super::tarif_fournisseur::famille_liee_de(conn, article_id)? {
        Some(lien) => Some(lien),
        None => conn.query_row("SELECT famille_id FROM articles WHERE id = ?1", [article_id], |r| r.get(0)).optional()?.flatten(),
    };
    for f in familles::chaine(&familles::parents(conn)?, famille) {
        let trouve: Option<(i64, String)> = conn
            .query_row(
                "SELECT r.remise, fa.nom FROM remises_clients r JOIN familles_articles fa ON fa.id = r.famille_id
                  WHERE r.client_id = ?1 AND r.famille_id = ?2",
                [client_id, f],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((remise, nom)) = trouve {
            return Ok(Some((remise, tr!("Remise client sur la famille « {nom} »", nom = nom))));
        }
    }
    Ok(None)
}
