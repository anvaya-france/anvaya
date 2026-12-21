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
    assert_eq!(info_statut("fr:210"), ("Refusée".to_string(), "erreur"));
    assert_eq!(info_statut("fr:212"), ("Encaissée".to_string(), "succes"));
    assert_eq!(info_statut("ppf:flow-1-rejected"), ("Rejetée par le PPF".to_string(), "erreur"));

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

// ---------------------------------------------------------------------------
// Étape 12B : suivi des factures, actualisation de tous les statuts, avoir interne
// ---------------------------------------------------------------------------

use super::circuit::{self, Circuit, EtatPlateforme};
use super::suivi;
use crate::ventes::model::SaisieLigne;

/// Facture émise par le vrai circuit de vente (Factur-X figé) ; un nom d'entreprise donne un
/// client professionnel avec SIRET, `None` un particulier.
fn facture_emise(conn: &mut Connection, entreprise: Option<&str>) -> i64 {
    let t20 = crate::ventes::tests::taux(conn, 2000);
    let client = match entreprise {
        Some(nom) => crate::ventes::tests::entreprise(conn, nom, None),
        None => crate::ventes::tests::particulier(conn, "Durand", None),
    };
    let f = crate::ventes::repo::creer(conn, crate::ventes::tests::facture(client, vec![SaisieLigne::libre("Pose", 1_000, 100_000, t20)])).unwrap();
    crate::ventes::tests::emettre(conn, f.id).unwrap().id
}

fn ev_pdp(id: i64, code: &str) -> EvenementPdp {
    let (libelle, categorie) = info_statut(code);
    EvenementPdp {
        id,
        code: code.into(),
        libelle: libelle.into(),
        categorie: categorie.into(),
        texte_brut: String::new(),
        date: "2026-12-14T10:00:00Z".into(),
        motif: None,
        notes: vec![],
    }
}

/// Transmission réussie (identifiant Super PDP `invoice`) avec ces événements.
fn transmise(conn: &mut Connection, document: i64, invoice: i64, codes: &[&str]) {
    let (fichier, _) = fichiers::fige(conn, document).unwrap().unwrap();
    let creee = superpdp::FactureCreeeSuperPdp {
        id: invoice,
        external_id: None,
        processing_rule: Some("B2B_FR".into()),
        evenements: codes.iter().enumerate().map(|(i, c)| ev_pdp(invoice * 100 + i as i64, c)).collect(),
    };
    envois::enregistrer_succes(conn, document, crate::ventes::TypeDocument::Facture, fichier.id, "sandbox", "ref", &creee).unwrap();
}

#[test]
fn suivi_des_factures_et_avoir_interne() {
    let mut conn = db::ouvrir_en_memoire();
    crate::ventes::tests::societe_complete(&conn);
    let jamais = facture_emise(&mut conn, Some("Hôtel A"));
    let en_cours = facture_emise(&mut conn, Some("Hôtel B"));
    let acceptee = facture_emise(&mut conn, Some("Hôtel C"));
    let particulier = facture_emise(&mut conn, None);
    transmise(&mut conn, en_cours, 5002, &["api:uploaded", "fr:200"]);
    transmise(&mut conn, acceptee, 5003, &["fr:200", "fr:203"]);

    let s = suivi::a_transmettre(&conn).unwrap();
    let ids: Vec<(i64, EtatPlateforme)> = s.factures.iter().map(|f| (f.document_id, f.etat)).collect();
    assert_eq!(ids, [(jamais, EtatPlateforme::NonTransmise), (en_cours, EtatPlateforme::EnCours)], "acceptée et particulier exclus");
    assert_eq!((s.obligation.as_str(), s.factures[0].circuit), ("2027-09-01", Circuit::B2b));
    assert!(!s.factures[0].obligatoire, "facture de 2026 : pas encore obligatoire");
    assert_eq!(crate::ventes::repo::lire(&conn, particulier).unwrap().plateforme, None);
    assert!(suivi::obligatoire(Circuit::B2g, "2026-01-05") && suivi::obligatoire(Circuit::B2b, "2027-09-01"));

    // Rejet reçu à l'actualisation (une seule fois, même relu) ; un autre environnement n'y touche pas.
    let mut rejet = ev_pdp(9001, "fr:213");
    rejet.motif = Some("Adresse électronique inconnue".into());
    assert!(suivi::appliquer_evenements(&mut conn, "production", vec![(5002, rejet.clone())]).unwrap().changements.is_empty());
    let applique = suivi::appliquer_evenements(&mut conn, "sandbox", vec![(5002, rejet.clone()), (777, ev_pdp(9002, "fr:200"))]).unwrap();
    assert_eq!(applique.inconnues, ["777"], "une facture inconnue : sans doute une facture reçue à lire");
    let c = applique.changements;
    assert_eq!(c.len(), 1);
    assert_eq!((c[0].document_id, c[0].avant, c[0].apres), (en_cours, EtatPlateforme::EnCours, EtatPlateforme::Rejetee));
    assert!(c[0].motif.as_deref().is_some_and(|m| m.contains("Adresse électronique inconnue")), "{:?}", c[0].motif);
    assert!(suivi::appliquer_evenements(&mut conn, "sandbox", vec![(5002, rejet)]).unwrap().changements.is_empty(), "déjà connu");
    assert_eq!(circuit::etat_plateforme(&conn, en_cours).unwrap(), EtatPlateforme::Rejetee);

    // Facture rejetée : avoir d'annulation interne, qui ne se transmet pas ; la facture sort du suivi.
    let av = crate::ventes::transferts::crediter(&mut conn, en_cours, crate::ventes::NatureAvoir::Annulation).unwrap();
    let av = crate::ventes::tests::emettre(&mut conn, av.id).unwrap();
    assert_eq!(av.plateforme, Some(EtatPlateforme::AvoirInterne));
    assert!(!av.actions.contains(&crate::ventes::Action::EnvoyerPdp), "{:?}", av.actions);
    let liste = crate::ventes::repo::lister(&conn, crate::ventes::TypeDocument::Avoir).unwrap();
    assert_eq!(liste[0].plateforme, Some(EtatPlateforme::AvoirInterne));
    let suivis: Vec<i64> = suivi::a_transmettre(&conn).unwrap().factures.iter().map(|f| f.document_id).collect();
    assert_eq!(suivis, [jamais]);
    let factures = crate::ventes::repo::lister(&conn, crate::ventes::TypeDocument::Facture).unwrap();
    let ligne = |id: i64| factures.iter().find(|f| f.id == id).unwrap();
    assert_eq!((ligne(jamais).circuit, ligne(jamais).plateforme), (Some(Circuit::B2b), Some(EtatPlateforme::NonTransmise)));
    assert_eq!(ligne(acceptee).plateforme, Some(EtatPlateforme::Acceptee));
    assert_eq!((ligne(particulier).circuit, ligne(particulier).plateforme), (Some(Circuit::B2c), None));

    // Curseur des événements : propre au compte et à l'environnement.
    suivi::memoriser_curseur(&conn, "cid", "sandbox", 9002).unwrap();
    assert_eq!(suivi::curseur(&conn, "cid", "sandbox").unwrap(), Some(9002));
    assert_eq!(suivi::curseur(&conn, "cid", "production").unwrap(), None);
    assert_eq!(suivi::curseur(&conn, "autre", "sandbox").unwrap(), None);
}

#[test]
fn evenements_de_toutes_les_factures_par_pages() {
    let evenement = |id: i64, facture: i64, code: &str| json!({ "id": id, "invoice_id": facture, "status_code": code, "status_text": code, "created_at": "2026-12-14T10:00:00Z" });
    let (base_url, capturees, handle) = demarrer_mock(vec![
        ReponseMock::json(200, json!({ "access_token": "tok", "expires_in": 3600 })),
        ReponseMock::json(200, json!({ "data": [evenement(10, 4201, "fr:200"), evenement(11, 999, "fr:200")], "has_after": true })),
        ReponseMock::json(200, json!({ "data": [evenement(12, 4201, "fr:203")], "has_after": false })),
        ReponseMock::json(200, json!({ "data": [], "has_after": false })),
    ]);
    let points = PointsAccesSuperPdp::avec_base(base_url);
    let cache = CacheJeton::default();
    let (evenements, curseur) = superpdp::evenements_depuis(&points, &cache, "cid", "csec", None).unwrap();
    let lus: Vec<(i64, i64, &str)> = evenements.iter().map(|(f, e)| (*f, e.id, e.code.as_str())).collect();
    assert_eq!(lus, [(4201, 10, "fr:200"), (999, 11, "fr:200"), (4201, 12, "fr:203")]);
    assert_eq!(curseur, Some(12));
    // Rien de neuf : le curseur reste.
    let (rien, curseur) = superpdp::evenements_depuis(&points, &cache, "cid", "csec", Some(12)).unwrap();
    assert!(rien.is_empty());
    assert_eq!(curseur, Some(12));
    handle.join().unwrap();
    let chemins: Vec<String> = capturees.lock().unwrap().iter().map(|r| r.chemin.clone()).collect();
    assert_eq!(
        chemins[1..],
        [
            "/v1.beta/invoice_events?limit=1000".to_string(),
            "/v1.beta/invoice_events?limit=1000&starting_after_id=11".to_string(),
            "/v1.beta/invoice_events?limit=1000&starting_after_id=12".to_string(),
        ]
    );
}

