//! Écritures manuelles (étape 10C) : formulaire « Écriture comptable » et saisie au kilomètre
//! (plusieurs pièces enregistrées ensemble). Une écriture saisie se modifie et se supprime tant
//! qu'elle n'est pas validée ; une écriture automatique se corrige par sa pièce.
//!
//! Règles : journal actif ; date dans la comptabilité d'anvaya (à partir de son début), après la
//! date de verrouillage, hors d'un exercice clôturé ; pièce et libellé ; deux lignes au moins,
//! chacune sur un compte actif avec un débit ou un crédit ; client sur un compte 41, fournisseur
//! sur un compte 40, obligatoire sur un compte collectif ; écriture équilibrée.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde_json::json;

use super::model::{Actualisation, CompteRef, JournalRef, LigneCalculee, Referentiel, SaisieEcriture, TiersRef};
use super::parametres::{self, exercice_pour};
use super::repo::remplacer_lignes;
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::commun::format;
use crate::i18n::langue_interface;

const NOM_CLIENT: &str =
    "CASE c.type WHEN 'particulier' THEN trim(coalesce(c.prenom || ' ', '') || coalesce(c.nom, '')) ELSE c.raison_sociale END"; // i18n-ignorer : SQL

/// Comptes collectifs : ceux des clients et des fournisseurs, et les comptes par défaut.
pub(crate) fn collectifs(conn: &Connection) -> Resultat<HashSet<String>> {
    let liste = conn
        .prepare(
            "SELECT compte FROM comptes_defaut WHERE cle IN ('clients', 'fournisseurs')
             UNION SELECT compte_collectif FROM clients UNION SELECT compte_collectif FROM fournisseurs",
        )?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(liste)
}

