//! Client HTTP pour l'API Super PDP (`https://api.superpdp.tech`, OpenAPI `v1.42.0.beta`).
//!
//! - OAuth 2.1 `client_credentials` sur `/oauth2/token` (jeton mis en cache en mémoire uniquement)
//! - Identité entreprise & environnement (`sandbox` / `production`) : `GET /v1.beta/companies/me`
//! - Annuaire français : `GET /v1.beta/french_directory/entries?number=<SIREN>`
//! - Pré-validation Factur-X : `POST /v1.beta/validation_reports` (`multipart/form-data`)
//! - Émission Factur-X : `POST /v1.beta/invoices` (`Content-Type: application/pdf`)
//! - Cycle de vie : `GET /v1.beta/invoice_events?invoice_id=<id>` pour une facture, sans
//!   `invoice_id` pour toutes les factures du compte depuis le dernier événement lu (curseur)
//! - Réception (7E) : `GET /v1.beta/invoices?direction=in` (données dépliées), le fichier d'origine
//!   et son rendu PDF (`GET /v1.beta/invoices/{id}?format=…`), les statuts de l'acheteur
//!   (`POST /v1.beta/invoice_events`)

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::Value;

use super::model::{
    AnomalieValidationPdp, EntreeAnnuairePdp, EvenementPdp, InfosSocietePdp, RapportValidationPdp,
    ResultatAnnuairePdp, categorie_statut, libelle_statut_enregistre,
};
use crate::commun::oauth::{agent_http, encoder_url, maintenant_unix};
use crate::error::{AppError, Resultat};
use crate::tr;

pub const BASE_URL_SUPERPDP: &str = "https://api.superpdp.tech";

/// Points d'accès Super PDP (surchargeables en test unitaire ou via `ANVAYA_SUPERPDP_API_URL` en debug).
#[derive(Debug, Clone)]
pub struct PointsAccesSuperPdp {
    pub base_url: String,
}

impl Default for PointsAccesSuperPdp {
    fn default() -> Self {
        Self {
            base_url: BASE_URL_SUPERPDP.to_string(),
        }
    }
}

impl PointsAccesSuperPdp {
    pub fn avec_base(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
        }
    }
}

/// Jeton Bearer temporaire mis en cache en mémoire uniquement (jamais persisté sur disque).
#[derive(Debug, Clone)]
pub struct JetonEnCache {
    pub client_id: String,
    pub access_token: String,
    pub expire_le: u64,
}

#[derive(Default)]
pub struct CacheJeton(Mutex<Option<JetonEnCache>>);

impl CacheJeton {
    pub fn lire_valide(&self, client_id: &str) -> Option<String> {
        let garde = self.0.lock().ok()?;
        let c = garde.as_ref()?;
        if c.client_id == client_id && c.expire_le > maintenant_unix() + 60 {
            Some(c.access_token.clone())
        } else {
            None
        }
    }

    pub fn memoriser(&self, client_id: String, access_token: String, expires_in: u64) {
        if let Ok(mut garde) = self.0.lock() {
            *garde = Some(JetonEnCache {
                client_id,
                access_token,
                expire_le: maintenant_unix() + expires_in,
            });
        }
    }

    pub fn invalider(&self) {
        if let Ok(mut garde) = self.0.lock() {
            *garde = None;
        }
    }
}

