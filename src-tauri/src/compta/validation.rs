//! Validation des écritures (étape 10D) : « Valider les écritures jusqu'au… ».
//!
//! - Avant : les écritures automatiques sont actualisées ; une écriture qui ne peut pas être
//!   faite (compte manquant) bloque ; la concordance des comptes clients et fournisseurs avec la
//!   gestion est montrée (un écart n'empêche pas de valider).
//! - Une copie de la base est faite juste avant (« avant-validation-… », les 12 dernières gardées :
//!   la validation est définitive).
//! - Toutes les écritures datées jusqu'à ce jour, tous journaux, reçoivent un numéro définitif,
//!   continu par exercice dans l'ordre des dates (puis journal, puis saisie), et leur date de
//!   validation ; elles ne changent plus (une correction donne une contre-passation).
//! - « Verrouiller la période » (par défaut) avance la date de verrouillage : plus rien ne s'y
//!   date ; elle ne recule jamais.

use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde_json::json;

use super::model::{
    ApercuValidation, BilanValidation, Concordance, EcartTiers, ExerciceCompta, NumerotationExercice, RapprochementBanque, ValidationJournal,
};
use super::repo;
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::commun::format;
use crate::i18n::langue_interface;
use crate::ventes::repo::aujourd_hui;

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

fn verifier_jour(jusqu_au: &str) -> Resultat<()> {
    if jusqu_au.len() != 10 || chrono::NaiveDate::parse_from_str(jusqu_au, "%Y-%m-%d").is_err() {
        return erreur("jusquAu", tr!("Date invalide."));
    }
    if jusqu_au > aujourd_hui().as_str() {
        return erreur("jusquAu", tr!("On ne valide pas l'avenir : choisissez aujourd'hui au plus tard."));
    }
    Ok(())
}

fn verrou(conn: &Connection) -> Resultat<Option<String>> {
    Ok(conn.query_row("SELECT date_verrouillage FROM parametres_comptabilite WHERE id = 1", [], |r| r.get(0))?)
}

// ---------------------------------------------------------------------------
// Concordance
// ---------------------------------------------------------------------------

