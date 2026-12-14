use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::json;
use sha2::{Digest, Sha256};

use super::api;
use super::coffre::{self, SecretsGdrive};
use super::commands::envoyer_copie_vers_drive;
use super::model::{ConfigGoogleDriveSaisie, DOSSIER_DRIVE_DEFAUT, PointsAcces};
use super::oauth;
use crate::db;
use crate::email::coffre as coffre_global;
use crate::sauvegarde::{restaurer_depuis, sauvegarder_vers};

struct DossierTemp(PathBuf);
impl DossierTemp {
    fn new(nom: &str) -> Self {
        let d = std::env::temp_dir().join(format!("anvaya-gdrive-test-{}-{nom}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Self(d)
    }
}
impl Drop for DossierTemp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn coffre_isole_les_jetons_de_la_base() {
    coffre_global::pour_les_tests();
    let d = DossierTemp::new("coffre");
    let base_a = d.0.join("a.db");
    let base_b = d.0.join("b.db");
    let conn = db::ouvrir(&base_a).unwrap();

    let etat = coffre::enregistrer_config(
        &conn,
        &base_a,
        &ConfigGoogleDriveSaisie {
            client_id: Some("123456789012-abc.apps.googleusercontent.com".into()),
            client_secret: Some("GOCSPX-super-secret-value".into()),
            effacer_config: false,
            auto_sync: Some(true),
            conserver: Some(7),
            ..Default::default()
        },
    )
    .unwrap();

    assert!(etat.configure);
    assert!(!etat.connecte);
    assert!(etat.auto_sync);
    assert_eq!(etat.conserver, 7);
    assert!(etat.client_id_masque.as_deref().unwrap().contains("…"));

    // Le secret ne doit JAMAIS figurer dans la table preferences de SQLite.
    let pref_brut: String = conn
        .query_row("SELECT valeur FROM preferences WHERE cle = 'sauvegarde.gdrive'", [], |r| r.get(0))
        .unwrap();
    assert!(!pref_brut.contains("GOCSPX-super-secret-value"));

    // Isolation entre deux bases distinctes
    assert_eq!(
        coffre::lire_secrets(&base_a).unwrap().client_secret.as_deref(),
        Some("GOCSPX-super-secret-value")
    );
    assert!(coffre::lire_secrets(&base_b).unwrap().client_secret.is_none());

    // Effacement complet
    let apres = coffre::enregistrer_config(
        &conn,
        &base_a,
        &ConfigGoogleDriveSaisie {
            effacer_config: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!apres.connecte);
    assert!(coffre::lire_secrets(&base_a).unwrap().client_secret.is_none());
}

#[test]
fn pkce_et_callback_oauth() {
    let (verifier, challenge) = oauth::generer_pkce().unwrap();
    assert!(verifier.len() >= 43);
    let attendu = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    assert_eq!(challenge, attendu);

    let (code, state) = oauth::parser_callback_http("GET /callback?code=4%2F0Af&state=st_123 HTTP/1.1").unwrap();
    assert_eq!(code, "4/0Af");
    assert_eq!(state, "st_123");

    let err = oauth::parser_callback_http("GET /callback?error=access_denied HTTP/1.1").unwrap_err();
    assert!(err.to_string().contains("annulée"), "{err}");

    // Test réel du serveur loopback (ignore /favicon.ico puis accepte /callback)
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let t = thread::spawn(move || oauth::attendre_callback(listener, "etat-ok", Duration::from_secs(5)));

    {
        let mut s1 = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s1.write_all(b"GET /favicon.ico HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
        let mut resp = String::new();
        let _ = s1.read_to_string(&mut resp);
        assert!(resp.contains("404"));
    }
    {
        let mut s2 = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s2.write_all(b"GET /callback?code=mon-code&state=etat-ok HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
        let mut resp = String::new();
        let _ = s2.read_to_string(&mut resp);
        assert!(resp.contains("200 OK") && resp.contains("Connexion"));
    }

    assert_eq!(t.join().unwrap().unwrap(), "mon-code");
}

#[derive(Default)]
struct EtatMockDrive {
    fichiers: HashMap<String, (String, Vec<u8>)>,
    ordre: Vec<String>,
    compteur: usize,
    supprimes: Vec<String>,
    forcer_401: bool,
}

fn lire_requete(stream: &mut TcpStream) -> Option<(String, String, Vec<u8>)> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut ligne = String::new();
    if reader.read_line(&mut ligne).ok()? == 0 {
        return None;
    }
    let mut parts = ligne.split_whitespace();
    let methode = parts.next()?.to_string();
    let chemin = parts.next()?.to_string();
    let mut content_length = 0usize;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).ok()? == 0 || h == "\r\n" || h == "\n" {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut corps = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut corps).ok()?;
    }
    Some((methode, chemin, corps))
}

fn envoyer_rep(stream: &mut TcpStream, statut: &str, entetes: &[(&str, &str)], corps: &[u8]) {
    let mut head = format!("HTTP/1.1 {statut}\r\nContent-Length: {}\r\nConnection: close\r\n", corps.len());
    for (k, v) in entetes {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(corps);
    let _ = stream.flush();
}

fn demarrer_mock_drive() -> (PointsAcces, Arc<Mutex<EtatMockDrive>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let base = format!("http://127.0.0.1:{port}");
    let etat = Arc::new(Mutex::new(EtatMockDrive::default()));
    let etat_srv = Arc::clone(&etat);
    let base_srv = base.clone();

    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let Some((methode, chemin, corps)) = lire_requete(&mut stream) else {
                continue;
            };
            let mut st = etat_srv.lock().unwrap();
            if st.forcer_401 && !chemin.starts_with("/token") {
                envoyer_rep(&mut stream, "401 Unauthorized", &[("Content-Type", "application/json")], b"{}");
                continue;
            }

            if methode == "POST" && chemin == "/token" {
                let body = json!({ "access_token": "tok-frais", "expires_in": 3600 }).to_string();
                envoyer_rep(&mut stream, "200 OK", &[("Content-Type", "application/json")], body.as_bytes());
            } else if methode == "GET" && chemin.starts_with("/drive/v3/about") {
                let body = json!({ "user": { "displayName": "Atelier Chêne", "emailAddress": "atelier@exemple.fr" } }).to_string();
                envoyer_rep(&mut stream, "200 OK", &[("Content-Type", "application/json")], body.as_bytes());
            } else if methode == "POST" && chemin.starts_with("/drive/v3/files") {
                let body = json!({ "id": "folder-anvaya" }).to_string();
                envoyer_rep(&mut stream, "200 OK", &[("Content-Type", "application/json")], body.as_bytes());
            } else if methode == "POST" && chemin.starts_with("/upload/drive/v3/files") {
                let meta: serde_json::Value = serde_json::from_slice(&corps).unwrap_or_default();
                let nom = meta["name"].as_str().unwrap_or("backup.sqlite").to_string();
                st.compteur += 1;
                let id = format!("file-{}", st.compteur);
                st.fichiers.insert(id.clone(), (nom, Vec::new()));
                st.ordre.insert(0, id.clone());
                let loc = format!("{base_srv}/upload/session/{id}");
                envoyer_rep(&mut stream, "200 OK", &[("Location", &loc)], b"");
            } else if methode == "PUT" && chemin.starts_with("/upload/session/") {
                let id = chemin.trim_start_matches("/upload/session/").to_string();
                let nom = if let Some((n, data)) = st.fichiers.get_mut(&id) {
                    *data = corps.clone();
                    n.clone()
                } else {
                    "backup.sqlite".to_string()
                };
                let body = json!({
                    "id": id,
                    "name": nom,
                    "size": corps.len().to_string(),
                    "modifiedTime": "2026-12-12T20:00:00Z"
                })
                .to_string();
                envoyer_rep(&mut stream, "200 OK", &[("Content-Type", "application/json")], body.as_bytes());
            } else if methode == "GET" && chemin.starts_with("/drive/v3/files/folder-anvaya") {
                let body = json!({ "id": "folder-anvaya", "trashed": false }).to_string();
                envoyer_rep(&mut stream, "200 OK", &[("Content-Type", "application/json")], body.as_bytes());
            } else if methode == "GET" && chemin.starts_with("/drive/v3/files/") && chemin.contains("alt=media") {
                let id = chemin
                    .trim_start_matches("/drive/v3/files/")
                    .split('?')
                    .next()
                    .unwrap_or("");
                if let Some((_, data)) = st.fichiers.get(id) {
                    envoyer_rep(&mut stream, "200 OK", &[("Content-Type", "application/x-sqlite3")], data);
                } else {
                    envoyer_rep(&mut stream, "404 Not Found", &[], b"");
                }
            } else if methode == "GET" && chemin.starts_with("/drive/v3/files") {
                if chemin.contains("application%2Fvnd.google-apps.folder") && !chemin.contains("in%20parents") {
                    // Recherche de dossier : aucun existant au premier tour
                    let body = json!({ "files": [] }).to_string();
                    envoyer_rep(&mut stream, "200 OK", &[("Content-Type", "application/json")], body.as_bytes());
                } else {
                    let files: Vec<_> = st
                        .ordre
                        .iter()
                        .filter_map(|id| {
                            let (nom, data) = st.fichiers.get(id)?;
                            Some(json!({
                                "id": id,
                                "name": nom,
                                "size": data.len().to_string(),
                                "modifiedTime": "2026-12-12T20:00:00Z"
                            }))
                        })
                        .collect();
                    let body = json!({ "files": files }).to_string();
                    envoyer_rep(&mut stream, "200 OK", &[("Content-Type", "application/json")], body.as_bytes());
                }
            } else if methode == "DELETE" && chemin.starts_with("/drive/v3/files/") {
                let id = chemin.trim_start_matches("/drive/v3/files/").to_string();
                st.fichiers.remove(&id);
                st.ordre.retain(|x| x != &id);
                st.supprimes.push(id);
                envoyer_rep(&mut stream, "204 No Content", &[], b"");
            } else {
                envoyer_rep(&mut stream, "404 Not Found", &[], b"");
            }
        }
    });