#[derive(Debug, Deserialize)]
struct ReponseToken {
    access_token: String,
    expires_in: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct ReponseCompany {
    id: i64,
    env: String,
    formal_name: String,
    #[serde(default)]
    trade_name: Option<String>,
    number: String,
    #[serde(default)]
    number_scheme: Option<String>,
    #[serde(default)]
    country: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ReponseAnnuaire {
    #[serde(default)]
    data: Vec<EntreeAnnuaireBrute>,
}

#[derive(Debug, Deserialize)]
struct EntreeAnnuaireBrute {
    identifier: String,
    #[serde(default)]
    is_active: bool,
    #[serde(default)]
    company: Option<SocieteAnnuaireBrute>,
}

#[derive(Debug, Deserialize)]
struct SocieteAnnuaireBrute {
    #[serde(default)]
    formal_name: Option<String>,
    #[serde(default)]
    post_code: Option<String>,
    #[serde(default)]
    city: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ReponseValidation {
    #[serde(default)]
    data: Vec<RapportBrut>,
}

#[derive(Debug, Deserialize)]
struct RapportBrut {
    is_valid: bool,
    #[serde(default)]
    format: String,
    #[serde(default)]
    conformance_level: String,
    #[serde(default)]
    duration: i64,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    subreports: Vec<SousRapportBrut>,
}

#[derive(Debug, Deserialize)]
struct SousRapportBrut {
    #[serde(default)]
    validator: String,
    #[serde(default)]
    checks_count: i64,
    #[serde(default)]
    failures: Vec<MessageValidationBrut>,
}

#[derive(Debug, Deserialize)]
struct MessageValidationBrut {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    location: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ReponseInvoice {
    id: i64,
    #[serde(default)]
    external_id: Option<String>,
    #[serde(default)]
    processing_rule: Option<String>,
    #[serde(default)]
    events: Vec<EventBrut>,
}

#[derive(Debug, Deserialize)]
struct ReponseEvents {
    #[serde(default)]
    data: Vec<EventBrut>,
    /// D'autres événements suivent le dernier de la page (`has_after` dans l'OpenAPI 1.42).
    #[serde(default, alias = "has_more")]
    has_after: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct EventBrut {
    id: i64,
    #[serde(default)]
    invoice_id: Option<i64>,
    status_code: String,
    #[serde(default)]
    status_text: String,
    created_at: String,
    #[serde(default)]
    details: Vec<EventDetailBrut>,
}

#[derive(Debug, Deserialize)]
struct EventDetailBrut {
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    notes: Vec<EventNoteBrut>,
}

#[derive(Debug, Deserialize)]
struct EventNoteBrut {
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    content: Option<String>,
    /// Forme de l'OpenAPI 1.42 : `contents: [{ content }]`.
    #[serde(default)]
    contents: Vec<ContenuNoteBrut>,
}

#[derive(Debug, Deserialize)]
struct ContenuNoteBrut {
    #[serde(default)]
    content: Option<String>,
}

/// Résultat brut de `POST /v1.beta/invoices`.
#[derive(Debug, Clone)]
pub struct FactureCreeeSuperPdp {
    pub id: i64,
    pub external_id: Option<String>,
    pub processing_rule: Option<String>,
    pub evenements: Vec<EvenementPdp>,
}

fn extraire_message_erreur_api(texte: &str) -> Option<String> {
    let v = serde_json::from_str::<Value>(texte).ok()?;
    for cle in ["error_description", "message", "error", "detail"] {
        if let Some(s) = v.get(cle).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
            return Some(s.to_string());
        }
    }
    if let Some(errs) = v.get("errors").and_then(Value::as_array) {
        let msgs: Vec<String> = errs
            .iter()
            .filter_map(|e| e.as_str().or_else(|| e.get("message").and_then(Value::as_str)))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        if !msgs.is_empty() {
            return Some(msgs.join(" ; "));
        }
    }
    None
}

/// L'appel qui a échoué, pour un message entier par cas.
#[derive(Clone, Copy)]
enum Contexte {
    Authentification,
    Requete,
}

fn erreur_http(statut: u16, retry_after: Option<&str>, corps: &str, contexte: Contexte) -> AppError {
    let detail = extraire_message_erreur_api(corps);
    let message = match statut {
        401 => tr!("Identifiants Super PDP refusés ou session expirée (HTTP 401). Vérifiez votre Client ID et Client Secret."),
        403 => match detail {
            Some(d) => tr!("Accès refusé par Super PDP (HTTP 403) : {detail}", detail = d),
            None => tr!("Accès refusé par Super PDP (HTTP 403). Vérifiez les droits de votre application."),
        },
        412 => match detail {
            Some(d) => tr!("Pré-contrôle Super PDP échoué : {detail}", detail = d),
            None => tr!("Pré-contrôle Super PDP échoué (HTTP 412) : l'adresse électronique du destinataire est introuvable ou n'accepte pas ce format."),
        },
        429 => match retry_after {
            Some(sec) => tr!("Trop de requêtes vers Super PDP (HTTP 429). Réessayez dans {secondes} s.", secondes = sec),
            None => tr!("Trop de requêtes vers Super PDP (HTTP 429). Réessayez dans quelques secondes."),
        },
        400 | 422 => match (contexte, detail) {
            (Contexte::Authentification, Some(d)) => tr!("Authentification refusée par Super PDP : {detail}", detail = d),
            (Contexte::Authentification, None) => tr!("Authentification refusée par Super PDP (HTTP {statut}).", statut = statut),
            (Contexte::Requete, Some(d)) => tr!("Requête Super PDP refusée par Super PDP : {detail}", detail = d),
            (Contexte::Requete, None) => tr!("Requête Super PDP refusée par Super PDP (HTTP {statut}).", statut = statut),
        },
        500..=599 => match detail {
            Some(d) => tr!("Service Super PDP momentanément indisponible (HTTP {statut}) : {detail}", statut = statut, detail = d),
            None => tr!("Service Super PDP momentanément indisponible (HTTP {statut}).", statut = statut),
        },
        _ => match (contexte, detail) {
            (Contexte::Authentification, Some(d)) => tr!("Authentification - erreur Super PDP (HTTP {statut}) : {detail}", statut = statut, detail = d),
            (Contexte::Authentification, None) => tr!("Authentification - erreur Super PDP (HTTP {statut}).", statut = statut),
            (Contexte::Requete, Some(d)) => tr!("Requête Super PDP - erreur Super PDP (HTTP {statut}) : {detail}", statut = statut, detail = d),
            (Contexte::Requete, None) => tr!("Requête Super PDP - erreur Super PDP (HTTP {statut}).", statut = statut),
        },
    };
    AppError::validation("pdp", message)
}

fn convertir_evenement(e: EventBrut) -> EvenementPdp {
    let libelle = libelle_statut_enregistre(&e.status_code);
    let categorie = categorie_statut(&e.status_code);
    let mut motif = None;
    let mut notes = Vec::new();
    for d in e.details {
        if motif.is_none() {
            motif = d.reason.filter(|s| !s.trim().is_empty());
        }
        for n in d.notes {
            let contenus = n.contents.into_iter().filter_map(|c| c.content);
            for t in n.text.into_iter().chain(n.content).chain(contenus).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                notes.push(t);
            }
        }
    }
    EvenementPdp {
        id: e.id,
        code: e.status_code,
        libelle,
        categorie: categorie.to_string(),
        texte_brut: e.status_text,
        date: e.created_at,
        motif,
        notes,
    }
}

/// Obtient un jeton OAuth 2.1 `client_credentials` auprès de Super PDP.
pub fn demander_jeton(
    agent: &ureq::Agent,
    points: &PointsAccesSuperPdp,
    client_id: &str,
    client_secret: &str,
) -> Resultat<(String, u64)> {
    let url = format!("{}/oauth2/token", points.base_url);
    let corps = format!(
        "grant_type=client_credentials&client_id={}&client_secret={}",
        encoder_url(client_id),
        encoder_url(client_secret),
    );
    let mut rep = agent
        .post(&url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("Accept", "application/json") // i18n-ignorer : en-tête HTTP
        .send(corps.as_bytes())
        .map_err(|e| AppError::validation("pdp", tr!("Impossible de joindre Super PDP : {e}", e = e)))?;

    let statut = rep.status().as_u16();
    let retry_after = rep.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string);
    let texte = rep.body_mut().read_to_string().unwrap_or_default();
    if !(200..300).contains(&statut) {
        return Err(erreur_http(statut, retry_after.as_deref(), &texte, Contexte::Authentification));
    }

    let parsed: ReponseToken = serde_json::from_str(&texte)
        .map_err(|e| AppError::base(tr!("Réponse OAuth Super PDP illisible : {e}", e = e)))?;
    Ok((parsed.access_token, parsed.expires_in.unwrap_or(3600)))
}

/// Exécute une opération authentifiée en réutilisant le jeton en cache et en retentant une fois sur HTTP 401.
fn avec_jeton<T, F>(
    points: &PointsAccesSuperPdp,
    cache: &CacheJeton,
    client_id: &str,
    client_secret: &str,
    op: F,
) -> Resultat<T>
where
    F: Fn(&ureq::Agent, &str) -> Result<T, (u16, Option<String>, String)>,
{
    let agent = agent_http(45);
    let mut jeton = match cache.lire_valide(client_id) {
        Some(t) => t,
        None => {
            let (t, exp) = demander_jeton(&agent, points, client_id, client_secret)?;
            cache.memoriser(client_id.to_string(), t.clone(), exp);
            t
        }
    };

    for tentative in 0..2 {
        match op(&agent, &jeton) {
            Ok(val) => return Ok(val),
            Err((401, _, _)) if tentative == 0 => {
                cache.invalider();
                let (t, exp) = demander_jeton(&agent, points, client_id, client_secret)?;
                cache.memoriser(client_id.to_string(), t.clone(), exp);
                jeton = t;
            }
            Err((statut, retry, corps)) => {
                return Err(erreur_http(statut, retry.as_deref(), &corps, Contexte::Requete));
            }
        }
    }
    Err(AppError::validation("pdp", tr!("Authentification Super PDP refusée.")))
}

fn horodatage_iso_utc() -> String {
    // Timestamp Unix formaté en secondes ; la date exacte en base utilise SQLite `strftime`,
    // ici on stocke un horodatage ISO-8601 UTC simple pour `verifie_le`.
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    // Conversion calendrier civil (algorithme de Howard Hinnant) sans dépendance externe.
    let z = secs.div_euclid(86_400) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let annee = y + if m <= 2 { 1 } else { 0 };
    let reste = secs.rem_euclid(86_400);
    let h = reste / 3600;
    let min = (reste % 3600) / 60;
    let s = reste % 60;
    format!("{annee:04}-{m:02}-{d:02}T{h:02}:{min:02}:{s:02}Z")
}

/// `GET /v1.beta/companies/me` : vérifie la connexion et identifie la société + sandbox/production.
pub fn societe_courante(
    points: &PointsAccesSuperPdp,
    cache: &CacheJeton,
    client_id: &str,
    client_secret: &str,
) -> Resultat<InfosSocietePdp> {
    let url = format!("{}/v1.beta/companies/me", points.base_url);
    let texte = avec_jeton(points, cache, client_id, client_secret, |agent, jeton| {
        let mut rep = agent
            .get(&url)
            .header("Authorization", &format!("Bearer {jeton}")) // i18n-ignorer : en-tête HTTP
            .header("Accept", "application/json") // i18n-ignorer : en-tête HTTP
            .call()
            .map_err(|e| (0u16, None, tr!("Connexion Super PDP impossible : {e}", e = e)))?;
        let statut = rep.status().as_u16();
        let retry = rep.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string);
        let corps = rep.body_mut().read_to_string().unwrap_or_default();
        if (200..300).contains(&statut) {
            Ok(corps)
        } else {
            Err((statut, retry, corps))
        }
    })?;

    let c: ReponseCompany = serde_json::from_str(&texte)
        .map_err(|e| AppError::base(tr!("Réponse société Super PDP illisible : {e}", e = e)))?;
    Ok(InfosSocietePdp {
        id: c.id,
        nom_legal: c.formal_name,
        nom_commercial: c.trade_name.filter(|s| !s.trim().is_empty()),
        siren: c.number,
        referentiel: c.number_scheme.unwrap_or_default(),
        environnement: if c.env == "production" { "production".to_string() } else { "sandbox".to_string() },
        pays: c.country.unwrap_or_else(|| "FR".to_string()),
        verifie_le: horodatage_iso_utc(),
    })
}

/// `GET /v1.beta/french_directory/entries?number=<SIREN>` : vérifie si l'acheteur est inscrit à l'annuaire.
pub fn rechercher_annuaire(
    points: &PointsAccesSuperPdp,
    cache: &CacheJeton,
    client_id: &str,
    client_secret: &str,
    siren: &str,
) -> Resultat<ResultatAnnuairePdp> {
    let url = format!(
        "{}/v1.beta/french_directory/entries?number={}",
        points.base_url,
        encoder_url(siren)
    );
    let texte = avec_jeton(points, cache, client_id, client_secret, |agent, jeton| {
        let mut rep = agent
            .get(&url)
            .header("Authorization", &format!("Bearer {jeton}")) // i18n-ignorer : en-tête HTTP
            .header("Accept", "application/json") // i18n-ignorer : en-tête HTTP
            .call()
            .map_err(|e| (0u16, None, tr!("Connexion Super PDP impossible : {e}", e = e)))?;
        let statut = rep.status().as_u16();
        let retry = rep.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string);
        let corps = rep.body_mut().read_to_string().unwrap_or_default();
        if (200..300).contains(&statut) {
            Ok(corps)
        } else {
            Err((statut, retry, corps))
        }
    })?;

    let parsed: ReponseAnnuaire = serde_json::from_str(&texte)
        .map_err(|e| AppError::base(tr!("Réponse annuaire Super PDP illisible : {e}", e = e)))?;
    let entrees: Vec<EntreeAnnuairePdp> = parsed
        .data
        .into_iter()
        .map(|e| EntreeAnnuairePdp {
            identifiant: e.identifier,
            actif: e.is_active,
            raison_sociale: e.company.as_ref().and_then(|c| c.formal_name.clone()),
            code_postal: e.company.as_ref().and_then(|c| c.post_code.clone()),
            ville: e.company.as_ref().and_then(|c| c.city.clone()),
        })
        .collect();
    let trouve = !entrees.is_empty();
    let actif = entrees.iter().any(|e| e.actif);
    Ok(ResultatAnnuairePdp {
        siren: siren.to_string(),
        adresse_attendue: format!("0225:{siren}"),
        trouve,
        actif,
        entrees,
    })
}

fn construire_multipart_pdf(nom_fichier: &str, octets_pdf: &[u8]) -> (String, Vec<u8>) {
    let mut alea = [0u8; 8];
    let _ = getrandom::fill(&mut alea);
    let hex: String = alea.iter().map(|b| format!("{b:02x}")).collect();
    let boundary = format!("----AnvayaSuperPdp{hex}");
    let nom_propre: String = nom_fichier
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') { c } else { '_' })
        .collect();
    let mut corps = Vec::with_capacity(octets_pdf.len() + 256);
    corps.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    corps.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"file\"; filename=\"{nom_propre}\"\r\nContent-Type: application/pdf\r\n\r\n"
        )
        .as_bytes(),
    );
    corps.extend_from_slice(octets_pdf);
    corps.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), corps)
}

