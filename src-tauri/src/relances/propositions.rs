//! « Relances à faire » : pour chaque client, ses échéances en retard (hors litige), le niveau
//! suivant de chacune, et une relance proposée quand un délai est atteint. Règles : docs/relances.md.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{params, Connection, OptionalExtension};

use super::model::{DerniereRelance, EcheanceRelancee, NiveauRelance, ParametresRelances, Proposition};
use super::penalites::{interets, INDEMNITE_FORFAITAIRE};
use super::parametres;
use crate::error::{AppError, Resultat};
use crate::i18n::Langue;
use crate::reglements::echeances::jours_entre;
use crate::reglements::model::NatureEcheance;
use crate::reglements::statut::nom_client_sql;
use crate::tr;

/// Date + `jours` jours (ISO).
pub(crate) fn plus_jours(date: &str, jours: i64) -> String {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map(|d| (d + chrono::Duration::days(jours)).format("%Y-%m-%d").to_string())
        .unwrap_or_else(|_| date.to_string())
}

/// Une échéance en retard, telle que lue en base.
struct Ligne {
    echeance: EcheanceRelancee,
    litige: bool,
    client_id: i64,
    client_code: String,
    client_nom: String,
    professionnel: bool,
    suspendues: bool,
    motif_suspension: Option<String>,
}