/// « Transmettre la sélection » : un envoi après l'autre ; un refus n'arrête pas les suivants.
#[test]
fn transmission_par_lots_avec_un_echec() {
    let mut conn = db::ouvrir_en_memoire();
    crate::ventes::tests::societe_complete(&conn);
    let premiere = facture_emise(&mut conn, Some("Hôtel A"));
    let seconde = facture_emise(&mut conn, Some("Hôtel B"));
    let (base_url, _, handle) = demarrer_mock(vec![
        ReponseMock::json(200, json!({ "access_token": "tok", "expires_in": 3600 })),
        ReponseMock::json(422, json!({ "message": "Destinataire inconnu de l'annuaire" })),
        ReponseMock::json(
            200,
            json!({ "id": 6001, "events": [{ "id": 1, "invoice_id": 6001, "status_code": "api:uploaded", "status_text": "Uploaded", "created_at": "2026-12-14T10:00:00Z" }] }),
        ),
    ]);
    let points = PointsAccesSuperPdp::avec_base(base_url);
    let cache = CacheJeton::default();
    for document in [premiere, seconde] {
        let (numero, type_doc, fichier, octets) = envois::charger_facturx_fige(&conn, document).unwrap();
        let reference = envois::reference_externe(document, &numero);
        match superpdp::envoyer_facturx(&points, &cache, "cid", "csec", &octets, &reference, false) {
            Ok(creee) => drop(envois::enregistrer_succes(&mut conn, document, type_doc, fichier.id, "sandbox", &reference, &creee).unwrap()),
            Err(e) => drop(envois::enregistrer_echec(&mut conn, document, fichier.id, "sandbox", &reference, &e.to_string()).unwrap()),
        }
    }
    handle.join().unwrap();
    let s = suivi::a_transmettre(&conn).unwrap();
    let etat = |id: i64| s.factures.iter().find(|f| f.document_id == id).unwrap();
    assert_eq!(etat(premiere).etat, EtatPlateforme::NonTransmise);
    assert!(etat(premiere).erreur.as_deref().is_some_and(|e| e.contains("Destinataire inconnu")), "{:?}", etat(premiere).erreur);
    assert_eq!(etat(seconde).etat, EtatPlateforme::EnCours);
}

// ---------------------------------------------------------------------------
// Étape 12C : e-reporting et statut « Encaissée »
// ---------------------------------------------------------------------------

use super::ereporting::{self, EtatDeclaration, NatureDeclaration, Portee, Regime};
use crate::reglements::model::{NatureEcheance, SaisieAffectation, SaisieReglement, SaisieRemise};
use crate::ventes::repo::aujourd_hui;

fn periode(r: Regime, paiement: bool, date: &str) -> (String, String, String) {
    let p = ereporting::periode(r, paiement, date).unwrap();
    (p.debut, p.fin, p.limite)
}

fn p(debut: &str, fin: &str, limite: &str) -> (String, String, String) {
    (debut.into(), fin.into(), limite.into())
}

#[test]
fn periodes_selon_le_regime() {
    use Regime::*;
    // Réel mensuel : transactions par décade, paiements au mois.
    assert_eq!(periode(ReelMensuel, false, "2027-09-05"), p("2027-09-01", "2027-09-10", "2027-09-20"));
    assert_eq!(periode(ReelMensuel, false, "2027-09-11"), p("2027-09-11", "2027-09-20", "2027-09-30"));
    assert_eq!(periode(ReelMensuel, false, "2027-12-28"), p("2027-12-21", "2027-12-31", "2028-01-10"));
    assert_eq!(periode(ReelMensuel, true, "2027-09-25"), p("2027-09-01", "2027-09-30", "2027-10-10"));
    // Réel trimestriel : au mois, le 10 du mois suivant ; simplifié : le dernier jour du mois suivant.
    assert_eq!(periode(ReelTrimestriel, false, "2028-02-14"), p("2028-02-01", "2028-02-29", "2028-03-10"));
    assert_eq!(periode(Simplifie, true, "2027-02-14"), p("2027-02-01", "2027-02-28", "2027-03-31"));
    // Franchise : bimestres civils.
    assert_eq!(periode(Franchise, false, "2027-02-14"), p("2027-01-01", "2027-02-28", "2027-03-31"));
    assert_eq!(periode(Franchise, true, "2027-12-05"), p("2027-11-01", "2027-12-31", "2028-01-31"));
}

/// Facture émise à ce client : 20 % biens 1 000 € et pose 500 € (10 h), 10 % pose 300 € (6 h).
fn facture_mixte(conn: &mut Connection, client: i64) -> crate::ventes::model::DocumentDetail {
    let (t20, t10) = (crate::ventes::tests::taux(conn, 2000), crate::ventes::tests::taux(conn, 1000));
    let heures = |d: &str, q: i64, t: i64| SaisieLigne { unite: Some("h".into()), ..SaisieLigne::libre(d, q, 500_000, t) };
    let f = crate::ventes::repo::creer(
        conn,
        crate::ventes::tests::facture(client, vec![SaisieLigne::libre("Escalier", 1_000, 10_000_000, t20), heures("Pose", 10_000, t20), heures("Pose terrasse", 6_000, t10)]),
    )
    .unwrap();
    crate::ventes::tests::emettre(conn, f.id).unwrap()
}

fn encaisser(conn: &mut Connection, f: &crate::ventes::model::DocumentDetail, moyen: &str) -> i64 {
    let echeance = f.paiement.as_ref().unwrap().echeances.iter().find(|e| e.nature == NatureEcheance::Net).unwrap();
    let s = SaisieReglement {
        client_id: Some(f.client_id),
        date: aujourd_hui(),
        moyen: moyen.into(),
        montant: echeance.montant,
        reference: (moyen == "cheque").then(|| "1234567".into()),
        banque_emettrice: (moyen == "cheque").then(|| "LCL".into()),
        affectations: vec![SaisieAffectation { echeance_id: echeance.id, montant: echeance.montant }],
        ..Default::default()
    };
    crate::reglements::repo::creer(conn, s).unwrap().resume.id
}

