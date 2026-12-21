//! États des comptes clients (étape 6D) : relevé de compte d'une période, situation du compte,
//! balance âgée, liste des débiteurs. Tout est calculé « à une date » D :
//! - les factures et avoirs datés de D ou d'avant ;
//! - les règlements reçus à D ou avant, sauf ceux rejetés à D ou avant ;
//! - les affectations datées de D ou d'avant, sauf celles annulées à D ou avant (rejet).
//!
//! Un règlement annulé pour une erreur de saisie (rejeté à sa propre date) et une affectation
//! annulée à sa propre date (répartition corrigée) ne comptent donc à aucune date : le relevé ne
//! les montre pas.
//!
//! Le solde du relevé à une date est donc celui de la situation à la même date (test
//! `releve_et_situation_concordent`). Règles : docs/reglements.md.

use std::collections::{BTreeMap, HashMap};

use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension};

use super::echeances::jours_entre;
use super::model::{BalanceAgee, Debiteur, ElementSituation, LigneBalanceAgee, MouvementReleve, NatureEcheance, ReleveClient, SituationCompte};
use super::statut::nom_client_sql;
use crate::error::{AppError, Resultat};
use crate::i18n::{langue_interface, Langue};
use crate::relances::propositions::plus_jours;
use crate::tr;

/// Affectation (alias `a`) en vigueur à la date `?1`.
// i18n-ignorer : SQL
const EN_VIGUEUR: &str = "a.date <= ?1 AND (a.annulee_le IS NULL OR a.annulee_le > ?1)";

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

fn verifier_date(champ: &str, date: &str) -> Resultat<()> {
    if NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err() {
        return erreur(champ, tr!("Date invalide."));
    }
    Ok(())
}

/// Échéance restant due à une date.
#[derive(Debug, Clone)]
pub(crate) struct EcheanceAuJour {
    pub id: i64,
    pub document_id: i64,
    pub numero: Option<String>,
    pub date: String,
    pub nature: NatureEcheance,
    /// Échéance, reportée s'il y a lieu.
    pub echeance: String,
    pub montant: i64,
    pub reste: i64,
    pub client_id: i64,
    pub litige: bool,
}

