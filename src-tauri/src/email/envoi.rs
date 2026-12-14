//! Envoi d'un document de vente par email : destinataire proposé, modèle rempli, message avec
//! le PDF (l'original figé pour une facture ou un avoir émis), journal des envois.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::{Message, SmtpTransport};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::graph::{self, MODE_MICROSOFT_GRAPH, MessageGraph, PointsAccesGraph, SecretsGraph};
use super::modeles::{self, ModeleEmail};
use super::parametres::{self, adresse, ParametresEmail};
use super::smtp;
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::impression::emetteur::{self, EmetteurFige};
use crate::impression::fichiers::{self, empreinte, Origine};
use crate::impression::{self, donnees};
use crate::ventes::mentions::{date_fr, euros_fr};
use crate::ventes::model::DocumentDetail;
use crate::ventes::{repo, Action, Etat, TypeDocument};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub nom: String,
    pub email: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeleResume {
    pub id: i64,
    pub nom: String,
    pub par_defaut: bool,
}

/// Ce que la boîte d'envoi propose : destinataire, modèle rempli, pièce jointe.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparationEnvoi {
    pub a: String,
    pub cc: String,
    pub suggestions: Vec<Suggestion>,
    pub modeles: Vec<ModeleResume>,
    pub modele_id: Option<i64>,
    pub objet: String,
    pub corps: String,
    pub piece_jointe: String,
    /// La pièce jointe est l'original figé (facture ou avoir émis).
    pub fige: bool,
    /// L'envoi est réglé (Préférences › Email).
    pub configure: bool,
    pub expediteur: Option<String>,
    pub copie_a_moi: bool,
}

/// Saisie de la boîte d'envoi ; adresses séparées par des virgules ou des points-virgules.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieEnvoi {
    pub a: String,
    #[serde(default)]
    pub cc: String,
    pub objet: String,
    pub corps: String,
}

/// Un envoi du journal.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvoiEmail {
    pub id: i64,
    pub destinataires: Value,
    pub objet: String,
    pub piece_jointe: Option<String>,
    pub statut: String,
    pub erreur: Option<String>,
    pub envoye_le: String,
}

/// Transport concret sélectionné selon Préférences › Email (SMTP ou Microsoft Graph).
#[derive(Clone)]
pub enum CanalEnvoi {
    Smtp {
        transport: SmtpTransport,
        message: Message,
    },
    MicrosoftGraph {
        chemin_base: PathBuf,
        tenant_id: String,
        client_id: String,
        secrets: SecretsGraph,
        message: MessageGraph,
    },
}

/// Envoie effectivement un message préparé sur son canal (SMTP ou Microsoft Graph).
pub fn envoyer(canal: &CanalEnvoi) -> Result<(), String> {
    match canal {
        CanalEnvoi::Smtp { transport, message } => smtp::envoyer(transport, message),
        CanalEnvoi::MicrosoftGraph {
            chemin_base,
            tenant_id,
            client_id,
            secrets,
            message,
        } => graph::envoyer_avec_rafraichissement(
            &PointsAccesGraph::default(),
            chemin_base,
            tenant_id,
            client_id,
            secrets,
            message,
        ),
    }
}

/// Message prêt à partir, et ce qu'il faut en garder au journal.
pub struct Pret {
    pub canal: CanalEnvoi,
    document_id: i64,
    type_document: TypeDocument,
    numero: Option<String>,
    destinataires: Value,
    objet: String,
    corps: String,
    piece_jointe: String,
    octets: Vec<u8>,
    fige: bool,
    message_id: String,
}

/// Destinataire proposé : contact du document, sinon contact principal, sinon email du client.
pub fn destinataire(conn: &Connection, d: &DocumentDetail) -> Resultat<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT coalesce(
                    (SELECT nullif(trim(ct.email), '') FROM contacts ct WHERE ct.id = ?2 AND ct.client_id = ?1),
                    (SELECT nullif(trim(ct.email), '') FROM contacts ct WHERE ct.client_id = ?1 AND ct.principal = 1),
                    (SELECT nullif(trim(c.email), '') FROM clients c WHERE c.id = ?1))",
            params![d.client_id, d.contact_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten())
}

