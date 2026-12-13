//! Échéances d'une facture émise et imputations faites à l'émission (avoirs, acomptes reçus).
//! Tout s'écrit dans la transaction d'émission, après le passage à l'état « émis ».

use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::commun::calcul::repartir_au_prorata;
use crate::error::Resultat;

/// La plus tardive de deux dates ISO.
pub(crate) fn plus_tardive(a: &str, b: &str) -> String {
    if a >= b { a.to_string() } else { b.to_string() }
}

/// Jours entre deux dates ISO (`b` − `a`), 0 si une date est invalide.
pub(crate) fn jours_entre(a: &str, b: &str) -> i64 {
    match (NaiveDate::parse_from_str(a, "%Y-%m-%d"), NaiveDate::parse_from_str(b, "%Y-%m-%d")) {
        (Ok(a), Ok(b)) => (b - a).num_days(),
        _ => 0,
    }
}

/// Crée les échéances d'une facture qui vient d'être émise : le net à payer à sa date
/// d'échéance, la retenue de garantie à sa date de libération. Puis affecte les acomptes reçus
/// sur son contrat (devis ou commande) et pas encore affectés.
pub fn creer_pour_facture(tx: &Transaction<'_>, facture_id: i64) -> Resultat<()> {
    let (client_id, date, date_echeance, date_retenue, net, retenue, moyen, contrat): (
        i64,
        String,
        Option<String>,
        Option<String>,
        i64,
        i64,
        Option<String>,
        Option<i64>,
    ) = tx.query_row(
        "SELECT d.client_id, d.date, d.date_echeance, d.date_echeance_retenue, d.net_a_payer, d.retenue_garantie,
                cp.moyen, d.contrat_id
           FROM documents_vente d LEFT JOIN conditions_paiement cp ON cp.id = d.condition_paiement_id
          WHERE d.id = ?1 AND d.type = 'facture' AND d.etat = 'emis'",
        [facture_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
    )?;
    let inserer = |nature: &str, echeance: &str, montant: i64| -> Resultat<()> {
        tx.execute(
            "INSERT INTO echeances_clients (document_id, client_id, nature, date_echeance, montant, moyen_prevu)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![facture_id, client_id, nature, echeance, montant, moyen],
        )?;
        Ok(())
    };
    if net > 0 {
        inserer("net", date_echeance.as_deref().unwrap_or(&date), net)?;
    }
    if retenue > 0 {
        let liberation = date_retenue.or_else(|| crate::ventes::emission::liberation_retenue(&date)).unwrap_or(date.clone());
        inserer("retenue", &liberation, retenue)?;
    }
    if let Some(contrat) = contrat {
        affecter_acomptes_recus(tx, facture_id, contrat, &date)?;
    }
    Ok(())
}

/// Échéances encore dues d'une facture : (id, reste), le net avant la retenue.
fn restes_facture(conn: &Connection, facture_id: i64) -> Resultat<Vec<(i64, i64)>> {
    let mut stmt = conn.prepare(
        "SELECT id, reste FROM echeances_restes WHERE document_id = ?1 AND reste > 0
          ORDER BY CASE nature WHEN 'net' THEN 0 ELSE 1 END",
    )?;
    let liste = stmt.query_map([facture_id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Acomptes reçus sur le contrat (ou sur le devis d'où vient la commande), encore libres,
/// affectés à la facture qui vient d'être émise, le plus ancien d'abord.
fn affecter_acomptes_recus(tx: &Transaction<'_>, facture_id: i64, contrat: i64, date_facture: &str) -> Resultat<()> {
    let mut stmt = tx.prepare(
        "SELECT c.id, c.libre, c.date FROM credits_clients c JOIN reglements_clients r ON r.id = c.id
          WHERE c.type = 'reglement' AND c.libre > 0
            AND (r.document_lie_id = ?1
                 OR r.document_lie_id IN (SELECT l.source_id FROM liens_documents l
                                           WHERE l.cible_type = 'commande_client' AND l.cible_id = ?1 AND l.source_type = 'devis'))
          ORDER BY c.date, c.id",
    )?;
    let recus: Vec<(i64, i64, String)> =
        stmt.query_map([contrat], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    for (reglement, mut libre, date) in recus {
        for (echeance, reste) in restes_facture(tx, facture_id)? {
            if libre == 0 {
                break;
            }
            let montant = libre.min(reste);
            affecter_reglement(tx, reglement, echeance, montant, &plus_tardive(&date, date_facture))?;
            libre -= montant;
        }
    }
    Ok(())
}

/// Affecte un encaissement à une échéance, avec la ventilation par taux de TVA.
pub(crate) fn affecter_reglement(tx: &Transaction<'_>, reglement: i64, echeance: i64, montant: i64, date: &str) -> Resultat<i64> {
    tx.execute(
        "INSERT INTO affectations (credit_type, reglement_id, debit_type, echeance_id, montant, date)
         VALUES ('reglement', ?1, 'echeance', ?2, ?3, ?4)",
        params![reglement, echeance, montant, date],
    )?;
    let id = tx.last_insert_rowid();
    let facture: i64 = tx.query_row("SELECT document_id FROM echeances_clients WHERE id = ?1", [echeance], |r| r.get(0))?;
    for v in ventiler(tx, facture, montant)? {
        tx.execute(
            "INSERT INTO affectations_tva (affectation_id, taux_tva_id, taux, montant_ttc, base_ht, tva)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, v.taux_tva_id, v.taux, v.montant_ttc, v.base_ht, v.tva],
        )?;
    }
    Ok(id)
}

/// Part d'un encaissement pour un taux de TVA.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartTva {
    pub taux_tva_id: Option<i64>,
    pub taux: i64,
    pub montant_ttc: i64,
    pub base_ht: i64,
    pub tva: i64,
}

/// Une ligne du récapitulatif de TVA de la facture : (taux id, taux, net HT, TVA).
pub type TauxFacture = (Option<i64>, i64, i64, i64);

/// Ventile `montant` au prorata du TTC de chaque taux de la facture, puis chaque part en HT
/// et TVA au prorata du net HT et de la TVA du taux (sans perdre de centime). Un taux dont le
/// TTC est négatif (acompte déduit à un autre taux) ne reçoit rien.
pub fn ventiler_montant(taux: &[TauxFacture], montant: i64) -> Vec<PartTva> {
    let poids: Vec<i64> = taux.iter().map(|(_, _, ht, tva)| (ht + tva).max(0)).collect();
    let parts = repartir_au_prorata(montant, &poids);
    taux.iter()
        .zip(parts)
        .filter(|(_, part)| *part != 0)
        .map(|(&(id, t, ht, tva), part)| {
            let hors_taxes = repartir_au_prorata(part, &[ht.max(0), tva.max(0)]);
            let (base_ht, tva) = if ht.max(0) + tva.max(0) == 0 { (part, 0) } else { (hors_taxes[0], hors_taxes[1]) };
            PartTva { taux_tva_id: id, taux: t, montant_ttc: part, base_ht, tva }
        })
        .collect()
}

fn ventiler(conn: &Connection, facture: i64, montant: i64) -> Resultat<Vec<PartTva>> {
    let mut stmt = conn.prepare("SELECT taux_tva_id, taux_tva, net_ht, tva FROM documents_vente_tva WHERE document_id = ?1 ORDER BY ordre")?;
    let taux: Vec<TauxFacture> =
        stmt.query_map([facture], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(ventiler_montant(&taux, montant))
}

/// Avoir qui vient d'être émis : imputé sur les échéances encore dues de sa facture (le net,
/// puis la retenue) ; le surplus reste au crédit du client.
pub fn imputer_avoir_emis(tx: &Transaction<'_>, avoir_id: i64) -> Resultat<()> {
    let (facture, ttc, date): (Option<i64>, i64, String) = tx.query_row(
        "SELECT facture_origine_id, total_ttc, date FROM documents_vente WHERE id = ?1 AND type = 'avoir' AND etat = 'emis'",
        [avoir_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let Some(facture) = facture else { return Ok(()) };
    let mut libre = ttc;
    for (echeance, reste) in restes_facture(tx, facture)? {
        if libre <= 0 {
            break;
        }
        let montant = libre.min(reste);
        imputer(tx, avoir_id, echeance, montant, &date)?;
        libre -= montant;
    }
    Ok(())
}

pub(crate) fn imputer(tx: &Transaction<'_>, avoir_id: i64, echeance: i64, montant: i64, date: &str) -> Resultat<()> {
    tx.execute(
        "INSERT INTO affectations (credit_type, avoir_id, debit_type, echeance_id, montant, date)
         VALUES ('avoir', ?1, 'echeance', ?2, ?3, ?4)",
        params![avoir_id, echeance, montant, date],
    )?;
    Ok(())
}

/// Date de la facture d'une échéance.
pub(crate) fn date_facture(conn: &Connection, echeance: i64) -> Resultat<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT d.date FROM echeances_clients e JOIN documents_vente d ON d.id = e.document_id WHERE e.id = ?1",
            [echeance],
            |r| r.get(0),
        )
        .optional()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mêmes cas que la documentation (docs/reglements.md) : fixtures/reglements/ventilation.json.
    #[test]
    fn ventilation_partagee() {
        let chemin = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/reglements/ventilation.json");
        let cas: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(chemin).unwrap()).unwrap();
        assert!(!cas.is_empty());
        for c in &cas {
            let taux: Vec<TauxFacture> = c["taux"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, t)| (Some(i as i64 + 1), t["taux"].as_i64().unwrap(), t["netHt"].as_i64().unwrap(), t["tva"].as_i64().unwrap()))
                .collect();
            let parts = ventiler_montant(&taux, c["montant"].as_i64().unwrap());
            let obtenu: Vec<serde_json::Value> = parts
                .iter()
                .map(|p| serde_json::json!({ "taux": p.taux, "ttc": p.montant_ttc, "ht": p.base_ht, "tva": p.tva }))
                .collect();
            assert_eq!(serde_json::Value::Array(obtenu), c["attendu"], "{}", c["description"]);
            let total: i64 = parts.iter().map(|p| p.montant_ttc).sum();
            assert_eq!(total, c["montant"].as_i64().unwrap(), "aucun centime perdu : {}", c["description"]);
            assert!(parts.iter().all(|p| p.base_ht + p.tva == p.montant_ttc));
        }
    }

    #[test]
    fn dates() {
        assert_eq!(jours_entre("2026-01-31", "2026-03-02"), 30);
        assert_eq!(jours_entre("2026-03-02", "2026-01-31"), -30);
        assert_eq!(plus_tardive("2026-01-02", "2026-01-01"), "2026-01-02");
    }
}