/// Échéances restant dues à la date `au`, d'un client ou de tous, les plus anciennes d'abord.
/// Une échéance reportée compte à sa nouvelle date (quelle que soit la date de l'accord).
pub(crate) fn echeances_au(conn: &Connection, au: &str, client: Option<i64>) -> Resultat<Vec<EcheanceAuJour>> {
    let sql = format!(
        "SELECT * FROM (
            SELECT e.id, e.document_id, d.numero, d.date, e.nature, coalesce(e.date_report, e.date_echeance) AS echeance, e.montant,
                   e.montant - coalesce((SELECT sum(a.montant) FROM affectations a WHERE a.echeance_id = e.id AND {EN_VIGUEUR}), 0) AS reste,
                   e.client_id, e.litige
              FROM echeances_clients e JOIN documents_vente d ON d.id = e.document_id
             WHERE d.date <= ?1 AND (?2 IS NULL OR e.client_id = ?2))
          WHERE reste > 0
          ORDER BY echeance, date, document_id, CASE nature WHEN 'net' THEN 0 ELSE 1 END"
    );
    let mut stmt = conn.prepare(&sql)?;
    let liste = stmt
        .query_map(params![au, client], |r| {
            Ok(EcheanceAuJour {
                id: r.get(0)?,
                document_id: r.get(1)?,
                numero: r.get(2)?,
                date: r.get(3)?,
                nature: r.get(4)?,
                echeance: r.get(5)?,
                montant: r.get(6)?,
                reste: r.get(7)?,
                client_id: r.get(8)?,
                litige: r.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(liste)
}

/// Crédit libre à une date : règlement non affecté, avoir non imputé.
#[derive(Debug, Clone)]
pub(crate) struct CreditAuJour {
    pub type_credit: &'static str,
    pub id: i64,
    pub client_id: i64,
    pub date: String,
    pub numero: Option<String>,
    pub montant: i64,
    pub libre: i64,
}

/// Crédits libres à la date `au`, d'un client ou de tous, les plus anciens d'abord.
pub(crate) fn credits_au(conn: &Connection, au: &str, client: Option<i64>) -> Resultat<Vec<CreditAuJour>> {
    let sql = format!(
        "SELECT * FROM (
            SELECT 'reglement' AS type, r.id, r.client_id, r.date, r.numero, r.montant,
                   r.montant - coalesce((SELECT sum(a.montant) FROM affectations a
                                          WHERE a.reglement_id = r.id AND a.credit_type = 'reglement' AND {EN_VIGUEUR}), 0) AS libre
              FROM reglements_clients r
             WHERE r.sens = 'encaissement' AND r.date <= ?1 AND (r.date_rejet IS NULL OR r.date_rejet > ?1)
               AND (?2 IS NULL OR r.client_id = ?2)
            UNION ALL
            SELECT 'avoir', d.id, d.client_id, d.date, d.numero, d.total_ttc,
                   d.total_ttc - coalesce((SELECT sum(a.montant) FROM affectations a WHERE a.avoir_id = d.id AND {EN_VIGUEUR}), 0)
              FROM documents_vente d
             WHERE d.type = 'avoir' AND d.etat = 'emis' AND d.date <= ?1 AND (?2 IS NULL OR d.client_id = ?2))
          WHERE libre > 0
          ORDER BY date, type, id"
    );
    let mut stmt = conn.prepare(&sql)?;
    let liste = stmt
        .query_map(params![au, client], |r| {
            let t: String = r.get(0)?;
            Ok(CreditAuJour {
                type_credit: if t == "avoir" { "avoir" } else { "reglement" },
                id: r.get(1)?,
                client_id: r.get(2)?,
                date: r.get(3)?,
                numero: r.get(4)?,
                montant: r.get(5)?,
                libre: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(liste)
}

/// Ce qu'il faut savoir d'un client pour les états.
#[derive(Debug, Clone)]
struct InfosClient {
    code: String,
    nom: String,
    telephone: Option<String>,
    email: Option<String>,
    encours_max: Option<i64>,
    relances_suspendues: bool,
}

fn infos_clients(conn: &Connection) -> Resultat<HashMap<i64, InfosClient>> {
    let sql = format!(
        "SELECT c.id, c.code, {nom}, coalesce(nullif(trim(c.telephone), ''), nullif(trim(c.mobile), '')), nullif(trim(c.email), ''),
                c.encours_max, c.relances_suspendues
           FROM clients c",
        nom = nom_client_sql("c")
    );
    let mut stmt = conn.prepare(&sql)?;
    let liste = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                InfosClient {
                    code: r.get(1)?,
                    nom: r.get(2)?,
                    telephone: r.get(3)?,
                    email: r.get(4)?,
                    encours_max: r.get(5)?,
                    relances_suspendues: r.get(6)?,
                },
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(liste)
}

fn infos_client(conn: &Connection, client_id: i64) -> Resultat<(String, String)> {
    conn.query_row(&format!("SELECT c.code, {} FROM clients c WHERE c.id = ?1", nom_client_sql("c")), [client_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or_else(|| AppError::validation("clientId", tr!("Client introuvable.")))
}

// ---------------------------------------------------------------------------
// Relevé de compte
// ---------------------------------------------------------------------------

/// Moyen d'un règlement, avec le numéro et la banque d'un chèque.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Moyen<'a> {
    Cheque { reference: Option<&'a str>, banque: Option<&'a str> },
    Especes,
    Carte,
    Prelevement,
    Traite,
    Virement,
}

impl<'a> Moyen<'a> {
    /// Le moyen d'un règlement depuis son code (`cheque`, `especes`…) ; un numéro ou une banque
    /// vides sont ignorés.
    pub(crate) fn depuis(code: &str, reference: Option<&'a str>, banque: Option<&'a str>) -> Moyen<'a> {
        let rempli = |v: Option<&'a str>| v.filter(|t| !t.trim().is_empty());
        match code {
            "cheque" => Moyen::Cheque { reference: rempli(reference), banque: rempli(banque) },
            "especes" => Moyen::Especes,
            "carte" => Moyen::Carte,
            "prelevement" => Moyen::Prelevement,
            "traite" => Moyen::Traite,
            _ => Moyen::Virement,
        }
    }
}

/// Ligne d'un règlement reçu (relevé de compte, à l'écran ou imprimé) : « Règlement par chèque
/// n° 1234567 (Crédit Agricole) », « Règlement en espèces »… Une phrase entière par moyen, dans
/// `langue` : celle de l'interface à l'écran, celle du client sur le relevé.
pub(crate) fn libelle_reglement(langue: Langue, moyen: Moyen<'_>) -> String {
    match moyen {
        Moyen::Cheque { reference: Some(r), banque: Some(b) } => {
            tr!(langue, sens = "règlement client"; "Règlement par chèque n°\u{a0}{reference} ({banque})", reference = r, banque = b)
        }
        Moyen::Cheque { reference: Some(r), banque: None } => tr!(langue, sens = "règlement client"; "Règlement par chèque n°\u{a0}{reference}", reference = r),
        Moyen::Cheque { reference: None, banque: Some(b) } => tr!(langue, sens = "règlement client"; "Règlement par chèque ({banque})", banque = b),
        Moyen::Cheque { reference: None, banque: None } => tr!(langue, sens = "règlement client"; "Règlement par chèque"),
        Moyen::Especes => tr!(langue, sens = "règlement client"; "Règlement en espèces"),
        Moyen::Carte => tr!(langue, sens = "règlement client"; "Règlement par carte bancaire"),
        Moyen::Prelevement => tr!(langue, sens = "règlement client"; "Règlement par prélèvement"),
        Moyen::Traite => tr!(langue, sens = "règlement client"; "Règlement par traite"),
        Moyen::Virement => tr!(langue, sens = "règlement client"; "Règlement par virement"),
    }
}

/// Ligne d'un remboursement au client (relevé de compte), une phrase entière par moyen.
pub(crate) fn libelle_remboursement(langue: Langue, moyen: Moyen<'_>) -> String {
    match moyen {
        Moyen::Cheque { reference: Some(r), banque: Some(b) } => {
            tr!(langue; "Remboursement par chèque n°\u{a0}{reference} ({banque})", reference = r, banque = b)
        }
        Moyen::Cheque { reference: Some(r), banque: None } => tr!(langue; "Remboursement par chèque n°\u{a0}{reference}", reference = r),
        Moyen::Cheque { reference: None, banque: Some(b) } => tr!(langue; "Remboursement par chèque ({banque})", banque = b),
        Moyen::Cheque { reference: None, banque: None } => tr!(langue; "Remboursement par chèque"),
        Moyen::Especes => tr!(langue; "Remboursement en espèces"),
        Moyen::Carte => tr!(langue; "Remboursement par carte bancaire"),
        Moyen::Prelevement => tr!(langue; "Remboursement par prélèvement"),
        Moyen::Traite => tr!(langue; "Remboursement par traite"),
        Moyen::Virement => tr!(langue; "Remboursement par virement"),
    }
}

/// Ordre des mouvements d'un même jour : pièces dues, puis ce qui les règle, puis le reste.
fn ordre(nature: &str) -> u8 {
    match nature {
        "facture" => 0,
        "avoir" => 1,
        "reglement" => 2,
        "ecart" => 3,
        "remboursement" => 4,
        "rejet" => 5,
        _ => 6,
    }
}

fn mouvement(date: String, nature: &'static str, piece_id: Option<i64>, numero: Option<String>, libelle: String, debit: i64, credit: i64) -> MouvementReleve {
    MouvementReleve { date, nature, piece_id, numero, libelle, echeance: None, debit, credit, solde: 0 }
}

/// Tous les mouvements du compte d'un client jusqu'à la date `au`, dans l'ordre ; leurs libellés
/// dans `langue`.
fn mouvements(conn: &Connection, client_id: i64, au: &str, langue: Langue) -> Resultat<Vec<MouvementReleve>> {
    let mut liste: Vec<MouvementReleve> = Vec::new();

    // Factures émises : ce qui est dû (net à payer et retenue de garantie).
    let mut stmt = conn.prepare(
        "SELECT d.id, d.numero, d.date, d.objet,
                (SELECT sum(e.montant) FROM echeances_clients e WHERE e.document_id = d.id),
                (SELECT coalesce(e.date_report, e.date_echeance) FROM echeances_clients e WHERE e.document_id = d.id AND e.nature = 'net')
           FROM documents_vente d
          WHERE d.client_id = ?2 AND d.type = 'facture' AND d.etat = 'emis' AND d.date <= ?1",
    )?;
    let lignes = stmt.query_map(params![au, client_id], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<i64>>(4)?, r.get::<_, Option<String>>(5)?))
    })?;
    for l in lignes {
        let (id, numero, date, objet, montant, echeance) = l?;
        let Some(montant) = montant.filter(|m| *m > 0) else { continue };
        let libelle = match objet.filter(|o| !o.trim().is_empty()) {
            Some(o) => tr!(langue; "Facture : {objet}", objet = o.trim()),
            None => tr!(langue; "Facture"),
        };
        let mut m = mouvement(date, "facture", Some(id), numero, libelle, montant, 0);
        m.echeance = echeance;
        liste.push(m);
    }

    // Avoirs émis.
    let mut stmt = conn.prepare(
        "SELECT d.id, d.numero, d.date, d.objet, d.total_ttc FROM documents_vente d
          WHERE d.client_id = ?2 AND d.type = 'avoir' AND d.etat = 'emis' AND d.date <= ?1 AND d.total_ttc > 0",
    )?;
    let lignes = stmt.query_map(params![au, client_id], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, i64>(4)?))
    })?;
    for l in lignes {
        let (id, numero, date, objet, montant) = l?;
        let libelle = match objet.filter(|o| !o.trim().is_empty()) {
            Some(o) => tr!(langue, sens = "avoir (document)"; "Avoir : {objet}", objet = o.trim()),
            None => tr!(langue, sens = "avoir (document)"; "Avoir"),
        };
        liste.push(mouvement(date, "avoir", Some(id), numero, libelle, 0, montant));
    }

    // Règlements reçus, rejets, remboursements (pas ceux annulés pour une erreur de saisie).
    let mut stmt = conn.prepare(
        "SELECT r.id, r.numero, r.sens, r.date, r.moyen, r.montant, r.reference, r.banque_emettrice, r.date_rejet, r.motif_rejet
           FROM reglements_clients r
          WHERE r.client_id = ?2 AND r.date <= ?1 AND r.nature_rejet IS NOT 'erreur'",
    )?;
    let lignes = stmt.query_map(params![au, client_id], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, i64>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, Option<String>>(7)?,
            r.get::<_, Option<String>>(8)?,
            r.get::<_, Option<String>>(9)?,
        ))
    })?;
    for l in lignes {
        let (id, numero, sens, date, moyen, montant, reference, banque, date_rejet, motif_rejet) = l?;
        let moyen = Moyen::depuis(&moyen, reference.as_deref(), banque.as_deref());
        if sens == "remboursement" {
            liste.push(mouvement(date, "remboursement", Some(id), Some(numero), libelle_remboursement(langue, moyen), montant, 0));
            continue;
        }
        liste.push(mouvement(date, "reglement", Some(id), Some(numero.clone()), libelle_reglement(langue, moyen), 0, montant));
        if let Some(rejet) = date_rejet.filter(|d| d.as_str() <= au) {
            let libelle = match motif_rejet.filter(|m| !m.trim().is_empty()) {
                Some(m) => tr!(langue, sens = "règlement client"; "Règlement rejeté : {motif}", motif = m.trim()),
                None => tr!(langue, sens = "règlement client"; "Règlement rejeté (impayé)"),
            };
            liste.push(mouvement(rejet, "rejet", Some(id), Some(numero), libelle, montant, 0));
        }
    }

    // Écarts de règlement : un reste soldé (crédit), un trop-perçu abandonné (débit) ; annulés
    // avec leur règlement s'il est rejeté.
    let mut stmt = conn.prepare(
        "SELECT a.credit_type, a.montant, a.date, a.annulee_le, a.reglement_id, r.numero, d.numero
           FROM affectations a
           LEFT JOIN echeances_clients e ON e.id = a.echeance_id
           LEFT JOIN documents_vente d ON d.id = e.document_id
           LEFT JOIN reglements_clients r ON r.id = a.reglement_id
          WHERE a.date <= ?1 AND (a.annulee_le IS NULL OR a.annulee_le > a.date)
            AND ((a.credit_type = 'ecart' AND e.client_id = ?2) OR (a.debit_type = 'ecart' AND r.client_id = ?2))",
    )?;
    let lignes = stmt.query_map(params![au, client_id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<i64>>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, Option<String>>(6)?,
        ))
    })?;
    for l in lignes {
        let (credit_type, montant, date, annulee_le, reglement_id, reglement, facture) = l?;
        let solde_reste = credit_type == "ecart";
        let libelle = if solde_reste {
            tr!(langue, sens = "règlement client"; "Écart de règlement sur la facture {numero}", numero = facture.unwrap_or_default())
        } else {
            tr!(langue, sens = "règlement client"; "Trop-perçu passé en écart de règlement")
        };
        let (debit, credit) = if solde_reste { (0, montant) } else { (montant, 0) };
        liste.push(mouvement(date, "ecart", reglement_id, reglement.clone(), libelle, debit, credit));
        if let Some(annule) = annulee_le.filter(|d| d.as_str() <= au) {
            liste.push(mouvement(annule, "ecart_annule", reglement_id, reglement, tr!(langue, sens = "règlement client"; "Écart annulé (règlement rejeté)"), credit, debit));
        }
    }

    liste.sort_by(|a, b| {
        (a.date.as_str(), ordre(a.nature), a.numero.as_deref().unwrap_or(""), a.piece_id).cmp(&(
            b.date.as_str(),
            ordre(b.nature),
            b.numero.as_deref().unwrap_or(""),
            b.piece_id,
        ))
    });
    Ok(liste)
}

