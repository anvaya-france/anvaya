//! Écritures des paiements fournisseurs (journal de la banque, de la caisse) :
//! - paiement : 401 du fournisseur au débit, banque (ou caisse) au crédit, à sa date ;
//! - traite (LCR) : 401 / 403 à son acceptation, puis 403 / banque à son échéance, une fois
//!   l'échéance arrivée ;
//! - virement SEPA : une seule écriture pour le lot, 401 de chaque fournisseur au débit et la
//!   banque au crédit pour le total, à la date d'exécution (le relevé de la banque n'a qu'une
//!   ligne) ; ses paiements n'ont pas d'écriture à eux ;
//! - remboursement reçu du fournisseur : banque au débit, 401 au crédit.

use rusqlite::{Connection, OptionalExtension};
use crate::tr;

use super::{Contexte, Sortie};
use crate::compta::model::{EcritureCalculee, Mouvements, Tiers};
use crate::ventes::repo::aujourd_hui;

macro_rules! ou_message {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(message) => return Ok(Err(message)),
        }
    };
}

struct Paiement {
    numero: String,
    remboursement: bool,
    fournisseur_id: i64,
    fournisseur_nom: String,
    compte_fournisseur: String,
    date: String,
    moyen: String,
    montant: i64,
    banque_id: Option<i64>,
    date_debit: Option<String>,
    virement_id: Option<i64>,
}

pub fn paiement(conn: &Connection, ctx: &Contexte, id: i64) -> Sortie {
    let p = conn
        .query_row(
            "SELECT p.numero, p.sens = 'remboursement', p.fournisseur_id, f.raison_sociale, f.compte_collectif, p.date, p.moyen, p.montant,
                    p.banque_id, p.date_debit, p.virement_id
               FROM paiements_fournisseurs p JOIN fournisseurs f ON f.id = p.fournisseur_id WHERE p.id = ?1",
            [id],
            |r| {
                Ok(Paiement {
                    numero: r.get(0)?,
                    remboursement: r.get(1)?,
                    fournisseur_id: r.get(2)?,
                    fournisseur_nom: r.get(3)?,
                    compte_fournisseur: r.get(4)?,
                    date: r.get(5)?,
                    moyen: r.get(6)?,
                    montant: r.get(7)?,
                    banque_id: r.get(8)?,
                    date_debit: r.get(9)?,
                    virement_id: r.get(10)?,
                })
            },
        )
        .optional()?;
    let Some(p) = p else { return Ok(Ok(Vec::new())) };
    // Un paiement d'un virement SEPA s'inscrit avec son lot.
    if p.virement_id.is_some() || p.date < ctx.debut {
        return Ok(Ok(Vec::new()));
    }
    let fournisseur = Tiers::fournisseur(p.fournisseur_id);
    let (tresorerie, journal) = if p.moyen == "especes" {
        (ou_message!(ctx.moyen("especes", "caisse", || tr!("Caisse"))), ctx.journal_caisse.clone())
    } else {
        ou_message!(ctx.banque(p.banque_id))
    };
    let mut ecritures = Vec::new();
    if p.remboursement {
        let libelle = format!("Remboursement reçu {} - {}", p.numero, p.fournisseur_nom); // i18n-ignorer : FEC
        let mut m = Mouvements::default();
        m.debit(&tresorerie, Tiers::AUCUN, None, &libelle, p.montant);
        m.credit(&p.compte_fournisseur, fournisseur, None, &libelle, p.montant);
        ecritures.push(EcritureCalculee { cle: format!("paiement:{id}"), journal, date: p.date.clone(), piece_ref: p.numero.clone(), libelle, lignes: m.en_lignes() });
        return Ok(Ok(ecritures));
    }
    let libelle = format!("Paiement {} - {}", p.numero, p.fournisseur_nom); // i18n-ignorer : FEC
    if p.moyen == "traite" {
        // Acceptation de la traite : la dette passe en effets à payer, suivis par fournisseur
        // (le lettrage les solde à l'échéance).
        let effets = ou_message!(ctx.defaut("effets_a_payer", || tr!("Effets à payer")));
        let mut m = Mouvements::default();
        m.debit(&p.compte_fournisseur, fournisseur, None, &libelle, p.montant);
        m.credit(&effets, fournisseur, p.date_debit.as_deref(), &libelle, p.montant);
        ecritures.push(EcritureCalculee { cle: format!("paiement:{id}"), journal: journal.clone(), date: p.date.clone(), piece_ref: p.numero.clone(), libelle: libelle.clone(), lignes: m.en_lignes() });
        // À son échéance, la banque la paie.
        if let Some(echeance) = p.date_debit.filter(|d| *d <= aujourd_hui()) {
            let libelle = format!("Échéance de la traite {} - {}", p.numero, p.fournisseur_nom); // i18n-ignorer : FEC
            let mut m = Mouvements::default();
            m.debit(&effets, fournisseur, None, &libelle, p.montant);
            m.credit(&tresorerie, Tiers::AUCUN, None, &libelle, p.montant);
            ecritures.push(EcritureCalculee { cle: format!("paiement:{id}:echeance"), journal, date: echeance, piece_ref: p.numero.clone(), libelle, lignes: m.en_lignes() });
        }
        return Ok(Ok(ecritures));
    }
    let mut m = Mouvements::default();
    m.debit(&p.compte_fournisseur, fournisseur, None, &libelle, p.montant);
    m.credit(&tresorerie, Tiers::AUCUN, None, &libelle, p.montant);
    ecritures.push(EcritureCalculee { cle: format!("paiement:{id}"), journal, date: p.date.clone(), piece_ref: p.numero.clone(), libelle, lignes: m.en_lignes() });
    Ok(Ok(ecritures))
}

/// Virement SEPA : une écriture pour le lot.
pub fn virement(conn: &Connection, ctx: &Contexte, id: i64) -> Sortie {
    let v: Option<(String, i64, String)> = conn
        .query_row("SELECT numero, banque_id, date_execution FROM virements_sepa WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?;
    let Some((numero, banque_id, date)) = v else { return Ok(Ok(Vec::new())) };
    if date < ctx.debut {
        return Ok(Ok(Vec::new()));
    }
    let (banque, journal) = ou_message!(ctx.banque(Some(banque_id)));
    let paiements: Vec<(String, i64, String, String, i64)> = conn
        .prepare(
            "SELECT p.numero, p.fournisseur_id, f.raison_sociale, f.compte_collectif, p.montant
               FROM paiements_fournisseurs p JOIN fournisseurs f ON f.id = p.fournisseur_id
              WHERE p.virement_id = ?1 ORDER BY p.id",
        )?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let libelle = format!("Virement SEPA {numero}"); // i18n-ignorer : FEC
    let mut m = Mouvements::default();
    let mut total = 0;
    for (paiement, fournisseur_id, nom, compte, montant) in paiements {
        m.debit(&compte, Tiers::fournisseur(fournisseur_id), None, &format!("{libelle} - {paiement} {nom}"), montant);
        total += montant;
    }
    m.credit(&banque, Tiers::AUCUN, None, &libelle, total);
    if m.est_vide() {
        return Ok(Ok(Vec::new()));
    }
    Ok(Ok(vec![EcritureCalculee { cle: format!("virement:{id}"), journal, date, piece_ref: numero, libelle, lignes: m.en_lignes() }]))
}