fn titre_minuscule(d: &DocumentDetail, s: &crate::parametres::societe::Societe) -> String {
    let t = donnees::titre(d, s);
    let mut c = t.chars();
    match c.next() {
        Some(premiere) => premiere.to_lowercase().chain(c).collect(),
        None => t,
    }
}

/// « Bonjour Madame Roux, » (contact ou particulier), sinon « Madame, Monsieur, ».
fn formule(conn: &Connection, d: &DocumentDetail) -> Resultat<String> {
    formule_client(conn, d.client_id, d.contact_id)
}

/// Formule d'appel d'un client : son contact (`contact_id`, sinon aucun), ou lui-même s'il est
/// un particulier avec une civilité ; sinon « Madame, Monsieur, ».
pub fn formule_client(conn: &Connection, client_id: i64, contact_id: Option<i64>) -> Resultat<String> {
    let appel = |civilite: &str| match civilite {
        "M." => Some("Monsieur"),
        "Mme" => Some("Madame"),
        "M. et Mme" => Some("Monsieur et Madame"),
        _ => None,
    };
    if let Some(id) = contact_id {
        let contact: Option<(Option<String>, String)> = conn
            .query_row("SELECT civilite, nom FROM contacts WHERE id = ?1 AND client_id = ?2", params![id, client_id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        if let Some((Some(civilite), nom)) = contact {
            if let Some(a) = appel(&civilite) {
                return Ok(format!("Bonjour {a} {nom},"));
            }
        }
    }
    let client: Option<(Option<String>, Option<String>, String)> = conn
        .query_row("SELECT civilite, nom, type FROM clients WHERE id = ?1", [client_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?;
    if let Some((Some(civilite), Some(nom), type_client)) = client {
        if type_client == "particulier" {
            if let Some(a) = appel(&civilite) {
                return Ok(format!("Bonjour {a} {nom},"));
            }
        }
    }
    Ok("Madame, Monsieur,".into())
}

/// Valeurs des variables des modèles pour un document.
fn valeurs(conn: &Connection, d: &DocumentDetail, e: &EmetteurFige, p: &ParametresEmail) -> Resultat<HashMap<&'static str, String>> {
    let s = &e.societe;
    let commercial: Option<String> = match d.commercial_id {
        Some(id) => conn
            .query_row("SELECT trim(coalesce(prenom || ' ', '') || nom) FROM commerciaux WHERE id = ?1", [id], |r| r.get(0))
            .optional()?,
        None => None,
    };
    let echeance = match (d.date_echeance.as_deref(), d.type_document) {
        (Some(date), _) => date_fr(date),
        (None, TypeDocument::Facture) => "réception de la facture".into(),
        _ => String::new(),
    };
    let mut v: HashMap<&'static str, String> = HashMap::new();
    v.insert("type_document", titre_minuscule(d, &e.societe));
    v.insert("numero", d.numero.clone().unwrap_or_default());
    v.insert("date", date_fr(&d.date));
    v.insert("objet", d.objet.clone().unwrap_or_default());
    v.insert("reference_client", d.reference_client.clone().unwrap_or_default());
    v.insert("total_ht", euros_fr(d.totaux.total_ht));
    v.insert("total_ttc", euros_fr(d.totaux.total_ttc));
    v.insert("net_a_payer", euros_fr(d.totaux.net_a_payer));
    v.insert("echeance", echeance);
    v.insert("validite", d.date_validite.as_deref().map(date_fr).unwrap_or_default());
    v.insert("client", d.client_nom.clone());
    v.insert("code_client", d.client_code.clone());
    v.insert("contact", d.contact.clone().unwrap_or_default());
    v.insert("formule", formule(conn, d)?);
    v.insert("entreprise", s.nom_commercial.clone().unwrap_or_else(|| e.nom_legal.clone()));
    v.insert("telephone", s.telephone.clone().unwrap_or_default());
    v.insert("email", s.email.clone().unwrap_or_default());
    v.insert("site_web", s.site_web.clone().unwrap_or_default());
    v.insert("commercial", commercial.unwrap_or_default());
    let signature = modeles::resoudre(&p.signature, &v);
    v.insert("signature", signature);
    Ok(v)
}

/// Nom de pièce jointe en ASCII (certains logiciels de messagerie affichent mal les accents).
pub fn nom_ascii(nom: &str) -> String {
    nom.chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'À' | 'Â' => 'A',
            'É' | 'È' | 'Ê' => 'E',
            'Ç' => 'C',
            c if c.is_ascii() => c,
            _ => '-',
        })
        .collect()
}

fn fige(d: &DocumentDetail) -> bool {
    matches!(d.type_document, TypeDocument::Facture | TypeDocument::Avoir) && d.etat == Etat::Emis
}

fn type_modele(t: TypeDocument) -> &'static str {
    match t {
        TypeDocument::Devis => "devis",
        TypeDocument::CommandeClient => "commande_client",
        TypeDocument::BonLivraison => "bon_livraison",
        TypeDocument::Facture => "facture",
        TypeDocument::Avoir => "avoir",
    }
}