#[test]
fn ventes_et_paiements_de_particuliers() {
    let mut conn = db::ouvrir_en_memoire();
    crate::ventes::tests::societe_complete(&conn);
    ereporting::enregistrer_regime(&conn, Regime::ReelMensuel).unwrap();
    assert_eq!(ereporting::regime(&conn).unwrap(), Some(Regime::ReelMensuel));
    assert!(ereporting::enregistrer_regime(&conn, Regime::Franchise).is_err(), "la franchise se règle dans la société");
    let client = crate::ventes::tests::particulier(&mut conn, "Durand", None);
    let f = facture_mixte(&mut conn, client);
    let jour = f.date.clone();

    // Une transaction par catégorie : biens (TLB1) et services (TPS1), base et TVA par taux.
    let e = ereporting::elements(&conn, "sandbox", Portee::Document(f.id)).unwrap();
    let transactions: Vec<_> = e.iter().filter(|x| x.nature == NatureDeclaration::B2cTransaction).collect();
    assert_eq!(transactions.len(), 2);
    let tlb1 = transactions.iter().find(|x| x.categorie.as_deref() == Some("TLB1")).unwrap();
    assert_eq!((tlb1.total_ht, tlb1.total_tva, tlb1.etat), (100_000, 20_000, EtatDeclaration::ATransmettre));
    assert_eq!(tlb1.cle, format!("b2c_transaction:{}:TLB1", f.id));
    let tps1 = transactions.iter().find(|x| x.categorie.as_deref() == Some("TPS1")).unwrap();
    assert_eq!(
        tps1.donnees,
        json!({
            "date": jour,
            "currency": "EUR",
            "category_code": "TPS1",
            "tax_exclusive_amount": "800.00",
            "tax_total": "130.00",
            "tax_subtotals": [
                { "tax_percent": "20.00", "taxable_amount": "500.00", "tax_total": "100.00" },
                { "tax_percent": "10.00", "taxable_amount": "300.00", "tax_total": "30.00" },
            ],
            "role_code": "SE",
        })
    );
    let periode = tps1.periode.as_ref().unwrap();
    assert!(periode.limite > periode.fin, "{periode:?}");

    // Paiement par virement : la part des services de chaque taux, TTC.
    encaisser(&mut conn, &f, "virement");
    let e = ereporting::elements(&conn, "sandbox", Portee::Document(f.id)).unwrap();
    let paiement = e.iter().find(|x| x.nature == NatureDeclaration::B2cPaiement).unwrap();
    assert!(paiement.reglement.is_some());
    assert_eq!(
        paiement.donnees,
        json!({ "date": jour, "subtotals": [
            { "tax_percent": "10.00", "amount": "330.00", "currency_code": "EUR" },
            { "tax_percent": "20.00", "amount": "600.00", "currency_code": "EUR" },
        ] })
    );

    // Un avoir d'annulation : transactions en négatif.
    let av = crate::ventes::transferts::crediter(&mut conn, f.id, crate::ventes::NatureAvoir::Annulation).unwrap();
    let av = crate::ventes::tests::emettre(&mut conn, av.id).unwrap();
    let e = ereporting::elements(&conn, "sandbox", Portee::Document(av.id)).unwrap();
    let total: i64 = e.iter().map(|x| x.total_ht).sum();
    assert_eq!(total, -180_000);
    assert!(e.iter().all(|x| x.donnees["tax_exclusive_amount"].as_str().unwrap().starts_with('-')));

    // Période : la page prend tout ce qui est daté entre deux jours.
    let t = ereporting::tableau(&conn, "sandbox", &jour, &jour).unwrap();
    assert_eq!(t.elements.len(), 5, "{:?}", t.elements.iter().map(|x| &x.cle).collect::<Vec<_>>());

    // Option pour la TVA sur les débits : plus de paiement ; les services l'indiquent.
    conn.execute("UPDATE societe SET tva_sur_debits = 1", []).unwrap();
    let e = ereporting::elements(&conn, "sandbox", Portee::Document(f.id)).unwrap();
    assert!(e.iter().all(|x| !x.nature.paiement()));
    let tps1 = e.iter().find(|x| x.categorie.as_deref() == Some("TPS1")).unwrap();
    assert_eq!(tps1.donnees["tax_due_date_type_code"], "3");
}

#[test]
fn cheque_declare_a_sa_remise_transmis_une_fois_puis_regularise() {
    let mut conn = db::ouvrir_en_memoire();
    crate::ventes::tests::societe_complete(&conn);
    conn.execute("INSERT INTO banques (nom, iban, bic, par_defaut) VALUES ('Banque', 'FR7630006000011234567890189', 'AGRIFRPP', 1)", []).unwrap();
    let banque = conn.last_insert_rowid();
    let client = crate::ventes::tests::particulier(&mut conn, "Durand", None);
    let t20 = crate::ventes::tests::taux(&conn, 2000);
    let f = crate::ventes::repo::creer(
        &mut conn,
        crate::ventes::tests::facture(client, vec![SaisieLigne { unite: Some("h".into()), ..SaisieLigne::libre("Pose", 10_000, 500_000, t20) }]),
    )
    .unwrap();
    let f = crate::ventes::tests::emettre(&mut conn, f.id).unwrap();
    let cheque = encaisser(&mut conn, &f, "cheque");
    let paiement = |conn: &Connection| {
        ereporting::elements(conn, "sandbox", Portee::Document(f.id)).unwrap().into_iter().filter(|x| x.nature == NatureDeclaration::B2cPaiement).collect::<Vec<_>>()
    };
    let p = paiement(&conn);
    assert_eq!(p[0].etat, EtatDeclaration::EnAttente);
    assert!(p[0].motif.as_deref().unwrap().contains("remis en banque"));
    assert!(ereporting::a_envoyer(&conn, "sandbox", &[p[0].cle.clone()]).unwrap().is_empty(), "un chèque attend sa remise");

    let r = crate::reglements::remises::creer(&mut conn, SaisieRemise { date: aujourd_hui(), banque_id: Some(banque), remarque: None, cheques: vec![cheque] }).unwrap();
    crate::reglements::remises::valider(&mut conn, r.resume.id).unwrap();
    let p = paiement(&conn);
    assert_eq!((p[0].etat, p[0].total_ttc), (EtatDeclaration::ATransmettre, 60_000));

    // Transmis par la fausse plateforme : gardé, plus jamais renvoyé.
    let (base_url, capturees, handle) = demarrer_mock(vec![
        ReponseMock::json(200, json!({ "access_token": "tok", "expires_in": 3600 })),
        ReponseMock::json(200, json!({ "data": [{ "id": 55, "date": aujourd_hui(), "subtotals": [] }] })),
    ]);
    let points = PointsAccesSuperPdp::avec_base(base_url);
    let cache = CacheJeton::default();
    let envois = ereporting::a_envoyer(&conn, "sandbox", &[p[0].cle.clone()]).unwrap();
    assert_eq!(envois.len(), 1);
    let r = superpdp::declarer(&points, &cache, "cid", "csec", envois[0].nature, &envois[0].donnees).map_err(|e| e.to_string());
    assert_eq!(r.as_deref(), Ok("55"));
    let resultat = ereporting::enregistrer(&conn, "sandbox", &envois[0], &r).unwrap();
    assert!(resultat.ok);
    handle.join().unwrap();
    let requete = capturees.lock().unwrap()[1].clone();
    assert_eq!(requete.chemin, "/v1.beta/b2c_payments");
    let corps: serde_json::Value = serde_json::from_slice(&requete.corps).unwrap();
    assert_eq!(corps["data"][0]["subtotals"][0]["amount"], "600.00");
    assert_eq!(paiement(&conn)[0].etat, EtatDeclaration::Transmise);
    assert!(ereporting::a_envoyer(&conn, "sandbox", &[p[0].cle.clone()]).unwrap().is_empty(), "déjà transmis");
    assert!(ereporting::enregistrer(&conn, "sandbox", &envois[0], &Ok("56".into())).is_err(), "une seule transmission réussie");
    assert!(conn.execute("UPDATE declarations_pdp SET erreur = 'x'", []).is_err());
    assert_eq!(paiement(&conn)[0].etat, EtatDeclaration::Transmise);
    assert_eq!(ereporting::elements(&conn, "production", Portee::Document(f.id)).unwrap().iter().find(|x| x.nature == NatureDeclaration::B2cPaiement).unwrap().etat, EtatDeclaration::ATransmettre, "autre environnement");

    // Chèque rejeté après la déclaration : un paiement négatif à transmettre.
    crate::reglements::repo::rejeter(&mut conn, cheque, &aujourd_hui(), Some("Sans provision".into())).unwrap();
    let p = paiement(&conn);
    let regul = p.iter().find(|x| x.regularisation).unwrap();
    assert_eq!((regul.total_ttc, regul.etat, regul.cle.ends_with(":annulation")), (-60_000, EtatDeclaration::ATransmettre, true));
    assert_eq!(regul.donnees["subtotals"][0]["amount"], "-600.00");
}

