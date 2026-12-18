//! Préférences de l'application, stockées en JSON dans la base
//! (et donc incluses dans les sauvegardes).

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

use crate::error::{AppError, Resultat};

fn verifier_cle(cle: &str) -> Resultat<()> {
    if cle.is_empty() || cle.len() > 200 {
        return Err(AppError::validation("cle", crate::tr!("Clé de préférence invalide.")));
    }
    Ok(())
}

pub fn lire(conn: &Connection, cle: &str) -> Resultat<Option<Value>> {
    verifier_cle(cle)?;
    let texte: Option<String> = conn
        .query_row("SELECT valeur FROM preferences WHERE cle = ?1", [cle], |r| r.get(0))
        .optional()?;
    Ok(texte.and_then(|t| serde_json::from_str(&t).ok()))
}

pub fn ecrire(conn: &Connection, cle: &str, valeur: &Value) -> Resultat<()> {
    verifier_cle(cle)?;
    conn.execute(
        "INSERT INTO preferences (cle, valeur) VALUES (?1, ?2)
         ON CONFLICT (cle) DO UPDATE SET valeur = excluded.valeur",
        params![cle, valeur.to_string()],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;
    use serde_json::json;

    #[test]
    fn ecrire_relire_remplacer() {
        let conn = ouvrir_en_memoire();
        assert_eq!(lire(&conn, "liste.clients").unwrap(), None);
        ecrire(&conn, "liste.clients", &json!({ "masquees": ["email"] })).unwrap();
        ecrire(&conn, "liste.clients", &json!({ "masquees": ["ville"] })).unwrap();
        assert_eq!(lire(&conn, "liste.clients").unwrap(), Some(json!({ "masquees": ["ville"] })));
        assert!(ecrire(&conn, "", &json!(1)).is_err());
    }
}
