//! Ce qui est réglé et ce qui reste dû : par facture (fiches et listes), par client (compte,
//! encours), et la liste des échéances non payées. Tout se calcule à partir des échéances et
//! des affectations en vigueur (vues `echeances_restes` et `credits_clients`, migration 0024).

use std::collections::HashMap;

use rusqlite::{params, Connection};

use super::echeances::jours_entre;
use super::model::{
    AcompteRecu, AffectationDocument, CreditAvoir, CreditLibre, EcheanceDocument, EcheanceOuverte, EtatPaiement, ImputationAvoir,
    NatureEcheance, PaiementDocument, PaiementResume, SituationClient,
};
use crate::error::Resultat;
use crate::ventes::repo::aujourd_hui;

/// Nom affiché d'un client (table `clients` sous l'alias `c`), comme `clients::model::nom_affiche`.
pub(crate) fn nom_client_sql(c: &str) -> String {
    format!( // i18n-ignorer : SQL (civilité = donnée)
        "CASE {c}.type WHEN 'particulier'
              THEN trim(CASE WHEN {c}.civilite = 'M. et Mme' THEN 'M. et Mme ' ELSE '' END
                        || coalesce({c}.prenom || ' ', '') || coalesce({c}.nom, ''))
              ELSE coalesce({c}.raison_sociale, '') END"
    )
}

/// Jours de retard d'une échéance non réglée à la date `jour` (0 si elle n'est pas échue).
fn retard(date_echeance: &str, reste: i64, jour: &str) -> i64 {
    if reste > 0 { jours_entre(date_echeance, jour).max(0) } else { 0 }
}

/// État du paiement à partir des échéances (nature, date, montant, reste).
fn etat(echeances: &[(NatureEcheance, String, i64, i64)], jour: &str) -> (i64, i64, EtatPaiement, i64) {
    let montant: i64 = echeances.iter().map(|e| e.2).sum();
    let reste: i64 = echeances.iter().map(|e| e.3).sum();
    let jours_retard = echeances.iter().map(|e| retard(&e.1, e.3, jour)).max().unwrap_or(0);
    let net_regle = echeances.iter().filter(|e| e.0 == NatureEcheance::Net).all(|e| e.3 == 0);
    let retenue_a_venir = echeances.iter().filter(|e| e.0 == NatureEcheance::Retenue && e.3 > 0).all(|e| e.1.as_str() >= jour);
    let etat = if reste == 0 {
        EtatPaiement::Payee
    } else if net_regle && retenue_a_venir && reste < montant {
        EtatPaiement::Retenue
    } else if reste == montant {
        EtatPaiement::NonPayee
    } else {
        EtatPaiement::Partielle
    };
    (montant - reste, reste, etat, jours_retard)
}

/// Paiement de chaque facture émise qui a des échéances (listes). Une facture émise sans
/// échéance (tout déduit) est payée ; une facture annulée n'a pas de paiement à suivre.
pub fn paiements_factures(conn: &Connection) -> Resultat<HashMap<i64, PaiementResume>> {
    let jour = aujourd_hui();
    let mut stmt =
        conn.prepare("SELECT document_id, nature, coalesce(date_report, date_echeance), montant, reste FROM echeances_restes ORDER BY document_id")?;
    let mut par_facture: HashMap<i64, Vec<(NatureEcheance, String, i64, i64)>> = HashMap::new();
    let lignes = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))))?;
    for l in lignes {
        let (id, e) = l?;
        par_facture.entry(id).or_default().push(e);
    }
    Ok(par_facture
        .into_iter()
        .map(|(id, e)| {
            let (regle, reste, etat, jours_retard) = etat(&e, &jour);
            (id, PaiementResume { regle, reste, etat, jours_retard })
        })
        .collect())
}

