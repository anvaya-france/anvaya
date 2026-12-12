//! Liens entre documents : un devis transformé en commande, une commande en facture…
//! Chaque lien est enregistré une fois, dans les deux sens de lecture.

use rusqlite::{params, Connection, Transaction};
use serde::Serialize;

use crate::error::Resultat;

/// Référence à un document : son type (`"devis"`, `"facture"`…) et son identifiant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RefDocument {
    #[serde(rename = "type")]
    pub type_doc: String,
    pub id: i64,
}

impl RefDocument {
    pub fn new(type_doc: &str, id: i64) -> Self {
        Self {
            type_doc: type_doc.to_string(),
            id,
        }
    }
}

/// Enregistre que `cible` a été créé à partir de `source` (sans effet s'il existe déjà).
pub fn lier(tx: &Transaction<'_>, source: &RefDocument, cible: &RefDocument) -> Resultat<()> {
    tx.execute(
        "INSERT OR IGNORE INTO liens_documents (source_type, source_id, cible_type, cible_id)
         VALUES (?1, ?2, ?3, ?4)",
        params![source.type_doc, source.id, cible.type_doc, cible.id],
    )?;
    Ok(())
}

/// Documents créés à partir de `source`.
pub fn cibles(conn: &Connection, source: &RefDocument) -> Resultat<Vec<RefDocument>> {
    lire(
        conn,
        "SELECT cible_type, cible_id FROM liens_documents
         WHERE source_type = ?1 AND source_id = ?2 ORDER BY id",
        source,
    )
}

/// Documents à partir desquels `cible` a été créé.
pub fn sources(conn: &Connection, cible: &RefDocument) -> Resultat<Vec<RefDocument>> {
    lire(
        conn,
        "SELECT source_type, source_id FROM liens_documents
         WHERE cible_type = ?1 AND cible_id = ?2 ORDER BY id",
        cible,
    )
}

fn lire(conn: &Connection, sql: &str, doc: &RefDocument) -> Resultat<Vec<RefDocument>> {
    let mut stmt = conn.prepare(sql)?;
    let liens = stmt
        .query_map(params![doc.type_doc, doc.id], |r| {
            Ok(RefDocument {
                type_doc: r.get(0)?,
                id: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    #[test]
    fn liens_dans_les_deux_sens() {
        let mut conn = ouvrir_en_memoire();
        let devis = RefDocument::new("devis", 1);
        let commande = RefDocument::new("commande_client", 4);
        let facture = RefDocument::new("facture", 9);

        let tx = conn.transaction().unwrap();
        lier(&tx, &devis, &commande).unwrap();
        lier(&tx, &devis, &facture).unwrap();
        lier(&tx, &commande, &facture).unwrap();
        lier(&tx, &devis, &commande).unwrap(); // doublon ignoré
        tx.commit().unwrap();

        assert_eq!(cibles(&conn, &devis).unwrap(), vec![commande.clone(), facture.clone()]);
        assert_eq!(sources(&conn, &facture).unwrap(), vec![devis.clone(), commande]);
        assert!(cibles(&conn, &facture).unwrap().is_empty());
    }
}
