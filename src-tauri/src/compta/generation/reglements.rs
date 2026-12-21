//! Écritures des règlements clients (journal de la banque, de la caisse) :
//! - encaissement : banque (ou 5112 pour un chèque jusqu'à sa remise, 53 en espèces) au débit,
//!   411 du client au crédit (4117 pour ce qui solde une retenue de garantie) ;
//! - rejet (chèque impayé, prélèvement refusé), à sa date : l'inverse, sur la banque de la remise
//!   si le chèque était remis, sinon sur 5112 ;
//! - remboursement au client : 411 au débit, banque ou caisse au crédit ;
//! - remise de chèques validée : banque au débit, 5112 au crédit chèque par chèque ;
//! - écarts de règlement (journal des OD) : 658 / 411 pour un reste abandonné, 411 / 758 pour un
//!   trop-perçu gardé ; annulés avec leur règlement rejeté.
//!
//! Un règlement annulé pour une erreur de saisie, ou une affectation annulée à sa propre date
//! (répartition corrigée), n'a jamais compté : aucune écriture (une écriture déjà validée est
//! contre-passée, `compta::repo`).
//!
//! Une traite ou LCR reçue va directement en banque : anvaya ne la remet pas à l'encaissement.

use rusqlite::{params, Connection, OptionalExtension};

use super::{Contexte, Sortie};
use crate::compta::model::{EcritureCalculee, Mouvements, Tiers};
use crate::reglements::statut::nom_client_sql;

/// Ce que l'écriture lit d'un règlement.
struct Reglement {
    numero: String,
    remboursement: bool,
    client_id: i64,
    client_nom: String,
    compte_client: String,
    date: String,
    moyen: String,
    montant: i64,
    banque_id: Option<i64>,
    date_rejet: Option<String>,
    remise_id: Option<i64>,
    /// Annulé pour une erreur de saisie.
    annule: bool,
}

macro_rules! ou_message {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(message) => return Ok(Err(message)),
        }
    };
}

/// Compte et journal de trésorerie d'un règlement.
fn tresorerie(ctx: &Contexte, moyen: &str, banque_id: Option<i64>, remboursement: bool) -> Result<(String, String), String> {
    match moyen {
        "especes" => Ok((ctx.moyen("especes", "caisse")?, ctx.journal_caisse.clone())),
        "cheque" if !remboursement => {
            let (_, journal) = ctx.banque(banque_id)?;
            Ok((ctx.moyen("cheque", "cheques_a_encaisser")?, journal))
        }
        _ => ctx.banque(banque_id),
    }
}

