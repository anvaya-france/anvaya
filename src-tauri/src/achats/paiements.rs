//! Paiements fournisseurs (étape 7D, docs/achats.md).
//!
//! Une facture fournisseur enregistrée a une échéance (son TTC à sa date d'échéance). « Payer »
//! enregistre un paiement (virement, chèque, traite, prélèvement, carte, espèces) et ce qu'il
//! solde ; les avoirs du fournisseur s'imputent d'abord. Un chèque émis attend « Débité le » ; une
//! traite est débitée à son échéance. Un avoir peut aussi être remboursé par le fournisseur. Le
//! compte du fournisseur se lit à n'importe quelle date. Les virements SEPA sont dans `sepa.rs`.

use std::collections::HashMap;

use rusqlite::{named_params, params, Connection, OptionalExtension, Transaction};
use serde_json::json;

use super::model::{
    AffectationFournisseur, AvoirDisponible, CompteFournisseur, DocumentAchat, EcheanceFournisseur, MouvementFournisseur, PaiementDetail,
    PaiementResume, ReglementAchat, ResultatPaiement, SaisiePaiement, SaisieRemboursement,
};
use super::{EtatAchat, TypeAchat};
use crate::commun::audit::{self, ActionAudit};
use crate::commun::identifiants::iban_valide;
use crate::commun::numerotation;
use crate::commun::saisie::texte;
use crate::tr;
use crate::error::{AppError, Resultat};
use crate::commun::format;
use crate::i18n::langue_interface;
use crate::ventes::repo::aujourd_hui;
use crate::ventes::validation::date_valide;

/// Entité du journal d'audit.
pub const ENTITE: &str = "paiement_fournisseur";

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

// ---------------------------------------------------------------------------
// Échéances
// ---------------------------------------------------------------------------

/// Échéance d'une facture qu'on vient d'enregistrer : son TTC à sa date d'échéance.
pub(crate) fn creer_echeance(tx: &Transaction<'_>, document_id: i64) -> Resultat<()> {
    tx.execute(
        "INSERT INTO echeances_fournisseurs (document_id, fournisseur_id, date_echeance, montant, moyen_prevu)
         SELECT d.id, d.fournisseur_id, coalesce(d.date_echeance, d.date), d.total_ttc, cp.moyen
           FROM documents_achat d LEFT JOIN conditions_paiement cp ON cp.id = d.condition_paiement_id
          WHERE d.id = ?1 AND d.type = 'facture_fournisseur' AND d.total_ttc > 0",
        [document_id],
    )?;
    Ok(())
}

/// Facture rouverte : son échéance s'en va (refusé par la base si elle est payée).
pub(crate) fn retirer_echeance(tx: &Transaction<'_>, document_id: i64) -> Resultat<()> {
    tx.execute("DELETE FROM echeances_fournisseurs WHERE document_id = ?1", [document_id])?;
    Ok(())
}

