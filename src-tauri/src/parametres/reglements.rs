//! Moyens de paiement, conditions de paiement et calcul des échéances.
//! Règles des échéances : docs/echeances.md (miroir TypeScript : src/app/core/parametres/echeances.ts).

use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{named_params, params, Connection};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::comptes::verifier_compte;
use super::{erreur, texte};
use crate::commun::textes::traduit;
use crate::commun::textes_standard::nom_moyen_paiement;
use crate::db::Db;
use crate::error::Resultat;
use crate::i18n::{self, Langue};
use crate::tr;

/// Délais maximaux entre professionnels (art. L441-10 du Code de commerce).
pub const JOURS_MAX: i64 = 60;
pub const JOURS_MAX_FIN_DE_MOIS: i64 = 45;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoyenPaiement {
    pub code: String,
    pub libelle: String,
    pub compte: Option<String>,
    pub actif: bool,
    pub ordre: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConditionPaiement {
    #[serde(default)]
    pub id: Option<i64>,
    /// Libellé français (champ du formulaire).
    pub libelle: String,
    /// Libellé dans la langue de l'interface (listes, choix) : sa traduction si elle existe.
    /// Ignoré à l'enregistrement.
    #[serde(default)]
    pub libelle_affiche: String,
    pub jours: i64,
    pub fin_de_mois: bool,
    pub jour_du_mois: Option<u32>,
    pub moyen: Option<String>,
    pub actif: bool,
    #[serde(default)]
    pub ordre: i64,
}

// --- Échéances -----------------------------------------------------------------
// Utilisées par les factures et les règlements (phases 4 et 6) ; testées dès maintenant.

#[allow(dead_code)]
fn dernier_jour_du_mois(annee: i32, mois: u32) -> NaiveDate {
    let (a, m) = if mois == 12 { (annee + 1, 1) } else { (annee, mois + 1) };
    NaiveDate::from_ymd_opt(a, m, 1).expect("date valide") - Duration::days(1)
}

/// Jour `jour` du mois, ramené au dernier jour si le mois est plus court.
#[allow(dead_code)]
fn jour_dans_le_mois(annee: i32, mois: u32, jour: u32) -> NaiveDate {
    let dernier = dernier_jour_du_mois(annee, mois);
    NaiveDate::from_ymd_opt(annee, mois, jour.min(dernier.day())).expect("date valide")
}

/// Date d'échéance d'une facture datée `date` (utilisée par les factures, phase 4) :
/// 1. date + `jours` ;
/// 2. puis fin de ce mois si `fin_de_mois` ;
/// 3. ou prochain jour `jour_du_mois` (ramené au dernier jour du mois si besoin).
#[allow(dead_code)]
pub fn date_echeance(date: NaiveDate, jours: i64, fin_de_mois: bool, jour_du_mois: Option<u32>) -> NaiveDate {
    let base = date + Duration::days(jours);
    if fin_de_mois {
        return dernier_jour_du_mois(base.year(), base.month());
    }
    match jour_du_mois {
        Some(jour) => {
            let candidat = jour_dans_le_mois(base.year(), base.month(), jour);
            if candidat >= base {
                candidat
            } else if base.month() == 12 {
                jour_dans_le_mois(base.year() + 1, 1, jour)
            } else {
                jour_dans_le_mois(base.year(), base.month() + 1, jour)
            }
        }
        None => base,
    }
}

// --- Moyens de paiement ------------------------------------------------------------

/// Les moyens de paiement, noms dans `langue` (celle de l'interface).
pub fn lister_moyens(conn: &Connection, langue: Langue) -> Resultat<Vec<MoyenPaiement>> {
    let mut stmt = conn.prepare("SELECT code, libelle, compte, actif, ordre FROM moyens_paiement ORDER BY ordre")?;
    let liste = stmt
        .query_map([], |r| {
            let code: String = r.get(0)?;
            let libelle = nom_moyen_paiement(&code, &r.get::<_, String>(1)?, langue);
            Ok(MoyenPaiement { code, libelle, compte: r.get(2)?, actif: r.get(3)?, ordre: r.get(4)? })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// La liste des moyens est fixe : seuls le compte et l'activation se modifient.
pub fn modifier_moyen(conn: &Connection, code: &str, compte: Option<String>, actif: bool) -> Resultat<()> {
    let compte = texte(compte);
    if let Some(c) = &compte {
        verifier_compte(conn, "compte", c)?;
    }
    if conn.execute("UPDATE moyens_paiement SET compte = ?1, actif = ?2 WHERE code = ?3", params![compte, actif, code])? == 0 {
        return erreur("code", tr!("Moyen de paiement inconnu."));
    }
    Ok(())
}

// --- Conditions de paiement ----------------------------------------------------------

/// Les conditions, libellés affichés dans `langue` (celle de l'interface).
pub fn lister_conditions(conn: &Connection, langue: Langue) -> Resultat<Vec<ConditionPaiement>> {
    let mut stmt = conn.prepare(
        "SELECT id, libelle, jours, fin_de_mois, jour_du_mois, moyen, actif, ordre
           FROM conditions_paiement ORDER BY ordre, id",
    )?;
    let liste = stmt
        .query_map([], |r| {
            Ok(ConditionPaiement {
                id: r.get(0)?,
                libelle: r.get(1)?,
                libelle_affiche: String::new(),
                jours: r.get(2)?,
                fin_de_mois: r.get(3)?,
                jour_du_mois: r.get(4)?,
                moyen: r.get(5)?,
                actif: r.get(6)?,
                ordre: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<ConditionPaiement>>>()?;
    Ok(liste
        .into_iter()
        .map(|c| ConditionPaiement {
            libelle_affiche: traduit(conn, "conditions_paiement", c.id.unwrap_or_default(), "libelle", langue, &c.libelle),
            ..c
        })
        .collect())
}

fn valider_condition(conn: &Connection, c: &ConditionPaiement) -> Resultat<()> {
    if c.libelle.trim().is_empty() {
        return erreur("libelle", tr!("Le libellé est obligatoire."));
    }
    if !(0..=JOURS_MAX).contains(&c.jours) {
        return erreur("jours", tr!("Le délai est de 60 jours au plus (art. L441-10 du Code de commerce)."));
    }
    if c.fin_de_mois && c.jours > JOURS_MAX_FIN_DE_MOIS {
        return erreur("jours", tr!("En fin de mois, le délai est de 45 jours au plus (art. L441-10 du Code de commerce)."));
    }
    if let Some(jour) = c.jour_du_mois {
        if !(1..=31).contains(&jour) {
            return erreur("jourDuMois", tr!("Le jour du mois va de 1 à 31."));
        }
        if c.fin_de_mois {
            return erreur("jourDuMois", tr!("Choisissez « fin de mois » ou un jour du mois, pas les deux."));
        }
        if c.jours > 30 {
            return erreur("jours", tr!("Avec un jour du mois, le délai est de 30 jours au plus (60 jours au total)."));
        }
    }
    if let Some(moyen) = &c.moyen {
        let connu: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM moyens_paiement WHERE code = ?1 AND actif = 1)",
            [moyen],
            |r| r.get(0),
        )?;
        if !connu {
            return erreur("moyen", tr!("Moyen de paiement inconnu ou désactivé."));
        }
    }
    Ok(())
}

/// Crée (sans `id`) ou modifie une condition. Renvoie son identifiant.
pub fn enregistrer_condition(conn: &Connection, c: ConditionPaiement) -> Resultat<i64> {
    valider_condition(conn, &c)?;
    let valeurs = named_params! {
        ":libelle": c.libelle.trim(), ":jours": c.jours, ":fin_de_mois": c.fin_de_mois,
        ":jour_du_mois": c.jour_du_mois, ":moyen": c.moyen, ":actif": c.actif,
    };
    match c.id {
        Some(id) => {
            let mut avec_id: Vec<(&str, &dyn rusqlite::ToSql)> = valeurs.to_vec();
            avec_id.push((":id", &id));
            let n = conn.execute(
                "UPDATE conditions_paiement SET libelle = :libelle, jours = :jours, fin_de_mois = :fin_de_mois,
                        jour_du_mois = :jour_du_mois, moyen = :moyen, actif = :actif
                  WHERE id = :id",
                avec_id.as_slice(),
            )?;
            if n == 0 {
                return erreur("id", tr!("Condition de paiement introuvable."));
            }
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO conditions_paiement (libelle, jours, fin_de_mois, jour_du_mois, moyen, actif, ordre)
                 VALUES (:libelle, :jours, :fin_de_mois, :jour_du_mois, :moyen, :actif,
                         (SELECT coalesce(max(ordre), 0) + 1 FROM conditions_paiement))",
                valeurs,
            )?;
            Ok(conn.last_insert_rowid())
        }
    }
}

/// Supprime une condition qui n'est pas une condition par défaut (sinon : la désactiver).
pub fn supprimer_condition(conn: &Connection, id: i64) -> Resultat<()> {
    let par_defaut: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM parametres_documents WHERE condition_clients = ?1 OR condition_fournisseurs = ?1)",
        [id],
        |r| r.get(0),
    )?;
    if par_defaut {
        return erreur("id", tr!("Cette condition est utilisée par défaut : choisissez-en une autre d'abord."));
    }
    let tiers: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM clients WHERE condition_paiement_id = ?1)
                OR EXISTS (SELECT 1 FROM fournisseurs WHERE condition_paiement_id = ?1)",
        [id],
        |r| r.get(0),
    )?;
    if tiers {
        return erreur("id", tr!("Cette condition est attribuée à des clients ou des fournisseurs : désactivez-la plutôt."));
    }
    let documents: bool =
        conn.query_row("SELECT EXISTS (SELECT 1 FROM documents_vente WHERE condition_paiement_id = ?1)", [id], |r| r.get(0))?;
    if documents {
        return erreur("id", tr!("Cette condition figure sur des documents de vente : désactivez-la plutôt."));
    }
    conn.execute("DELETE FROM conditions_paiement WHERE id = ?1", [id])?;
    Ok(())
}

// --- Commandes -------------------------------------------------------------------

#[tauri::command]
pub async fn lister_moyens_paiement(db: State<'_, Db>) -> Resultat<Vec<MoyenPaiement>> {
    lister_moyens(&*db.connexion()?, i18n::langue_interface())
}

#[tauri::command]
pub async fn modifier_moyen_paiement(db: State<'_, Db>, code: String, compte: Option<String>, actif: bool) -> Resultat<()> {
    modifier_moyen(&*db.connexion()?, &code, compte, actif)
}

#[tauri::command]
pub async fn lister_conditions_paiement(db: State<'_, Db>) -> Resultat<Vec<ConditionPaiement>> {
    lister_conditions(&*db.connexion()?, i18n::langue_interface())
}

#[tauri::command]
pub async fn enregistrer_condition_paiement(db: State<'_, Db>, condition: ConditionPaiement) -> Resultat<i64> {
    enregistrer_condition(&*db.connexion()?, condition)
}

#[tauri::command]
pub async fn supprimer_condition_paiement(db: State<'_, Db>, id: i64) -> Resultat<()> {
    supprimer_condition(&*db.connexion()?, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;
    use serde_json::Value;

    fn condition(jours: i64, fin_de_mois: bool, jour_du_mois: Option<u32>) -> ConditionPaiement {
        ConditionPaiement {
            id: None,
            libelle: "Test".into(),
            libelle_affiche: String::new(),
            jours,
            fin_de_mois,
            jour_du_mois,
            moyen: Some("virement".into()),
            actif: true,
            ordre: 0,
        }
    }

    #[test]
    fn cas_partages_des_echeances() {
        let chemin = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/echeances/cas.json");
        let cas: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(chemin).unwrap()).unwrap();
        assert!(cas.len() >= 10);
        for c in &cas {
            let date = NaiveDate::parse_from_str(c["date"].as_str().unwrap(), "%Y-%m-%d").unwrap();
            let obtenu = date_echeance(
                date,
                c["jours"].as_i64().unwrap(),
                c["finDeMois"].as_bool().unwrap(),
                c["jourDuMois"].as_u64().map(|j| j as u32),
            );
            assert_eq!(obtenu.to_string(), c["attendu"].as_str().unwrap(), "{}", c["description"]);
        }
    }

    #[test]
    fn limites_legales() {
        let conn = ouvrir_en_memoire();
        assert!(enregistrer_condition(&conn, condition(60, false, None)).is_ok());
        assert!(enregistrer_condition(&conn, condition(61, false, None)).is_err());
        assert!(enregistrer_condition(&conn, condition(45, true, None)).is_ok());
        assert!(enregistrer_condition(&conn, condition(50, true, None)).is_err());
        assert!(enregistrer_condition(&conn, condition(30, false, Some(10))).is_ok());
        assert!(enregistrer_condition(&conn, condition(40, false, Some(10))).is_err());
        assert!(enregistrer_condition(&conn, condition(0, true, Some(10))).is_err());
        assert!(enregistrer_condition(&conn, ConditionPaiement { moyen: Some("bitcoin".into()), ..condition(0, false, None) }).is_err());
    }

    #[test]
    fn conditions_et_moyens() {
        let conn = ouvrir_en_memoire();
        assert_eq!(lister_conditions(&conn, Langue::Fr).unwrap().len(), 5);
        let id = enregistrer_condition(&conn, ConditionPaiement { libelle: "Le 10".into(), ..condition(0, false, Some(10)) }).unwrap();
        enregistrer_condition(&conn, ConditionPaiement { id: Some(id), libelle: "Le 15".into(), ..condition(0, false, Some(15)) }).unwrap();
        assert!(lister_conditions(&conn, Langue::Fr).unwrap().iter().any(|c| c.libelle == "Le 15" && c.jour_du_mois == Some(15)));
        supprimer_condition(&conn, id).unwrap();
        assert!(supprimer_condition(&conn, 1).is_err(), "condition par défaut des clients");

        assert_eq!(lister_moyens(&conn, Langue::Fr).unwrap().len(), 6);
        let anglais = lister_moyens(&conn, Langue::EnGb).unwrap();
        assert!(anglais.iter().all(|m| !m.libelle.is_empty()) && !anglais.iter().any(|m| m.libelle == "Virement"), "noms dans la langue de l'interface");
        modifier_moyen(&conn, "especes", Some("53".into()), false).unwrap();
        assert!(modifier_moyen(&conn, "especes", Some("999".into()), true).is_err());
        assert!(modifier_moyen(&conn, "inconnu", None, true).is_err());
    }
}
