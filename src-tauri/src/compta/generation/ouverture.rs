//! À-nouveaux du début de la comptabilité dans anvaya (journal AN, à la date du début).
//!
//! Les pièces d'avant le début restent dans l'ancien logiciel ; ce qui en restait ouvert à cette
//! date entre ici, une écriture par pièce, pour que les règlements qui suivent s'y lettrent :
//! - facture client : ce qui restait dû (411 et 4117 au débit) ;
//! - avoir client, règlement non affecté (acompte, trop-perçu) : le crédit du client (411 au
//!   crédit) ;
//! - facture fournisseur : ce qui restait à payer (401 au crédit) ; avoir fournisseur : son
//!   crédit (401 au débit).
//!
//! La contrepartie est le compte de bilan d'ouverture (890), comme les autres soldes de reprise
//! (banque, capital…), importés d'un FEC ou saisis en écriture d'ouverture.

use rusqlite::{params, Connection, OptionalExtension};
use crate::tr;

use super::{Contexte, Sortie};
use crate::compta::model::{EcritureCalculee, Mouvements, Tiers};
use crate::reglements::statut::nom_client_sql;

macro_rules! ou_message {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(message) => return Ok(Err(message)),
        }
    };
}

/// Affectations en vigueur au début de la comptabilité (faites avant, pas annulées avant).
// i18n-ignorer : SQL
const EN_VIGUEUR: &str = "a.date < ?2 AND (a.annulee_le IS NULL OR a.annulee_le >= ?2)";

fn ecriture(ctx: &Contexte, cle: String, piece: &str, libelle: String, m: Mouvements) -> Vec<EcritureCalculee> {
    if m.est_vide() {
        return Vec::new();
    }
    vec![EcritureCalculee { cle, journal: ctx.journal_ouverture.clone(), date: ctx.debut.clone(), piece_ref: piece.to_string(), libelle, lignes: m.en_lignes() }]
}

/// Facture ou avoir client émis avant le début.
pub fn vente(conn: &Connection, ctx: &Contexte, id: i64) -> Sortie {
    let Some(d) = super::ventes::lire(conn, id)? else { return Ok(Ok(Vec::new())) };
    if d.date >= ctx.debut {
        return Ok(Ok(Vec::new()));
    }
    let compte_client: String = conn.query_row("SELECT compte_collectif FROM clients WHERE id = ?1", [d.client_id], |r| r.get(0))?;
    let ouverture = ou_message!(ctx.defaut("bilan_ouverture", || tr!("Bilan d'ouverture")));
    let client = Tiers::client(d.client_id);
    let quoi = if d.avoir { "Avoir" } else { "Facture" }; // i18n-ignorer : FEC
    let libelle = format!("À-nouveau : {quoi} {} - {}", d.numero, d.client_nom); // i18n-ignorer : FEC
    let mut m = Mouvements::default();
    if d.avoir {
        let utilise: i64 = conn.query_row(
            &format!("SELECT coalesce(sum(a.montant), 0) FROM affectations a WHERE a.avoir_id = ?1 AND {EN_VIGUEUR}"),
            params![id, ctx.debut],
            |r| r.get(0),
        )?;
        let libre = d.total_ttc - utilise;
        m.debit(&ouverture, Tiers::AUCUN, None, &libelle, libre);
        m.credit(&compte_client, client, None, &libelle, libre);
    } else {
        let echeances: Vec<(String, String, i64, i64)> = conn
            .prepare(&format!(
                "SELECT e.nature, e.date_echeance, e.montant,
                        coalesce((SELECT sum(a.montant) FROM affectations a WHERE a.echeance_id = e.id AND {EN_VIGUEUR}), 0)
                   FROM echeances_clients e WHERE e.document_id = ?1 ORDER BY e.nature"
            ))?
            .query_map(params![id, ctx.debut], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (nature, date_echeance, montant, regle) in echeances {
            let reste = montant - regle;
            let compte = if nature == "retenue" { ou_message!(ctx.defaut("retenues_garantie", || tr!("Retenues de garantie"))) } else { compte_client.clone() };
            m.debit(&compte, client, Some(&date_echeance), &libelle, reste);
            m.credit(&ouverture, Tiers::AUCUN, None, &libelle, reste);
        }
    }
    Ok(Ok(ecriture(ctx, format!("ouv_vente:{id}"), &d.numero, libelle, m)))
}

/// Numéro, client, son nom et son compte, montant, date de rejet, date d'un règlement.
type LigneReglement = (String, i64, String, String, i64, Option<String>, String);

/// Règlement client reçu avant le début et pas entièrement affecté à cette date.
pub fn reglement(conn: &Connection, ctx: &Contexte, id: i64) -> Sortie {
    let r: Option<LigneReglement> = conn
        .query_row(
            &format!(
                "SELECT r.numero, r.client_id, {nom}, c.compte_collectif, r.montant, r.date_rejet, r.date
                   FROM reglements_clients r JOIN clients c ON c.id = r.client_id
                  WHERE r.id = ?1 AND r.sens = 'encaissement'",
                nom = nom_client_sql("c")
            ),
            [id],
            |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?, x.get(3)?, x.get(4)?, x.get(5)?, x.get(6)?)),
        )
        .optional()?;
    let Some((numero, client_id, nom, compte_client, montant, date_rejet, date)) = r else { return Ok(Ok(Vec::new())) };
    if date >= ctx.debut || date_rejet.is_some_and(|d| d < ctx.debut) {
        return Ok(Ok(Vec::new()));
    }
    let affecte: i64 = conn.query_row(
        &format!("SELECT coalesce(sum(a.montant), 0) FROM affectations a WHERE a.reglement_id = ?1 AND {EN_VIGUEUR}"),
        params![id, ctx.debut],
        |x| x.get(0),
    )?;
    let libre = montant - affecte;
    let ouverture = ou_message!(ctx.defaut("bilan_ouverture", || tr!("Bilan d'ouverture")));
    let libelle = format!("À-nouveau : règlement {numero} - {nom}"); // i18n-ignorer : FEC
    let mut m = Mouvements::default();
    m.debit(&ouverture, Tiers::AUCUN, None, &libelle, libre);
    m.credit(&compte_client, Tiers::client(client_id), None, &libelle, libre);
    Ok(Ok(ecriture(ctx, format!("ouv_reglement:{id}"), &numero, libelle, m)))
}