/// Relevé de compte d'un client du `du` au `au` : solde à la veille du `du`, mouvements de la
/// période avec le solde après chacun, solde au `au`. Libellés dans la langue de l'interface
/// (écran) ; le relevé imprimé prend la langue du client (`releve_dans`).
pub fn releve(conn: &Connection, client_id: i64, du: &str, au: &str) -> Resultat<ReleveClient> {
    releve_dans(conn, client_id, du, au, langue_interface())
}

/// Relevé de compte avec les libellés des mouvements dans `langue`.
pub(crate) fn releve_dans(conn: &Connection, client_id: i64, du: &str, au: &str, langue: Langue) -> Resultat<ReleveClient> {
    verifier_date("du", du)?;
    verifier_date("au", au)?;
    if du > au {
        return erreur("du", tr!("La période commence après sa fin."));
    }
    let (client_code, client_nom) = infos_client(conn, client_id)?;
    let mut solde_initial = 0;
    let mut periode = Vec::new();
    for m in mouvements(conn, client_id, au, langue)? {
        if m.date.as_str() < du {
            solde_initial += m.debit - m.credit;
        } else {
            periode.push(m);
        }
    }
    let mut solde = solde_initial;
    for m in &mut periode {
        solde += m.debit - m.credit;
        m.solde = solde;
    }
    Ok(ReleveClient {
        client_id,
        client_code,
        client_nom,
        du: du.to_string(),
        au: au.to_string(),
        solde_initial,
        total_debit: periode.iter().map(|m| m.debit).sum(),
        total_credit: periode.iter().map(|m| m.credit).sum(),
        mouvements: periode,
        solde_final: solde,
    })
}

