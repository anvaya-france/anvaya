//! Utilitaires OAuth 2.0 natif communs (PKCE S256, encodage URL, serveur loopback éphémère,
//! client HTTP `ureq`) partagés par Google Drive et Microsoft Graph (Outlook).

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};

use crate::error::{AppError, Resultat};
use crate::tr;

pub const TIMEOUT_OAUTH: Duration = Duration::from_secs(180);

pub fn maintenant_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn octets_aleatoires(n: usize) -> Resultat<Vec<u8>> {
    let mut buf = vec![0u8; n];
    getrandom::fill(&mut buf)
        .map_err(|e| AppError::base(tr!("Génération aléatoire OAuth impossible : {erreur}", erreur = e)))?;
    Ok(buf)
}

/// Génère `(code_verifier, code_challenge)` selon RFC 7636 (PKCE S256).
pub fn generer_pkce() -> Resultat<(String, String)> {
    let verifier = URL_SAFE_NO_PAD.encode(octets_aleatoires(48)?);
    let hash = Sha256::digest(verifier.as_bytes());
    let challenge = URL_SAFE_NO_PAD.encode(hash);
    Ok((verifier, challenge))
}

pub fn generer_state() -> Resultat<String> {
    Ok(URL_SAFE_NO_PAD.encode(octets_aleatoires(24)?))
}

pub fn encoder_url(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

pub fn decoder_url(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Analyse la première ligne HTTP du callback loopback (`GET /callback?code=...&state=... HTTP/1.1`).
pub fn parser_callback_http(
    premiere_ligne: &str,
    champ_erreur: &str,
    nom_service: &str,
) -> Resultat<(String, String)> {
    let cible = premiere_ligne
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| AppError::base(tr!("Réponse de redirection OAuth invalide.")))?;
    let query = cible.split_once('?').map(|(_, q)| q).unwrap_or("");
    let mut code = None;
    let mut state = None;
    let mut erreur = None;
    let mut erreur_desc = None;

    for paire in query.split('&') {
        if paire.is_empty() {
            continue;
        }
        let (k, v) = paire.split_once('=').unwrap_or((paire, ""));
        let val = decoder_url(v);
        match k {
            "code" => code = Some(val),
            "state" => state = Some(val),
            "error" => erreur = Some(val),
            "error_description" => erreur_desc = Some(val),
            _ => {}
        }
    }

    if let Some(err) = erreur {
        let msg = if err == "access_denied" {
            tr!("Autorisation {service} annulée dans le navigateur.", service = nom_service)
        } else if let Some(desc) = erreur_desc.filter(|s| !s.trim().is_empty()) {
            tr!("{service} a refusé l'autorisation ({code}) : {description}", service = nom_service, code = err, description = desc)
        } else {
            tr!("{service} a refusé l'autorisation ({code}).", service = nom_service, code = err)
        };
        return Err(AppError::validation(champ_erreur, msg));
    }

    match (code, state) {
        (Some(c), Some(s)) if !c.is_empty() && !s.is_empty() => Ok((c, s)),
        _ => Err(AppError::base(tr!(
            "Paramètres d'autorisation OAuth incomplets lors du retour de {service}.",
            service = nom_service
        ))),
    }
}

fn repondre_html(stream: &mut TcpStream, statut: &str, titre: &str, texte: &str) {
    let langue = crate::i18n::langue_interface().code();
    let corps = format!(
        // i18n-ignorer : gabarit HTML, ses textes arrivent traduits
        "<!doctype html><html lang=\"{langue}\"><head><meta charset=\"utf-8\"><title>{titre}</title>\
        <style>body{{font-family:system-ui,-apple-system,sans-serif;background:#f8fafc;color:#0f172a;display:grid;place-items:center;min-height:100vh;margin:0}}\
        main{{background:#fff;border:1px solid #e2e8f0;border-radius:14px;padding:28px 32px;max-width:440px;box-shadow:0 10px 30px -15px rgba(15,23,42,.15)}}\
        h1{{margin:0 0 8px;font-size:18px}}p{{margin:0;color:#475569;line-height:1.5;font-size:14px}}</style></head>\
        <body><main><h1>{titre}</h1><p>{texte}</p></main></body></html>"
    );
    let rep = format!(
        "HTTP/1.1 {statut}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}",
        corps.len()
    );
    let _ = stream.write_all(rep.as_bytes());
    let _ = stream.flush();
}

/// Attend le retour du navigateur sur `/callback` jusqu'à `timeout`.
pub fn attendre_callback(
    listener: TcpListener,
    state_attendu: &str,
    timeout: Duration,
    champ_erreur: &str,
    nom_service: &str,
) -> Resultat<String> {
    listener
        .set_nonblocking(true)
        .map_err(|e| AppError::base(tr!("Écoute locale OAuth impossible : {erreur}", erreur = e)))?;
    let debut = Instant::now();

    loop {
        if debut.elapsed() >= timeout {
            return Err(AppError::validation(
                champ_erreur,
                tr!("Délai dépassé en attendant la validation {service} dans le navigateur. Réessayez.", service = nom_service),
            ));
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut reader = BufReader::new(&stream);
                let mut premiere_ligne = String::new();
                if reader.read_line(&mut premiere_ligne).is_err() {
                    continue;
                }
                let chemin = premiere_ligne.split_whitespace().nth(1).unwrap_or("");
                if !chemin.starts_with("/callback") {
                    repondre_html(&mut stream, "404 Not Found", "anvaya", &tr!("Page introuvable.")); // i18n-ignorer : statut HTTP
                    continue;
                }
                match parser_callback_http(&premiere_ligne, champ_erreur, nom_service) {
                    Ok((code, state)) if state == state_attendu => {
                        repondre_html(
                            &mut stream,
                            "200 OK",
                            &tr!("Connexion à {service} réussie", service = nom_service),
                            &tr!("Vous pouvez fermer cet onglet et revenir dans anvaya."),
                        );
                        return Ok(code);
                    }
                    Ok(_) => {
                        repondre_html(
                            &mut stream,
                            "400 Bad Request", // i18n-ignorer : statut HTTP
                            &tr!("Vérification de sécurité échouée"),
                            &tr!("Le jeton d'état OAuth ne correspond pas. Relancez la connexion depuis anvaya."),
                        );
                        return Err(AppError::validation(
                            champ_erreur,
                            tr!("Vérification de sécurité OAuth (state) invalide."),
                        ));
                    }
                    Err(e) => {
                        repondre_html(
                            &mut stream,
                            "400 Bad Request", // i18n-ignorer : statut HTTP
                            &tr!("Connexion annulée"),
                            &tr!("L'autorisation {service} n'a pas abouti. Vous pouvez fermer cet onglet.", service = nom_service),
                        );
                        return Err(e);
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
            }
            Err(e) => {
                return Err(AppError::base(tr!("Erreur réseau locale OAuth : {erreur}", erreur = e)));
            }
        }
    }
}

pub fn agent_http(delai_sec: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(delai_sec)))
        .http_status_as_error(false)
        .build()
        .into()
}

pub fn masquer_identifiant(id: &str) -> String {
    let chars: Vec<char> = id.chars().collect();
    if chars.len() <= 16 {
        return id.to_string();
    }
    let debut: String = chars[..8].iter().collect();
    let fin: String = chars[chars.len() - 6..].iter().collect();
    format!("{debut}…{fin}")
}