/// `POST /v1.beta/validation_reports` : valide le PDF Factur-X contre les schematrons en vigueur.
pub fn valider_facturx(
    points: &PointsAccesSuperPdp,
    cache: &CacheJeton,
    client_id: &str,
    client_secret: &str,
    nom_fichier: &str,
    octets_pdf: &[u8],
) -> Resultat<RapportValidationPdp> {
    let url = format!("{}/v1.beta/validation_reports", points.base_url);
    let (content_type, corps) = construire_multipart_pdf(nom_fichier, octets_pdf);
    let texte = avec_jeton(points, cache, client_id, client_secret, |agent, jeton| {
        let mut rep = agent
            .post(&url)
            .header("Authorization", &format!("Bearer {jeton}")) // i18n-ignorer : en-tête HTTP
            .header("Content-Type", &content_type)
            .header("Accept", "application/json") // i18n-ignorer : en-tête HTTP
            .send(corps.as_slice())
            .map_err(|e| (0u16, None, tr!("Connexion Super PDP impossible : {e}", e = e)))?;
        let statut = rep.status().as_u16();
        let retry = rep.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string);
        let corps_rep = rep.body_mut().read_to_string().unwrap_or_default();
        if (200..300).contains(&statut) {
            Ok(corps_rep)
        } else {
            Err((statut, retry, corps_rep))
        }
    })?;

    let parsed: ReponseValidation = serde_json::from_str(&texte)
        .map_err(|e| AppError::base(tr!("Rapport de validation Super PDP illisible : {e}", e = e)))?;
    let r = parsed
        .data
        .into_iter()
        .next()
        .ok_or_else(|| AppError::base(tr!("Super PDP n'a retourné aucun rapport de validation.")))?;

    let mut controles_effectues = 0i64;
    let mut anomalies = Vec::new();
    for s in r.subreports {
        controles_effectues += s.checks_count;
        for f in s.failures {
            let msg = f
                .text
                .or(f.message)
                .map(|m| m.trim().to_string())
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| tr!("Règle de validation non satisfaite."));
            anomalies.push(AnomalieValidationPdp {
                validateur: s.validator.clone(),
                code: f.code.or(f.id),
                message: msg,
                emplacement: f.location,
            });
        }
    }

    Ok(RapportValidationPdp {
        valide: r.is_valid,
        format: r.format,
        profil: r.conformance_level,
        duree_ms: r.duration,
        controles_effectues,
        erreur: r.error.filter(|s| !s.trim().is_empty()),
        anomalies,
    })
}