#[test]
fn paiement_declare_puis_annule_regularise_le_jour_de_la_correction() {
    let mut conn = db::ouvrir_en_memoire();
    crate::ventes::tests::societe_complete(&conn);
    let client = crate::ventes::tests::particulier(&mut conn, "Durand", None);
    let t20 = crate::ventes::tests::taux(&conn, 2000);
    let jour = |n: i64| crate::relances::propositions::plus_jours(&aujourd_hui(), n);
    let f = crate::ventes::repo::creer(
        &mut conn,
        crate::ventes::tests::facture(client, vec![SaisieLigne { unite: Some("h".into()), ..SaisieLigne::libre("Pose", 10_000, 500_000, t20) }]),
    )
    .unwrap();
    let f = crate::ventes::emission::emettre(&mut conn, f.id, Some(jour(-10))).unwrap();
    let echeance = f.paiement.as_ref().unwrap().echeances[0].clone();
    let s = SaisieReglement {
        client_id: Some(client),
        date: jour(-5),
        moyen: "virement".into(),
        montant: echeance.montant,
        affectations: vec![SaisieAffectation { echeance_id: echeance.id, montant: echeance.montant }],
        ..Default::default()
    };
    let reglement = crate::reglements::repo::creer(&mut conn, s).unwrap().resume.id;
    let paiements = |conn: &Connection| {
        ereporting::elements(conn, "sandbox", Portee::Document(f.id)).unwrap().into_iter().filter(|x| x.nature == NatureDeclaration::B2cPaiement).collect::<Vec<_>>()
    };
    let p = paiements(&conn);
    assert_eq!((p.len(), p[0].date.clone()), (1, jour(-5)));
    let envoi = ereporting::a_envoyer(&conn, "sandbox", &[p[0].cle.clone()]).unwrap().remove(0);
    assert!(ereporting::enregistrer(&conn, "sandbox", &envoi, &Ok("77".into())).unwrap().ok);

    // Annulé (erreur de saisie) après sa déclaration : le paiement négatif est daté du jour de la
    // correction, pas de celui du règlement, et entre dans la période en cours.
    crate::reglements::repo::annuler(&mut conn, reglement, Some("Virement d'un autre client".into())).unwrap();
    let p = paiements(&conn);
    let regul = p.iter().find(|x| x.regularisation).unwrap();
    assert_eq!((regul.date.as_str(), regul.total_ttc, regul.etat), (aujourd_hui().as_str(), -60_000, EtatDeclaration::ATransmettre));
    let t = ereporting::tableau(&conn, "sandbox", &aujourd_hui(), &aujourd_hui()).unwrap();
    assert!(t.elements.iter().any(|x| x.cle == regul.cle));
    // Annulé avant toute déclaration : rien à déclarer.
    let g = crate::ventes::repo::creer(
        &mut conn,
        crate::ventes::tests::facture(client, vec![SaisieLigne { unite: Some("h".into()), ..SaisieLigne::libre("Pose", 10_000, 500_000, t20) }]),
    )
    .unwrap();
    let g = crate::ventes::tests::emettre(&mut conn, g.id).unwrap();
    let r = encaisser(&mut conn, &g, "virement");
    crate::reglements::repo::annuler(&mut conn, r, Some("Doublon".into())).unwrap();
    assert!(ereporting::elements(&conn, "sandbox", Portee::Document(g.id)).unwrap().iter().all(|x| x.nature != NatureDeclaration::B2cPaiement));
}

#[test]
fn encaissee_d_une_facture_a_une_entreprise() {
    let mut conn = db::ouvrir_en_memoire();
    crate::ventes::tests::societe_complete(&conn);
    let t20 = crate::ventes::tests::taux(&conn, 2000);
    let pose = || vec![SaisieLigne { unite: Some("h".into()), ..SaisieLigne::libre("Pose", 10_000, 500_000, t20) }];
    let client = crate::ventes::tests::entreprise(&mut conn, "Hôtel A", None);
    let f = crate::ventes::repo::creer(&mut conn, crate::ventes::tests::facture(client, pose())).unwrap();
    let f = crate::ventes::tests::emettre(&mut conn, f.id).unwrap();
    encaisser(&mut conn, &f, "virement");
    let encaissee = |conn: &Connection| {
        ereporting::elements(conn, "sandbox", Portee::Document(f.id)).unwrap().into_iter().find(|x| x.nature == NatureDeclaration::Encaissee).unwrap()
    };
    let e = encaissee(&conn);
    assert_eq!(e.etat, EtatDeclaration::EnAttente);
    assert!(e.motif.as_deref().unwrap().contains("Transmettez d'abord la facture"));

    // Facture transmise (identifiant 7001) : le statut 212, montant encaissé TTC par taux.
    transmise(&mut conn, f.id, 7001, &["fr:200", "fr:203"]);
    let e = encaissee(&conn);
    assert_eq!(e.etat, EtatDeclaration::ATransmettre);
    assert_eq!(
        e.donnees,
        json!({ "invoice_id": 7001, "status_code": "fr:212", "details": [{ "reported_data": [
            { "type_code": "MEN", "amount": "600.00", "value_percent": "20.00", "currency_code": "EUR", "date": aujourd_hui() },
        ] }] })
    );

    // Des biens seuls, ou l'autoliquidation : pas de paiement à déclarer.
    let biens = crate::ventes::repo::creer(&mut conn, crate::ventes::tests::facture(client, vec![SaisieLigne::libre("Escalier", 1_000, 10_000_000, t20)])).unwrap();
    let biens = crate::ventes::tests::emettre(&mut conn, biens.id).unwrap();
    encaisser(&mut conn, &biens, "virement");
    assert!(ereporting::elements(&conn, "sandbox", Portee::Document(biens.id)).unwrap().is_empty());
    let btp: i64 = conn.query_row("SELECT id FROM categories_comptables WHERE nom LIKE 'Sous-traitance BTP%'", [], |r| r.get(0)).unwrap();
    let sous_traitant = crate::ventes::tests::entreprise(&mut conn, "Bâtisseurs", Some(btp));
    let impose: i64 = conn.query_row("SELECT taux_tva_vente_id FROM categories_comptables WHERE id = ?1", [btp], |r| r.get(0)).unwrap();
    let ae = crate::ventes::repo::creer(
        &mut conn,
        crate::ventes::tests::facture(sous_traitant, vec![SaisieLigne { unite: Some("h".into()), ..SaisieLigne::libre("Pose", 10_000, 5_000_000, impose) }]),
    )
    .unwrap();
    let ae = crate::ventes::tests::emettre(&mut conn, ae.id).unwrap();
    encaisser(&mut conn, &ae, "virement");
    assert!(ereporting::elements(&conn, "sandbox", Portee::Document(ae.id)).unwrap().is_empty(), "autoliquidation");

    // Rejeté après le 212 : à régulariser, pas de statut négatif.
    let (base_url, _, handle) = demarrer_mock(vec![
        ReponseMock::json(200, json!({ "access_token": "tok", "expires_in": 3600 })),
        ReponseMock::json(200, json!({ "id": 9, "invoice_id": 7001, "status_code": "fr:212", "status_text": "Encaissée", "created_at": "2026-12-14T10:00:00Z" })),
    ]);
    let points = PointsAccesSuperPdp::avec_base(base_url);
    let cache = CacheJeton::default();
    let envoi = ereporting::a_envoyer(&conn, "sandbox", &[e.cle.clone()]).unwrap().remove(0);
    let r = superpdp::declarer(&points, &cache, "cid", "csec", envoi.nature, &envoi.donnees).map_err(|x| x.to_string());
    assert_eq!(r.as_deref(), Ok("9"));
    ereporting::enregistrer(&conn, "sandbox", &envoi, &r).unwrap();
    handle.join().unwrap();
    let reglement: i64 = conn.query_row("SELECT reglement_id FROM affectations WHERE id = ?1", [e.affectation_id.unwrap()], |r| r.get(0)).unwrap();
    crate::reglements::repo::rejeter(&mut conn, reglement, &aujourd_hui(), Some("Virement rappelé".into())).unwrap();
    let regul = ereporting::elements(&conn, "sandbox", Portee::Document(f.id)).unwrap().into_iter().find(|x| x.regularisation).unwrap();
    assert_eq!(regul.etat, EtatDeclaration::ARegulariser);
    assert!(regul.motif.as_deref().unwrap().contains("ne se retire pas"));
    assert!(ereporting::a_envoyer(&conn, "sandbox", &[regul.cle.clone()]).unwrap().is_empty());
}