/// Écarts entre la comptabilité et la gestion, par client et par fournisseur (soldes à ce jour,
/// toutes écritures). Client : ses lignes sur tous ses comptes (411, 4117) contre la balance
/// âgée (factures non payées moins avoirs et règlements libres). Fournisseur : ses lignes hors
/// effets à payer (403) contre les factures à payer moins avoirs et paiements libres.
pub fn concordance(conn: &Connection) -> Resultat<Concordance> {
    let au: String = conn.query_row(
        "SELECT max(d) FROM (SELECT date('now', 'localtime') d UNION ALL SELECT max(date) FROM ecritures UNION ALL SELECT max(date) FROM documents_vente
                             UNION ALL SELECT max(date) FROM reglements_clients UNION ALL SELECT max(date) FROM affectations)",
        [],
        |r| r.get(0),
    )?;
    let mut clients: BTreeMap<i64, (i64, i64)> = BTreeMap::new();
    for ligne in conn
        .prepare("SELECT client_id, sum(debit) - sum(credit) FROM ecritures_lignes WHERE client_id IS NOT NULL GROUP BY 1")?
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?
    {
        let (id, solde) = ligne?;
        clients.entry(id).or_default().0 += solde;
    }
    for l in crate::reglements::etats::balance_agee(conn, &au)?.lignes {
        clients.entry(l.client_id).or_default().1 += l.solde;
    }
    let mut fournisseurs: BTreeMap<i64, (i64, i64)> = BTreeMap::new();
    for ligne in conn
        .prepare(
            "SELECT l.fournisseur_id, sum(l.debit) - sum(l.credit) FROM ecritures_lignes l
              WHERE l.fournisseur_id IS NOT NULL
                AND l.compte <> coalesce((SELECT compte FROM comptes_defaut WHERE cle = 'effets_a_payer'), '403')
              GROUP BY 1",
        )?
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?
    {
        let (id, solde) = ligne?;
        fournisseurs.entry(id).or_default().0 += solde;
    }
    for ligne in conn
        .prepare(
            "SELECT f, sum(x) FROM (
               SELECT e.fournisseur_id f, -(e.montant - coalesce((SELECT sum(a.montant) FROM affectations_fournisseurs a WHERE a.echeance_id = e.id), 0)) x
                 FROM echeances_fournisseurs e JOIN documents_achat d ON d.id = e.document_id WHERE d.etat = 'enregistree'
               UNION ALL
               SELECT d.fournisseur_id, d.total_ttc - coalesce((SELECT sum(a.montant) FROM affectations_fournisseurs a WHERE a.avoir_id = d.id), 0)
                 FROM documents_achat d WHERE d.type = 'avoir_fournisseur' AND d.etat = 'enregistree'
               UNION ALL
               SELECT p.fournisseur_id, p.montant - coalesce((SELECT sum(a.montant) FROM affectations_fournisseurs a WHERE a.paiement_id = p.id), 0)
                 FROM paiements_fournisseurs p WHERE p.sens = 'paiement'
             ) GROUP BY f",
        )?
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?
    {
        let (id, solde) = ligne?;
        fournisseurs.entry(id).or_default().1 += solde;
    }
    let nom_client = "CASE type WHEN 'particulier' THEN trim(coalesce(prenom || ' ', '') || coalesce(nom, '')) ELSE raison_sociale END"; // i18n-ignorer : SQL
    let ecarts = |m: &BTreeMap<i64, (i64, i64)>, sql: &str| -> Resultat<Vec<EcartTiers>> {
        let mut stmt = conn.prepare(sql)?;
        let mut liste = Vec::new();
        for (&id, &(comptabilite, gestion)) in m.iter().filter(|(_, (c, g))| c != g) {
            let (code, nom): (String, String) = stmt.query_row([id], |r| Ok((r.get(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default())))?;
            liste.push(EcartTiers { id, code, nom, comptabilite, gestion });
        }
        liste.sort_by(|a, b| a.code.cmp(&b.code));
        Ok(liste)
    };
    let c = ecarts(&clients, &format!("SELECT code, {nom_client} FROM clients WHERE id = ?1"))?;
    let f = ecarts(&fournisseurs, "SELECT code, raison_sociale FROM fournisseurs WHERE id = ?1")?;
    Ok(Concordance {
        clients: c,
        fournisseurs: f,
        clients_comptabilite: clients.values().map(|v| v.0).sum(),
        clients_gestion: clients.values().map(|v| v.1).sum(),
        fournisseurs_comptabilite: fournisseurs.values().map(|v| v.0).sum(),
        fournisseurs_gestion: fournisseurs.values().map(|v| v.1).sum(),
    })
}

// ---------------------------------------------------------------------------
// Aperçu et validation
// ---------------------------------------------------------------------------

/// Écritures pas encore validées datées d'avant le début du mois précédent.
pub fn en_retard(conn: &Connection) -> Resultat<i64> {
    Ok(conn.query_row(
        "SELECT count(*) FROM ecritures WHERE validee_le IS NULL AND date < date('now', 'localtime', 'start of month', '-1 month')",
        [],
        |r| r.get(0),
    )?)
}

/// Le rapprochement de chaque banque qui a des relevés : écart à la fin du dernier, opérations à pointer.
fn banques(conn: &mut Connection) -> Resultat<Vec<RapprochementBanque>> {
    let ids: Vec<(i64, String)> = conn
        .prepare("SELECT DISTINCT b.id, b.nom FROM banques b JOIN releves_bancaires r ON r.banque_id = b.id ORDER BY b.nom")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut liste = Vec::new();
    for (id, nom) in ids {
        let e = super::rapprochement::etat(conn, id, None)?;
        let a_pointer: i64 = conn.query_row("SELECT count(*) FROM releves_lignes WHERE banque_id = ?1 AND pointage_id IS NULL", [id], |r| r.get(0))?;
        liste.push(RapprochementBanque { banque_id: id, nom, au: e.au, ecart: e.ecart, a_pointer });
    }
    Ok(liste)
}

