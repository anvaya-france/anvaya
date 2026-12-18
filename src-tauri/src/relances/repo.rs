//! Relances faites : création (numéro, textes et montants figés, lettre archivée), email
//! préparé puis inscrit au journal, historique ; suivi des échéances (litige, date convenue,
//! commentaire) et suspension des relances d'un client.

use std::path::Path;

use chrono::NaiveDate;
use rusqlite::{named_params, params, Connection, OptionalExtension};
use serde_json::{json, Value};

use super::lettres::{self, nom_lettre};
use super::model::{DemandeRelance, LigneRelance, RelanceDetail, RelanceResume, SaisieSuiviEcheance, SuspensionClient};
use super::{parametres, propositions};
use crate::commun::audit::{self, ActionAudit};
use crate::commun::numerotation;
use crate::commun::saisie::texte;
use crate::email::envoi::{self as courriel, CanalEnvoi, Courriel};
use crate::email::parametres as reglages_email;
use crate::error::{AppError, Resultat};
use crate::i18n::Langue;
use crate::impression::emetteur;
use crate::impression::fichiers::empreinte;
use crate::impression::pieces::{self, TypePiece};
use crate::reglements::statut::nom_client_sql;
use crate::tr;

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

fn select_resume() -> String {
    format!(
        "SELECT r.id, r.numero, r.date, r.client_id, c.code, {nom}, r.niveau, n.libelle, r.canal, r.destinataire,
                r.total_du, r.penalites, r.indemnites, r.statut_envoi, r.erreur_envoi,
                (SELECT group_concat(numero, ', ') FROM (
                    SELECT DISTINCT d.numero FROM relances_lignes l
                      JOIN echeances_clients e ON e.id = l.echeance_id
                      JOIN documents_vente d ON d.id = e.document_id
                     WHERE l.relance_id = r.id ORDER BY d.numero))
           FROM relances r
           JOIN clients c ON c.id = r.client_id
           JOIN niveaux_relance n ON n.niveau = r.niveau",
        nom = nom_client_sql("c")
    )
}

fn resume(r: &rusqlite::Row<'_>) -> rusqlite::Result<RelanceResume> {
    let total_du: i64 = r.get(10)?;
    let penalites: i64 = r.get(11)?;
    let indemnites: i64 = r.get(12)?;
    let factures: Option<String> = r.get(15)?;
    Ok(RelanceResume {
        id: r.get(0)?,
        numero: r.get(1)?,
        date: r.get(2)?,
        client_id: r.get(3)?,
        client_code: r.get(4)?,
        client_nom: r.get(5)?,
        niveau: r.get(6)?,
        libelle_niveau: r.get(7)?,
        canal: r.get(8)?,
        destinataire: r.get(9)?,
        total_du,
        penalites,
        indemnites,
        total_reclame: total_du + penalites + indemnites,
        statut_envoi: r.get(13)?,
        erreur_envoi: r.get(14)?,
        factures: factures.map(|f| f.split(", ").map(String::from).collect()).unwrap_or_default(),
    })
}