/// `POST /v1.beta/invoices` : transmet le fichier Factur-X PDF/A-3b brut (`Content-Type: application/pdf`).
pub fn envoyer_facturx(
    points: &PointsAccesSuperPdp,
    cache: &CacheJeton,
    client_id: &str,
    client_secret: &str,
    octets_pdf: &[u8],
    external_id: &str,
    desactiver_precontrole: bool,
) -> Resultat<FactureCreeeSuperPdp> {
    let mut url = format!(
        "{}/v1.beta/invoices?external_id={}",
        points.base_url,
        encoder_url(external_id)
    );
    if desactiver_precontrole {
        url.push_str("&disable_pre_check=true");
    }

    let texte = avec_jeton(points, cache, client_id, client_secret, |agent, jeton| {
        let mut rep = agent
            .post(&url)
            .header("Authorization", &format!("Bearer {jeton}")) // i18n-ignorer : en-tête HTTP
            .header("Content-Type", "application/pdf")
            .header("Accept", "application/json") // i18n-ignorer : en-tête HTTP
            .send(octets_pdf)
            .map_err(|e| (0u16, None, tr!("Connexion Super PDP impossible : {e}", e = e)))?;
        let statut = rep.status().as_u16();
        let retry = rep.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string);
        let corps = rep.body_mut().read_to_string().unwrap_or_default();
        if (200..300).contains(&statut) {
            Ok(corps)
        } else {
            Err((statut, retry, corps))
        }
    })?;

    let parsed: ReponseInvoice = serde_json::from_str(&texte)
        .map_err(|e| AppError::base(tr!("Réponse d'envoi Super PDP illisible : {e}", e = e)))?;
    let mut evenements: Vec<EvenementPdp> = parsed.events.into_iter().map(convertir_evenement).collect();
    evenements.sort_by_key(|e| e.id);
    Ok(FactureCreeeSuperPdp {
        id: parsed.id,
        external_id: parsed.external_id,
        processing_rule: parsed.processing_rule,
        evenements,
    })
}

