//! TVA sur les encaissements : une écriture d'OD par mois, datée de son dernier jour, fait passer
//! de 44574 (TVA collectée en attente) à 44571 la TVA des sommes encaissées dans le mois.
//!
//! - Pour chaque facture, ses encaissements (affectations) sont repris dans l'ordre ; ce qui passe
//!   en 44571 est calculé sur le cumul encaissé, au prorata de la part en attente de chaque taux :
//!   une facture entièrement payée a fait passer exactement sa TVA en attente, au centime près.
//! - Un encaissement annulé (règlement rejeté) la remet en attente, à la date du rejet.
//! - Un avoir remboursé au client libère sa TVA en attente dans l'autre sens.
//! - Une facture émise avant le début de la comptabilité dans anvaya n'est pas suivie ici.

use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};
use rusqlite::{params, Connection};

use super::ventes::{groupes_tva, lire};
use super::{prorata, Contexte, Sortie};
use crate::compta::model::{EcritureCalculee, Mouvements, Tiers};
use crate::error::Resultat;

/// Mois (`AAAA-MM`) où des encaissements ont été affectés ou annulés, ou des avoirs remboursés.
pub fn mois_actifs(conn: &Connection) -> Resultat<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT substr(date, 1, 7) FROM affectations
         UNION SELECT substr(annulee_le, 1, 7) FROM affectations WHERE annulee_le IS NOT NULL
         UNION SELECT substr(source, 9) FROM ecritures WHERE source LIKE 'tva_enc:%'
         ORDER BY 1",
    )?;
    let mois = stmt.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
    Ok(mois)
}

fn fin_du_mois(mois: &str) -> Option<String> {
    let premier = NaiveDate::parse_from_str(&format!("{mois}-01"), "%Y-%m-%d").ok()?;
    let (a, m) = if premier.month() == 12 { (premier.year() + 1, 1) } else { (premier.year(), premier.month() + 1) };
    Some(NaiveDate::from_ymd_opt(a, m, 1)?.pred_opt()?.to_string())
}

// i18n-ignorer : FEC
const MOIS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];

/// Part de la TVA en attente qui passe au compte définitif, mouvement par mouvement d'un
/// document : sur le cumul payé (TTC), au prorata de la part en attente de chaque taux ; seuls
/// les mouvements du mois comptent. Une fois tout payé, toute la TVA en attente est passée, au
/// centime près. `groupes` : (compte définitif du taux, TVA en attente) ; `sens` : 1 pour une
/// facture, −1 pour un avoir remboursé.
fn cumuler(
    groupes: &[(String, i64)],
    evenements: &[(String, (i64, i64), i64)],
    ttc: i64,
    (debut, fin): (&str, &str),
    sens: i64,
    par_compte: &mut BTreeMap<String, i64>,
) {
    let mut evenements = evenements.to_vec();
    evenements.sort();
    for (compte, attente) in groupes.iter().filter(|g| g.1 != 0) {
        let (mut cumul, mut passe) = (0i64, 0i64);
        for (date, _, montant) in &evenements {
            cumul += montant;
            let total = prorata(cumul, *attente, ttc);
            if date.as_str() >= debut && date.as_str() <= fin {
                *par_compte.entry(compte.clone()).or_default() += (total - passe) * sens;
            }
            passe = total;
        }
    }
}

/// TVA en attente d'un document de vente par compte de TVA collectée.
fn attente_vente(ctx: &Contexte, groupes: &[super::ventes::GroupeTva]) -> Result<Vec<(String, i64)>, String> {
    groupes.iter().map(|g| Ok((ctx.tva_collectee(g.taux_tva_id)?, g.attente))).collect()
}

