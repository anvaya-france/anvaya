use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::thread;

use super::contexte;
use super::gemini::{construire_corps, discuter, parser_reponse_modele, tester_connexion};
use super::model::{ContexteBase, ElementEcran, EtatEcran, MessageClippy, ParametresClippySaisie, RequeteClippy};
use super::parametres;
use crate::db;
use crate::email::coffre;

fn serveur_mock(statut: u16, corps: String) -> (String, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local");
    let port = listener.local_addr().unwrap().port();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
        let mut data = Vec::new();
        let mut buf = [0u8; 4096];
        let mut expected_total: Option<usize> = None;
        loop {
            match stream.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    data.extend_from_slice(&buf[..n]);
                    if expected_total.is_none() {
                        if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                            let head = String::from_utf8_lossy(&data[..pos]).to_lowercase();
                            let cl = head
                                .lines()
                                .find_map(|l| l.strip_prefix("content-length:"))
                                .and_then(|v| v.trim().parse::<usize>().ok())
                                .unwrap_or(0);
                            expected_total = Some(pos + 4 + cl);
                        }
                    }
                    if let Some(total) = expected_total {
                        if data.len() >= total {
                            break;
                        }
                    }
                }
            }
        }
        let requete = String::from_utf8_lossy(&data).to_string();
        let raison = match statut {
            200 => "OK",
            401 => "Unauthorized",
            429 => "Too Many Requests",
            _ => "Error",
        };
        let reponse = format!(
            "HTTP/1.1 {statut} {raison}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}",
            corps.len()
        );
        let _ = stream.write_all(reponse.as_bytes());
        let _ = stream.flush();
        requete
    });
    (format!("http://127.0.0.1:{port}"), handle)
}

#[test]
fn parametres_et_coffre_isolent_la_cle() {
    coffre::pour_les_tests();
    let mut conn = rusqlite::Connection::open_in_memory().unwrap();
    db::migrer(&mut conn).unwrap();
    let base = Path::new("C:\\tmp\\clippy-test-1\\anvaya.db");

    let initial = parametres::lire(&conn, base).unwrap();
    assert_eq!(initial.modele, "gemini-2.5-flash");
    assert!(!initial.cle_enregistree);

    let apres = parametres::enregistrer(
        &conn,
        base,
        &ParametresClippySaisie {
            modele: "gemini-2.5-pro".to_string(),
            vitesse: "rapide".to_string(),
            cle_api: Some("AIzaSyTestCleApiTresLongue12345".to_string()),
            effacer_cle: false,
        },
    )
    .unwrap();
    assert_eq!(apres.modele, "gemini-2.5-pro");
    assert_eq!(apres.vitesse, "rapide");
    assert!(apres.cle_enregistree);
    assert_eq!(
        parametres::lire_cle_api(base).unwrap().as_deref(),
        Some("AIzaSyTestCleApiTresLongue12345")
    );

    let vide = parametres::enregistrer(
        &conn,
        base,
        &ParametresClippySaisie {
            modele: "gemini-2.5-flash".to_string(),
            vitesse: "normale".to_string(),
            cle_api: None,
            effacer_cle: true,
        },
    )
    .unwrap();
    assert!(!vide.cle_enregistree);
    assert!(parametres::lire_cle_api(base).unwrap().is_none());
}

