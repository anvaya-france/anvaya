//! Remboursements au client (chèques d'avoir, virements, espèces) : ce qui lui est rendu de son
//! crédit (avoir non imputé, règlement non affecté). Un remboursement est un règlement du sens
//! « remboursement », affecté aux crédits qu'il solde.

use std::collections::HashMap;

use chrono::NaiveDate;
use rusqlite::{named_params, params, Connection, OptionalExtension};
use serde_json::json;

use super::model::{RemboursementResume, SaisieRemboursement};
use super::statut::nom_client_sql;
use crate::commun::audit::{self, ActionAudit};
use crate::commun::numerotation;
use crate::commun::saisie::texte;
use crate::error::{AppError, Resultat};
use crate::parametres::exercices;
use crate::commun::format;
use crate::i18n::langue_interface;
use crate::ventes::repo::aujourd_hui;
use crate::tr;

/// Moyens d'un remboursement.
pub const MOYENS: [&str; 3] = ["cheque", "virement", "especes"];

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

/// Remboursements, les plus récents d'abord.
pub fn lister(conn: &Connection) -> Resultat<Vec<RemboursementResume>> {
    let sql = format!(
        "SELECT r.id, r.numero, r.date, r.client_id, c.code, {nom}, r.moyen, m.libelle, r.montant, b.nom, r.reference, r.remarque,
                (SELECT group_concat(n, ', ') FROM (
                    SELECT coalesce(av.numero, rg.numero) AS n FROM affectations a
                      LEFT JOIN documents_vente av ON av.id = a.avoir_id
                      LEFT JOIN reglements_clients rg ON rg.id = a.reglement_id
                     WHERE a.remboursement_id = r.id AND a.annulee_le IS NULL ORDER BY a.id))
           FROM reglements_clients r
           JOIN clients c ON c.id = r.client_id
           JOIN moyens_paiement m ON m.code = r.moyen
           LEFT JOIN banques b ON b.id = r.banque_id
          WHERE r.sens = 'remboursement'
          ORDER BY r.date DESC, r.id DESC",
        nom = nom_client_sql("c")
    );
    let mut stmt = conn.prepare(&sql)?;
    let liste = stmt
        .query_map([], |r| {
            let date: String = r.get(2)?;
            let credits: Option<String> = r.get(12)?;
            Ok(RemboursementResume {
                id: r.get(0)?,
                numero: r.get(1)?,
                modifiable: true,
                date,
                client_id: r.get(3)?,
                client_code: r.get(4)?,
                client_nom: r.get(5)?,
                moyen: r.get(6)?,
                moyen_libelle: r.get(7)?,
                montant: r.get(8)?,
                banque: r.get(9)?,
                reference: r.get(10)?,
                remarque: r.get(11)?,
                credits: credits.map(|c| c.split(", ").map(String::from).collect()).unwrap_or_default(),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    // Supprimable tant que son exercice est ouvert.
    Ok(liste
        .into_iter()
        .map(|mut r| {
            r.modifiable = exercices::verifier_ouvert(conn, "date", &r.date).is_ok();
            r
        })
        .collect())
}

/// Rembourse au client tout ou partie de ses crédits libres.
pub fn creer(conn: &mut Connection, s: SaisieRemboursement) -> Resultat<RemboursementResume> {
    let Some(client_id) = s.client_id else { return erreur("clientId", tr!("Choisissez le client.")) };
    let date = s.date.trim().to_string();
    if NaiveDate::parse_from_str(&date, "%Y-%m-%d").is_err() {
        return erreur("date", tr!("Date invalide."));
    }
    if date > aujourd_hui() {
        return erreur("date", tr!("Un remboursement ne peut pas être daté d'un jour à venir."));
    }
    exercices::verifier_ouvert(conn, "date", &date)?;
    if !MOYENS.contains(&s.moyen.as_str()) {
        return erreur("moyen", tr!("Un remboursement se fait par chèque, virement ou espèces."));
    }
    if s.montant <= 0 {
        return erreur("montant", tr!("Le montant doit être positif."));
    }
    let banque_id = if s.moyen == "especes" { None } else { s.banque_id };
    if let Some(b) = banque_id {
        let active: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM banques WHERE id = ?1 AND actif = 1)", [b], |r| r.get(0))?;
        if !active {
            return erreur("banqueId", tr!("Banque inconnue ou désactivée."));
        }
    }
    if s.credits.is_empty() {
        return erreur("credits", tr!("Choisissez le crédit à rembourser (avoir ou règlement non affecté)."));
    }
    // Crédits libres du client, par (type, id).
    let mut libres: HashMap<(String, i64), (i64, Option<String>)> = HashMap::new();
    let mut stmt = conn.prepare("SELECT type, id, libre, numero FROM credits_clients WHERE client_id = ?1 AND libre > 0")?;
    for r in stmt.query_map([client_id], |r| Ok(((r.get::<_, String>(0)?, r.get::<_, i64>(1)?), (r.get::<_, i64>(2)?, r.get(3)?))))? {
        let (cle, v) = r?;
        libres.insert(cle, v);
    }
    drop(stmt);
    let mut total = 0;
    for (i, c) in s.credits.iter().enumerate() {
        if c.montant <= 0 {
            return erreur(&format!("credits.{i}.montant"), tr!("Le montant remboursé doit être positif."));
        }
        match libres.get(&(c.type_credit.clone(), c.id)) {
            Some((libre, _)) if c.montant <= *libre => {}
            Some((libre, numero)) => {
                return erreur(
                    &format!("credits.{i}.montant"),
                    tr!("Le crédit de {numero} est de {montant} au plus.", numero = numero.clone().unwrap_or_default(), montant = format::euros(langue_interface(), *libre)),
                )
            }
            None => return erreur("credits", tr!("Ce crédit n'est pas libre, ou n'est pas à ce client.")),
        }
        total += c.montant;
    }
    if total != s.montant {
        return erreur("montant", tr!("Le montant remboursé doit être celui des crédits choisis ({total}).", total = format::euros(langue_interface(), total)));
    }
    let tx = conn.transaction()?;
    let numero = numerotation::prochain_numero(&tx, "remboursement_client", &date)?;
    tx.execute(
        "INSERT INTO reglements_clients (numero, sens, client_id, date, moyen, montant, banque_id, reference, remarque)
         VALUES (:numero, 'remboursement', :client, :date, :moyen, :montant, :banque, :reference, :remarque)",
        named_params! {
            ":numero": numero, ":client": client_id, ":date": date, ":moyen": s.moyen, ":montant": s.montant,
            ":banque": banque_id, ":reference": texte(s.reference.clone()), ":remarque": texte(s.remarque.clone()),
        },
    )?;
    let id = tx.last_insert_rowid();
    for c in &s.credits {
        let (credit_type, reglement, avoir) = if c.type_credit == "avoir" { ("avoir", None, Some(c.id)) } else { ("reglement", Some(c.id), None) };
        tx.execute(
            "INSERT INTO affectations (credit_type, reglement_id, avoir_id, debit_type, remboursement_id, montant, date)
             VALUES (?1, ?2, ?3, 'remboursement', ?4, ?5, ?6)",
            params![credit_type, reglement, avoir, id, c.montant, date],
        )?;
    }
    audit::tracer(
        &tx,
        "remboursement",
        id,
        ActionAudit::Creation,
        Some(&json!({
            "numero": numero, "date": date, "moyen": s.moyen, "montant": s.montant,
            "credits": s.credits.iter().map(|c| json!({ "type": c.type_credit, "id": c.id, "montant": c.montant })).collect::<Vec<_>>(),
        })),
    )?;
    tx.commit()?;
    lister(conn)?.into_iter().find(|r| r.id == id).ok_or_else(|| AppError::base(tr!("Remboursement introuvable.")))
}

/// Supprime un remboursement (erreur de saisie) : le crédit redevient libre.
pub fn supprimer(conn: &mut Connection, id: i64) -> Resultat<()> {
    let ligne: Option<(String, String)> = conn
        .query_row("SELECT numero, date FROM reglements_clients WHERE id = ?1 AND sens = 'remboursement'", [id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    let Some((numero, date)) = ligne else { return erreur("id", tr!("Remboursement introuvable.")) };
    exercices::verifier_ouvert(conn, "date", &date)?;
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM affectations WHERE remboursement_id = ?1", [id])?;
    tx.execute("DELETE FROM reglements_clients WHERE id = ?1", [id])?;
    audit::tracer(&tx, "remboursement", id, ActionAudit::Suppression, Some(&json!({ "numero": numero, "date": date })))?;
    tx.commit()?;
    Ok(())
}
