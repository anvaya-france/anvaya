//! Tarifs (Bibliothèque › Référentiel › Listes de tarifs) : listes de prix attribuées aux clients.
//! Les prix par article se saisissent dans les fiches articles (prix particuliers).

use rusqlite::{named_params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::{erreur, texte};
use crate::db::Db;
use crate::error::Resultat;
use crate::tr;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tarif {
    #[serde(default)]
    pub id: Option<i64>,
    pub nom: String,
    pub notes: Option<String>,
    #[serde(default = "vrai")]
    pub actif: bool,
    #[serde(default)]
    pub ordre: i64,
    /// Nombre de clients qui ont ce tarif (lecture seule).
    #[serde(default)]
    pub clients: i64,
    /// Nombre de prix d'articles définis dans ce tarif (lecture seule).
    #[serde(default)]
    pub articles: i64,
}

fn vrai() -> bool {
    true
}

pub fn lister(conn: &Connection) -> Resultat<Vec<Tarif>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.nom, t.notes, t.actif, t.ordre,
                (SELECT count(*) FROM clients c WHERE c.tarif_id = t.id),
                (SELECT count(*) FROM prix_particuliers p WHERE p.tarif_id = t.id)
           FROM tarifs t ORDER BY t.ordre, t.nom",
    )?;
    let liste = stmt
        .query_map([], |r| {
            Ok(Tarif {
                id: r.get(0)?,
                nom: r.get(1)?,
                notes: r.get(2)?,
                actif: r.get(3)?,
                ordre: r.get(4)?,
                clients: r.get(5)?,
                articles: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

pub fn enregistrer(conn: &Connection, saisie: Tarif) -> Resultat<i64> {
    let nom = saisie.nom.trim().to_string();
    if nom.is_empty() {
        return erreur("nom", tr!("Le nom du tarif est obligatoire."));
    }
    let existe: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM tarifs WHERE nom = ?1 COLLATE NOCASE AND id IS NOT ?2)",
        rusqlite::params![nom, saisie.id],
        |r| r.get(0),
    )?;
    if existe {
        return erreur("nom", tr!("Un tarif porte déjà ce nom."));
    }
    let valeurs = named_params! { ":nom": nom, ":notes": texte(saisie.notes), ":actif": saisie.actif };
    match saisie.id {
        Some(id) => {
            let mut avec_id: Vec<(&str, &dyn rusqlite::ToSql)> = valeurs.to_vec();
            avec_id.push((":id", &id));
            if conn.execute("UPDATE tarifs SET nom = :nom, notes = :notes, actif = :actif WHERE id = :id", avec_id.as_slice())? == 0 {
                return erreur("id", tr!("Tarif introuvable."));
            }
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO tarifs (nom, notes, actif, ordre)
                 VALUES (:nom, :notes, :actif, (SELECT coalesce(max(ordre), 0) + 1 FROM tarifs))",
                valeurs,
            )?;
            Ok(conn.last_insert_rowid())
        }
    }
}

pub fn supprimer(conn: &Connection, id: i64) -> Resultat<()> {
    let clients: Option<i64> = conn
        .query_row(
            "SELECT (SELECT count(*) FROM clients WHERE tarif_id = ?1) FROM tarifs WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    match clients {
        None => erreur("id", tr!("Tarif introuvable.")),
        Some(n) if n > 0 => erreur("id", tr!("Ce tarif est attribué à {n} client(s) : désactivez-le plutôt.", n = n)),
        Some(_) => {
            let prix: i64 = conn.query_row("SELECT count(*) FROM prix_particuliers WHERE tarif_id = ?1", [id], |r| r.get(0))?;
            if prix > 0 {
                return erreur("id", tr!("Ce tarif contient {prix} prix d'articles : désactivez-le plutôt.", prix = prix));
            }
            let documents: i64 = conn.query_row("SELECT count(*) FROM documents_vente WHERE tarif_id = ?1", [id], |r| r.get(0))?;
            if documents > 0 {
                return erreur("id", tr!("Ce tarif figure sur {documents} document(s) de vente : désactivez-le plutôt.", documents = documents));
            }
            conn.execute("DELETE FROM tarifs WHERE id = ?1", [id])?;
            Ok(())
        }
    }
}

#[tauri::command]
pub async fn lister_tarifs(db: State<'_, Db>) -> Resultat<Vec<Tarif>> {
    lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_tarif(db: State<'_, Db>, tarif: Tarif) -> Resultat<i64> {
    enregistrer(&*db.connexion()?, tarif)
}

#[tauri::command]
pub async fn supprimer_tarif(db: State<'_, Db>, id: i64) -> Resultat<()> {
    supprimer(&*db.connexion()?, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    #[test]
    fn tarifs_crud() {
        let conn = ouvrir_en_memoire();
        let pro = enregistrer(&conn, Tarif { nom: "Professionnels".into(), actif: true, ..Default::default() }).unwrap();
        assert!(enregistrer(&conn, Tarif { nom: " professionnels ".into(), actif: true, ..Default::default() }).is_err());
        assert!(enregistrer(&conn, Tarif { nom: " ".into(), ..Default::default() }).is_err());
        conn.execute(
            "INSERT INTO clients (code, type, nom, compte_collectif, tarif_id) VALUES ('CLI00001', 'particulier', 'Dupont', '411', ?1)",
            [pro],
        )
        .unwrap();
        assert_eq!(lister(&conn).unwrap()[0].clients, 1);
        assert!(supprimer(&conn, pro).is_err(), "tarif attribué");
        enregistrer(&conn, Tarif { id: Some(pro), nom: "Pros".into(), actif: false, ..Default::default() }).unwrap();
        assert!(!lister(&conn).unwrap()[0].actif);
    }
}