/// Ce que « Valider jusqu'au » ferait, après actualisation.
pub fn apercu(conn: &mut Connection, jusqu_au: &str) -> Resultat<ApercuValidation> {
    verifier_jour(jusqu_au)?;
    repo::actualiser(conn)?;
    let journaux: Vec<ValidationJournal> = conn
        .prepare(
            "SELECT e.journal, j.libelle, count(DISTINCT e.id), coalesce(sum(l.debit), 0)
               FROM ecritures e JOIN journaux j ON j.code = e.journal LEFT JOIN ecritures_lignes l ON l.ecriture_id = e.id
              WHERE e.validee_le IS NULL AND e.date <= ?1
              GROUP BY 1 ORDER BY 1",
        )?
        .query_map([jusqu_au], |r| Ok(ValidationJournal { journal: r.get(0)?, libelle: r.get(1)?, ecritures: r.get(2)?, debit: r.get(3)? }))?
        .collect::<rusqlite::Result<_>>()?;
    let (bloquantes, avertissements) = repo::anomalies(conn)?.into_iter().partition(|a| a.gravite == "erreur");
    Ok(ApercuValidation {
        jusqu_au: jusqu_au.to_string(),
        date_verrouillage: verrou(conn)?,
        a_valider: journaux.iter().map(|j| j.ecritures).sum(),
        journaux,
        bloquantes,
        avertissements,
        concordance: concordance(conn)?,
        en_retard: en_retard(conn)?,
        banques: banques(conn)?,
    })
}

