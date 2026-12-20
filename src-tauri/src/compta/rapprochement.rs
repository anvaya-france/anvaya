//! Rapprochement bancaire (étape 10E) : un pointage relie des opérations du relevé aux lignes
//! d'écritures du compte de la banque (512…) qui leur correspondent, même total.
//!
//! - **Automatique** (après chaque import, et sur demande) : une opération et une ligne de même
//!   montant dont l'une cite une référence de l'autre (n° de pièce, de chèque, de facture
//!   affectée ; 45 jours d'écart au plus) ; sinon seules de ce montant à 7 jours près ; sinon une
//!   opération et deux ou trois lignes (ou l'inverse) qui seules font le total à 5 jours près.
//! - **Manuel** : pointer les lignes choisies des deux côtés (même total), dépointer.
//! - **Antérieures** : les écritures d'avant le premier relevé, rapprochées dans l'ancien logiciel.
//! - **Depuis une opération** : « Créer l'écriture » (frais, agios… ; la contrepartie est retenue
//!   pour ce libellé), ou les formulaires d'encaissement et de paiement fournisseur préremplis.
//! - Un pointage dont une ligne a changé (écriture refaite, supprimée) ne tient plus : il est défait.

use std::collections::{BTreeSet, HashMap, HashSet};

use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::model::SaisieEcriture;
use super::model::SaisieLigneEcriture;
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::commun::format;
use crate::i18n::{langue_interface, Langue};
use crate::ventes::repo::aujourd_hui;

/// Une banque et son compte (celui de la banque, sinon le compte par défaut des banques).
#[derive(Debug, Clone)]
pub struct Banque {
    pub id: i64,
    pub nom: String,
    pub compte: String,
    pub journal: String,
}

