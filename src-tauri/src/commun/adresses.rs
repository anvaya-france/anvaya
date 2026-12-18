//! Autocomplétion des adresses françaises via la Base Adresse Nationale (Géoplateforme IGN).
//!
//! Endpoint officiel public, gratuit et sans clé API (`https://data.geopf.fr/geocodage/search`).
//! Aucune donnée métier ou identité client n'est transmise : seule la chaîne d'adresse saisie
//! est envoyée, avec un cache mémoire borné et un délai court (3 s) pour rester non bloquant hors ligne.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commun::hors_verrou;
use crate::commun::oauth::encoder_url;
use crate::error::Resultat;

pub const URL_BAN_OFFICIELLE: &str = "https://data.geopf.fr/geocodage/search";
const LIMITE_DEFAUT: usize = 6;
const CACHE_MAX: usize = 200;
const CACHE_TTL: Duration = Duration::from_secs(600);
const TIMEOUT_BAN: Duration = Duration::from_secs(3);

/// Proposition d'adresse normalisée pour les formulaires Angular.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PropositionAdresse {
    pub libelle: String,
    pub ligne1: String,
    pub code_postal: String,
    pub ville: String,
    pub contexte: String,
    /// `housenumber`, `street`, `locality` ou `municipality`.
    pub type_adresse: String,
}

#[derive(Default)]
pub struct EtatAdresses {
    cache: Arc<Mutex<HashMap<String, (Instant, Vec<PropositionAdresse>)>>>,
}

#[derive(Deserialize)]
struct ReponseGeoJson {
    #[serde(default)]
    features: Vec<FeatureBan>,
}

#[derive(Deserialize)]
struct FeatureBan {
    properties: Option<PropertiesBan>,
}

#[derive(Deserialize)]
struct PropertiesBan {
    label: Option<String>,
    name: Option<String>,
    postcode: Option<String>,
    city: Option<String>,
    context: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
}

fn parser_geojson(texte: &str) -> Vec<PropositionAdresse> {
    let Ok(parsed) = serde_json::from_str::<ReponseGeoJson>(texte) else {
        return Vec::new();
    };
    parsed
        .features
        .into_iter()
        .filter_map(|f| {
            let p = f.properties?;
            let libelle = p.label?.trim().to_string();
            if libelle.is_empty() {
                return None;
            }
            let ville = p.city.unwrap_or_default().trim().to_string();
            let code_postal = p.postcode.unwrap_or_default().trim().to_string();
            let type_adresse = p.kind.unwrap_or_else(|| "street".to_string());
            let ligne1 = if type_adresse == "municipality" {
                String::new()
            } else {
                p.name.unwrap_or_default().trim().to_string()
            };
            Some(PropositionAdresse {
                libelle,
                ligne1,
                code_postal,
                ville,
                contexte: p.context.unwrap_or_default().trim().to_string(),
                type_adresse,
            })
        })
        .collect()
}

fn cle_cache(requete: &str, code_postal: Option<&str>, type_filtre: Option<&str>) -> String {
    format!(
        "{}|{}|{}",
        requete.trim().to_lowercase(),
        code_postal.unwrap_or("").trim(),
        type_filtre.unwrap_or("").trim()
    )
}

pub fn rechercher_avec_cache(
    cache: &Mutex<HashMap<String, (Instant, Vec<PropositionAdresse>)>>,
    base_url: &str,
    requete: &str,
    code_postal: Option<&str>,
    type_filtre: Option<&str>,
    limite: usize,
) -> Vec<PropositionAdresse> {
    let q = requete.trim();
    if q.chars().count() < 3 {
        return Vec::new();
    }

    let cp_filtre = code_postal
        .map(str::trim)
        .filter(|s| s.len() == 5 && s.bytes().all(|b| b.is_ascii_digit()));
    let type_autorise = match type_filtre.map(str::trim) {
        Some("municipality") => Some("municipality"),
        Some("housenumber") => Some("housenumber"),
        Some("street") => Some("street"),
        Some("locality") => Some("locality"),
        _ => None,
    };

    let cle = cle_cache(q, cp_filtre, type_autorise);
    if let Ok(guard) = cache.lock() {
        if let Some((date, items)) = guard.get(&cle) {
            if date.elapsed() < CACHE_TTL {
                return items.clone();
            }
        }
    }

    let mut url = format!(
        "{base_url}?q={}&limit={}&autocomplete=1",
        encoder_url(q),
        limite.clamp(1, 10)
    );
    if let Some(cp) = cp_filtre {
        url.push_str("&postcode=");
        url.push_str(cp);
    }
    if let Some(t) = type_autorise {
        url.push_str("&type=");
        url.push_str(t);
    }

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT_BAN))
        .http_status_as_error(false)
        .build()
        .into();

    let Ok(mut rep) = agent
        .get(&url)
        .header("User-Agent", "anvaya/0.1 (Base Adresse Nationale)") // i18n-ignorer : en-tête HTTP
        .call()
    else {
        return Vec::new();
    };

    if rep.status().as_u16() != 200 {
        return Vec::new();
    }
    let Ok(texte) = rep.body_mut().read_to_string() else {
        return Vec::new();
    };

    let resultat = parser_geojson(&texte);
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= CACHE_MAX {
            guard.retain(|_, (d, _)| d.elapsed() < CACHE_TTL);
            if guard.len() >= CACHE_MAX {
                guard.clear();
            }
        }
        guard.insert(cle, (Instant::now(), resultat.clone()));
    }
    resultat
}

