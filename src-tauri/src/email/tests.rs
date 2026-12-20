use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use base64::Engine;
use rusqlite::Connection;

use super::envoi::{self, SaisieEnvoi};
use super::modeles::{self, ModeleEmail};
use super::parametres::{self, ParametresEmail};
use super::coffre;
use crate::clients::model::SaisieClient;
use crate::db::ouvrir_en_memoire;
use crate::impression::fichiers;
use crate::tiers::adresses::Adresse;
use crate::ventes::model::SaisieLigne;
use crate::ventes::tests::{commande_de_menuiseries, emettre, facture, societe_complete, taux};
use crate::ventes::repo;

/// Message reçu par le serveur de test : destinataires de l'enveloppe et contenu brut.
pub(crate) struct Recu {
    pub(crate) rcpt: Vec<String>,
    pub(crate) contenu: String,
}

/// Serveur SMTP minimal (sans chiffrement ni identification) sur 127.0.0.1.
pub(crate) fn puits() -> (u16, Receiver<Recu>) {
    let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = ecoute.local_addr().unwrap().port();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for flux in ecoute.incoming() {
            let Ok(flux) = flux else { break };
            let tx = tx.clone();
            thread::spawn(move || session(flux, tx));
        }
    });
    (port, rx)
}

fn session(mut flux: TcpStream, tx: mpsc::Sender<Recu>) {
    let mut lecteur = BufReader::new(flux.try_clone().unwrap());
    let mut repondre = |t: &str| {
        let _ = flux.write_all(format!("{t}\r\n").as_bytes());
    };
    repondre("220 puits.test ESMTP");
    let (mut rcpt, mut contenu, mut donnees) = (Vec::new(), String::new(), false);
    loop {
        let mut ligne = String::new();
        if lecteur.read_line(&mut ligne).unwrap_or(0) == 0 {
            break;
        }
        if donnees {
            if ligne == ".\r\n" {
                let _ = tx.send(Recu { rcpt: std::mem::take(&mut rcpt), contenu: std::mem::take(&mut contenu) });
                donnees = false;
                repondre("250 2.0.0 OK");
            } else {
                contenu.push_str(if ligne.starts_with("..") { &ligne[1..] } else { &ligne });
            }
            continue;
        }
        match ligne.get(0..4).unwrap_or("").to_uppercase().as_str() {
            "EHLO" => repondre("250-puits.test\r\n250 8BITMIME"),
            "MAIL" | "NOOP" | "RSET" => repondre("250 OK"),
            "RCPT" => {
                rcpt.push(ligne.split(['<', '>']).nth(1).unwrap_or("").to_string());
                repondre("250 OK");
            }
            "DATA" => {
                donnees = true;
                repondre("354 Envoyez");
            }
            "QUIT" => {
                repondre("221 Au revoir");
                break;
            }
            _ => repondre("502 Commande inconnue"),
        }
    }
}

/// Pièce jointe PDF d'un message MIME, décodée.
fn piece_jointe(contenu: &str) -> Vec<u8> {
    let debut = contenu.find("Content-Type: application/pdf").expect("pièce jointe PDF");
    let reste = &contenu[debut..];
    let corps = &reste[reste.find("\r\n\r\n").unwrap() + 4..];
    let fin = corps.find("\r\n--").unwrap_or(corps.len());
    let b64: String = corps[..fin].chars().filter(|c| !c.is_whitespace()).collect();
    base64::engine::general_purpose::STANDARD.decode(b64).unwrap()
}

pub(crate) fn chemin(nom: &str) -> PathBuf {
    PathBuf::from(format!("C:/test/{nom}.db"))
}

pub(crate) fn regler(conn: &Connection, base: &Path, port: u16) {
    parametres::enregistrer(
        conn,
        base,
        ParametresEmail {
            serveur: Some("127.0.0.1".into()),
            port: port as i64,
            securite: "aucune".into(),
            expediteur_email: Some("contact@atelier-du-chene.fr".into()),
            expediteur_nom: Some("Atelier du Chêne".into()),
            copie_a_moi: true,
            signature: "L'équipe de {entreprise}".into(),
            ..Default::default()
        },
        None,
    )
    .unwrap();
}