/// Ce que la saisie et les états proposent.
pub fn referentiel(conn: &Connection) -> Resultat<Referentiel> {
    let collectifs = collectifs(conn)?;
    let comptes = conn
        .prepare("SELECT numero, libelle, actif FROM comptes ORDER BY numero")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, bool>(2)?)))?
        .map(|r| r.map(|(numero, libelle, actif)| CompteRef { collectif: collectifs.contains(&numero), numero, libelle, actif }))
        .collect::<rusqlite::Result<_>>()?;
    let tiers = conn
        .prepare(&format!(
            "SELECT 'client', c.id, c.code, coalesce({NOM_CLIENT}, ''), c.compte_collectif, c.archive FROM clients c
             UNION ALL
             SELECT 'fournisseur', f.id, f.code, f.raison_sociale, f.compte_collectif, f.archive FROM fournisseurs f
             ORDER BY 3"
        ))?
        .query_map([], |r| {
            Ok(TiersRef { genre: r.get(0)?, id: r.get(1)?, code: r.get(2)?, nom: r.get(3)?, collectif: r.get(4)?, archive: r.get(5)? })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let journaux = conn
        .prepare("SELECT code, libelle, type, actif FROM journaux ORDER BY code")?
        .query_map([], |r| Ok(JournalRef { code: r.get(0)?, libelle: r.get(1)?, type_journal: r.get(2)?, actif: r.get(3)? }))?
        .collect::<rusqlite::Result<_>>()?;
    let p = parametres::lire(conn)?;
    let exercice: Option<String> = conn
        .query_row(
            "SELECT date_debut || '|' || date_fin FROM exercices WHERE date('now', 'localtime') BETWEEN date_debut AND date_fin
             ORDER BY date_debut LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    Ok(Referentiel { comptes, tiers, journaux, debut: p.debut, date_verrouillage: p.date_verrouillage, exercice, journal_od: p.journal_od })
}

/// Une écriture vérifiée, prête à écrire.
struct Verifiee {
    journal: String,
    date: String,
    piece_ref: String,
    libelle: String,
    lignes: Vec<LigneCalculee>,
}

fn erreur(champ: impl Into<String>, message: impl Into<String>) -> AppError {
    AppError::validation(champ, message)
}

fn date_valide(texte: &str) -> bool {
    texte.len() == 10 && NaiveDate::parse_from_str(texte, "%Y-%m-%d").is_ok()
}

/// Vérifie une écriture saisie ; les champs fautifs sont nommés `lignes.N.compte`, etc.
fn verifier(conn: &Connection, collectifs: &HashSet<String>, s: &SaisieEcriture) -> Resultat<Verifiee> {
    let journal = s.journal.trim().to_uppercase();
    let actif: Option<bool> = conn.query_row("SELECT actif FROM journaux WHERE code = ?1", [&journal], |r| r.get(0)).optional()?;
    match actif {
        None => return Err(erreur("journal", tr!("Choisissez un journal."))),
        Some(false) => return Err(erreur("journal", tr!("Le journal {journal} est désactivé.", journal = journal))),
        Some(true) => {}
    }
    let date = s.date.trim().to_string();
    if !date_valide(&date) {
        return Err(erreur("date", tr!("Date invalide.")));
    }
    let p = parametres::lire(conn)?;
    if date < p.debut {
        return Err(erreur(
            "date",
            tr!("La comptabilité commence dans anvaya le {date} : ce qui précède est dans l'ancien logiciel.", date = format::date(langue_interface(), &p.debut)),
        ));
    }
    if let Some(v) = p.date_verrouillage.as_deref().filter(|v| date.as_str() <= *v) {
        return Err(erreur("date", tr!("La comptabilité est validée jusqu'au {date} : choisissez une date postérieure.", date = format::date(langue_interface(), v))));
    }
    let exercice: Option<bool> = conn
        .query_row("SELECT cloture FROM exercices WHERE ?1 BETWEEN date_debut AND date_fin ORDER BY date_debut LIMIT 1", [&date], |r| r.get(0))
        .optional()?;
    match exercice {
        Some(true) => return Err(erreur("date", tr!("L'exercice de cette date est clôturé."))),
        Some(false) => {}
        None => {
            // Le seul exercice qu'une saisie crée : celui qui suit le dernier.
            let proche: bool = conn.query_row(
                "SELECT ?1 > max(date_fin) AND ?1 <= date(max(date_fin), '+12 months') FROM exercices",
                [&date],
                |r| Ok(r.get::<_, Option<bool>>(0)?.unwrap_or(false)),
            )?;
            if !proche {
                return Err(erreur("date", tr!("Cette date n'appartient à aucun exercice (Préférences › Exercice).")));
            }
        }
    }
    let piece_ref = s.piece_ref.trim().to_string();
    if piece_ref.is_empty() {
        return Err(erreur("pieceRef", tr!("Indiquez la pièce (numéro de facture, de relevé…).")));
    }
    let libelle = s.libelle.trim().to_string();
    if libelle.is_empty() {
        return Err(erreur("libelle", tr!("Indiquez le libellé de l'écriture.")));
    }

    let mut comptes: HashMap<String, Option<bool>> = HashMap::new();
    let mut lignes = Vec::new();
    for (i, l) in s.lignes.iter().enumerate() {
        let compte = l.compte.trim().to_string();
        // Ligne laissée vide (saisie au kilomètre) : ignorée.
        if compte.is_empty() && l.debit == 0 && l.credit == 0 && l.client_id.is_none() && l.fournisseur_id.is_none() {
            continue;
        }
        let n = i + 1;
        let champ = |c: &str| format!("lignes.{i}.{c}");
        if compte.is_empty() {
            return Err(erreur(champ("compte"), tr!("Ligne {n} : indiquez le compte.", n = n)));
        }
        if !comptes.contains_key(&compte) {
            let a: Option<bool> = conn.query_row("SELECT actif FROM comptes WHERE numero = ?1", [&compte], |r| r.get(0)).optional()?;
            comptes.insert(compte.clone(), a);
        }
        match comptes[&compte] {
            None => return Err(erreur(champ("compte"), tr!("Ligne {n} : le compte {compte} n'existe pas (Comptabilité › Paramétrage › Plan comptable).", n = n, compte = compte))),
            Some(false) => return Err(erreur(champ("compte"), tr!("Ligne {n} : le compte {compte} est désactivé.", n = n, compte = compte))),
            Some(true) => {}
        }
        if l.client_id.is_some() && l.fournisseur_id.is_some() {
            return Err(erreur(champ("tiers"), tr!("Ligne {n} : un client ou un fournisseur, pas les deux.", n = n)));
        }
        if let Some(id) = l.client_id {
            if !compte.starts_with("41") {
                return Err(erreur(champ("tiers"), tr!("Ligne {n} : un client s'indique sur un compte 41 (clients).", n = n)));
            }
            let existe: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM clients WHERE id = ?1)", [id], |r| r.get(0))?;
            if !existe {
                return Err(erreur(champ("tiers"), tr!("Ligne {n} : client introuvable.", n = n)));
            }
        }
        if let Some(id) = l.fournisseur_id {
            if !compte.starts_with("40") {
                return Err(erreur(champ("tiers"), tr!("Ligne {n} : un fournisseur s'indique sur un compte 40 (fournisseurs).", n = n)));
            }
            let existe: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM fournisseurs WHERE id = ?1)", [id], |r| r.get(0))?;
            if !existe {
                return Err(erreur(champ("tiers"), tr!("Ligne {n} : fournisseur introuvable.", n = n)));
            }
        }
        if collectifs.contains(&compte) && l.client_id.is_none() && l.fournisseur_id.is_none() {
            let message = if compte.starts_with("40") {
                tr!("Ligne {n} : {compte} est un compte collectif, indiquez le fournisseur.", n = n, compte = compte)
            } else {
                tr!("Ligne {n} : {compte} est un compte collectif, indiquez le client.", n = n, compte = compte)
            };
            return Err(erreur(champ("tiers"), message));
        }
        if l.debit < 0 || l.credit < 0 {
            return Err(erreur(champ("debit"), tr!("Ligne {n} : un montant négatif s'inscrit dans l'autre colonne.", n = n)));
        }
        if (l.debit == 0) == (l.credit == 0) {
            let message = if l.debit == 0 {
                tr!("Ligne {n} : indiquez un débit ou un crédit.", n = n)
            } else {
                tr!("Ligne {n} : un débit ou un crédit, pas les deux.", n = n)
            };
            return Err(erreur(champ("debit"), message));
        }
        let echeance = l.echeance.as_deref().map(str::trim).filter(|e| !e.is_empty()).map(String::from);
        if echeance.as_deref().is_some_and(|e| !date_valide(e)) {
            return Err(erreur(champ("echeance"), tr!("Ligne {n} : échéance invalide.", n = n)));
        }
        let texte = l.libelle.trim();
        lignes.push(LigneCalculee {
            compte,
            client_id: l.client_id,
            fournisseur_id: l.fournisseur_id,
            libelle: if texte.is_empty() { libelle.clone() } else { texte.to_string() },
            debit: l.debit,
            credit: l.credit,
            echeance,
        });
    }
    if lignes.len() < 2 {
        return Err(erreur("lignes", tr!("Une écriture a deux lignes au moins.")));
    }
    let (debit, credit): (i64, i64) = lignes.iter().fold((0, 0), |(d, c), l| (d + l.debit, c + l.credit));
    if debit != credit {
        return Err(erreur(
            "lignes",
            tr!(
                "L'écriture n'est pas équilibrée : débit {debit}, crédit {credit} (écart {ecart}).",
                debit = format::euros(langue_interface(), debit),
                credit = format::euros(langue_interface(), credit),
                ecart = format::euros(langue_interface(), (debit - credit).abs())
            ),
        ));
    }
    Ok(Verifiee { journal, date, piece_ref, libelle, lignes })
}

