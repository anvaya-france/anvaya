//! Écritures enregistrées : actualisation depuis la file des sources à recalculer, liste, fiche.
//!
//! Une source est recalculée quand un déclencheur l'a notée (`compta_a_recalculer`) :
//! - écriture pas encore validée : refaite sur place ; ses lignes inchangées (compte, tiers,
//!   montants, échéance) gardent leur identifiant, donc leur lettrage et leur pointage ;
//! - écriture validée et source changée (motif `source`) : si ses montants, comptes, journal ou
//!   date de pièce ne correspondent plus, une contre-passation et une nouvelle écriture, datées du
//!   premier jour ouvert ; un simple changement de réglage (motif `parametres`) ne touche jamais
//!   une écriture validée.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rusqlite::{params, Connection, OptionalExtension, Transaction};

use super::generation::{self, tva, Contexte};
use super::model::{
    Actualisation, Anomalie, Ecriture, EcritureCalculee, EcritureResume, LienSource, LigneCalculee, LigneEcriture, TableauEcritures,
};
use super::parametres::{date_ouverte, exercice_pour};
use crate::error::{AppError, Resultat};
use crate::i18n::{langue_interface, Langue};
use crate::tr;
use crate::ventes::repo::aujourd_hui;

/// Traite la file des sources à recalculer (rien à faire : retour immédiat).
pub fn actualiser(conn: &mut Connection) -> Resultat<Actualisation> {
    // Une traite arrivée à échéance se paie : rien n'a changé dans la base, mais son écriture
    // d'échéance est due.
    conn.execute(
        "INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
         SELECT 'paiement:' || p.id, 'source' FROM paiements_fournisseurs p
          WHERE p.moyen = 'traite' AND p.sens = 'paiement' AND p.date_debit IS NOT NULL AND p.date_debit <= ?1
            AND p.date >= (SELECT debut FROM parametres_comptabilite WHERE id = 1)
            AND NOT EXISTS (SELECT 1 FROM ecritures e WHERE e.cle = 'paiement:' || p.id || ':echeance')",
        [aujourd_hui()],
    )?;
    let file: Vec<(String, bool)> = conn
        .prepare("SELECT cle, max(motif = 'source') FROM compta_a_recalculer GROUP BY cle")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if file.is_empty() {
        return Ok(Actualisation::default());
    }
    let ctx = Contexte::charger(conn)?;
    let mut a_traiter: BTreeMap<String, bool> = BTreeMap::new();
    let mut mois: Option<Vec<String>> = None;
    let mut mois_dec: Option<Vec<String>> = None;
    for (cle, source) in file {
        if cle == "*" {
            for s in generation::sources(conn)? {
                *a_traiter.entry(s).or_default() |= source;
            }
        } else if let Some(m) = cle.strip_prefix("tva_enc:") {
            // Un mois change le cumul des mois suivants.
            if mois.is_none() {
                mois = Some(tva::mois_actifs(conn)?);
            }
            *a_traiter.entry(cle.clone()).or_default() |= source;
            for suivant in mois.iter().flatten().filter(|x| x.as_str() > m) {
                *a_traiter.entry(format!("tva_enc:{suivant}")).or_default() |= source;
            }
        } else if let Some(m) = cle.strip_prefix("tva_dec:") {
            if mois_dec.is_none() {
                mois_dec = Some(tva::mois_actifs_decaissements(conn)?);
            }
            *a_traiter.entry(cle.clone()).or_default() |= source;
            for suivant in mois_dec.iter().flatten().filter(|x| x.as_str() > m) {
                *a_traiter.entry(format!("tva_dec:{suivant}")).or_default() |= source;
            }
        } else {
            *a_traiter.entry(cle).or_default() |= source;
        }
    }
    let tx = conn.transaction()?;
    let mut bilan = Actualisation::default();
    for (source, motif_source) in &a_traiter {
        let calcul = generation::calculer(&tx, &ctx, source)?;
        tx.execute("DELETE FROM compta_anomalies WHERE source = ?1", [source])?;
        if let Some(message) = &calcul.erreur {
            tx.execute("INSERT INTO compta_anomalies (source, gravite, message) VALUES (?1, 'erreur', ?2)", params![source, message])?;
        }
        for message in &calcul.avertissements {
            tx.execute("INSERT INTO compta_anomalies (source, gravite, message) VALUES (?1, 'avertissement', ?2)", params![source, message])?;
        }
        appliquer(&tx, &ctx, source, calcul.ecritures, *motif_source, &mut bilan)?;
    }
    // Les affectations ont pu changer : le lettrage automatique suit (étape 10D).
    super::lettrage::automatique(&tx)?;
    tx.execute("DELETE FROM compta_a_recalculer", [])?;
    tx.commit()?;
    Ok(bilan)
}

