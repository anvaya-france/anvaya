//! Tests hors-ligne du module PDP (serveur HTTP mock local + SQLite en mémoire + coffre mémoire).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use rusqlite::Connection;
use serde_json::json;

use super::envois;
use super::model::{EvenementPdp, SaisieParametresPdp, info_statut, statut_principal};
use super::parametres;
use super::superpdp::{self, CacheJeton, PointsAccesSuperPdp};
use crate::clients::model::{SaisieClient, TypeClient};
use crate::clients::repo as clients_repo;
use crate::db;
use crate::email::coffre;
use crate::impression::fichiers::{self, Origine};

#[derive(Debug, Clone)]
struct RequeteCapturee {
    methode: String,
    chemin: String,
    content_type: Option<String>,
    authorization: Option<String>,
    corps: Vec<u8>,
}

struct ReponseMock {
    statut: u16,
    headers: Vec<(String, String)>,
    corps: String,
}

impl ReponseMock {
    fn json(statut: u16, valeur: serde_json::Value) -> Self {
        Self {
            statut,
            headers: vec![("Content-Type".into(), "application/json".into())],
            corps: valeur.to_string(),
        }
    }
}

/// Serveur HTTP minimaliste en boucle locale servant une file de réponses prédéfinies.
fn demarrer_mock(reponses: Vec<ReponseMock>) -> (String, Arc<Mutex<Vec<RequeteCapturee>>>, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock superpdp");
    let port = listener.local_addr().unwrap().port();
    let capturees = Arc::new(Mutex::new(Vec::new()));
    let cap_clone = Arc::clone(&capturees);

    let handle = thread::spawn(move || {
        for rep in reponses {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            let mut header_end = None;
            let mut content_len = 0usize;

            loop {
                let n = stream.read(&mut chunk).unwrap_or(0);
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                if header_end.is_none() {
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        header_end = Some(pos + 4);
                        let entetes = String::from_utf8_lossy(&buf[..pos]);
                        for ligne in entetes.lines() {
                            if let Some((k, v)) = ligne.split_once(':') {
                                if k.eq_ignore_ascii_case("content-length") {
                                    content_len = v.trim().parse().unwrap_or(0);
                                }
                            }
                        }
                    }
                }
                if let Some(end) = header_end {
                    if buf.len() >= end + content_len {
                        break;
                    }
                }
            }

            let end = header_end.unwrap_or(buf.len());
            let entetes_str = String::from_utf8_lossy(&buf[..end.saturating_sub(4)]);
            let mut lignes = entetes_str.lines();
            let premiere = lignes.next().unwrap_or_default();
            let mut parts = premiere.split_whitespace();
            let methode = parts.next().unwrap_or_default().to_string();
            let chemin = parts.next().unwrap_or_default().to_string();
            let mut content_type = None;
            let mut authorization = None;
            for l in lignes {
                if let Some((k, v)) = l.split_once(':') {
                    if k.eq_ignore_ascii_case("content-type") {
                        content_type = Some(v.trim().to_string());
                    } else if k.eq_ignore_ascii_case("authorization") {
                        authorization = Some(v.trim().to_string());
                    }
                }
            }
            let corps = if end <= buf.len() { buf[end..].to_vec() } else { Vec::new() };
            cap_clone.lock().unwrap().push(RequeteCapturee {
                methode,
                chemin,
                content_type,
                authorization,
                corps,
            });

            let motif = match rep.statut {
                200 => "OK",
                400 => "Bad Request",
                401 => "Unauthorized",
                412 => "Precondition Failed",
                429 => "Too Many Requests",
                _ => "Error",
            };
            let mut brut = format!(
                "HTTP/1.1 {} {}\r\nContent-Length: {}\r\nConnection: close\r\n",
                rep.statut,
                motif,
                rep.corps.len()
            );
            for (k, v) in rep.headers {
                brut.push_str(&format!("{k}: {v}\r\n"));
            }
            brut.push_str("\r\n");
            brut.push_str(&rep.corps);
            let _ = stream.write_all(brut.as_bytes());
            let _ = stream.flush();
        }
    });

    (format!("http://127.0.0.1:{port}"), capturees, handle)
}