/// Prépare la boîte d'envoi d'un document, avec le modèle choisi (ou celui par défaut).
pub fn preparer(conn: &Connection, chemin_base: &Path, id: i64, modele_id: Option<i64>) -> Resultat<PreparationEnvoi> {
    let d = repo::lire(conn, id)?;
    let p = parametres::lire(conn, chemin_base)?;
    let e = emetteur::du_document(conn, id)?;
    let modeles = modeles::du_type(conn, type_modele(d.type_document))?;
    let choisi: Option<ModeleEmail> = match modele_id {
        Some(m) => modeles::lire(conn, m)?,
        None => modeles.first().cloned(),
    };
    let v = valeurs(conn, &d, &e, &p)?;
    let (objet, corps) = match &choisi {
        Some(m) => (modeles::resoudre(&m.objet, &v), modeles::resoudre(&m.corps, &v)),
        None => (format!("{} {}", donnees::titre(&d, &e.societe), d.numero.clone().unwrap_or_default()), format!("{}\n\n{}", v["formule"], v["signature"])),
    };
    Ok(PreparationEnvoi {
        a: destinataire(conn, &d)?.unwrap_or_default(),
        cc: String::new(),
        suggestions: suggestions(conn, d.client_id, &d.client_nom)?,
        modeles: modeles.iter().filter_map(|m| m.id.map(|id| ModeleResume { id, nom: m.nom.clone(), par_defaut: m.par_defaut })).collect(),
        modele_id: choisi.and_then(|m| m.id),
        objet,
        corps,
        piece_jointe: nom_ascii(&fichiers::nom_fichier(&d)),
        fige: fige(&d),
        configure: p.configure,
        expediteur: p.expediteur_email.clone(),
        copie_a_moi: p.copie_a_moi,
    })
}

/// Adresses proposées pour un client : ses contacts (le principal d'abord), puis son email.
pub fn suggestions(conn: &Connection, client_id: i64, client_nom: &str) -> Resultat<Vec<Suggestion>> {
    let mut stmt = conn.prepare(
        "SELECT trim(coalesce(civilite || ' ', '') || coalesce(prenom || ' ', '') || nom), email
           FROM contacts WHERE client_id = ?1 AND nullif(trim(email), '') IS NOT NULL ORDER BY principal DESC, nom",
    )?;
    let mut liste: Vec<Suggestion> =
        stmt.query_map([client_id], |r| Ok(Suggestion { nom: r.get(0)?, email: r.get(1)? }))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let email_client: Option<String> = conn.query_row("SELECT nullif(trim(email), '') FROM clients WHERE id = ?1", [client_id], |r| r.get(0))?;
    if let Some(email) = email_client {
        liste.push(Suggestion { nom: client_nom.to_string(), email });
    }
    Ok(liste)
}

