use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::thread;

use super::contexte;
use super::gemini::{construire_corps, discuter, lister_modeles, normaliser_plan, parser_reponse_modele, tester_connexion};
use super::model::{modele_valide, ActionAgent, ContexteBase, ElementEcran, EtatEcran, MessageClippy, ParametresClippySaisie, PlanAgent, RequeteClippy};
use super::parametres;
use crate::db;
use crate::email::coffre;
use crate::error::AppError;

/// Faux serveur Gemini : répond dans l'ordre aux requêtes reçues, renvoie les requêtes lues.
fn serveur_sequence(reponses: Vec<(u16, String)>) -> (String, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local");
    let port = listener.local_addr().unwrap().port();
    let handle = thread::spawn(move || {
        let mut requetes = Vec::new();
        for (statut, corps) in reponses {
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
                        if expected_total.is_none()
                            && let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n")
                        {
                            let head = String::from_utf8_lossy(&data[..pos]).to_lowercase();
                            let cl = head
                                .lines()
                                .find_map(|l| l.strip_prefix("content-length:"))
                                .and_then(|v| v.trim().parse::<usize>().ok())
                                .unwrap_or(0);
                            expected_total = Some(pos + 4 + cl);
                        }
                        if let Some(total) = expected_total
                            && data.len() >= total
                        {
                            break;
                        }
                    }
                }
            }
            requetes.push(String::from_utf8_lossy(&data).to_string());
            let raison = match statut {
                200 => "OK",
                401 => "Unauthorized",
                429 => "Too Many Requests",
                503 => "Service Unavailable",
                _ => "Error",
            };
            let reponse = format!(
                "HTTP/1.1 {statut} {raison}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}",
                corps.len()
            );
            let _ = stream.write_all(reponse.as_bytes());
            let _ = stream.flush();
        }
        requetes
    });
    (format!("http://127.0.0.1:{port}"), handle)
}

/// Une seule réponse.
fn serveur_mock(statut: u16, corps: String) -> (String, thread::JoinHandle<String>) {
    let (url, h) = serveur_sequence(vec![(statut, corps)]);
    let handle = thread::spawn(move || h.join().unwrap().pop().unwrap_or_default());
    (url, handle)
}

/// Enveloppe Gemini dont le texte est `modele` (JSON de la réponse de Clippy).
fn enveloppe(modele: &serde_json::Value) -> String {
    serde_json::json!({ "candidates": [{ "content": { "parts": [{ "text": modele.to_string() }] } }] }).to_string()
}

fn element(ref_id: &str, balise: &str, libelle: &str, nature: &str) -> ElementEcran {
    ElementEcran {
        ref_id: ref_id.to_string(),
        balise: balise.to_string(),
        type_champ: None,
        libelle: libelle.to_string(),
        options: vec![],
        route: None,
        rempli: false,
        invalide: false,
        mutation: nature == "ecriture",
        nature: nature.to_string(),
        desactive: false,
        coche: None,
        selection: None,
        dans_modale: false,
    }
}

fn requete(question: &str, elements: Vec<ElementEcran>) -> RequeteClippy {
    RequeteClippy {
        historique: vec![],
        question: question.to_string(),
        activite: "travaux".to_string(),
        ecran: EtatEcran { route: "/clients/nouveau".to_string(), titre_page: "Nouveau client".to_string(), elements, ..EtatEcran::default() },
        mode_suite: false,
        etapes_faites: vec![],
        carte: vec!["Clients › Clients → /clients".to_string(), "+ Nouveau › Client → /clients/nouveau".to_string()],
    }
}