#[test]
fn parser_reponse_tolere_champs_null_et_filtre_actions_invalides() {
    // Tolère null sur titre, continuerApres, route, refId, valeur (bug observé en réel)
    let avec_nulls = r#"```json
    {
      "reponse": "Je vous montre comment faire une facture d'acompte.",
      "plan": {
        "titre": "Facture d'acompte",
        "actions": [
          {
            "type": "naviguer",
            "titre": "Ouvrir Nouvelle facture",
            "explication": "On passe par « + Nouveau › Facture ».",
            "refId": null,
            "route": "/factures/nouveau",
            "valeur": null
          },
          {
            "type": "supprimer_tout",
            "titre": "Action invalide",
            "explication": "Doit être filtrée",
            "refId": "e1"
          }
        ],
        "continuerApres": true
      }
    }
    ```"#;
    let r = parser_reponse_modele(avec_nulls);
    assert_eq!(r.reponse, "Je vous montre comment faire une facture d'acompte.");
    let plan = r.plan.expect("plan valide");
    assert_eq!(plan.actions.len(), 1);
    assert_eq!(plan.actions[0].type_action, "naviguer");
    assert_eq!(plan.actions[0].route.as_deref(), Some("/factures/nouveau"));
    assert!(plan.continuer_apres);

    // Plan avec actions: null -> plan nettoyé proprement en None (sans afficher le JSON brut!)
    let actions_null = r#"{"reponse":"Réponse propre","plan":{"titre":null,"actions":null,"continuerApres":null}}"#;
    let r2 = parser_reponse_modele(actions_null);
    assert_eq!(r2.reponse, "Réponse propre");
    assert!(r2.plan.is_none());
}

#[test]
fn discuter_agent_envoie_ecran_observe_et_gere_erreurs_http() {
    let payload_modele = serde_json::json!({
        "reponse": "J'ouvre le panneau d'acompte sur le devis accepté.",
        "plan": {
            "titre": "Facture d'acompte",
            "actions": [
                {
                    "type": "cliquer",
                    "titre": "Ouvrir Acompte",
                    "explication": "Cliquez sur Acompte… sur le devis.",
                    "refId": "e2"
                }
            ],
            "continuerApres": true
        }
    })
    .to_string();
    let enveloppe = serde_json::json!({
        "candidates": [{ "content": { "parts": [{ "text": payload_modele }] } }]
    })
    .to_string();

    let (url, handle) = serveur_mock(200, enveloppe);
    let req = RequeteClippy {
        historique: vec![MessageClippy {
            role: "user".to_string(),
            texte: "Comment faire un acompte ?".to_string(),
        }],
        question: "Montre-moi".to_string(),
        activite: "travaux".to_string(),
        ecran: EtatEcran {
            route: "/factures/nouveau".to_string(),
            titre_page: "Nouvelle facture".to_string(),
            texte_resume: "Devis acceptés et commandes".to_string(),
            erreurs_visibles: vec!["SIRET : 14 chiffres attendus.".to_string()],
            elements: vec![ElementEcran {
                ref_id: "e2".to_string(),
                balise: "button".to_string(),
                type_champ: Some("button".to_string()),
                libelle: "Acompte…".to_string(),
                options: vec![],
                route: None,
                rempli: false,
                invalide: false,
                mutation: false,
                desactive: false,
                coche: Some(false),
                selection: None,
                dans_modale: true,
            }],
        },
        mode_suite: false,
        etapes_faites: vec![],
    };

    let ctx = ContexteBase {
        nb_clients: 3,
        nb_devis_acceptes: 1,
        pdp_configure: true,
        pdp_environnement: Some("sandbox".to_string()),
        email_mode: "microsoft_graph".to_string(),
        ..ContexteBase::default()
    };
    let corps = construire_corps(&req, &ctx);
    let texte_envoye = corps["contents"][1]["parts"][0]["text"].as_str().unwrap();
    assert!(texte_envoye.contains("[e2] <button type=button> \"Acompte…\""));
    assert!(texte_envoye.contains("[MODALE]"));
    assert!(texte_envoye.contains("SIRET : 14 chiffres attendus."));
    let sys = corps["systemInstruction"]["parts"][0]["text"].as_str().unwrap();
    assert!(sys.contains("3 client(s)"));
    assert!(sys.contains("Super PDP configuré (bac à sable)"));
    assert!(sys.contains("Outlook / Microsoft Graph configuré"));
    assert!(sys.contains("/parametres/pdp"));
    assert_eq!(corps["generationConfig"]["responseSchema"]["type"], "OBJECT");

    let res = discuter(Some(&url), "gemini-2.5-flash", "AIzaFakeKey123456", &req, &ctx).unwrap();
    let raw_req = handle.join().unwrap();
    assert!(raw_req.contains("x-goog-api-key: AIzaFakeKey123456"));
    let plan = res.plan.expect("plan présent");
    assert_eq!(plan.actions[0].ref_id.as_deref(), Some("e2"));
    assert!(plan.continuer_apres);

    let (url401, h401) = serveur_mock(401, r#"{"error":{"message":"API key not valid"}}"#.to_string());
    let err401 = tester_connexion(Some(&url401), "gemini-2.5-flash", "bad-key").unwrap_err();
    let _ = h401.join();
    assert!(err401.to_string().contains("refusée"));

    let (url429, h429) = serveur_mock(429, r#"{"error":{"message":"Resource exhausted"}}"#.to_string());
    let err429 = tester_connexion(Some(&url429), "gemini-2.5-flash", "key-123456789012").unwrap_err();
    let _ = h429.join();
    assert!(err429.to_string().contains("Quota"));

    // Vérifie que la lecture anonymisée des compteurs fonctionne sur une base fraîche
    let mut conn = rusqlite::Connection::open_in_memory().unwrap();
    db::migrer(&mut conn).unwrap();
    let compteurs = contexte::lire(&conn, Path::new("C:\\tmp\\clippy-test-ctx\\anvaya.db"));
    assert_eq!(compteurs.nb_clients, 0);
    assert_eq!(compteurs.nb_devis_acceptes, 0);
    assert!(!compteurs.pdp_configure);
    assert_eq!(compteurs.email_mode, "aucun");
}