pub fn reglement(conn: &Connection, ctx: &Contexte, id: i64) -> Sortie {
    let r = conn
        .query_row(
            &format!(
                "SELECT r.numero, r.sens = 'remboursement', r.client_id, {nom}, c.compte_collectif, r.date, r.moyen, r.montant,
                        r.banque_id, r.date_rejet, r.remise_id, r.nature_rejet IS 'erreur'
                   FROM reglements_clients r JOIN clients c ON c.id = r.client_id WHERE r.id = ?1",
                nom = nom_client_sql("c")
            ),
            [id],
            |r| {
                Ok(Reglement {
                    numero: r.get(0)?,
                    remboursement: r.get(1)?,
                    client_id: r.get(2)?,
                    client_nom: r.get(3)?,
                    compte_client: r.get(4)?,
                    date: r.get(5)?,
                    moyen: r.get(6)?,
                    montant: r.get(7)?,
                    banque_id: r.get(8)?,
                    date_rejet: r.get(9)?,
                    remise_id: r.get(10)?,
                    annule: r.get(11)?,
                })
            },
        )
        .optional()?;
    let Some(r) = r.filter(|r| !r.annule) else { return Ok(Ok(Vec::new())) };
    let client = Tiers::client(r.client_id);
    let mut ecritures = Vec::new();
    let (compte, journal) = ou_message!(tresorerie(ctx, &r.moyen, r.banque_id, r.remboursement));

    if r.remboursement {
        if r.date >= ctx.debut {
            let libelle = format!("Remboursement {} - {}", r.numero, r.client_nom);
            let mut m = Mouvements::default();
            m.debit(&r.compte_client, client, None, &libelle, r.montant);
            m.credit(&compte, Tiers::AUCUN, None, &libelle, r.montant);
            ecritures.push(EcritureCalculee { cle: format!("reglement:{id}"), journal, date: r.date.clone(), piece_ref: r.numero.clone(), libelle, lignes: m.en_lignes() });
        }
        return Ok(Ok(ecritures));
    }

    // Part affectée à des retenues de garantie : au crédit de 4117.
    let retenue: i64 = conn.query_row(
        "SELECT coalesce(sum(a.montant), 0) FROM affectations a JOIN echeances_clients e ON e.id = a.echeance_id
          WHERE a.reglement_id = ?1 AND a.credit_type = 'reglement' AND e.nature = 'retenue'
            AND (a.annulee_le IS NULL OR a.annulee_le > a.date)",
        [id],
        |x| x.get(0),
    )?;
    let compte_retenue = if retenue != 0 { Some(ou_message!(ctx.defaut("retenues_garantie"))) } else { None };
    let credits = |m: &mut Mouvements, libelle: &str, sens: i64| {
        m.credit(&r.compte_client, client, None, libelle, (r.montant - retenue) * sens);
        if let Some(c) = &compte_retenue {
            m.credit(c, client, None, libelle, retenue * sens);
        }
    };

    if r.date >= ctx.debut {
        let libelle = format!("Règlement {} - {}", r.numero, r.client_nom); // i18n-ignorer : FEC
        let mut m = Mouvements::default();
        m.debit(&compte, Tiers::AUCUN, None, &libelle, r.montant);
        credits(&mut m, &libelle, 1);
        ecritures.push(EcritureCalculee { cle: format!("reglement:{id}"), journal: journal.clone(), date: r.date.clone(), piece_ref: r.numero.clone(), libelle, lignes: m.en_lignes() });
    }

    if let Some(date_rejet) = r.date_rejet.as_deref().filter(|d| *d >= ctx.debut.as_str()) {
        // Un chèque remis en banque (bordereau validé avant le rejet) se reprend sur cette banque.
        let remise: Option<Option<i64>> = match r.remise_id {
            Some(remise) if r.moyen == "cheque" => conn
                .query_row(
                    "SELECT banque_id FROM remises_cheques WHERE id = ?1 AND etat = 'validee' AND date <= ?2",
                    params![remise, date_rejet],
                    |x| x.get(0),
                )
                .optional()?,
            _ => None,
        };
        let (compte_rejet, journal_rejet) = match remise {
            Some(banque) => ou_message!(ctx.banque(banque)),
            None => (compte.clone(), journal.clone()),
        };
        let libelle = format!("Rejet du règlement {} - {}", r.numero, r.client_nom); // i18n-ignorer : FEC
        let mut m = Mouvements::default();
        credits(&mut m, &libelle, -1);
        m.credit(&compte_rejet, Tiers::AUCUN, None, &libelle, r.montant);
        ecritures.push(EcritureCalculee {
            cle: format!("reglement:{id}:rejet"),
            journal: journal_rejet,
            date: date_rejet.to_string(),
            piece_ref: r.numero.clone(),
            libelle,
            lignes: m.en_lignes(),
        });
    }
    Ok(Ok(ecritures))
}