// ---------------------------------------------------------------------------
// Situation de compte
// ---------------------------------------------------------------------------

/// Situation du compte d'un client à la date `au` : échéances restant dues (échues d'abord),
/// puis crédits libres en négatif.
pub fn situation(conn: &Connection, client_id: i64, au: &str) -> Resultat<SituationCompte> {
    verifier_date("au", au)?;
    let (client_code, client_nom) = infos_client(conn, client_id)?;
    let mut elements: Vec<ElementSituation> = echeances_au(conn, au, Some(client_id))?
        .into_iter()
        .map(|e| ElementSituation {
            type_element: "echeance",
            id: e.id,
            document_id: Some(e.document_id),
            numero: e.numero,
            date: e.date,
            nature: Some(e.nature),
            jours_retard: jours_entre(&e.echeance, au).max(0),
            date_echeance: Some(e.echeance),
            montant: e.montant,
            reste: e.reste,
            litige: e.litige,
        })
        .collect();
    let echu: i64 = elements.iter().filter(|e| e.jours_retard > 0).map(|e| e.reste).sum();
    let a_echoir: i64 = elements.iter().filter(|e| e.jours_retard == 0).map(|e| e.reste).sum();
    let credits = credits_au(conn, au, Some(client_id))?;
    let total_credits: i64 = credits.iter().map(|c| c.libre).sum();
    elements.extend(credits.into_iter().map(|c| ElementSituation {
        type_element: c.type_credit,
        id: c.id,
        document_id: (c.type_credit == "avoir").then_some(c.id),
        numero: c.numero,
        date: c.date,
        nature: None,
        date_echeance: None,
        montant: c.montant,
        reste: -c.libre,
        jours_retard: 0,
        litige: false,
    }));
    Ok(SituationCompte { client_id, client_code, client_nom, au: au.to_string(), elements, echu, a_echoir, credits: total_credits, solde: echu + a_echoir - total_credits })
}