fn client_avec_email(conn: &mut Connection) -> i64 {
    crate::clients::repo::creer(
        conn,
        SaisieClient {
            nom: Some("Durand".into()),
            civilite: Some(crate::tiers::Civilite::Madame),
            email: Some("Durand@Exemple.fr".into()),
            adresse: Some(Adresse { ligne1: Some("3 rue Neuve".into()), code_postal: Some("69002".into()), ville: Some("Lyon".into()), ..Default::default() }),
            ..Default::default()
        },
    )
    .unwrap()
    .id
}

#[test]
fn variables_des_modeles() {
    let mut v = HashMap::new();
    v.insert("numero", "FA2026-0001".to_string());
    v.insert("entreprise", "Atelier du Chêne".to_string());
    assert_eq!(modeles::resoudre("Facture {numero} – {entreprise}", &v), "Facture FA2026-0001 – Atelier du Chêne");
    assert_eq!(modeles::resoudre("{formule} merci", &v), " merci", "variable sans valeur");
    assert!(modeles::verifier("Bonjour {inconnu}", "corps").unwrap_err().to_string().contains("{inconnu}"));
    assert!(modeles::verifier("Bonjour {numero", "corps").is_err());
    let conn = ouvrir_en_memoire();
    let liste = modeles::lister(&conn, crate::i18n::Langue::Fr).unwrap();
    assert_eq!(liste.iter().filter(|m| m.par_defaut).count(), 7, "un modèle par défaut par type, achats compris");
    for m in &liste {
        modeles::verifier(&m.objet, "objet").unwrap();
        modeles::verifier(&m.corps, "corps").unwrap();
    }
}

#[test]
fn un_seul_modele_par_defaut_par_type() {
    let mut conn = ouvrir_en_memoire();
    let id = modeles::enregistrer(
        &mut conn,
        ModeleEmail { nom: "Relance douce".into(), type_document: Some("facture".into()), objet: "Facture {numero}".into(), corps: "{formule}".into(), par_defaut: true, actif: true, ..Default::default() },
    )
    .unwrap();
    let defauts: Vec<i64> = modeles::du_type(&conn, "facture").unwrap().into_iter().filter(|m| m.par_defaut).filter_map(|m| m.id).collect();
    assert_eq!(defauts, [id]);
    assert!(modeles::enregistrer(&mut conn, ModeleEmail { nom: "X".into(), objet: "{x}".into(), corps: "c".into(), actif: true, ..Default::default() }).is_err());
}

#[test]
fn reglages_et_mot_de_passe_dans_le_coffre() {
    coffre::pour_les_tests();
    let conn = ouvrir_en_memoire();
    let base = chemin("reglages");
    let saisie = ParametresEmail {
        serveur: Some("smtp.exemple.fr".into()),
        port: 465,
        securite: "aucune".into(),
        utilisateur: Some("contact@exemple.fr".into()),
        expediteur_email: Some("contact@exemple.fr".into()),
        ..Default::default()
    };
    // Sans chiffrement : seulement vers ce poste.
    assert!(matches!(
        parametres::enregistrer(&conn, &base, saisie.clone(), None).unwrap_err(),
        crate::error::AppError::Validation { champ, .. } if champ == "securite"
    ));
    let saisie = ParametresEmail { securite: "ssl".into(), ..saisie };
    let p = parametres::enregistrer(&conn, &base, saisie.clone(), Some("secret".into())).unwrap();
    assert!(p.mot_de_passe_enregistre && p.configure);
    let enregistre: Option<String> = conn.query_row("SELECT group_concat(coalesce(serveur, '') || coalesce(utilisateur, '')) FROM parametres_email", [], |r| r.get(0)).unwrap();
    assert!(!enregistre.unwrap_or_default().contains("secret"), "jamais dans la base");
    // Gardé sans nouvelle saisie ; suit le changement de serveur ; effacé à la demande.
    let p = parametres::enregistrer(&conn, &base, saisie.clone(), None).unwrap();
    assert_eq!(parametres::mot_de_passe(&p, &base).unwrap().as_deref(), Some("secret"));
    let ailleurs = ParametresEmail { serveur: Some("ssl0.ovh.net".into()), ..saisie.clone() };
    let p = parametres::enregistrer(&conn, &base, ailleurs.clone(), None).unwrap();
    assert_eq!(parametres::mot_de_passe(&p, &base).unwrap().as_deref(), Some("secret"));
    assert!(coffre::lire(&coffre::cle("smtp.exemple.fr", "contact@exemple.fr", &base)).unwrap().is_none(), "ancienne clé effacée");
    assert!(parametres::mot_de_passe(&p, &chemin("autre-base")).unwrap().is_none(), "propre à la base");
    let p = parametres::enregistrer(&conn, &base, ailleurs, Some(String::new())).unwrap();
    assert!(!p.mot_de_passe_enregistre);
}

