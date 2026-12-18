//! Envoi d'une demande de prix ou d'une commande au fournisseur par email (étape 7A) : modèle
//! d'email du type, destinataire (contact du document, contact principal, email du fournisseur),
//! PDF joint. Envoyé, le PDF est archivé (`documents_achat_fichiers`) et un brouillon passe à
//! « envoyée ».

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use super::impression;
use super::model::DocumentAchat;
use super::repo;
use super::EtatAchat;
use crate::commun::audit::{self, ActionAudit};
use crate::commun::{format, textes};
use crate::email::envoi::{self as courriel, CanalEnvoi, Courriel, ModeleResume, PreparationEnvoi, SaisieEnvoi, Suggestion};
use crate::email::modeles::{self, ModeleEmail};
use crate::email::parametres as reglages_email;
use crate::tr;
use crate::error::{AppError, Resultat};
use crate::impression::emetteur::{self, EmetteurFige};
use crate::impression::fichiers::empreinte;

/// Adresses proposées : les contacts du fournisseur (le principal d'abord), puis son email.
fn suggestions(conn: &Connection, d: &DocumentAchat) -> Resultat<Vec<Suggestion>> {
    let mut stmt = conn.prepare(
        "SELECT trim(coalesce(civilite || ' ', '') || coalesce(prenom || ' ', '') || coalesce(nom, '')), email
           FROM contacts WHERE fournisseur_id = ?1 AND nullif(trim(email), '') IS NOT NULL ORDER BY principal DESC, nom",
    )?;
    let mut liste = stmt
        .query_map([d.fournisseur_id], |r| Ok(Suggestion { nom: r.get(0)?, email: r.get(1)? }))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let email: Option<String> =
        conn.query_row("SELECT nullif(trim(email), '') FROM fournisseurs WHERE id = ?1", [d.fournisseur_id], |r| r.get(0)).optional()?.flatten();
    if let Some(e) = email.filter(|e| !liste.iter().any(|s| s.email.eq_ignore_ascii_case(e))) {
        liste.push(Suggestion { nom: d.fournisseur_nom.clone(), email: e });
    }
    Ok(liste)
}

/// Destinataire proposé : le contact du document, sinon le premier proposé.
fn destinataire(conn: &Connection, d: &DocumentAchat, suggestions: &[Suggestion]) -> Resultat<Option<String>> {
    if let Some(id) = d.contact_id {
        let email: Option<String> = conn
            .query_row("SELECT nullif(trim(email), '') FROM contacts WHERE id = ?1 AND fournisseur_id = ?2", params![id, d.fournisseur_id], |r| r.get(0))
            .optional()?
            .flatten();
        if email.is_some() {
            return Ok(email);
        }
    }
    Ok(suggestions.first().map(|s| s.email.clone()))
}

/// « Bonjour Madame Roux, » pour un contact avec une civilité, sinon « Madame, Monsieur, » : dans
/// la langue du document.
fn formule(conn: &Connection, d: &DocumentAchat) -> Resultat<String> {
    if let Some(id) = d.contact_id {
        let contact: Option<(Option<String>, Option<String>)> =
            conn.query_row("SELECT civilite, nom FROM contacts WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        if let Some((Some(civilite), Some(nom))) = contact {
            if let Some(f) = courriel::formule_civilite(d.langue, &civilite, &nom) {
                return Ok(f);
            }
        }
    }
    Ok(courriel::formule_sans_nom(d.langue))
}

