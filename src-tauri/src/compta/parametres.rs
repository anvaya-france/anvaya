//! Préférences › Comptabilité : début de la comptabilité dans anvaya, journaux des écritures
//! automatiques, date de verrouillage.

use chrono::{Months, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};

use super::model::{Actualisation, ParametresCompta};
use crate::error::{AppError, Resultat};
use crate::tr;

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

/// « Choisissez un journal de type … », une phrase par type de journal attendu, qui cite le
/// libellé du type affiché à l'écran (LIBELLES_TYPES_JOURNAL), jamais son code.
fn choisir_journal(type_attendu: &str) -> String {
    match type_attendu {
        "ventes" => tr!("Choisissez un journal de type « Ventes »."),
        "achats" => tr!("Choisissez un journal de type « Achats »."),
        "banque" => tr!("Choisissez un journal de type « Banque »."),
        "caisse" => tr!("Choisissez un journal de type « Caisse »."),
        "od" => tr!("Choisissez un journal de type « Opérations diverses »."),
        "an" => tr!("Choisissez un journal de type « À-nouveaux »."),
        autre => tr!("Choisissez un journal de type « {type_journal} ».", type_journal = autre),
    }
}

pub fn lire(conn: &Connection) -> Resultat<ParametresCompta> {
    let debut_fige: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM ecritures WHERE validee_le IS NOT NULL)", [], |r| r.get(0))?;
    Ok(conn.query_row(
        "SELECT debut, date_verrouillage, journal_ventes, journal_achats, journal_banque, journal_caisse, journal_od, journal_ouverture
           FROM parametres_comptabilite WHERE id = 1",
        [],
        |r| {
            Ok(ParametresCompta {
                debut: r.get(0)?,
                date_verrouillage: r.get(1)?,
                journal_ventes: r.get(2)?,
                journal_achats: r.get(3)?,
                journal_banque: r.get(4)?,
                journal_caisse: r.get(5)?,
                journal_od: r.get(6)?,
                journal_ouverture: r.get(7)?,
                debut_fige,
            })
        },
    )?)
}

pub fn enregistrer(conn: &Connection, p: ParametresCompta) -> Resultat<ParametresCompta> {
    let avant = lire(conn)?;
    let debut = p.debut.trim().to_string();
    if NaiveDate::parse_from_str(&debut, "%Y-%m-%d").is_err() {
        return erreur("debut", tr!("Date invalide."));
    }
    if debut != avant.debut && avant.debut_fige {
        return erreur("debut", tr!("Des écritures sont validées : le début de la comptabilité ne change plus."));
    }
    let premier: Option<String> = conn.query_row("SELECT min(date_debut) FROM exercices", [], |r| r.get(0))?;
    if premier.as_deref().is_some_and(|p| debut.as_str() < p) {
        return erreur("debut", tr!("Le début de la comptabilité ne peut pas précéder le premier exercice ({date}).", date = premier.unwrap_or_default()));
    }
    let journaux = [
        ("journalVentes", &p.journal_ventes, "ventes"),
        ("journalAchats", &p.journal_achats, "achats"),
        ("journalBanque", &p.journal_banque, "banque"),
        ("journalCaisse", &p.journal_caisse, "caisse"),
        ("journalOd", &p.journal_od, "od"),
        ("journalOuverture", &p.journal_ouverture, "an"),
    ];
    for (champ, code, type_attendu) in journaux {
        let type_journal: Option<String> =
            conn.query_row("SELECT type FROM journaux WHERE code = ?1 AND actif = 1", [code], |r| r.get(0)).optional()?;
        match type_journal {
            None => return erreur(champ, tr!("Journal inconnu ou désactivé.")),
            Some(t) if t != type_attendu => return erreur(champ, choisir_journal(type_attendu)),
            Some(_) => {}
        }
    }
    conn.execute(
        "UPDATE parametres_comptabilite SET debut = ?1, journal_ventes = ?2, journal_achats = ?3, journal_banque = ?4, journal_caisse = ?5,
                journal_od = ?6, journal_ouverture = ?7 WHERE id = 1",
        params![debut, p.journal_ventes, p.journal_achats, p.journal_banque, p.journal_caisse, p.journal_od, p.journal_ouverture],
    )?;
    lire(conn)
}

fn jour(texte: &str) -> Resultat<NaiveDate> {
    NaiveDate::parse_from_str(texte.get(..10).unwrap_or(texte), "%Y-%m-%d").map_err(|e| AppError::base(tr!("Date « {texte} » : {erreur}", texte = texte, erreur = e)))
}

fn lendemain(texte: &str) -> Resultat<String> {
    Ok(jour(texte)?.succ_opt().unwrap_or(jour(texte)?).format("%Y-%m-%d").to_string())
}

/// Premier jour ouvert à partir de `date` : après la date de verrouillage, hors d'un exercice
/// clôturé. Une pièce d'une période verrouillée s'inscrit au premier jour ouvert (elle garde sa
/// date de pièce).
pub fn date_ouverte(conn: &Connection, verrou: Option<&str>, date: &str) -> Resultat<String> {
    let mut d = date.to_string();
    if let Some(v) = verrou.filter(|v| d.as_str() <= *v) {
        d = lendemain(v)?;
    }
    loop {
        let fin: Option<String> = conn
            .query_row("SELECT date_fin FROM exercices WHERE cloture = 1 AND ?1 BETWEEN date_debut AND date_fin", [&d], |r| r.get(0))
            .optional()?;
        match fin {
            Some(f) => d = lendemain(&f)?,
            None => return Ok(d),
        }
    }
}

/// L'exercice de cette date ; après le dernier, les exercices suivants (douze mois) sont créés.
pub fn exercice_pour(conn: &Connection, date: &str, bilan: &mut Actualisation) -> Resultat<i64> {
    loop {
        let id: Option<i64> = conn
            .query_row("SELECT id FROM exercices WHERE ?1 BETWEEN date_debut AND date_fin ORDER BY date_debut LIMIT 1", [date], |r| r.get(0))
            .optional()?;
        if let Some(id) = id {
            return Ok(id);
        }
        let (premier, dernier): (Option<String>, Option<String>) =
            conn.query_row("SELECT min(date_debut), max(date_fin) FROM exercices", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let (Some(premier), Some(dernier)) = (premier, dernier) else {
            return Err(AppError::base(tr!("Aucun exercice comptable : réglez-le dans Préférences › Exercice.")));
        };
        if date < premier.as_str() || date <= dernier.as_str() {
            return Err(AppError::base(tr!("La date {date} n'appartient à aucun exercice (Préférences › Exercice).", date = date)));
        }
        let debut = jour(&dernier)?.succ_opt().unwrap_or(jour(&dernier)?);
        let fin = debut.checked_add_months(Months::new(12)).and_then(|d| d.pred_opt()).unwrap_or(debut);
        conn.execute("INSERT INTO exercices (date_debut, date_fin) VALUES (?1, ?2)", params![debut.to_string(), fin.to_string()])?;
        bilan.exercices_crees.push(format!("du {} au {}", debut.format("%d/%m/%Y"), fin.format("%d/%m/%Y")));
    }
}