#[test]
fn facture_internationale_et_regime_a_la_plateforme() {
    let mut conn = db::ouvrir_en_memoire();
    crate::ventes::tests::societe_complete(&conn);
    let ue: i64 = conn.query_row("SELECT id FROM categories_comptables WHERE nom LIKE 'Union européenne%'", [], |r| r.get(0)).unwrap();
    let client = crate::clients::repo::creer(
        &mut conn,
        SaisieClient {
            type_client: TypeClient::Entreprise,
            raison_sociale: Some("Menuiserie de Bruxelles".into()),
            tva_intracom: Some("BE0123456749".into()),
            adresse: Some(crate::tiers::adresses::Adresse { ligne1: Some("Rue Neuve 1".into()), code_postal: Some("1000".into()), ville: Some("Bruxelles".into()), pays: Some("Belgique".into()), ..Default::default() }),
            categorie_comptable_id: Some(ue),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let impose: i64 = conn.query_row("SELECT taux_tva_vente_id FROM categories_comptables WHERE id = ?1", [ue], |r| r.get(0)).unwrap();
    let f = crate::ventes::repo::creer(&mut conn, crate::ventes::tests::facture(client, vec![SaisieLigne::libre("Escalier", 1_000, 100_000_000, impose)])).unwrap();
    let f = crate::ventes::tests::emettre(&mut conn, f.id).unwrap();
    let e = ereporting::elements(&conn, "sandbox", Portee::Document(f.id)).unwrap();
    assert_eq!(e.len(), 1);
    let d = &e[0].donnees;
    assert_eq!((e[0].nature, e[0].periode.is_none()), (NatureDeclaration::B2bintFacture, true), "sans régime : pas de période");
    assert_eq!((d["direction"].as_str(), d["type_code"].as_str(), d["number"].as_str()), (Some("out"), Some("380"), f.numero.as_deref()));
    assert_eq!((d["buyer"]["country"].as_str(), d["buyer"]["tax_registration_id"].as_str()), (Some("BE"), Some("BE0123456749")));
    assert_eq!((d["seller"]["country"].as_str(), d["seller"]["company_id"].as_str()), (Some("FR"), Some("732829320")));
    assert_eq!(d["tax_subtotals"][0]["tax_category"]["code"], "K");
    assert_eq!(d["business_process"]["type_id"], "urn.cpro.gouv.fr:1p0:ereporting");
    assert_eq!(d["tax_due_date_type_code"], "35", "des biens : à la livraison");
    assert!(d.to_string().find("null").is_none(), "pas de valeur nulle : {d}");

    // Régime transmis à la plateforme.
    let (base_url, capturees, handle) = demarrer_mock(vec![
        ReponseMock::json(200, json!({ "access_token": "tok", "expires_in": 3600 })),
        ReponseMock::json(200, json!({ "vat_regime": "monthly", "has_vat_on_debits": false })),
    ]);
    let points = PointsAccesSuperPdp::avec_base(base_url);
    superpdp::appliquer_regime(&points, &CacheJeton::default(), "cid", "csec", Regime::ReelMensuel.superpdp(), false).unwrap();
    handle.join().unwrap();
    let requete = capturees.lock().unwrap()[1].clone();
    assert_eq!((requete.methode.as_str(), requete.chemin.as_str()), ("PATCH", "/v1.beta/companies"));
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&requete.corps).unwrap(), json!({ "vat_regime": "monthly", "has_vat_on_debits": false }));
}

// ---------------------------------------------------------------------------
// Factures reçues des fournisseurs (7E)
// ---------------------------------------------------------------------------

use super::reception::{self, ActionRecue, EtatRecue, Reponse, SaisieReponse};
use crate::achats::model::{SaisieAchat, SaisieAffectationFournisseur, SaisieLigneAchat, SaisiePaiement};
use crate::achats::{ActionAchat, EtatAchat, TypeAchat};
use crate::commun::calcul::TypeLigne;
use crate::fournisseurs::model::SaisieFournisseur;
use crate::tiers::adresses::Adresse;

fn reponse_brute(type_contenu: &str, corps: &str) -> ReponseMock {
    ReponseMock { statut: 200, headers: vec![("Content-Type".into(), type_contenu.into())], corps: corps.into() }
}

fn evenement_brut(id: i64, facture: i64, code: &str, texte: &str) -> serde_json::Value {
    json!({ "id": id, "invoice_id": facture, "status_code": code, "status_text": texte, "created_at": "2026-12-14T10:00:00Z" })
}

fn ligne_recue(quantite: &str, prix: &str, montant: &str, nom: &str, reference: Option<&str>) -> serde_json::Value {
    json!({
        "invoiced_quantity": quantite,
        "net_amount": montant,
        "price_details": { "item_net_price": prix },
        "item_information": { "name": nom, "seller_identifier": reference },
        "vat_information": { "invoiced_item_vat_category_code": "S", "invoiced_item_vat_rate": "20.00" },
    })
}

/// Comme la commande Tauri, sans verrou : liste, fichiers des nouvelles, import, curseur.
fn synchroniser_recues(conn: &mut Connection, points: &PointsAccesSuperPdp, cache: &CacheJeton) -> reception::ReceptionPdp {
    let curseur = reception::curseur(conn, "cid", "sandbox").unwrap();
    let (factures, dernier) = superpdp::factures_recues(points, cache, "cid", "secret", curseur).unwrap();
    let ids: Vec<i64> = factures.iter().map(|f| f.id).collect();
    let connues = reception::connues(conn, "sandbox", &ids).unwrap();
    let a_importer = reception::telecharger_fichiers(points, cache, "cid", "secret", factures, &connues).unwrap();
    let r = reception::importer(conn, "sandbox", a_importer).unwrap();
    if let Some(d) = dernier.filter(|d| Some(*d) != curseur) {
        reception::memoriser_curseur(conn, "cid", "sandbox", d).unwrap();
    }
    r
}

fn reponse(r: Reponse, motif: Option<&str>, commentaire: Option<&str>) -> SaisieReponse {
    SaisieReponse { reponse: r, motif: motif.map(str::to_string), commentaire: commentaire.map(str::to_string) }
}

