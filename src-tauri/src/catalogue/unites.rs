//! Unités de vente (Bibliothèque › Référentiel › Unités de vente).

use rusqlite::{named_params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::tr;
use crate::commun::saisie::texte;
use crate::db::Db;
use crate::error::{AppError, Resultat};

/// Ce que mesure une unité (prévu pour les quantités calculées à partir de dimensions).
pub const GRANDEURS: &[&str] = &["piece", "longueur", "surface", "volume", "masse", "contenance", "temps", "forfait"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unite {
    #[serde(default)]
    pub id: Option<i64>,
    pub code: String,
    pub libelle: String,
    pub grandeur: String,
    /// Code UN/ECE (recommandation 20) de la facture électronique : C62 (unité), HUR (heure)…
    #[serde(default)]
    pub code_cefact: Option<String>,
    #[serde(default = "vrai")]
    pub actif: bool,
    #[serde(default)]
    pub ordre: i64,
    /// Nombre d'articles dans cette unité (lecture seule).
    #[serde(default)]
    pub articles: i64,
}

fn vrai() -> bool {
    true
}

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

pub fn lister(conn: &Connection) -> Resultat<Vec<Unite>> {
    let mut stmt = conn.prepare(
        "SELECT u.id, u.code, u.libelle, u.grandeur, u.actif, u.ordre,
                (SELECT count(*) FROM articles a WHERE a.unite_id = u.id), u.code_cefact
           FROM unites u ORDER BY u.ordre, u.code",
    )?;
    let liste = stmt
        .query_map([], |r| {
            Ok(Unite {
                id: r.get(0)?,
                code: r.get(1)?,
                libelle: r.get(2)?,
                grandeur: r.get(3)?,
                actif: r.get(4)?,
                ordre: r.get(5)?,
                articles: r.get(6)?,
                code_cefact: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

pub fn enregistrer(conn: &Connection, saisie: Unite) -> Resultat<i64> {
    let code = saisie.code.trim().to_string();
    let Some(libelle) = texte(Some(saisie.libelle)) else {
        return erreur("libelle", tr!("Le libellé est obligatoire."));
    };
    if code.is_empty() {
        return erreur("code", tr!("Le code est obligatoire (ex. m², ml, h)."));
    }
    if !GRANDEURS.contains(&saisie.grandeur.as_str()) {
        return erreur("grandeur", tr!("Grandeur inconnue."));
    }
    let code_cefact = texte(saisie.code_cefact).map(|c| c.to_uppercase());
    if let Some(c) = &code_cefact {
        if !crate::impression::facturx::unite_valide(c) {
            return erreur("codeCefact", tr!("Code d'unité UN/ECE inconnu (ex. C62 unité, HUR heure, MTK mètre carré)."));
        }
    }
    let existe: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM unites WHERE code = ?1 COLLATE NOCASE AND id IS NOT ?2)",
        rusqlite::params![code, saisie.id],
        |r| r.get(0),
    )?;
    if existe {
        return erreur("code", tr!("Une unité porte déjà ce code."));
    }
    let valeurs = named_params! { ":code": code, ":libelle": libelle, ":grandeur": saisie.grandeur, ":actif": saisie.actif, ":code_cefact": code_cefact };
    match saisie.id {
        Some(id) => {
            let mut avec_id: Vec<(&str, &dyn rusqlite::ToSql)> = valeurs.to_vec();
            avec_id.push((":id", &id));
            let n = conn.execute(
                "UPDATE unites SET code = :code, libelle = :libelle, grandeur = :grandeur, actif = :actif, code_cefact = :code_cefact WHERE id = :id",
                avec_id.as_slice(),
            )?;
            if n == 0 {
                return erreur("id", tr!("Unité introuvable."));
            }
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO unites (code, libelle, grandeur, actif, code_cefact, ordre)
                 VALUES (:code, :libelle, :grandeur, :actif, :code_cefact, (SELECT coalesce(max(ordre), 0) + 1 FROM unites))",
                valeurs,
            )?;
            Ok(conn.last_insert_rowid())
        }
    }
}

pub fn supprimer(conn: &Connection, id: i64) -> Resultat<()> {
    let articles: Option<i64> = conn
        .query_row("SELECT (SELECT count(*) FROM articles WHERE unite_id = ?1) FROM unites WHERE id = ?1", [id], |r| r.get(0))
        .optional()?;
    match articles {
        None => erreur("id", tr!("Unité introuvable.")),
        Some(n) if n > 0 => erreur("id", tr!("Cette unité est utilisée par {n} article(s) : désactivez-la plutôt.", n = n)),
        Some(_) => {
            conn.execute("DELETE FROM unites WHERE id = ?1", [id])?;
            Ok(())
        }
    }
}

#[tauri::command]
pub async fn lister_unites(db: State<'_, Db>) -> Resultat<Vec<Unite>> {
    lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_unite(db: State<'_, Db>, unite: Unite) -> Resultat<i64> {
    enregistrer(&*db.connexion()?, unite)
}

#[tauri::command]
pub async fn supprimer_unite(db: State<'_, Db>, id: i64) -> Resultat<()> {
    supprimer(&*db.connexion()?, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    #[test]
    fn unites_initiales_et_regles() {
        let conn = ouvrir_en_memoire();
        let codes: Vec<String> = lister(&conn).unwrap().into_iter().map(|u| u.code).collect();
        assert_eq!(codes, ["u", "paire", "boîte", "lot", "ml", "m²", "m³", "kg", "l", "h", "j", "forfait", "mm", "cm"]);
        let saisie = |code: &str| Unite { code: code.into(), libelle: "Botte".into(), grandeur: "piece".into(), actif: true, ..Default::default() };
        assert!(enregistrer(&conn, saisie("M²")).is_err(), "code en double (sans tenir compte de la casse)");
        assert!(enregistrer(&conn, Unite { grandeur: "vitesse".into(), ..saisie("bt") }).is_err());
        let id = enregistrer(&conn, saisie("bt")).unwrap();
        supprimer(&conn, id).unwrap();
    }

    #[test]
    fn codes_un_ece_des_unites() {
        let conn = ouvrir_en_memoire();
        // Chaque unité livrée a un code reconnu par la facture électronique.
        for u in lister(&conn).unwrap() {
            let code = u.code_cefact.unwrap_or_else(|| panic!("unité {} sans code UN/ECE", u.code));
            assert!(crate::impression::facturx::unite_valide(&code), "{} → {code}", u.code);
        }
        let saisie = |code: Option<&str>| Unite {
            code: "bt".into(),
            libelle: "Botte".into(),
            grandeur: "piece".into(),
            actif: true,
            code_cefact: code.map(Into::into),
            ..Default::default()
        };
        assert!(enregistrer(&conn, saisie(Some("ZZZ"))).is_err());
        let id = enregistrer(&conn, saisie(Some("xbd"))).unwrap();
        assert_eq!(lister(&conn).unwrap().into_iter().find(|u| u.id == Some(id)).unwrap().code_cefact.as_deref(), Some("XBD"));
    }
}