#[tauri::command]
pub async fn rechercher_adresses_france(
    etat: State<'_, EtatAdresses>,
    requete: String,
    code_postal: Option<String>,
    type_filtre: Option<String>,
) -> Resultat<Vec<PropositionAdresse>> {
    let cache = Arc::clone(&etat.cache);
    hors_verrou(move || {
        rechercher_avec_cache(
            &cache,
            URL_BAN_OFFICIELLE,
            &requete,
            code_postal.as_deref(),
            type_filtre.as_deref(),
            LIMITE_DEFAUT,
        )
    })
    .await
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    use serde_json::json;

    use super::*;

    #[test]
    fn parser_geojson_extrait_rue_et_commune() {
        let brut = json!({
            "features": [
                {
                    "properties": {
                        "label": "12 Rue des Artisans 69007 Lyon",
                        "name": "12 Rue des Artisans",
                        "postcode": "69007",
                        "city": "Lyon",
                        "context": "69, Rhône, Auvergne-Rhône-Alpes",
                        "type": "housenumber"
                    }
                },
                {
                    "properties": {
                        "label": "Lyon 7e Arrondissement",
                        "name": "Lyon 7e Arrondissement",
                        "postcode": "69007",
                        "city": "Lyon",
                        "context": "69, Rhône, Auvergne-Rhône-Alpes",
                        "type": "municipality"
                    }
                }
            ]
        })
        .to_string();

        let items = parser_geojson(&brut);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].ligne1, "12 Rue des Artisans");
        assert_eq!(items[0].code_postal, "69007");
        assert_eq!(items[0].ville, "Lyon");
        assert_eq!(items[0].type_adresse, "housenumber");
        // Pour une commune pure, ligne1 reste vide pour ne pas écraser une rue existante.
        assert_eq!(items[1].ligne1, "");
        assert_eq!(items[1].ville, "Lyon");
    }

    #[test]
    fn recherche_mock_cache_et_degradation_silencieuse() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let appels = Arc::new(AtomicUsize::new(0));
        let appels_srv = Arc::clone(&appels);
        let derniere_url = Arc::new(Mutex::new(String::new()));
        let url_srv = Arc::clone(&derniere_url);

        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut ligne = String::new();
                if reader.read_line(&mut ligne).unwrap_or(0) == 0 {
                    continue;
                }
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" || h == "\n" {
                        break;
                    }
                }
                appels_srv.fetch_add(1, Ordering::SeqCst);
                let cible = ligne.split_whitespace().nth(1).unwrap_or("").to_string();
                *url_srv.lock().unwrap() = cible.clone();

                let (statut, corps) = if cible.contains("erreur500") {
                    ("500 Internal Server Error", "{}".to_string())
                } else {
                    (
                        "200 OK",
                        json!({
                            "features": [{
                                "properties": {
                                    "label": "8 Boulevard du Port 80000 Amiens",
                                    "name": "8 Boulevard du Port",
                                    "postcode": "80000",
                                    "city": "Amiens",
                                    "context": "80, Somme, Hauts-de-France",
                                    "type": "housenumber"
                                }
                            }]
                        })
                        .to_string(),
                    )
                };
                let rep = format!(
                    "HTTP/1.1 {statut}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}",
                    corps.len()
                );
                let _ = stream.write_all(rep.as_bytes());
                let _ = stream.flush();
            }
        });

        let cache = Mutex::new(HashMap::new());
        let base = format!("http://127.0.0.1:{port}/geocodage/search");

        // Requête trop courte → 0 appel réseau
        assert!(rechercher_avec_cache(&cache, &base, "ab", None, None, 6).is_empty());
        assert_eq!(appels.load(Ordering::SeqCst), 0);

        // 1er appel → 1 requête HTTP avec postcode + autocomplete=1
        let r1 = rechercher_avec_cache(&cache, &base, "8 bd du port", Some("80000"), None, 6);
        assert_eq!(r1.len(), 1);
        assert_eq!(r1[0].ville, "Amiens");
        assert_eq!(appels.load(Ordering::SeqCst), 1);
        let req = derniere_url.lock().unwrap().clone();
        assert!(req.contains("postcode=80000") && req.contains("autocomplete=1"), "{req}");

        // 2e appel identique → servi depuis le cache mémoire (toujours 1 appel réseau)
        let r2 = rechercher_avec_cache(&cache, &base, "  8 BD DU PORT ", Some("80000"), None, 6);
        assert_eq!(r2, r1);
        assert_eq!(appels.load(Ordering::SeqCst), 1);

        // Erreur HTTP 500 → liste vide sans paniquer ni propager d'erreur bloquante
        let r_err = rechercher_avec_cache(&cache, &base, "erreur500", None, None, 6);
        assert!(r_err.is_empty());
    }
}