// ---------------------------------------------------------------------------
// Balance âgée
// ---------------------------------------------------------------------------

/// Ajoute un reste dû à sa tranche d'ancienneté (jours après l'échéance).
fn ventiler(l: &mut LigneBalanceAgee, jours: i64, reste: i64) {
    match jours {
        j if j <= 0 => l.non_echu += reste,
        1..=30 => l.de1a30 += reste,
        31..=60 => l.de31a60 += reste,
        61..=90 => l.de61a90 += reste,
        _ => l.plus90 += reste,
    }
    l.du += reste;
}

fn ajouter(total: &mut LigneBalanceAgee, l: &LigneBalanceAgee) {
    total.non_echu += l.non_echu;
    total.de1a30 += l.de1a30;
    total.de31a60 += l.de31a60;
    total.de61a90 += l.de61a90;
    total.plus90 += l.plus90;
    total.du += l.du;
    total.credits += l.credits;
    total.solde += l.solde;
}

/// Balance âgée à la date `au` : par client, le reste dû par ancienneté du retard (non échu,
/// 1–30, 31–60, 61–90, plus de 90 jours), ses crédits libres et le solde. Clients par nom.
pub fn balance_agee(conn: &Connection, au: &str) -> Resultat<BalanceAgee> {
    verifier_date("au", au)?;
    let infos = infos_clients(conn)?;
    let mut par_client: BTreeMap<i64, LigneBalanceAgee> = BTreeMap::new();
    for e in echeances_au(conn, au, None)? {
        ventiler(par_client.entry(e.client_id).or_default(), jours_entre(&e.echeance, au), e.reste);
    }
    for c in credits_au(conn, au, None)? {
        par_client.entry(c.client_id).or_default().credits += c.libre;
    }
    let mut total = LigneBalanceAgee::default();
    let mut lignes: Vec<LigneBalanceAgee> = par_client
        .into_iter()
        .map(|(id, mut l)| {
            let i = infos.get(&id);
            l.client_id = id;
            l.client_code = i.map(|i| i.code.clone()).unwrap_or_default();
            l.client_nom = i.map(|i| i.nom.clone()).unwrap_or_default();
            l.solde = l.du - l.credits;
            ajouter(&mut total, &l);
            l
        })
        .collect();
    lignes.sort_by(|a, b| (a.client_nom.to_lowercase(), &a.client_code).cmp(&(b.client_nom.to_lowercase(), &b.client_code)));
    Ok(BalanceAgee { au: au.to_string(), lignes, total })
}