pub fn banque(conn: &Connection, id: i64) -> Resultat<Banque> {
    let b: Option<(String, Option<String>, Option<String>)> =
        conn.query_row("SELECT nom, compte, journal FROM banques WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
    let Some((nom, compte, journal)) = b else {
        return Err(AppError::validation("banqueId", tr!("Banque introuvable.")));
    };
    let compte = match compte {
        Some(c) => c,
        None => conn
            .query_row("SELECT compte FROM comptes_defaut WHERE cle = 'banque'", [], |r| r.get(0))
            .optional()?
            .ok_or_else(|| AppError::validation("banqueId", tr!("Cette banque n'a pas de compte (Trésorerie › Banque › Banques).")))?,
    };
    let journal = match journal {
        Some(j) => j,
        None => conn.query_row("SELECT journal_banque FROM parametres_comptabilite WHERE id = 1", [], |r| r.get(0))?,
    };
    Ok(Banque { id, nom, compte, journal })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneReleve {
    pub id: i64,
    pub releve_id: i64,
    pub date: String,
    pub date_valeur: Option<String>,
    /// Positif : entrée d'argent.
    pub montant: i64,
    pub libelle: String,
    pub reference: Option<String>,
    pub pointage_id: Option<i64>,
    /// Compte retenu pour ce libellé (« Créer l'écriture »).
    pub contrepartie: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneBanque {
    pub id: i64,
    pub ecriture_id: i64,
    pub date: String,
    pub journal: String,
    pub piece_ref: String,
    pub libelle: String,
    /// Débit moins crédit : positif pour une entrée d'argent.
    pub montant: i64,
    pub origine: String,
    pub pointage_id: Option<i64>,
    pub validee: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pointage {
    pub id: i64,
    pub mode: String,
    pub releve: Vec<LigneReleve>,
    pub ecritures: Vec<LigneBanque>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableauRapprochement {
    pub banque_id: i64,
    pub banque: String,
    pub compte: String,
    /// Opérations non pointées.
    pub releve: Vec<LigneReleve>,
    /// Lignes du compte de la banque non pointées.
    pub ecritures: Vec<LigneBanque>,
    /// Pointages (vue « Pointées »).
    pub pointages: Vec<Pointage>,
    /// Lignes non pointées d'avant le premier relevé.
    pub anterieures: i64,
    pub premier_releve: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleveResume {
    pub id: i64,
    pub format: String,
    pub fichier: String,
    pub date_debut: String,
    pub date_fin: String,
    pub solde_debut: Option<i64>,
    pub solde_fin: Option<i64>,
    pub operations: i64,
    pub pointees: i64,
    pub importe_le: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatRapprochement {
    pub banque_id: i64,
    pub banque: String,
    pub compte: String,
    pub au: String,
    /// Solde de la banque à cette date d'après les relevés (inconnu sans solde : CSV).
    pub solde_releve: Option<i64>,
    pub solde_comptable: i64,
    /// Lignes du compte non pointées à cette date (pas encore passées en banque).
    pub ecritures: Vec<LigneBanque>,
    /// Opérations non pointées à cette date (pas encore en comptabilité).
    pub releve: Vec<LigneReleve>,
    /// Solde comptable corrigé de ce qui n'est pas pointé : égal au solde du relevé si tout va.
    pub solde_rapproche: i64,
    pub ecart: Option<i64>,
}

/// Ce que propose une opération : la contrepartie retenue, les factures citées.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionReleve {
    pub compte: Option<String>,
    pub client_id: Option<i64>,
    pub echeances: Vec<i64>,
    pub fournisseur_id: Option<i64>,
    pub factures: Vec<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieDepuisReleve {
    pub ligne_id: i64,
    pub compte: String,
    #[serde(default)]
    pub libelle: String,
    #[serde(default)]
    pub client_id: Option<i64>,
    #[serde(default)]
    pub fournisseur_id: Option<i64>,
    /// Retenir ce compte pour ce libellé.
    #[serde(default)]
    pub retenir: bool,
}

// ---------------------------------------------------------------------------
// Libellés et références
// ---------------------------------------------------------------------------

const MOIS: [&str; 21] = [
    "JANVIER", "FEVRIER", "MARS", "AVRIL", "MAI", "JUIN", "JUILLET", "AOUT", "SEPTEMBRE", "OCTOBRE", "NOVEMBRE", "DECEMBRE", "JANV", "FEV", "FEVR", "AVR", "JUIL", "SEPT",
    "OCT", "NOV", "DEC",
];

fn sans_accents(c: char) -> char {
    match c {
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'À' | 'Â' => 'A',
        'Ô' => 'O',
        'Û' | 'Ù' => 'U',
        'Î' | 'Ï' => 'I',
        'Ç' => 'C',
        c => c,
    }
}

/// Le motif d'un libellé : ses mots, sans chiffres ni mois (« FRAIS TENUE DE COMPTE NOV 2026 » →
/// « FRAIS TENUE DE COMPTE ») ; la contrepartie retenue s'y attache.
pub fn motif(libelle: &str) -> String {
    let t: String = libelle.to_uppercase().chars().map(sans_accents).collect();
    let mots: Vec<&str> = t.split(|c: char| !c.is_ascii_alphabetic()).filter(|m| m.len() >= 2 && !MOIS.contains(m)).collect();
    let mut m = mots.join(" ");
    m.truncate(60);
    m.trim().to_string()
}

/// Références d'un texte : morceaux avec un chiffre (« FA2026-00012 » → « FA202600012 », un n°
/// de chèque sans ses zéros), assez longs pour ne pas être une date.
fn references(texte: &str) -> HashSet<String> {
    texte
        .split(|c: char| c.is_whitespace() || "/:;,()'\"".contains(c))
        .filter_map(|m| {
            let n: String = m.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_uppercase();
            if !n.chars().any(|c| c.is_ascii_digit()) {
                return None;
            }
            if n.chars().all(|c| c.is_ascii_digit()) {
                let sans = n.trim_start_matches('0');
                (n.len() >= 6 && sans.len() >= 3).then(|| sans.to_string())
            } else {
                (n.len() >= 5).then_some(n)
            }
        })
        .collect()
}

/// Les références d'une écriture : sa pièce, et selon sa source le n° du règlement, du chèque,
/// des factures affectées, du paiement, du virement, de la remise.
fn references_ecriture(conn: &Connection, ecriture: i64) -> Resultat<HashSet<String>> {
    let texte: String = conn.query_row(
        "SELECT e.piece_ref || ' ' || coalesce((CASE
            WHEN e.source LIKE 'reglement:%' THEN (SELECT coalesce(r.reference, '') || ' ' || r.numero || ' ' || coalesce((
                    SELECT group_concat(d.numero, ' ') FROM affectations a JOIN echeances_clients ec ON ec.id = a.echeance_id
                      JOIN documents_vente d ON d.id = ec.document_id WHERE a.reglement_id = r.id), '')
                  FROM reglements_clients r WHERE r.id = CAST(substr(e.source, 11) AS INTEGER))
            WHEN e.source LIKE 'paiement:%' THEN (SELECT coalesce(p.reference, '') || ' ' || p.numero || ' ' || coalesce((
                    SELECT group_concat(coalesce(d.numero_fournisseur, '') || ' ' || coalesce(d.numero, ''), ' ') FROM affectations_fournisseurs a
                      JOIN echeances_fournisseurs ef ON ef.id = a.echeance_id JOIN documents_achat d ON d.id = ef.document_id WHERE a.paiement_id = p.id), '')
                  FROM paiements_fournisseurs p WHERE p.id = CAST(substr(e.source, 10) AS INTEGER))
            WHEN e.source LIKE 'virement:%' THEN (SELECT v.numero FROM virements_sepa v WHERE v.id = CAST(substr(e.source, 10) AS INTEGER))
            WHEN e.source LIKE 'remise:%' THEN (SELECT coalesce(rc.numero, '') || ' ' || coalesce((
                    SELECT group_concat(coalesce(r.reference, ''), ' ') FROM reglements_clients r WHERE r.remise_id = rc.id), '')
                  FROM remises_cheques rc WHERE rc.id = CAST(substr(e.source, 8) AS INTEGER))
          END), '')
           FROM ecritures e WHERE e.id = ?1",
        [ecriture],
        |r| r.get(0),
    )?;
    Ok(references(&texte))
}

fn jours(a: &str, b: &str) -> i64 {
    match (NaiveDate::parse_from_str(a, "%Y-%m-%d"), NaiveDate::parse_from_str(b, "%Y-%m-%d")) {
        (Ok(x), Ok(y)) => (x - y).num_days().abs(),
        _ => i64::MAX,
    }
}

// ---------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------

/// Défait les pointages qui ne tiennent plus (une ligne refaite ou supprimée, totaux différents).
pub fn nettoyer(conn: &Connection) -> Resultat<usize> {
    Ok(conn.execute(
        "DELETE FROM pointages WHERE id IN (
           SELECT p.id FROM pointages p
            WHERE NOT EXISTS (SELECT 1 FROM ecritures_lignes l WHERE l.pointage_id = p.id)
               OR (p.mode <> 'anterieur' AND (
                    NOT EXISTS (SELECT 1 FROM releves_lignes r WHERE r.pointage_id = p.id)
                    OR (SELECT sum(montant) FROM releves_lignes r WHERE r.pointage_id = p.id)
                       <> (SELECT sum(debit - credit) FROM ecritures_lignes l WHERE l.pointage_id = p.id))))",
        [],
    )?)
}

/// Le premier paramètre, et `?2` si la condition en a un.
fn parametres<'a>(premier: &'a dyn rusqlite::ToSql, second: &'a Option<&'a str>) -> Vec<&'a dyn rusqlite::ToSql> {
    let mut p: Vec<&dyn rusqlite::ToSql> = vec![premier];
    if let Some(s) = second {
        p.push(s);
    }
    p
}

fn contreparties(conn: &Connection, banque_id: i64) -> Resultat<HashMap<String, String>> {
    let m = conn
        .prepare("SELECT motif, compte FROM releves_contreparties WHERE banque_id = ?1")?
        .query_map([banque_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(m)
}

fn lignes_releve(conn: &Connection, banque_id: i64, condition: &str, arg: Option<&str>) -> Resultat<Vec<LigneReleve>> {
    let retenues = contreparties(conn, banque_id)?;
    let lignes = conn
        .prepare(&format!(
            "SELECT r.id, r.releve_id, r.date, r.date_valeur, r.montant, r.libelle, r.reference, r.pointage_id FROM releves_lignes r
              WHERE r.banque_id = ?1 AND ({condition}) ORDER BY r.date, r.releve_id, r.ordre"
        ))?
        .query_map(rusqlite::params_from_iter(parametres(&banque_id, &arg)), |r| {
            let libelle: String = r.get(5)?;
            Ok(LigneReleve {
                id: r.get(0)?,
                releve_id: r.get(1)?,
                date: r.get(2)?,
                date_valeur: r.get(3)?,
                montant: r.get(4)?,
                contrepartie: retenues.get(&motif(&libelle)).cloned(),
                libelle,
                reference: r.get(6)?,
                pointage_id: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(lignes)
}

fn lignes_banque(conn: &Connection, compte: &str, condition: &str, arg: Option<&str>) -> Resultat<Vec<LigneBanque>> {
    let lignes = conn
        .prepare(&format!(
            "SELECT l.id, e.id, e.date, e.journal, e.piece_ref, l.libelle, l.debit - l.credit, e.origine, l.pointage_id, e.validee_le IS NOT NULL
               FROM ecritures_lignes l JOIN ecritures e ON e.id = l.ecriture_id
              WHERE l.compte = ?1 AND ({condition}) ORDER BY e.date, e.id, l.ordre"
        ))?
        .query_map(rusqlite::params_from_iter(parametres(&compte, &arg)), |r| {
            Ok(LigneBanque {
                id: r.get(0)?,
                ecriture_id: r.get(1)?,
                date: r.get(2)?,
                journal: r.get(3)?,
                piece_ref: r.get(4)?,
                libelle: r.get(5)?,
                montant: r.get(6)?,
                origine: r.get(7)?,
                pointage_id: r.get(8)?,
                validee: r.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(lignes)
}

fn premier_releve(conn: &Connection, banque_id: i64) -> Resultat<Option<String>> {
    Ok(conn.query_row("SELECT min(date_debut) FROM releves_bancaires WHERE banque_id = ?1", [banque_id], |r| r.get(0))?)
}

/// Page « Rapprochement bancaire » d'une banque : ce qui reste à pointer ; les pointages si demandés.
pub fn tableau(conn: &mut Connection, banque_id: i64, avec_pointages: bool) -> Resultat<TableauRapprochement> {
    super::repo::actualiser(conn)?;
    nettoyer(conn)?;
    let b = banque(conn, banque_id)?;
    let releve = lignes_releve(conn, banque_id, "r.pointage_id IS NULL", None)?; // i18n-ignorer : SQL
    let ecritures = lignes_banque(conn, &b.compte, "l.pointage_id IS NULL", None)?; // i18n-ignorer : SQL
    let premier = premier_releve(conn, banque_id)?;
    let anterieures = premier.as_deref().map_or(0, |p| ecritures.iter().filter(|l| l.date.as_str() < p).count() as i64);
    let mut pointages = Vec::new();
    if avec_pointages {
        let toutes_r = lignes_releve(conn, banque_id, "r.pointage_id IS NOT NULL", None)?; // i18n-ignorer : SQL
        let toutes_e = lignes_banque(conn, &b.compte, "l.pointage_id IS NOT NULL", None)?; // i18n-ignorer : SQL
        let modes: Vec<(i64, String)> = conn
            .prepare("SELECT id, mode FROM pointages WHERE banque_id = ?1 ORDER BY id DESC")?
            .query_map([banque_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (id, mode) in modes {
            pointages.push(Pointage {
                id,
                mode,
                releve: toutes_r.iter().filter(|l| l.pointage_id == Some(id)).cloned().collect(),
                ecritures: toutes_e.iter().filter(|l| l.pointage_id == Some(id)).cloned().collect(),
            });
        }
    }
    Ok(TableauRapprochement { banque_id, banque: b.nom, compte: b.compte, releve, ecritures, pointages, anterieures, premier_releve: premier })
}

pub fn releves(conn: &Connection, banque_id: i64) -> Resultat<Vec<ReleveResume>> {
    let liste = conn
        .prepare(
            "SELECT b.id, b.format, b.fichier, b.date_debut, b.date_fin, b.solde_debut, b.solde_fin,
                    (SELECT count(*) FROM releves_lignes r WHERE r.releve_id = b.id),
                    (SELECT count(*) FROM releves_lignes r WHERE r.releve_id = b.id AND r.pointage_id IS NOT NULL), b.importe_le
               FROM releves_bancaires b WHERE b.banque_id = ?1 ORDER BY b.date_fin DESC, b.id DESC",
        )?
        .query_map([banque_id], |r| {
            Ok(ReleveResume {
                id: r.get(0)?,
                format: r.get(1)?,
                fichier: r.get(2)?,
                date_debut: r.get(3)?,
                date_fin: r.get(4)?,
                solde_debut: r.get(5)?,
                solde_fin: r.get(6)?,
                operations: r.get(7)?,
                pointees: r.get(8)?,
                importe_le: r.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(liste)
}

/// Supprime un relevé importé et ses opérations (leurs pointages sont défaits).
pub fn supprimer_releve(conn: &mut Connection, id: i64) -> Resultat<()> {
    let tx = conn.transaction()?;
    let r: Option<(String, String, String)> =
        tx.query_row("SELECT fichier, date_debut, date_fin FROM releves_bancaires WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
    let Some((fichier, du, au)) = r else {
        return Err(AppError::validation("id", tr!("Relevé introuvable.")));
    };
    tx.execute("DELETE FROM pointages WHERE id IN (SELECT pointage_id FROM releves_lignes WHERE releve_id = ?1 AND pointage_id IS NOT NULL)", [id])?;
    tx.execute("DELETE FROM releves_bancaires WHERE id = ?1", [id])?;
    audit::tracer(&tx, "releve", id, ActionAudit::Suppression, Some(&json!({ "fichier": fichier, "du": du, "au": au })))?;
    tx.commit()?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Pointage
// ---------------------------------------------------------------------------

/// Pointe ensemble des opérations et des lignes du compte de la banque (même total).
fn pointer_dans(tx: &Transaction<'_>, b: &Banque, releve: &[i64], lignes: &[i64], mode: &str) -> Resultat<i64> {
    let mut total_r = 0;
    for id in releve {
        let l: Option<(i64, i64, Option<i64>)> =
            tx.query_row("SELECT banque_id, montant, pointage_id FROM releves_lignes WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
        match l {
            Some((banque, m, None)) if banque == b.id => total_r += m,
            Some((_, _, Some(_))) => return Err(AppError::validation("releve", tr!("Une opération choisie est déjà pointée."))),
            _ => return Err(AppError::validation("releve", tr!("Opération introuvable pour cette banque."))),
        }
    }
    let mut total_e = 0;
    for id in lignes {
        let l: Option<(String, i64, Option<i64>)> =
            tx.query_row("SELECT compte, debit - credit, pointage_id FROM ecritures_lignes WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
        match l {
            Some((compte, m, None)) if compte == b.compte => total_e += m,
            Some((_, _, Some(_))) => return Err(AppError::validation("ecritures", tr!("Une ligne d'écriture choisie est déjà pointée."))),
            _ => return Err(AppError::validation("ecritures", tr!("Ligne d'écriture introuvable sur le compte {compte}.", compte = b.compte))),
        }
    }
    if lignes.is_empty() || (mode != "anterieur" && releve.is_empty()) {
        return Err(AppError::validation("releve", tr!("Choisissez des opérations du relevé et des lignes d'écritures.")));
    }
    if mode != "anterieur" && total_r != total_e {
        return Err(AppError::validation(
            "releve",
            tr!("Les totaux diffèrent : relevé {releve}, écritures {ecritures}.", releve = format::euros(langue_interface(), total_r), ecritures = format::euros(langue_interface(), total_e)),
        ));
    }
    tx.execute("INSERT INTO pointages (banque_id, mode) VALUES (?1, ?2)", params![b.id, mode])?;
    let p = tx.last_insert_rowid();
    for id in releve {
        tx.execute("UPDATE releves_lignes SET pointage_id = ?2 WHERE id = ?1", params![id, p])?;
    }
    for id in lignes {
        tx.execute("UPDATE ecritures_lignes SET pointage_id = ?2 WHERE id = ?1", params![id, p])?;
    }
    Ok(p)
}

pub fn pointer(conn: &mut Connection, banque_id: i64, releve: &[i64], lignes: &[i64]) -> Resultat<i64> {
    nettoyer(conn)?;
    let b = banque(conn, banque_id)?;
    let tx = conn.transaction()?;
    let p = pointer_dans(&tx, &b, releve, lignes, "manuel")?;
    tx.commit()?;
    Ok(p)
}

pub fn depointer(conn: &Connection, pointage_id: i64) -> Resultat<()> {
    if conn.execute("DELETE FROM pointages WHERE id = ?1", [pointage_id])? == 0 {
        return Err(AppError::validation("id", tr!("Pointage introuvable.")));
    }
    Ok(())
}

/// Les écritures d'avant le premier relevé, rapprochées ailleurs : un pointage « antérieur ».
/// Un avertissement si leur solde n'est pas le solde initial du premier relevé.
pub fn pointer_anterieures(conn: &mut Connection, banque_id: i64) -> Resultat<(usize, Option<String>)> {
    nettoyer(conn)?;
    let b = banque(conn, banque_id)?;
    let Some(premier) = premier_releve(conn, banque_id)? else {
        return Err(AppError::validation("banqueId", tr!("Importez d'abord un relevé.")));
    };
    let lignes = lignes_banque(conn, &b.compte, "l.pointage_id IS NULL AND e.date < ?2", Some(&premier))?; // i18n-ignorer : SQL
    if lignes.is_empty() {
        return Ok((0, None));
    }
    let tous: i64 = conn.query_row(
        "SELECT coalesce(sum(l.debit - l.credit), 0) FROM ecritures_lignes l JOIN ecritures e ON e.id = l.ecriture_id WHERE l.compte = ?1 AND e.date < ?2",
        params![b.compte, premier],
        |r| r.get(0),
    )?;
    let initial: Option<i64> = conn
        .query_row("SELECT solde_debut FROM releves_bancaires WHERE banque_id = ?1 AND date_debut = ?2 ORDER BY id LIMIT 1", params![banque_id, premier], |r| r.get(0))
        .optional()?
        .flatten();
    let tx = conn.transaction()?;
    let ids: Vec<i64> = lignes.iter().map(|l| l.id).collect();
    pointer_dans(&tx, &b, &[], &ids, "anterieur")?;
    tx.commit()?;
    let avertissement = initial.filter(|i| *i != tous).map(|i| {
        tr!(
            "Le compte {compte} au {date} ({solde}) n'est pas le solde initial du premier relevé ({initial}) : vérifiez le solde d'ouverture de la banque.",
            compte = b.compte,
            date = format::date(langue_interface(), &premier),
            solde = format::euros(langue_interface(), tous),
            initial = format::euros(langue_interface(), i)
        )
    });
    Ok((ids.len(), avertissement))
}

/// Opération ou ligne candidate au rapprochement automatique.
#[derive(Debug, Clone)]
struct Element {
    id: i64,
    date: String,
    montant: i64,
    /// Opération : son texte ; ligne : l'écriture (ses références se lisent à la demande).
    texte: String,
    ecriture: i64,
}

/// Rapprochement automatique d'une banque ; le nombre de pointages faits.
pub fn automatique(conn: &mut Connection, banque_id: i64) -> Resultat<usize> {
    super::repo::actualiser(conn)?;
    nettoyer(conn)?;
    let b = banque(conn, banque_id)?;
    let releve: Vec<Element> = lignes_releve(conn, banque_id, "r.pointage_id IS NULL", None)? // i18n-ignorer : SQL
        .into_iter()
        .map(|l| Element { id: l.id, date: l.date, montant: l.montant, texte: format!("{} {}", l.libelle, l.reference.unwrap_or_default()), ecriture: 0 })
        .collect();
    let premier = premier_releve(conn, banque_id)?.unwrap_or_default();
    let lignes: Vec<Element> = lignes_banque(conn, &b.compte, "l.pointage_id IS NULL AND e.date >= ?2", Some(&premier))? // i18n-ignorer : SQL
        .into_iter()
        .map(|l| Element { id: l.id, date: l.date, montant: l.montant, texte: String::new(), ecriture: l.ecriture_id })
        .collect();
    let groupes = apparier(conn, &releve, &lignes)?;
    let tx = conn.transaction()?;
    for (r, l) in &groupes {
        pointer_dans(&tx, &b, r, l, "auto")?;
    }
    tx.commit()?;
    Ok(groupes.len())
}

/// Les appariements de l'automatique : (opérations, lignes).
fn apparier(conn: &Connection, releve: &[Element], lignes: &[Element]) -> Resultat<Vec<(Vec<i64>, Vec<i64>)>> {
    let mut refs: HashMap<i64, HashSet<String>> = HashMap::new();
    let mut prises_r: BTreeSet<i64> = BTreeSet::new();
    let mut prises_l: BTreeSet<i64> = BTreeSet::new();
    let mut groupes = Vec::new();

    // 1. Même montant et une référence commune, à 45 jours près.
    for s in releve {
        let jetons = references(&s.texte);
        let mut trouvees = Vec::new();
        for l in lignes.iter().filter(|l| !prises_l.contains(&l.id) && l.montant == s.montant && jours(&l.date, &s.date) <= 45) {
            if let std::collections::hash_map::Entry::Vacant(v) = refs.entry(l.ecriture) {
                v.insert(references_ecriture(conn, l.ecriture)?);
            }
            if !jetons.is_disjoint(&refs[&l.ecriture]) {
                trouvees.push(l.id);
            }
        }
        if trouvees.len() == 1 {
            prises_r.insert(s.id);
            prises_l.insert(trouvees[0]);
            groupes.push((vec![s.id], trouvees));
        }
    }
    // 2. Seules de ce montant à 7 jours près, de part et d'autre.
    for s in releve {
        if prises_r.contains(&s.id) {
            continue;
        }
        let c: Vec<&Element> = lignes.iter().filter(|l| !prises_l.contains(&l.id) && l.montant == s.montant && jours(&l.date, &s.date) <= 7).collect();
        if c.len() != 1 {
            continue;
        }
        let rivales = releve.iter().filter(|x| !prises_r.contains(&x.id) && x.montant == c[0].montant && jours(&x.date, &c[0].date) <= 7).count();
        if rivales == 1 {
            prises_r.insert(s.id);
            prises_l.insert(c[0].id);
            groupes.push((vec![s.id], vec![c[0].id]));
        }
    }
    // 3. Une opération pour deux ou trois lignes (une remise, des prélèvements groupés), ou l'inverse.
    let combinaison = |cible: &Element, candidats: Vec<&Element>| -> Option<Vec<i64>> {
        let c: Vec<&Element> = candidats.into_iter().take(20).collect();
        let mut trouvees: Vec<Vec<i64>> = Vec::new();
        for i in 0..c.len() {
            for j in i + 1..c.len() {
                if c[i].montant + c[j].montant == cible.montant {
                    trouvees.push(vec![c[i].id, c[j].id]);
                }
                for k in j + 1..c.len() {
                    if c[i].montant + c[j].montant + c[k].montant == cible.montant {
                        trouvees.push(vec![c[i].id, c[j].id, c[k].id]);
                    }
                }
            }
        }
        (trouvees.len() == 1).then(|| trouvees.remove(0))
    };
    let meme_sens = |a: i64, b: i64| (a > 0) == (b > 0) && a.abs() < b.abs();
    for s in releve {
        if prises_r.contains(&s.id) {
            continue;
        }
        let c = lignes.iter().filter(|l| !prises_l.contains(&l.id) && meme_sens(l.montant, s.montant) && jours(&l.date, &s.date) <= 5).collect();
        if let Some(ids) = combinaison(s, c) {
            prises_r.insert(s.id);
            prises_l.extend(ids.iter().copied());
            groupes.push((vec![s.id], ids));
        }
    }
    for l in lignes {
        if prises_l.contains(&l.id) {
            continue;
        }
        let c = releve.iter().filter(|s| !prises_r.contains(&s.id) && meme_sens(s.montant, l.montant) && jours(&l.date, &s.date) <= 5).collect();
        if let Some(ids) = combinaison(l, c) {
            prises_l.insert(l.id);
            prises_r.extend(ids.iter().copied());
            groupes.push((ids, vec![l.id]));
        }
    }
    Ok(groupes)
}

/// Pointe une opération seule (après l'enregistrement de son encaissement ou de son paiement) :
/// la ligne de même montant à 10 jours près, la référence départageant ; `true` si pointée.
pub fn pointer_operation(conn: &mut Connection, ligne_id: i64) -> Resultat<bool> {
    super::repo::actualiser(conn)?;
    nettoyer(conn)?;
    let s: Option<(i64, String, i64, String, Option<i64>)> = conn
        .query_row(
            "SELECT banque_id, date, montant, libelle || ' ' || coalesce(reference, ''), pointage_id FROM releves_lignes WHERE id = ?1",
            [ligne_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let Some((banque_id, date, montant, texte, None)) = s else { return Ok(false) };
    let b = banque(conn, banque_id)?;
    let candidates: Vec<LigneBanque> = lignes_banque(conn, &b.compte, "l.pointage_id IS NULL", None)? // i18n-ignorer : SQL
        .into_iter()
        .filter(|l| l.montant == montant && jours(&l.date, &date) <= 10)
        .collect();
    let choisie = match candidates.len() {
        0 => None,
        1 => Some(candidates[0].id),
        _ => {
            let jetons = references(&texte);
            let mut avec = Vec::new();
            for l in &candidates {
                if !jetons.is_disjoint(&references_ecriture(conn, l.ecriture_id)?) {
                    avec.push(l.id);
                }
            }
            (avec.len() == 1).then(|| avec[0])
        }
    };
    let Some(ligne) = choisie else { return Ok(false) };
    let tx = conn.transaction()?;
    pointer_dans(&tx, &b, &[ligne_id], &[ligne], "manuel")?;
    tx.commit()?;
    Ok(true)
}

// ---------------------------------------------------------------------------
// Depuis une opération
// ---------------------------------------------------------------------------

fn normaliser_numero(n: &str) -> String {
    n.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_uppercase()
}

/// Ce que propose une opération : la contrepartie retenue pour son libellé ; les factures (de
/// vente pour une entrée, fournisseur pour une sortie) dont elle cite le numéro.
pub fn suggestion(conn: &Connection, ligne_id: i64) -> Resultat<SuggestionReleve> {
    let (banque_id, montant, libelle, reference): (i64, i64, String, Option<String>) = conn
        .query_row("SELECT banque_id, montant, libelle, reference FROM releves_lignes WHERE id = ?1", [ligne_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .optional()?
        .ok_or_else(|| AppError::validation("ligneId", tr!("Opération introuvable.")))?;
    let mut s = SuggestionReleve {
        compte: conn
            .query_row("SELECT compte FROM releves_contreparties WHERE banque_id = ?1 AND motif = ?2", params![banque_id, motif(&libelle)], |r| r.get(0))
            .optional()?,
        ..Default::default()
    };
    let jetons = references(&format!("{libelle} {}", reference.unwrap_or_default()));
    if montant > 0 {
        let factures: Vec<(i64, i64, String)> = conn
            .prepare("SELECT id, client_id, numero FROM documents_vente WHERE type = 'facture' AND etat = 'emis' AND numero IS NOT NULL")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (id, client, numero) in factures.into_iter().filter(|f| jetons.contains(&normaliser_numero(&f.2))) {
            if s.client_id.is_some_and(|c| c != client) {
                continue;
            }
            s.client_id = Some(client);
            let echeances: Vec<i64> = conn.prepare("SELECT id FROM echeances_clients WHERE document_id = ?1")?.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            s.echeances.extend(echeances);
            let _ = numero;
        }
    } else {
        let factures: Vec<(i64, i64, Option<String>, Option<String>)> = conn
            .prepare("SELECT id, fournisseur_id, numero, numero_fournisseur FROM documents_achat WHERE type = 'facture_fournisseur' AND etat = 'enregistree'")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (id, fournisseur, numero, numero_fournisseur) in factures {
            let cite = [numero, numero_fournisseur].into_iter().flatten().any(|n| jetons.contains(&normaliser_numero(&n)));
            if cite && s.fournisseur_id.is_none_or(|f| f == fournisseur) {
                s.fournisseur_id = Some(fournisseur);
                s.factures.push(id);
            }
        }
    }
    Ok(s)
}

/// Opération lue pour en créer l'écriture : banque, date, montant, libellé, référence, pointage.
type OperationLue = (i64, String, i64, String, Option<String>, Option<i64>);

/// « Créer l'écriture » d'une opération (frais, agios, cotisation…) dans le journal de la banque,
/// pointée avec elle ; la contrepartie est retenue pour ce libellé si demandé.
pub fn creer_ecriture(conn: &mut Connection, s: &SaisieDepuisReleve) -> Resultat<i64> {
    nettoyer(conn)?;
    let ligne: Option<OperationLue> = conn
        .query_row(
            "SELECT banque_id, date, montant, libelle, reference, pointage_id FROM releves_lignes WHERE id = ?1",
            [s.ligne_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()?;
    let Some((banque_id, date, montant, libelle_releve, reference, pointage)) = ligne else {
        return Err(AppError::validation("ligneId", tr!("Opération introuvable.")));
    };
    if pointage.is_some() {
        return Err(AppError::validation("ligneId", tr!("Cette opération est déjà pointée.")));
    }
    let b = banque(conn, banque_id)?;
    let libelle = if s.libelle.trim().is_empty() { libelle_releve.clone() } else { s.libelle.trim().to_string() };
    let saisie = SaisieEcriture {
        journal: b.journal.clone(),
        date: date.clone(),
        piece_ref: reference.filter(|r| !r.trim().is_empty()).unwrap_or_else(|| format!("Relevé {}", format::date(Langue::Fr, &date))), // i18n-ignorer : FEC
        libelle: libelle.clone(),
        lignes: vec![
            SaisieLigneEcriture { compte: b.compte.clone(), debit: montant.max(0), credit: (-montant).max(0), ..Default::default() },
            SaisieLigneEcriture {
                compte: s.compte.trim().to_string(),
                client_id: s.client_id,
                fournisseur_id: s.fournisseur_id,
                debit: (-montant).max(0),
                credit: montant.max(0),
                ..Default::default()
            },
        ],
    };
    let tx = conn.transaction()?;
    let ecriture = super::saisie::creer_depuis_releve(&tx, &saisie)?;
    let ligne_banque: i64 = tx.query_row("SELECT id FROM ecritures_lignes WHERE ecriture_id = ?1 AND compte = ?2 ORDER BY ordre LIMIT 1", params![ecriture, b.compte], |r| r.get(0))?;
    pointer_dans(&tx, &b, &[s.ligne_id], &[ligne_banque], "manuel")?;
    if s.retenir && s.client_id.is_none() && s.fournisseur_id.is_none() {
        let m = motif(&libelle_releve);
        if !m.is_empty() {
            tx.execute(
                "INSERT INTO releves_contreparties (banque_id, motif, compte) VALUES (?1, ?2, ?3)
                 ON CONFLICT (banque_id, motif) DO UPDATE SET compte = excluded.compte",
                params![banque_id, m, s.compte.trim()],
            )?;
        }
    }
    tx.commit()?;
    Ok(ecriture)
}

/// Les opérations non pointées dont le libellé a une contrepartie retenue : leurs écritures
/// (frais du mois…). Le nombre créé et ce qui n'a pas pu l'être.
pub fn creer_ecritures_connues(conn: &mut Connection, banque_id: i64) -> Resultat<(usize, Vec<String>)> {
    nettoyer(conn)?;
    let lignes: Vec<LigneReleve> = lignes_releve(conn, banque_id, "r.pointage_id IS NULL", None)?.into_iter().filter(|l| l.contrepartie.is_some()).collect(); // i18n-ignorer : SQL
    let (mut faites, mut erreurs) = (0, Vec::new());
    for l in lignes {
        let s = SaisieDepuisReleve { ligne_id: l.id, compte: l.contrepartie.clone().unwrap_or_default(), libelle: String::new(), client_id: None, fournisseur_id: None, retenir: false };
        match creer_ecriture(conn, &s) {
            Ok(_) => faites += 1,
            Err(e) => erreurs.push(tr!("{libelle} du {date} : {erreur}", libelle = l.libelle, date = format::date(langue_interface(), &l.date), erreur = e)),
        }
    }
    Ok((faites, erreurs))
}

// ---------------------------------------------------------------------------
// État de rapprochement
// ---------------------------------------------------------------------------

/// État de rapprochement au `au` (par défaut : la fin du dernier relevé).
pub fn etat(conn: &mut Connection, banque_id: i64, au: Option<&str>) -> Resultat<EtatRapprochement> {
    super::repo::actualiser(conn)?;
    nettoyer(conn)?;
    let b = banque(conn, banque_id)?;
    let dernier: Option<String> = conn.query_row("SELECT max(date_fin) FROM releves_bancaires WHERE banque_id = ?1", [banque_id], |r| r.get(0))?;
    let au = au.map(String::from).or(dernier).unwrap_or_else(aujourd_hui);
    // Le solde de la banque : le dernier solde final connu, plus les opérations qui suivent.
    let connu: Option<(String, i64)> = conn
        .query_row(
            "SELECT date_fin, solde_fin FROM releves_bancaires WHERE banque_id = ?1 AND date_fin <= ?2 AND solde_fin IS NOT NULL ORDER BY date_fin DESC, id DESC LIMIT 1",
            params![banque_id, au],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let solde_releve = match connu {
        Some((date, solde)) => {
            let suite: i64 = conn.query_row(
                "SELECT coalesce(sum(montant), 0) FROM releves_lignes WHERE banque_id = ?1 AND date > ?2 AND date <= ?3",
                params![banque_id, date, au],
                |r| r.get(0),
            )?;
            Some(solde + suite)
        }
        None => None,
    };
    let solde_comptable: i64 = conn.query_row(
        "SELECT coalesce(sum(l.debit - l.credit), 0) FROM ecritures_lignes l JOIN ecritures e ON e.id = l.ecriture_id WHERE l.compte = ?1 AND e.date <= ?2",
        params![b.compte, au],
        |r| r.get(0),
    )?;
    let ecritures = lignes_banque(
        conn,
        &b.compte,
        "e.date <= ?2 AND NOT (l.pointage_id IS NOT NULL AND (
            (SELECT mode FROM pointages p WHERE p.id = l.pointage_id) = 'anterieur'
            OR EXISTS (SELECT 1 FROM releves_lignes r WHERE r.pointage_id = l.pointage_id AND r.date <= ?2)))",
        Some(&au),
    )?;
    let releve = lignes_releve(
        conn,
        banque_id,
        "r.date <= ?2 AND NOT (r.pointage_id IS NOT NULL AND EXISTS (
            SELECT 1 FROM ecritures_lignes l JOIN ecritures e ON e.id = l.ecriture_id WHERE l.pointage_id = r.pointage_id AND e.date <= ?2))",
        Some(&au),
    )?;
    let solde_rapproche = solde_comptable - ecritures.iter().map(|l| l.montant).sum::<i64>() + releve.iter().map(|l| l.montant).sum::<i64>();
    Ok(EtatRapprochement {
        banque_id,
        banque: b.nom,
        compte: b.compte,
        ecart: solde_releve.map(|s| s - solde_rapproche),
        au,
        solde_releve,
        solde_comptable,
        ecritures,
        releve,
        solde_rapproche,
    })
}

/// Opérations de relevé pas encore pointées (toutes banques).
pub fn a_pointer(conn: &Connection) -> Resultat<i64> {
    Ok(conn.query_row("SELECT count(*) FROM releves_lignes WHERE pointage_id IS NULL", [], |r| r.get(0))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motifs_et_references() {
        assert_eq!(motif("FRAIS TENUE DE COMPTE NOV 2026"), "FRAIS TENUE DE COMPTE");
        assert_eq!(motif("Cotisation carte Visa 12/2026"), "COTISATION CARTE VISA");
        let r = references("VIR SEPA RECU /DE DUPONT /MOTIF FA2026-00012 CHQ 0001234567 05/12/2026");
        assert!(r.contains("FA202600012") && r.contains("1234567"), "{r:?}");
        assert!(!r.iter().any(|x| x == "2026" || x == "05"), "{r:?}");
    }
}
