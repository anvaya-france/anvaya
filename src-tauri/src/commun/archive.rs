//! Archivage (suppression logique) et restauration, tracés dans le journal d'audit.
//!
//! Seules les tables listées dans `TableArchivable` sont concernées : aucun nom de
//! table n'est jamais construit à partir d'une saisie. Les documents légaux
//! (factures émises…) ne seront pas archivables : ils se corrigent par avoir.

use rusqlite::{OptionalExtension, Transaction};

use super::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableArchivable {
    Clients,
    Fournisseurs,
    Articles,
}

impl TableArchivable {
    fn table(self) -> &'static str {
        match self {
            Self::Clients => "clients",
            Self::Fournisseurs => "fournisseurs",
            Self::Articles => "articles",
        }
    }

    /// Expression SQL vraie quand l'élément est archivé, et valeur à écrire pour (dés)archiver :
    /// les articles ont un statut (brouillon, actif, archivé), les tiers un indicateur.
    fn colonne(self) -> (&'static str, &'static str, fn(bool) -> rusqlite::types::Value) {
        match self {
            Self::Articles => ("statut = 'archive'", "statut", |a| if a { "archive" } else { "actif" }.to_string().into()),
            Self::Clients | Self::Fournisseurs => ("archive", "archive", |a| i64::from(a).into()),
        }
    }

    /// Nom de l'entité dans le journal d'audit.
    pub fn entite(self) -> &'static str {
        match self {
            Self::Clients => "client",
            Self::Fournisseurs => "fournisseur",
            Self::Articles => "article",
        }
    }
}

pub fn archiver(tx: &Transaction<'_>, table: TableArchivable, id: i64) -> Resultat<()> {
    changer_archive(tx, table, id, true)
}

pub fn restaurer(tx: &Transaction<'_>, table: TableArchivable, id: i64) -> Resultat<()> {
    changer_archive(tx, table, id, false)
}

fn changer_archive(tx: &Transaction<'_>, table: TableArchivable, id: i64, archive: bool) -> Resultat<()> {
    let nom_table = table.table();
    let (est_archive, colonne, valeur) = table.colonne();
    let actuel: Option<bool> = tx
        .query_row(&format!("SELECT {est_archive} FROM {nom_table} WHERE id = ?1"), [id], |r| r.get(0))
        .optional()?;
    match actuel {
        None => Err(AppError::base(crate::tr!("Cet élément n'existe pas ou plus."))),
        Some(a) if a == archive => Ok(()), // déjà dans l'état demandé
        Some(_) => {
            tx.execute(
                &format!(
                    "UPDATE {nom_table}
                        SET {colonne} = ?1, modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
                      WHERE id = ?2"
                ),
                rusqlite::params![valeur(archive), id],
            )?;
            let action = if archive { ActionAudit::Archivage } else { ActionAudit::Restauration };
            audit::tracer(tx, table.entite(), id, action, None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    #[test]
    fn archiver_puis_restaurer() {
        let mut conn = ouvrir_en_memoire();
        conn.execute(
            "INSERT INTO clients (code, type, nom, compte_collectif) VALUES ('CLI00001', 'particulier', 'Dupont', '411')",
            [],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        let archive = |conn: &rusqlite::Connection| -> bool {
            conn.query_row("SELECT archive FROM clients WHERE id = ?1", [id], |r| r.get(0)).unwrap()
        };

        let tx = conn.transaction().unwrap();
        archiver(&tx, TableArchivable::Clients, id).unwrap();
        archiver(&tx, TableArchivable::Clients, id).unwrap(); // sans effet, pas de double trace
        tx.commit().unwrap();
        assert!(archive(&conn));

        let tx = conn.transaction().unwrap();
        restaurer(&tx, TableArchivable::Clients, id).unwrap();
        tx.commit().unwrap();
        assert!(!archive(&conn));

        let actions: Vec<String> = audit::historique(&conn, "client", id)
            .unwrap()
            .into_iter()
            .map(|e| e.action)
            .collect();
        assert_eq!(actions, ["archivage", "restauration"]);

        let tx = conn.transaction().unwrap();
        assert!(archiver(&tx, TableArchivable::Clients, 999).is_err());
    }
}