/// Une page de `GET /v1.beta/invoice_events`.
fn page_evenements(points: &PointsAccesSuperPdp, cache: &CacheJeton, client_id: &str, client_secret: &str, url: &str) -> Resultat<ReponseEvents> {
    let texte = avec_jeton(points, cache, client_id, client_secret, |agent, jeton| {
        let mut rep = agent
            .get(url)
            .header("Authorization", &format!("Bearer {jeton}")) // i18n-ignorer : en-tête HTTP
            .header("Accept", "application/json") // i18n-ignorer : en-tête HTTP
            .call()
            .map_err(|e| (0u16, None, tr!("Connexion Super PDP impossible : {e}", e = e)))?;
        let statut = rep.status().as_u16();
        let retry = rep.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string);
        let corps = rep.body_mut().read_to_string().unwrap_or_default();
        if (200..300).contains(&statut) {
            Ok(corps)
        } else {
            Err((statut, retry, corps))
        }
    })?;
    serde_json::from_str(&texte).map_err(|e| AppError::base(tr!("Réponse événements Super PDP illisible : {e}", e = e)))
}

/// `GET /v1.beta/invoice_events?invoice_id=<id>` : récupère la chronologie complète des statuts.
pub fn lister_evenements(
    points: &PointsAccesSuperPdp,
    cache: &CacheJeton,
    client_id: &str,
    client_secret: &str,
    invoice_id: i64,
) -> Resultat<Vec<EvenementPdp>> {
    let mut tous = Vec::new();
    let mut curseur: Option<i64> = None;

    for _ in 0..10 {
        let mut url = format!(
            "{}/v1.beta/invoice_events?invoice_id={invoice_id}&limit=100",
            points.base_url
        );
        if let Some(after) = curseur {
            url.push_str(&format!("&starting_after_id={after}"));
        }
        let parsed = page_evenements(points, cache, client_id, client_secret, &url)?;
        let nb = parsed.data.len();
        let dernier_id = parsed.data.last().map(|e| e.id);
        tous.extend(parsed.data.into_iter().map(convertir_evenement));

        let continuer = parsed.has_after.unwrap_or(nb >= 100);
        if !continuer || dernier_id.is_none() || dernier_id == curseur {
            break;
        }
        curseur = dernier_id;
    }

    tous.sort_by_key(|e| e.id);
    tous.dedup_by_key(|e| e.id);
    Ok(tous)
}

