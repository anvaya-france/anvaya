//! Remises de chèques en banque (bordereaux). Un bordereau est un brouillon, modifiable et
//! supprimable, jusqu'à sa validation : il reçoit alors son numéro (sans trou), ses chèques la
//! banque, son PDF est archivé, et plus rien ne change (déclencheurs de la migration 0025).

use std::collections::HashSet;

use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::json;

use super::model::{ReglementResume, RemiseDetail, RemiseResume, SaisieRemise};
use crate::commun::audit::{self, ActionAudit};
use crate::commun::numerotation;
use crate::commun::saisie::texte;
use crate::error::{AppError, Resultat};
use crate::impression::pieces::{self, TypePiece};
use crate::parametres::exercices;
use crate::commun::format;
use crate::i18n::langue_interface;
use crate::ventes::repo::aujourd_hui;
use crate::tr;

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

const SELECT: &str = "SELECT rc.id, rc.numero, rc.date, rc.banque_id, b.nom, rc.etat,
        (SELECT count(*) FROM reglements_clients r WHERE r.remise_id = rc.id),
        (SELECT coalesce(sum(r.montant), 0) FROM reglements_clients r WHERE r.remise_id = rc.id),
        rc.valide_le, rc.remarque
   FROM remises_cheques rc JOIN banques b ON b.id = rc.banque_id";

fn resume(r: &rusqlite::Row<'_>) -> rusqlite::Result<RemiseResume> {
    Ok(RemiseResume {
        id: r.get(0)?,
        numero: r.get(1)?,
        date: r.get(2)?,
        banque_id: r.get(3)?,
        banque: r.get(4)?,
        etat: r.get(5)?,
        nombre: r.get(6)?,
        total: r.get(7)?,
        valide_le: r.get(8)?,
    })
}