#[test]
fn envoi_d_une_facture_et_d_une_commande() {
    coffre::pour_les_tests();
    let (port, recus) = puits();
    let mut conn = ouvrir_en_memoire();
    let base = chemin("envoi");
    societe_complete(&conn);
    regler(&conn, &base, port);
    let t20 = taux(&conn, 2000);
    let client = client_avec_email(&mut conn);
    let f = repo::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Table en chêne", 1_000, 9_000_000, t20)])).unwrap();
    let f = emettre(&mut conn, f.id).unwrap();

    // Boîte d'envoi : destinataire (email du client), modèle de facture rempli.
    let prep = envoi::preparer(&conn, &base, f.id, None).unwrap();
    assert_eq!(prep.a, "durand@exemple.fr");
    assert!(prep.configure && prep.fige);
    let numero = f.numero.clone().unwrap();
    assert_eq!(prep.objet, format!("Facture {numero} – Atelier du Chêne EI"), "nom légal d'une entreprise individuelle");
    assert!(prep.corps.starts_with("Bonjour Madame Durand,"), "{}", prep.corps);
    assert!(prep.corps.contains("1 080,00 €") || prep.corps.contains("1\u{202f}080,00 €"), "{}", prep.corps);
    assert!(prep.corps.ends_with("L'équipe de Atelier du Chêne EI"), "{}", prep.corps);

    let saisie = SaisieEnvoi { a: prep.a.clone(), cc: "compta@exemple.fr".into(), objet: prep.objet.clone(), corps: prep.corps.clone() };
    let pret = envoi::preparer_message(&conn, &base, f.id, &saisie).unwrap();
    envoi::envoyer(&pret.canal).unwrap();
    envoi::journaliser(&mut conn, &pret, None).unwrap();
    let recu = recus.recv_timeout(Duration::from_secs(10)).expect("message reçu");
    assert_eq!(recu.rcpt, ["durand@exemple.fr", "compta@exemple.fr", "contact@atelier-du-chene.fr"], "à, copie, copie cachée");
    assert!(recu.contenu.contains("To: durand@exemple.fr"));
    assert!(!recu.contenu.contains("Bcc:"), "copie cachée hors des en-têtes");
    let fige = fichiers::fige(&conn, f.id).unwrap().unwrap();
    assert_eq!(fichiers::empreinte(&piece_jointe(&recu.contenu)), fige.0.sha256, "l'original figé est envoyé");
    let journal = envoi::lister(&conn, f.id).unwrap();
    assert_eq!((journal.len(), journal[0].statut.as_str()), (1, "envoye"));
    assert_eq!(fichiers::lister(&conn, f.id).unwrap().len(), 1, "pas de nouvelle version d'une facture émise");
    let actions: Vec<String> =
        crate::commun::audit::historique(&conn, "facture", f.id).unwrap().into_iter().filter_map(|e| e.details.and_then(|d| d["action"].as_str().map(String::from))).collect();
    assert!(actions.contains(&"envoyer_email".to_string()), "{actions:?}");

    // Une commande : la version envoyée est archivée.
    let c = commande_de_menuiseries(&mut conn);
    let saisie = SaisieEnvoi { a: "achats@club-voile.fr".into(), cc: String::new(), objet: "Votre commande".into(), corps: "Bonjour".into() };
    let pret = envoi::preparer_message(&conn, &base, c.id, &saisie).unwrap();
    envoi::envoyer(&pret.canal).unwrap();
    envoi::journaliser(&mut conn, &pret, None).unwrap();
    recus.recv_timeout(Duration::from_secs(10)).expect("commande reçue");
    let versions = fichiers::lister(&conn, c.id).unwrap();
    assert_eq!((versions.len(), versions[0].origine.as_str()), (1, "envoi"));

    // Adresse invalide, puis serveur arrêté : échec en français, inscrit au journal.
    let invalide = SaisieEnvoi { a: "pas une adresse".into(), ..saisie.clone() };
    assert!(envoi::preparer_message(&conn, &base, c.id, &invalide).is_err());
    let libre = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    regler(&conn, &base, libre);
    let pret = envoi::preparer_message(&conn, &base, c.id, &saisie).unwrap();
    let erreur = envoi::envoyer(&pret.canal).unwrap_err();
    assert!(erreur.contains("Connexion refusée"), "{erreur}");
    envoi::journaliser(&mut conn, &pret, Some(&erreur)).unwrap();
    let journal = envoi::lister(&conn, c.id).unwrap();
    assert_eq!((journal[0].statut.as_str(), journal[0].erreur.as_deref()), ("echec", Some(erreur.as_str())));
    assert!(conn.execute("DELETE FROM envois_email", []).is_err(), "journal inaltérable");
}