/// Vérifie des pièces ; avec plusieurs, l'erreur nomme la pièce (`pieces.P.lignes.N.compte`).
fn verifier_toutes(conn: &Connection, saisies: &[SaisieEcriture]) -> Resultat<Vec<Verifiee>> {
    if saisies.is_empty() {
        return Err(erreur("lignes", tr!("Aucune écriture à enregistrer.")));
    }
    let collectifs = collectifs(conn)?;
    let plusieurs = saisies.len() > 1;
    saisies
        .iter()
        .enumerate()
        .map(|(p, s)| {
            verifier(conn, &collectifs, s).map_err(|e| match e {
                AppError::Validation { champ, message } if plusieurs => {
                    let message = if s.piece_ref.trim().is_empty() {
                        tr!("Pièce n° {numero} : {message}", numero = p + 1, message = message)
                    } else {
                        tr!("Pièce {piece} : {message}", piece = s.piece_ref.trim(), message = message)
                    };
                    AppError::validation(format!("pieces.{p}.{champ}"), message)
                }
                autre => autre,
            })
        })
        .collect()
}

fn details(v: &Verifiee) -> serde_json::Value {
    json!({
        "journal": v.journal,
        "date": v.date,
        "piece": v.piece_ref,
        "libelle": v.libelle,
        "total": v.lignes.iter().map(|l| l.debit).sum::<i64>(),
    })
}

