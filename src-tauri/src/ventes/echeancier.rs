//! Échéancier de facturation d'un devis ou d'une commande : acomptes, situations et solde
//! prévus à des dates données. « Générer les factures prévisionnelles » crée une facture en
//! brouillon par échéance encore à facturer ; ces brouillons datés sont les factures
//! prévisionnelles. Supprimer le brouillon rend l'échéance de nouveau « à facturer ».

use rusqlite::{params, Connection, Row};

use super::model::{DemandeFacture, Echeance, EcheanceListe};
use super::transferts;
use super::validation::date_valide;
use super::{Etat, NatureFacture, TypeDocument};
use crate::commun::saisie::texte;
use crate::error::{AppError, Resultat};
use crate::tr;

fn erreur<T>(champ: impl Into<String>, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

const COLONNES: &str = "e.id, e.libelle, e.nature, e.pourcent, e.montant_ttc, e.date_prevue, e.condition_paiement_id,
                        e.facture_id, f.numero, f.etat";

fn echeance(r: &Row<'_>) -> rusqlite::Result<Echeance> {
    Ok(Echeance {
        id: r.get(0)?,
        libelle: r.get(1)?,
        nature: r.get(2)?,
        pourcent: r.get(3)?,
        montant_ttc: r.get(4)?,
        date_prevue: r.get(5)?,
        condition_paiement_id: r.get(6)?,
        facture_id: r.get(7)?,
        facture_numero: r.get(8)?,
        facture_etat: r.get::<_, Option<Etat>>(9)?,
    })
}

pub fn lire(conn: &Connection, document_id: i64) -> Resultat<Vec<Echeance>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLONNES} FROM echeances_facturation e LEFT JOIN documents_vente f ON f.id = e.facture_id
          WHERE e.document_id = ?1 ORDER BY e.ordre, e.id"
    ))?;
    let liste = stmt.query_map([document_id], echeance)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