#[test]
fn factures_recues_synchronisees_reconnues_enregistrees_et_repondues() {
    let mut conn = db::ouvrir_en_memoire();
    crate::ventes::tests::societe_complete(&conn);
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let t20 = crate::ventes::tests::taux(&conn, 2000);
    let scierie = crate::fournisseurs::repo::creer(
        &mut conn,
        SaisieFournisseur { raison_sociale: Some("Scierie du Jura".into()), siret: Some("85332291500010".into()), ..Default::default() },
    )
    .unwrap()
    .id;
    // Notre commande, que la facture du fournisseur cite.
    let parquet: i64 = conn.query_row("SELECT id FROM articles WHERE code = 'PAR-CHE-14'", [], |r| r.get(0)).unwrap();
    let lignes = vec![
        SaisieLigneAchat {
            type_ligne: TypeLigne::Article,
            article_id: Some(parquet),
            code: Some("SC-PAR14".into()),
            nature: Some("fourniture".into()),
            ..SaisieLigneAchat::libre("Parquet chêne 14 mm", 10_000, 420_000, t20)
        },
        SaisieLigneAchat::libre("Pose par le fournisseur", 2_000, 450_000, t20),
    ];
    let cf = crate::achats::repo::creer(
        &mut conn,
        SaisieAchat { type_document: TypeAchat::CommandeFournisseur, fournisseur_id: Some(scierie), date: aujourd_hui(), lignes, ..Default::default() },
    )
    .unwrap();
    let cf = crate::achats::repo::changer_etat(&mut conn, cf.id, ActionAchat::MarquerEnvoyee, None).unwrap();
    let numero_cf = cf.numero.clone().unwrap();

    let facture_scierie = json!({
        "id": 9001, "direction": "in", "processing_rule": "B2B",
        "en_invoice": {
            "number": "SJ-2026-118", "issue_date": "2026-12-01", "type_code": 380, "currency_code": "EUR",
            "payment_due_date": "2026-12-31", "purchase_order_reference": numero_cf,
            "seller": { "name": "Scierie du Jura", "legal_registration_identifier": { "value": "853322915", "scheme": "0002" } },
            "totals": { "total_without_vat": "510.00", "total_vat_amount": { "value": "102.00", "currency_code": "EUR" }, "total_with_vat": "612.00", "amount_due_for_payment": "612.00" },
            "vat_break_down": [{ "vat_category_code": "S", "vat_category_rate": "20.00", "vat_category_taxable_amount": "510.00", "vat_category_tax_amount": "102.00" }],
            "lines": [
                ligne_recue("10", "42.00", "420.00", "Parquet chêne 14 mm", Some("SC-PAR14")),
                ligne_recue("2", "45.00", "90.00", "Pose par le fournisseur", None),
            ],
        },
        "events": [evenement_brut(501, 9001, "fr:200", "Déposée"), evenement_brut(502, 9001, "fr:203", "Mise à disposition")],
    });
    let facture_inconnue = json!({
        "id": 9002, "direction": "in",
        "en_invoice": {
            "number": "QM-77", "issue_date": "2026-12-05", "type_code": "380",
            "seller": {
                "name": "Quincaillerie Martin",
                "legal_registration_identifier": { "value": "512345679", "scheme": "0002" },
                "identifiers": [{ "value": "51234567910008", "scheme": "0009" }],
                "vat_identifier": "FR75512345679",
                "postal_address": { "address_line1": "4 rue des Forges", "post_code": "39000", "city": "Lons-le-Saunier", "country_code": "FR" },
            },
            "totals": { "total_without_vat": "150.00", "total_vat_amount": { "value": "25.00" }, "total_with_vat": "175.00" },
            "vat_break_down": [
                { "vat_category_code": "S", "vat_category_rate": "20.00", "vat_category_taxable_amount": "100.00", "vat_category_tax_amount": "20.00" },
                { "vat_category_code": "S", "vat_category_rate": "10.00", "vat_category_taxable_amount": "50.00", "vat_category_tax_amount": "5.00" },
            ],
            "payment_instructions": { "credit_transfers": [{ "payment_account_identifier": { "value": "FR76 3000 6000 0112 3456 7890 189", "scheme": "IBAN" } }] },
        },
        "events": [evenement_brut(511, 9002, "fr:200", "Déposée")],
    });
    let doublon = json!({
        "id": 9003, "direction": "in",
        "en_invoice": {
            "number": "SJ-2026-118", "issue_date": "2026-12-02", "type_code": 380,
            "seller": { "name": "Scierie du Jura", "vat_identifier": "FR04853322915" },
            "totals": { "total_without_vat": "510.00", "total_vat_amount": "102.00", "total_with_vat": "612.00" },
        },
        "events": [],
    });
    let (url, capturees, handle) = demarrer_mock(vec![
        ReponseMock::json(200, json!({ "access_token": "jeton", "expires_in": 3600 })),
        ReponseMock::json(200, json!({ "data": [facture_scierie, facture_inconnue, doublon], "has_after": false })),
        reponse_brute("application/xml", "<?xml version=\"1.0\"?><rsm:CrossIndustryInvoice/>"),
        reponse_brute("application/pdf", "%PDF-1.7 rendu lisible"),
        reponse_brute("application/pdf", "%PDF-1.7 factur-x QM-77"),
        reponse_brute("application/pdf", "%PDF-1.7 factur-x doublon"),
        ReponseMock::json(200, json!({ "data": [], "has_after": false })),
        ReponseMock::json(200, json!({ "id": 701, "invoice_id": 9003, "status_code": "fr:210", "status_text": "Refusée", "created_at": "2026-12-14T11:00:00Z",
                                        "details": [{ "reason": "DOUBLON", "notes": [{ "contents": [{ "content": "Déjà reçue sous SJ-2026-118." }] }] }] })),
        ReponseMock::json(200, evenement_brut(702, 9001, "fr:205", "Approuvée")),
    ]);
    let points = PointsAccesSuperPdp::avec_base(url);
    let cache = CacheJeton::default();

    // Synchronisation : trois factures, leurs données, leurs fichiers, leurs événements.
    let r = synchroniser_recues(&mut conn, &points, &cache);
    assert_eq!((r.nouvelles, r.mises_a_jour), (3, 0));
    assert_eq!(reception::curseur(&conn, "cid", "sandbox").unwrap(), Some(9003));
    assert_eq!(reception::curseur(&conn, "autre", "sandbox").unwrap(), None, "un autre compte relit tout");
    let r = synchroniser_recues(&mut conn, &points, &cache);
    assert_eq!((r.nouvelles, r.mises_a_jour), (0, 0));
    {
        let req = capturees.lock().unwrap();
        assert!(req[1].chemin.starts_with("/v1.beta/invoices?direction=in&order=asc"), "{}", req[1].chemin);
        assert!(req[1].chemin.contains("expand%5B%5D=en_invoice.lines") && req[1].chemin.contains("expand%5B%5D=events"));
        assert!(!req[1].chemin.contains("starting_after_id"));
        assert_eq!(req[1].authorization.as_deref(), Some("Bearer jeton"));
        assert_eq!(req[2].chemin, "/v1.beta/invoices/9001?format=original");
        assert_eq!(req[3].chemin, "/v1.beta/invoices/9001?format=factur-x");
        assert_eq!(req[4].chemin, "/v1.beta/invoices/9002?format=original", "un Factur-X se lit tel quel");
        assert!(req[6].chemin.contains("starting_after_id=9003"));
    }
    let liste = reception::lister(&conn, "sandbox").unwrap();
    assert_eq!(liste.len(), 3);
    assert!(reception::lister(&conn, "production").unwrap().is_empty());
    let id = |numero: &str, date: &str| liste.iter().find(|f| f.numero == numero && f.date_emission == date).unwrap().id;
    let (scierie_recue, inconnue, doublon) = (id("SJ-2026-118", "2026-12-01"), id("QM-77", "2026-12-05"), id("SJ-2026-118", "2026-12-02"));
    assert_eq!(reception::a_traiter(&conn, "sandbox").unwrap(), 3);

    // Fournisseur reconnu par son SIREN (SIRET, ou TVA) ; commande citée retrouvée ; PDF lisible.
    let f = reception::lire(&conn, scierie_recue, "sandbox").unwrap();
    assert_eq!((f.resume.fournisseur_id, f.resume.total_ttc, f.resume.etat), (Some(scierie), 61_200, EtatRecue::ATraiter));
    assert_eq!(f.commande_numero.as_deref(), Some(numero_cf.as_str()));
    assert_eq!((f.lignes.len(), f.lignes[0].quantite, f.lignes[0].prix_unitaire, f.lignes[0].total_ht), (2, 10_000, Some(420_000), 42_000));
    assert_eq!(f.fichiers.iter().map(|x| (x.format.as_str(), x.mime.as_str())).collect::<Vec<_>>(), [("original", "application/xml"), ("lisible", "application/pdf")]);
    assert_eq!(f.pdf_id, f.fichiers.iter().find(|x| x.format == "lisible").map(|x| x.id));
    assert_eq!(f.evenements.len(), 2);
    assert_eq!(f.actions, [ActionRecue::Enregistrer, ActionRecue::Approuver, ActionRecue::MettreEnLitige, ActionRecue::Refuser]);
    assert_eq!(reception::lire(&conn, doublon, "sandbox").unwrap().resume.fournisseur_id, Some(scierie), "reconnu par son numéro de TVA");
    assert!(reception::lire(&conn, scierie_recue, "production").unwrap().actions == [ActionRecue::Enregistrer], "pas de réponse depuis un autre environnement");
    assert!(conn.execute("DELETE FROM factures_recues_pdp WHERE id = ?1", [scierie_recue]).is_err(), "une facture reçue se garde");
    assert!(conn.execute("UPDATE factures_recues_pdp SET total_ttc = 1 WHERE id = ?1", [scierie_recue]).is_err(), "et ne change pas");

    // Fournisseur inconnu : sa fiche préremplie, puis la facture s'y rattache.
    let f = reception::lire(&conn, inconnue, "sandbox").unwrap();
    assert_eq!(f.resume.fournisseur_id, None);
    assert_eq!(f.actions[0], ActionRecue::CreerFournisseur);
    assert!(reception::enregistrer_facture_achat(&mut conn, inconnue).is_err(), "fournisseur à créer d'abord");
    let p = reception::fournisseur_propose(&conn, inconnue).unwrap();
    assert_eq!((p.raison_sociale.as_str(), p.siret.as_deref(), p.tva_intracom.as_deref()), ("Quincaillerie Martin", Some("51234567910008"), Some("FR75512345679")));
    assert_eq!((p.iban.as_deref(), p.adresse.ville.as_deref(), p.adresse.pays.as_str()), (Some("FR7630006000011234567890189"), Some("Lons-le-Saunier"), "FR"));
    let martin = crate::fournisseurs::repo::creer(
        &mut conn,
        SaisieFournisseur {
            raison_sociale: Some(p.raison_sociale.clone()),
            siret: p.siret.clone(),
            tva_intracom: p.tva_intracom.clone(),
            iban: p.iban.clone(),
            adresse: Some(Adresse { ligne1: p.adresse.ligne1.clone(), code_postal: p.adresse.code_postal.clone(), ville: p.adresse.ville.clone(), ..Default::default() }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    reception::lier_fournisseur(&mut conn, inconnue, martin).unwrap();
    assert_eq!(reception::lire(&conn, inconnue, "sandbox").unwrap().resume.fournisseur_id, Some(martin));

    // Sans lignes : saisie rapide d'après le récapitulatif de TVA, totaux identiques, fichier joint.
    let ff = reception::enregistrer_facture_achat(&mut conn, inconnue).unwrap();
    assert_eq!((ff.type_document, ff.etat, ff.numero_fournisseur.as_deref(), ff.date.as_str()), (TypeAchat::FactureFournisseur, EtatAchat::Brouillon, Some("QM-77"), "2026-12-05"));
    assert_eq!((ff.total_ht, ff.total_tva, ff.lignes.len()), (15_000, 2_500, 2));
    assert!(ff.lignes.iter().all(|l| l.montant.is_some()));
    assert_eq!(ff.fichiers.iter().map(|x| x.origine.as_str()).collect::<Vec<_>>(), ["original_pdp"]);
    assert!(reception::enregistrer_facture_achat(&mut conn, inconnue).is_err(), "déjà reprise");
    // Le brouillon supprimé, la facture reçue est de nouveau à traiter.
    crate::achats::repo::supprimer(&mut conn, ff.id).unwrap();
    assert_eq!(reception::lire(&conn, inconnue, "sandbox").unwrap().resume.document_achat_id, None);

    // Avec lignes : rapprochées de la commande (référence, désignation), fichiers copiés, liens.
    let ff = reception::enregistrer_facture_achat(&mut conn, scierie_recue).unwrap();
    assert_eq!((ff.total_ht, ff.total_tva, ff.date_echeance.as_deref()), (51_000, 10_200, Some("2026-12-31")));
    let pilotes: Vec<i64> = cf.lignes.iter().map(|l| l.id).collect();
    assert_eq!(ff.lignes.iter().map(|l| l.ligne_pilote_id).collect::<Vec<_>>(), pilotes.iter().map(|p| Some(*p)).collect::<Vec<_>>());
    assert_eq!((ff.lignes[0].type_ligne, ff.lignes[0].article_id, ff.lignes[0].prix_unitaire), (TypeLigne::Article, Some(parquet), 420_000));
    let mut origines: Vec<&str> = ff.fichiers.iter().map(|x| x.origine.as_str()).collect();
    origines.sort_unstable();
    assert_eq!(origines, ["lisible_pdp", "original_pdp"]);
    assert!(ff.liens.iter().any(|l| l.type_document == TypeAchat::CommandeFournisseur && l.id == cf.id));
    let ff = crate::achats::factures::enregistrer(&mut conn, ff.id).unwrap();
    assert_eq!(ff.etat, EtatAchat::Enregistree);
    let f = reception::lire(&conn, scierie_recue, "sandbox").unwrap();
    assert_eq!((f.resume.etat, f.resume.document_numero.clone()), (EtatRecue::Enregistree, ff.numero.clone()));
    assert_eq!(f.actions, [ActionRecue::Approuver, ActionRecue::MettreEnLitige], "enregistrée : plus de refus");
    assert_eq!(reception::a_traiter(&conn, "sandbox").unwrap(), 2);

    // Refus : motif de la liste et commentaire obligatoires ; définitif.
    let refus = |m: Option<&str>, c: Option<&str>| reponse(Reponse::Refusee, m, c);
    assert!(reception::preparer_reponse(&conn, doublon, "sandbox", &refus(None, Some("x"))).is_err(), "motif obligatoire");
    assert!(reception::preparer_reponse(&conn, doublon, "sandbox", &refus(Some("PAS_UN_MOTIF"), Some("x"))).is_err());
    assert!(reception::preparer_reponse(&conn, doublon, "sandbox", &refus(Some("DOUBLON"), Some("  "))).is_err(), "commentaire obligatoire");
    assert!(reception::preparer_reponse(&conn, scierie_recue, "sandbox", &refus(Some("DOUBLON"), Some("x"))).is_err(), "déjà enregistrée");
    let saisie = refus(Some("DOUBLON"), Some("Déjà reçue sous SJ-2026-118."));
    let (identifiant, corps) = reception::preparer_reponse(&conn, doublon, "sandbox", &saisie).unwrap();
    assert_eq!(identifiant, "9003");
    assert_eq!(
        corps,
        json!({ "invoice_id": 9003, "status_code": "fr:210", "details": [{ "reason": "DOUBLON", "notes": [{ "contents": [{ "content": "Déjà reçue sous SJ-2026-118." }] }] }] })
    );
    let e = superpdp::creer_evenement(&points, &cache, "cid", "secret", &corps).unwrap();
    assert_eq!((e.code.as_str(), e.motif.as_deref(), e.notes.clone()), ("fr:210", Some("DOUBLON"), vec!["Déjà reçue sous SJ-2026-118.".to_string()]));
    reception::memoriser_reponse(&mut conn, doublon, &saisie, e).unwrap();
    let d = reception::lire(&conn, doublon, "sandbox").unwrap();
    assert_eq!((d.resume.etat, d.actions.len()), (EtatRecue::Refusee, 0));
    assert!(reception::enregistrer_facture_achat(&mut conn, doublon).is_err(), "refusée : ne s'enregistre pas");

    // Approbation ; la facture d'achat ne se rouvre plus.
    let (_, corps) = reception::preparer_reponse(&conn, scierie_recue, "sandbox", &reponse(Reponse::Approuvee, None, None)).unwrap();
    assert_eq!(corps, json!({ "invoice_id": 9001, "status_code": "fr:205" }));
    let e = superpdp::creer_evenement(&points, &cache, "cid", "secret", &corps).unwrap();
    reception::memoriser_reponse(&mut conn, scierie_recue, &reponse(Reponse::Approuvee, None, None), e).unwrap();
    assert_eq!(reception::lire(&conn, scierie_recue, "sandbox").unwrap().resume.etat, EtatRecue::Approuvee);
    assert_eq!(crate::achats::repo::lire(&conn, ff.id).unwrap().actions, [ActionAchat::CreerAvoir], "répondue : ne se rouvre plus");
    {
        let req = capturees.lock().unwrap();
        assert_eq!((req[7].methode.as_str(), req[7].chemin.as_str()), ("POST", "/v1.beta/invoice_events"));
        assert_eq!(req.len(), 9);
    }
    handle.join().unwrap();

    // « Paiement transmis » une fois la facture entièrement payée : montant payé par taux (MEN).
    let pt = reponse(Reponse::PaiementTransmis, None, None);
    assert!(reception::preparer_reponse(&conn, scierie_recue, "sandbox", &pt).is_err(), "pas encore payée");
    let echeance: i64 = conn.query_row("SELECT id FROM echeances_fournisseurs WHERE document_id = ?1", [ff.id], |r| r.get(0)).unwrap();
    crate::achats::paiements::payer(
        &mut conn,
        SaisiePaiement {
            fournisseur_id: Some(scierie),
            date: aujourd_hui(),
            moyen: "cheque".into(),
            montant: 61_200,
            reference: Some("0004567".into()),
            affectations: vec![SaisieAffectationFournisseur { echeance_id: echeance, montant: 61_200 }],
            ..Default::default()
        },
    )
    .unwrap();
    let f = reception::lire(&conn, scierie_recue, "sandbox").unwrap();
    assert!(f.payee && f.actions.contains(&ActionRecue::PaiementTransmis));
    let (_, corps) = reception::preparer_reponse(&conn, scierie_recue, "sandbox", &pt).unwrap();
    assert_eq!(
        corps,
        json!({ "invoice_id": 9001, "status_code": "fr:211",
                "details": [{ "reported_data": [{ "type_code": "MEN", "amount": "612.00", "value_percent": "20.00", "currency_code": "EUR" }] }] })
    );

    // Les événements du compte (curseur partagé, 12B) vont aussi aux factures reçues ; une facture
    // inconnue est signalée pour relire les factures reçues.
    let applique = suivi::appliquer_evenements(&mut conn, "sandbox", vec![(9002, ev_pdp(801, "fr:204")), (424242, ev_pdp(802, "fr:200"))]).unwrap();
    assert_eq!(applique.inconnues, ["424242"]);
    let f = reception::lire(&conn, inconnue, "sandbox").unwrap();
    assert_eq!(f.evenements.iter().map(|e| e.id).collect::<Vec<_>>(), [511, 801]);
    assert_eq!(f.resume.statut.as_deref(), Some("Prise en charge"));
    let applique = suivi::appliquer_evenements(&mut conn, "sandbox", vec![(9002, ev_pdp(801, "fr:204"))]).unwrap();
    assert!(applique.inconnues.is_empty());
    assert_eq!(reception::lire(&conn, inconnue, "sandbox").unwrap().evenements.len(), 2, "déjà connu");
}

#[test]
fn etat_des_factures_recues() {
    let ev = |codes: &[&str]| codes.iter().enumerate().map(|(i, c)| ev_pdp(i as i64, c)).collect::<Vec<_>>();
    assert_eq!(reception::etat(&ev(&["fr:200"]), false), EtatRecue::ATraiter);
    assert_eq!(reception::etat(&ev(&["fr:200"]), true), EtatRecue::Enregistree);
    assert_eq!(reception::etat(&ev(&["fr:207", "fr:205"]), false), EtatRecue::Approuvee);
    assert_eq!(reception::etat(&ev(&["fr:205", "fr:208"]), true), EtatRecue::EnLitige);
    assert_eq!(reception::etat(&ev(&["fr:205", "fr:211"]), true), EtatRecue::PaiementTransmis);
    assert_eq!(reception::etat(&ev(&["fr:207", "fr:210"]), false), EtatRecue::Refusee);
}

/// Facture fournisseur en saisie rapide enregistrée (`compte` : nature de l'achat).
fn achat_enregistre(conn: &mut Connection, fournisseur: i64, numero: &str, ht: i64, compte: &str) -> crate::achats::model::DocumentAchat {
    let t20 = crate::ventes::tests::taux(conn, 2000);
    let s = SaisieAchat {
        type_document: TypeAchat::FactureFournisseur,
        fournisseur_id: Some(fournisseur),
        date: aujourd_hui(),
        numero_fournisseur: Some(numero.into()),
        lignes: vec![SaisieLigneAchat { montant: Some(ht), compte_achat: Some(compte.into()), ..SaisieLigneAchat::libre("Achat", 0, 0, t20) }],
        ..Default::default()
    };
    let d = crate::achats::repo::creer(conn, s).unwrap();
    crate::achats::factures::enregistrer(conn, d.id).unwrap()
}

#[test]
fn achats_a_l_etranger_en_ereporting() {
    let mut conn = db::ouvrir_en_memoire();
    crate::ventes::tests::societe_complete(&conn);
    ereporting::enregistrer_regime(&conn, Regime::ReelMensuel).unwrap();
    let etranger = |conn: &mut Connection, nom: &str, tva: &str, pays: &str, categorie: Option<i64>| {
        crate::fournisseurs::repo::creer(
            conn,
            SaisieFournisseur {
                raison_sociale: Some(nom.into()),
                tva_intracom: Some(tva.into()),
                categorie_comptable_id: categorie,
                adresse: Some(Adresse { ligne1: Some("1 Hauptstraße".into()), code_postal: Some("10115".into()), ville: Some("Berlin".into()), pays: Some(pays.into()), ..Default::default() }),
                ..Default::default()
            },
        )
        .unwrap()
        .id
    };
    let ue: i64 = conn.query_row("SELECT id FROM categories_comptables WHERE categorie_tva = 'K'", [], |r| r.get(0)).unwrap();
    // Un éditeur de logiciels allemand qui facture la TVA française ; un fournisseur de bois de l'UE.
    let logiciel = etranger(&mut conn, "Software GmbH", "DE136695976", "Allemagne", None);
    let bois = etranger(&mut conn, "Holz AG", "DE811569869", "Allemagne", Some(ue));
    let francais = crate::fournisseurs::repo::creer(&mut conn, SaisieFournisseur { raison_sociale: Some("Quincaillerie".into()), ..Default::default() }).unwrap().id;
    let services = achat_enregistre(&mut conn, logiciel, "INV-2026-9", 100_000, "604");
    let marchandises = achat_enregistre(&mut conn, bois, "R-55", 200_000, "601");
    let _local = achat_enregistre(&mut conn, francais, "Q-1", 5_000, "601");
    let jour = aujourd_hui();

    let elements = ereporting::elements(&conn, "sandbox", Portee::Periode(&jour, &jour)).unwrap();
    let achats: Vec<_> = elements.iter().filter(|e| e.achat).collect();
    assert_eq!(achats.len(), 2, "le fournisseur français n'est pas déclaré : {achats:#?}");
    let f = achats.iter().find(|e| e.document_id == services.id).unwrap();
    assert_eq!((f.nature, f.circuit, f.cle.clone()), (NatureDeclaration::B2bintFactureAchat, Circuit::International, format!("b2bint_facture_achat:{}", services.id)));
    assert_eq!((f.total_ht, f.total_tva, f.etat), (100_000, 20_000, EtatDeclaration::ATransmettre));
    let d = &f.donnees;
    assert_eq!((d["direction"].as_str(), d["number"].as_str(), d["type_code"].as_str()), (Some("in"), Some("INV-2026-9"), Some("380")));
    assert_eq!((d["seller"]["country"].as_str(), d["seller"]["tax_registration_id"].as_str()), (Some("DE"), Some("DE136695976")));
    assert_eq!((d["buyer"]["company_id"].as_str(), d["buyer"]["tax_registration_id"].as_str()), (Some("732829320"), Some("FR44732829320")));
    assert_eq!((d["business_process"]["id"].as_str(), d["tax_due_date_type_code"].as_str()), (Some("S1"), Some("432")));
    assert_eq!(d["tax_subtotals"][0]["tax_category"], json!({ "code": "S", "percent": "20.00" }));
    let b = achats.iter().find(|e| e.document_id == marchandises.id).unwrap();
    assert_eq!((b.donnees["business_process"]["id"].as_str(), b.donnees["tax_subtotals"][0]["tax_category"]["code"].as_str()), (Some("B1"), Some("K")));

    // Paiements : la part des services taxés en France seulement (rien pour les biens de l'UE).
    let payer = |conn: &mut Connection, fournisseur: i64, doc: i64, montant: i64| {
        let echeance: i64 = conn.query_row("SELECT id FROM echeances_fournisseurs WHERE document_id = ?1", [doc], |r| r.get(0)).unwrap();
        crate::achats::paiements::payer(
            conn,
            SaisiePaiement {
                fournisseur_id: Some(fournisseur),
                date: aujourd_hui(),
                moyen: "cheque".into(),
                montant,
                reference: Some("1".into()),
                affectations: vec![SaisieAffectationFournisseur { echeance_id: echeance, montant }],
                ..Default::default()
            },
        )
        .unwrap()
        .paiement
        .unwrap()
    };
    let p = payer(&mut conn, logiciel, services.id, 60_000);
    payer(&mut conn, bois, marchandises.id, 240_000);
    let elements = ereporting::elements(&conn, "sandbox", Portee::Periode(&jour, &jour)).unwrap();
    let paiements: Vec<_> = elements.iter().filter(|e| e.nature == NatureDeclaration::B2bintPaiementAchat).collect();
    assert_eq!(paiements.len(), 1);
    let pa = paiements[0];
    assert_eq!((pa.total_ht, pa.total_tva, pa.total_ttc, pa.reglement.as_deref()), (50_000, 10_000, 60_000, Some(p.resume.numero.as_str())));
    assert_eq!(
        pa.donnees,
        json!({ "invoice_number": "INV-2026-9", "issue_date": jour, "payment_date": jour, "role_code": "BY",
                "subtotals": [{ "tax_percent": "20.00", "amount": "600.00", "currency_code": "EUR" }] })
    );

    // Transmis : gardé avec le document d'achat ; la facture ne se rouvre plus, le paiement ne se supprime plus.
    let cles = vec![f.cle.clone(), pa.cle.clone()];
    let envois = ereporting::a_envoyer(&conn, "sandbox", &cles).unwrap();
    assert_eq!(envois.len(), 2);
    for e in &envois {
        ereporting::enregistrer(&conn, "sandbox", e, &Ok("88".into())).unwrap();
    }
    let (doc_vente, doc_achat, affectation): (Option<i64>, Option<i64>, Option<i64>) = conn
        .query_row("SELECT document_id, document_achat_id, affectation_fournisseur_id FROM declarations_pdp WHERE nature = 'b2bint_paiement_achat'", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .unwrap();
    assert_eq!((doc_vente, doc_achat, affectation), (None, Some(services.id), pa.affectation_id));
    assert!(ereporting::a_envoyer(&conn, "sandbox", &cles).unwrap().is_empty(), "déjà transmis");
    assert!(ereporting::achat_declare(&conn, services.id).unwrap());
    assert!(crate::achats::paiements::supprimer(&mut conn, p.resume.id).is_err(), "paiement déclaré");
    assert!(!crate::achats::repo::lire(&conn, marchandises.id).unwrap().actions.contains(&ActionAchat::Rouvrir));
    let elements = ereporting::elements(&conn, "sandbox", Portee::DocumentAchat(services.id)).unwrap();
    assert!(elements.iter().all(|e| e.etat == EtatDeclaration::Transmise && e.achat));

    // TVA sur les débits : pas de paiement à déclarer.
    conn.execute("UPDATE societe SET tva_sur_debits = 1", []).unwrap();
    let elements = ereporting::elements(&conn, "sandbox", Portee::Periode(&jour, &jour)).unwrap();
    assert!(elements.iter().all(|e| e.nature != NatureDeclaration::B2bintPaiementAchat || e.etat == EtatDeclaration::Transmise));
}