/// Paiement d'une facture émise (fiche) : ses échéances et ce qui les a réglées.
pub fn paiement_facture(conn: &Connection, facture_id: i64) -> Resultat<PaiementDocument> {
    let jour = aujourd_hui();
    let mut stmt = conn.prepare(
        "SELECT id, nature, date_echeance, montant, reste, date_report, motif_report, litige, motif_litige, remarque
           FROM echeances_restes WHERE document_id = ?1
          ORDER BY CASE nature WHEN 'net' THEN 0 ELSE 1 END",
    )?;
    let echeances: Vec<EcheanceDocument> = stmt
        .query_map([facture_id], |r| {
            let montant: i64 = r.get(3)?;
            let reste: i64 = r.get(4)?;
            let date_echeance: String = r.get(2)?;
            let date_report: Option<String> = r.get(5)?;
            Ok(EcheanceDocument {
                id: r.get(0)?,
                nature: r.get(1)?,
                jours_retard: retard(date_report.as_deref().unwrap_or(&date_echeance), reste, &jour),
                date_echeance,
                montant,
                regle: montant - reste,
                reste,
                date_report,
                motif_report: r.get(6)?,
                litige: r.get(7)?,
                motif_litige: r.get(8)?,
                remarque: r.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let tuples: Vec<_> =
        echeances.iter().map(|e| (e.nature, e.date_report.clone().unwrap_or_else(|| e.date_echeance.clone()), e.montant, e.reste)).collect();
    let (regle, reste, etat, jours_retard) = etat(&tuples, &jour);
    let mut stmt = conn.prepare(
        "SELECT a.id, a.date, a.credit_type, coalesce(a.reglement_id, a.avoir_id), coalesce(r.numero, av.numero),
                CASE WHEN a.credit_type = 'reglement' THEN m.libelle END, e.nature, a.montant
           FROM affectations a
           JOIN echeances_clients e ON e.id = a.echeance_id
           LEFT JOIN reglements_clients r ON r.id = a.reglement_id
           LEFT JOIN moyens_paiement m ON m.code = r.moyen
           LEFT JOIN documents_vente av ON av.id = a.avoir_id
          WHERE e.document_id = ?1 AND a.annulee_le IS NULL
          ORDER BY a.date, a.id",
    )?;
    let affectations = stmt
        .query_map([facture_id], |r| {
            Ok(AffectationDocument {
                id: r.get(0)?,
                date: r.get(1)?,
                origine: r.get(2)?,
                piece_id: r.get(3)?,
                piece_numero: r.get(4)?,
                moyen: r.get(5)?,
                nature: r.get(6)?,
                montant: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(PaiementDocument { regle, reste, etat, jours_retard, echeances, affectations })
}

/// Avoir émis : imputations et crédit restant au client.
pub fn credit_avoir(conn: &Connection, avoir_id: i64) -> Resultat<CreditAvoir> {
    let montant: i64 = conn.query_row("SELECT total_ttc FROM documents_vente WHERE id = ?1", [avoir_id], |r| r.get(0))?;
    let mut stmt = conn.prepare(
        "SELECT a.id, a.date, e.id, d.id, d.numero, e.nature, a.montant
           FROM affectations a
           JOIN echeances_clients e ON e.id = a.echeance_id
           JOIN documents_vente d ON d.id = e.document_id
          WHERE a.avoir_id = ?1 AND a.annulee_le IS NULL
          ORDER BY a.date, a.id",
    )?;
    let imputations: Vec<ImputationAvoir> = stmt
        .query_map([avoir_id], |r| {
            Ok(ImputationAvoir {
                id: r.get(0)?,
                date: r.get(1)?,
                echeance_id: r.get(2)?,
                facture_id: r.get(3)?,
                facture_numero: r.get(4)?,
                nature: r.get(5)?,
                montant: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    // Le crédit libre tient aussi compte des remboursements (étape 6B).
    let libre: i64 = conn.query_row("SELECT libre FROM credits_clients WHERE type = 'avoir' AND id = ?1", [avoir_id], |r| r.get(0))?;
    Ok(CreditAvoir { montant, impute: montant - libre, libre, imputations })
}

/// Acomptes reçus sur un devis ou une commande.
pub fn acomptes_recus(conn: &Connection, document_id: i64) -> Resultat<Vec<AcompteRecu>> {
    let mut stmt = conn.prepare(
        "SELECT r.id, r.numero, r.date, r.montant, c.libre
           FROM reglements_clients r JOIN credits_clients c ON c.type = 'reglement' AND c.id = r.id
          WHERE r.document_lie_id = ?1
          ORDER BY r.date, r.id",
    )?;
    let liste = stmt
        .query_map([document_id], |r| {
            Ok(AcompteRecu { id: r.get(0)?, numero: r.get(1)?, date: r.get(2)?, montant: r.get(3)?, libre: r.get(4)? })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(liste)
}

/// Échéances restant à payer, de tous les clients ou d'un seul, les plus anciennes d'abord.
/// `sauf_reglement` : les affectations de ce règlement ne comptent pas (sa modification).
pub fn echeances_ouvertes(conn: &Connection, client_id: Option<i64>, sauf_reglement: Option<i64>) -> Resultat<Vec<EcheanceOuverte>> {
    let jour = aujourd_hui();
    let sql = format!(
        "SELECT e.id, e.document_id, d.numero, d.date, e.nature, e.date_echeance, e.montant,
                e.reste + coalesce((SELECT sum(a.montant) FROM affectations a
                                     WHERE a.echeance_id = e.id AND a.reglement_id = ?2 AND a.annulee_le IS NULL), 0) AS reste,
                e.moyen_prevu, e.client_id, c.code, {nom}, d.objet, e.date_report, e.litige, e.motif_litige, e.remarque,
                (SELECT r.niveau FROM relances_lignes l JOIN relances r ON r.id = l.relance_id
                  WHERE l.echeance_id = e.id ORDER BY r.date DESC, r.id DESC LIMIT 1),
                (SELECT r.date FROM relances_lignes l JOIN relances r ON r.id = l.relance_id
                  WHERE l.echeance_id = e.id ORDER BY r.date DESC, r.id DESC LIMIT 1)
           FROM echeances_restes e
           JOIN documents_vente d ON d.id = e.document_id
           JOIN clients c ON c.id = e.client_id
          WHERE (?1 IS NULL OR e.client_id = ?1)
            AND e.reste + coalesce((SELECT sum(a.montant) FROM affectations a
                                     WHERE a.echeance_id = e.id AND a.reglement_id = ?2 AND a.annulee_le IS NULL), 0) > 0
          ORDER BY coalesce(e.date_report, e.date_echeance), d.date, e.document_id, CASE e.nature WHEN 'net' THEN 0 ELSE 1 END",
        nom = nom_client_sql("c"),
    );
    let mut stmt = conn.prepare(&sql)?;
    let liste = stmt
        .query_map(params![client_id, sauf_reglement], |r| {
            let montant: i64 = r.get(6)?;
            let reste: i64 = r.get(7)?;
            let date_echeance: String = r.get(5)?;
            let date_report: Option<String> = r.get(13)?;
            Ok(EcheanceOuverte {
                id: r.get(0)?,
                document_id: r.get(1)?,
                numero: r.get(2)?,
                date_document: r.get(3)?,
                nature: r.get(4)?,
                jours_retard: retard(date_report.as_deref().unwrap_or(&date_echeance), reste, &jour),
                date_report,
                litige: r.get(14)?,
                motif_litige: r.get(15)?,
                remarque: r.get(16)?,
                derniere_relance_niveau: r.get(17)?,
                derniere_relance_date: r.get(18)?,
                date_echeance,
                montant,
                regle: montant - reste,
                reste,
                moyen_prevu: r.get(8)?,
                client_id: r.get(9)?,
                client_code: r.get(10)?,
                client_nom: r.get(11)?,
                objet: r.get(12)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(liste)
}

/// Crédits libres (encaissements non affectés, avoirs non imputés) d'un client, ou de tous.
pub fn credits_libres(conn: &Connection, client_id: Option<i64>) -> Resultat<Vec<CreditLibre>> {
    let sql = format!(
        "SELECT k.type, k.id, k.numero, k.date, k.montant, k.libre, k.client_id, c.code, {nom}
           FROM credits_clients k JOIN clients c ON c.id = k.client_id
          WHERE (?1 IS NULL OR k.client_id = ?1) AND k.libre > 0
          ORDER BY k.date, k.type, k.id",
        nom = nom_client_sql("c")
    );
    let mut stmt = conn.prepare(&sql)?;
    let liste = stmt
        .query_map([client_id], |r| {
            Ok(CreditLibre {
                type_credit: r.get(0)?,
                id: r.get(1)?,
                numero: r.get(2)?,
                date: r.get(3)?,
                montant: r.get(4)?,
                libre: r.get(5)?,
                client_id: r.get(6)?,
                client_code: r.get(7)?,
                client_nom: r.get(8)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(liste)
}

/// Encours d'un client : reste dû sur ses échéances − crédits libres (encaissements non
/// affectés, avoirs non imputés). Retenues de garantie comprises.
pub fn encours(conn: &Connection, client_id: i64) -> Resultat<i64> {
    Ok(conn.query_row(
        "SELECT coalesce((SELECT sum(reste) FROM echeances_restes WHERE client_id = ?1), 0)
              - coalesce((SELECT sum(libre) FROM credits_clients WHERE client_id = ?1), 0)",
        [client_id],
        |r| r.get(0),
    )?)
}

/// Compte d'un client : échéances ouvertes, crédits libres, totaux et derniers règlements.
pub fn situation_client(conn: &Connection, client_id: i64) -> Resultat<SituationClient> {
    let jour = aujourd_hui();
    let echeances = echeances_ouvertes(conn, Some(client_id), None)?;
    let credits = credits_libres(conn, Some(client_id))?;
    let total_du: i64 = echeances.iter().map(|e| e.reste).sum();
    let echu: i64 = echeances.iter().filter(|e| e.date_report.as_deref().unwrap_or(&e.date_echeance) < jour.as_str()).map(|e| e.reste).sum();
    let credit_libre: i64 = credits.iter().map(|c| c.libre).sum();
    let encours_max: Option<i64> = conn.query_row("SELECT encours_max FROM clients WHERE id = ?1", [client_id], |r| r.get(0))?;
    let derniers_reglements = super::repo::lister(conn, Some(client_id), None)?.into_iter().take(10).collect();
    Ok(SituationClient {
        client_id,
        echeances,
        credits,
        total_du,
        echu,
        credit_libre,
        solde: total_du - credit_libre,
        encours_max,
        derniers_reglements,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(nature: NatureEcheance, date: &str, montant: i64, reste: i64) -> (NatureEcheance, String, i64, i64) {
        (nature, date.into(), montant, reste)
    }

    #[test]
    fn etats_du_paiement() {
        use NatureEcheance::*;
        let jour = "2026-12-13";
        assert_eq!(etat(&[e(Net, "2026-12-31", 1000, 1000)], jour), (0, 1000, EtatPaiement::NonPayee, 0));
        assert_eq!(etat(&[e(Net, "2026-12-01", 1000, 400)], jour), (600, 400, EtatPaiement::Partielle, 12));
        assert_eq!(etat(&[e(Net, "2026-12-01", 1000, 0)], jour), (1000, 0, EtatPaiement::Payee, 0));
        // Net réglé, retenue à libérer plus tard : « Payée, retenue à libérer ».
        assert_eq!(etat(&[e(Net, "2026-12-01", 950, 0), e(Retenue, "2027-12-01", 50, 50)], jour), (950, 50, EtatPaiement::Retenue, 0));
        // Retenue libérable et non payée : partielle et en retard.
        assert_eq!(etat(&[e(Net, "2025-12-01", 950, 0), e(Retenue, "2026-12-01", 50, 50)], jour), (950, 50, EtatPaiement::Partielle, 12));
        // Rien de réglé, retenue comprise : non payée.
        assert_eq!(etat(&[e(Net, "2026-12-20", 950, 950), e(Retenue, "2027-12-01", 50, 50)], jour).2, EtatPaiement::NonPayee);
    }
}
