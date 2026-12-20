//! Encaissements : saisie, affectation aux échéances, écarts, modification et suppression.
//! Imputation des avoirs. Règles : docs/reglements.md.

use std::collections::HashMap;

use chrono::NaiveDate;
use rusqlite::{named_params, params, Connection, OptionalExtension, Transaction};
use serde_json::json;

use super::echeances::{affecter_reglement, imputer, plus_tardive};
use super::model::{AffectationReglement, ParametresReglements, ReglementDetail, ReglementResume, SaisieAffectation, SaisieReglement};
use super::statut::nom_client_sql;
use crate::commun::audit::{self, ActionAudit};
use crate::commun::numerotation;
use crate::commun::saisie::texte;
use crate::parametres::exercices;
use crate::error::{AppError, Resultat};
use crate::commun::format;
use crate::i18n::{langue_interface, Langue};
use crate::ventes::repo::aujourd_hui;
use crate::tr;

/// Paiement en espèces au-delà duquel la loi l'interdit à un résident (art. L112-6 et D112-3
/// du Code monétaire et financier) : signalé, jamais refusé.
pub const PLAFOND_ESPECES: i64 = 100_000;

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

fn date_valide(texte: &str) -> bool {
    NaiveDate::parse_from_str(texte, "%Y-%m-%d").is_ok()
}

// ---------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------

fn select_resume() -> String {
    format!(
        "SELECT r.id, r.numero, r.date, r.client_id, c.code, {nom}, r.moyen, m.libelle, r.montant,
                coalesce((SELECT sum(a.montant) FROM affectations a
                           WHERE a.reglement_id = r.id AND a.credit_type = 'reglement' AND a.annulee_le IS NULL), 0),
                b.nom, r.reference, dl.numero, r.date_rejet,
                (SELECT group_concat(numero, ', ') FROM (
                    SELECT DISTINCT d.numero FROM affectations a
                      JOIN echeances_clients e ON e.id = a.echeance_id
                      JOIN documents_vente d ON d.id = e.document_id
                     WHERE a.reglement_id = r.id AND a.annulee_le IS NULL ORDER BY d.numero)),
                r.tireur, r.banque_emettrice, r.deposer_apres_le, r.remise_id, rc.numero, coalesce(rc.etat = 'validee', 0), rc.date
           FROM reglements_clients r
           JOIN clients c ON c.id = r.client_id
           JOIN moyens_paiement m ON m.code = r.moyen
           LEFT JOIN banques b ON b.id = r.banque_id
           LEFT JOIN documents_vente dl ON dl.id = r.document_lie_id
           LEFT JOIN remises_cheques rc ON rc.id = r.remise_id",
        nom = nom_client_sql("c")
    )
}

fn resume(r: &rusqlite::Row<'_>) -> rusqlite::Result<ReglementResume> {
    let montant: i64 = r.get(8)?;
    let affecte: i64 = r.get(9)?;
    let date_rejet: Option<String> = r.get(13)?;
    let factures: Option<String> = r.get(14)?;
    Ok(ReglementResume {
        id: r.get(0)?,
        numero: r.get(1)?,
        date: r.get(2)?,
        client_id: r.get(3)?,
        client_code: r.get(4)?,
        client_nom: r.get(5)?,
        moyen: r.get(6)?,
        moyen_libelle: r.get(7)?,
        montant,
        affecte,
        libre: if date_rejet.is_some() { 0 } else { montant - affecte },
        banque: r.get(10)?,
        reference: r.get(11)?,
        document_lie_numero: r.get(12)?,
        factures: factures.map(|f| f.split(", ").map(String::from).collect()).unwrap_or_default(),
        rejete: date_rejet.is_some(),
        date_rejet,
        tireur: r.get(15)?,
        banque_emettrice: r.get(16)?,
        deposer_apres_le: r.get(17)?,
        remise_id: r.get(18)?,
        remise_numero: r.get(19)?,
        remise_validee: r.get(20)?,
        date_remise: r.get(21)?,
    })
}