/// Pages lues au plus par actualisation (1 000 événements chacune).
const PAGES_MAX: usize = 50;

/// Événements du compte (identifiant Super PDP de la facture, événement) et nouveau curseur.
pub type EvenementsDuCompte = (Vec<(i64, EvenementPdp)>, Option<i64>);

/// `GET /v1.beta/invoice_events` sans `invoice_id` : les événements de toutes les factures du
/// compte après le curseur (identifiant du dernier événement déjà lu), page après page. Rend
/// chaque événement avec l'identifiant Super PDP de sa facture, et le nouveau curseur.
pub fn evenements_depuis(
    points: &PointsAccesSuperPdp,
    cache: &CacheJeton,
    client_id: &str,
    client_secret: &str,
    curseur: Option<i64>,
) -> Resultat<EvenementsDuCompte> {
    let mut tous = Vec::new();
    let mut apres = curseur;
    for _ in 0..PAGES_MAX {
        let mut url = format!("{}/v1.beta/invoice_events?limit=1000", points.base_url);
        if let Some(id) = apres {
            url.push_str(&format!("&starting_after_id={id}"));
        }
        let page = page_evenements(points, cache, client_id, client_secret, &url)?;
        let dernier = page.data.iter().map(|e| e.id).max();
        let suite = page.has_after.unwrap_or(false);
        for e in page.data {
            if let Some(facture) = e.invoice_id {
                tous.push((facture, convertir_evenement(e)));
            }
        }
        if dernier.is_none() || dernier <= apres {
            break;
        }
        apres = dernier;
        if !suite {
            break;
        }
    }
    Ok((tous, apres))
}

/// Requête JSON authentifiée (POST, PATCH) ; le corps de la réponse.
fn envoyer_json(
    points: &PointsAccesSuperPdp,
    cache: &CacheJeton,
    client_id: &str,
    client_secret: &str,
    methode: &str,
    chemin: &str,
    corps: &Value,
) -> Resultat<String> {
    let url = format!("{}{chemin}", points.base_url);
    let texte = corps.to_string();
    avec_jeton(points, cache, client_id, client_secret, |agent, jeton| {
        let requete = if methode == "PATCH" { agent.patch(&url) } else { agent.post(&url) };
        let mut rep = requete
            .header("Authorization", &format!("Bearer {jeton}")) // i18n-ignorer : en-tête HTTP
            .header("Content-Type", "application/json")
            .header("Accept", "application/json") // i18n-ignorer : en-tête HTTP
            .send(texte.as_bytes())
            .map_err(|e| (0u16, None, tr!("Connexion Super PDP impossible : {e}", e = e)))?;
        let statut = rep.status().as_u16();
        let retry = rep.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string);
        let corps = rep.body_mut().read_to_string().unwrap_or_default();
        if (200..300).contains(&statut) {
            Ok(corps)
        } else {
            Err((statut, retry, corps))
        }
    })
}