/// Remise de chèques validée : la banque reçoit le total, chaque chèque quitte 5112.
pub fn remise(conn: &Connection, ctx: &Contexte, id: i64) -> Sortie {
    let remise: Option<(Option<String>, String, i64)> = conn
        .query_row("SELECT numero, date, banque_id FROM remises_cheques WHERE id = ?1 AND etat = 'validee'", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?;
    let Some((numero, date, banque_id)) = remise else { return Ok(Ok(Vec::new())) };
    if date < ctx.debut {
        return Ok(Ok(Vec::new()));
    }
    let numero = numero.unwrap_or_default();
    let (banque, journal) = ou_message!(ctx.banque(Some(banque_id)));
    let cheques_compte = ou_message!(ctx.moyen("cheque", "cheques_a_encaisser"));
    let cheques: Vec<(String, Option<String>, i64)> = conn
        .prepare("SELECT numero, reference, montant FROM reglements_clients WHERE remise_id = ?1 ORDER BY id")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let libelle = format!("Remise de chèques {numero}"); // i18n-ignorer : FEC
    let mut m = Mouvements::default();
    let total: i64 = cheques.iter().map(|c| c.2).sum();
    m.debit(&banque, Tiers::AUCUN, None, &libelle, total);
    for (reglement, reference, montant) in cheques {
        let ligne = match reference {
            Some(n) => format!("{libelle} - chèque n° {n} ({reglement})"), // i18n-ignorer : FEC
            None => format!("{libelle} - {reglement}"),
        };
        m.credit(&cheques_compte, Tiers::AUCUN, None, &ligne, montant);
    }
    if m.est_vide() {
        return Ok(Ok(Vec::new()));
    }
    Ok(Ok(vec![EcritureCalculee { cle: format!("remise:{id}"), journal, date, piece_ref: numero, libelle, lignes: m.en_lignes() }]))
}

/// Affectation d'un écart : types, montant, date, annulation, nature de l'échéance, client, son
/// compte, la pièce.
type LigneEcart = (String, String, i64, String, Option<String>, Option<String>, Option<i64>, Option<String>, Option<String>);

/// Écart de règlement : reste abandonné (perte) ou trop-perçu gardé (gain).
pub fn ecart(conn: &Connection, ctx: &Contexte, id: i64) -> Sortie {
    let a: Option<LigneEcart> = conn
        .query_row(
            "SELECT a.credit_type, a.debit_type, a.montant, a.date, a.annulee_le, e.nature, c.id, c.compte_collectif,
                        coalesce(rg.numero, d.numero, av.numero)
                   FROM affectations a
                   LEFT JOIN echeances_clients e ON e.id = a.echeance_id
                   LEFT JOIN documents_vente d ON d.id = e.document_id
                   LEFT JOIN reglements_clients rg ON rg.id = a.reglement_id
                   LEFT JOIN documents_vente av ON av.id = a.avoir_id
                   LEFT JOIN clients c ON c.id = coalesce(e.client_id, rg.client_id, av.client_id)
                  WHERE a.id = ?1 AND (a.credit_type = 'ecart' OR a.debit_type = 'ecart')",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)),
        )
        .optional()?;
    let Some((credit_type, _, montant, date, annulee_le, nature, Some(client_id), Some(compte_client), piece)) = a else {
        return Ok(Ok(Vec::new()));
    };
    if annulee_le.as_deref().is_some_and(|a| a <= date.as_str()) {
        // Annulé à sa propre date : il n'a jamais été passé.
        return Ok(Ok(Vec::new()));
    }
    let client = Tiers::client(client_id);
    let piece = piece.unwrap_or_default();
    let perte = credit_type == "ecart";
    let compte_tiers = if nature.as_deref() == Some("retenue") {
        ou_message!(ctx.defaut("retenues_garantie"))
    } else {
        compte_client
    };
    let compte_ecart = if perte {
        ou_message!(ctx.defaut("ecarts_reglement_charge"))
    } else {
        ou_message!(ctx.defaut("ecarts_reglement_produit"))
    };
    let ecriture = |cle: String, date: &str, sens: i64, libelle: String| {
        let mut m = Mouvements::default();
        if perte {
            m.debit(&compte_ecart, Tiers::AUCUN, None, &libelle, montant * sens);
            m.credit(&compte_tiers, client, None, &libelle, montant * sens);
        } else {
            m.debit(&compte_tiers, client, None, &libelle, montant * sens);
            m.credit(&compte_ecart, Tiers::AUCUN, None, &libelle, montant * sens);
        }
        EcritureCalculee { cle, journal: ctx.journal_od.clone(), date: date.to_string(), piece_ref: piece.clone(), libelle, lignes: m.en_lignes() }
    };
    let quoi = if perte { "Écart de règlement (perte)" } else { "Écart de règlement (trop-perçu)" }; // i18n-ignorer : FEC
    let mut ecritures = Vec::new();
    if date >= ctx.debut {
        ecritures.push(ecriture(format!("ecart:{id}"), &date, 1, format!("{quoi} {piece}")));
    }
    if let Some(annule) = annulee_le.filter(|d| *d >= ctx.debut) {
        ecritures.push(ecriture(format!("ecart:{id}:annulation"), &annule, -1, format!("Annulation : {quoi} {piece}")));
    }
    Ok(Ok(ecritures))
}