/// « Tout recalculer » : toutes les sources, sans toucher aux écritures validées.
pub fn recalculer(conn: &mut Connection) -> Resultat<Actualisation> {
    conn.execute("INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres')", [])?;
    actualiser(conn)
}

/// Une écriture enregistrée de la source.
#[derive(Debug, Clone)]
struct Enregistree {
    id: i64,
    cle: String,
    role: String,
    validee: bool,
    journal: String,
    piece_date: String,
}

type CleSubstance = (String, Option<i64>, Option<i64>);

/// Ce qui compte pour une contre-passation : comptes et tiers avec leur solde (débit − crédit).
fn substance(lignes: &[LigneCalculee]) -> BTreeMap<CleSubstance, i64> {
    let mut m = BTreeMap::new();
    for l in lignes {
        *m.entry((l.compte.clone(), l.client_id, l.fournisseur_id)).or_insert(0) += l.debit - l.credit;
    }
    m.retain(|_, v| *v != 0);
    m
}

fn lignes_de(tx: &Connection, ecriture: i64) -> Resultat<Vec<(i64, LigneCalculee)>> {
    let lignes = tx
        .prepare("SELECT id, compte, client_id, fournisseur_id, libelle, debit, credit, echeance FROM ecritures_lignes WHERE ecriture_id = ?1 ORDER BY ordre, id")?
        .query_map([ecriture], |r| {
            Ok((
                r.get(0)?,
                LigneCalculee {
                    compte: r.get(1)?,
                    client_id: r.get(2)?,
                    fournisseur_id: r.get(3)?,
                    libelle: r.get(4)?,
                    debit: r.get(5)?,
                    credit: r.get(6)?,
                    echeance: r.get(7)?,
                },
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(lignes)
}

fn appliquer(tx: &Transaction<'_>, ctx: &Contexte, source: &str, voulues: Vec<EcritureCalculee>, motif_source: bool, bilan: &mut Actualisation) -> Resultat<()> {
    let enregistrees: Vec<Enregistree> = tx
        .prepare("SELECT id, cle, role, validee_le IS NOT NULL, journal, piece_date FROM ecritures WHERE source = ?1 ORDER BY id")?
        .query_map([source], |r| Ok(Enregistree { id: r.get(0)?, cle: r.get(1)?, role: r.get(2)?, validee: r.get(3)?, journal: r.get(4)?, piece_date: r.get(5)? }))?
        .collect::<rusqlite::Result<_>>()?;
    let mut cles: BTreeSet<String> = enregistrees.iter().map(|e| e.cle.clone()).collect();
    cles.extend(voulues.iter().map(|e| e.cle.clone()));
    for cle in cles {
        let voulue = voulues.iter().find(|e| e.cle == cle);
        let de_la_cle: Vec<&Enregistree> = enregistrees.iter().filter(|e| e.cle == cle).collect();
        let validees: Vec<&&Enregistree> = de_la_cle.iter().filter(|e| e.validee).collect();
        let en_cours = |role: &str| de_la_cle.iter().find(|e| !e.validee && e.role == role).map(|e| e.id);
        let (normale, contre) = (en_cours("normale"), en_cours("contrepassation"));

        if validees.is_empty() {
            supprimer(tx, contre, bilan)?;
            match voulue {
                Some(e) => ecrire(tx, ctx, source, e, "normale", None, normale, bilan)?,
                None => supprimer(tx, normale, bilan)?,
            }
            continue;
        }
        // Écritures validées : leur solde par compte, la dernière écriture normale.
        let mut net: BTreeMap<CleSubstance, i64> = BTreeMap::new();
        for v in &validees {
            for (_, l) in lignes_de(tx, v.id)? {
                *net.entry((l.compte.clone(), l.client_id, l.fournisseur_id)).or_insert(0) += l.debit - l.credit;
            }
        }
        net.retain(|_, v| *v != 0);
        let derniere = validees.iter().rev().find(|e| e.role == "normale").copied().copied();
        if !motif_source && normale.is_none() && contre.is_none() {
            // Un réglage a changé : ce qui est validé reste tel quel.
            continue;
        }
        let meme = match voulue {
            None => net.is_empty(),
            Some(e) => {
                substance(&e.lignes) == net && derniere.as_ref().is_some_and(|d| d.journal == e.journal && d.piece_date == e.date)
            }
        };
        if meme {
            supprimer(tx, normale, bilan)?;
            supprimer(tx, contre, bilan)?;
            continue;
        }
        let date_correction = voulue.map(|e| e.date.clone()).unwrap_or_else(aujourd_hui);
        match (&derniere, net.is_empty()) {
            (Some(d), false) => {
                let libelle: String = tx.query_row("SELECT libelle FROM ecritures WHERE id = ?1", [d.id], |r| r.get(0))?;
                let piece: String = tx.query_row("SELECT piece_ref FROM ecritures WHERE id = ?1", [d.id], |r| r.get(0))?;
                let lignes = net
                    .iter()
                    .map(|((compte, client_id, fournisseur_id), solde)| LigneCalculee {
                        compte: compte.clone(),
                        client_id: *client_id,
                        fournisseur_id: *fournisseur_id,
                        libelle: format!("Contre-passation : {libelle}"), // i18n-ignorer : FEC
                        debit: (-solde).max(0),
                        credit: (*solde).max(0),
                        echeance: None,
                    })
                    .collect();
                let e = EcritureCalculee {
                    cle: cle.clone(),
                    journal: d.journal.clone(),
                    date: date_correction.clone(),
                    piece_ref: piece,
                    libelle: format!("Contre-passation : {libelle}"), // i18n-ignorer : FEC
                    lignes,
                };
                ecrire(tx, ctx, source, &e, "contrepassation", Some(d.id), contre, bilan)?;
            }
            _ => supprimer(tx, contre, bilan)?,
        }
        match voulue {
            Some(e) => ecrire(tx, ctx, source, e, "normale", None, normale, bilan)?,
            None => supprimer(tx, normale, bilan)?,
        }
    }
    Ok(())
}

fn supprimer(tx: &Connection, id: Option<i64>, bilan: &mut Actualisation) -> Resultat<()> {
    if let Some(id) = id {
        tx.execute("DELETE FROM ecritures WHERE id = ?1 AND validee_le IS NULL", [id])?;
        bilan.supprimees += 1;
    }
    Ok(())
}

/// Écrit (ou refait sur place) une écriture pas encore validée.
#[allow(clippy::too_many_arguments)]
fn ecrire(
    tx: &Connection,
    ctx: &Contexte,
    source: &str,
    e: &EcritureCalculee,
    role: &str,
    contrepassation_de: Option<i64>,
    existante: Option<i64>,
    bilan: &mut Actualisation,
) -> Resultat<()> {
    let date = date_ouverte(tx, ctx.verrou.as_deref(), &e.date)?;
    let exercice = exercice_pour(tx, &date, bilan)?;
    let id = match existante {
        Some(id) => {
            let avant: (String, String, String, String, String, i64, Option<i64>) = tx.query_row(
                "SELECT journal, date, piece_ref, piece_date, libelle, exercice_id, contrepassation_de FROM ecritures WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
            )?;
            let apres = (e.journal.clone(), date.clone(), e.piece_ref.clone(), e.date.clone(), e.libelle.clone(), exercice, contrepassation_de);
            let mut change = avant != apres;
            if change {
                tx.execute(
                    "UPDATE ecritures SET journal = ?2, date = ?3, piece_ref = ?4, piece_date = ?5, libelle = ?6, exercice_id = ?7,
                            contrepassation_de = ?8, modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
                      WHERE id = ?1",
                    params![id, e.journal, date, e.piece_ref, e.date, e.libelle, exercice, contrepassation_de],
                )?;
            }
            change |= remplacer_lignes(tx, id, &e.lignes)?;
            if change {
                tx.execute("UPDATE ecritures SET modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1", [id])?;
                bilan.modifiees += 1;
            }
            return Ok(());
        }
        None => {
            // Les à-nouveaux du début de la comptabilité sont des écritures d'ouverture.
            let origine = if source.starts_with("ouv_") { "ouverture" } else { "auto" };
            tx.execute(
                "INSERT INTO ecritures (journal, date, piece_ref, piece_date, libelle, origine, source, cle, role, contrepassation_de, exercice_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![e.journal, date, e.piece_ref, e.date, e.libelle, origine, source, e.cle, role, contrepassation_de, exercice],
            )?;
            if role == "contrepassation" {
                bilan.contrepassations += 1;
            } else {
                bilan.creees += 1;
            }
            tx.last_insert_rowid()
        }
    };
    remplacer_lignes(tx, id, &e.lignes)?;
    Ok(())
}

/// Remplace les lignes en gardant celles qui ne changent pas (même compte, tiers, montants,
/// échéance) ; `true` si quelque chose a changé.
pub(super) fn remplacer_lignes(tx: &Connection, ecriture: i64, lignes: &[LigneCalculee]) -> Resultat<bool> {
    let anciennes = lignes_de(tx, ecriture)?;
    let mut utilisees: Vec<bool> = vec![false; anciennes.len()];
    let mut change = false;
    let mut a_inserer = Vec::new();
    for (ordre, l) in lignes.iter().enumerate() {
        let trouvee = anciennes.iter().enumerate().find(|(i, (_, a))| {
            !utilisees[*i] && a.compte == l.compte && a.client_id == l.client_id && a.fournisseur_id == l.fournisseur_id && a.debit == l.debit && a.credit == l.credit && a.echeance == l.echeance
        });
        match trouvee {
            Some((i, (id, a))) => {
                utilisees[i] = true;
                if a.libelle != l.libelle || i != ordre {
                    tx.execute("UPDATE ecritures_lignes SET libelle = ?2, ordre = ?3 WHERE id = ?1", params![id, l.libelle, ordre as i64])?;
                    change |= a.libelle != l.libelle;
                }
            }
            None => a_inserer.push((ordre, l)),
        }
    }
    for (i, (id, _)) in anciennes.iter().enumerate() {
        if !utilisees[i] {
            tx.execute("DELETE FROM ecritures_lignes WHERE id = ?1", [id])?;
            change = true;
        }
    }
    for (ordre, l) in a_inserer {
        tx.execute(
            "INSERT INTO ecritures_lignes (ecriture_id, ordre, compte, client_id, fournisseur_id, libelle, debit, credit, echeance)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![ecriture, ordre as i64, l.compte, l.client_id, l.fournisseur_id, l.libelle, l.debit, l.credit, l.echeance],
        )?;
        change = true;
    }
    Ok(change)
}

// ---------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------

/// Lien vers la pièce d'une source (fiche de la facture, du règlement, de la remise…).
fn lien(conn: &Connection, source: &str, cache: &mut HashMap<String, Option<LienSource>>) -> Resultat<Option<LienSource>> {
    if let Some(l) = cache.get(source) {
        return Ok(l.clone());
    }
    let mut parties = source.split(':');
    let (genre, id) = (parties.next().unwrap_or_default(), parties.next().and_then(|x| x.parse::<i64>().ok()));
    // Un à-nouveau mène à la pièce d'origine.
    let genre = genre.strip_prefix("ouv_").unwrap_or(genre);
    let l = match (genre, id) {
        ("achat", Some(id)) => conn
            .query_row("SELECT type, coalesce(numero, '') FROM documents_achat WHERE id = ?1", [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .optional()?
            .map(|(t, n)| {
                if t == "avoir_fournisseur" {
                    LienSource { route: format!("/avoirs-fournisseurs/{id}"), libelle: tr!(sens = "avoir (document)"; "Avoir fournisseur {numero}", numero = n) }
                } else {
                    LienSource { route: format!("/factures-fournisseurs/{id}"), libelle: tr!("Facture fournisseur {numero}", numero = n) }
                }
            }),
        ("paiement", Some(id)) => conn
            .query_row("SELECT numero FROM paiements_fournisseurs WHERE id = ?1", [id], |r| r.get::<_, String>(0))
            .optional()?
            .map(|n| LienSource { route: format!("/paiements-fournisseurs/{id}"), libelle: tr!("Paiement {numero}", numero = n) }),
        ("virement", Some(id)) => conn
            .query_row("SELECT numero FROM virements_sepa WHERE id = ?1", [id], |r| r.get::<_, String>(0))
            .optional()?
            .map(|n| LienSource { route: format!("/virements-sepa/{id}"), libelle: tr!("Virement SEPA {numero}", numero = n) }),
        ("vente", Some(id)) => conn
            .query_row("SELECT type, coalesce(numero, '') FROM documents_vente WHERE id = ?1", [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .optional()?
            .map(|(t, n)| {
                if t == "avoir" {
                    LienSource { route: format!("/avoirs/{id}"), libelle: tr!(sens = "avoir (document)"; "Avoir {numero}", numero = n) }
                } else {
                    LienSource { route: format!("/factures/{id}"), libelle: tr!("Facture {numero}", numero = n) }
                }
            }),
        ("reglement", Some(id)) => conn
            .query_row("SELECT sens, numero FROM reglements_clients WHERE id = ?1", [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .optional()?
            .map(|(sens, n)| {
                if sens == "remboursement" {
                    LienSource { route: "/remboursements".into(), libelle: tr!("Remboursement {numero}", numero = n) }
                } else {
                    LienSource { route: format!("/encaissements/{id}"), libelle: tr!(sens = "règlement client"; "Règlement {numero}", numero = n) }
                }
            }),
        ("remise", Some(id)) => conn
            .query_row("SELECT coalesce(numero, '') FROM remises_cheques WHERE id = ?1", [id], |r| r.get::<_, String>(0))
            .optional()?
            .map(|n| LienSource { route: format!("/remises-cheques/{id}"), libelle: tr!(sens = "remise bancaire"; "Remise {numero}", numero = n) }),
        ("ecart", Some(id)) => conn
            .query_row(
                "SELECT a.reglement_id, rg.numero, e.document_id, d.numero FROM affectations a
                   LEFT JOIN reglements_clients rg ON rg.id = a.reglement_id
                   LEFT JOIN echeances_clients e ON e.id = a.echeance_id
                   LEFT JOIN documents_vente d ON d.id = e.document_id WHERE a.id = ?1",
                [id],
                |r| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, Option<String>>(3)?)),
            )
            .optional()?
            .and_then(|(reglement, numero, document, facture)| match (reglement, document) {
                (Some(r), _) => Some(LienSource { route: format!("/encaissements/{r}"), libelle: tr!(sens = "règlement client"; "Règlement {numero}", numero = numero.unwrap_or_default()) }),
                (None, Some(d)) => Some(LienSource { route: format!("/factures/{d}"), libelle: tr!("Facture {numero}", numero = facture.unwrap_or_default()) }),
                _ => None,
            }),
        _ => None,
    };
    cache.insert(source.to_string(), l.clone());
    Ok(l)
}

const SELECT_RESUME: &str = "SELECT e.id, e.journal, e.date, e.piece_ref, e.piece_date, e.libelle, e.origine, e.source, e.role, e.numero,
        e.validee_le IS NOT NULL, (SELECT coalesce(sum(debit), 0) FROM ecritures_lignes l WHERE l.ecriture_id = e.id)
   FROM ecritures e";

fn resume(r: &rusqlite::Row<'_>) -> rusqlite::Result<EcritureResume> {
    Ok(EcritureResume {
        id: r.get(0)?,
        journal: r.get(1)?,
        date: r.get(2)?,
        piece_ref: r.get(3)?,
        piece_date: r.get(4)?,
        libelle: r.get(5)?,
        origine: r.get(6)?,
        source: r.get(7)?,
        role: r.get(8)?,
        numero: r.get(9)?,
        validee: r.get(10)?,
        total: r.get(11)?,
        lien: None,
    })
}

fn avec_liens(conn: &Connection, mut liste: Vec<EcritureResume>) -> Resultat<Vec<EcritureResume>> {
    let mut cache = HashMap::new();
    for e in &mut liste {
        if let Some(s) = e.source.clone() {
            e.lien = lien(conn, &s, &mut cache)?;
        }
    }
    Ok(liste)
}

/// Anomalies de la comptabilité, dans la langue de l'interface (après `actualiser`).
pub fn anomalies(conn: &Connection) -> Resultat<Vec<Anomalie>> {
    anomalies_en(conn, langue_interface())
}

/// Anomalies écrites dans `langue`. `compta_anomalies` garde le message dans la langue de
/// l'interface au moment du calcul : chaque source en anomalie est recalculée ici (calcul pur,
/// sans écriture, seulement pour les sources en anomalie) pour écrire ses messages dans `langue`.
/// Si le calcul ne donne plus les mêmes anomalies (source pas encore actualisée), le message
/// enregistré reste.
pub(crate) fn anomalies_en(conn: &Connection, langue: Langue) -> Resultat<Vec<Anomalie>> {
    let lignes: Vec<(String, String, String)> = conn
        .prepare("SELECT source, gravite, message FROM compta_anomalies ORDER BY gravite = 'avertissement', id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let messages = if lignes.is_empty() { HashMap::new() } else { messages_recalcules(conn, langue, &lignes)? };
    let mut rang: HashMap<&str, usize> = HashMap::new();
    let mut cache = HashMap::new();
    let mut liste = Vec::new();
    for (source, gravite, message) in &lignes {
        let message = match (messages.get(source.as_str()), gravite.as_str()) {
            (Some((Some(erreur), _)), "erreur") => erreur.clone(),
            (Some((_, avertissements)), "avertissement") => {
                let n = rang.entry(source.as_str()).or_default();
                *n += 1;
                avertissements.get(*n - 1).cloned().unwrap_or_else(|| message.clone())
            }
            _ => message.clone(),
        };
        let lien = lien(conn, source, &mut cache)?;
        liste.push(Anomalie { source: source.clone(), gravite: gravite.clone(), message, lien });
    }
    // Acomptes reçus sans facture d'acompte : leur TVA est due à l'encaissement.
    let acomptes: Vec<(i64, String, i64)> = conn
        .prepare(
            "SELECT r.id, r.numero, r.montant - coalesce((SELECT sum(a.montant) FROM affectations a
                                                         WHERE a.reglement_id = r.id AND a.annulee_le IS NULL), 0)
               FROM reglements_clients r
              WHERE r.sens = 'encaissement' AND r.document_lie_id IS NOT NULL AND r.date_rejet IS NULL
                AND r.date >= (SELECT debut FROM parametres_comptabilite WHERE id = 1)",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, numero, libre) in acomptes.into_iter().filter(|a| a.2 > 0) {
        liste.push(Anomalie {
            source: format!("reglement:{id}"),
            gravite: "avertissement".into(),
            message: tr!(langue;
                "Acompte {numero} reçu sans facture d'acompte ({montant} non facturés) : sa TVA est due à l'encaissement. Établissez la facture d'acompte.",
                numero = numero,
                montant = crate::commun::format::euros(langue, libre)
            ),
            lien: Some(LienSource { route: format!("/encaissements/{id}"), libelle: tr!(langue, sens = "règlement client"; "Règlement {numero}", numero = numero) }),
        });
    }
    Ok(liste)
}

/// Messages recalculés dans `langue` des sources en anomalie : (erreur, avertissements), gardés
/// seulement s'ils correspondent, en nombre, à ceux enregistrés.
fn messages_recalcules<'a>(conn: &Connection, langue: Langue, lignes: &'a [(String, String, String)]) -> Resultat<HashMap<&'a str, (Option<String>, Vec<String>)>> {
    let mut ctx = Contexte::charger(conn)?;
    ctx.langue = langue;
    let mut comptes: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for (source, gravite, _) in lignes {
        let c = comptes.entry(source.as_str()).or_default();
        if gravite == "erreur" {
            c.0 += 1;
        } else {
            c.1 += 1;
        }
    }
    let mut messages = HashMap::new();
    for (source, (erreurs, avertissements)) in comptes {
        // Un calcul qui échoue (base modifiée entre-temps) : les messages enregistrés restent.
        let Ok(calcul) = generation::calculer(conn, &ctx, source) else { continue };
        if usize::from(calcul.erreur.is_some()) == erreurs && calcul.avertissements.len() == avertissements {
            messages.insert(source, (calcul.erreur, calcul.avertissements));
        }
    }
    Ok(messages)
}

/// Page « Écritures » : actualise, puis toutes les écritures (les plus récentes d'abord).
pub fn tableau(conn: &mut Connection) -> Resultat<TableauEcritures> {
    let actualisation = actualiser(conn)?;
    let liste = conn
        .prepare(&format!("{SELECT_RESUME} ORDER BY e.date DESC, e.id DESC"))? // i18n-ignorer : SQL
        .query_map([], resume)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(TableauEcritures { ecritures: avec_liens(conn, liste)?, anomalies: anomalies(conn)?, actualisation })
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<Ecriture> {
    let resume = conn
        .query_row(&format!("{SELECT_RESUME} WHERE e.id = ?1"), [id], resume)
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Écriture introuvable.")))?;
    let resume = avec_liens(conn, vec![resume])?.remove(0);
    let (exercice, contrepassation_de, validee_le, cree_le, modifie_le): (String, Option<i64>, Option<String>, String, String) = conn.query_row(
        "SELECT x.date_debut || '|' || x.date_fin, e.contrepassation_de, e.validee_le, e.cree_le, e.modifie_le
           FROM ecritures e JOIN exercices x ON x.id = e.exercice_id WHERE e.id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )?;
    let lignes = conn
        .prepare(&format!(
            "SELECT l.id, l.compte, c.libelle, l.client_id, l.fournisseur_id, coalesce(cl.code, f.code),
                    coalesce(CASE cl.type WHEN 'particulier' THEN trim(coalesce(cl.prenom || ' ', '') || coalesce(cl.nom, '')) ELSE cl.raison_sociale END,
                             f.raison_sociale),
                    l.libelle, l.debit, l.credit, l.echeance, l.lettrage, {PARTIEL}
               FROM ecritures_lignes l
               JOIN comptes c ON c.numero = l.compte
               LEFT JOIN clients cl ON cl.id = l.client_id
               LEFT JOIN fournisseurs f ON f.id = l.fournisseur_id
              WHERE l.ecriture_id = ?1 ORDER BY l.ordre, l.id",
            PARTIEL = super::etats::PARTIEL
        ))?
        .query_map([id], |r| {
            Ok(LigneEcriture {
                id: r.get(0)?,
                compte: r.get(1)?,
                compte_libelle: r.get(2)?,
                client_id: r.get(3)?,
                fournisseur_id: r.get(4)?,
                tiers_code: r.get(5)?,
                tiers_nom: r.get(6)?,
                libelle: r.get(7)?,
                debit: r.get(8)?,
                credit: r.get(9)?,
                echeance: r.get(10)?,
                lettrage: r.get(11)?,
                lettrage_partiel: r.get(12)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Ecriture { resume, exercice, contrepassation_de, validee_le, cree_le, modifie_le, lignes })
}

/// Les écritures de ces sources (fiche d'une facture et son à-nouveau, d'un règlement, d'une
/// remise, d'un paiement…), après actualisation.
pub fn des_sources(conn: &mut Connection, sources: &[String]) -> Resultat<Vec<Ecriture>> {
    actualiser(conn)?;
    let mut ids: Vec<(String, i64)> = Vec::new();
    let mut stmt = conn.prepare("SELECT date, id FROM ecritures WHERE source = ?1")?;
    for source in sources {
        ids.extend(stmt.query_map([source], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?);
    }
    drop(stmt);
    ids.sort();
    ids.into_iter().map(|(_, id)| lire(conn, id)).collect()
}

/// Les écritures d'une source.
#[cfg(test)]
pub fn de_la_source(conn: &mut Connection, source: &str) -> Resultat<Vec<Ecriture>> {
    des_sources(conn, &[source.to_string()])
}
