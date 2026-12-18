//! Exercices comptables.

use chrono::{Months, NaiveDate};
use rusqlite::{params, Connection, Transaction};
use serde::Serialize;
use tauri::State;

use super::erreur;
use crate::db::Db;
use crate::error::Resultat;
use crate::tr;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exercice {
    pub id: i64,
    pub date_debut: String,
    pub date_fin: String,
    pub cloture: bool,
    pub date_cloture: Option<String>,
}

pub fn lister(conn: &Connection) -> Resultat<Vec<Exercice>> {
    let mut stmt = conn.prepare(
        "SELECT id, date_debut, date_fin, cloture, date_cloture FROM exercices ORDER BY date_debut",
    )?;
    let liste = stmt
        .query_map([], |r| {
            Ok(Exercice {
                id: r.get(0)?,
                date_debut: r.get(1)?,
                date_fin: r.get(2)?,
                cloture: r.get(3)?,
                date_cloture: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Exercice en cours : le plus ancien qui n'est pas clôturé.
pub fn courant(conn: &Connection) -> Resultat<Option<Exercice>> {
    Ok(lister(conn)?.into_iter().find(|e| !e.cloture))
}

/// Refuse une date qui appartient à un exercice clôturé (émission d'une facture, règlement…).
pub fn verifier_ouvert(conn: &Connection, champ: &str, date: &str) -> Resultat<()> {
    let cloture: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM exercices WHERE cloture = 1 AND ?1 BETWEEN date_debut AND date_fin)",
        [date],
        |r| r.get(0),
    )?;
    if cloture {
        return erreur(champ, tr!("Cette date appartient à un exercice clôturé."));
    }
    Ok(())
}

fn date(champ: &str, valeur: &str) -> Resultat<NaiveDate> {
    NaiveDate::parse_from_str(valeur, "%Y-%m-%d").or_else(|_| erreur(champ, tr!("Date invalide.")))
}

/// Modifie les dates d'un exercice ouvert.
/// Le premier exercice peut durer jusqu'à 24 mois, les suivants 12 mois au plus.
pub(crate) fn modifier_dans(tx: &Transaction<'_>, id: i64, debut: &str, fin: &str) -> Resultat<()> {
    let d = date("dateDebut", debut)?;
    let f = date("dateFin", fin)?;
    if f <= d {
        return erreur("dateFin", tr!("La fin de l'exercice doit être postérieure à son début."));
    }
    let exercices = lister(tx)?;
    let Some(actuel) = exercices.iter().find(|e| e.id == id) else {
        return erreur("id", tr!("Exercice introuvable."));
    };
    if actuel.cloture {
        return erreur("id", tr!("Un exercice clôturé ne peut plus être modifié."));
    }
    let valide: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM ecritures WHERE exercice_id = ?1 AND validee_le IS NOT NULL)", [id], |r| r.get(0))?;
    if valide {
        return erreur("id", tr!("Des écritures de cet exercice sont validées : ses dates ne changent plus."));
    }
    let premier = exercices.iter().all(|e| e.id == id || e.date_debut > actuel.date_debut);
    let duree_max = if premier { 24 } else { 12 };
    let limite = d.checked_add_months(Months::new(duree_max)).unwrap_or(d);
    if f >= limite {
        return erreur(
            "dateFin",
            if premier {
                tr!("Le premier exercice ne peut pas dépasser 24 mois.")
            } else {
                tr!("Un exercice ne peut pas dépasser 12 mois.")
            },
        );
    }
    let chevauche = exercices
        .iter()
        .any(|e| e.id != id && e.date_debut.as_str() <= fin && e.date_fin.as_str() >= debut);
    if chevauche {
        return erreur("dateDebut", tr!("Ces dates chevauchent un autre exercice."));
    }
    tx.execute("UPDATE exercices SET date_debut = ?1, date_fin = ?2 WHERE id = ?3", params![debut, fin, id])?;
    Ok(())
}

pub fn modifier(conn: &mut Connection, id: i64, debut: &str, fin: &str) -> Resultat<()> {
    let tx = conn.transaction()?;
    modifier_dans(&tx, id, debut, fin)?;
    tx.commit()?;
    Ok(())
}

#[tauri::command]
pub async fn lister_exercices(db: State<'_, Db>) -> Resultat<Vec<Exercice>> {
    lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn modifier_exercice(db: State<'_, Db>, id: i64, date_debut: String, date_fin: String) -> Resultat<()> {
    modifier(&mut *db.connexion()?, id, &date_debut, &date_fin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    #[test]
    fn exercice_initial_et_regles() {
        let mut conn = ouvrir_en_memoire();
        let e = courant(&conn).unwrap().expect("exercice créé par la migration");
        assert!(e.date_debut.ends_with("-01-01") && e.date_fin.ends_with("-12-31"));

        // Premier exercice : jusqu'à 24 mois
        assert!(modifier(&mut conn, e.id, "2026-07-01", "2027-12-31").is_ok());
        assert!(modifier(&mut conn, e.id, "2026-01-01", "2028-01-01").is_err(), "plus de 24 mois");
        assert!(modifier(&mut conn, e.id, "2026-12-31", "2026-01-01").is_err(), "fin avant début");
        assert!(modifier(&mut conn, e.id, "2026-13-01", "2026-12-31").is_err(), "date invalide");

        // Exercice suivant : 12 mois au plus, sans chevauchement
        conn.execute("INSERT INTO exercices (date_debut, date_fin) VALUES ('2028-01-01', '2028-12-31')", []).unwrap();
        let suivant = conn.last_insert_rowid();
        assert!(modifier(&mut conn, suivant, "2028-01-01", "2029-03-31").is_err(), "plus de 12 mois");
        assert!(modifier(&mut conn, suivant, "2027-12-01", "2028-11-30").is_err(), "chevauchement");
        assert!(modifier(&mut conn, suivant, "2028-01-01", "2028-06-30").is_ok(), "exercice court accepté");

        conn.execute("UPDATE exercices SET cloture = 1 WHERE id = ?1", [e.id]).unwrap();
        assert!(modifier(&mut conn, e.id, "2026-07-01", "2027-06-30").is_err(), "exercice clôturé");
    }
}
