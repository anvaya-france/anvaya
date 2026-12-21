//! Totaux d'une période et clôtures automatiques (BOI-TVA-DECLA-30-10-30 § 170).
//!
//! - **Totaux d'une période** (sur demande : écran, contrôle) : chiffre d'affaires par taux de
//!   TVA, encaissements par moyen de paiement, remboursements, rejets, total perpétuel. Deux
//!   bases : la date des pièces (ce que dit la comptabilité), ou la date d'enregistrement dans le
//!   journal scellé (ce qui ne bouge plus après coup).
//! - **Clôtures** : à l'ouverture d'une base, chaque jour d'activité, chaque mois et chaque
//!   exercice écoulés (à défaut d'exercice : chaque année civile) reçoivent un enregistrement
//!   `cloture` avec leurs totaux, calculés sur le journal (date d'enregistrement) : rien ne peut
//!   s'y ajouter ensuite. Les trois échéances du § 170 (journalière, mensuelle, annuelle ou par
//!   exercice) sont donc tenues, sans dépendre de la tolérance accordée aux logiciels de
//!   facturation (totaux d'une période sur demande, que anvaya fournit aussi). Chaque clôture
//!   porte les totaux de sa période, le cumul depuis l'ouverture de l'exercice (« cumul du grand
//!   total de la période ») et les totaux perpétuels.

use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};