/// Transmet une déclaration (étape 12C) : statut « Encaissée » (`POST /v1.beta/invoice_events`),
/// ou e-reporting (`b2c_transactions`, `b2c_payments`, `b2bint_invoices`, `b2bint_payments`, un
/// élément par appel). Rend l'identifiant attribué par Super PDP.
pub fn declarer(
    points: &PointsAccesSuperPdp,
    cache: &CacheJeton,
    client_id: &str,
    client_secret: &str,
    nature: super::ereporting::NatureDeclaration,
    donnees: &Value,
) -> Resultat<String> {
    use super::ereporting::NatureDeclaration as N;
    let (chemin, corps) = match nature {
        N::Encaissee => ("/v1.beta/invoice_events", donnees.clone()),
        N::B2cTransaction => ("/v1.beta/b2c_transactions", serde_json::json!({ "data": [donnees] })),
        N::B2cPaiement => ("/v1.beta/b2c_payments", serde_json::json!({ "data": [donnees] })),
        N::B2bintFacture | N::B2bintFactureAchat => ("/v1.beta/b2bint_invoices", serde_json::json!({ "data": [donnees] })),
        N::B2bintPaiement | N::B2bintPaiementAchat => ("/v1.beta/b2bint_payments", serde_json::json!({ "data": [donnees] })),
    };
    let texte = envoyer_json(points, cache, client_id, client_secret, "POST", chemin, &corps)?;
    let v: Value = serde_json::from_str(&texte).unwrap_or(Value::Null);
    let id = v.get("id").or_else(|| v.get("data").and_then(|d| d.get(0)).and_then(|d| d.get("id")));
    Ok(id.map(|i| i.to_string().trim_matches('"').to_string()).unwrap_or_default())
}

/// `PATCH /v1.beta/companies` : régime de TVA et option sur les débits, qui fixent le calendrier
/// de l'e-reporting tenu par Super PDP.
pub fn appliquer_regime(
    points: &PointsAccesSuperPdp,
    cache: &CacheJeton,
    client_id: &str,
    client_secret: &str,
    regime: &str,
    tva_sur_debits: bool,
) -> Resultat<()> {
    let corps = serde_json::json!({ "vat_regime": regime, "has_vat_on_debits": tva_sur_debits });
    envoyer_json(points, cache, client_id, client_secret, "PATCH", "/v1.beta/companies", &corps).map(|_| ())
}

/// `GET /v1.beta/ereportings/preview` : ce que Super PDP enverra à l'administration pour la période
/// de cette date (`kind` : `transaction` ou `payment`), en XML ; `role_code` : `SE` (nos ventes) ou
/// `BY` (nos achats à l'étranger, 7E).
#[allow(clippy::too_many_arguments)]
pub fn apercu_ereporting(
    points: &PointsAccesSuperPdp,
    cache: &CacheJeton,
    client_id: &str,
    client_secret: &str,
    date: &str,
    kind: &str,
    role_code: &str,
) -> Resultat<String> {
    let url = format!(
        "{}/v1.beta/ereportings/preview?date={}&kind={}&role_code={}",
        points.base_url,
        encoder_url(date),
        encoder_url(kind),
        encoder_url(role_code)
    );
    avec_jeton(points, cache, client_id, client_secret, |agent, jeton| {
        let mut rep = agent
            .get(&url)
            .header("Authorization", &format!("Bearer {jeton}")) // i18n-ignorer : en-tête HTTP
            .header("Accept", "application/xml") // i18n-ignorer : en-tête HTTP
            .call()
            .map_err(|e| (0u16, None, tr!("Connexion Super PDP impossible : {e}", e = e)))?;
        let statut = rep.status().as_u16();
        let retry = rep.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string);
        let corps = rep.body_mut().read_to_string().unwrap_or_default();
        if (200..300).contains(&statut) {
            Ok(corps)
        } else {
            Err((statut, retry, corps))
        }
    })
}

// ---------------------------------------------------------------------------
// Réception des factures fournisseurs (étape 7E)
// ---------------------------------------------------------------------------

/// Une facture reçue telle que Super PDP la donne : son identifiant, ses données EN 16931
/// (`en_invoice`, gardées telles quelles) et ses événements.
#[derive(Debug, Clone)]
pub struct FactureRecueBrute {
    pub id: i64,
    pub processing_rule: Option<String>,
    pub en_invoice: Value,
    pub evenements: Vec<EvenementPdp>,
}

#[derive(Debug, Deserialize)]
struct ReponseFacturesRecues {
    #[serde(default)]
    data: Vec<Value>,
    #[serde(default, alias = "has_more")]
    has_after: Option<bool>,
}

/// Les données à déplier d'une facture reçue : vendeur, acheteur, lignes, TVA, paiement, statuts.
const EXPANSIONS_RECUES: &[&str] = &[
    "en_invoice",
    "en_invoice.seller",
    "en_invoice.buyer",
    "en_invoice.lines",
    "en_invoice.vat_break_down",
    "en_invoice.payment_instructions",
    "en_invoice.notes",
    "events",
];