pub fn encaissements(conn: &Connection, ctx: &Contexte, mois: &str) -> Sortie {
    let Some(fin) = fin_du_mois(mois) else { return Ok(Ok(Vec::new())) };
    let debut = format!("{mois}-01");
    if fin < ctx.debut {
        return Ok(Ok(Vec::new()));
    }
    let attente = match ctx.defaut("tva_collectee_attente") {
        Ok(c) => c,
        Err(e) => return Ok(Err(e)),
    };
    // TVA à faire passer en 44571, par compte de TVA collectée.
    let mut par_compte: BTreeMap<String, i64> = BTreeMap::new();

    // Factures encaissées (ou dont un encaissement est annulé) dans le mois.
    let factures: Vec<i64> = conn
        .prepare(
            "SELECT DISTINCT e.document_id FROM affectations a JOIN echeances_clients e ON e.id = a.echeance_id
              WHERE a.credit_type = 'reglement' AND a.debit_type = 'echeance'
                AND (a.date BETWEEN ?1 AND ?2 OR a.annulee_le BETWEEN ?1 AND ?2)",
        )?
        .query_map(params![debut, fin], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in factures {
        let Some(d) = lire(conn, id)? else { continue };
        if d.date < ctx.debut || d.total_ttc == 0 {
            continue;
        }
        let groupes = groupes_tva(conn, ctx, &d)?;
        let affectations: Vec<(i64, String, Option<String>, i64)> = conn
            .prepare(
                "SELECT a.id, a.date, a.annulee_le, a.montant FROM affectations a JOIN echeances_clients e ON e.id = a.echeance_id
                  WHERE e.document_id = ?1 AND a.credit_type = 'reglement' AND a.debit_type = 'echeance'",
            )?
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut evenements: Vec<(String, (i64, i64), i64)> = Vec::new();
        for (affectation, date, annulee_le, montant) in affectations {
            // Annulée à sa propre date (répartition corrigée, règlement annulé) : jamais en vigueur.
            if annulee_le.as_deref().is_some_and(|a| a <= date.as_str()) {
                continue;
            }
            if let Some(annule) = annulee_le {
                evenements.push((annule, (affectation, 1), -montant));
            }
            evenements.push((date, (affectation, 0), montant));
        }
        let groupes = match attente_vente(ctx, &groupes) {
            Ok(g) => g,
            Err(m) => return Ok(Err(m)),
        };
        cumuler(&groupes, &evenements, d.total_ttc, (&debut, &fin), 1, &mut par_compte);
    }

    // Avoirs remboursés au client dans le mois : leur TVA en attente revient en 44571… à l'envers.
    let avoirs: Vec<i64> = conn
        .prepare(
            "SELECT DISTINCT a.avoir_id FROM affectations a
              WHERE a.credit_type = 'avoir' AND a.debit_type = 'remboursement'
                AND (a.date BETWEEN ?1 AND ?2 OR a.annulee_le BETWEEN ?1 AND ?2)",
        )?
        .query_map(params![debut, fin], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in avoirs {
        let Some(d) = lire(conn, id)? else { continue };
        if d.date < ctx.debut || d.total_ttc == 0 {
            continue;
        }
        let groupes = groupes_tva(conn, ctx, &d)?;
        let remboursements: Vec<(i64, String, Option<String>, i64)> = conn
            .prepare("SELECT id, date, annulee_le, montant FROM affectations WHERE avoir_id = ?1 AND credit_type = 'avoir' AND debit_type = 'remboursement'")?
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut evenements: Vec<(String, (i64, i64), i64)> = Vec::new();
        for (affectation, date, annulee_le, montant) in remboursements {
            if annulee_le.as_deref().is_some_and(|a| a <= date.as_str()) {
                continue;
            }
            if let Some(annule) = annulee_le {
                evenements.push((annule, (affectation, 1), -montant));
            }
            evenements.push((date, (affectation, 0), montant));
        }
        let groupes = match attente_vente(ctx, &groupes) {
            Ok(g) => g,
            Err(m) => return Ok(Err(m)),
        };
        cumuler(&groupes, &evenements, d.total_ttc, (&debut, &fin), -1, &mut par_compte);
    }

    let nom_mois = NaiveDate::parse_from_str(&debut, "%Y-%m-%d").map(|d| format!("{} {}", MOIS[d.month0() as usize], d.year())).unwrap_or_default();
    let libelle = format!("TVA sur encaissements de {nom_mois}"); // i18n-ignorer : FEC
    let mut m = Mouvements::default();
    for (compte, montant) in &par_compte {
        m.debit(&attente, Tiers::AUCUN, None, &libelle, *montant);
        m.credit(compte, Tiers::AUCUN, None, &libelle, *montant);
    }
    if m.est_vide() {
        return Ok(Ok(Vec::new()));
    }
    Ok(Ok(vec![EcritureCalculee {
        cle: format!("tva_enc:{mois}"),
        journal: ctx.journal_od.clone(),
        date: fin,
        piece_ref: format!("TVA-ENC-{mois}"),
        libelle,
        lignes: m.en_lignes(),
    }]))
}

/// Mois où des paiements fournisseurs ont été affectés (ou des avoirs fournisseurs remboursés).
pub fn mois_actifs_decaissements(conn: &Connection) -> Resultat<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT substr(date, 1, 7) FROM affectations_fournisseurs
         UNION SELECT substr(source, 9) FROM ecritures WHERE source LIKE 'tva_dec:%'
         ORDER BY 1",
    )?;
    let mois = stmt.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
    Ok(mois)
}