    let points = PointsAcces {
        auth_url: format!("{base}/auth"),
        token_url: format!("{base}/token"),
        revoke_url: format!("{base}/revoke"),
        api_base: format!("{base}/drive/v3"),
        upload_base: format!("{base}/upload/drive/v3"),
    };
    (points, etat)
}

#[test]
fn cycle_complet_upload_liste_rotation_restauration_et_erreurs() {
    let (points, etat_mock) = demarrer_mock_drive();
    let d = DossierTemp::new("cycle");
    let mut conn = db::ouvrir(&d.0.join("base.db")).unwrap();
    conn.execute(
        "INSERT INTO clients (code, type, nom, compte_collectif) VALUES ('C1', 'particulier', 'Client Initial', '411')",
        [],
    )
    .unwrap();

    let copie = d.0.join("snap.sqlite");
    sauvegarder_vers(&conn, &copie).unwrap();

    let pref = coffre::PrefGdrive {
        client_id: Some("123456789012-test.apps.googleusercontent.com".into()),
        conserver: 1,
        ..Default::default()
    };
    let secrets = SecretsGdrive {
        refresh_token: Some("refresh-valide".into()),
        access_token: None,
        expire_le: None,
        client_secret: Some("sec-test".into()),
        phrase_chiffrement: None,
    };

    // 1er upload : rafraîchit le jeton, crée le dossier et téléverse la base
    let (f1, folder_id, maj) = envoyer_copie_vers_drive(&points, &pref, &secrets, &copie, "anvaya-1.sqlite", DOSSIER_DRIVE_DEFAUT, 10).unwrap();
    assert_eq!(folder_id, "folder-anvaya");
    assert_eq!(f1.nom, "anvaya-1.sqlite");
    assert!(f1.taille > 0);
    let secrets_maj = maj.expect("access_token rafraîchi");
    assert_eq!(secrets_maj.access_token.as_deref(), Some("tok-frais"));

    // Lecture profil
    let agent = oauth::agent_http(10);
    let (nom, email) = api::lire_utilisateur(&agent, &points, "tok-frais").unwrap();
    assert_eq!(nom.as_deref(), Some("Atelier Chêne"));
    assert_eq!(email.as_deref(), Some("atelier@exemple.fr"));

    // 2e upload avec conserver = 1 : l'ancien fichier f1 doit être supprimé par rotation
    let mut pref2 = pref.clone();
    pref2.folder_id = Some(folder_id.clone());
    let (f2, _, _) = envoyer_copie_vers_drive(&points, &pref2, &secrets_maj, &copie, "anvaya-2.sqlite", DOSSIER_DRIVE_DEFAUT, 10).unwrap();
    assert_eq!(etat_mock.lock().unwrap().supprimes, vec![f1.id.clone()]);

    // Modifier la base locale puis télécharger f2 et restaurer
    conn.execute(
        "INSERT INTO clients (code, type, nom, compte_collectif) VALUES ('C2', 'particulier', 'Client Après', '411')",
        [],
    )
    .unwrap();
    let telecharge = d.0.join("download.sqlite");
    api::telecharger_sauvegarde(&agent, &points, "tok-frais", &f2.id, &telecharge).unwrap();
    let securite = restaurer_depuis(&mut conn, &telecharge, &d.0.join("Sauvegardes")).unwrap();
    assert!(securite.is_file());

    let nb: i64 = conn.query_row("SELECT COUNT(*) FROM clients", [], |r| r.get(0)).unwrap();
    assert_eq!(nb, 1, "la base restaurée depuis Google Drive ne contient que Client Initial");

    // Erreur 401 traduite proprement en français
    etat_mock.lock().unwrap().forcer_401 = true;
    let err = api::lister_sauvegardes(&agent, &points, "tok-frais", &folder_id).unwrap_err();
    assert!(err.to_string().contains("expirée"), "{err}");
}