fn champ_erreur(e: AppError) -> Option<String> {
    match e {
        AppError::Validation { champ, .. } => Some(champ),
        _ => None,
    }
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
                nature: "ouverture".to_string(),
                desactive: false,
                coche: Some(false),
                selection: None,
                dans_modale: true,
            }],
        },
        mode_suite: false,
        etapes_faites: vec![],
        carte: vec!["Ventes › Factures → /factures".to_string()],
    };

    let ctx = ContexteBase {
        nb_clients: 3,
        nb_devis_acceptes: 1,
        pdp_configure: true,
        pdp_environnement: Some("sandbox".to_string()),
        email_mode: "microsoft_graph".to_string(),
        nb_factures_a_transmettre: 2,
        prochaine_limite_ereporting: Some("2027-10-10".to_string()),
        nb_factures_fournisseurs_en_retard: 4,
        nb_factures_recues_a_traiter: 3,
        nb_ecritures_a_valider: 12,
        nb_operations_a_pointer: 5,
        nb_societes: 2,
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
    assert!(sys.contains("2 facture(s) ou avoir(s) à transmettre"), "{sys}");
    assert!(sys.contains("prochaine date limite : 2027-10-10") && sys.contains("régime de TVA de l'e-reporting non choisi"));
    assert!(sys.contains("4 facture(s) à payer en retard"), "{sys}");
    assert!(sys.contains("3 facture(s) reçue(s) par la plateforme à traiter"), "{sys}");
    assert!(sys.contains("12 écriture(s) d'avant le mois dernier pas encore validées"), "{sys}");
    assert!(sys.contains("5 opération(s) de relevé bancaire à pointer"), "{sys}");
    assert!(sys.contains("Sociétés : 2 (une base par société"), "{sys}");
    assert!(sys.contains("/parametres/pdp"));
    assert!(sys.contains("- Ventes › Factures → /factures"), "la carte des écrans vient du front");
    assert!(sys.contains("montrer"));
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

    // 429 deux fois (réessayé une fois) : quota, et l'aide locale prend le relais (champ « gemini »).
    let quota = r#"{"error":{"message":"Resource exhausted"}}"#.to_string();
    let (url429, h429) = serveur_sequence(vec![(429, quota.clone()), (429, quota)]);
    let err429 = tester_connexion(Some(&url429), "gemini-2.5-flash", "key-123456789012").unwrap_err();
    assert_eq!(h429.join().unwrap().len(), 2, "un seul nouvel essai");
    assert!(err429.to_string().contains("Quota"));
    assert_eq!(champ_erreur(err429).as_deref(), Some("gemini"));

    // Vérifie que la lecture anonymisée des compteurs fonctionne sur une base fraîche
    let mut conn = rusqlite::Connection::open_in_memory().unwrap();
    db::migrer(&mut conn).unwrap();
    let compteurs = contexte::lire(&conn, Path::new("C:\\tmp\\clippy-test-ctx\\anvaya.db"));
    assert_eq!(compteurs.nb_clients, 0);
    assert_eq!(compteurs.nb_devis_acceptes, 0);
    assert!(!compteurs.pdp_configure);
    assert_eq!(compteurs.email_mode, "aucun");
}

#[test]
fn plan_verifie_sur_l_ecran_observe() {
    let ecran = EtatEcran {
        elements: vec![
            element("e1", "button", "Ajouter une adresse", "ouverture"),
            element("e2", "button", "Enregistrer", "ecriture"),
            element("e3", "input", "Raison sociale", "champ"),
            element("e4", "input", "Ne pas relancer ce client", "ecriture"),
            element("e5", "app-grille-lignes", "Grille de lignes du document", "repere"),
        ],
        ..EtatEcran::default()
    };
    let action = |t: &str, r: Option<&str>, route: Option<&str>| ActionAgent {
        type_action: t.to_string(),
        titre: t.to_string(),
        explication: String::new(),
        ref_id: r.map(String::from),
        route: route.map(String::from),
        valeur: Some("x".to_string()),
    };
    let plan = PlanAgent {
        titre: "Démo".to_string(),
        actions: vec![
            action("cliquer", Some("e2"), None),
            action("cliquer", Some("e9"), None),
            action("saisir", Some("e1"), None),
            action("saisir", Some("e3"), None),
            action("choisir", Some("e4"), None),
            action("cliquer", Some("e5"), None),
            action("montrer", None, None),
            action("montrer", None, Some("/clients")),
            action("naviguer", None, Some("/clients/nouveau")),
            action("cliquer", Some("e1"), None),
        ],
        continuer_apres: false,
    };
    let p = normaliser_plan(plan, &ecran).expect("plan");
    let vus: Vec<(&str, Option<&str>)> = p.actions.iter().map(|a| (a.type_action.as_str(), a.ref_id.as_deref().or(a.route.as_deref()))).collect();
    assert_eq!(
        vus,
        [
            ("surligner", Some("e2")),
            ("saisir", Some("e3")),
            ("surligner", Some("e4")),
            ("surligner", Some("e5")),
            ("montrer", Some("/clients")),
            ("naviguer", Some("/clients/nouveau")),
        ]
    );
    assert!(p.continuer_apres, "la suite après « naviguer » sera décidée sur le nouvel écran");

    // Douze actions au plus ; rien d'utilisable : pas de plan.
    let longues = PlanAgent { titre: String::new(), actions: (0..20).map(|_| action("saisir", Some("e3"), None)).collect(), continuer_apres: false };
    assert_eq!(normaliser_plan(longues, &ecran).unwrap().actions.len(), 12);
    let vide = PlanAgent { titre: String::new(), actions: vec![action("cliquer", Some("e42"), None)], continuer_apres: true };
    assert!(normaliser_plan(vide, &ecran).is_none());
}

