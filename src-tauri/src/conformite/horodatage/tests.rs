//! Horodatage chez des tiers : réglage, demandes, réseau simulé, scellement des jetons,
//! vérification et archive (aucun appel réseau réel).

use std::cell::RefCell;
use std::collections::HashMap;

use rusqlite::Connection;
use serde_json::json;
use sha2::{Digest, Sha256};

use super::ots::{self, Attestation, Op, Preuve};
use super::rfc3161::tests::reponse as reponse_tsa;
use super::*;
use crate::conformite::cles::hex;
use crate::conformite::scellement;
use crate::db::ouvrir_en_memoire;
use crate::ventes::tests::societe_complete;

fn base() -> Connection {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    scellement::a_l_ouverture(&mut conn).unwrap();
    conn
}

fn types(conn: &Connection) -> Vec<String> {
    conn.prepare("SELECT type FROM journal_scelle ORDER BY numero").unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

fn lignes(conn: &Connection) -> Vec<(String, String, i64)> {
    conn.prepare("SELECT service, etat, tentatives FROM horodatages ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

/// Un faux réseau : une autorité RFC 3161, des calendriers OpenTimestamps et un explorateur
/// Bitcoin, ou une panne. Chaque appel est noté.
#[derive(Default)]
struct FauxReseau {
    panne: bool,
    /// Bloc Bitcoin servi par les calendriers après mise à niveau.
    bloc: Option<u64>,
    /// Racine de Merkle (affichage des explorateurs) servie pour ce bloc ; `None` : la bonne.
    racine_fausse: bool,
    appels: RefCell<Vec<String>>,
    /// Racine attendue par la preuve, retenue pour servir l'explorateur.
    racines: RefCell<HashMap<u64, Vec<u8>>>,
}

/// Ce que l'ajout des calendriers de test produit, puis le bloc (préfixe 0xaa, SHA-256).
fn complement(bloc: u64) -> Preuve {
    Preuve { attestations: vec![], ops: vec![(Op::Prefixe(vec![0xaa]), Preuve { attestations: vec![], ops: vec![(Op::Sha256, Preuve { attestations: vec![Attestation::Bitcoin(bloc)], ops: vec![] })] })] }
}

impl Http for FauxReseau {
    fn post(&self, url: &str, _type: &str, _accepte: &str, corps: &[u8]) -> Result<Vec<u8>, String> {
        self.appels.borrow_mut().push(format!("POST {url}"));
        if self.panne {
            return Err("réseau coupé".into());
        }
        if url == FREETSA || url.starts_with("https://tsa.") {
            let empreinte: [u8; 32] = corps[24..56].try_into().unwrap();
            return Ok(reponse_tsa(0, &empreinte, &corps[58..66], "20261221153000Z"));
        }
        if let Some(cal) = url.strip_suffix("/digest") {
            return Ok(ots::serialiser(&ots::tests::preuve_calendrier(&format!("{cal}-attente"))));
        }
        Err(format!("inconnu : {url}"))
    }

    fn get(&self, url: &str, _accepte: &str) -> Result<Option<Vec<u8>>, String> {
        self.appels.borrow_mut().push(format!("GET {url}"));
        if self.panne {
            return Err("réseau coupé".into());
        }
        if url.contains("-attente/timestamp/") {
            let Some(bloc) = self.bloc else { return Ok(None) };
            let msg = (0..64).step_by(2).map(|i| u8::from_str_radix(&url[url.len() - 64..][i..i + 2], 16).unwrap()).collect::<Vec<_>>();
            let racine = Sha256::digest([&[0xaa][..], &msg].concat()).to_vec();
            self.racines.borrow_mut().insert(bloc, racine);
            return Ok(Some(ots::serialiser(&complement(bloc))));
        }
        if let Some(h) = url.split("/block-height/").nth(1) {
            return Ok(Some(format!("{:064x}", h.parse::<u64>().unwrap()).into_bytes()));
        }
        if url.contains("/block/") {
            let h = u64::from_str_radix(url.rsplit('/').next().unwrap(), 16).unwrap();
            let mut racine = self.racines.borrow().get(&h).cloned().unwrap_or_else(|| vec![0; 32]);
            if self.racine_fausse {
                racine[0] ^= 1;
            }
            let affichee: Vec<u8> = racine.iter().rev().copied().collect();
            return Ok(Some(json!({ "merkle_root": hex(&affichee), "timestamp": 1_798_000_000 }).to_string().into_bytes()));
        }
        Err(format!("inconnu : {url}"))
    }
}

#[test]
fn reglage_par_defaut_decisions_scellees_et_essai() {
    let conn = base();
    let r = reglage(&conn).unwrap();
    assert!(r.actif && !r.informe && r.origine == "defaut", "actif par défaut, sans rien sceller");
    assert_eq!(types(&conn), ["mise_en_service"]);

    // Décision dans Aide › Conformité : scellée.
    definir(&conn, false, "reglage", None).unwrap();
    assert!(!reglage(&conn).unwrap().actif);
    assert_eq!(types(&conn).last().map(String::as_str), Some("reglage"));
    assert!(definir(&conn, true, "reglage", Some("ftp://x")).is_err(), "adresse refusée");
    let r = definir(&conn, true, "reglage", Some(" https://tsa.exemple.fr/tsr ")).unwrap();
    assert_eq!(r.autorite.as_deref(), Some("https://tsa.exemple.fr/tsr"));

    // Choix fait à la création : noté, puis scellé à la première ouverture.
    let mut neuve = ouvrir_en_memoire();
    societe_complete(&neuve);
    noter_a_la_creation(&neuve, false).unwrap();
    scellement::a_l_ouverture(&mut neuve).unwrap();
    assert_eq!(types(&neuve), ["mise_en_service", "reglage"]);
    assert!(!reglage(&neuve).unwrap().actif && reglage(&neuve).unwrap().scelle);
    scellement::a_l_ouverture(&mut neuve).unwrap();
    assert_eq!(types(&neuve).len(), 2, "scellé une seule fois");

    // Société d'essai : jamais horodatée.
    let essai = ouvrir_en_memoire();
    societe_complete(&essai);
    essai.execute("UPDATE societe SET essai = 1 WHERE id = 1", []).unwrap();
    assert!(!reglage(&essai).unwrap().actif);
    assert!(definir(&essai, true, "reglage", None).is_err());

    marquer_informe(&conn).unwrap();
    assert!(reglage(&conn).unwrap().informe);
}

#[test]
fn demandes_planifiees_seulement_si_l_option_est_active() {
    let conn = base();
    assert_eq!(planifier_tete(&conn).unwrap(), 2, "FreeTSA et OpenTimestamps");
    assert_eq!(planifier_tete(&conn).unwrap(), 0, "pas deux fois la même demande");
    definir(&conn, true, "reglage", Some("https://tsa.exemple.fr/tsr")).unwrap();
    assert_eq!(planifier_tete(&conn).unwrap(), 3, "nouvelle tête, avec l'autre autorité");
    definir(&conn, false, "reglage", None).unwrap();
    assert_eq!(planifier_tete(&conn).unwrap(), 0);
    assert!(a_traiter(&conn).unwrap().is_empty(), "rien ne part quand l'option est coupée");
    assert!(!reseau_autorise(), "un build de développement (les tests) n'envoie rien");
}

#[test]
fn jetons_obtenus_scelles_puis_bitcoin_confirme() {
    let mut conn = base();
    planifier_tete(&conn).unwrap();
    let numero: i64 = conn.query_row("SELECT max(numero) FROM journal_scelle", [], |r| r.get(0)).unwrap();

    // Panne : rien n'est perdu, la demande repartira.
    let panne = FauxReseau { panne: true, ..Default::default() };
    let b = traiter(&conn, &panne).unwrap();
    assert_eq!((b.obtenus, b.en_attente), (0, 2));
    assert_eq!(lignes(&conn), [("rfc3161".into(), "en_attente".into(), 1), ("opentimestamps".into(), "en_attente".into(), 1)]);

    // Retour du réseau : jeton RFC 3161 confirmé, preuve OpenTimestamps provisoire ; chacun scellé.
    let reseau = FauxReseau::default();
    let b = traiter(&conn, &reseau).unwrap();
    assert_eq!(b.obtenus, 2);
    assert_eq!(lignes(&conn).iter().map(|l| l.1.as_str()).collect::<Vec<_>>(), ["confirme", "provisoire"]);
    assert_eq!(types(&conn)[1..], ["horodatage", "horodatage"]);
    let (date, autorite): (String, String) = conn
        .query_row("SELECT date_attestee, json_extract(detail, '$.autorite') FROM horodatages WHERE service = 'rfc3161'", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    assert_eq!((date.as_str(), autorite.as_str()), ("2026-12-21T15:30:00Z", "Autorite de test"));
    let scelle: i64 = conn
        .query_row("SELECT json_extract(contenu, '$.numero') FROM journal_scelle WHERE type = 'horodatage' ORDER BY numero LIMIT 1", [], |r| r.get(0))
        .unwrap();
    assert_eq!(scelle, numero);
    let calendriers: i64 = conn.query_row("SELECT json_array_length(detail, '$.calendriers') FROM horodatages WHERE service = 'opentimestamps'", [], |r| r.get(0)).unwrap();
    assert_eq!(calendriers, 3);

    // La preuve provisoire n'est relancée qu'au bout de 30 minutes.
    assert!(a_traiter(&conn).unwrap().is_empty());
    conn.execute_batch("DROP TRIGGER horodatages_figes; UPDATE horodatages SET obtenu_le = '2026-01-01T00:00:00Z' WHERE etat = 'provisoire';").unwrap();
    crate::db::reposer_declencheurs(&mut conn).unwrap();
    // Bloc pas encore là : rien ne change.
    assert_eq!(traiter(&conn, &reseau).unwrap().obtenus, 0);
    // Bloc là, mais l'explorateur donne une autre racine : refus définitif.
    let faux = FauxReseau { bloc: Some(900_001), racine_fausse: true, ..Default::default() };
    let mut d = a_traiter(&conn).unwrap();
    let r = obtenir(&d[0], &faux);
    assert!(matches!(r, Reponse::Refus(_)), "{r:?}");
    // Bloc là, racine juste : confirmée, avec la hauteur et l'heure du bloc, scellée.
    let bon = FauxReseau { bloc: Some(900_000), ..Default::default() };
    let r = obtenir(&d.remove(0), &bon);
    let Reponse::OtsConfirme { hauteur, ref date, .. } = r else { panic!("{r:?}") };
    assert_eq!((hauteur, date.as_str()), (900_000, "2026-12-23T04:26:40Z"));
    let d = a_traiter(&conn).unwrap().remove(0);
    assert!(enregistrer(&conn, &d, r).unwrap());
    assert_eq!(lignes(&conn)[1].1, "confirme");
    assert_eq!(types(&conn).last().map(String::as_str), Some("horodatage"));
    assert!(conn.execute("UPDATE horodatages SET derniere_erreur = 'x' WHERE etat = 'confirme'", []).is_err(), "un jeton confirmé ne change plus");
    assert!(conn.execute("DELETE FROM horodatages", []).is_err(), "aucun horodatage ne se supprime");

    // Vérification complète : rien à redire ; en ligne, la preuve Bitcoin tient.
    let rapport = crate::conformite::verification::verifier(&conn, true).unwrap();
    assert!(rapport.ok, "{:?}", rapport.anomalies);
    assert!(controler_en_ligne(&preuves_confirmees(&conn).unwrap(), &bon).is_empty());
    let hors_ligne = controler_en_ligne(&preuves_confirmees(&conn).unwrap(), &FauxReseau { panne: true, ..Default::default() });
    assert_eq!(hors_ligne.iter().map(|a| a.code.as_str()).collect::<Vec<_>>(), ["horodatage_non_verifie"]);
}

#[test]
fn reecriture_du_journal_revelee_par_l_horodatage() {
    let conn = base();
    planifier_tete(&conn).unwrap();
    traiter(&conn, &FauxReseau::default()).unwrap();
    // Le fraudeur réécrit l'enregistrement horodaté (et re-signerait toute la chaîne) : son
    // empreinte n'est plus celle que le tiers a horodatée.
    conn.execute_batch("DROP TRIGGER journal_scelle_fige; UPDATE journal_scelle SET empreinte = substr('0123456789abcdef' || empreinte, 1, 64) WHERE numero = 1;").unwrap();
    let r = crate::conformite::verification::verifier(&conn, true).unwrap();
    assert!(r.anomalies.iter().any(|a| a.code == "horodatage_altere" && a.numero == Some(1)), "{:?}", r.anomalies);

    // Un jeton remplacé en SQL ne correspond plus à son scellement.
    let conn = base();
    planifier_tete(&conn).unwrap();
    traiter(&conn, &FauxReseau::default()).unwrap();
    conn.execute_batch("DROP TRIGGER horodatages_figes; UPDATE horodatages SET jeton = x'00' WHERE service = 'rfc3161';").unwrap();
    let r = crate::conformite::verification::verifier(&conn, true).unwrap();
    assert!(r.anomalies.iter().any(|a| a.code == "horodatage_altere"), "{:?}", r.anomalies);
}

#[test]
fn demande_trop_ancienne_signalee() {
    let conn = base();
    planifier_tete(&conn).unwrap();
    let rapide = crate::conformite::verification::verifier(&conn, false).unwrap();
    assert!(!rapide.anomalies.iter().any(|a| a.code == "horodatage_absent"));
    conn.execute("UPDATE horodatages SET demande_le = '2026-01-01T00:00:00Z'", []).unwrap();
    let rapide = crate::conformite::verification::verifier(&conn, false).unwrap();
    assert!(rapide.anomalies.iter().any(|a| a.code == "horodatage_absent" && a.gravite == Gravite::Avertissement));
    assert!(rapide.ok, "un avertissement n'est pas une erreur");
}

#[test]
fn archive_avec_ses_jetons() {
    let d = std::env::temp_dir().join(format!("anvaya-horodatage-{}", std::process::id()));
    let conn = base();
    planifier_tete(&conn).unwrap();
    traiter(&conn, &FauxReseau::default()).unwrap();
    let jour = crate::ventes::repo::aujourd_hui();
    let a = crate::conformite::archives::generer(&conn, &jour, &jour, &d).unwrap();
    let r = crate::conformite::archives::verifier(std::path::Path::new(&a.chemin)).unwrap();
    assert!(r.ok, "{:?}", r.anomalies);
    let zip = zip::ZipArchive::new(std::fs::File::open(&a.chemin).unwrap()).unwrap();
    let noms: Vec<String> = zip.file_names().filter_map(|n| n.ok().map(|n| n.into_owned())).collect();
    assert!(noms.iter().any(|n| n == "horodatages.json"));
    assert!(noms.iter().any(|n| n.starts_with("horodatages/") && n.ends_with("-rfc3161.tsr")));
    assert!(noms.iter().any(|n| n.starts_with("horodatages/") && n.ends_with(".ots")));
    // La génération de l'archive est elle-même à horodater.
    let derniere: i64 = conn.query_row("SELECT max(numero) FROM horodatages", [], |r| r.get(0)).unwrap();
    let archive: i64 = conn.query_row("SELECT max(numero) FROM journal_scelle WHERE type = 'archive'", [], |r| r.get(0)).unwrap();
    assert_eq!(derniere, archive);
    // Le vérificateur indépendant (Node.js) lit et contrôle aussi les jetons.
    if std::process::Command::new("node").arg("--version").output().is_ok() {
        let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/verifier-archive.mjs");
        let sortie = std::process::Command::new("node").arg(&script).arg(&a.chemin).output().unwrap();
        let texte = String::from_utf8_lossy(&sortie.stdout).into_owned();
        assert!(sortie.status.success() && texte.contains("2 jeton(s) d'horodatage"), "{texte}{}", String::from_utf8_lossy(&sortie.stderr));
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// Essai à la main, sur le vrai réseau (pas dans la suite) : `cargo test --lib reseau_reel -- --ignored --nocapture`.
/// Envoie le SHA-256 de « anvaya fixture horodatage » (aucune donnée) à FreeTSA et aux calendriers.
#[test]
#[ignore]
fn reseau_reel() {
    let http = Reseau::nouveau();
    let d = Demande {
        id: 0,
        numero: 1,
        empreinte: "51539184b11c7e4c901595bab2426e0e45e4b2c357d9310cc6346e8c2d7ef4d5".into(),
        service: "rfc3161".into(),
        url: FREETSA.into(),
        etat: "en_attente".into(),
        jeton: None,
        detail: serde_json::Value::Null,
    };
    println!("FreeTSA : {:?}", obtenir(&d, &http));
    let d = Demande { service: "opentimestamps".into(), url: CALENDRIERS.join(" "), ..d };
    match obtenir(&d, &http) {
        Reponse::OtsProvisoire { fichier, calendriers } => {
            println!("OpenTimestamps : {calendriers:?}");
            let (e, p) = ots::lire_fichier(&fichier).unwrap();
            for (msg, uri) in ots::en_attente(&p, &e) {
                println!("  en attente chez {uri} : {}", hex(&msg));
                println!("  mise à niveau : {:?}", http.get(&format!("{uri}/timestamp/{}", hex(&msg)), "application/vnd.opentimestamps.v1").map(|o| o.map(|o| o.len())));
            }
        }
        autre => println!("OpenTimestamps : {autre:?}"),
    }
    println!("Explorateur : {:?}", http.get("https://blockstream.info/api/block-height/900000", "text/plain").map(|o| o.map(|o| String::from_utf8_lossy(&o).into_owned())));
}