/// Réponse GET authentifiée : le corps en octets et son type.
fn lire_octets(points: &PointsAccesSuperPdp, cache: &CacheJeton, client_id: &str, client_secret: &str, url: &str, accept: &str) -> Resultat<(Vec<u8>, Option<String>)> {
    avec_jeton(points, cache, client_id, client_secret, |agent, jeton| {
        let mut rep = agent
            .get(url)
            .header("Authorization", &format!("Bearer {jeton}")) // i18n-ignorer : en-tête HTTP
            .header("Accept", accept) // i18n-ignorer : en-tête HTTP
            .call()
            .map_err(|e| (0u16, None, tr!("Connexion Super PDP impossible : {e}", e = e)))?;
        let statut = rep.status().as_u16();
        let retry = rep.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string);
        let type_contenu = rep.headers().get("content-type").and_then(|v| v.to_str().ok()).map(str::to_string);
        if (200..300).contains(&statut) {
            let octets = rep.body_mut().with_config().limit(50 * 1024 * 1024).read_to_vec().map_err(|e| (0u16, None, tr!("Lecture impossible : {e}", e = e)))?;
            Ok((octets, type_contenu))
        } else {
            let corps = rep.body_mut().read_to_string().unwrap_or_default();
            Err((statut, retry, corps))
        }
    })
}

/// `GET /v1.beta/invoices?direction=in` : les factures reçues après `apres` (identifiant de la
/// dernière déjà lue), page après page, avec leurs données et leurs événements ; le nouveau curseur.
pub fn factures_recues(
    points: &PointsAccesSuperPdp,
    cache: &CacheJeton,
    client_id: &str,
    client_secret: &str,
    apres: Option<i64>,
) -> Resultat<(Vec<FactureRecueBrute>, Option<i64>)> {
    let expansions: String = EXPANSIONS_RECUES.iter().map(|e| format!("&expand%5B%5D={e}")).collect();
    let mut toutes = Vec::new();
    let mut curseur = apres;
    for _ in 0..PAGES_MAX {
        let mut url = format!("{}/v1.beta/invoices?direction=in&order=asc&limit=100{expansions}", points.base_url);
        if let Some(id) = curseur {
            url.push_str(&format!("&starting_after_id={id}"));
        }
        let (octets, _) = lire_octets(points, cache, client_id, client_secret, &url, "application/json")?;
        let page: ReponseFacturesRecues =
            serde_json::from_slice(&octets).map_err(|e| AppError::base(tr!("Liste des factures reçues illisible : {e}", e = e)))?;
        let mut dernier = None;
        for v in page.data {
            let Some(id) = v.get("id").and_then(Value::as_i64) else { continue };
            dernier = Some(dernier.map_or(id, |d: i64| d.max(id)));
            if v.get("direction").and_then(Value::as_str).is_some_and(|d| d != "in") {
                continue;
            }
            let mut evenements: Vec<EvenementPdp> = v
                .get("events")
                .and_then(Value::as_array)
                .map(|l| l.iter().filter_map(|e| serde_json::from_value::<EventBrut>(e.clone()).ok()).map(convertir_evenement).collect())
                .unwrap_or_default();
            evenements.sort_by_key(|e| e.id);
            toutes.push(FactureRecueBrute {
                id,
                processing_rule: v.get("processing_rule").and_then(Value::as_str).map(str::to_string),
                en_invoice: v.get("en_invoice").cloned().unwrap_or(Value::Null),
                evenements,
            });
        }
        let suite = page.has_after.unwrap_or(false);
        if dernier.is_none() || dernier <= curseur {
            break;
        }
        curseur = dernier;
        if !suite {
            break;
        }
    }
    Ok((toutes, curseur))
}

/// `GET /v1.beta/invoices/{id}?format=…` : le fichier d'origine (`original`) ou son rendu PDF
/// lisible (`factur-x`) ; les octets et leur type.
pub fn telecharger_facture(
    points: &PointsAccesSuperPdp,
    cache: &CacheJeton,
    client_id: &str,
    client_secret: &str,
    invoice_id: i64,
    format: &str,
) -> Resultat<(Vec<u8>, Option<String>)> {
    let url = format!("{}/v1.beta/invoices/{invoice_id}?format={}", points.base_url, encoder_url(format));
    lire_octets(points, cache, client_id, client_secret, &url, "*/*")
}

/// `POST /v1.beta/invoice_events` : un statut de l'acheteur sur une facture reçue (approuvée, en
/// litige, refusée, paiement transmis) ; l'événement créé.
pub fn creer_evenement(points: &PointsAccesSuperPdp, cache: &CacheJeton, client_id: &str, client_secret: &str, corps: &Value) -> Resultat<EvenementPdp> {
    let texte = envoyer_json(points, cache, client_id, client_secret, "POST", "/v1.beta/invoice_events", corps)?;
    let brut: EventBrut = serde_json::from_str(&texte).map_err(|e| AppError::base(tr!("Réponse de Super PDP illisible : {e}", e = e)))?;
    Ok(convertir_evenement(brut))
}