/// TVA sur les décaissements : une écriture d'OD par mois fait passer de 44564 (TVA déductible
/// en attente) à 44566 la TVA des services payés dans le mois ; un avoir fournisseur remboursé
/// la remet en attente.
pub fn decaissements(conn: &Connection, ctx: &Contexte, mois: &str) -> Sortie {
    use super::achats;
    let Some(fin) = fin_du_mois(mois) else { return Ok(Ok(Vec::new())) };
    let debut = format!("{mois}-01");
    if fin < ctx.debut {
        return Ok(Ok(Vec::new()));
    }
    let attente = match ctx.defaut("tva_deductible_attente") {
        Ok(c) => c,
        Err(e) => return Ok(Err(e)),
    };
    let mut par_compte: BTreeMap<String, i64> = BTreeMap::new();
    let documents: Vec<(i64, bool)> = conn
        .prepare(
            "SELECT DISTINCT e.document_id, 0 FROM affectations_fournisseurs a JOIN echeances_fournisseurs e ON e.id = a.echeance_id
              WHERE a.credit_type = 'paiement' AND a.debit_type = 'echeance' AND a.date BETWEEN ?1 AND ?2
             UNION
             SELECT DISTINCT a.avoir_id, 1 FROM affectations_fournisseurs a
              WHERE a.credit_type = 'avoir' AND a.debit_type = 'remboursement' AND a.date BETWEEN ?1 AND ?2",
        )?
        .query_map(params![debut, fin], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, avoir) in documents {
        let Some(d) = achats::lire(conn, id)? else { continue };
        if d.date < ctx.debut || d.total_ttc == 0 {
            continue;
        }
        let mut groupes = Vec::new();
        for g in achats::groupes_tva(conn, &d)? {
            match ctx.tva_deductible(g.taux_tva_id) {
                Ok(c) => groupes.push((c, g.attente)),
                Err(m) => return Ok(Err(m)),
            }
        }
        let sql = if avoir {
            "SELECT date, id, montant FROM affectations_fournisseurs WHERE avoir_id = ?1 AND credit_type = 'avoir' AND debit_type = 'remboursement'"
        } else {
            "SELECT a.date, a.id, a.montant FROM affectations_fournisseurs a JOIN echeances_fournisseurs e ON e.id = a.echeance_id
              WHERE e.document_id = ?1 AND a.credit_type = 'paiement' AND a.debit_type = 'echeance'"
        };
        let evenements: Vec<(String, (i64, i64), i64)> = conn
            .prepare(sql)?
            .query_map([id], |r| Ok((r.get(0)?, (r.get(1)?, 0), r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        cumuler(&groupes, &evenements, d.total_ttc, (&debut, &fin), if avoir { -1 } else { 1 }, &mut par_compte);
    }
    let nom_mois = NaiveDate::parse_from_str(&debut, "%Y-%m-%d").map(|d| format!("{} {}", MOIS[d.month0() as usize], d.year())).unwrap_or_default();
    let libelle = format!("TVA sur décaissements de {nom_mois}"); // i18n-ignorer : FEC
    let mut m = Mouvements::default();
    for (compte, montant) in &par_compte {
        m.debit(compte, Tiers::AUCUN, None, &libelle, *montant);
        m.credit(&attente, Tiers::AUCUN, None, &libelle, *montant);
    }
    if m.est_vide() {
        return Ok(Ok(Vec::new()));
    }
    Ok(Ok(vec![EcritureCalculee {
        cle: format!("tva_dec:{mois}"),
        journal: ctx.journal_od.clone(),
        date: fin,
        piece_ref: format!("TVA-DEC-{mois}"),
        libelle,
        lignes: m.en_lignes(),
    }]))
}