/// Relances, les plus récentes d'abord : d'un client, d'une facture, ou toutes.
pub fn lister(conn: &Connection, client_id: Option<i64>, document_id: Option<i64>) -> Resultat<Vec<RelanceResume>> {
    let sql = format!(
        "{} WHERE (?1 IS NULL OR r.client_id = ?1)
             AND (?2 IS NULL OR EXISTS (SELECT 1 FROM relances_lignes l JOIN echeances_clients e ON e.id = l.echeance_id
                                         WHERE l.relance_id = r.id AND e.document_id = ?2))
           ORDER BY r.date DESC, r.id DESC",
        select_resume()
    );
    let mut stmt = conn.prepare(&sql)?;
    let liste = stmt.query_map(params![client_id, document_id], resume)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<RelanceDetail> {
    let resume = conn
        .query_row(&format!("{} WHERE r.id = ?1", select_resume()), [id], resume)
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Relance introuvable.")))?;
    let (objet, corps, note, date_limite, taux_penalites) = conn.query_row(
        "SELECT objet, corps, note, date_limite, taux_penalites FROM relances WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )?;
    let mut stmt = conn.prepare(
        "SELECT l.echeance_id, e.document_id, d.numero, e.nature, l.reste, l.jours_retard, l.penalites, l.indemnite
           FROM relances_lignes l
           JOIN echeances_clients e ON e.id = l.echeance_id
           JOIN documents_vente d ON d.id = e.document_id
          WHERE l.relance_id = ?1 ORDER BY d.date, d.id, e.nature",
    )?;
    let lignes = stmt
        .query_map([id], |r| {
            Ok(LigneRelance {
                echeance_id: r.get(0)?,
                document_id: r.get(1)?,
                numero: r.get(2)?,
                nature: r.get(3)?,
                reste: r.get(4)?,
                jours_retard: r.get(5)?,
                penalites: r.get(6)?,
                indemnite: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(RelanceDetail { resume, objet, corps, note, date_limite, taux_penalites, lignes })
}

/// Fait une relance demandée, le `jour` : numéro, textes, montants et échéances figés ; la
/// lettre (aussi pour un email) est rendue et archivée. L'email est envoyé ensuite (`envoyer`).
pub fn creer(conn: &mut Connection, d: &DemandeRelance, jour: &str, email_regle: bool) -> Resultat<i64> {
    if !matches!(d.canal.as_str(), "lettre" | "email" | "telephone") {
        return erreur("canal", tr!("Canal : lettre, email ou téléphone."));
    }
    let prop = propositions::pour_client(conn, jour, d.client_id, Some(d.niveau))?;
    let n = parametres::niveau(conn, d.niveau)?;
    let p = parametres::lire(conn)?;
    if d.canal == "email" {
        if prop.email.is_none() {
            return erreur("canal", tr!("Ce client n'a pas d'adresse email : relancez-le par lettre."));
        }
        if !email_regle {
            return erreur("canal", tr!("L'envoi d'emails n'est pas réglé : Préférences › Email."));
        }
    }
    let note = texte(d.note.clone());
    let e = emetteur::actuel(conn)?;
    let textes = lettres::textes(conn, &prop, &n, &p, &e)?;
    let tx = conn.transaction()?;
    let numero = numerotation::prochain_numero(&tx, "relance", jour)?;
    let donnees = if d.canal == "telephone" { None } else { Some(lettres::donnees_lettre(&tx, &prop, &n, &p, &textes, Some(&numero), jour)?) };
    let (objet, corps, destinataire) = match d.canal.as_str() {
        "email" => (textes.objet_email.clone(), textes.corps_email.clone(), prop.email.clone()),
        "lettre" => {
            let adresse = donnees.as_ref().and_then(|x| x["destinataire"]["lignes"].as_array().cloned()).unwrap_or_default();
            let lignes: Vec<String> = std::iter::once(prop.client_nom.clone()).chain(adresse.iter().filter_map(|l| l.as_str().map(String::from))).collect();
            (textes.objet_lettre.clone(), textes.lettre_texte.clone(), Some(lignes.join("\n")))
        }
        _ => (format!("{} par téléphone", n.libelle), note.clone().unwrap_or_default(), None), // i18n-ignorer : donnée (objet enregistré)
    };
    tx.execute(
        "INSERT INTO relances (numero, client_id, niveau, date, canal, destinataire, objet, corps, note, total_du, penalites,
                               indemnites, taux_penalites, date_limite, donnees, statut_envoi, langue)
         VALUES (:numero, :client, :niveau, :date, :canal, :destinataire, :objet, :corps, :note, :du, :penalites, :indemnites,
                 :taux, :limite, :donnees, :statut, :langue)",
        named_params! {
            ":numero": numero, ":client": d.client_id, ":niveau": d.niveau, ":date": jour, ":canal": d.canal,
            ":destinataire": destinataire, ":objet": objet, ":corps": corps, ":note": note,
            ":du": prop.total_du, ":penalites": prop.penalites, ":indemnites": prop.indemnites,
            ":taux": if prop.penalites > 0 { p.taux_penalites } else { 0 }, ":limite": prop.date_limite,
            ":donnees": donnees.as_ref().map(Value::to_string),
            ":statut": (d.canal == "email").then_some("a_envoyer"),
            // La langue du client, celle des textes figés de la relance.
            ":langue": textes.langue,
        },
    )?;
    let id = tx.last_insert_rowid();
    for l in &prop.echeances {
        tx.execute(
            "INSERT INTO relances_lignes (relance_id, echeance_id, reste, jours_retard, penalites, indemnite) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, l.echeance_id, l.reste, l.jours_retard, l.penalites, l.indemnite],
        )?;
    }
    if let Some(donnees) = donnees {
        let (octets, _) = lettres::rendre_lettre(&tx, donnees, &format!("anvaya/relance/{id}"), jour, textes.langue)?;
        pieces::stocker(&tx, TypePiece::Relance, id, &nom_lettre(textes.langue, &numero, &prop.client_nom), &octets)?;
    }
    audit::tracer(
        &tx,
        "relance",
        id,
        ActionAudit::Creation,
        Some(&json!({ "numero": numero, "client": d.client_id, "niveau": d.niveau, "canal": d.canal, "totalDu": prop.total_du })),
    )?;
    tx.commit()?;
    Ok(id)
}

/// Email d'une relance prêt à partir, et ce qu'il faut en garder au journal.
pub struct PretRelance {
    pub canal: CanalEnvoi,
    pub relance_id: i64,
    numero: String,
    destinataires: Value,
    objet: String,
    corps: String,
    pieces: String,
    empreinte: String,
    message_id: String,
}

/// Prépare l'email d'une relance : son texte figé, la lettre en PDF, les factures si le niveau
/// le prévoit (leur original figé).
pub fn preparer_email(conn: &Connection, chemin_base: &Path, id: i64) -> Resultat<PretRelance> {
    #[allow(clippy::type_complexity)]
    let (numero, canal, destinataire, objet, corps, niveau, client, langue): (String, String, Option<String>, String, String, i64, String, Langue) = conn
        .query_row(
            &format!(
                "SELECT r.numero, r.canal, r.destinataire, r.objet, r.corps, r.niveau, {}, r.langue FROM relances r JOIN clients c ON c.id = r.client_id WHERE r.id = ?1",
                nom_client_sql("c")
            ),
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Relance introuvable.")))?;
    if canal != "email" {
        return erreur("canal", tr!("Cette relance n'est pas un email."));
    }
    let p = reglages_email::lire(conn, chemin_base)?;
    if !p.configure {
        return erreur("email", tr!("L'envoi d'emails n'est pas réglé : Préférences › Email."));
    }
    let a = courriel::adresses(destinataire.as_deref().unwrap_or_default(), "destinataire")?;
    if a.is_empty() {
        return erreur("destinataire", tr!("Pas d'adresse email pour cette relance."));
    }
    let e = emetteur::actuel(conn)?;
    let de = courriel::expediteur(&p, &e)?;
    let lettre = pieces::original(conn, TypePiece::Relance, id)?.ok_or_else(|| AppError::base(tr!("La lettre de la relance n'a pas été archivée.")))?;
    let mut pieces_jointes = vec![(courriel::nom_ascii(&nom_lettre(langue, &numero, &client)), lettre)];
    if parametres::niveau(conn, niveau)?.joindre_factures {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT e.document_id FROM relances_lignes l JOIN echeances_clients e ON e.id = l.echeance_id WHERE l.relance_id = ?1",
        )?;
        let factures: Vec<i64> = stmt.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        for f in factures {
            let pdf = crate::impression::pdf_du_document(conn, f)?;
            pieces_jointes.push((courriel::nom_ascii(&pdf.nom), pdf.octets));
        }
    }
    let message_id = courriel::identifiant_message(id, &de);
    let (canal, destinataires) = courriel::construire_canal(
        conn,
        chemin_base,
        &p,
        &de,
        &Courriel { a: &a, cc: &[], objet: &objet, corps: &corps, pieces: &pieces_jointes },
        &message_id,
    )?;
    Ok(PretRelance {
        canal,
        relance_id: id,
        numero,
        destinataires,
        objet,
        corps,
        pieces: pieces_jointes.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>().join(", "),
        empreinte: empreinte(&pieces_jointes[0].1),
        message_id,
    })
}

/// Inscrit l'envoi d'une relance au journal des emails et sur la relance.
pub fn journaliser(conn: &mut Connection, pret: &PretRelance, erreur: Option<&str>) -> Resultat<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO envois_email (document_id, document_type, document_numero, destinataires, objet, corps, piece_jointe,
                                   fichier_sha256, statut, erreur, message_id)
         VALUES (?1, 'relance', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            pret.relance_id,
            pret.numero,
            pret.destinataires.to_string(),
            pret.objet,
            pret.corps,
            pret.pieces,
            pret.empreinte,
            if erreur.is_none() { "envoye" } else { "echec" },
            erreur,
            pret.message_id,
        ],
    )?;
    let envoi = tx.last_insert_rowid();
    tx.execute(
        "UPDATE relances SET statut_envoi = ?1, erreur_envoi = ?2, envoi_email_id = ?3 WHERE id = ?4",
        params![if erreur.is_none() { "envoye" } else { "echec" }, erreur, envoi, pret.relance_id],
    )?;
    if erreur.is_none() {
        audit::tracer(
            &tx,
            "relance",
            pret.relance_id,
            ActionAudit::Validation,
            Some(&json!({ "action": "envoyer_email", "a": pret.destinataires["a"], "pieces": pret.pieces, "envoi": envoi })),
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn resume_de(conn: &Connection, id: i64) -> Resultat<RelanceResume> {
    Ok(lire(conn, id)?.resume)
}

// ---------------------------------------------------------------------------
// Suivi des échéances, suspension des relances d'un client
// ---------------------------------------------------------------------------

/// Litige, date convenue avec le client, commentaire d'une échéance.
pub fn modifier_suivi(conn: &mut Connection, echeance_id: i64, s: SaisieSuiviEcheance) -> Resultat<()> {
    let date_document: Option<String> = conn
        .query_row(
            "SELECT d.date FROM echeances_clients e JOIN documents_vente d ON d.id = e.document_id WHERE e.id = ?1",
            [echeance_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(date_document) = date_document else { return erreur("id", tr!("Échéance introuvable.")) };
    let date_report = texte(s.date_report.clone());
    if let Some(d) = &date_report {
        if NaiveDate::parse_from_str(d, "%Y-%m-%d").is_err() {
            return erreur("dateReport", tr!("Date invalide."));
        }
        if d.as_str() < date_document.as_str() {
            return erreur("dateReport", tr!("La date convenue ne peut pas précéder la facture."));
        }
    }
    let motif_litige = if s.litige { texte(s.motif_litige.clone()) } else { None };
    let motif_report = if date_report.is_some() { texte(s.motif_report.clone()) } else { None };
    let remarque = texte(s.remarque.clone());
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE echeances_clients SET litige = :litige, motif_litige = :motif_litige, date_report = :date_report,
                motif_report = :motif_report, remarque = :remarque
          WHERE id = :id",
        named_params! {
            ":litige": s.litige, ":motif_litige": motif_litige, ":date_report": date_report,
            ":motif_report": motif_report, ":remarque": remarque, ":id": echeance_id,
        },
    )?;
    audit::tracer(
        &tx,
        "echeance",
        echeance_id,
        ActionAudit::Modification,
        Some(&json!({ "litige": s.litige, "motifLitige": motif_litige, "dateReport": date_report, "motifReport": motif_report, "remarque": remarque })),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn suspension(conn: &Connection, client_id: i64) -> Resultat<SuspensionClient> {
    conn.query_row("SELECT relances_suspendues, motif_suspension FROM clients WHERE id = ?1", [client_id], |r| {
        Ok(SuspensionClient { suspendues: r.get(0)?, motif: r.get(1)? })
    })
    .optional()?
    .ok_or_else(|| AppError::validation("clientId", tr!("Client introuvable.")))
}

/// Suspend (ou reprend) les relances d'un client : il n'est plus proposé dans « Relances à faire ».
pub fn suspendre(conn: &mut Connection, client_id: i64, suspendues: bool, motif: Option<String>) -> Resultat<SuspensionClient> {
    suspension(conn, client_id)?;
    let motif = if suspendues { texte(motif) } else { None };
    let tx = conn.transaction()?;
    tx.execute("UPDATE clients SET relances_suspendues = ?1, motif_suspension = ?2 WHERE id = ?3", params![suspendues, motif, client_id])?;
    audit::tracer(&tx, "client", client_id, ActionAudit::Modification, Some(&json!({ "action": "relances", "suspendues": suspendues, "motif": motif })))?;
    tx.commit()?;
    suspension(conn, client_id)
}