#[test]
fn cycle_chiffrement_google_drive_zero_connaissance() {
    coffre_global::pour_les_tests();
    let (points, etat_mock) = demarrer_mock_drive();
    let d = DossierTemp::new("chiffrement-drive");
    let chemin_base = d.0.join("base.db");
    let mut conn = db::ouvrir(&chemin_base).unwrap();
    conn.execute(
        "INSERT INTO clients (code, type, nom, compte_collectif) VALUES ('C1', 'particulier', 'Client Secret Drive', '411')",
        [],
    )
    .unwrap();

    // Impossible d'activer le chiffrement sans phrase secrète
    let err_sans_cle = coffre::enregistrer_config(
        &conn,
        &chemin_base,
        &ConfigGoogleDriveSaisie {
            chiffrement_actif: Some(true),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(err_sans_cle.to_string().contains("phrase secrète"), "{err_sans_cle}");

    // Enregistrement de la phrase dans le coffre uniquement (jamais dans SQLite)
    let cle = crate::sauvegarde::chiffrement::generer_cle_recuperation().unwrap();
    let etat = coffre::enregistrer_config(
        &conn,
        &chemin_base,
        &ConfigGoogleDriveSaisie {
            client_id: Some("123456789012-enc.apps.googleusercontent.com".into()),
            chiffrement_actif: Some(true),
            phrase_chiffrement: Some(cle.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(etat.chiffrement_actif);
    assert!(etat.cle_chiffrement_enregistree);

    let pref_brut: String = conn
        .query_row("SELECT valeur FROM preferences WHERE cle = 'sauvegarde.gdrive'", [], |r| r.get(0))
        .unwrap();
    assert!(!pref_brut.contains(&cle), "la phrase secrète ne doit jamais être stockée dans SQLite");

    let copie = d.0.join("snap.sqlite");
    sauvegarder_vers(&conn, &copie).unwrap();

    let pref = coffre::lire_pref(&conn).unwrap();
    let mut secrets = coffre::lire_secrets(&chemin_base).unwrap();
    secrets.refresh_token = Some("refresh-valide".into());

    let (envoyee, folder_id, _) =
        envoyer_copie_vers_drive(&points, &pref, &secrets, &copie, "anvaya-2026-12-13.sqlite", DOSSIER_DRIVE_DEFAUT, 10).unwrap();
    assert_eq!(envoyee.nom, "anvaya-2026-12-13.sqlite.age");
    assert!(envoyee.chiffree);

    // Vérifier que les octets stockés sur le serveur mock Drive sont bien chiffrés (0 fuite en clair)
    {
        let st = etat_mock.lock().unwrap();
        let (_, octets_drive) = st.fichiers.get(&envoyee.id).expect("fichier sur Drive");
        assert!(octets_drive.starts_with(b"age-encryption.org/v1\n"));
        assert!(!octets_drive.windows(15).any(|w| w == b"SQLite format 3"));
        assert!(!octets_drive.windows(19).any(|w| w == b"Client Secret Drive"));
    }

    // Listing Drive signale chiffree = true
    let agent = oauth::agent_http(10);
    let liste = api::lister_sauvegardes(&agent, &points, "tok-frais", &folder_id).unwrap();
    assert_eq!(liste.len(), 1);
    assert!(liste[0].chiffree);

    // Téléchargement + déchiffrement + restauration
    conn.execute(
        "INSERT INTO clients (code, type, nom, compte_collectif) VALUES ('C2', 'particulier', 'Client Ajouté', '411')",
        [],
    )
    .unwrap();
    let dl = d.0.join("dl.sqlite.age");
    let plain = d.0.join("dl.sqlite");
    api::telecharger_sauvegarde(&agent, &points, "tok-frais", &envoyee.id, &dl).unwrap();
    assert!(crate::sauvegarde::chiffrement::est_fichier_chiffre(&dl).unwrap());
    crate::sauvegarde::chiffrement::dechiffrer_fichier(&dl, &plain, &cle).unwrap();
    restaurer_depuis(&mut conn, &plain, &d.0.join("Sauvegardes")).unwrap();

    let nb: i64 = conn.query_row("SELECT COUNT(*) FROM clients", [], |r| r.get(0)).unwrap();
    assert_eq!(nb, 1);
}