/// Valide les écritures jusqu'à `jusqu_au` (après une sauvegarde dans `dossier_sauvegardes` s'il est
/// donné) ; avance la date de verrouillage si `verrouiller`.
pub fn valider(conn: &mut Connection, dossier_sauvegardes: Option<&Path>, jusqu_au: &str, verrouiller: bool) -> Resultat<BilanValidation> {
    verifier_jour(jusqu_au)?;
    repo::actualiser(conn)?;
    let actuel = verrou(conn)?;
    if verrouiller && actuel.as_deref().is_some_and(|v| jusqu_au < v) {
        return erreur("jusquAu", tr!("La comptabilité est déjà verrouillée jusqu'au {date} : la date ne recule pas.", date = format::date(langue_interface(), actuel.as_deref().unwrap_or_default())));
    }
    let bloquantes: Vec<String> = repo::anomalies(conn)?.into_iter().filter(|a| a.gravite == "erreur").map(|a| a.message).collect();
    if !bloquantes.is_empty() {
        let premiere = bloquantes.first().cloned().unwrap_or_default();
        let message = if bloquantes.len() == 1 {
            tr!("{nombre} écriture ne peut pas être faite : corrigez d'abord ({anomalie}).", nombre = bloquantes.len(), anomalie = premiere)
        } else {
            tr!("{nombre} écritures ne peuvent pas être faites : corrigez d'abord ({anomalie}).", nombre = bloquantes.len(), anomalie = premiere)
        };
        return erreur("jusquAu", message);
    }
    let a_valider: i64 = conn.query_row("SELECT count(*) FROM ecritures WHERE validee_le IS NULL AND date <= ?1", [jusqu_au], |r| r.get(0))?;
    let avance = verrouiller && actuel.as_deref().is_none_or(|v| jusqu_au > v);
    if a_valider == 0 && !avance {
        return erreur("jusquAu", tr!("Aucune écriture à valider jusqu'au {date}.", date = format::date(langue_interface(), jusqu_au)));
    }
    let desequilibrees: i64 = conn.query_row(
        "SELECT count(*) FROM ecritures e WHERE e.validee_le IS NULL AND e.date <= ?1
            AND ((SELECT count(*) FROM ecritures_lignes l WHERE l.ecriture_id = e.id) < 2
                 OR (SELECT sum(debit) - sum(credit) FROM ecritures_lignes l WHERE l.ecriture_id = e.id) <> 0)",
        [jusqu_au],
        |r| r.get(0),
    )?;
    if desequilibrees > 0 {
        let message = if desequilibrees == 1 {
            tr!("{nombre} écriture déséquilibrée : elle ne se valide pas.", nombre = desequilibrees)
        } else {
            tr!("{nombre} écritures déséquilibrées : elles ne se valident pas.", nombre = desequilibrees)
        };
        return erreur("jusquAu", message);
    }
    // La validation est définitive : une copie de la base avant (hors transaction).
    let sauvegarde = match dossier_sauvegardes {
        Some(dossier) => Some(
            crate::sauvegarde::sauvegarde_avant_validation(conn, dossier)
                .map_err(|e| AppError::base(tr!("Sauvegarde impossible avant la validation : {erreur}", erreur = e)))?
                .to_string_lossy()
                .into_owned(),
        ),
        None => None,
    };
    let tx = conn.transaction()?;
    let a_numeroter: Vec<(i64, i64)> = tx
        .prepare("SELECT id, exercice_id FROM ecritures WHERE validee_le IS NULL AND date <= ?1 ORDER BY date, journal, id")?
        .query_map([jusqu_au], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut suivants: BTreeMap<i64, i64> = BTreeMap::new();
    let mut numeros: BTreeMap<i64, (String, String, i64)> = BTreeMap::new();
    for (id, exercice) in &a_numeroter {
        let suivant = match suivants.get(exercice) {
            Some(n) => *n,
            None => {
                let dernier: i64 = tx.query_row(
                    "SELECT coalesce(max(CAST(numero AS INTEGER)), 0) FROM ecritures WHERE exercice_id = ?1 AND numero IS NOT NULL",
                    [exercice],
                    |r| r.get(0),
                )?;
                dernier + 1
            }
        };
        let numero = format!("{suivant:06}");
        tx.execute(
            "UPDATE ecritures SET numero = ?2, validee_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
            params![id, numero],
        )?;
        suivants.insert(*exercice, suivant + 1);
        let e = numeros.entry(*exercice).or_insert_with(|| (numero.clone(), numero.clone(), 0));
        e.1 = numero;
        e.2 += 1;
    }
    let nouveau_verrou = if avance { Some(jusqu_au.to_string()) } else { actuel.clone() };
    if avance {
        tx.execute("UPDATE parametres_comptabilite SET date_verrouillage = ?1 WHERE id = 1", [jusqu_au])?;
    }
    let mut bilan_numeros = Vec::new();
    for (exercice, (premier, dernier, ecritures)) in numeros {
        let periode: String = tx.query_row("SELECT date_debut || '|' || date_fin FROM exercices WHERE id = ?1", [exercice], |r| r.get(0))?;
        bilan_numeros.push(NumerotationExercice { exercice: periode, premier, dernier, ecritures });
    }
    let details = json!({
        "jusquAu": jusqu_au,
        "validees": a_numeroter.len(),
        "numeros": bilan_numeros.iter().map(|n| json!({ "exercice": n.exercice, "premier": n.premier, "dernier": n.dernier })).collect::<Vec<_>>(),
        "dateVerrouillage": nouveau_verrou,
        "verrouAvant": actuel,
        "sauvegarde": sauvegarde,
    });
    audit::tracer(&tx, "comptabilite", 1, ActionAudit::Validation, Some(&details))?;
    tx.commit()?;
    Ok(BilanValidation { validees: a_numeroter.len() as i64, numeros: bilan_numeros, date_verrouillage: nouveau_verrou, sauvegarde })
}

// ---------------------------------------------------------------------------
// Exercices
// ---------------------------------------------------------------------------

/// Les exercices avec le nombre de leurs écritures, validées ou non, et le dernier numéro.
pub fn exercices(conn: &Connection) -> Resultat<Vec<ExerciceCompta>> {
    let liste = conn
        .prepare(
            "SELECT x.id, x.date_debut, x.date_fin, x.cloture,
                    (SELECT count(*) FROM ecritures e WHERE e.exercice_id = x.id),
                    (SELECT count(*) FROM ecritures e WHERE e.exercice_id = x.id AND e.validee_le IS NOT NULL),
                    (SELECT max(numero) FROM ecritures e WHERE e.exercice_id = x.id)
               FROM exercices x ORDER BY x.date_debut",
        )?
        .query_map([], |r| {
            Ok(ExerciceCompta {
                id: r.get(0)?,
                date_debut: r.get(1)?,
                date_fin: r.get(2)?,
                cloture: r.get(3)?,
                ecritures: r.get(4)?,
                validees: r.get(5)?,
                dernier_numero: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(liste)
}

/// Crée l'exercice qui suit le dernier (douze mois).
pub fn creer_exercice_suivant(conn: &Connection) -> Resultat<Vec<ExerciceCompta>> {
    let fin: Option<String> = conn.query_row("SELECT max(date_fin) FROM exercices", [], |r| r.get(0))?;
    let Some(fin) = fin else {
        return erreur("exercice", tr!("Aucun exercice : réglez d'abord l'exercice en cours."));
    };
    let lendemain: String = conn.query_row("SELECT date(?1, '+1 day')", [&fin], |r| r.get(0))?;
    let mut bilan = super::model::Actualisation::default();
    super::parametres::exercice_pour(conn, &lendemain, &mut bilan)?;
    exercices(conn)
}

// ---------------------------------------------------------------------------
// Restauration d'une sauvegarde
// ---------------------------------------------------------------------------

/// Date de la dernière validation (`AAAA-MM-JJTHH:MM:SSZ`), s'il y en a une.
pub fn derniere_validation(conn: &Connection) -> Resultat<Option<String>> {
    Ok(conn.query_row("SELECT max(validee_le) FROM ecritures", [], |r| r.get(0))?)
}

/// Avant de restaurer `chemin` : un avertissement si des écritures ont été validées depuis
/// cette sauvegarde (elles seraient perdues).
pub fn avertissement_restauration(conn: &Connection, chemin: &Path) -> Resultat<Option<String>> {
    let Some(derniere) = derniere_validation(conn)? else { return Ok(None) };
    let Ok(sauvegarde) = Connection::open_with_flags(chemin, OpenFlags::SQLITE_OPEN_READ_ONLY) else { return Ok(None) };
    let a_ecritures: bool = sauvegarde
        .query_row("SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'ecritures')", [], |r| r.get(0))
        .unwrap_or(false);
    let validee_sauvegarde: Option<String> = if a_ecritures {
        sauvegarde.query_row("SELECT max(validee_le) FROM ecritures", [], |r| r.get(0)).optional().ok().flatten().flatten()
    } else {
        None
    };
    if validee_sauvegarde.as_deref().is_some_and(|v| v >= derniere.as_str()) {
        return Ok(None);
    }
    let perdues: i64 = conn.query_row(
        "SELECT count(*) FROM ecritures WHERE validee_le IS NOT NULL AND (?1 IS NULL OR validee_le > ?1)",
        [&validee_sauvegarde],
        |r| r.get(0),
    )?;
    let date = format::date(langue_interface(), derniere.get(..10).unwrap_or_default());
    Ok(Some(if perdues == 1 {
        tr!(
            "Cette sauvegarde date d'avant la dernière validation comptable (le {date}) : l'écriture validée depuis sera perdue, et la comptabilité déjà remise au comptable ne correspondra plus.",
            date = date
        )
    } else {
        tr!(
            "Cette sauvegarde date d'avant la dernière validation comptable (le {date}) : les {nombre} écritures validées depuis seront perdues, et la comptabilité déjà remise au comptable ne correspondra plus.",
            date = date,
            nombre = perdues
        )
    }))
}