fn valeurs(conn: &Connection, d: &DocumentAchat, e: &EmetteurFige, signature: &str) -> Resultat<HashMap<&'static str, String>> {
    let s = &e.societe;
    let mut v: HashMap<&'static str, String> = HashMap::new();
    let langue = d.langue;
    v.insert("type_document", d.type_document.libelle_minuscule(langue));
    v.insert("numero", d.numero.clone().unwrap_or_default());
    v.insert("date", format::date(langue, &d.date));
    v.insert("objet", d.objet.clone().unwrap_or_default());
    v.insert("total_ht", format::euros(langue, d.total_ht));
    v.insert("total_ttc", format::euros(langue, d.total_ttc));
    v.insert("fournisseur", d.fournisseur_nom.clone());
    v.insert("notre_numero_client", d.notre_numero_client.clone().unwrap_or_default());
    v.insert("livraison", d.date_livraison.as_deref().map(|j| format::date(langue, j)).unwrap_or_default());
    v.insert("contact", d.contact.clone().unwrap_or_default());
    v.insert("formule", formule(conn, d)?);
    v.insert("entreprise", s.nom_commercial.clone().unwrap_or_else(|| e.nom_legal.clone()));
    v.insert("telephone", s.telephone.clone().unwrap_or_default());
    v.insert("email", s.email.clone().unwrap_or_default());
    v.insert("site_web", s.site_web.clone().unwrap_or_default());
    let signature = modeles::resoudre(&textes::traduit(conn, "parametres_email", 1, "signature", langue, signature), &v);
    v.insert("signature", signature);
    Ok(v)
}

/// La boîte d'envoi d'un document d'achat, avec le modèle choisi (ou celui par défaut du type).
pub fn preparer(conn: &Connection, chemin_base: &Path, id: i64, modele_id: Option<i64>) -> Resultat<PreparationEnvoi> {
    preparer_document(conn, chemin_base, &repo::lire(conn, id)?, modele_id)
}

/// La boîte d'envoi d'un document déjà lu : objet et corps par défaut, variables et nom du PDF
/// dans la langue du document (les modèles d'e-mail et la signature dans leur traduction, sinon en français).
pub(crate) fn preparer_document(conn: &Connection, chemin_base: &Path, d: &DocumentAchat, modele_id: Option<i64>) -> Resultat<PreparationEnvoi> {
    let p = reglages_email::lire(conn, chemin_base)?;
    let e = emetteur::actuel(conn)?;
    let modeles_du_type = modeles::du_type(conn, d.type_document.as_str())?;
    let choisi: Option<ModeleEmail> = match modele_id {
        Some(m) => modeles::lire(conn, m)?,
        None => modeles_du_type.first().cloned(),
    };
    let v = valeurs(conn, d, &e, &p.signature)?;
    let (objet, corps) = match &choisi {
        Some(m) => {
            let texte = |champ: &str, francais: &str| textes::traduit(conn, "modeles_email", m.id.unwrap_or_default(), champ, d.langue, francais);
            (modeles::resoudre(&texte("objet", &m.objet), &v), modeles::resoudre(&texte("corps", &m.corps), &v))
        }
        None => (format!("{} {}", d.type_document.libelle(d.langue), d.numero.clone().unwrap_or_default()), format!("{}\n\n{}", v["formule"], v["signature"])),
    };
    let proposees = suggestions(conn, d)?;
    Ok(PreparationEnvoi {
        a: destinataire(conn, d, &proposees)?.unwrap_or_default(),
        cc: String::new(),
        suggestions: proposees,
        modeles: modeles_du_type.iter().filter_map(|m| m.id.map(|id| ModeleResume { id, nom: m.nom.clone(), par_defaut: m.par_defaut })).collect(),
        modele_id: choisi.and_then(|m| m.id),
        objet,
        corps,
        piece_jointe: courriel::nom_ascii(&impression::nom_fichier(d)),
        fige: false,
        configure: p.configure,
        expediteur: p.expediteur_email.clone(),
        copie_a_moi: p.copie_a_moi,
    })
}

/// Email prêt à partir, et ce qu'il faut en garder.
pub struct PretAchat {
    pub canal: CanalEnvoi,
    pub document_id: i64,
    type_document: &'static str,
    numero: Option<String>,
    destinataires: Value,
    objet: String,
    corps: String,
    piece: String,
    octets: Vec<u8>,
    message_id: String,
}