fn inserer(tx: &Transaction<'_>, v: &Verifiee, bilan: &mut Actualisation, origine: &str) -> Resultat<i64> {
    let exercice = exercice_pour(tx, &v.date, bilan)?;
    tx.execute(
        "INSERT INTO ecritures (journal, date, piece_ref, piece_date, libelle, origine, exercice_id)
         VALUES (?1, ?2, ?3, ?2, ?4, ?6, ?5)",
        params![v.journal, v.date, v.piece_ref, v.libelle, exercice, origine],
    )?;
    let id = tx.last_insert_rowid();
    remplacer_lignes(tx, id, &v.lignes)?;
    audit::tracer(tx, "ecriture", id, ActionAudit::Creation, Some(&details(v)))?;
    Ok(id)
}

/// Enregistre une ou plusieurs écritures saisies, toutes ou aucune ; leurs identifiants.
pub fn creer(conn: &mut Connection, saisies: &[SaisieEcriture]) -> Resultat<Vec<i64>> {
    let verifiees = verifier_toutes(conn, saisies)?;
    let tx = conn.transaction()?;
    let ids = inserer_toutes(&tx, &verifiees, "manuelle")?;
    tx.commit()?;
    Ok(ids)
}

fn inserer_toutes(tx: &Transaction<'_>, verifiees: &[Verifiee], origine: &str) -> Resultat<Vec<i64>> {
    let mut bilan = Actualisation::default();
    verifiees.iter().map(|v| inserer(tx, v, &mut bilan, origine)).collect()
}

/// Écriture créée depuis une opération de relevé (étape 10E, origine `releve`), dans la
/// transaction de l'appelant ; mêmes règles qu'une écriture saisie.
pub(crate) fn creer_depuis_releve(tx: &Transaction<'_>, saisie: &SaisieEcriture) -> Resultat<i64> {
    let verifiees = verifier_toutes(tx, std::slice::from_ref(saisie))?;
    Ok(inserer_toutes(tx, &verifiees, "releve")?.remove(0))
}

/// Une écriture saisie et pas encore validée : sinon, l'erreur à montrer.
fn modifiable(conn: &Connection, id: i64) -> Resultat<()> {
    let e: Option<(String, bool)> = conn
        .query_row("SELECT origine, validee_le IS NOT NULL FROM ecritures WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    match e {
        None => Err(erreur("id", tr!("Écriture introuvable."))),
        Some((_, true)) => Err(erreur("id", tr!("Cette écriture est validée : elle ne change plus (corrigez par une nouvelle écriture)."))),
        Some((origine, false)) if origine != "manuelle" && origine != "releve" => {
            Err(erreur("id", tr!("Cette écriture est calculée depuis sa pièce : corrigez la pièce, ou passez une écriture d'opérations diverses.")))
        }
        Some(_) => Ok(()),
    }
}

/// Modifie une écriture saisie pas encore validée (ses lignes inchangées sont gardées).
pub fn modifier(conn: &mut Connection, id: i64, saisie: &SaisieEcriture) -> Resultat<()> {
    modifiable(conn, id)?;
    let v = verifier_toutes(conn, std::slice::from_ref(saisie))?.remove(0);
    let tx = conn.transaction()?;
    let mut bilan = Actualisation::default();
    let exercice = exercice_pour(&tx, &v.date, &mut bilan)?;
    tx.execute(
        "UPDATE ecritures SET journal = ?2, date = ?3, piece_ref = ?4, piece_date = ?3, libelle = ?5, exercice_id = ?6,
                modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
          WHERE id = ?1",
        params![id, v.journal, v.date, v.piece_ref, v.libelle, exercice],
    )?;
    remplacer_lignes(&tx, id, &v.lignes)?;
    audit::tracer(&tx, "ecriture", id, ActionAudit::Modification, Some(&details(&v)))?;
    tx.commit()?;
    Ok(())
}

/// Supprime une écriture saisie pas encore validée.
pub fn supprimer(conn: &mut Connection, id: i64) -> Resultat<()> {
    modifiable(conn, id)?;
    let tx = conn.transaction()?;
    let d: serde_json::Value = tx.query_row("SELECT journal, date, piece_ref, libelle FROM ecritures WHERE id = ?1", [id], |r| {
        Ok(json!({ "journal": r.get::<_, String>(0)?, "date": r.get::<_, String>(1)?, "piece": r.get::<_, String>(2)?, "libelle": r.get::<_, String>(3)? }))
    })?;
    tx.execute("DELETE FROM ecritures WHERE id = ?1", [id])?;
    audit::tracer(&tx, "ecriture", id, ActionAudit::Suppression, Some(&d))?;
    tx.commit()?;
    Ok(())
}