#[test]
fn microsoft_graph_coffre_envoi_sendmail_upload_session_et_erreurs() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::sync::{Arc, Mutex};
    use std::thread;

    use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
    use serde_json::{Value, json};

    use super::graph::{self, ConfigMicrosoftGraphSaisie, MessageGraph, PointsAccesGraph, SecretsGraph};

    coffre::pour_les_tests();
    let conn = ouvrir_en_memoire();
    let base = chemin("msgraph");

    // 1. Config Entra ID + isolation des jetons dans le coffre
    let etat = graph::enregistrer_config(
        &conn,
        &base,
        &ConfigMicrosoftGraphSaisie {
            client_id: Some("11111111-2222-3333-4444-555555555555".into()),
            tenant_id: Some("common".into()),
            effacer_config: false,
        },
    )
    .unwrap();
    assert!(etat.configure && !etat.connecte);
    assert_eq!(etat.tenant_id, "common");

    let secrets = SecretsGraph {
        refresh_token: Some("ms-refresh-secret".into()),
        access_token: None,
        expire_le: None,
    };
    graph::ecrire_secrets(&base, &secrets).unwrap();
    let pref_brut: String = conn
        .query_row("SELECT valeur FROM preferences WHERE cle = 'email.graph'", [], |r| r.get(0))
        .unwrap();
    assert!(!pref_brut.contains("ms-refresh-secret"), "aucun jeton dans SQLite");
    assert!(graph::lire_secrets(&chemin("autre-base-ms")).unwrap().refresh_token.is_none());

    // 2. Serveur HTTP mock Microsoft Entra ID + Graph API
    #[derive(Default)]
    struct MockMs {
        dernier_sendmail: Option<Value>,
        morceaux_upload: Vec<u8>,
        draft_envoye: bool,
        forcer_statut: Option<u16>,
    }
    let mock = Arc::new(Mutex::new(MockMs::default()));
    let mock_srv = Arc::clone(&mock);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let base_url = format!("http://127.0.0.1:{port}");
    let base_srv = base_url.clone();

    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut ligne = String::new();
            if reader.read_line(&mut ligne).unwrap_or(0) == 0 {
                continue;
            }
            let mut parts = ligne.split_whitespace();
            let methode = parts.next().unwrap_or("").to_string();
            let cible = parts.next().unwrap_or("").to_string();
            let mut cl = 0usize;
            loop {
                let mut h = String::new();
                if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" || h == "\n" {
                    break;
                }
                if let Some((k, v)) = h.split_once(':') {
                    if k.eq_ignore_ascii_case("content-length") {
                        cl = v.trim().parse().unwrap_or(0);
                    }
                }
            }
            let mut corps = vec![0u8; cl];
            if cl > 0 {
                let _ = reader.read_exact(&mut corps);
            }

            let mut st = mock_srv.lock().unwrap();
            let (statut, rep_corps) = if let Some(code) = st.forcer_statut {
                if !cible.contains("/oauth2/v2.0/token") {
                    (format!("{code} Error"), json!({"error":{"code":"ErrorAccessDenied"}}).to_string())
                } else {
                    ("200 OK".into(), json!({"access_token":"ms-tok","expires_in":3600}).to_string())
                }
            } else if methode == "POST" && cible.ends_with("/oauth2/v2.0/token") {
                ("200 OK".into(), json!({"access_token":"ms-tok","expires_in":3600,"refresh_token":"ms-refresh-2"}).to_string())
            } else if methode == "GET" && cible.starts_with("/v1.0/me") {
                ("200 OK".into(), json!({"displayName":"Jean Atelier","mail":"jean@outlook.fr"}).to_string())
            } else if methode == "POST" && cible == "/v1.0/me/sendMail" {
                st.dernier_sendmail = serde_json::from_slice(&corps).ok();
                ("202 Accepted".into(), String::new())
            } else if methode == "POST" && cible == "/v1.0/me/messages" {
                ("201 Created".into(), json!({"id":"draft-42"}).to_string())
            } else if methode == "POST" && cible == "/v1.0/me/messages/draft-42/attachments/createUploadSession" {
                ("200 OK".into(), json!({"uploadUrl": format!("{base_srv}/upload/draft-42")}).to_string())
            } else if methode == "PUT" && cible == "/upload/draft-42" {
                st.morceaux_upload.extend_from_slice(&corps);
                ("200 OK".into(), json!({}).to_string())
            } else if methode == "POST" && cible == "/v1.0/me/messages/draft-42/send" {
                st.draft_envoye = true;
                ("202 Accepted".into(), String::new())
            } else {
                ("404 Not Found".into(), String::new())
            };

            let rep = format!(
                "HTTP/1.1 {statut}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{rep_corps}",
                rep_corps.len()
            );
            let _ = stream.write_all(rep.as_bytes());
            let _ = stream.flush();
        }
    });

    let points = PointsAccesGraph {
        auth_base: base_url.clone(),
        graph_base: format!("{base_url}/v1.0"),
    };

    // 3. Rafraîchissement + lecture profil + envoi standard sendMail avec PDF
    let pdf_octets = b"%PDF-1.7 facture-test".to_vec();
    let msg = MessageGraph {
        a: vec!["client@exemple.fr".into()],
        cc: vec!["compta@exemple.fr".into()],
        cci: vec!["jean@outlook.fr".into()],
        repondre_a: Some("contact@atelier.fr".into()),
        objet: "Facture FA2026-0001".into(),
        corps: "Bonjour,\nVeuillez trouver votre facture.".into(),
        pieces_jointes: vec![("Facture_FA2026-0001.pdf".into(), pdf_octets.clone())],
    };
    graph::envoyer_avec_rafraichissement(&points, &base, "common", "11111111-2222-3333-4444-555555555555", &secrets, &msg).unwrap();

    // Le refresh_token rotatif est persisté dans le coffre
    assert_eq!(graph::lire_secrets(&base).unwrap().refresh_token.as_deref(), Some("ms-refresh-2"));

    let envoye = mock.lock().unwrap().dernier_sendmail.clone().expect("sendMail reçu");
    assert_eq!(envoye["saveToSentItems"], json!(true));
    assert_eq!(envoye["message"]["toRecipients"][0]["emailAddress"]["address"], "client@exemple.fr");
    assert_eq!(envoye["message"]["ccRecipients"][0]["emailAddress"]["address"], "compta@exemple.fr");
    assert_eq!(envoye["message"]["bccRecipients"][0]["emailAddress"]["address"], "jean@outlook.fr");
    assert_eq!(envoye["message"]["replyTo"][0]["emailAddress"]["address"], "contact@atelier.fr");
    let pj_b64 = envoye["message"]["attachments"][0]["contentBytes"].as_str().unwrap();
    assert_eq!(BASE64.decode(pj_b64).unwrap(), pdf_octets);

    // Profil /me
    let agent = crate::commun::oauth::agent_http(10);
    let (nom, email) = graph::lire_profil(&agent, &points, "ms-tok").unwrap();
    assert_eq!((nom.as_deref(), email.as_deref()), (Some("Jean Atelier"), Some("jean@outlook.fr")));

    // 4. Flux pièce jointe volumineuse (seuil abaissé à 5 octets pour le test)
    graph::envoyer_mail(&agent, &points, "ms-tok", &msg, 5).unwrap();
    assert!(mock.lock().unwrap().draft_envoye);
    assert_eq!(mock.lock().unwrap().morceaux_upload, pdf_octets);

    // 5. Erreurs HTTP 401 et 403 traduites en français
    mock.lock().unwrap().forcer_statut = Some(401);
    let e401 = graph::envoyer_mail(&agent, &points, "ms-tok", &msg, 1024).unwrap_err();
    assert!(e401.contains("expirée"), "{e401}");

    mock.lock().unwrap().forcer_statut = Some(403);
    let e403 = graph::envoyer_mail(&agent, &points, "ms-tok", &msg, 1024).unwrap_err();
    assert!(e403.contains("Mail.Send"), "{e403}");
}