/// Bordereaux, les plus récents d'abord.
pub fn lister(conn: &Connection) -> Resultat<Vec<RemiseResume>> {
    let mut stmt = conn.prepare(&format!("{SELECT} ORDER BY rc.date DESC, rc.id DESC"))?;
    let liste = stmt.query_map([], resume)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<RemiseDetail> {
    let (resume, remarque) = conn
        .query_row(&format!("{SELECT} WHERE rc.id = ?1"), [id], |r| Ok((resume(r)?, r.get::<_, Option<String>>(9)?)))
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Remise de chèques introuvable.")))?;
    let cheques = super::repo::resumes_ou(conn, "r.remise_id = ?1", id)?;
    let mut avertissements = Vec::new();
    if resume.etat == "brouillon" {
        for c in &cheques {
            if c.deposer_apres_le.as_deref().is_some_and(|d| d > resume.date.as_str()) {
                avertissements.push(tr!(
                    "Le chèque {cheque} de {client} est à remettre après le {date}.",
                    cheque = c.reference.as_deref().unwrap_or(&c.numero),
                    client = c.client_nom,
                    date = format::date(langue_interface(), c.deposer_apres_le.as_deref().unwrap_or_default())
                ));
            }
        }
        let iban: Option<String> = conn.query_row("SELECT iban FROM banques WHERE id = ?1", [resume.banque_id], |r| r.get(0))?;
        if iban.is_none() {
            avertissements.push(tr!("La banque n'a pas d'IBAN : complétez-la dans Trésorerie › Banque › Banques pour l'imprimer sur le bordereau."));
        }
    }
    Ok(RemiseDetail { resume, remarque, cheques, avertissements })
}

/// Chèques reçus qui attendent leur remise en banque (non rejetés, sur aucun bordereau, ou sur
/// le bordereau `remise` en préparation).
pub fn cheques_a_remettre(conn: &Connection, remise: Option<i64>) -> Resultat<Vec<ReglementResume>> {
    super::repo::resumes_ou(
        conn,
        // i18n-ignorer : SQL
        "r.sens = 'encaissement' AND r.moyen = 'cheque' AND r.date_rejet IS NULL AND (r.remise_id IS NULL OR r.remise_id = ?1)",
        remise.unwrap_or(0),
    )
}

/// Contrôle la saisie d'un bordereau ; renvoie la banque et les chèques (sans doublon).
fn controler(conn: &Connection, s: &SaisieRemise, id: Option<i64>) -> Resultat<(i64, Vec<i64>)> {
    let Some(banque) = s.banque_id else { return erreur("banqueId", tr!("Choisissez la banque où les chèques sont remis.")) };
    let active: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM banques WHERE id = ?1 AND actif = 1)", [banque], |r| r.get(0))?;
    if !active {
        return erreur("banqueId", tr!("Banque inconnue ou désactivée."));
    }
    if NaiveDate::parse_from_str(s.date.trim(), "%Y-%m-%d").is_err() {
        return erreur("date", tr!("Date invalide."));
    }
    let mut vus = HashSet::new();
    let cheques: Vec<i64> = s.cheques.iter().copied().filter(|c| vus.insert(*c)).collect();
    if cheques.is_empty() {
        return erreur("cheques", tr!("Choisissez au moins un chèque à remettre."));
    }
    for c in &cheques {
        let ligne: Option<(String, String, String, Option<String>, Option<i64>, Option<String>, Option<String>)> = conn
            .query_row(
                "SELECT r.numero, r.moyen, r.sens, r.date_rejet, r.remise_id, rc.numero, r.deposer_apres_le
                   FROM reglements_clients r LEFT JOIN remises_cheques rc ON rc.id = r.remise_id WHERE r.id = ?1",
                [c],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
            )
            .optional()?;
        let Some((numero, moyen, sens, rejet, remise, remise_numero, apres)) = ligne else {
            return erreur("cheques", tr!("Chèque introuvable."));
        };
        if moyen != "cheque" || sens != "encaissement" {
            return erreur("cheques", tr!("Le règlement {numero} n'est pas un chèque reçu.", numero = numero));
        }
        if rejet.is_some() {
            return erreur("cheques", tr!("Le chèque {numero} a été rejeté.", numero = numero));
        }
        if remise.is_some() && remise != id {
            let message = match remise_numero {
                Some(bordereau) => tr!("Le chèque {numero} est déjà sur le bordereau {bordereau}.", numero = numero, bordereau = bordereau),
                None => tr!("Le chèque {numero} est déjà sur le bordereau en préparation.", numero = numero),
            };
            return erreur("cheques", message);
        }
        if apres.as_deref().is_some_and(|a| a > s.date.trim()) {
            return erreur(
                "cheques",
                tr!("Le chèque {numero} ne se remet pas en banque avant le {date}.", numero = numero, date = format::date(langue_interface(), apres.as_deref().unwrap_or_default())),
            );
        }
    }
    Ok((banque, cheques))
}

fn rattacher(conn: &Connection, id: i64, cheques: &[i64]) -> Resultat<()> {
    conn.execute("UPDATE reglements_clients SET remise_id = NULL WHERE remise_id = ?1", [id])?;
    for c in cheques {
        conn.execute("UPDATE reglements_clients SET remise_id = ?1 WHERE id = ?2", params![id, c])?;
    }
    Ok(())
}

/// Nouveau bordereau, en préparation.
pub fn creer(conn: &mut Connection, s: SaisieRemise) -> Resultat<RemiseDetail> {
    let (banque, cheques) = controler(conn, &s, None)?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO remises_cheques (date, banque_id, remarque) VALUES (?1, ?2, ?3)",
        params![s.date.trim(), banque, texte(s.remarque.clone())],
    )?;
    let id = tx.last_insert_rowid();
    rattacher(&tx, id, &cheques)?;
    audit::tracer(&tx, "remise_cheques", id, ActionAudit::Creation, Some(&json!({ "date": s.date, "cheques": cheques })))?;
    tx.commit()?;
    lire(conn, id)
}

fn brouillon(conn: &Connection, id: i64) -> Resultat<()> {
    let etat: Option<String> = conn.query_row("SELECT etat FROM remises_cheques WHERE id = ?1", [id], |r| r.get(0)).optional()?;
    match etat.as_deref() {
        None => erreur("id", tr!("Remise de chèques introuvable.")),
        Some("brouillon") => Ok(()),
        Some(_) => erreur("id", tr!("Cette remise de chèques est validée : elle ne change plus.")),
    }
}

