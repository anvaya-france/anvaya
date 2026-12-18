//! Commerciaux (Paramètres › Commerciaux) : suivi des clients, puis des devis
//! et factures (phase 4). Les objectifs de vente viendront avec les statistiques (phase 13).

use rusqlite::{named_params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::{erreur, texte};
use crate::commun::identifiants::email_valide;
use crate::commun::saisie::email;
use crate::db::Db;
use crate::error::Resultat;
use crate::tiers::Civilite;
use crate::tr;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Commercial {
    #[serde(default)]
    pub id: Option<i64>,
    pub civilite: Option<Civilite>,
    pub nom: String,
    pub prenom: Option<String>,
    pub fonction: Option<String>,
    pub telephone: Option<String>,
    pub mobile: Option<String>,
    pub email: Option<String>,
    #[serde(default = "vrai")]
    pub actif: bool,
    /// Nombre de clients suivis (lecture seule).
    #[serde(default)]
    pub clients: i64,
}

fn vrai() -> bool {
    true
}

pub fn lister(conn: &Connection) -> Resultat<Vec<Commercial>> {
    let mut stmt = conn.prepare(
        "SELECT m.id, m.civilite, m.nom, m.prenom, m.fonction, m.telephone, m.mobile, m.email, m.actif,
                (SELECT count(*) FROM clients c WHERE c.commercial_id = m.id)
           FROM commerciaux m ORDER BY m.nom COLLATE NOCASE, m.prenom COLLATE NOCASE",
    )?;
    let liste = stmt
        .query_map([], |r| {
            Ok(Commercial {
                id: r.get(0)?,
                civilite: r.get(1)?,
                nom: r.get(2)?,
                prenom: r.get(3)?,
                fonction: r.get(4)?,
                telephone: r.get(5)?,
                mobile: r.get(6)?,
                email: r.get(7)?,
                actif: r.get(8)?,
                clients: r.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

pub fn enregistrer(conn: &Connection, saisie: Commercial) -> Resultat<i64> {
    let nom = saisie.nom.trim().to_string();
    if nom.is_empty() {
        return erreur("nom", tr!("Le nom est obligatoire."));
    }
    let mail = email(saisie.email);
    if let Some(e) = &mail {
        if !email_valide(e) {
            return erreur("email", tr!("Adresse email invalide."));
        }
    }
    let civilite = saisie.civilite.filter(|c| *c != Civilite::MonsieurEtMadame);
    let valeurs = named_params! {
        ":civilite": civilite,
        ":nom": nom,
        ":prenom": texte(saisie.prenom),
        ":fonction": texte(saisie.fonction),
        ":telephone": texte(saisie.telephone),
        ":mobile": texte(saisie.mobile),
        ":email": mail,
        ":actif": saisie.actif,
    };
    match saisie.id {
        Some(id) => {
            let mut avec_id: Vec<(&str, &dyn rusqlite::ToSql)> = valeurs.to_vec();
            avec_id.push((":id", &id));
            let n = conn.execute(
                "UPDATE commerciaux SET civilite = :civilite, nom = :nom, prenom = :prenom, fonction = :fonction,
                        telephone = :telephone, mobile = :mobile, email = :email, actif = :actif
                  WHERE id = :id",
                avec_id.as_slice(),
            )?;
            if n == 0 {
                return erreur("id", tr!("Commercial introuvable."));
            }
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO commerciaux (civilite, nom, prenom, fonction, telephone, mobile, email, actif)
                 VALUES (:civilite, :nom, :prenom, :fonction, :telephone, :mobile, :email, :actif)",
                valeurs,
            )?;
            Ok(conn.last_insert_rowid())
        }
    }
}

pub fn supprimer(conn: &Connection, id: i64) -> Resultat<()> {
    let clients: Option<i64> = conn
        .query_row(
            "SELECT (SELECT count(*) FROM clients WHERE commercial_id = ?1) FROM commerciaux WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    match clients {
        None => erreur("id", tr!("Commercial introuvable.")),
        Some(n) if n > 0 => erreur("id", tr!("Ce commercial suit {n} client(s) : désactivez-le plutôt.", n = n)),
        Some(_) => {
            let documents: i64 =
                conn.query_row("SELECT count(*) FROM documents_vente WHERE commercial_id = ?1", [id], |r| r.get(0))?;
            if documents > 0 {
                return erreur("id", tr!("Ce commercial figure sur {documents} document(s) de vente : désactivez-le plutôt.", documents = documents));
            }
            conn.execute("DELETE FROM commerciaux WHERE id = ?1", [id])?;
            Ok(())
        }
    }
}

#[tauri::command]
pub async fn lister_commerciaux(db: State<'_, Db>) -> Resultat<Vec<Commercial>> {
    lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_commercial(db: State<'_, Db>, commercial: Commercial) -> Resultat<i64> {
    enregistrer(&*db.connexion()?, commercial)
}

#[tauri::command]
pub async fn supprimer_commercial(db: State<'_, Db>, id: i64) -> Resultat<()> {
    supprimer(&*db.connexion()?, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    #[test]
    fn commerciaux_crud() {
        let conn = ouvrir_en_memoire();
        let morel = Commercial { nom: "Morel".into(), prenom: Some("Julie".into()), actif: true, ..Default::default() };
        assert!(enregistrer(&conn, Commercial { email: Some("julie@".into()), ..morel.clone() }).is_err());
        let id = enregistrer(&conn, Commercial { email: Some(" Julie@Atelier.FR ".into()), ..morel }).unwrap();
        assert_eq!(lister(&conn).unwrap()[0].email.as_deref(), Some("julie@atelier.fr"));
        conn.execute(
            "INSERT INTO clients (code, type, nom, compte_collectif, commercial_id) VALUES ('CLI00001', 'particulier', 'Dupont', '411', ?1)",
            [id],
        )
        .unwrap();
        assert!(supprimer(&conn, id).is_err());
        conn.execute("UPDATE clients SET commercial_id = NULL", []).unwrap();
        supprimer(&conn, id).unwrap();
        assert!(lister(&conn).unwrap().is_empty());
    }
}
