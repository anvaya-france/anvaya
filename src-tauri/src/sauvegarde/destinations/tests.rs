//! Destinations hors site : saisie, coffre, envoi chiffré, rotation, archives, panne et reprise,
//! empreinte du serveur, restauration (serveur en mémoire, aucun réseau).

use std::fs;
use std::path::{Path, PathBuf};

use super::model::{Protocole, SaisieDestination};
use super::transport::faux::Faux;
use super::*;
use crate::db::ouvrir_en_memoire;
use crate::sauvegarde::gdrive::coffre::{self as coffre_drive, SecretsGdrive};

const PHRASE: &str = "une phrase secrète assez longue";

struct Dossier(PathBuf);

impl Dossier {
    fn new(nom: &str) -> Self {
        let d = std::env::temp_dir().join(format!("anvaya-destinations-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Dossier(d)
    }
}

impl Drop for Dossier {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn avec_phrase(chemin_base: &Path) {
    coffre_drive::ecrire_secrets(chemin_base, &SecretsGdrive { phrase_chiffrement: Some(PHRASE.into()), ..Default::default() }).unwrap();
}

fn saisie() -> SaisieDestination {
    SaisieDestination {
        nom: "Cabinet Durand".into(),
        protocole: Some(Protocole::Sftp),
        hote: "sftp.cabinet-durand.fr".into(),
        utilisateur: "atelier".into(),
        dossier: "/depots/".into(),
        sauvegardes: true,
        archives: true,
        conserver: Some(2),
        mot_de_passe: Some("secret".into()),
        empreinte_serveur: Some("SHA256:serveur".into()),
        ..Default::default()
    }
}

#[test]
fn saisie_controlee_et_secrets_dans_le_coffre() {
    crate::email::coffre::pour_les_tests();
    let d = Dossier::new("saisie");
    let base = d.0.join("anvaya.db");
    let conn = ouvrir_en_memoire();

    // Sans phrase secrète, pas de sauvegardes (elles partent toujours chiffrées) ; les archives, oui.
    let e = enregistrer(&conn, &base, &saisie()).unwrap_err();
    assert!(e.to_string().contains("chiffrées"), "{e}");
    let archives = enregistrer(&conn, &base, &SaisieDestination { sauvegardes: false, ..saisie() }).unwrap();
    assert_eq!(archives.destination.port, 22, "port SFTP par défaut");
    assert_eq!(archives.destination.dossier, "/depots");
    supprimer(&conn, &base, &archives.destination.id).unwrap();

    avec_phrase(&base);
    assert!(enregistrer(&conn, &base, &SaisieDestination { dossier: "depots".into(), ..saisie() }).is_err(), "dossier relatif");
    assert!(enregistrer(&conn, &base, &SaisieDestination { dossier: "/a/../b".into(), ..saisie() }).is_err(), "remontée");
    assert!(enregistrer(&conn, &base, &SaisieDestination { sauvegardes: false, archives: false, ..saisie() }).is_err(), "rien à envoyer");
    assert!(enregistrer(&conn, &base, &SaisieDestination { mot_de_passe: None, ..saisie() }).is_err(), "ni mot de passe ni clé");
    let ftps = SaisieDestination { protocole: Some(Protocole::Ftps), cle_privee: Some(base.to_string_lossy().into()), ..saisie() };
    assert!(enregistrer(&conn, &base, &ftps).is_err(), "une clé ne sert qu'en SFTP");
    let implicite = enregistrer(&conn, &base, &SaisieDestination { protocole: Some(Protocole::Ftps), ftps_implicite: true, ..saisie() }).unwrap();
    assert_eq!(implicite.destination.port, 990);

    let e = enregistrer(&conn, &base, &saisie()).unwrap();
    assert!(e.mot_de_passe_enregistre);
    let prefs: String = conn.query_row("SELECT valeur FROM preferences WHERE cle = 'sauvegarde.destinations'", [], |r| r.get(0)).unwrap();
    assert!(!prefs.contains("secret"), "aucun mot de passe dans la base");
    assert_eq!(lire_secrets(&base, &e.destination.id).unwrap().mot_de_passe.as_deref(), Some("secret"));

    // Modifier sans retaper le mot de passe le garde ; changer de serveur oublie l'empreinte.
    let modif = SaisieDestination { id: Some(e.destination.id.clone()), mot_de_passe: None, empreinte_serveur: None, ..saisie() };
    let m = enregistrer(&conn, &base, &modif).unwrap();
    assert!(m.mot_de_passe_enregistre);
    assert_eq!(m.destination.empreinte_serveur.as_deref(), Some("SHA256:serveur"));
    let ailleurs = enregistrer(&conn, &base, &SaisieDestination { hote: "autre.fr".into(), ..modif }).unwrap();
    assert_eq!(ailleurs.destination.empreinte_serveur, None);

    supprimer(&conn, &base, &e.destination.id).unwrap();
    assert!(lire_secrets(&base, &e.destination.id).unwrap().mot_de_passe.is_none(), "secrets retirés du coffre");
}

/// Une base avec une destination enregistrée et la phrase hors site.
fn preparer(nom: &str) -> (Dossier, PathBuf, rusqlite::Connection) {
    crate::email::coffre::pour_les_tests();
    let d = Dossier::new(nom);
    let base = d.0.join("anvaya.db");
    avec_phrase(&base);
    let conn = ouvrir_en_memoire();
    enregistrer(&conn, &base, &saisie()).unwrap();
    (d, base, conn)
}

fn envoyer_tout(conn: &rusqlite::Connection, base: &Path, faux: &Faux, tmp: &Path) -> BilanEnvoi {
    let phrase = phrase_hors_site(base);
    let resultats: Vec<Resultat1> = a_envoyer(conn, base).unwrap().iter().map(|e| executer(faux, e, phrase.as_deref(), "Atelier du Chêne", tmp, DELAI)).collect();
    noter(conn, &resultats).unwrap()
}

#[test]
fn sauvegardes_chiffrees_rotation_et_archives() {
    let (d, base, conn) = preparer("envoi");
    let faux = Faux::nouveau("SHA256:serveur");
    let mut originaux = Vec::new();
    for i in 1..=3 {
        let f = d.0.join(format!("auto-2026-12-2{i}-120000.sqlite"));
        fs::write(&f, format!("base {i}")).unwrap();
        originaux.push(f.clone());
        assert_eq!(mettre_en_attente(&conn, &base, &f).unwrap(), 1);
        let b = envoyer_tout(&conn, &base, &faux, &d.0);
        assert_eq!((b.envoyes, b.en_attente), (1, 0), "{:?}", b.erreurs);
    }
    // Rotation à 2 ; noms datés, chiffrés, dans le dossier de la société.
    let presentes = faux.noms("/depots/atelier-du-chene/sauvegardes/");
    assert_eq!(presentes, ["/depots/atelier-du-chene/sauvegardes/auto-2026-12-22-120000.sqlite.age", "/depots/atelier-du-chene/sauvegardes/auto-2026-12-23-120000.sqlite.age"]);
    // Le fichier distant est un age que seule la phrase ouvre.
    let chiffre = d.0.join("distant.age");
    fs::write(&chiffre, faux.0.lock().unwrap().fichiers[&presentes[1]].clone()).unwrap();
    assert!(chiffrement::est_fichier_chiffre(&chiffre).unwrap());
    let clair = d.0.join("clair.sqlite");
    chiffrement::dechiffrer_fichier(&chiffre, &clair, PHRASE).unwrap();
    assert_eq!(fs::read_to_string(&clair).unwrap(), "base 3");
    assert!(chiffrement::dechiffrer_fichier(&chiffre, &clair, "mauvaise phrase de passe").is_err());

    // Une archive fiscale part en clair, et n'est jamais supprimée par la rotation.
    let archive = d.0.join("archive-fiscale-2026-01-01-2026-12-31.zip");
    fs::write(&archive, b"PK archive").unwrap();
    mettre_en_attente(&conn, &base, &archive).unwrap();
    envoyer_tout(&conn, &base, &faux, &d.0);
    let f4 = d.0.join("auto-2026-12-24-120000.sqlite");
    fs::write(&f4, "base 4").unwrap();
    mettre_en_attente(&conn, &base, &f4).unwrap();
    envoyer_tout(&conn, &base, &faux, &d.0);
    assert_eq!(faux.noms("/depots/atelier-du-chene/archives-fiscales/"), ["/depots/atelier-du-chene/archives-fiscales/archive-fiscale-2026-01-01-2026-12-31.zip"]);
    assert_eq!(faux.0.lock().unwrap().fichiers["/depots/atelier-du-chene/archives-fiscales/archive-fiscale-2026-01-01-2026-12-31.zip"], b"PK archive");
    assert_eq!(faux.noms("/depots/atelier-du-chene/sauvegardes/").len(), 2);
    assert!(faux.noms("").iter().all(|n| !n.ends_with(".part")), "aucun fichier partiel laissé");
    // Le dépôt de l'archive est tracé ; la destination note son dernier envoi.
    let traces: i64 = conn.query_row("SELECT count(*) FROM journal_audit WHERE entite = 'archive_fiscale'", [], |r| r.get(0)).unwrap();
    assert_eq!(traces, 1);
    let dest = &lire(&conn).unwrap()[0];
    assert!(dest.derniere_synchro.is_some() && dest.derniere_erreur.is_none() && dest.en_attente.is_empty());

    // Restauration : la sauvegarde téléchargée se déchiffre.
    let s = lire_secrets(&base, &dest.id).unwrap();
    let liste = lister_distantes(&faux, dest, &s, "Atelier du Chêne").unwrap();
    assert_eq!(liste[0].nom, "auto-2026-12-24-120000.sqlite.age");
    assert!(liste[0].chiffree);
    let local = d.0.join("telecharge.age");
    telecharger(&faux, dest, &s, "Atelier du Chêne", &liste[0].nom, &local).unwrap();
    chiffrement::dechiffrer_fichier(&local, &clair, PHRASE).unwrap();
    assert_eq!(fs::read_to_string(&clair).unwrap(), "base 4");
    assert!(telecharger(&faux, dest, &s, "Atelier du Chêne", "../../etc/passwd", &local).is_err());
}

#[test]
fn panne_puis_reprise_et_serveur_qui_change() {
    let (d, base, conn) = preparer("panne");
    let faux = Faux::nouveau("SHA256:serveur");
    faux.0.lock().unwrap().panne = true;
    let f = d.0.join("auto-2026-12-21-120000.sqlite");
    fs::write(&f, "base").unwrap();
    mettre_en_attente(&conn, &base, &f).unwrap();
    let b = envoyer_tout(&conn, &base, &faux, &d.0);
    assert_eq!((b.envoyes, b.en_attente, b.erreurs.len()), (0, 1, 1));
    assert!(lire(&conn).unwrap()[0].derniere_erreur.is_some());

    // Le serveur revient : la sauvegarde en attente part.
    faux.0.lock().unwrap().panne = false;
    let b = envoyer_tout(&conn, &base, &faux, &d.0);
    assert_eq!((b.envoyes, b.en_attente), (1, 0));
    assert!(lire(&conn).unwrap()[0].derniere_erreur.is_none());

    // Le serveur présente une autre empreinte : rien ne part.
    faux.0.lock().unwrap().empreinte = "SHA256:intrus".into();
    let f2 = d.0.join("auto-2026-12-22-120000.sqlite");
    fs::write(&f2, "base 2").unwrap();
    mettre_en_attente(&conn, &base, &f2).unwrap();
    let avant = faux.noms("").len();
    let b = envoyer_tout(&conn, &base, &faux, &d.0);
    assert_eq!((b.envoyes, b.en_attente), (0, 1));
    assert!(b.erreurs[0].contains("SHA256:intrus"), "{:?}", b.erreurs);
    assert_eq!(faux.noms("").len(), avant);

    // Une sauvegarde locale supprimée entre-temps (rotation locale) n'attend plus.
    fs::remove_file(&f2).unwrap();
    faux.0.lock().unwrap().empreinte = "SHA256:serveur".into();
    let b = envoyer_tout(&conn, &base, &faux, &d.0);
    assert_eq!(b.en_attente, 0);
}

#[test]
fn premiere_connexion_et_test() {
    crate::email::coffre::pour_les_tests();
    let d = Dossier::new("test");
    let base = d.0.join("anvaya.db");
    avec_phrase(&base);
    let conn = ouvrir_en_memoire();
    let faux = Faux::nouveau("SHA256:nouveau");

    // Sans empreinte confirmée, le test la montre ; rien ne part tant qu'elle n'est pas confirmée.
    let e = enregistrer(&conn, &base, &SaisieDestination { empreinte_serveur: None, ..saisie() }).unwrap();
    let s = lire_secrets(&base, &e.destination.id).unwrap();
    let t = tester(&faux, &e.destination, &s, "Atelier du Chêne", &d.0).unwrap();
    assert_eq!((t.empreinte.as_deref(), t.connue), (Some("SHA256:nouveau"), false));
    assert!(faux.0.lock().unwrap().dossiers.contains(&"/depots/atelier-du-chene".to_string()));
    assert!(faux.noms("").is_empty(), "le fichier témoin est retiré");
    let f = d.0.join("auto-2026-12-21-120000.sqlite");
    fs::write(&f, "base").unwrap();
    mettre_en_attente(&conn, &base, &f).unwrap();
    let b = envoyer_tout(&conn, &base, &faux, &d.0);
    assert_eq!(b.envoyes, 0);
    assert!(b.erreurs[0].contains("empreinte"), "{:?}", b.erreurs);

    // Confirmée : le test la reconnaît, l'envoi part.
    let e = enregistrer(&conn, &base, &SaisieDestination { id: Some(e.destination.id.clone()), empreinte_serveur: Some("SHA256:nouveau".into()), mot_de_passe: None, ..saisie() }).unwrap();
    assert!(tester(&faux, &e.destination, &s, "Atelier du Chêne", &d.0).unwrap().connue);
    assert_eq!(envoyer_tout(&conn, &base, &faux, &d.0).envoyes, 1);
}

#[test]
fn dossier_de_la_societe() {
    let d = depuis_saisie(&SaisieDestination { dossier: "/".into(), ..saisie() }, None, true).unwrap();
    assert_eq!(dossier_societe(&d, "SARL Les Tilleuls & Fils"), "/sarl-les-tilleuls-fils");
    let d = depuis_saisie(&saisie(), None, true).unwrap();
    assert_eq!(dossier_societe(&d, "Atelier du Chêne"), "/depots/atelier-du-chene");
}

// ---------------------------------------------------------------------------
// Vrais serveurs (pas dans la suite) : `cargo test --lib destinations::tests::reel -- --ignored --nocapture`
// ---------------------------------------------------------------------------

fn destination_reelle(protocole: Protocole, hote: &str, port: u16, implicite: bool, utilisateur: &str, dossier: &str) -> Destination {
    let mut d = depuis_saisie(
        &SaisieDestination {
            nom: "essai".into(),
            protocole: Some(protocole),
            hote: hote.into(),
            port: Some(port),
            ftps_implicite: implicite,
            utilisateur: utilisateur.into(),
            dossier: dossier.into(),
            archives: true,
            ..Default::default()
        },
        None,
        true,
    )
    .unwrap();
    d.empreinte_serveur = None;
    d
}

/// Serveur public de test de Rebex (lecture seule, compte « demo ») : connexion, empreinte,
/// authentification, liste et téléchargement, en SFTP et en FTPS explicite et implicite.
#[test]
#[ignore]
fn reel_serveur_public_rebex() {
    let tmp = Dossier::new("rebex");
    let s = Secrets { mot_de_passe: Some("password".into()), phrase_cle: None };
    for (protocole, port, implicite) in [(Protocole::Sftp, 22, false), (Protocole::Ftps, 21, false), (Protocole::Ftps, 990, true)] {
        let d = destination_reelle(protocole, "test.rebex.net", port, implicite, "demo", "/");
        let mut session = match transport::Reseau.connecter(&d, &s, &Epinglage::Decouvrir, DELAI) {
            Ok(x) => x,
            Err(e) => panic!("{protocole:?} {port} : {e}"),
        };
        let (empreinte, reconnu) = session.empreinte();
        println!("{protocole:?} port {port} : empreinte {empreinte:?}, reconnue par une autorité : {reconnu}");
        let liste = session.lister("/pub/example").unwrap();
        println!("  {} fichiers, ex. {:?}", liste.len(), liste.iter().take(3).map(|f| (&f.nom, f.taille, &f.date)).collect::<Vec<_>>());
        assert!(liste.iter().any(|f| f.nom == "readme.txt"));
        let local = tmp.0.join(format!("readme-{port}.txt"));
        session.telecharger("/pub/example/readme.txt", &local).unwrap();
        assert!(fs::metadata(&local).unwrap().len() > 0);
        drop(session);
        // Une autre empreinte épinglée : refus.
        let refus = transport::Reseau.connecter(&d, &s, &Epinglage::Verifier("SHA256:autre".into()), DELAI);
        if !reconnu {
            assert!(refus.is_err_and(|e| e.to_string().contains("empreinte")), "{protocole:?} {port}");
        }
        // La bonne empreinte : accepté.
        if let Some(e) = empreinte {
            assert!(transport::Reseau.connecter(&d, &s, &Epinglage::Verifier(e), DELAI).is_ok());
        }
    }
}

/// Un serveur à soi, en écriture : `ANVAYA_TEST_DESTINATION=sftp://user:mdp@hote:22/dossier`
/// (ou `ftps://`, `ftpsi://` pour le FTPS implicite).
#[test]
#[ignore]
fn reel_serveur_en_ecriture() {
    let Ok(url) = std::env::var("ANVAYA_TEST_DESTINATION") else { return };
    let (schema, reste) = url.split_once("://").unwrap();
    let (identite, reste) = reste.split_once('@').unwrap();
    let (utilisateur, mdp) = identite.split_once(':').unwrap();
    let (hote_port, dossier) = reste.split_once('/').map(|(h, d)| (h, format!("/{d}"))).unwrap_or((reste, "/".into()));
    let (hote, port) = hote_port.split_once(':').map(|(h, p)| (h, p.parse().unwrap())).unwrap_or((hote_port, 0));
    let (protocole, implicite) = match schema {
        "sftp" => (Protocole::Sftp, false),
        "ftps" => (Protocole::Ftps, false),
        _ => (Protocole::Ftps, true),
    };
    let port = if port == 0 { if protocole == Protocole::Sftp { 22 } else if implicite { 990 } else { 21 } } else { port };
    let mut d = destination_reelle(protocole, hote, port, implicite, utilisateur, &dossier);
    let s = Secrets { mot_de_passe: Some(mdp.into()), phrase_cle: None };
    let tmp = Dossier::new("ecriture");
    let t = tester(&transport::Reseau, &d, &s, "Essai anvaya", &tmp.0).unwrap();
    println!("empreinte {:?}, connue {}", t.empreinte, t.connue);
    d.empreinte_serveur = t.empreinte;
    d.conserver = 1;
    crate::email::coffre::pour_les_tests();
    let base = tmp.0.join("anvaya.db");
    avec_phrase(&base);
    for i in 1..=2 {
        let f = tmp.0.join(format!("auto-2026-12-2{i}-120000.sqlite"));
        fs::write(&f, format!("base {i}")).unwrap();
        d.en_attente = vec![f.to_string_lossy().into()];
        let r = executer(&transport::Reseau, &Envoi { destination: d.clone(), secrets: s.clone() }, Some(PHRASE), "Essai anvaya", &tmp.0, DELAI);
        assert!(r.erreur.is_none(), "{:?}", r.erreur);
    }
    let liste = lister_distantes(&transport::Reseau, &d, &s, "Essai anvaya").unwrap();
    assert_eq!(liste.len(), 1, "rotation à 1 : {liste:?}");
    let local = tmp.0.join("retour.age");
    telecharger(&transport::Reseau, &d, &s, "Essai anvaya", &liste[0].nom, &local).unwrap();
    let clair = tmp.0.join("retour.sqlite");
    chiffrement::dechiffrer_fichier(&local, &clair, PHRASE).unwrap();
    assert_eq!(fs::read_to_string(&clair).unwrap(), "base 2");
}