fn preparer_facture_emise(conn: &mut Connection) -> (i64, i64) {
    conn.execute(
        "UPDATE societe SET raison_sociale = 'Atelier Test SAS', siret = '12345678900014' WHERE id = 1",
        [],
    )
    .unwrap();
    let client = clients_repo::creer(
        conn,
        SaisieClient {
            type_client: TypeClient::Entreprise,
            raison_sociale: Some("Client Test SAS".into()),
            siret: Some("85332291500010".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let client_id = client.id;
    conn.execute(
        "INSERT INTO documents_vente (type, numero, etat, client_id, client_code, client_nom, client_type, client_siret, date, total_ht, total_tva, total_ttc, net_a_payer)
         VALUES ('facture', 'FA2026-0001', 'brouillon', ?1, ?2, 'Client Test SAS', 'entreprise', '85332291500010', '2026-06-10', 10000, 2000, 12000, 12000)",
        rusqlite::params![client_id, client.code],
    )
    .unwrap();
    let doc_id = conn.last_insert_rowid();
    let fichier = fichiers::stocker(
        conn,
        doc_id,
        Origine::Emission,
        "Facture FA2026-0001 - Client Test SAS.pdf",
        b"%PDF-1.7 fake factur-x content",
        true,
    )
    .unwrap();
    conn.execute("UPDATE documents_vente SET etat = 'emis' WHERE id = ?1", [doc_id])
        .unwrap();
    (doc_id, fichier.id)
}

#[test]
fn secret_stocke_uniquement_dans_le_coffre() {
    coffre::pour_les_tests();
    let conn = db::ouvrir_en_memoire();
    let base = PathBuf::from("C:/tests/anvaya-pdp-secret.db");

    let etat = parametres::enregistrer(
        &conn,
        &base,
        SaisieParametresPdp {
            client_id: Some("client-superpdp-123".into()),
            client_secret: Some("super-secret-xyz".into()),
            desactiver_precontrole: false,
        },
    )
    .unwrap();
    assert!(etat.configure);
    assert!(etat.secret_enregistre);
    assert_eq!(etat.client_id.as_deref(), Some("client-superpdp-123"));

    // Vérifie que le secret n'apparaît nulle part dans la table preferences de SQLite.
    let brut_sql: String = conn
        .query_row(
            "SELECT valeur FROM preferences WHERE cle = ?1",
            [parametres::CLE_PREFERENCE_PDP],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!brut_sql.contains("super-secret-xyz"));
    assert_eq!(parametres::lire_secret(&base).unwrap().as_deref(), Some("super-secret-xyz"));

    // Effacement du secret.
    let apres = parametres::effacer_secret(&conn, &base).unwrap();
    assert!(!apres.secret_enregistre);
    assert!(!apres.configure);
}

#[test]
fn flux_complet_superpdp_token_annuaire_validation_envoi_et_evenements() {
    coffre::pour_les_tests();
    let mut conn = db::ouvrir_en_memoire();
    let (doc_id, fichier_id) = preparer_facture_emise(&mut conn);

    let (base_url, capturees, handle) = demarrer_mock(vec![
        // 1. OAuth2 token
        ReponseMock::json(200, json!({ "access_token": "tok_1", "expires_in": 3600 })),
        // 2. GET /v1.beta/companies/me
        ReponseMock::json(
            200,
            json!({
                "id": 7,
                "env": "sandbox",
                "formal_name": "Burger Queen",
                "trade_name": "BQ",
                "number": "123456789",
                "number_scheme": "sandbox",
                "country": "FR"
            }),
        ),
        // 3. GET /v1.beta/french_directory/entries (réutilise tok_1 en cache !)
        ReponseMock::json(
            200,
            json!({
                "data": [{
                    "identifier": "0225:853322915",
                    "is_active": true,
                    "company": { "formal_name": "Client Test SAS", "post_code": "75001", "city": "Paris" }
                }]
            }),
        ),
        // 4. POST /v1.beta/validation_reports
        ReponseMock::json(
            200,
            json!({
                "data": [{
                    "file_name": "Facture FA2026-0001.pdf",
                    "file_size": 30,
                    "is_valid": true,
                    "duration": 42,
                    "format": "factur-x",
                    "conformance_level": "EN16931",
                    "subreports": [{ "validator": "EN16931-CII", "checks_count": 55, "messages": [], "failures": [] }]
                }]
            }),
        ),
        // 5. POST /v1.beta/invoices (dépôt du Factur-X PDF brut)
        ReponseMock::json(
            200,
            json!({
                "id": 4201,
                "company_id": 7,
                "created_at": "2026-06-10T10:00:00Z",
                "direction": "out",
                "external_id": format!("anvaya-{doc_id}-FA2026-0001"),
                "processing_rule": "B2B_FR",
                "events": [{
                    "id": 100,
                    "invoice_id": 4201,
                    "status_code": "api:uploaded",
                    "status_text": "Uploaded",
                    "created_at": "2026-06-10T10:00:00Z"
                }]
            }),
        ),
        // 6. GET /v1.beta/invoice_events -> renvoie 401 pour tester le renouvellement automatique !
        ReponseMock::json(401, json!({ "error": "invalid_token" })),
        // 7. Nouveau OAuth2 token
        ReponseMock::json(200, json!({ "access_token": "tok_2", "expires_in": 3600 })),
        // 8. Retry GET /v1.beta/invoice_events avec tok_2
        ReponseMock::json(
            200,
            json!({
                "data": [
                    {
                        "id": 100,
                        "invoice_id": 4201,
                        "status_code": "api:uploaded",
                        "status_text": "Uploaded",
                        "created_at": "2026-06-10T10:00:00Z"
                    },
                    {
                        "id": 101,
                        "invoice_id": 4201,
                        "status_code": "fr:205",
                        "status_text": "Approved",
                        "created_at": "2026-06-10T10:05:00Z"
                    }
                ],
                "has_more": false
            }),
        ),
    ]);

    let points = PointsAccesSuperPdp::avec_base(base_url);
    let cache = CacheJeton::default();

    // 1 + 2. Société courante
    let soc = superpdp::societe_courante(&points, &cache, "cid", "csec").unwrap();
    assert_eq!(soc.environnement, "sandbox");
    assert_eq!(soc.siren, "123456789");
    parametres::enregistrer_societe_verifiee(&conn, soc).unwrap();

    // 3. Annuaire
    let annuaire = superpdp::rechercher_annuaire(&points, &cache, "cid", "csec", "853322915").unwrap();
    assert!(annuaire.trouve && annuaire.actif);
    assert_eq!(annuaire.entrees[0].identifiant, "0225:853322915");

    // 4. Validation Factur-X
    let (numero, type_doc, fichier, octets) = envois::charger_facturx_fige(&conn, doc_id).unwrap();
    assert_eq!(fichier.id, fichier_id);
    let rapport = superpdp::valider_facturx(&points, &cache, "cid", "csec", &fichier.nom_fichier, &octets).unwrap();
    assert!(rapport.valide);
    assert_eq!(rapport.controles_effectues, 55);

    // 5. Envoi Factur-X
    let ref_ext = envois::reference_externe(doc_id, &numero);
    let creee = superpdp::envoyer_facturx(&points, &cache, "cid", "csec", &octets, &ref_ext, false).unwrap();
    assert_eq!(creee.id, 4201);
    let transm = envois::enregistrer_succes(&mut conn, doc_id, type_doc, fichier.id, "sandbox", &ref_ext, &creee).unwrap();
    assert_eq!(transm.statut_code, "api:uploaded");
    assert!(envois::a_deja_transmission_active(&envois::lister(&conn, doc_id).unwrap()));

    // 6 + 7 + 8. Actualisation statut avec retry sur 401
    let events = superpdp::lister_evenements(&points, &cache, "cid", "csec", 4201).unwrap();
    assert_eq!(events.len(), 2);
    let maj = envois::mettre_a_jour_evenements(&conn, transm.id, &events).unwrap();
    assert_eq!(maj.statut_code, "fr:205");
    assert_eq!(maj.statut_libelle, "Approuvée");
    assert_eq!(maj.statut_categorie, "succes");

    handle.join().unwrap();
    let reqs = capturees.lock().unwrap();
    assert_eq!(reqs.len(), 8);
    // Vérifie Content-Type: application/pdf et bytes exacts sur POST /v1.beta/invoices
    assert_eq!(reqs[4].methode, "POST");
    assert!(reqs[4].chemin.starts_with("/v1.beta/invoices?external_id="));
    assert_eq!(reqs[4].content_type.as_deref(), Some("application/pdf"));
    assert_eq!(reqs[4].corps, b"%PDF-1.7 fake factur-x content");
    assert_eq!(reqs[4].authorization.as_deref(), Some("Bearer tok_1"));
    // Vérifie que le retry a bien utilisé tok_2
    assert_eq!(reqs[7].authorization.as_deref(), Some("Bearer tok_2"));
}

#[test]
fn gestion_erreurs_http_et_statuts_officiels() {
    let (base_url, _, handle) = demarrer_mock(vec![
        ReponseMock::json(200, json!({ "access_token": "tok_err", "expires_in": 3600 })),
        ReponseMock {
            statut: 429,
            headers: vec![
                ("Content-Type".into(), "application/json".into()),
                ("Retry-After".into(), "12".into()),
            ],
            corps: json!({ "message": "rate limit" }).to_string(),
        },
        ReponseMock::json(412, json!({ "message": "pre-check: receiver address does not exist" })),
    ]);

    let points = PointsAccesSuperPdp::avec_base(base_url);
    let cache = CacheJeton::default();

    let e429 = superpdp::envoyer_facturx(&points, &cache, "cid", "csec", b"%PDF", "ref1", false).unwrap_err();
    assert!(e429.to_string().contains("12 s"), "message 429 attendu : {e429}");

    let e412 = superpdp::envoyer_facturx(&points, &cache, "cid", "csec", b"%PDF", "ref2", false).unwrap_err();
    assert!(e412.to_string().contains("Pré-contrôle"), "message 412 attendu : {e412}");

    handle.join().unwrap();

    // Vérifie le mapping des codes officiels français et la priorité sur ppf:*-ack
    assert_eq!(info_statut("fr:210"), ("Refusée", "erreur"));
    assert_eq!(info_statut("fr:212"), ("Encaissée", "succes"));
    assert_eq!(info_statut("ppf:flow-1-rejected"), ("Rejetée par le PPF", "erreur"));

    let (code, lib) = statut_principal(&[
        EvenementPdp {
            id: 1,
            code: "fr:201".into(),
            libelle: "Émise".into(),
            categorie: "en_cours".into(),
            texte_brut: "Sent".into(),
            date: "2026-06-10T10:00:00Z".into(),
            motif: None,
            notes: vec![],
        },
        EvenementPdp {
            id: 2,
            code: "ppf:validated-ack".into(),
            libelle: "Confirmée par le PPF".into(),
            categorie: "succes".into(),
            texte_brut: "Ack".into(),
            date: "2026-06-10T10:01:00Z".into(),
            motif: None,
            notes: vec![],
        },
    ]);
    assert_eq!(code, "fr:201");
    assert_eq!(lib, "Émise");
}