/// Encaissements, les plus récents d'abord : d'un client ou de tous, d'un moyen ou de tous.
pub fn lister(conn: &Connection, client_id: Option<i64>, moyen: Option<&str>) -> Resultat<Vec<ReglementResume>> {
    let sql = format!(
        "{} WHERE r.sens = 'encaissement' AND (?1 IS NULL OR r.client_id = ?1) AND (?2 IS NULL OR r.moyen = ?2)
          ORDER BY r.date DESC, r.id DESC",
        select_resume()
    );
    let mut stmt = conn.prepare(&sql)?;
    let liste = stmt.query_map(params![client_id, moyen], resume)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Résumés de règlements choisis (chèques d'un bordereau…).
pub(crate) fn resumes_ou(conn: &Connection, condition: &str, valeur: i64) -> Resultat<Vec<ReglementResume>> {
    let sql = format!("{} WHERE {condition} ORDER BY r.date, r.id", select_resume());
    let mut stmt = conn.prepare(&sql)?;
    let liste = stmt.query_map([valeur], resume)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<ReglementDetail> {
    let sql = format!("{} WHERE r.id = ?1 AND r.sens = 'encaissement'", select_resume());
    let resume = conn
        .query_row(&sql, [id], resume)
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Règlement introuvable.")))?;
    let (banque_id, document_lie_id, remarque, motif_rejet, cree_le, modifie_le) = conn.query_row(
        "SELECT banque_id, document_lie_id, remarque, motif_rejet, cree_le, modifie_le FROM reglements_clients WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
    )?;
    // Ce que le règlement solde (factures, écarts), sans les remboursements faits sur son crédit.
    let mut stmt = conn.prepare(
        "SELECT a.id, a.echeance_id, d.id, d.numero, e.nature, a.date, a.montant,
                (a.credit_type = 'ecart' OR a.debit_type = 'ecart') AS ecart
           FROM affectations a
           LEFT JOIN echeances_clients e ON e.id = a.echeance_id
           LEFT JOIN documents_vente d ON d.id = e.document_id
          WHERE a.reglement_id = ?1 AND a.annulee_le IS NULL AND a.debit_type <> 'remboursement'
          ORDER BY ecart, d.date, d.id, a.id",
    )?;
    let affectations = stmt
        .query_map([id], |r| {
            Ok(AffectationReglement {
                id: r.get(0)?,
                echeance_id: r.get(1)?,
                document_id: r.get(2)?,
                numero: r.get(3)?,
                nature: r.get(4)?,
                date: r.get(5)?,
                montant: r.get(6)?,
                ecart: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let rembourse: i64 = conn.query_row(
        "SELECT coalesce(sum(montant), 0) FROM affectations WHERE reglement_id = ?1 AND debit_type = 'remboursement' AND annulee_le IS NULL",
        [id],
        |r| r.get(0),
    )?;
    let ouvert = exercices::verifier_ouvert(conn, "date", &resume.date).is_ok();
    let mut avertissements = Vec::new();
    if resume.moyen == "especes" && resume.montant > PLAFOND_ESPECES {
        avertissements.push(avertissement_especes(langue_interface()));
    }
    let depose = resume.remise_validee;
    let affectable = resume.date_rejet.is_none() && ouvert;
    Ok(ReglementDetail {
        modifiable: affectable && !depose,
        affectable,
        depose,
        rembourse,
        resume,
        banque_id,
        document_lie_id,
        remarque,
        affectations,
        motif_rejet,
        avertissements,
        cree_le,
        modifie_le,
    })
}

fn avertissement_especes(langue: Langue) -> String {
    tr!(langue;
        "Paiement en espèces de plus de {montant} : interdit pour un client résidant en France (art. L112-6 du Code monétaire et financier).",
        montant = format::euros(langue, PLAFOND_ESPECES)
    )
}

// ---------------------------------------------------------------------------
// Réglages
// ---------------------------------------------------------------------------

pub fn lire_parametres(conn: &Connection) -> Resultat<ParametresReglements> {
    Ok(conn.query_row("SELECT ecart_max FROM parametres_reglements WHERE id = 1", [], |r| Ok(ParametresReglements { ecart_max: r.get(0)? }))?)
}

pub fn enregistrer_parametres(conn: &Connection, p: ParametresReglements) -> Resultat<ParametresReglements> {
    if !(0..=10_000).contains(&p.ecart_max) {
        return erreur("ecartMax", tr!("L'écart toléré va de 0 à 100,00 €."));
    }
    conn.execute("UPDATE parametres_reglements SET ecart_max = ?1 WHERE id = 1", [p.ecart_max])?;
    lire_parametres(conn)
}

// ---------------------------------------------------------------------------
// Enregistrement
// ---------------------------------------------------------------------------

/// Saisie nettoyée et contrôlée (hors affectations).
struct Controle {
    client_id: i64,
    banque_id: Option<i64>,
}

fn controler(conn: &Connection, s: &mut SaisieReglement) -> Resultat<Controle> {
    let Some(client_id) = s.client_id else { return erreur("clientId", tr!("Choisissez le client.")) };
    let existe: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM clients WHERE id = ?1)", [client_id], |r| r.get(0))?;
    if !existe {
        return erreur("clientId", tr!("Client introuvable."));
    }
    s.date = s.date.trim().to_string();
    if !date_valide(&s.date) {
        return erreur("date", tr!("Date invalide."));
    }
    if s.date > aujourd_hui() {
        return erreur("date", tr!("Un règlement ne peut pas être daté d'un jour à venir."));
    }
    exercices::verifier_ouvert(conn, "date", &s.date)?;
    let moyen: Option<bool> =
        conn.query_row("SELECT actif FROM moyens_paiement WHERE code = ?1", [&s.moyen], |r| r.get(0)).optional()?;
    match moyen {
        None => return erreur("moyen", tr!("Choisissez le moyen de paiement.")),
        Some(false) => return erreur("moyen", tr!("Ce moyen de paiement est désactivé (Préférences › Règlements).")),
        Some(true) => {}
    }
    if s.montant <= 0 {
        return erreur("montant", tr!("Le montant doit être positif."));
    }
    if s.montant > 100_000_000_000 {
        return erreur("montant", tr!("Montant trop élevé."));
    }
    s.reference = texte(s.reference.take());
    s.tireur = texte(s.tireur.take());
    s.banque_emettrice = texte(s.banque_emettrice.take());
    s.remarque = texte(s.remarque.take());
    s.deposer_apres_le = texte(s.deposer_apres_le.take());
    // Espèces : en caisse ; chèque : remis en banque par un bordereau (étape 6B).
    let banque_id = match s.moyen.as_str() {
        "especes" | "cheque" => None,
        _ => s.banque_id,
    };
    if let Some(b) = banque_id {
        let active: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM banques WHERE id = ?1 AND actif = 1)", [b], |r| r.get(0))?;
        if !active {
            return erreur("banqueId", tr!("Banque inconnue ou désactivée."));
        }
    }
    if s.moyen != "cheque" {
        s.tireur = None;
        s.banque_emettrice = None;
        s.deposer_apres_le = None;
    }
    if let Some(d) = &s.deposer_apres_le
        && !date_valide(d)
    {
        return erreur("deposerApresLe", tr!("Date invalide."));
    }
    if let Some(doc) = s.document_lie_id {
        let lie: Option<(String, i64)> =
            conn.query_row("SELECT type, client_id FROM documents_vente WHERE id = ?1", [doc], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        match lie {
            Some((t, c)) if (t == "devis" || t == "commande_client") && c == client_id => {}
            Some(_) => return erreur("documentLieId", tr!("Un acompte se rattache à un devis ou une commande de ce client.")),
            None => return erreur("documentLieId", tr!("Document introuvable.")),
        }
    }
    Ok(Controle { client_id, banque_id })
}

/// Contrôle les affectations et écarts d'un règlement par rapport aux échéances ouvertes
/// (`ouvertes` : id → (client, reste en ne comptant pas ce règlement)).
fn controler_affectations(conn: &Connection, s: &SaisieReglement, client_id: i64, reglement: Option<i64>, rembourse: i64) -> Resultat<()> {
    let ouvertes: HashMap<i64, (i64, i64)> = super::statut::echeances_ouvertes(conn, None, reglement)?
        .into_iter()
        .map(|e| (e.id, (e.client_id, e.reste)))
        .collect();
    let mut par_echeance: HashMap<i64, i64> = HashMap::new();
    for (i, a) in s.affectations.iter().enumerate() {
        if a.montant <= 0 {
            return erreur(&format!("affectations.{i}.montant"), tr!("Le montant affecté doit être positif."));
        }
        *par_echeance.entry(a.echeance_id).or_default() += a.montant;
    }
    let mut ecarts: HashMap<i64, i64> = HashMap::new();
    for (i, e) in s.ecarts.iter().enumerate() {
        if e.montant <= 0 {
            return erreur(&format!("ecarts.{i}.montant"), tr!("Un écart doit être positif."));
        }
        *ecarts.entry(e.echeance_id).or_default() += e.montant;
    }
    for echeance in par_echeance.keys().chain(ecarts.keys()) {
        let Some((client, reste)) = ouvertes.get(echeance) else {
            return erreur("affectations", tr!("Cette échéance est déjà réglée ou n'existe pas."));
        };
        if *client != client_id {
            return erreur("affectations", tr!("Une échéance d'un autre client ne peut pas être réglée par ce règlement."));
        }
        let total = par_echeance.get(echeance).copied().unwrap_or(0) + ecarts.get(echeance).copied().unwrap_or(0);
        if total > *reste {
            return erreur("affectations", tr!("Le montant affecté dépasse le reste dû ({reste}).", reste = format::euros(langue_interface(), *reste)));
        }
        if ecarts.contains_key(echeance) && total != *reste {
            return erreur("ecarts", tr!("Un écart solde l'échéance : le montant affecté et l'écart doivent faire le reste dû."));
        }
    }
    let affecte: i64 = par_echeance.values().sum();
    if s.ecart_excedent < 0 {
        return erreur("ecartExcedent", tr!("Un écart doit être positif."));
    }
    if affecte + s.ecart_excedent + rembourse > s.montant {
        let total = format::euros(langue_interface(), affecte + s.ecart_excedent + rembourse);
        let message = if rembourse > 0 {
            tr!(
                "Les affectations ({total}, dont {rembourse} remboursés au client) dépassent le montant du règlement.",
                total = total,
                rembourse = format::euros(langue_interface(), rembourse)
            )
        } else {
            tr!("Les affectations ({total}) dépassent le montant du règlement.", total = total)
        };
        return erreur("montant", message);
    }
    if s.ecart_excedent > 0 && affecte + s.ecart_excedent + rembourse != s.montant {
        return erreur("ecartExcedent", tr!("Le trop-perçu passé en écart est ce qui reste du règlement après les affectations."));
    }
    let ecart_total = ecarts.values().sum::<i64>() + s.ecart_excedent;
    let max = lire_parametres(conn)?.ecart_max;
    if ecart_total > max {
        return erreur(
            "ecarts",
            tr!(
                "Les écarts ({ecarts}) dépassent l'écart toléré ({max}, Préférences › Règlements) : établissez un avoir.",
                ecarts = format::euros(langue_interface(), ecart_total),
                max = format::euros(langue_interface(), max)
            ),
        );
    }
    Ok(())
}

/// Écrit les affectations et écarts d'un règlement (après avoir retiré les anciennes).
fn ecrire_affectations(tx: &Transaction<'_>, id: i64, s: &SaisieReglement) -> Resultat<()> {
    let date_facture = |echeance: i64| -> Resultat<String> {
        let d = super::echeances::date_facture(tx, echeance)?.unwrap_or_else(|| s.date.clone());
        Ok(plus_tardive(&s.date, &d))
    };
    for a in &s.affectations {
        affecter_reglement(tx, id, a.echeance_id, a.montant, &date_facture(a.echeance_id)?)?;
    }
    for e in &s.ecarts {
        tx.execute(
            "INSERT INTO affectations (credit_type, reglement_id, debit_type, echeance_id, montant, date)
             VALUES ('ecart', ?1, 'echeance', ?2, ?3, ?4)",
            params![id, e.echeance_id, e.montant, date_facture(e.echeance_id)?],
        )?;
    }
    if s.ecart_excedent > 0 {
        tx.execute(
            "INSERT INTO affectations (credit_type, reglement_id, debit_type, montant, date) VALUES ('reglement', ?1, 'ecart', ?2, ?3)",
            params![id, s.ecart_excedent, s.date],
        )?;
    }
    Ok(())
}

fn details_audit(s: &SaisieReglement, numero: &str) -> serde_json::Value {
    json!({
        "numero": numero,
        "date": s.date,
        "moyen": s.moyen,
        "montant": s.montant,
        "affectations": s.affectations.iter().map(|a| json!({ "echeanceId": a.echeance_id, "montant": a.montant })).collect::<Vec<_>>(),
        "ecarts": s.ecarts.iter().map(|a| json!({ "echeanceId": a.echeance_id, "montant": a.montant })).collect::<Vec<_>>(),
        "ecartExcedent": s.ecart_excedent,
    })
}

pub fn creer(conn: &mut Connection, mut s: SaisieReglement) -> Resultat<ReglementDetail> {
    let c = controler(conn, &mut s)?;
    controler_affectations(conn, &s, c.client_id, None, 0)?;
    let tx = conn.transaction()?;
    let numero = numerotation::prochain_numero(&tx, "reglement_client", &s.date)?;
    tx.execute(
        "INSERT INTO reglements_clients (numero, client_id, date, moyen, montant, banque_id, reference, tireur, banque_emettrice,
                                         deposer_apres_le, document_lie_id, remarque)
         VALUES (:numero, :client, :date, :moyen, :montant, :banque, :reference, :tireur, :emettrice, :deposer, :lie, :remarque)",
        named_params! {
            ":numero": numero, ":client": c.client_id, ":date": s.date, ":moyen": s.moyen, ":montant": s.montant,
            ":banque": c.banque_id, ":reference": s.reference, ":tireur": s.tireur, ":emettrice": s.banque_emettrice,
            ":deposer": s.deposer_apres_le, ":lie": s.document_lie_id, ":remarque": s.remarque,
        },
    )?;
    let id = tx.last_insert_rowid();
    ecrire_affectations(&tx, id, &s)?;
    audit::tracer(&tx, "reglement", id, ActionAudit::Creation, Some(&details_audit(&s, &numero)))?;
    tx.commit()?;
    lire(conn, id)
}

/// Ce qui décide de ce qu'on peut encore faire d'un encaissement.
struct EtatReglement {
    numero: String,
    date: String,
    /// Chèque sur un bordereau validé : seule sa répartition change.
    depose: bool,
    remise_numero: Option<String>,
    /// Crédit déjà remboursé au client.
    rembourse: i64,
}

/// Un règlement rejeté, ou daté dans un exercice clôturé, ne change plus.
fn etat_reglement(conn: &Connection, id: i64) -> Resultat<EtatReglement> {
    let (numero, date, rejet, depose, remise_numero): (String, String, Option<String>, bool, Option<String>) = conn
        .query_row(
            "SELECT r.numero, r.date, r.date_rejet, coalesce(rc.etat = 'validee', 0), rc.numero
               FROM reglements_clients r LEFT JOIN remises_cheques rc ON rc.id = r.remise_id
              WHERE r.id = ?1 AND r.sens = 'encaissement'",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Règlement introuvable.")))?;
    if rejet.is_some() {
        return erreur("id", tr!("Ce règlement a été rejeté : il ne se modifie plus."));
    }
    exercices::verifier_ouvert(conn, "date", &date)?;
    let rembourse: i64 = conn.query_row(
        "SELECT coalesce(sum(montant), 0) FROM affectations WHERE reglement_id = ?1 AND debit_type = 'remboursement' AND annulee_le IS NULL",
        [id],
        |r| r.get(0),
    )?;
    Ok(EtatReglement { numero, date, depose, remise_numero, rembourse })
}

pub fn modifier(conn: &mut Connection, id: i64, mut s: SaisieReglement) -> Resultat<ReglementDetail> {
    let etat = etat_reglement(conn, id)?;
    let c = controler(conn, &mut s)?;
    if etat.depose {
        // Chèque remis en banque : le règlement lui-même est figé, sa répartition ne l'est pas.
        let (client, date, moyen, montant, reference, tireur, emettrice, deposer): (
            i64,
            String,
            String,
            i64,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        ) = conn.query_row(
            "SELECT client_id, date, moyen, montant, reference, tireur, banque_emettrice, deposer_apres_le FROM reglements_clients WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
        )?;
        let inchange = client == c.client_id
            && date == s.date
            && moyen == s.moyen
            && montant == s.montant
            && reference == s.reference
            && tireur == s.tireur
            && emettrice == s.banque_emettrice
            && deposer == s.deposer_apres_le;
        if !inchange {
            return erreur(
                "montant",
                tr!(
                    "Ce chèque est remis en banque (bordereau {bordereau}) : seule sa répartition sur les factures peut changer.",
                    bordereau = etat.remise_numero.unwrap_or_default()
                ),
            );
        }
    }
    controler_affectations(conn, &s, c.client_id, Some(id), etat.rembourse)?;
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM affectations WHERE reglement_id = ?1 AND annulee_le IS NULL AND debit_type <> 'remboursement'", [id])?;
    if etat.depose {
        tx.execute(
            "UPDATE reglements_clients SET document_lie_id = ?1, remarque = ?2, modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?3",
            params![s.document_lie_id, s.remarque, id],
        )?;
    } else {
        tx.execute(
            "UPDATE reglements_clients SET client_id = :client, date = :date, moyen = :moyen, montant = :montant, banque_id = :banque,
                    reference = :reference, tireur = :tireur, banque_emettrice = :emettrice, deposer_apres_le = :deposer,
                    document_lie_id = :lie, remarque = :remarque, modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
                    -- Plus un chèque : il quitte son bordereau en préparation.
                    remise_id = CASE WHEN :moyen = 'cheque' THEN remise_id END
              WHERE id = :id",
            named_params! {
                ":client": c.client_id, ":date": s.date, ":moyen": s.moyen, ":montant": s.montant,
                ":banque": c.banque_id, ":reference": s.reference, ":tireur": s.tireur, ":emettrice": s.banque_emettrice,
                ":deposer": s.deposer_apres_le, ":lie": s.document_lie_id, ":remarque": s.remarque, ":id": id,
            },
        )?;
    }
    ecrire_affectations(&tx, id, &s)?;
    audit::tracer(&tx, "reglement", id, ActionAudit::Modification, Some(&details_audit(&s, &etat.numero)))?;
    tx.commit()?;
    lire(conn, id)
}

pub fn supprimer(conn: &mut Connection, id: i64) -> Resultat<()> {
    let etat = etat_reglement(conn, id)?;
    if etat.depose {
        return erreur("id", tr!("Ce chèque est remis en banque (bordereau {bordereau}) : il ne se supprime pas.", bordereau = etat.remise_numero.unwrap_or_default()));
    }
    if etat.rembourse > 0 {
        return erreur("id", tr!("Une partie de ce règlement a été remboursée au client : supprimez d'abord le remboursement."));
    }
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM reglements_clients WHERE id = ?1", [id])?;
    audit::tracer(&tx, "reglement", id, ActionAudit::Suppression, Some(&json!({ "numero": etat.numero, "date": etat.date })))?;
    tx.commit()?;
    Ok(())
}

/// Règlement rejeté (chèque impayé, prélèvement refusé…) : ses affectations sont annulées à la
/// date du rejet, les factures qu'il réglait redeviennent dues. Possible après la remise en
/// banque ; définitif. Un chèque encore sur un bordereau en préparation le quitte.
pub fn rejeter(conn: &mut Connection, id: i64, date: &str, motif: Option<String>) -> Resultat<ReglementDetail> {
    let etat = etat_reglement(conn, id)?;
    let date = date.trim();
    if !date_valide(date) {
        return erreur("dateRejet", tr!("Date invalide."));
    }
    if date > aujourd_hui().as_str() {
        return erreur("dateRejet", tr!("Un rejet ne peut pas être daté d'un jour à venir."));
    }
    if date < etat.date.as_str() {
        return erreur("dateRejet", tr!("Un règlement ne peut pas être rejeté avant d'avoir été reçu."));
    }
    exercices::verifier_ouvert(conn, "dateRejet", date)?;
    if etat.rembourse > 0 {
        return erreur("id", tr!("Une partie de ce règlement a été remboursée au client : supprimez d'abord le remboursement."));
    }
    let motif = texte(motif);
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE affectations SET annulee_le = ?1 WHERE reglement_id = ?2 AND annulee_le IS NULL",
        params![date, id],
    )?;
    if !etat.depose {
        tx.execute("UPDATE reglements_clients SET remise_id = NULL WHERE id = ?1", [id])?;
    }
    tx.execute(
        "UPDATE reglements_clients SET date_rejet = ?1, motif_rejet = ?2, modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?3",
        params![date, motif, id],
    )?;
    audit::tracer(
        &tx,
        "reglement",
        id,
        ActionAudit::Modification,
        Some(&json!({ "action": "rejeter", "numero": etat.numero, "dateRejet": date, "motif": motif })),
    )?;
    tx.commit()?;
    lire(conn, id)
}

// ---------------------------------------------------------------------------
// Avoirs
// ---------------------------------------------------------------------------

/// Remplace les imputations d'un avoir émis (sur les échéances de ses factures ou d'autres
/// factures du même client) ; ce qui n'est pas imputé reste au crédit du client.
pub fn imputer_avoir(conn: &mut Connection, avoir_id: i64, imputations: Vec<SaisieAffectation>) -> Resultat<()> {
    let (client_id, ttc, date, numero): (i64, i64, String, Option<String>) = conn
        .query_row(
            "SELECT client_id, total_ttc, date, numero FROM documents_vente WHERE id = ?1 AND type = 'avoir' AND etat = 'emis'",
            [avoir_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Seul un avoir émis s'impute sur une facture.")))?;
    // Restes en ne comptant pas les imputations actuelles de cet avoir.
    let mut restes: HashMap<i64, (i64, i64)> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT e.id, e.client_id, e.reste + coalesce((SELECT sum(a.montant) FROM affectations a
                                                       WHERE a.echeance_id = e.id AND a.avoir_id = ?1 AND a.annulee_le IS NULL), 0)
           FROM echeances_restes e WHERE e.client_id = ?2",
    )?;
    for r in stmt.query_map(params![avoir_id, client_id], |r| Ok((r.get::<_, i64>(0)?, (r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))))? {
        let (id, v) = r?;
        restes.insert(id, v);
    }
    drop(stmt);
    let mut par_echeance: HashMap<i64, i64> = HashMap::new();
    for (i, a) in imputations.iter().enumerate() {
        if a.montant <= 0 {
            return erreur(&format!("imputations.{i}.montant"), tr!("Le montant imputé doit être positif."));
        }
        *par_echeance.entry(a.echeance_id).or_default() += a.montant;
    }
    for (echeance, montant) in &par_echeance {
        match restes.get(echeance) {
            Some((_, reste)) if montant <= reste => {}
            Some((_, reste)) => return erreur("imputations", tr!("Le montant imputé dépasse le reste dû ({reste}).", reste = format::euros(langue_interface(), *reste))),
            None => return erreur("imputations", tr!("Échéance introuvable pour ce client.")),
        }
    }
    // Le crédit déjà remboursé (étape 6B) n'est plus disponible.
    let rembourse: i64 = conn.query_row(
        "SELECT coalesce(sum(montant), 0) FROM affectations WHERE avoir_id = ?1 AND debit_type <> 'echeance' AND annulee_le IS NULL",
        [avoir_id],
        |r| r.get(0),
    )?;
    let total: i64 = par_echeance.values().sum();
    if total + rembourse > ttc {
        return erreur("imputations", tr!("Les imputations dépassent le crédit disponible de l'avoir ({credit}).", credit = format::euros(langue_interface(), ttc - rembourse)));
    }
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM affectations WHERE avoir_id = ?1 AND debit_type = 'echeance' AND annulee_le IS NULL", [avoir_id])?;
    for a in &imputations {
        let d = super::echeances::date_facture(&tx, a.echeance_id)?.unwrap_or_else(|| date.clone());
        imputer(&tx, avoir_id, a.echeance_id, a.montant, &plus_tardive(&date, &d))?;
    }
    audit::tracer(
        &tx,
        "avoir",
        avoir_id,
        ActionAudit::Modification,
        Some(&json!({
            "action": "imputer",
            "numero": numero,
            "imputations": imputations.iter().map(|a| json!({ "echeanceId": a.echeance_id, "montant": a.montant })).collect::<Vec<_>>(),
        })),
    )?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avertissement_especes_dans_la_langue_de_l_interface() {
        assert!(avertissement_especes(Langue::Fr).contains("plus de 1\u{202f}000,00 € :"), "{}", avertissement_especes(Langue::Fr));
        let anglais = avertissement_especes(Langue::EnGb);
        assert!(anglais.contains("€1,000.00"), "{anglais}");
        assert!(!anglais.contains("1\u{202f}000,00"), "{anglais}");
        assert!(avertissement_especes(Langue::EsEs).contains("1000,00 €"));
    }
}