fn lignes_en_retard(conn: &Connection, jour: &str, client: Option<i64>) -> Resultat<Vec<Ligne>> {
    let sql = format!(
        "SELECT e.id, e.document_id, d.numero, d.date, e.nature, coalesce(e.date_report, e.date_echeance), e.montant, e.reste, e.litige,
                e.client_id, c.code, {nom}, c.type <> 'particulier', c.relances_suspendues, c.motif_suspension,
                coalesce((SELECT max(r.niveau) FROM relances_lignes l JOIN relances r ON r.id = l.relance_id WHERE l.echeance_id = e.id), 0)
           FROM echeances_restes e
           JOIN documents_vente d ON d.id = e.document_id
           JOIN clients c ON c.id = e.client_id
          WHERE e.reste > 0 AND coalesce(e.date_report, e.date_echeance) < ?1 AND (?2 IS NULL OR e.client_id = ?2)
          ORDER BY e.client_id, coalesce(e.date_report, e.date_echeance), d.date, e.document_id",
        nom = nom_client_sql("c")
    );
    let mut stmt = conn.prepare(&sql)?;
    let lignes = stmt
        .query_map(params![jour, client], |r| {
            let montant: i64 = r.get(6)?;
            let reste: i64 = r.get(7)?;
            let date_echeance: String = r.get(5)?;
            Ok(Ligne {
                echeance: EcheanceRelancee {
                    echeance_id: r.get(0)?,
                    document_id: r.get(1)?,
                    numero: r.get(2)?,
                    date_document: r.get(3)?,
                    nature: r.get(4)?,
                    jours_retard: jours_entre(&date_echeance, jour).max(0),
                    date_echeance,
                    montant,
                    regle: montant - reste,
                    reste,
                    niveau_precedent: r.get(15)?,
                    penalites: 0,
                    indemnite: 0,
                },
                litige: r.get(8)?,
                client_id: r.get(9)?,
                client_code: r.get(10)?,
                client_nom: r.get(11)?,
                professionnel: r.get(12)?,
                suspendues: r.get(13)?,
                motif_suspension: r.get(14)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(lignes)
}

/// Dernière relance d'un client.
pub fn derniere_relance(conn: &Connection, client_id: i64) -> Resultat<Option<DerniereRelance>> {
    Ok(conn
        .query_row(
            "SELECT id, numero, date, niveau, canal FROM relances WHERE client_id = ?1 ORDER BY date DESC, id DESC LIMIT 1",
            [client_id],
            |r| Ok(DerniereRelance { id: r.get(0)?, numero: r.get(1)?, date: r.get(2)?, niveau: r.get(3)?, canal: r.get(4)? }),
        )
        .optional()?)
}

/// Email de relance d'un client : son contact principal, sinon son adresse.
pub fn email_client(conn: &Connection, client_id: i64) -> Resultat<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT coalesce(
                    (SELECT nullif(trim(ct.email), '') FROM contacts ct WHERE ct.client_id = ?1 AND ct.principal = 1),
                    (SELECT nullif(trim(ct.email), '') FROM contacts ct WHERE ct.client_id = ?1 ORDER BY ct.id LIMIT 1),
                    (SELECT nullif(trim(c.email), '') FROM clients c WHERE c.id = ?1))",
            [client_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten())
}

/// Paiements et imputations en vigueur d'une échéance : (date, montant).
fn paiements(conn: &Connection, echeance: i64) -> Resultat<Vec<(String, i64)>> {
    let mut stmt = conn.prepare("SELECT date, montant FROM affectations WHERE echeance_id = ?1 AND annulee_le IS NULL")?;
    let liste = stmt.query_map([echeance], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Construit la proposition d'un client au niveau `n` : montants, pénalités et indemnités.
#[allow(clippy::too_many_arguments)]
fn proposition(
    conn: &Connection,
    jour: &str,
    p: &ParametresRelances,
    n: &NiveauRelance,
    lignes: &[&Ligne],
    a_faire: bool,
    mut avertissements: Vec<String>,
) -> Resultat<Proposition> {
    let premiere = lignes[0];
    let reclamer = n.penalites && premiere.professionnel;
    let mut echeances: Vec<EcheanceRelancee> = Vec::new();
    let mut factures_indemnisees: BTreeSet<i64> = BTreeSet::new();
    for l in lignes {
        let mut e = l.echeance.clone();
        if reclamer {
            let montant = e.montant;
            e.penalites = interets(montant, &e.date_echeance, jour, &paiements(conn, e.echeance_id)?, p.taux_penalites);
            if p.indemnite && factures_indemnisees.insert(e.document_id) {
                e.indemnite = INDEMNITE_FORFAITAIRE;
            }
        }
        echeances.push(e);
    }
    let total_du: i64 = echeances.iter().map(|e| e.reste).sum();
    let penalites: i64 = echeances.iter().map(|e| e.penalites).sum();
    let indemnites: i64 = echeances.iter().map(|e| e.indemnite).sum();
    let email = email_client(conn, premiere.client_id)?;
    let canal = if n.canal == "email" && email.is_none() {
        avertissements.push(tr!("Pas d'adresse email pour ce client : relance par lettre."));
        "lettre".to_string()
    } else {
        n.canal.clone()
    };
    if premiere.suspendues {
        avertissements.push(match premiere.motif_suspension.as_deref() {
            Some(motif) => tr!("Les relances de ce client sont suspendues ({motif}).", motif = motif),
            None => tr!("Les relances de ce client sont suspendues."),
        });
    }
    Ok(Proposition {
        client_id: premiere.client_id,
        client_code: premiere.client_code.clone(),
        client_nom: premiere.client_nom.clone(),
        professionnel: premiere.professionnel,
        email,
        niveau: n.niveau,
        libelle_niveau: n.libelle.clone(),
        canal,
        echeances,
        total_du,
        penalites,
        indemnites,
        total_reclame: total_du + penalites + indemnites,
        date_limite: plus_jours(jour, p.delai_paiement_jours),
        derniere_relance: derniere_relance(conn, premiere.client_id)?,
        a_faire,
        avertissements,
    })
}

/// Relances à faire le `jour` : une proposition par client dont une échéance a atteint le délai
/// de son niveau suivant, si sa dernière relance est assez ancienne et que le reste dû atteint
/// le minimum. Clients suspendus et échéances en litige à part ; un client déjà mis en demeure
/// pour toutes ses échéances n'est plus proposé (contentieux).
pub fn a_faire(conn: &Connection, jour: &str) -> Resultat<Vec<Proposition>> {
    let p = parametres::lire(conn)?;
    let niveaux = parametres::niveaux(conn)?;
    let lignes = lignes_en_retard(conn, jour, None)?;
    let mut par_client: BTreeMap<i64, Vec<&Ligne>> = BTreeMap::new();
    for l in lignes.iter().filter(|l| !l.litige && !l.suspendues) {
        par_client.entry(l.client_id).or_default().push(l);
    }
    let mut propositions = Vec::new();
    for (client, lignes) in par_client {
        let derniere = derniere_relance(conn, client)?;
        if derniere.as_ref().is_some_and(|d| jours_entre(&d.date, jour) < p.intervalle_min_jours) {
            continue;
        }
        let total: i64 = lignes.iter().map(|l| l.echeance.reste).sum();
        if total < p.montant_minimum {
            continue;
        }
        // Niveau dû de chaque échéance : le suivant, si son délai est atteint.
        let du = lignes
            .iter()
            .filter(|l| l.echeance.niveau_precedent < 3)
            .filter_map(|l| {
                let suivant = l.echeance.niveau_precedent + 1;
                niveaux.iter().find(|n| n.niveau == suivant && l.echeance.jours_retard >= n.delai_jours).map(|_| suivant)
            })
            .max();
        let Some(niveau) = du else { continue };
        let n = niveaux.iter().find(|x| x.niveau == niveau).ok_or_else(|| AppError::base(tr!("Niveau de relance introuvable.")))?;
        propositions.push(proposition(conn, jour, &p, n, &lignes, true, Vec::new())?);
    }
    Ok(propositions)
}

/// Relance d'un client à la demande (« Relancer » sur sa fiche, ou niveau changé dans la
/// liste) : toutes ses échéances en retard hors litige, au niveau `niveau` ou au niveau suivant.
pub fn pour_client(conn: &Connection, jour: &str, client: i64, niveau: Option<i64>) -> Resultat<Proposition> {
    let p = parametres::lire(conn)?;
    let lignes = lignes_en_retard(conn, jour, Some(client))?;
    let hors_litige: Vec<&Ligne> = lignes.iter().filter(|l| !l.litige).collect();
    if hors_litige.is_empty() {
        let message = if lignes.is_empty() { tr!("Ce client n'a aucune facture en retard.") } else { tr!("Les factures en retard de ce client sont en litige.") };
        return Err(AppError::validation("clientId", message));
    }
    let suivant = hors_litige.iter().map(|l| (l.echeance.niveau_precedent + 1).min(3)).max().unwrap_or(1);
    let niveau = niveau.unwrap_or(suivant);
    let n = parametres::niveau(conn, niveau)?;
    let mut avertissements = Vec::new();
    if let Some(d) = derniere_relance(conn, client)?.filter(|d| jours_entre(&d.date, jour) < p.intervalle_min_jours) {
        let jours = jours_entre(&d.date, jour);
        avertissements.push(if jours > 1 {
            tr!("Dernière relance il y a {jours} jours ({numero}).", jours = jours, numero = d.numero)
        } else {
            tr!("Dernière relance il y a {jours} jour ({numero}).", jours = jours, numero = d.numero)
        });
    }
    let due = hors_litige.iter().any(|l| l.echeance.jours_retard >= n.delai_jours);
    proposition(conn, jour, &p, &n, &hors_litige, due, avertissements)
}

/// Numéro d'une facture relancée, avec la nature de son échéance dans `langue` :
/// « F2026-0001 », « F2026-0001 (retenue de garantie) ».
pub(crate) fn numero_avec_nature(langue: Langue, numero: &str, n: NatureEcheance) -> String {
    match n {
        NatureEcheance::Net => numero.to_string(),
        NatureEcheance::Retenue => tr!(langue; "{numero} (retenue de garantie)", numero = numero),
    }
}
