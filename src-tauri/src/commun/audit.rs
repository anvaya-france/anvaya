//! Journal d'audit : trace des créations, modifications, archivages…
//! Les lignes ne peuvent être ni modifiées ni supprimées (déclencheurs SQL de la migration 0002).

use rusqlite::{params, Connection, Transaction};
use serde::Serialize;
use serde_json::Value;

use crate::error::Resultat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)] // validation, suppression : à partir de la phase 4
pub enum ActionAudit {
    Creation,
    Modification,
    Archivage,
    Restauration,
    Validation,
    Suppression,
}

impl ActionAudit {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Creation => "creation",
            Self::Modification => "modification",
            Self::Archivage => "archivage",
            Self::Restauration => "restauration",
            Self::Validation => "validation",
            Self::Suppression => "suppression",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvenementAudit {
    pub id: i64,
    pub date: String,
    pub action: String,
    pub details: Option<Value>,
}

/// Ajoute une ligne au journal, dans la transaction de l'opération tracée.
pub fn tracer(
    tx: &Transaction<'_>,
    entite: &str,
    entite_id: i64,
    action: ActionAudit,
    details: Option<&Value>,
) -> Resultat<()> {
    tx.execute(
        "INSERT INTO journal_audit (entite, entite_id, action, details, operateur) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![entite, entite_id, action.as_str(), details.map(Value::to_string), crate::conformite::operateur::actuel().nom],
    )?;
    Ok(())
}

/// Champs de premier niveau (noms camelCase) qui diffèrent entre deux états d'un élément,
/// hors champs `ignorer` (libellés calculés, dates de mise à jour…).
pub fn champs_modifies(avant: &Value, apres: &Value, ignorer: &[&str]) -> Vec<String> {
    let vide = serde_json::Map::new();
    let a = avant.as_object().unwrap_or(&vide);
    let b = apres.as_object().unwrap_or(&vide);
    a
        .keys()
        .chain(b.keys().filter(|k| !a.contains_key(*k)))
        .filter(|k| !ignorer.contains(&k.as_str()))
        .filter(|k| a.get(*k) != b.get(*k))
        .cloned()
        .collect()
}

/// Historique d'un élément, du plus ancien au plus récent.
pub fn historique(conn: &Connection, entite: &str, entite_id: i64) -> Resultat<Vec<EvenementAudit>> {
    let mut stmt = conn.prepare(
        "SELECT id, date, action, details FROM journal_audit
         WHERE entite = ?1 AND entite_id = ?2 ORDER BY id",
    )?;
    let evenements = stmt
        .query_map(params![entite, entite_id], |r| {
            let details: Option<String> = r.get(3)?;
            Ok(EvenementAudit {
                id: r.get(0)?,
                date: r.get(1)?,
                action: r.get(2)?,
                details: details.and_then(|d| serde_json::from_str(&d).ok()),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(evenements)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;
    use serde_json::json;

    #[test]
    fn journal_lu_dans_l_ordre_et_inalterable() {
        let mut conn = ouvrir_en_memoire();
        let tx = conn.transaction().unwrap();
        tracer(&tx, "client", 3, ActionAudit::Creation, Some(&json!({ "nom": "Dupont" }))).unwrap();
        tracer(&tx, "client", 3, ActionAudit::Archivage, None).unwrap();
        tracer(&tx, "client", 4, ActionAudit::Creation, None).unwrap();
        tx.commit().unwrap();

        let h = historique(&conn, "client", 3).unwrap();
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].action, "creation");
        assert_eq!(h[0].details, Some(json!({ "nom": "Dupont" })));
        assert_eq!(h[1].action, "archivage");
        assert!(h[0].date.ends_with('Z'));

        assert!(conn.execute("UPDATE journal_audit SET action = 'suppression'", []).is_err());
        assert!(conn.execute("DELETE FROM journal_audit", []).is_err());
    }

    #[test]
    fn champs_modifies_hors_champs_calcules() {
        let avant = json!({ "email": "a@b.fr", "nom": "Roux", "libelles": { "tarif": "A" }, "contacts": [1] });
        let apres = json!({ "email": "c@d.fr", "nom": "Roux", "libelles": { "tarif": "B" }, "contacts": [1, 2], "iban": "FR76" });
        assert_eq!(champs_modifies(&avant, &apres, &["libelles"]), ["contacts", "email", "iban"]);
        assert!(champs_modifies(&avant, &avant, &[]).is_empty());
    }
}