// ---------------------------------------------------------------------------
// Débiteurs
// ---------------------------------------------------------------------------

/// Clients qui doivent quelque chose à la date `au` : le plus d'échu d'abord, puis le plus dû.
pub fn debiteurs(conn: &Connection, au: &str) -> Resultat<Vec<Debiteur>> {
    verifier_date("au", au)?;
    let infos = infos_clients(conn)?;
    let echeances = echeances_au(conn, au, None)?;
    let mut credits: HashMap<i64, i64> = HashMap::new();
    for c in credits_au(conn, au, None)? {
        *credits.entry(c.client_id).or_default() += c.libre;
    }

    // Délai moyen de paiement sur les 12 mois avant `au` : jours entre la facture et
    // l'affectation du règlement, pondérés par les montants.
    let mut delais: HashMap<i64, i64> = HashMap::new();
    let mut stmt = conn.prepare(&format!(
        "SELECT e.client_id, sum(a.montant * CAST(julianday(a.date) - julianday(d.date) AS INTEGER)), sum(a.montant)
           FROM affectations a
           JOIN echeances_clients e ON e.id = a.echeance_id
           JOIN documents_vente d ON d.id = e.document_id
          WHERE a.credit_type = 'reglement' AND {EN_VIGUEUR} AND a.date > ?2
          GROUP BY e.client_id"
    ))?;
    let debut = plus_jours(au, -365);
    for l in stmt.query_map(params![au, debut], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))? {
        let (client, jours_montants, montants) = l?;
        if montants > 0 {
            delais.insert(client, (jours_montants as f64 / montants as f64).round() as i64);
        }
    }

    let mut derniers_reglements: HashMap<i64, String> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT client_id, max(date) FROM reglements_clients
          WHERE sens = 'encaissement' AND date <= ?1 AND (date_rejet IS NULL OR date_rejet > ?1)
          GROUP BY client_id",
    )?;
    for l in stmt.query_map([au], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (client, date) = l?;
        derniers_reglements.insert(client, date);
    }

    let mut dernieres_relances: HashMap<i64, (i64, String)> = HashMap::new();
    let mut stmt = conn.prepare("SELECT client_id, niveau, date FROM relances WHERE date <= ?1 ORDER BY date, id")?;
    for l in stmt.query_map([au], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))? {
        let (client, niveau, date) = l?;
        dernieres_relances.insert(client, (niveau, date));
    }

    let mut par_client: BTreeMap<i64, Vec<EcheanceAuJour>> = BTreeMap::new();
    for e in echeances {
        par_client.entry(e.client_id).or_default().push(e);
    }
    let mut liste: Vec<Debiteur> = par_client
        .into_iter()
        .map(|(id, ech)| {
            let i = infos.get(&id);
            let du: i64 = ech.iter().map(|e| e.reste).sum();
            let echu: i64 = ech.iter().filter(|e| jours_entre(&e.echeance, au) > 0).map(|e| e.reste).sum();
            let credits = credits.get(&id).copied().unwrap_or(0);
            let mut factures: Vec<i64> = ech.iter().map(|e| e.document_id).collect();
            factures.sort_unstable();
            factures.dedup();
            let relance = dernieres_relances.get(&id);
            Debiteur {
                client_id: id,
                client_code: i.map(|i| i.code.clone()).unwrap_or_default(),
                client_nom: i.map(|i| i.nom.clone()).unwrap_or_default(),
                telephone: i.and_then(|i| i.telephone.clone()),
                email: i.and_then(|i| i.email.clone()),
                du,
                echu,
                credits,
                solde: du - credits,
                nombre_factures: factures.len() as i64,
                plus_ancienne_echeance: ech.iter().map(|e| e.echeance.clone()).min(),
                retard_max: ech.iter().map(|e| jours_entre(&e.echeance, au)).max().unwrap_or(0).max(0),
                delai_moyen: delais.get(&id).copied(),
                dernier_reglement: derniers_reglements.get(&id).cloned(),
                derniere_relance_niveau: relance.map(|r| r.0),
                derniere_relance_date: relance.map(|r| r.1.clone()),
                encours_max: i.and_then(|i| i.encours_max),
                relances_suspendues: i.is_some_and(|i| i.relances_suspendues),
                litige: ech.iter().any(|e| e.litige),
            }
        })
        .collect();
    liste.sort_by(|a, b| b.echu.cmp(&a.echu).then(b.solde.cmp(&a.solde)).then(a.client_nom.to_lowercase().cmp(&b.client_nom.to_lowercase())));
    Ok(liste)
}