use super::scellement::{self, Totaux};
use crate::error::{AppError, Resultat};
use crate::tr;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TotalTaux {
    /// Taux en centièmes de pour cent (2000 = 20 %).
    pub taux: i64,
    pub ht: i64,
    pub tva: i64,
    pub ttc: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TotalMoyen {
    pub moyen: String,
    pub montant: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TotauxPeriode {
    pub du: String,
    pub au: String,
    /// `piece` (date des pièces) ou `enregistrement` (date du journal scellé).
    pub base: String,
    pub factures: i64,
    pub avoirs: i64,
    /// Factures moins avoirs.
    pub ventes_ht: i64,
    pub ventes_tva: i64,
    pub ventes_ttc: i64,
    pub par_taux: Vec<TotalTaux>,
    /// Règlements reçus (hors annulés pour erreur), remboursements, rejets (impayés).
    pub encaisse: i64,
    pub rembourse: i64,
    pub rejete: i64,
    /// Annulations pour erreur enregistrées dans la période (pour information).
    pub annulations: i64,
    /// Reçu − remboursé − rejeté.
    pub encaissements_nets: i64,
    pub par_moyen: Vec<TotalMoyen>,
    /// Totaux perpétuels du journal à la fin de la période.
    pub total_perpetuel: Totaux,
}

fn verifier_dates(du: &str, au: &str) -> Resultat<()> {
    let ok = |d: &str| NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok();
    if !ok(du) || !ok(au) {
        return Err(AppError::validation("du", tr!("Date invalide.")));
    }
    if du > au {
        return Err(AppError::validation("au", tr!("La fin de la période précède son début.")));
    }
    Ok(())
}

fn ajouter_taux(par_taux: &mut BTreeMap<i64, TotalTaux>, taux: i64, ht: i64, tva: i64) {
    let t = par_taux.entry(taux).or_insert_with(|| TotalTaux { taux, ..Default::default() });
    t.ht += ht;
    t.tva += tva;
    t.ttc += ht + tva;
}

fn ajouter_moyen(par_moyen: &mut BTreeMap<String, i64>, moyen: &str, montant: i64) {
    *par_moyen.entry(moyen.to_string()).or_default() += montant;
}

/// Totaux perpétuels du journal au soir du `au` (date locale).
fn perpetuel_au(conn: &Connection, au: &str) -> Resultat<Totaux> {
    Ok(conn
        .query_row(
            "SELECT total_ventes, total_ventes_absolu, total_encaissements, total_encaissements_absolu FROM journal_scelle
              WHERE date(horodatage, 'localtime') <= ?1 ORDER BY numero DESC LIMIT 1",
            [au],
            |r| Ok(Totaux { ventes: r.get(0)?, ventes_absolu: r.get(1)?, encaissements: r.get(2)?, encaissements_absolu: r.get(3)? }),
        )
        .optional()?
        .unwrap_or_default())
}

/// Totaux du `du` au `au` (inclus), d'après la date des pièces.
pub fn par_date_de_piece(conn: &Connection, du: &str, au: &str) -> Resultat<TotauxPeriode> {
    verifier_dates(du, au)?;
    let mut t = TotauxPeriode { du: du.into(), au: au.into(), base: "piece".into(), ..Default::default() };
    let mut par_taux = BTreeMap::new();
    let ventes: Vec<(i64, String, i64, i64, i64)> = conn
        .prepare("SELECT id, type, total_ht, total_tva, total_ttc FROM documents_vente WHERE type IN ('facture', 'avoir') AND etat = 'emis' AND date BETWEEN ?1 AND ?2")?
        .query_map(params![du, au], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, type_document, ht, tva, ttc) in ventes {
        let signe = if type_document == "avoir" { -1 } else { 1 };
        if signe > 0 {
            t.factures += 1;
        } else {
            t.avoirs += 1;
        }
        t.ventes_ht += signe * ht;
        t.ventes_tva += signe * tva;
        t.ventes_ttc += signe * ttc;
        let taux: Vec<(i64, i64, i64)> = conn
            .prepare("SELECT taux_tva, net_ht, tva FROM documents_vente_tva WHERE document_id = ?1")?
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (taux, ht, tva) in taux {
            ajouter_taux(&mut par_taux, taux, signe * ht, signe * tva);
        }
    }
    let mut par_moyen = BTreeMap::new();
    let reglements: Vec<(String, String, i64, Option<String>)> = conn
        .prepare(
            "SELECT sens, moyen, montant, nature_rejet FROM reglements_clients WHERE date BETWEEN ?1 AND ?2",
        )?
        .query_map(params![du, au], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (sens, moyen, montant, nature) in reglements {
        if nature.as_deref() == Some("erreur") {
            continue;
        }
        if sens == "remboursement" {
            t.rembourse += montant;
            ajouter_moyen(&mut par_moyen, &moyen, -montant);
        } else {
            t.encaisse += montant;
            ajouter_moyen(&mut par_moyen, &moyen, montant);
        }
    }
    let rejets: Vec<(String, i64)> = conn
        .prepare("SELECT moyen, montant FROM reglements_clients WHERE nature_rejet = 'impaye' AND date_rejet BETWEEN ?1 AND ?2")?
        .query_map(params![du, au], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (moyen, montant) in rejets {
        t.rejete += montant;
        ajouter_moyen(&mut par_moyen, &moyen, -montant);
    }
    t.annulations = conn.query_row(
        "SELECT count(*) FROM reglements_clients WHERE nature_rejet = 'erreur' AND date(rejet_enregistre_le, 'localtime') BETWEEN ?1 AND ?2",
        params![du, au],
        |r| r.get(0),
    )?;
    t.encaissements_nets = t.encaisse - t.rembourse - t.rejete;
    t.par_taux = par_taux.into_values().collect();
    t.par_moyen = par_moyen.into_iter().map(|(moyen, montant)| TotalMoyen { moyen, montant }).collect();
    t.total_perpetuel = perpetuel_au(conn, au)?;
    Ok(t)
}

/// Totaux du `du` au `au` (dates locales), d'après les enregistrements du journal scellé de la
/// période (les reprises de la mise en service, qui datent d'avant, n'y comptent pas).
pub fn par_date_d_enregistrement(conn: &Connection, du: &str, au: &str) -> Resultat<TotauxPeriode> {
    verifier_dates(du, au)?;
    let mut t = TotauxPeriode { du: du.into(), au: au.into(), base: "enregistrement".into(), ..Default::default() };
    let mut par_taux = BTreeMap::new();
    let mut par_moyen = BTreeMap::new();
    let enregistrements: Vec<(String, String)> = conn
        .prepare("SELECT type, contenu FROM journal_scelle WHERE date(horodatage, 'localtime') BETWEEN ?1 AND ?2 ORDER BY numero")?
        .query_map(params![du, au], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (type_enregistrement, contenu) in enregistrements {
        let c: Value = serde_json::from_str(&contenu).unwrap_or_default();
        let n = |cle: &str| c.get(cle).and_then(Value::as_i64).unwrap_or(0);
        let moyen = c.get("moyen").and_then(Value::as_str).unwrap_or("").to_string();
        match type_enregistrement.as_str() {
            "facture" | "avoir" => {
                let signe = if type_enregistrement == "avoir" { -1 } else { 1 };
                if signe > 0 {
                    t.factures += 1;
                } else {
                    t.avoirs += 1;
                }
                t.ventes_ht += signe * n("totalHt");
                t.ventes_tva += signe * n("totalTva");
                t.ventes_ttc += signe * n("totalTtc");
                for l in c.get("tva").and_then(Value::as_array).into_iter().flatten() {
                    let v = |cle: &str| l.get(cle).and_then(Value::as_i64).unwrap_or(0);
                    ajouter_taux(&mut par_taux, v("taux"), signe * v("netHt"), signe * v("tva"));
                }
            }
            "encaissement" => {
                t.encaisse += n("montant");
                ajouter_moyen(&mut par_moyen, &moyen, n("montant"));
            }
            "remboursement" => {
                t.rembourse += n("montant");
                ajouter_moyen(&mut par_moyen, &moyen, -n("montant"));
            }
            "rejet" => t.rejete += n("montant"),
            "annulation" => {
                t.annulations += 1;
                // Une annulation retire ce qui avait été compté (encaissement ou remboursement).
                if c.get("sens").and_then(Value::as_str) == Some("remboursement") {
                    t.rembourse -= n("montant");
                } else {
                    t.encaisse -= n("montant");
                }
            }
            _ => {}
        }
    }
    t.encaissements_nets = t.encaisse - t.rembourse - t.rejete;
    t.par_taux = par_taux.into_values().collect();
    t.par_moyen = par_moyen.into_iter().map(|(moyen, montant)| TotalMoyen { moyen, montant }).collect();
    t.total_perpetuel = perpetuel_au(conn, au)?;
    Ok(t)
}

/// Dernier jour du mois de `jour`.
fn fin_du_mois(jour: NaiveDate) -> NaiveDate {
    let (a, m) = if jour.month() == 12 { (jour.year() + 1, 1) } else { (jour.year(), jour.month() + 1) };
    NaiveDate::from_ymd_opt(a, m, 1).and_then(|d| d.pred_opt()).unwrap_or(jour)
}

/// Types d'enregistrement qui font l'activité d'un jour : une vente, un encaissement, une correction.
const ACTIVITE: &str = "'facture', 'avoir', 'encaissement', 'remboursement', 'rejet', 'annulation'";

/// « Cumul du grand total de la période » (§ 170) : chiffre d'affaires enregistré depuis
/// l'ouverture de l'exercice qui contient `au` (à défaut : depuis le 1er janvier), jusqu'à `au`.
fn cumul_exercice(conn: &Connection, au: &str) -> Resultat<Value> {
    let debut: String = conn
        .query_row("SELECT date_debut FROM exercices WHERE date_debut <= ?1 AND date_fin >= ?1 ORDER BY date_debut DESC LIMIT 1", [au], |r| r.get(0))
        .optional()?
        .unwrap_or_else(|| format!("{}-01-01", au.get(..4).unwrap_or("0000")));
    let (ht, tva, ttc): (i64, i64, i64) = conn.query_row(
        "SELECT coalesce(sum(CASE type WHEN 'avoir' THEN -1 ELSE 1 END * json_extract(contenu, '$.totalHt')), 0),
                coalesce(sum(CASE type WHEN 'avoir' THEN -1 ELSE 1 END * json_extract(contenu, '$.totalTva')), 0),
                coalesce(sum(CASE type WHEN 'avoir' THEN -1 ELSE 1 END * json_extract(contenu, '$.totalTtc')), 0)
           FROM journal_scelle
          WHERE type IN ('facture', 'avoir') AND date(horodatage, 'localtime') BETWEEN ?1 AND ?2",
        params![debut, au],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    Ok(json!({ "du": debut, "au": au, "ventesHt": ht, "ventesTva": tva, "ventesTtc": ttc }))
}

/// Scelle la clôture d'une période : ses totaux, le cumul de l'exercice et les totaux perpétuels.
fn sceller_cloture(conn: &Connection, nature: &str, periode: &str, du: &str, au: &str) -> Resultat<()> {
    let totaux = par_date_d_enregistrement(conn, du, au)?;
    scellement::sceller(
        conn,
        "cloture",
        None,
        json!({ "nature": nature, "periode": periode, "du": du, "au": au, "totaux": totaux, "cumulExercice": cumul_exercice(conn, au)? }),
    )?;
    Ok(())
}

/// Clôtures automatiques des jours d'activité, des mois et des exercices (à défaut, des années
/// civiles) écoulés depuis le premier enregistrement du journal, et pas encore clôturés.
/// `aujourd_hui` : date locale du jour. Renvoie le nombre de clôtures faites.
pub fn cloturer(conn: &Connection, aujourd_hui: &str) -> Resultat<usize> {
    let Some(premier): Option<String> =
        conn.query_row("SELECT date(min(horodatage), 'localtime') FROM journal_scelle", [], |r| r.get(0)).optional()?.flatten()
    else {
        return Ok(0);
    };
    let (Ok(premier), Ok(jour)) = (NaiveDate::parse_from_str(&premier, "%Y-%m-%d"), NaiveDate::parse_from_str(aujourd_hui, "%Y-%m-%d")) else {
        return Ok(0);
    };
    let deja: Vec<String> = conn
        .prepare("SELECT json_extract(contenu, '$.periode') FROM journal_scelle WHERE type = 'cloture'")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut faites = 0;
    // Jours écoulés qui ont eu une vente, un encaissement ou une correction.
    let jours: Vec<String> = conn
        .prepare(&format!(
            "SELECT DISTINCT date(horodatage, 'localtime') AS jour FROM journal_scelle
              WHERE type IN ({ACTIVITE}) AND date(horodatage, 'localtime') < ?1 ORDER BY jour"
        ))?
        .query_map([aujourd_hui], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for j in jours {
        if !deja.contains(&j) {
            sceller_cloture(conn, "jour", &j, &j, &j)?;
            faites += 1;
        }
    }
    // Mois et exercices : leur clôture est aussi horodatée chez des tiers (étape F7).
    let mut periodiques = 0;
    // Mois écoulés.
    let mut debut = NaiveDate::from_ymd_opt(premier.year(), premier.month(), 1).unwrap_or(premier);
    while fin_du_mois(debut) < jour {
        let fin = fin_du_mois(debut);
        let periode = debut.format("%Y-%m").to_string();
        if !deja.contains(&periode) {
            sceller_cloture(conn, "mois", &periode, &debut.to_string(), &fin.to_string())?;
            periodiques += 1;
        }
        debut = fin.succ_opt().unwrap_or(fin);
    }
    // Exercices écoulés qui ont des enregistrements.
    let exercices: Vec<(String, String)> = conn
        .prepare("SELECT date_debut, date_fin FROM exercices WHERE date_fin < ?1 AND date_fin >= ?2 ORDER BY date_debut")?
        .query_map(params![aujourd_hui, premier.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (du, au) in exercices {
        let periode = format!("exercice:{du}/{au}");
        if !deja.contains(&periode) {
            sceller_cloture(conn, "exercice", &periode, &du, &au)?;
            periodiques += 1;
        }
    }
    // À défaut d'exercice (l'exercice suivant se crée à la main) : chaque année civile écoulée
    // qu'aucun exercice ne recouvre, pour que la clôture annuelle ne dépende pas de l'utilisateur.
    for annee in premier.year()..jour.year() {
        let (du, au) = (format!("{annee}-01-01"), format!("{annee}-12-31"));
        let periode = format!("annee:{annee}");
        let couverte: bool =
            conn.query_row("SELECT EXISTS (SELECT 1 FROM exercices WHERE date_debut <= ?2 AND date_fin >= ?1)", params![du, au], |r| r.get(0))?;
        if !couverte && !deja.contains(&periode) {
            sceller_cloture(conn, "annee", &periode, &du, &au)?;
            periodiques += 1;
        }
    }
    if periodiques > 0 {
        super::horodatage::planifier_tete(conn)?;
    }
    Ok(faites + periodiques)
}