/// Adresses d'une saisie, séparées par des virgules, des points-virgules ou des retours à la ligne.
pub fn adresses(texte: &str, champ: &str) -> Resultat<Vec<Mailbox>> {
    let mut liste = Vec::new();
    for morceau in texte.split([',', ';', '\n']).map(str::trim).filter(|m| !m.is_empty()) {
        match adresse(morceau) {
            Some(a) => liste.push(a),
            None => return Err(AppError::validation(champ, format!("Adresse invalide : « {morceau} »."))),
        }
    }
    Ok(liste)
}

pub fn expediteur(p: &ParametresEmail, e: &EmetteurFige) -> Resultat<Mailbox> {
    let email = p.expediteur_email.as_deref().ok_or_else(|| AppError::validation("email", "L'envoi d'emails n'est pas réglé : Préférences › Email."))?;
    let adresse = adresse(email).ok_or_else(|| AppError::validation("expediteurEmail", "Adresse d'expédition invalide."))?;
    let nom = p.expediteur_nom.clone().or_else(|| e.societe.nom_commercial.clone()).unwrap_or_else(|| e.nom_legal.clone());
    Ok(Mailbox::new(Some(nom), adresse.email))
}

pub fn identifiant_message(id: i64, de: &Mailbox) -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default();
    format!("<anvaya.{id}.{nanos}@{}>", de.email.domain())
}

/// Construit le message d'un document (sans l'envoyer).
pub fn preparer_message(conn: &Connection, chemin_base: &Path, id: i64, saisie: &SaisieEnvoi) -> Resultat<Pret> {
    let d = repo::lire(conn, id)?;
    if !d.actions.contains(&Action::EnvoyerEmail) {
        return Err(AppError::validation("action", "Ce document ne peut pas être envoyé dans son état actuel."));
    }
    let p = parametres::lire(conn, chemin_base)?;
    if !p.configure {
        return Err(AppError::validation("email", "L'envoi d'emails n'est pas réglé : Préférences › Email."));
    }
    let a = adresses(&saisie.a, "a")?;
    if a.is_empty() {
        return Err(AppError::validation("a", "Indiquez au moins un destinataire."));
    }
    let cc = adresses(&saisie.cc, "cc")?;
    let objet = saisie.objet.trim().to_string();
    if objet.is_empty() {
        return Err(AppError::validation("objet", "L'objet est obligatoire."));
    }
    let corps = saisie.corps.trim_end().to_string();
    let e = emetteur::du_document(conn, id)?;
    let de = expediteur(&p, &e)?;
    let pdf = impression::pdf_du_document(conn, id)?;
    let piece_jointe = nom_ascii(&pdf.nom);
    let message_id = identifiant_message(id, &de);

    let pieces = vec![(piece_jointe.clone(), pdf.octets.clone())];
    let (canal, destinataires) = construire_canal(
        conn,
        chemin_base,
        &p,
        &de,
        &Courriel { a: &a, cc: &cc, objet: &objet, corps: &corps, pieces: &pieces },
        &message_id,
    )?;

    Ok(Pret {
        canal,
        document_id: id,
        type_document: d.type_document,
        numero: d.numero.clone(),
        destinataires,
        objet,
        corps,
        piece_jointe,
        octets: pdf.octets,
        fige: pdf.fige,
        message_id,
    })
}

/// Un email à envoyer : destinataires, objet, texte et PDF joints (nom, octets).
pub struct Courriel<'a> {
    pub a: &'a [Mailbox],
    pub cc: &'a [Mailbox],
    pub objet: &'a str,
    pub corps: &'a str,
    pub pieces: &'a [(String, Vec<u8>)],
}