/// Facture ou avoir fournisseur enregistré avant le début.
pub fn achat(conn: &Connection, ctx: &Contexte, id: i64) -> Sortie {
    let Some(d) = super::achats::lire(conn, id)? else { return Ok(Ok(Vec::new())) };
    if d.date >= ctx.debut {
        return Ok(Ok(Vec::new()));
    }
    let compte_fournisseur: String = conn.query_row("SELECT compte_collectif FROM fournisseurs WHERE id = ?1", [d.fournisseur_id], |r| r.get(0))?;
    let ouverture = ou_message!(ctx.defaut("bilan_ouverture", || tr!("Bilan d'ouverture")));
    let fournisseur = Tiers::fournisseur(d.fournisseur_id);
    let quoi = if d.avoir { "Avoir fournisseur" } else { "Facture fournisseur" }; // i18n-ignorer : FEC
    let libelle = format!("À-nouveau : {quoi} {} - {}", d.numero, d.fournisseur_nom); // i18n-ignorer : FEC
    let mut m = Mouvements::default();
    if d.avoir {
        let utilise: i64 =
            conn.query_row("SELECT coalesce(sum(montant), 0) FROM affectations_fournisseurs WHERE avoir_id = ?1 AND date < ?2", params![id, ctx.debut], |r| r.get(0))?;
        let libre = d.total_ttc - utilise;
        m.debit(&compte_fournisseur, fournisseur, None, &libelle, libre);
        m.credit(&ouverture, Tiers::AUCUN, None, &libelle, libre);
    } else {
        let echeance: Option<(String, i64, i64)> = conn
            .query_row(
                "SELECT e.date_echeance, e.montant,
                        coalesce((SELECT sum(a.montant) FROM affectations_fournisseurs a WHERE a.echeance_id = e.id AND a.date < ?2), 0)
                   FROM echeances_fournisseurs e WHERE e.document_id = ?1",
                params![id, ctx.debut],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        if let Some((date_echeance, montant, regle)) = echeance {
            let reste = montant - regle;
            m.debit(&ouverture, Tiers::AUCUN, None, &libelle, reste);
            m.credit(&compte_fournisseur, fournisseur, Some(&date_echeance), &libelle, reste);
        }
    }
    Ok(Ok(ecriture(ctx, format!("ouv_achat:{id}"), &d.numero, libelle, m)))
}