fn verifier_contrat(conn: &Connection, document_id: i64) -> Resultat<()> {
    let (type_document, etat): (TypeDocument, Etat) =
        conn.query_row("SELECT type, etat FROM documents_vente WHERE id = ?1", [document_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    match (type_document, etat) {
        (TypeDocument::Devis, Etat::EnCours | Etat::EnAttente | Etat::Accepte) | (TypeDocument::CommandeClient, Etat::EnCours) => Ok(()),
        _ => erreur("documentId", tr!("Un échéancier se prépare sur un devis ou une commande en cours.")),
    }
}

/// Remplace les échéances encore à facturer ; celles déjà facturées restent telles quelles.
pub fn enregistrer(conn: &mut Connection, document_id: i64, echeances: Vec<Echeance>) -> Resultat<Vec<Echeance>> {
    let tx = conn.transaction()?;
    verifier_contrat(&tx, document_id)?;
    let existantes = lire(&tx, document_id)?;
    let facturees: Vec<i64> = existantes.iter().filter(|e| e.facture_id.is_some()).filter_map(|e| e.id).collect();
    let mut solde = 0;
    for (i, e) in echeances.iter().enumerate() {
        if e.id.is_some_and(|id| facturees.contains(&id)) {
            continue;
        }
        let champ = |nom: &str| format!("echeances.{i}.{nom}");
        if texte(Some(e.libelle.clone())).is_none() {
            return erreur(champ("libelle"), tr!("Échéance {numero} : le libellé est obligatoire.", numero = i + 1));
        }
        if !date_valide(&e.date_prevue) {
            return erreur(champ("datePrevue"), tr!("Échéance {numero} : date prévue invalide.", numero = i + 1));
        }
        match e.nature {
            NatureFacture::Acompte if e.pourcent.is_some() == e.montant_ttc.is_some() => {
                return erreur(champ("pourcent"), tr!("Échéance {numero} : un acompte a un pourcentage ou un montant.", numero = i + 1));
            }
            NatureFacture::Situation if e.pourcent.is_none() => {
                return erreur(champ("pourcent"), tr!("Échéance {numero} : indiquez l'avancement cumulé visé.", numero = i + 1));
            }
            NatureFacture::Standard => {
                return erreur(champ("nature"), tr!("Échéance {numero} : acompte, situation ou solde.", numero = i + 1));
            }
            NatureFacture::Solde => solde += 1,
            _ => {}
        }
        if e.pourcent.is_some_and(|p| !(1..=10_000).contains(&p)) {
            return erreur(champ("pourcent"), tr!("Échéance {numero} : le pourcentage va de 0,01 à 100 %.", numero = i + 1));
        }
        if e.montant_ttc.is_some_and(|m| m <= 0) {
            return erreur(champ("montantTtc"), tr!("Échéance {numero} : le montant doit être positif.", numero = i + 1));
        }
    }
    if solde > 1 {
        return erreur("echeances", tr!("Un échéancier n'a qu'une échéance de solde."));
    }
    tx.execute("DELETE FROM echeances_facturation WHERE document_id = ?1 AND facture_id IS NULL", [document_id])?;
    for (ordre, e) in echeances.iter().enumerate() {
        if e.id.is_some_and(|id| facturees.contains(&id)) {
            tx.execute("UPDATE echeances_facturation SET ordre = ?1 WHERE id = ?2", params![ordre as i64, e.id])?;
            continue;
        }
        let (pourcent, montant) = match e.nature {
            NatureFacture::Solde => (None, None),
            NatureFacture::Situation => (e.pourcent, None),
            _ => (e.pourcent, e.montant_ttc),
        };
        tx.execute(
            "INSERT INTO echeances_facturation (document_id, ordre, libelle, nature, pourcent, montant_ttc, date_prevue, condition_paiement_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![document_id, ordre as i64, e.libelle.trim(), e.nature, pourcent, montant, e.date_prevue, e.condition_paiement_id],
        )?;
    }
    tx.commit()?;
    lire(conn, document_id)
}

/// Crée une facture en brouillon (datée de l'échéance) pour chaque échéance encore à facturer.
pub fn generer(conn: &mut Connection, document_id: i64) -> Resultat<Vec<Echeance>> {
    let tx = conn.transaction()?;
    let a_facturer: Vec<Echeance> = lire(&tx, document_id)?.into_iter().filter(|e| e.facture_id.is_none()).collect();
    if a_facturer.is_empty() {
        return erreur("echeances", tr!("Toutes les échéances ont déjà leur facture."));
    }
    for e in &a_facturer {
        let demande = DemandeFacture {
            nature: e.nature,
            acompte_pourcent: e.pourcent.filter(|_| e.nature == NatureFacture::Acompte),
            acompte_montant_ttc: e.montant_ttc,
            avancement: e.pourcent.filter(|_| e.nature == NatureFacture::Situation),
            date: Some(e.date_prevue.clone()),
            condition_paiement_id: e.condition_paiement_id,
        };
        let facture = transferts::facturer_dans(&tx, document_id, &demande)
            .map_err(|err| AppError::validation("echeances", tr!("Échéance « {libelle} » : {erreur}", libelle = e.libelle, erreur = err)))?;
        tx.execute("UPDATE echeances_facturation SET facture_id = ?1 WHERE id = ?2", params![facture, e.id])?;
    }
    tx.commit()?;
    lire(conn, document_id)
}

/// Toutes les échéances (Ventes › Suivi › Échéancier de facturation).
pub fn lister(conn: &Connection) -> Resultat<Vec<EcheanceListe>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLONNES}, d.id, d.type, d.numero, d.client_nom
           FROM echeances_facturation e
           JOIN documents_vente d ON d.id = e.document_id
           LEFT JOIN documents_vente f ON f.id = e.facture_id
          ORDER BY e.date_prevue, d.id, e.ordre"
    ))?;
    let liste = stmt
        .query_map([], |r| {
            Ok(EcheanceListe {
                echeance: echeance(r)?,
                document_id: r.get(10)?,
                type_document: r.get(11)?,
                document_numero: r.get(12)?,
                client_nom: r.get(13)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}