/// Échéances qui restent à payer (d'un fournisseur, ou de tous), la plus ancienne d'abord.
pub fn echeances_ouvertes(conn: &Connection, fournisseur_id: Option<i64>, aujourd_hui: &str) -> Resultat<Vec<EcheanceFournisseur>> {
    let mut stmt = conn.prepare(
        "SELECT e.id, e.document_id, d.numero, d.numero_fournisseur, e.fournisseur_id, f.raison_sociale, d.date, e.date_echeance,
                e.montant, e.reste, e.moyen_prevu, f.iban
           FROM echeances_fournisseurs_restes e
           JOIN documents_achat d ON d.id = e.document_id
           JOIN fournisseurs f ON f.id = e.fournisseur_id
          WHERE e.reste > 0 AND (?1 IS NULL OR e.fournisseur_id = ?1)
          ORDER BY e.date_echeance, e.id",
    )?;
    let liste = stmt
        .query_map(params![fournisseur_id], |r| {
            let date_echeance: String = r.get(7)?;
            let iban: Option<String> = r.get(11)?;
            Ok(EcheanceFournisseur {
                id: r.get(0)?,
                document_id: r.get(1)?,
                numero: r.get(2)?,
                numero_fournisseur: r.get(3)?,
                fournisseur_id: r.get(4)?,
                fournisseur_nom: r.get(5)?,
                date_facture: r.get(6)?,
                en_retard: date_echeance.as_str() < aujourd_hui,
                date_echeance,
                montant: r.get(8)?,
                reste: r.get(9)?,
                moyen_prevu: r.get(10)?,
                iban: iban.as_deref().is_some_and(iban_valide),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Avoirs enregistrés d'un fournisseur pas encore entièrement imputés ni remboursés.
pub fn avoirs_disponibles(conn: &Connection, fournisseur_id: i64) -> Resultat<Vec<AvoirDisponible>> {
    let mut stmt = conn.prepare(
        "SELECT d.id, d.numero, d.numero_fournisseur, d.date, d.total_ttc,
                d.total_ttc - coalesce((SELECT sum(a.montant) FROM affectations_fournisseurs a WHERE a.avoir_id = d.id), 0)
           FROM documents_achat d
          WHERE d.type = 'avoir_fournisseur' AND d.etat = 'enregistree' AND d.fournisseur_id = ?1
          ORDER BY d.date, d.id",
    )?;
    let liste = stmt
        .query_map([fournisseur_id], |r| {
            Ok(AvoirDisponible { id: r.get(0)?, numero: r.get(1)?, numero_fournisseur: r.get(2)?, date: r.get(3)?, montant: r.get(4)?, libre: r.get(5)? })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .filter(|a| a.libre > 0)
        .collect();
    Ok(liste)
}

/// Le paiement d'une affectation : celui qui la fait, ou le remboursement reçu qu'elle couvre.
const SELECT_AFFECTATIONS: &str = "SELECT a.id, a.credit_type, coalesce(a.paiement_id, a.remboursement_id), p.numero, a.avoir_id, av.numero,
        e.document_id, f.numero, f.numero_fournisseur, a.montant, a.date
   FROM affectations_fournisseurs a
   LEFT JOIN paiements_fournisseurs p ON p.id = coalesce(a.paiement_id, a.remboursement_id)
   LEFT JOIN documents_achat av ON av.id = a.avoir_id
   LEFT JOIN echeances_fournisseurs e ON e.id = a.echeance_id
   LEFT JOIN documents_achat f ON f.id = e.document_id";

fn affectations(conn: &Connection, condition: &str, id: i64) -> Resultat<Vec<AffectationFournisseur>> {
    let mut stmt = conn.prepare(&format!("{SELECT_AFFECTATIONS} WHERE {condition} ORDER BY a.date, a.id"))?;
    let liste = stmt
        .query_map([id], |r| {
            Ok(AffectationFournisseur {
                id: r.get(0)?,
                credit_type: r.get(1)?,
                paiement_id: r.get(2)?,
                paiement_numero: r.get(3)?,
                avoir_id: r.get(4)?,
                avoir_numero: r.get(5)?,
                document_id: r.get(6)?,
                facture_numero: r.get(7)?,
                numero_fournisseur: r.get(8)?,
                montant: r.get(9)?,
                date: r.get(10)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Paiements d'une facture enregistrée, ou imputations et remboursements d'un avoir.
pub fn reglement_du_document(conn: &Connection, d: &DocumentAchat) -> Resultat<Option<ReglementAchat>> {
    if d.etat != EtatAchat::Enregistree {
        return Ok(None);
    }
    match d.type_document {
        TypeAchat::FactureFournisseur => {
            let echeance: Option<(i64, i64, String)> = conn
                .query_row("SELECT id, montant, date_echeance FROM echeances_fournisseurs WHERE document_id = ?1", [d.id], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .optional()?;
            let Some((id, montant, date)) = echeance else { return Ok(None) };
            let liste = affectations(conn, "a.echeance_id = ?1", id)?;
            let regle: i64 = liste.iter().map(|a| a.montant).sum();
            Ok(Some(ReglementAchat { montant, regle, reste: montant - regle, date_echeance: Some(date), affectations: liste }))
        }
        TypeAchat::AvoirFournisseur => {
            let liste = affectations(conn, "a.avoir_id = ?1", d.id)?;
            let regle: i64 = liste.iter().map(|a| a.montant).sum();
            Ok(Some(ReglementAchat { montant: d.total_ttc, regle, reste: d.total_ttc - regle, date_echeance: None, affectations: liste }))
        }
        _ => Ok(None),
    }
}

// ---------------------------------------------------------------------------
// Paiements
// ---------------------------------------------------------------------------

fn select_resume() -> &'static str {
    "SELECT p.id, p.numero, p.sens, p.fournisseur_id, f.raison_sociale, p.date, p.moyen, m.libelle, p.montant,
            coalesce((SELECT sum(a.montant) FROM affectations_fournisseurs a
                       WHERE (a.paiement_id = p.id AND a.credit_type = 'paiement') OR a.remboursement_id = p.id), 0),
            b.nom, p.reference, p.date_debit, p.virement_id, v.numero
       FROM paiements_fournisseurs p
       JOIN fournisseurs f ON f.id = p.fournisseur_id
       JOIN moyens_paiement m ON m.code = p.moyen
       LEFT JOIN banques b ON b.id = p.banque_id
       LEFT JOIN virements_sepa v ON v.id = p.virement_id"
}

fn resume(r: &rusqlite::Row<'_>) -> rusqlite::Result<PaiementResume> {
    let (sens, moyen, date_debit): (String, String, Option<String>) = (r.get(2)?, r.get(6)?, r.get(12)?);
    Ok(PaiementResume {
        id: r.get(0)?,
        numero: r.get(1)?,
        a_debiter: sens == "paiement" && moyen == "cheque" && date_debit.is_none(),
        sens,
        fournisseur_id: r.get(3)?,
        fournisseur_nom: r.get(4)?,
        date: r.get(5)?,
        moyen,
        moyen_libelle: r.get(7)?,
        montant: r.get(8)?,
        affecte: r.get(9)?,
        banque: r.get(10)?,
        reference: r.get(11)?,
        date_debit,
        virement_id: r.get(13)?,
        virement_numero: r.get(14)?,
    })
}

/// Paiements (et remboursements reçus), du plus récent au plus ancien ; d'un fournisseur ou d'un
/// virement SEPA si demandé.
pub fn lister(conn: &Connection, fournisseur_id: Option<i64>, virement_id: Option<i64>) -> Resultat<Vec<PaiementResume>> {
    let mut stmt = conn.prepare(&format!(
        "{} WHERE (?1 IS NULL OR p.fournisseur_id = ?1) AND (?2 IS NULL OR p.virement_id = ?2) ORDER BY p.date DESC, p.id DESC",
        select_resume()
    ))?;
    let liste = stmt.query_map(params![fournisseur_id, virement_id], resume)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<PaiementDetail> {
    let resume = conn
        .query_row(&format!("{} WHERE p.id = ?1", select_resume()), [id], resume)
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Paiement introuvable.")))?;
    let (banque_id, remarque, etat_virement): (Option<i64>, Option<String>, Option<String>) = conn.query_row(
        "SELECT p.banque_id, p.remarque, v.etat FROM paiements_fournisseurs p LEFT JOIN virements_sepa v ON v.id = p.virement_id WHERE p.id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let condition = if resume.sens == "remboursement" { "a.remboursement_id = ?1" } else { "a.paiement_id = ?1" };
    Ok(PaiementDetail {
        affectations: affectations(conn, condition, id)?,
        supprimable: etat_virement.is_none(),
        virement_exporte: etat_virement.as_deref() == Some("exporte"),
        banque_id,
        remarque,
        resume,
    })
}

/// Moyen de paiement actif ; banque : aucune pour les espèces, sinon celle choisie ou la banque
/// par défaut.
fn controler_moyen_banque(conn: &Connection, moyen: &str, banque_id: Option<i64>) -> Resultat<Option<i64>> {
    let actif: Option<bool> = conn.query_row("SELECT actif FROM moyens_paiement WHERE code = ?1", [moyen], |r| r.get(0)).optional()?;
    match actif {
        None => return erreur("moyen", tr!("Choisissez le moyen de paiement.")),
        Some(false) => return erreur("moyen", tr!("Ce moyen de paiement est désactivé (Préférences › Règlements).")),
        Some(true) => {}
    }
    if moyen == "especes" {
        return Ok(None);
    }
    let banque = match banque_id {
        Some(b) => Some(b),
        None => conn.query_row("SELECT id FROM banques WHERE par_defaut = 1 AND actif = 1", [], |r| r.get(0)).optional()?,
    };
    if let Some(b) = banque {
        let active: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM banques WHERE id = ?1 AND actif = 1)", [b], |r| r.get(0))?;
        if !active {
            return erreur("banqueId", tr!("Banque inconnue ou désactivée."));
        }
    }
    Ok(banque)
}

fn controler_date(champ: &str, date: &str) -> Resultat<()> {
    if !date_valide(date) {
        return erreur(champ, tr!("Date invalide."));
    }
    if date > aujourd_hui().as_str() {
        return erreur(champ, tr!("Un paiement ne peut pas être daté d'un jour à venir."));
    }
    Ok(())
}

/// « Payer » : les avoirs du fournisseur s'imputent d'abord sur les factures choisies, le
/// paiement solde le reste ; tout le paiement est réparti sur des factures.
pub fn payer(conn: &mut Connection, mut s: SaisiePaiement) -> Resultat<ResultatPaiement> {
    let Some(fournisseur_id) = s.fournisseur_id else { return erreur("fournisseurId", tr!("Choisissez le fournisseur.")) };
    let existe: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM fournisseurs WHERE id = ?1)", [fournisseur_id], |r| r.get(0))?;
    if !existe {
        return erreur("fournisseurId", tr!("Fournisseur introuvable."));
    }
    s.date = s.date.trim().to_string();
    controler_date("date", &s.date)?;
    if s.montant < 0 {
        return erreur("montant", tr!("Le montant ne peut pas être négatif."));
    }
    if s.montant == 0 && (s.avoirs.is_empty() || !s.affectations.is_empty()) {
        return erreur("montant", tr!("Indiquez le montant payé."));
    }
    if s.montant > 100_000_000_000 {
        return erreur("montant", tr!("Montant trop élevé."));
    }
    let banque_id = if s.montant > 0 { controler_moyen_banque(conn, &s.moyen, s.banque_id)? } else { None };
    s.reference = texte(s.reference.take());
    s.remarque = texte(s.remarque.take());
    // Débité tout de suite (virement, prélèvement, carte) ; un chèque attend « Débité le » ; une
    // traite l'est à son échéance.
    let date_debit = match s.moyen.as_str() {
        "virement" | "prelevement" | "carte" => Some(s.date.clone()),
        "traite" => match texte(s.date_debit.take()) {
            Some(d) if !date_valide(&d) => return erreur("dateDebit", tr!("Date d'échéance de la traite invalide.")),
            Some(d) if d < s.date => return erreur("dateDebit", tr!("L'échéance de la traite ne peut pas précéder le paiement.")),
            Some(d) => Some(d),
            None => return erreur("dateDebit", tr!("Indiquez l'échéance de la traite.")),
        },
        _ => None,
    };

    // Ce qui reste dû de chaque échéance du fournisseur ; ce qui reste de chaque avoir.
    let ouvertes: HashMap<i64, EcheanceFournisseur> =
        echeances_ouvertes(conn, Some(fournisseur_id), &aujourd_hui())?.into_iter().map(|e| (e.id, e)).collect();
    let libres: HashMap<i64, i64> = avoirs_disponibles(conn, fournisseur_id)?.into_iter().map(|a| (a.id, a.libre)).collect();
    let mut par_echeance: HashMap<i64, i64> = HashMap::new();
    let mut par_avoir: HashMap<i64, i64> = HashMap::new();
    for (i, a) in s.avoirs.iter().enumerate() {
        if a.montant <= 0 {
            return erreur(&format!("avoirs.{i}.montant"), tr!("Le montant imputé doit être positif."));
        }
        *par_avoir.entry(a.avoir_id).or_default() += a.montant;
        *par_echeance.entry(a.echeance_id).or_default() += a.montant;
    }
    for (avoir, montant) in &par_avoir {
        let Some(libre) = libres.get(avoir) else { return erreur("avoirs", tr!("Cet avoir n'est pas un avoir disponible de ce fournisseur.")) };
        if montant > libre {
            return erreur("avoirs", tr!("L'imputation dépasse ce qui reste de l'avoir ({reste}).", reste = format::euros(langue_interface(), *libre)));
        }
    }
    let mut affecte = 0;
    for (i, a) in s.affectations.iter().enumerate() {
        if a.montant <= 0 {
            return erreur(&format!("affectations.{i}.montant"), tr!("Le montant affecté doit être positif."));
        }
        affecte += a.montant;
        *par_echeance.entry(a.echeance_id).or_default() += a.montant;
    }
    for (echeance, montant) in &par_echeance {
        let Some(e) = ouvertes.get(echeance) else { return erreur("affectations", tr!("Cette facture est déjà payée, ou n'est pas de ce fournisseur.")) };
        if montant > &e.reste {
            return erreur(
                "affectations",
                tr!(
                    "Facture {facture} : {montant} dépassent le reste à payer ({reste}).",
                    facture = e.numero_fournisseur.clone().unwrap_or_default(),
                    montant = format::euros(langue_interface(), *montant),
                    reste = format::euros(langue_interface(), e.reste)
                ),
            );
        }
    }
    // Tout le paiement va sur des factures (un acompte avant la facture n'est pas encore géré).
    if affecte != s.montant {
        return erreur(
            "montant",
            tr!("Le montant payé ({montant}) doit être réparti sur les factures ({affecte} affectés).", montant = format::euros(langue_interface(), s.montant), affecte = format::euros(langue_interface(), affecte)),
        );
    }

    let tx = conn.transaction()?;
    let paiement = if s.montant > 0 {
        let numero = numerotation::prochain_numero(&tx, "paiement_fournisseur", &s.date)?;
        tx.execute(
            "INSERT INTO paiements_fournisseurs (numero, fournisseur_id, date, moyen, montant, banque_id, reference, date_debit, remarque)
             VALUES (:numero, :fournisseur, :date, :moyen, :montant, :banque, :reference, :debit, :remarque)",
            named_params! {
                ":numero": numero, ":fournisseur": fournisseur_id, ":date": s.date, ":moyen": s.moyen, ":montant": s.montant,
                ":banque": banque_id, ":reference": s.reference, ":debit": date_debit, ":remarque": s.remarque,
            },
        )?;
        let id = tx.last_insert_rowid();
        audit::tracer(&tx, ENTITE, id, ActionAudit::Creation, Some(&json!({ "numero": numero, "moyen": s.moyen, "montant": s.montant })))?;
        Some(id)
    } else {
        None
    };
    for a in &s.avoirs {
        tx.execute(
            "INSERT INTO affectations_fournisseurs (credit_type, avoir_id, paiement_id, debit_type, echeance_id, montant, date)
             VALUES ('avoir', ?1, ?2, 'echeance', ?3, ?4, ?5)",
            params![a.avoir_id, paiement, a.echeance_id, a.montant, s.date],
        )?;
        audit::tracer(&tx, TypeAchat::AvoirFournisseur.as_str(), a.avoir_id, ActionAudit::Modification, Some(&json!({ "imputation": a.montant, "echeance": a.echeance_id })))?;
    }
    if let Some(id) = paiement {
        for a in &s.affectations {
            tx.execute(
                "INSERT INTO affectations_fournisseurs (credit_type, paiement_id, debit_type, echeance_id, montant, date)
                 VALUES ('paiement', ?1, 'echeance', ?2, ?3, ?4)",
                params![id, a.echeance_id, a.montant, s.date],
            )?;
        }
    }
    tx.commit()?;
    Ok(ResultatPaiement { paiement: paiement.map(|id| lire(conn, id)).transpose()?, avoirs_imputes: s.avoirs.len() })
}

/// Supprime un paiement et ce qu'il soldait (les avoirs imputés avec lui compris) ; refusé pour un
/// paiement d'un virement SEPA (supprimer le virement préparé ; exporté, il reste).
pub fn supprimer(conn: &mut Connection, id: i64) -> Resultat<()> {
    let p = lire(conn, id)?;
    if p.virement_exporte {
        return erreur("id", tr!("Ce paiement fait partie d'un virement SEPA exporté : il ne se supprime pas."));
    }
    if let Some(v) = &p.resume.virement_numero {
        return erreur("id", tr!("Ce paiement fait partie du virement {virement} préparé : supprimez le virement.", virement = v));
    }
    if crate::pdp::ereporting::paiement_fournisseur_declare(conn, id)? {
        return erreur("id", tr!("Ce paiement a été déclaré à la plateforme (e-reporting des achats à l'étranger) : il ne se supprime plus."));
    }
    let tx = conn.transaction()?;
    // Les imputations d'avoirs faites avec ce paiement partent avec lui.
    tx.execute("DELETE FROM affectations_fournisseurs WHERE paiement_id = ?1 OR remboursement_id = ?1", [id])?;
    tx.execute("DELETE FROM paiements_fournisseurs WHERE id = ?1", [id])?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Suppression, Some(&json!({ "numero": p.resume.numero, "montant": p.resume.montant })))?;
    tx.commit()?;
    Ok(())
}

/// « Débité le » : le chèque émis est passé sur notre compte (vide : pas encore).
pub fn debiter(conn: &mut Connection, id: i64, date: Option<String>) -> Resultat<PaiementDetail> {
    let p = lire(conn, id)?;
    if p.resume.moyen != "cheque" || p.resume.sens != "paiement" {
        return erreur("id", tr!("« Débité le » se saisit pour un chèque émis."));
    }
    let date = texte(date);
    if let Some(d) = &date {
        if !date_valide(d) {
            return erreur("date", tr!("Date invalide."));
        }
        if d.as_str() < p.resume.date.as_str() {
            return erreur("date", tr!("Le chèque ne peut pas être débité avant d'avoir été émis."));
        }
    }
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE paiements_fournisseurs SET date_debit = ?2, modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
        params![id, date],
    )?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Modification, Some(&json!({ "debiteLe": date })))?;
    tx.commit()?;
    lire(conn, id)
}

/// Remboursement reçu du fournisseur sur un avoir (il nous rend l'argent au lieu de le déduire).
pub fn rembourser(conn: &mut Connection, mut s: SaisieRemboursement) -> Resultat<PaiementDetail> {
    let avoir: Option<(i64, String)> = conn
        .query_row(
            "SELECT fournisseur_id, etat FROM documents_achat WHERE id = ?1 AND type = 'avoir_fournisseur'",
            [s.avoir_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((fournisseur_id, etat)) = avoir else { return erreur("avoirId", tr!("Avoir fournisseur introuvable.")) };
    if etat != "enregistree" {
        return erreur("avoirId", tr!("Seul un avoir enregistré se rembourse."));
    }
    s.date = s.date.trim().to_string();
    controler_date("date", &s.date)?;
    let libre = avoirs_disponibles(conn, fournisseur_id)?.into_iter().find(|a| a.id == s.avoir_id).map_or(0, |a| a.libre);
    if s.montant <= 0 || s.montant > libre {
        return erreur("montant", tr!("Le remboursement va de 0 à ce qui reste de l'avoir ({reste}).", reste = format::euros(langue_interface(), libre)));
    }
    let banque_id = controler_moyen_banque(conn, &s.moyen, s.banque_id)?;
    let tx = conn.transaction()?;
    let numero = numerotation::prochain_numero(&tx, "paiement_fournisseur", &s.date)?;
    tx.execute(
        "INSERT INTO paiements_fournisseurs (numero, sens, fournisseur_id, date, moyen, montant, banque_id, reference)
         VALUES (?1, 'remboursement', ?2, ?3, ?4, ?5, ?6, ?7)",
        params![numero, fournisseur_id, s.date, s.moyen, s.montant, banque_id, texte(s.reference.take())],
    )?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO affectations_fournisseurs (credit_type, avoir_id, debit_type, remboursement_id, montant, date)
         VALUES ('avoir', ?1, 'remboursement', ?2, ?3, ?4)",
        params![s.avoir_id, id, s.montant, s.date],
    )?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Creation, Some(&json!({ "numero": numero, "remboursement": s.montant, "avoir": s.avoir_id })))?;
    tx.commit()?;
    lire(conn, id)
}

// ---------------------------------------------------------------------------
// Compte du fournisseur
// ---------------------------------------------------------------------------

/// Compte d'un fournisseur au jour `au` (comme les relevés clients « à une date ») : ses factures
/// et remboursements reçus (ce qu'on lui doit), ses avoirs et nos paiements (ce qui le règle),
/// avec le solde après chaque mouvement ; ce qui reste à payer, dont en retard, et les avoirs à
/// imputer à cette date.
pub fn compte(conn: &Connection, fournisseur_id: i64, au: &str) -> Resultat<CompteFournisseur> {
    if !date_valide(au) {
        return erreur("au", tr!("Date invalide."));
    }
    let mut mouvements: Vec<(String, u8, MouvementFournisseur)> = Vec::new();
    let mut stmt = conn.prepare(
        "SELECT id, type, numero, numero_fournisseur, date, total_ttc FROM documents_achat
          WHERE fournisseur_id = ?1 AND etat = 'enregistree' AND type IN ('facture_fournisseur', 'avoir_fournisseur') AND date <= ?2",
    )?;
    for r in stmt.query_map(params![fournisseur_id, au], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, String>(4)?, r.get::<_, i64>(5)?))
    })? {
        let (id, type_document, numero, numero_fournisseur, date, ttc) = r?;
        let facture = type_document == "facture_fournisseur";
        let numero_fournisseur = numero_fournisseur.unwrap_or_default();
        let libelle = if facture {
            tr!("Facture n° {numero}", numero = numero_fournisseur)
        } else {
            tr!(sens = "avoir (document)"; "Avoir n° {numero}", numero = numero_fournisseur)
        };
        mouvements.push((
            date.clone(),
            if facture { 0 } else { 1 },
            MouvementFournisseur {
                date,
                type_mouvement: if facture { "facture" } else { "avoir" }.into(),
                id,
                numero,
                libelle,
                du: if facture { ttc } else { 0 },
                regle: if facture { 0 } else { ttc },
                solde: 0,
            },
        ));
    }
    let mut stmt = conn.prepare(
        "SELECT p.id, p.sens, p.numero, p.date, p.montant, m.libelle, p.reference FROM paiements_fournisseurs p
           JOIN moyens_paiement m ON m.code = p.moyen
          WHERE p.fournisseur_id = ?1 AND p.date <= ?2",
    )?;
    for r in stmt.query_map(params![fournisseur_id, au], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, i64>(4)?, r.get::<_, String>(5)?, r.get::<_, Option<String>>(6)?))
    })? {
        let (id, sens, numero, date, montant, moyen, reference) = r?;
        let rembourse = sens == "remboursement";
        let reference = reference.map(|x| format!(" {x}")).unwrap_or_default();
        mouvements.push((
            date.clone(),
            2,
            MouvementFournisseur {
                date,
                type_mouvement: if rembourse { "remboursement" } else { "paiement" }.into(),
                id,
                numero: Some(numero),
                libelle: if rembourse {
                    tr!("Remboursement reçu ({moyen}{reference})", moyen = moyen, reference = reference)
                } else {
                    tr!("Paiement ({moyen}{reference})", moyen = moyen, reference = reference)
                },
                du: if rembourse { montant } else { 0 },
                regle: if rembourse { 0 } else { montant },
                solde: 0,
            },
        ));
    }
    mouvements.sort_by(|a, b| (a.0.as_str(), a.1, a.2.id).cmp(&(b.0.as_str(), b.1, b.2.id)));
    let mut solde = 0;
    let mouvements: Vec<MouvementFournisseur> = mouvements
        .into_iter()
        .map(|(_, _, mut m)| {
            solde += m.du - m.regle;
            m.solde = solde;
            m
        })
        .collect();

    // À cette date : reste de chaque facture (affectations jusqu'à cette date), avoirs libres.
    let (a_payer, en_retard): (i64, i64) = conn.query_row(
        "SELECT coalesce(sum(reste), 0), coalesce(sum(CASE WHEN date_echeance < ?2 THEN reste END), 0)
           FROM (SELECT e.date_echeance,
                        e.montant - coalesce((SELECT sum(a.montant) FROM affectations_fournisseurs a
                                               WHERE a.echeance_id = e.id AND a.date <= ?2), 0) AS reste
                   FROM echeances_fournisseurs e JOIN documents_achat d ON d.id = e.document_id
                  WHERE e.fournisseur_id = ?1 AND d.date <= ?2)",
        params![fournisseur_id, au],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let avoirs: i64 = conn.query_row(
        "SELECT coalesce(sum(d.total_ttc - coalesce((SELECT sum(a.montant) FROM affectations_fournisseurs a
                                                        WHERE a.avoir_id = d.id AND a.date <= ?2), 0)), 0)
           FROM documents_achat d
          WHERE d.fournisseur_id = ?1 AND d.type = 'avoir_fournisseur' AND d.etat = 'enregistree' AND d.date <= ?2",
        params![fournisseur_id, au],
        |r| r.get(0),
    )?;
    Ok(CompteFournisseur { fournisseur_id, au: au.to_string(), a_payer, en_retard, avoirs, solde, mouvements })
}

/// Compteurs de l'assistant : factures fournisseurs en retard, et à payer dans les 7 jours.
pub fn compteurs(conn: &Connection, aujourd_hui: &str) -> (i64, i64) {
    conn.query_row(
        "SELECT count(CASE WHEN date_echeance < ?1 THEN 1 END),
                count(CASE WHEN date_echeance >= ?1 AND date_echeance <= date(?1, '+7 days') THEN 1 END)
           FROM echeances_fournisseurs_restes WHERE reste > 0",
        [aujourd_hui],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap_or((0, 0))
}