/// Construit l'email (sans l'envoyer) : contrôles, PDF du document tel qu'il est.
pub fn preparer_message(conn: &Connection, chemin_base: &Path, id: i64, saisie: &SaisieEnvoi) -> Resultat<PretAchat> {
    let d = repo::lire(conn, id)?;
    if !d.actions.contains(&super::ActionAchat::EnvoyerEmail) {
        return Err(AppError::validation("action", tr!("Ce document ne s'envoie plus au fournisseur.")));
    }
    let p = reglages_email::lire(conn, chemin_base)?;
    if !p.configure {
        return Err(AppError::validation("email", tr!("L'envoi d'emails n'est pas réglé : Préférences › Email.")));
    }
    let a = courriel::adresses(&saisie.a, "a")?;
    if a.is_empty() {
        return Err(AppError::validation("a", tr!("Indiquez au moins un destinataire.")));
    }
    let cc = courriel::adresses(&saisie.cc, "cc")?;
    let objet = saisie.objet.trim().to_string();
    if objet.is_empty() {
        return Err(AppError::validation("objet", tr!("L'objet est obligatoire.")));
    }
    let corps = saisie.corps.trim_end().to_string();
    let pdf = impression::pdf(conn, id)?;
    let e = emetteur::actuel(conn)?;
    let de = courriel::expediteur(&p, &e)?;
    let message_id = courriel::identifiant_message(id, &de);
    let piece = courriel::nom_ascii(&pdf.nom);
    let pieces_jointes = vec![(piece.clone(), pdf.octets.clone())];
    let (canal, destinataires) =
        courriel::construire_canal(conn, chemin_base, &p, &de, &Courriel { a: &a, cc: &cc, objet: &objet, corps: &corps, pieces: &pieces_jointes }, &message_id)?;
    Ok(PretAchat {
        canal,
        document_id: id,
        type_document: d.type_document.as_str(),
        numero: d.numero.clone(),
        destinataires,
        objet,
        corps,
        piece: pdf.nom,
        octets: pdf.octets,
        message_id,
    })
}

/// Inscrit l'envoi au journal des emails ; envoyé, le PDF est archivé et un brouillon passe à
/// « envoyée ».
pub fn journaliser(conn: &mut Connection, pret: &PretAchat, erreur: Option<&str>) -> Resultat<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO envois_email (document_id, document_type, document_numero, destinataires, objet, corps, piece_jointe,
                                   fichier_sha256, statut, erreur, message_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            pret.document_id,
            pret.type_document,
            pret.numero,
            pret.destinataires.to_string(),
            pret.objet,
            pret.corps,
            courriel::nom_ascii(&pret.piece),
            empreinte(&pret.octets),
            if erreur.is_none() { "envoye" } else { "echec" },
            erreur,
            pret.message_id,
        ],
    )?;
    let envoi = tx.last_insert_rowid();
    if erreur.is_none() {
        let version = archiver(&tx, pret.document_id, "envoi", &pret.piece, "application/pdf", &pret.octets)?;
        tx.execute(
            "UPDATE documents_achat SET etat = CASE WHEN etat = ?2 THEN 'envoyee' ELSE etat END,
                    envoye_le = coalesce(envoye_le, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
              WHERE id = ?1",
            params![pret.document_id, EtatAchat::Brouillon],
        )?;
        audit::tracer(
            &tx,
            pret.type_document,
            pret.document_id,
            ActionAudit::Validation,
            Some(&json!({ "action": "envoyer_email", "a": pret.destinataires["a"], "version": version, "envoi": envoi })),
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// Archive un fichier du document (nouvelle version) ; renvoie son numéro de version.
pub(crate) fn archiver(tx: &rusqlite::Transaction<'_>, document_id: i64, origine: &str, nom: &str, mime: &str, octets: &[u8]) -> Resultat<i64> {
    let version: i64 =
        tx.query_row("SELECT coalesce(max(version), 0) + 1 FROM documents_achat_fichiers WHERE document_id = ?1", [document_id], |r| r.get(0))?;
    tx.execute(
        "INSERT INTO documents_achat_fichiers (document_id, version, origine, nom_fichier, mime, sha256, taille, contenu)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![document_id, version, origine, nom, mime, empreinte(octets), octets.len() as i64, octets],
    )?;
    Ok(version)
}

/// Contenu d'un fichier archivé.
pub fn fichier(conn: &Connection, fichier_id: i64) -> Resultat<(String, String, Vec<u8>)> {
    conn.query_row("SELECT nom_fichier, mime, contenu FROM documents_achat_fichiers WHERE id = ?1", [fichier_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Fichier introuvable.")))
}