pub fn modifier(conn: &mut Connection, id: i64, s: SaisieRemise) -> Resultat<RemiseDetail> {
    brouillon(conn, id)?;
    let (banque, cheques) = controler(conn, &s, Some(id))?;
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE remises_cheques SET date = ?1, banque_id = ?2, remarque = ?3 WHERE id = ?4",
        params![s.date.trim(), banque, texte(s.remarque.clone()), id],
    )?;
    rattacher(&tx, id, &cheques)?;
    audit::tracer(&tx, "remise_cheques", id, ActionAudit::Modification, Some(&json!({ "date": s.date, "cheques": cheques })))?;
    tx.commit()?;
    lire(conn, id)
}

/// Supprime un bordereau en préparation : ses chèques attendent de nouveau leur remise.
pub fn supprimer(conn: &mut Connection, id: i64) -> Resultat<()> {
    brouillon(conn, id)?;
    let tx = conn.transaction()?;
    tx.execute("UPDATE reglements_clients SET remise_id = NULL WHERE remise_id = ?1", [id])?;
    tx.execute("DELETE FROM remises_cheques WHERE id = ?1", [id])?;
    audit::tracer(&tx, "remise_cheques", id, ActionAudit::Suppression, None)?;
    tx.commit()?;
    Ok(())
}

/// Valide le bordereau : numéro, banque des chèques, PDF archivé ; plus rien ne change ensuite.
pub fn valider(conn: &mut Connection, id: i64) -> Resultat<RemiseDetail> {
    brouillon(conn, id)?;
    let tx = conn.transaction()?;
    let d = lire(&tx, id)?;
    let date = d.resume.date.clone();
    if date > aujourd_hui() {
        return erreur("date", tr!("Une remise de chèques ne peut pas être datée d'un jour à venir."));
    }
    exercices::verifier_ouvert(&tx, "date", &date)?;
    if d.cheques.is_empty() {
        return erreur("cheques", tr!("Le bordereau ne contient aucun chèque."));
    }
    for c in &d.cheques {
        let reference = c.reference.as_deref();
        if c.date > date {
            let reception = format::date(langue_interface(), &c.date);
            let message = match reference {
                Some(r) => tr!("La remise ne peut pas précéder la réception du chèque n° {reference} ({date}).", reference = r, date = reception),
                None => tr!("La remise ne peut pas précéder la réception du chèque {numero} ({date}).", numero = c.numero, date = reception),
            };
            return erreur("date", message);
        }
        if c.deposer_apres_le.as_deref().is_some_and(|a| a > date.as_str()) {
            let apres = format::date(langue_interface(), c.deposer_apres_le.as_deref().unwrap_or_default());
            let message = match reference {
                Some(r) => tr!("Le chèque n° {reference} ne se remet pas en banque avant le {date}.", reference = r, date = apres),
                None => tr!("Le chèque {numero} ne se remet pas en banque avant le {date}.", numero = c.numero, date = apres),
            };
            return erreur("cheques", message);
        }
    }
    let numero = numerotation::prochain_numero(&tx, "remise_cheques", &date)?;
    // Les chèques reçoivent la banque avant que le bordereau ne soit verrouillé.
    tx.execute("UPDATE reglements_clients SET banque_id = ?1 WHERE remise_id = ?2", params![d.resume.banque_id, id])?;
    tx.execute(
        "UPDATE remises_cheques SET numero = ?1, etat = 'validee', valide_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?2",
        params![numero, id],
    )?;
    let pdf = super::impression::bordereau(&tx, id)?;
    pieces::stocker(&tx, TypePiece::RemiseCheques, id, &pdf.nom, &pdf.octets)?;
    audit::tracer(
        &tx,
        "remise_cheques",
        id,
        ActionAudit::Validation,
        Some(&json!({ "numero": numero, "nombre": d.resume.nombre, "total": d.resume.total })),
    )?;
    tx.commit()?;
    lire(conn, id)
}