/// Prépare l'envoi d'un email par le canal réglé (SMTP ou Microsoft Graph), sans l'envoyer ;
/// renvoie aussi les destinataires pour le journal (copie cachée à l'expéditeur si demandée).
pub fn construire_canal(
    conn: &Connection,
    chemin_base: &Path,
    p: &ParametresEmail,
    de: &Mailbox,
    c: &Courriel<'_>,
    message_id: &str,
) -> Resultat<(CanalEnvoi, Value)> {
    let cci: Vec<Mailbox> = if p.copie_a_moi { vec![de.clone()] } else { Vec::new() };
    let liste = |v: &[Mailbox]| v.iter().map(|m| m.to_string()).collect::<Vec<_>>();
    let emails_bruts = |v: &[Mailbox]| v.iter().map(|m| m.email.to_string()).collect::<Vec<_>>();
    let destinataires = json!({ "a": liste(c.a), "cc": liste(c.cc), "cci": liste(&cci) });

    let canal = if p.mode_envoi == MODE_MICROSOFT_GRAPH {
        let pref_graph = graph::lire_pref(conn)?;
        let secrets = graph::lire_secrets(chemin_base)?;
        let (client_id, _) = graph::client_effectif(&pref_graph).ok_or_else(|| {
            AppError::validation("email", "Configurez d'abord votre Application ID Entra ID dans Préférences › Email.")
        })?;
        CanalEnvoi::MicrosoftGraph {
            chemin_base: chemin_base.to_path_buf(),
            tenant_id: pref_graph.tenant_id,
            client_id,
            secrets,
            message: MessageGraph {
                a: emails_bruts(c.a),
                cc: emails_bruts(c.cc),
                cci: emails_bruts(&cci),
                repondre_a: p.repondre_a.as_deref().and_then(adresse).map(|m| m.email.to_string()),
                objet: c.objet.to_string(),
                corps: c.corps.to_string(),
                pieces_jointes: c.pieces.to_vec(),
            },
        }
    } else {
        let mut b = Message::builder().from(de.clone()).subject(c.objet.to_string()).message_id(Some(message_id.to_string()));
        if let Some(r) = p.repondre_a.as_deref().and_then(adresse) {
            b = b.reply_to(r);
        }
        for x in c.a {
            b = b.to(x.clone());
        }
        for x in c.cc {
            b = b.cc(x.clone());
        }
        for x in &cci {
            b = b.bcc(x.clone());
        }
        let pdf_type = ContentType::parse("application/pdf").map_err(|err| AppError::base(err.to_string()))?;
        let mut parties = MultiPart::mixed().singlepart(SinglePart::plain(c.corps.to_string()));
        for (nom, octets) in c.pieces {
            parties = parties.singlepart(Attachment::new(nom.clone()).body(octets.clone(), pdf_type.clone()));
        }
        let message = b.multipart(parties).map_err(|err| AppError::validation("a", format!("Message invalide : {err}")))?;
        let transport = smtp::transport(p, parametres::mot_de_passe(p, chemin_base)?)?;
        CanalEnvoi::Smtp { transport, message }
    };
    Ok((canal, destinataires))
}