#[test]
fn discuter_reessaie_et_transforme_un_clic_qui_enregistrerait() {
    // 503 puis réponse : le second essai aboutit ; le clic sur « Enregistrer » devient un surlignage.
    let modele = serde_json::json!({
        "reponse": "Je remplis la raison sociale.",
        "plan": { "titre": "Nouveau client", "continuerApres": false, "actions": [
            { "type": "saisir", "titre": "Raison sociale", "explication": "", "refId": "e3", "valeur": "Bois & Fils" },
            { "type": "cliquer", "titre": "Enregistrer", "explication": "", "refId": "e2" }
        ] }
    });
    let (url, h) = serveur_sequence(vec![(503, r#"{"error":{"message":"overloaded"}}"#.to_string()), (200, enveloppe(&modele))]);
    let req = requete(
        "crée le client Bois & Fils",
        vec![element("e2", "button", "Enregistrer", "ecriture"), element("e3", "input", "Raison sociale", "champ")],
    );
    let r = discuter(Some(&url), "gemini-2.5-flash", "AIzaFakeKey123456", &req, &ContexteBase::default()).unwrap();
    assert_eq!(h.join().unwrap().len(), 2);
    let types: Vec<&str> = r.plan.as_ref().unwrap().actions.iter().map(|a| a.type_action.as_str()).collect();
    assert_eq!(types, ["saisir", "surligner"]);

    // Deux 503 : indisponible, l'aide locale répondra.
    let (url, h) = serveur_sequence(vec![(503, "{}".to_string()), (503, "{}".to_string())]);
    let err = discuter(Some(&url), "gemini-2.5-flash", "AIzaFakeKey123456", &req, &ContexteBase::default()).unwrap_err();
    let _ = h.join();
    assert_eq!(champ_erreur(err).as_deref(), Some("gemini"));

    // Serveur injoignable : même chose.
    let ferme = TcpListener::bind("127.0.0.1:0").unwrap();
    let url_fermee = format!("http://127.0.0.1:{}", ferme.local_addr().unwrap().port());
    drop(ferme);
    let err = discuter(Some(&url_fermee), "gemini-2.5-flash", "AIzaFakeKey123456", &req, &ContexteBase::default()).unwrap_err();
    assert_eq!(champ_erreur(err).as_deref(), Some("gemini"));
}

#[test]
fn reponses_vides_filtres_et_test_de_connexion() {
    // Le test de connexion réussit même sans texte (modèle qui raisonne, limite atteinte).
    let (url, h) = serveur_mock(200, r#"{"candidates":[{"finishReason":"MAX_TOKENS","content":{"role":"model"}}]}"#.to_string());
    assert!(tester_connexion(Some(&url), "gemini-2.5-pro", "AIzaFakeKey123456").unwrap().contains("gemini-2.5-pro"));
    let _ = h.join();

    let req = requete("Bonjour", vec![]);
    let (url, h) = serveur_mock(200, r#"{"candidates":[{"finishReason":"SAFETY"}]}"#.to_string());
    let err = discuter(Some(&url), "gemini-2.5-flash", "AIzaFakeKey123456", &req, &ContexteBase::default()).unwrap_err();
    let _ = h.join();
    assert!(err.to_string().contains("filtre de sécurité"), "{err}");

    let (url, h) = serveur_mock(200, r#"{"promptFeedback":{"blockReason":"OTHER"}}"#.to_string());
    let err = discuter(Some(&url), "gemini-2.5-flash", "AIzaFakeKey123456", &req, &ContexteBase::default()).unwrap_err();
    let _ = h.join();
    assert!(err.to_string().contains("filtre de sécurité : OTHER"), "{err}");
}

#[test]
fn modeles_lus_aupres_de_l_api() {
    assert!(modele_valide("gemini-2.5-flash") && modele_valide("gemini-3-pro-preview"));
    assert!(!modele_valide("gpt-4o") && !modele_valide("gemini-") && !modele_valide("gemini-2.5-Flash") && !modele_valide("gemini-2.5 flash;"));

    let liste = serde_json::json!({ "models": [
        { "name": "models/gemini-2.5-flash", "displayName": "Gemini 2.5 Flash", "supportedGenerationMethods": ["generateContent", "countTokens"] },
        { "name": "models/gemini-2.5-flash-image", "displayName": "Image", "supportedGenerationMethods": ["generateContent"] },
        { "name": "models/text-embedding-004", "supportedGenerationMethods": ["embedContent"] },
        { "name": "models/gemini-3-pro-preview", "supportedGenerationMethods": ["generateContent"] }
    ]});
    let (url, h) = serveur_mock(200, liste.to_string());
    let modeles = lister_modeles(Some(&url), "AIzaFakeKey123456").unwrap();
    let requete_lue = h.join().unwrap();
    assert!(requete_lue.starts_with("GET /models"), "{requete_lue}");
    let ids: Vec<(&str, &str)> = modeles.iter().map(|m| (m.valeur.as_str(), m.libelle.as_str())).collect();
    assert_eq!(ids, [("gemini-2.5-flash", "Gemini 2.5 Flash"), ("gemini-3-pro-preview", "gemini-3-pro-preview")]);
}

#[test]
fn echeances_en_retard_selon_la_date_convenue() {
    use crate::relances::propositions::plus_jours;
    use crate::ventes::model::SaisieLigne;
    use crate::ventes::repo::{self as ventes, aujourd_hui};
    use crate::ventes::tests::{entreprise, facture, societe_complete, taux};
    coffre::pour_les_tests();
    let mut conn = db::ouvrir_en_memoire();
    societe_complete(&conn);
    let client = entreprise(&mut conn, "Hôtel du Lac", None);
    let t20 = taux(&conn, 2000);
    let f = ventes::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Travaux", 1_000, 100_000_00, t20)])).unwrap();
    let f = crate::ventes::emission::emettre(&mut conn, f.id, Some(plus_jours(&aujourd_hui(), -10))).unwrap();
    let base = Path::new("C:\\tmp\\clippy-test-retard\\anvaya.db");
    assert_eq!(contexte::lire(&conn, base).nb_echeances_en_retard, 1);
    // Facture électronique (phase 12) : la facture à l'entreprise est à transmettre.
    let ctx = contexte::lire(&conn, base);
    assert_eq!((ctx.nb_factures_a_transmettre, ctx.nb_ereporting_a_transmettre, ctx.regime_ereporting_choisi), (1, 0, false));
    let particulier = crate::ventes::tests::particulier(&mut conn, "Durand", None);
    let g = ventes::creer(&mut conn, facture(particulier, vec![SaisieLigne::libre("Travaux", 1_000, 100_000_00, t20)])).unwrap();
    crate::ventes::emission::emettre(&mut conn, g.id, None).unwrap();
    crate::pdp::ereporting::enregistrer_regime(&conn, crate::pdp::ereporting::Regime::ReelMensuel).unwrap();
    let ctx = contexte::lire(&conn, base);
    assert_eq!((ctx.nb_ereporting_a_transmettre, ctx.regime_ereporting_choisi), (1, true));
    assert!(ctx.prochaine_limite_ereporting.as_deref().is_some_and(|l| l >= aujourd_hui().as_str()), "{:?}", ctx.prochaine_limite_ereporting);
    // Une date convenue dans cinq jours : plus en retard.
    conn.execute(
        "UPDATE echeances_clients SET date_report = ?1 WHERE document_id = ?2",
        rusqlite::params![plus_jours(&aujourd_hui(), 5), f.id],
    )
    .unwrap();
    assert_eq!(contexte::lire(&conn, base).nb_echeances_en_retard, 0);
}