/// Inscrit l'envoi au journal ; s'il a réussi, archive la version envoyée (sauf original figé)
/// et l'inscrit à l'historique du document.
pub fn journaliser(conn: &mut Connection, pret: &Pret, erreur: Option<&str>) -> Resultat<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO envois_email (document_id, document_type, document_numero, destinataires, objet, corps, piece_jointe,
                                   fichier_sha256, statut, erreur, message_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            pret.document_id,
            pret.type_document.as_str(),
            pret.numero,
            pret.destinataires.to_string(),
            pret.objet,
            pret.corps,
            pret.piece_jointe,
            empreinte(&pret.octets),
            if erreur.is_none() { "envoye" } else { "echec" },
            erreur,
            pret.message_id,
        ],
    )?;
    let envoi = tx.last_insert_rowid();
    if erreur.is_none() {
        let version = if pret.fige { None } else { Some(fichiers::stocker(&tx, pret.document_id, Origine::Envoi, &pret.piece_jointe, &pret.octets, false)?.version) };
        audit::tracer(
            &tx,
            pret.type_document.as_str(),
            pret.document_id,
            ActionAudit::Validation,
            Some(&json!({ "action": "envoyer_email", "a": pret.destinataires["a"], "fichier": pret.piece_jointe, "version": version, "envoi": envoi })),
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn lister(conn: &Connection, document_id: i64) -> Resultat<Vec<EnvoiEmail>> {
    lister_types(conn, document_id, &["devis", "commande_client", "bon_livraison", "facture", "avoir"])
}

/// Envois d'un document de ces types (un document d'achat et un document de vente peuvent avoir
/// le même identifiant).
pub fn lister_types(conn: &Connection, document_id: i64, types: &[&str]) -> Resultat<Vec<EnvoiEmail>> {
    let marques = vec!["?"; types.len()].join(", ");
    let mut stmt = conn.prepare(&format!(
        "SELECT id, destinataires, objet, piece_jointe, statut, erreur, envoye_le FROM envois_email
          WHERE document_id = ? AND document_type IN ({marques})
          ORDER BY id DESC"
    ))?;
    let mut valeurs: Vec<rusqlite::types::Value> = vec![document_id.into()];
    valeurs.extend(types.iter().map(|t| rusqlite::types::Value::Text((*t).to_string())));
    let liste = stmt
        .query_map(rusqlite::params_from_iter(valeurs), |r| {
            Ok(EnvoiEmail {
                id: r.get(0)?,
                destinataires: serde_json::from_str(&r.get::<_, String>(1)?).unwrap_or(Value::Null),
                objet: r.get(2)?,
                piece_jointe: r.get(3)?,
                statut: r.get(4)?,
                erreur: r.get(5)?,
                envoye_le: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Email de test, envoyé à l'adresse d'expédition (via SMTP ou Microsoft Graph).
pub fn message_de_test(conn: &Connection, chemin_base: &Path) -> Resultat<(CanalEnvoi, String)> {
    let p = parametres::lire(conn, chemin_base)?;
    if !p.configure {
        let msg = if p.mode_envoi == MODE_MICROSOFT_GRAPH {
            "Connectez d'abord votre compte Outlook / Microsoft 365 avant d'envoyer un email de test."
        } else {
            "Indiquez le serveur et l'adresse d'expédition, puis enregistrez."
        };
        return Err(AppError::validation("serveur", msg));
    }
    let e = emetteur::actuel(conn)?;
    let de = expediteur(&p, &e)?;
    let destinataire = de.email.to_string();
    let objet = format!("{} : email de test", crate::application::NOM);
    let corps = format!("Cet email confirme que {} peut envoyer vos devis et factures.", crate::application::NOM);

    if p.mode_envoi == MODE_MICROSOFT_GRAPH {
        let pref_graph = graph::lire_pref(conn)?;
        let secrets = graph::lire_secrets(chemin_base)?;
        let (client_id, _) = graph::client_effectif(&pref_graph).ok_or_else(|| {
            AppError::validation("email", "Application ID Microsoft Entra ID manquant.")
        })?;
        return Ok((
            CanalEnvoi::MicrosoftGraph {
                chemin_base: chemin_base.to_path_buf(),
                tenant_id: pref_graph.tenant_id,
                client_id,
                secrets,
                message: MessageGraph {
                    a: vec![destinataire.clone()],
                    cc: Vec::new(),
                    cci: Vec::new(),
                    repondre_a: None,
                    objet,
                    corps,
                    pieces_jointes: Vec::new(),
                },
            },
            destinataire,
        ));
    }

    let message = Message::builder()
        .from(de.clone())
        .to(de.clone())
        .subject(objet)
        .message_id(Some(identifiant_message(0, &de)))
        .body(corps)
        .map_err(|err| AppError::base(err.to_string()))?;
    Ok((
        CanalEnvoi::Smtp {
            transport: smtp::transport(&p, parametres::mot_de_passe(&p, chemin_base)?)?,
            message,
        },
        destinataire,
    ))
}
