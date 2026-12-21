//! Tests du journal scellé : chaîne, signatures, totaux perpétuels, mise en service, réglages,
//! et les fraudes qu'il doit révéler (pièce ou enregistrement modifiés en SQL, enregistrement
//! retiré, pièce supprimée, protections retirées).

use rusqlite::Connection;

use super::cles::Cle;
use super::scellement::{self, Totaux};
use super::verification::{self, Gravite, Rapport};
use crate::db::ouvrir_en_memoire;
use crate::reglements::model::{SaisieAffectation, SaisieReglement};
use crate::reglements::{remboursements, repo as reglements};
use crate::ventes::model::{DocumentDetail, SaisieLigne};
use crate::ventes::repo::{self as ventes, aujourd_hui};
use crate::ventes::tests::{emettre, facture, particulier, societe_complete, taux};

fn base() -> (Connection, i64) {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let client = particulier(&mut conn, "Dupont", None);
    // Comme à l'ouverture d'une vraie base : la mise en service.
    scellement::a_l_ouverture(&mut conn).unwrap();
    (conn, client)
}

fn facture_emise(conn: &mut Connection, client: i64, ht: i64) -> DocumentDetail {
    let t20 = taux(conn, 2000);
    let f = ventes::creer(conn, facture(client, vec![SaisieLigne::libre("Pose", 1_000, ht * 100, t20)])).unwrap();
    emettre(conn, f.id).unwrap()
}

fn encaisser(conn: &mut Connection, f: &DocumentDetail, montant: i64) -> i64 {
    let e = f.paiement.as_ref().unwrap().echeances[0].id;
    let s = SaisieReglement {
        client_id: Some(f.client_id),
        date: aujourd_hui(),
        moyen: "virement".into(),
        montant,
        affectations: vec![SaisieAffectation { echeance_id: e, montant }],
        ..Default::default()
    };
    reglements::creer(conn, s).unwrap().resume.id
}

fn types(conn: &Connection) -> Vec<String> {
    conn.prepare("SELECT type FROM journal_scelle ORDER BY numero").unwrap().query_map([], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

fn codes(r: &Rapport, gravite: Gravite) -> Vec<String> {
    r.anomalies.iter().filter(|a| a.gravite == gravite).map(|a| a.code.clone()).collect()
}

#[test]
fn ventes_et_encaissements_scelles_en_chaine() {
    let (mut conn, client) = base();
    assert_eq!(types(&conn), ["mise_en_service"]);
    let f = facture_emise(&mut conn, client, 1_000_00);
    let r = encaisser(&mut conn, &f, 500_00);
    reglements::annuler(&mut conn, r, Some("Saisi deux fois".into())).unwrap();
    let r2 = encaisser(&mut conn, &f, 1_200_00);
    assert_eq!(types(&conn), ["mise_en_service", "facture", "encaissement", "annulation", "encaissement"]);

    // Totaux perpétuels : 1 200 € vendus ; 500 € reçus puis annulés, 1 200 € reçus.
    let dernier = scellement::dernier(&conn).unwrap().unwrap();
    assert_eq!(dernier.totaux, Totaux { ventes: 1_200_00, ventes_absolu: 1_200_00, encaissements: 1_200_00, encaissements_absolu: 2_200_00 });
    // Le client n'y figure que par son code ; l'empreinte de la pièce couvre le reste.
    let contenu: serde_json::Value = serde_json::from_str(
        &conn.query_row("SELECT contenu FROM journal_scelle WHERE type = 'facture'", [], |x| x.get::<_, String>(0)).unwrap(),
    )
    .unwrap();
    assert!(contenu["client"].as_str().unwrap().starts_with("CLI"));
    assert!(!contenu.to_string().contains("Dupont"));
    assert_eq!(contenu["pdf"].as_str().map(str::len), Some(64), "empreinte du PDF émis");

    // Qui : l'opérateur, aussi au journal d'audit.
    let (operateur, poste): (String, String) = conn.query_row("SELECT operateur, poste FROM journal_scelle WHERE numero = 2", [], |x| Ok((x.get(0)?, x.get(1)?))).unwrap();
    assert!(!operateur.is_empty() && !poste.is_empty());
    let audit: Option<String> = conn.query_row("SELECT operateur FROM journal_audit WHERE entite = 'reglement' AND entite_id = ?1 LIMIT 1", [r2], |x| x.get(0)).unwrap();
    assert_eq!(audit.as_deref(), Some(operateur.as_str()));

    let rapport = verification::verifier(&conn, true).unwrap();
    assert!(rapport.ok, "{:?}", rapport.anomalies);
    assert_eq!((rapport.enregistrements, rapport.cles), (5, 1));
    assert_eq!(rapport.tete.as_deref(), Some(dernier.empreinte.as_str()));

    // Un enregistrement ne s'ajoute qu'à la suite, et ne change plus.
    assert!(conn.execute("UPDATE journal_scelle SET contenu = '{}' WHERE numero = 2", []).is_err());
    assert!(conn.execute("DELETE FROM journal_scelle WHERE numero = 5", []).is_err());
    assert!(conn.execute("DELETE FROM cles_scellement", []).is_err());
    assert!(conn
        .execute(
            "INSERT INTO journal_scelle (numero, horodatage, type, contenu, operateur, compte, poste, version, build, total_ventes, total_ventes_absolu,
                                         total_encaissements, total_encaissements_absolu, precedente, empreinte, cle_id, signature)
             SELECT 9, horodatage, type, contenu, operateur, compte, poste, version, build, 0, 0, 0, 0, empreinte, ?1, cle_id, signature
               FROM journal_scelle WHERE numero = 5",
            [ "a".repeat(64) ],
        )
        .is_err(), "pas de trou");
}

#[test]
fn remboursements_rejets_imputations_et_brouillons() {
    let (mut conn, client) = base();
    let f = facture_emise(&mut conn, client, 100_00);
    let r = encaisser(&mut conn, &f, 120_00);
    reglements::rejeter(&mut conn, r, &aujourd_hui(), Some("Sans provision".into())).unwrap();
    // Un trop-perçu remboursé puis annulé.
    let trop = reglements::creer(
        &mut conn,
        SaisieReglement { client_id: Some(client), date: aujourd_hui(), moyen: "virement".into(), montant: 30_00, ..Default::default() },
    )
    .unwrap();
    let rb = remboursements::creer(
        &mut conn,
        crate::reglements::model::SaisieRemboursement {
            client_id: Some(client),
            date: aujourd_hui(),
            moyen: "virement".into(),
            montant: 30_00,
            credits: vec![crate::reglements::model::SaisieCredit { type_credit: "reglement".into(), id: trop.resume.id, montant: 30_00 }],
            ..Default::default()
        },
    )
    .unwrap();
    remboursements::annuler(&mut conn, rb.id, Some("Virement jamais parti".into())).unwrap();
    // Un brouillon de facture supprimé.
    let t20 = taux(&conn, 2000);
    let brouillon = ventes::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Essai", 1_000, 10_00 * 100, t20)])).unwrap();
    ventes::supprimer(&mut conn, brouillon.id).unwrap();
    assert_eq!(
        types(&conn),
        ["mise_en_service", "facture", "encaissement", "rejet", "encaissement", "remboursement", "annulation", "brouillon_supprime"]
    );
    let t = scellement::dernier(&conn).unwrap().unwrap().totaux;
    // Reçus 120 + 30, rejeté 120, rendu 30 puis annulé (+30) : 30 € net.
    assert_eq!((t.encaissements, t.encaissements_absolu), (30_00, 120_00 + 120_00 + 30_00 + 30_00 + 30_00));
    let rapport = verification::verifier(&conn, true).unwrap();
    assert!(rapport.ok, "{:?}", rapport.anomalies);
}

#[test]
fn reglages_qui_touchent_les_montants_scelles() {
    let (conn, _) = base();
    crate::commun::numerotation::modifier_sequence(&conn, "facture", "FA{AAAA}-{N:5}", "annuelle", 1).unwrap();
    // Un compteur d'articles n'est pas une vente : rien n'est scellé.
    let avant = types(&conn).len();
    let format: String = conn.query_row("SELECT format FROM sequences WHERE cle = 'article'", [], |r| r.get(0)).unwrap();
    crate::commun::numerotation::modifier_sequence(&conn, "article", &format, "jamais", 9_999).unwrap();
    assert_eq!(types(&conn).len(), avant);
    crate::reglements::repo::enregistrer_parametres(&conn, crate::reglements::model::ParametresReglements { ecart_max: 2_00 }).unwrap();
    let reglages: Vec<String> = conn
        .prepare("SELECT json_extract(contenu, '$.reglage') FROM journal_scelle WHERE type = 'reglage' ORDER BY numero")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(reglages, ["numerotation", "ecart_reglement"]);
}

#[test]
fn piece_ou_journal_modifies_en_sql_sont_reveles() {
    let (mut conn, client) = base();
    let f = facture_emise(&mut conn, client, 1_000_00);
    let r = encaisser(&mut conn, &f, 1_200_00);
    assert!(verification::verifier(&conn, true).unwrap().ok);

    // Le montant d'un règlement réécrit, protections retirées : la pièce ne correspond plus.
    conn.execute_batch("DROP TRIGGER reglements_clients_fige; DROP TRIGGER reglements_clients_montant").unwrap();
    conn.execute("UPDATE reglements_clients SET montant = 100 WHERE id = ?1", [r]).unwrap();
    let rapport = verification::verifier(&conn, true).unwrap();
    assert!(!rapport.ok);
    assert!(codes(&rapport, Gravite::Erreur).contains(&"piece_modifiee".to_string()), "{:?}", rapport.anomalies);
    assert!(codes(&rapport, Gravite::Erreur).contains(&"declencheurs".to_string()), "protection retirée");
    // Les protections reviennent à l'ouverture, et c'est scellé.
    scellement::a_l_ouverture(&mut conn).unwrap();
    assert!(crate::db::ecarts_declencheurs(&conn).unwrap().is_empty());
    assert_eq!(types(&conn).last().map(String::as_str), Some("declencheurs_reposes"));

    // Un enregistrement réécrit : son empreinte ne tient plus, la chaîne casse.
    conn.execute_batch("DROP TRIGGER journal_scelle_fige").unwrap();
    conn.execute("UPDATE journal_scelle SET contenu = replace(contenu, '120000', '100') WHERE type = 'encaissement'", []).unwrap();
    let rapport = verification::verifier(&conn, false).unwrap();
    assert!(codes(&rapport, Gravite::Erreur).contains(&"empreinte".to_string()), "{:?}", rapport.anomalies);
    // Réécrire aussi l'empreinte ne suffit pas : la signature et le lien du suivant cassent.
    conn.execute(
        "UPDATE journal_scelle SET empreinte = '1111111111111111111111111111111111111111111111111111111111111111' WHERE type = 'encaissement'",
        [],
    )
    .unwrap();
    let rapport = verification::verifier(&conn, false).unwrap();
    let erreurs = codes(&rapport, Gravite::Erreur);
    assert!(erreurs.contains(&"signature".to_string()) && erreurs.contains(&"chaine".to_string()), "{erreurs:?}");
}

#[test]
fn pieces_et_enregistrements_retires_sont_reveles() {
    let (mut conn, client) = base();
    let f = facture_emise(&mut conn, client, 1_000_00);
    let r = encaisser(&mut conn, &f, 1_200_00);
    // Le règlement et ses traces supprimés en SQL, la fin du journal coupée.
    conn.execute_batch(
        "DROP TRIGGER reglements_clients_conserves; DROP TRIGGER affectations_conservees; DROP TRIGGER affectations_tva_conservees;
         DROP TRIGGER journal_scelle_conserve;",
    )
    .unwrap();
    conn.execute("DELETE FROM affectations WHERE reglement_id = ?1", [r]).unwrap();
    conn.execute("DELETE FROM reglements_clients WHERE id = ?1", [r]).unwrap();
    let rapport = verification::verifier(&conn, true).unwrap();
    assert!(codes(&rapport, Gravite::Erreur).contains(&"piece_disparue".to_string()), "{:?}", rapport.anomalies);
    // Couper aussi la fin du journal : la facture garde son enregistrement, mais la base n'a
    // plus de quoi le prouver si l'on retire aussi la facture… sauf que la vente, elle, reste
    // scellée : une vente sans scellement est signalée.
    conn.execute("DELETE FROM journal_scelle WHERE type = 'facture'", []).unwrap();
    let rapport = verification::verifier(&conn, true).unwrap();
    let erreurs = codes(&rapport, Gravite::Erreur);
    assert!(erreurs.contains(&"chaine".to_string()) && erreurs.contains(&"piece_non_scellee".to_string()), "{erreurs:?}");
}

#[test]
fn mise_en_service_d_une_base_qui_a_deja_des_pieces() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let client = particulier(&mut conn, "Dupont", None);
    let f = facture_emise(&mut conn, client, 1_000_00);
    let r = encaisser(&mut conn, &f, 500_00);
    reglements::annuler(&mut conn, r, Some("Erreur".into())).unwrap();
    encaisser(&mut conn, &f, 1_200_00);
    // Une base d'avant le journal : pas d'enregistrement scellé.
    conn.execute_batch(
        "DROP TRIGGER journal_scelle_conserve; DROP TRIGGER cles_scellement_conservees;
         DELETE FROM journal_scelle; DELETE FROM cles_scellement;",
    )
    .unwrap();
    crate::db::reposer_declencheurs(&mut conn).unwrap();
    scellement::a_l_ouverture(&mut conn).unwrap();
    assert_eq!(types(&conn), ["mise_en_service", "reprise_facture", "reprise_encaissement", "reprise_encaissement", "reprise_annulation"]);
    let rapport = verification::verifier(&conn, true).unwrap();
    assert!(rapport.ok, "{:?}", rapport.anomalies);
    assert_eq!((rapport.totaux.ventes, rapport.totaux.encaissements), (1_200_00, 1_200_00));
    // Une seconde ouverture n'ajoute rien.
    scellement::a_l_ouverture(&mut conn).unwrap();
    assert_eq!(types(&conn).len(), 5);
}

#[test]
fn une_autre_cle_continue_la_meme_chaine() {
    let (mut conn, client) = base();
    facture_emise(&mut conn, client, 100_00);
    // Un autre poste (ou une clé perdue puis recréée) : sa clé s'ajoute, la chaîne continue.
    let autre = Cle::depuis_graine(&[9u8; 32]).unwrap();
    scellement::sceller_avec(&conn, &autre, "reglage", None, serde_json::json!({ "reglage": "essai" })).unwrap();
    assert_eq!(types(&conn)[2..], ["cle", "reglage"]);
    let rapport = verification::verifier(&conn, true).unwrap();
    assert!(rapport.ok, "{:?}", rapport.anomalies);
    assert_eq!(rapport.cles, 2);
    // Une signature avec une autre clé que celle déclarée ne passe pas.
    assert!(!super::cles::signature_valide(&autre.publique, b"x", &super::cles::Cle::depuis_graine(&[7u8; 32]).unwrap().signer(b"x")));
}

#[test]
fn json_canonique() {
    let v = serde_json::json!({ "b": 1, "a": { "d": [1, "x"], "c": null } });
    assert_eq!(scellement::canonique(&v), r#"{"a":{"c":null,"d":[1,"x"]},"b":1}"#);
}

// ---------------------------------------------------------------------------
// Étape F3 : témoin hors de la base, restauration tracée.
// ---------------------------------------------------------------------------

/// Dossier temporaire propre au test, retiré à la fin.
struct Dossier(std::path::PathBuf);
impl Dossier {
    fn new(nom: &str) -> Self {
        let d = std::env::temp_dir().join(format!("anvaya-conformite-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dossier(d)
    }
}
impl Drop for Dossier {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn base_fichier(chemin: &std::path::Path) -> (Connection, i64) {
    crate::email::coffre::pour_les_tests();
    let mut conn = crate::db::ouvrir(chemin).unwrap();
    societe_complete(&conn);
    let client = particulier(&mut conn, "Dupont", None);
    scellement::a_l_ouverture(&mut conn).unwrap();
    (conn, client)
}

/// Outil, hors suite : une base de démonstration avec des ventes, des encaissements et une
/// annulation scellés, pour des essais de fraude faits à la main (docs/conformite.md « Essais de
/// fraude ») : `ANVAYA_BASE_FABRIQUEE=…\demo.db cargo test --lib fabriquer_base_de_demonstration -- --ignored --nocapture`.
#[test]
#[ignore]
fn fabriquer_base_de_demonstration() {
    let chemin = std::path::PathBuf::from(std::env::var("ANVAYA_BASE_FABRIQUEE").expect("ANVAYA_BASE_FABRIQUEE"));
    for suffixe in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffixe}", chemin.display()));
    }
    let (mut conn, client) = base_fichier(&chemin);
    let f1 = facture_emise(&mut conn, client, 1_000_00);
    encaisser(&mut conn, &f1, 1_200_00);
    let f2 = facture_emise(&mut conn, client, 250_00);
    encaisser(&mut conn, &f2, 300_00);
    let f3 = facture_emise(&mut conn, client, 80_00);
    let double = encaisser(&mut conn, &f3, 50_00);
    reglements::annuler(&mut conn, double, Some("Saisi deux fois".into())).unwrap();
    encaisser(&mut conn, &f3, 96_00);
    let r = verification::verifier(&conn, true).unwrap();
    assert!(r.ok, "{:?}", r.anomalies);
    // Archive fiscale de l'année, pour la vérifier hors d'anvaya (OpenSSL, verifier-archive.mjs).
    if let Ok(dossier) = std::env::var("ANVAYA_ARCHIVE_DOSSIER") {
        let jour = aujourd_hui();
        let a = super::archives::generer(&conn, &format!("{}-01-01", &jour[..4]), &jour, std::path::Path::new(&dossier)).unwrap();
        println!("ARCHIVE {} sha256 {}", a.chemin, a.sha256);
    }
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA journal_mode = DELETE;").unwrap();
    println!("BASE {} : {} enregistrements, factures {}, {}, {}", chemin.display(), r.enregistrements, f1.numero.unwrap(), f2.numero.unwrap(), f3.numero.unwrap());
}

/// Outil, hors suite : la vérification complète d'anvaya (celle de « Vérifier maintenant ») sur
/// un fichier de base, sans migration ni remise en place des protections :
/// `ANVAYA_BASE_A_VERIFIER=…\copie.db cargo test --lib verifier_une_base -- --ignored --nocapture`.
#[test]
#[ignore]
fn verifier_une_base() {
    let chemin = std::env::var("ANVAYA_BASE_A_VERIFIER").expect("ANVAYA_BASE_A_VERIFIER");
    let conn = crate::db::connecter(std::path::Path::new(&chemin)).unwrap();
    let r = verification::verifier(&conn, true).unwrap();
    println!("RESULTAT ok={} enregistrements={}", r.ok, r.enregistrements);
    for a in &r.anomalies {
        println!("ANOMALIE {:?} {} n°{} : {}", a.gravite, a.code, a.numero.map(|n| n.to_string()).unwrap_or_default(), a.message);
    }
}

#[test]
fn temoin_revele_une_base_remplacee_par_une_copie_plus_ancienne() {
    use super::temoin;
    let d = Dossier::new("temoin");
    let chemin = d.0.join("anvaya.db");
    let ancienne = d.0.join("ancienne.db");
    {
        let (mut conn, client) = base_fichier(&chemin);
        facture_emise(&mut conn, client, 100_00);
        temoin::noter(&conn, &chemin).unwrap();
        crate::sauvegarde::sauvegarder_vers(&conn, &ancienne).unwrap();
        facture_emise(&mut conn, client, 200_00);
        temoin::noter(&conn, &chemin).unwrap();
        assert!(!temoin::controler(&conn, &chemin).unwrap(), "base à jour");
    }
    // La base remplacée à la main par la copie d'avant la seconde facture.
    std::fs::copy(&ancienne, &chemin).unwrap();
    let _ = std::fs::remove_file(d.0.join("anvaya.db-wal"));
    let conn = crate::db::ouvrir(&chemin).unwrap();
    assert!(temoin::controler(&conn, &chemin).unwrap(), "en retard sur son témoin");
    assert_eq!(types(&conn).last().map(String::as_str), Some("regression_detectee"));
    // Une fois scellé, le témoin suit la base : pas de nouvelle alerte.
    assert!(!temoin::controler(&conn, &chemin).unwrap());
    // Effacer le fichier du témoin ne suffit pas : le coffre le garde.
    let t = temoin::lire(&chemin).unwrap();
    std::fs::remove_file(d.0.join(temoin::FICHIER)).unwrap();
    assert_eq!(temoin::lire(&chemin), Some(t));
}

#[test]
fn restauration_tracee_ecarte_trace_et_garde_la_numerotation() {
    use super::restauration;
    let d = Dossier::new("restauration");
    let chemin = d.0.join("anvaya.db");
    let sauvegarde = d.0.join("sauvegarde.sqlite");
    let (mut conn, client) = base_fichier(&chemin);
    let f1 = facture_emise(&mut conn, client, 100_00);
    encaisser(&mut conn, &f1, 120_00);
    crate::sauvegarde::sauvegarder_vers(&conn, &sauvegarde).unwrap();
    let f2 = facture_emise(&mut conn, client, 200_00);
    encaisser(&mut conn, &f2, 240_00);

    // Ce que la restauration écarterait : la seconde facture et son règlement.
    let analyse = restauration::analyser(&conn, &sauvegarde).unwrap();
    assert!(analyse.meme_societe);
    assert_eq!(analyse.ecartees.iter().map(|p| p.type_piece.as_str()).collect::<Vec<_>>(), ["facture", "encaissement"]);
    assert_eq!(analyse.ecartees[0].numero, f2.numero.clone().unwrap());
    // Sans motif : refusée.
    let refus = crate::sauvegarde::restaurer_trace(&mut conn, &sauvegarde, &d.0, None, Some(&chemin)).unwrap_err();
    assert!(matches!(refus, crate::error::AppError::Validation { ref champ, .. } if champ == "motif"));

    crate::sauvegarde::restaurer_trace(&mut conn, &sauvegarde, &d.0, Some("Base abîmée"), Some(&chemin)).unwrap();
    let ecartees = restauration::lister(&conn).unwrap();
    assert_eq!(ecartees.iter().map(|p| p.numero.clone()).collect::<Vec<_>>()[0], f2.numero.clone().unwrap());
    assert_eq!(ecartees.len(), 2);
    assert!(conn.execute("DELETE FROM pieces_ecartees", []).is_err());
    let derniere: String = conn.query_row("SELECT contenu FROM journal_scelle ORDER BY numero DESC LIMIT 1", [], |r| r.get(0)).unwrap();
    assert_eq!(types(&conn).last().map(String::as_str), Some("restauration"));
    assert!(derniere.contains("Base abîmée") && derniere.contains("teteAvant"));
    // La facture suivante ne reprend pas le numéro écarté.
    let f3 = facture_emise(&mut conn, client, 50_00);
    assert!(f3.numero > f2.numero, "{:?} après {:?}", f3.numero, f2.numero);
    let rapport = verification::verifier(&conn, true).unwrap();
    assert!(rapport.ok, "{:?}", rapport.anomalies);
    // Le témoin suit la base restaurée : pas d'alerte à l'ouverture suivante.
    assert!(!super::temoin::controler(&conn, &chemin).unwrap());

    // La sauvegarde d'une autre société est refusée.
    let autre = d.0.join("autre.sqlite");
    crate::sauvegarde::sauvegarder_vers(&conn, &autre).unwrap();
    {
        let c = Connection::open(&autre).unwrap();
        c.execute("UPDATE societe SET siret = '55210055400013' WHERE id = 1", []).unwrap();
    }
    let analyse = restauration::analyser(&conn, &autre).unwrap();
    assert!(!analyse.meme_societe || analyse.siren_actuel.is_none());
    if analyse.siren_actuel.is_some() {
        assert!(crate::sauvegarde::restaurer_trace(&mut conn, &autre, &d.0, Some("x"), Some(&chemin)).is_err());
    }
}

// ---------------------------------------------------------------------------
// Étape F4 : totaux d'une période, clôtures automatiques, archives fiscales.
// ---------------------------------------------------------------------------

#[test]
fn totaux_d_une_periode_et_clotures_automatiques() {
    use super::periodes;
    let (mut conn, client) = base();
    let f = facture_emise(&mut conn, client, 1_000_00);
    let r = encaisser(&mut conn, &f, 500_00);
    reglements::rejeter(&mut conn, r, &aujourd_hui(), Some("Sans provision".into())).unwrap();
    let r2 = encaisser(&mut conn, &f, 1_200_00);
    reglements::annuler(&mut conn, r2, Some("Doublon".into())).unwrap();
    encaisser(&mut conn, &f, 1_200_00);
    let jour = aujourd_hui();
    for t in [periodes::par_date_de_piece(&conn, &jour, &jour).unwrap(), periodes::par_date_d_enregistrement(&conn, &jour, &jour).unwrap()] {
        assert_eq!((t.factures, t.ventes_ttc, t.ventes_ht), (1, 1_200_00, 1_000_00), "{t:?}");
        assert_eq!(t.par_taux, [periodes::TotalTaux { taux: 2000, ht: 1_000_00, tva: 200_00, ttc: 1_200_00 }]);
        assert_eq!((t.encaisse, t.rejete, t.annulations, t.encaissements_nets), (1_700_00, 500_00, 1, 1_200_00), "{t:?}");
        assert_eq!(t.total_perpetuel.ventes, 1_200_00);
    }
    assert!(periodes::par_date_de_piece(&conn, &jour, "2000-01-01").is_err());

    // Le jour même : rien à clôturer (le jour n'est pas écoulé).
    assert_eq!(periodes::cloturer(&conn, &jour).unwrap(), 0);

    // Deux mois plus tard : le jour d'activité, le mois en cours et le suivant sont clôturés, une
    // seule fois (§ 170 : clôtures journalière, mensuelle et annuelle).
    let plus_tard = crate::relances::propositions::plus_jours(&jour, 70);
    let faites = periodes::cloturer(&conn, &plus_tard).unwrap();
    assert!(faites >= 3, "{faites}");
    assert_eq!(periodes::cloturer(&conn, &plus_tard).unwrap(), 0);
    let cloture = |nature: &str| -> serde_json::Value {
        let contenu: String = conn
            .query_row("SELECT contenu FROM journal_scelle WHERE type = 'cloture' AND json_extract(contenu, '$.nature') = ?1 ORDER BY numero LIMIT 1", [nature], |r| r.get(0))
            .unwrap_or_else(|e| panic!("clôture « {nature} » absente : {e}"));
        serde_json::from_str(&contenu).unwrap()
    };
    // Journalière : un seul jour d'activité, donc une seule clôture de jour, avant celle du mois.
    let j = cloture("jour");
    assert_eq!((j["periode"].as_str(), j["du"].as_str(), j["au"].as_str()), (Some(jour.as_str()), Some(jour.as_str()), Some(jour.as_str())));
    assert_eq!((j["totaux"]["ventesTtc"].as_i64(), j["totaux"]["encaissementsNets"].as_i64()), (Some(1_200_00), Some(1_200_00)));
    assert_eq!(j["cumulExercice"]["ventesTtc"], 1_200_00, "cumul du grand total de la période");
    assert_eq!(j["totaux"]["totalPerpetuel"]["ventes"], 1_200_00, "total perpétuel");
    let jours: i64 = conn.query_row("SELECT count(*) FROM journal_scelle WHERE type = 'cloture' AND json_extract(contenu, '$.nature') = 'jour'", [], |r| r.get(0)).unwrap();
    assert_eq!(jours, 1, "les jours sans activité ne sont pas clôturés");
    let premiere: String = conn.query_row("SELECT json_extract(contenu, '$.nature') FROM journal_scelle WHERE type = 'cloture' ORDER BY numero LIMIT 1", [], |r| r.get(0)).unwrap();
    assert_eq!(premiere, "jour");
    // Mensuelle.
    let m = cloture("mois");
    assert_eq!(m["periode"].as_str(), Some(&jour[..7]));
    assert_eq!(m["totaux"]["ventesTtc"], 1_200_00);
    assert_eq!(m["cumulExercice"]["ventesTtc"], 1_200_00);
    assert!(verification::verifier(&conn, true).unwrap().ok);

    // Annuelle : l'exercice créé avec la base, puis, sans exercice suivant, l'année civile.
    let annee: i32 = jour[..4].parse().unwrap();
    let dans_trois_ans = format!("{}-02-01", annee + 3);
    assert!(periodes::cloturer(&conn, &dans_trois_ans).unwrap() > 0);
    let e = cloture("exercice");
    assert_eq!(e["periode"].as_str(), Some(format!("exercice:{annee}-01-01/{annee}-12-31").as_str()));
    assert_eq!(e["totaux"]["ventesTtc"], 1_200_00);
    let annees: Vec<String> = conn
        .prepare("SELECT json_extract(contenu, '$.periode') FROM journal_scelle WHERE type = 'cloture' AND json_extract(contenu, '$.nature') = 'annee' ORDER BY numero")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(annees, [format!("annee:{}", annee + 1), format!("annee:{}", annee + 2)], "années sans exercice : clôturées quand même");
    assert_eq!(periodes::cloturer(&conn, &dans_trois_ans).unwrap(), 0);
    assert!(verification::verifier(&conn, true).unwrap().ok);
}

#[test]
fn archive_fiscale_signee_verifiable_sans_la_base() {
    use std::io::{Read, Write};
    use super::archives;
    let d = Dossier::new("archive");
    let (mut conn, client) = base();
    let f = facture_emise(&mut conn, client, 1_000_00);
    encaisser(&mut conn, &f, 1_200_00);
    let jour = aujourd_hui();
    let a = archives::generer(&conn, &jour, &jour, &d.0).unwrap();
    assert!(a.fichier.starts_with("archive-fiscale-") && a.enregistrements >= 3);
    assert_eq!(types(&conn).last().map(String::as_str), Some("archive"));
    assert_eq!(archives::lister(&conn).unwrap().len(), 1);
    let r = archives::verifier(std::path::Path::new(&a.chemin)).unwrap();
    assert!(r.ok, "{:?}", r.anomalies);
    assert!(r.fichiers >= 7, "journal, clés, ventes, règlements, totaux, notice, PDF");

    // Une archive dont on réécrit le journal (même en recalculant tout sauf la signature) est refusée.
    let mut entrees: Vec<(String, Vec<u8>)> = Vec::new();
    {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&a.chemin).unwrap()).unwrap();
        for i in 0..zip.len() {
            let mut e = zip.by_index(i).unwrap();
            let mut o = Vec::new();
            e.read_to_end(&mut o).unwrap();
            entrees.push((e.name().unwrap().to_string(), o));
        }
    }
    let falsifiee = d.0.join("falsifiee.zip");
    {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&falsifiee).unwrap());
        for (nom, mut o) in entrees {
            if nom == "journal.jsonl" {
                o = String::from_utf8(o).unwrap().replace("120000", "100").into_bytes();
            }
            zip.start_file(nom, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(&o).unwrap();
        }
        zip.finish().unwrap();
    }
    let r = archives::verifier(&falsifiee).unwrap();
    assert!(!r.ok && r.anomalies.iter().any(|m| m.contains("journal.jsonl")), "{:?}", r.anomalies);

    // La notice suffit : le vérificateur indépendant (Node.js, sans anvaya) dit la même chose.
    if std::process::Command::new("node").arg("--version").output().is_ok() {
        let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/verifier-archive.mjs");
        let bonne = std::process::Command::new("node").arg(&script).arg(&a.chemin).output().unwrap();
        assert!(bonne.status.success(), "{}{}", String::from_utf8_lossy(&bonne.stdout), String::from_utf8_lossy(&bonne.stderr));
        let mauvaise = std::process::Command::new("node").arg(&script).arg(&falsifiee).output().unwrap();
        assert!(!mauvaise.status.success(), "{}", String::from_utf8_lossy(&mauvaise.stdout));
    }
}

// ---------------------------------------------------------------------------
// Étape F5 : société d'essai, périmètre de la conformité.
// ---------------------------------------------------------------------------

#[test]
fn societe_d_essai_marquee_et_definitive() {
    let (mut conn, client) = base();
    scellement::declarer_essai(&conn).unwrap();
    assert!(scellement::essai(&conn).unwrap());
    let f = facture_emise(&mut conn, client, 100_00);
    let essai: bool = conn.query_row("SELECT essai FROM journal_scelle WHERE type = 'facture'", [], |r| r.get(0)).unwrap();
    assert!(essai, "les pièces d'une société d'essai portent la marque");
    let _ = f;
    assert!(conn.execute("UPDATE societe SET essai = 0", []).is_err(), "une société d'essai le reste");
    assert!(verification::verifier(&conn, true).unwrap().ok);

    // Une société qui a déjà des ventes scellées ne devient pas une société d'essai.
    let (mut conn, client) = base();
    facture_emise(&mut conn, client, 100_00);
    assert!(scellement::declarer_essai(&conn).is_err());
}

/// Fichiers du périmètre de la conformité : un changement de l'un d'eux est une version
/// majeure (nouvelle attestation) ou mineure, à décider et à noter (docs/conformite.md « Versions »).
const PERIMETRE: &[&str] = &[
    "src/conformite/archives.rs",
    "src/conformite/cles.rs",
    "src/conformite/contenus.rs",
    "src/conformite/horodatage/mod.rs",
    "src/conformite/horodatage/ots.rs",
    "src/conformite/horodatage/rfc3161.rs",
    "src/conformite/notice_archive.txt",
    "src/conformite/periodes.rs",
    "src/conformite/restauration.rs",
    "src/conformite/scellement.rs",
    "src/conformite/temoin.rs",
    "src/conformite/verification.rs",
    "migrations/0047_encaissements_inalterables.sql",
    "migrations/0048_journal_scelle.sql",
    "migrations/0049_restaurations.sql",
    "migrations/0050_archives_fiscales.sql",
    "migrations/0051_societe_essai.sql",
    "migrations/0052_horodatages.sql",
    "migrations/0053_pays_des_tiers.sql",
];

#[test]
fn perimetre_de_la_conformite_reconnu() {
    let mut tout = String::new();
    for f in PERIMETRE {
        let texte = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(f)).unwrap();
        tout.push_str(f);
        tout.push('\n');
        tout.push_str(&texte.replace('\r', ""));
    }
    let actuelle = crate::impression::fichiers::empreinte(tout.as_bytes());
    assert_eq!(
        actuelle,
        super::EMPREINTE_PERIMETRE,
        "Le périmètre de la conformité a changé : décidez s'il s'agit d'une version majeure (nouvelle attestation) ou mineure \
         (docs/conformite.md « Versions »), notez-le, puis reportez cette empreinte dans conformite::EMPREINTE_PERIMETRE."
    );
}

// ---------------------------------------------------------------------------
// Compléments : réglages et imputations scellés, horloge, documents imprimés.
// ---------------------------------------------------------------------------

#[test]
fn taux_de_tva_identite_et_imputation_d_avoir_scelles() {
    let (mut conn, client) = base();
    // Un nouveau taux, puis sa modification.
    let id = crate::parametres::tva::enregistrer(
        &conn,
        serde_json::from_value(serde_json::json!({
            "libelle": "TVA 2,1 %", "taux": 210, "compteCollecte": "44571", "compteDeductible": "44566", "actif": true
        }))
        .unwrap(),
    )
    .unwrap();
    crate::parametres::tva::supprimer(&conn, id).unwrap();
    let reglages: i64 = conn.query_row("SELECT count(*) FROM journal_scelle WHERE type = 'reglage' AND json_extract(contenu, '$.reglage') = 'taux_tva'", [], |r| r.get(0)).unwrap();
    assert_eq!(reglages, 2, "création et suppression");
    // L'identité de la société : scellée quand elle change, pas quand on réenregistre la même.
    let avant = types(&conn).len();
    let societe = crate::parametres::societe::lire(&conn).unwrap();
    crate::parametres::societe::enregistrer(&mut conn, societe.clone()).unwrap();
    assert_eq!(types(&conn).len(), avant, "rien n'a changé");
    crate::parametres::societe::enregistrer(&mut conn, crate::parametres::societe::Societe { raison_sociale: "Atelier du Chêne SARL".into(), ..societe }).unwrap();
    assert_eq!(types(&conn).last().map(String::as_str), Some("reglage"));
    // Les imputations d'un avoir.
    let f = facture_emise(&mut conn, client, 100_00);
    let av = crate::ventes::transferts::crediter(&mut conn, f.id, crate::ventes::NatureAvoir::Annulation).unwrap();
    emettre(&mut conn, av.id).unwrap();
    let g = facture_emise(&mut conn, client, 50_00);
    reglements::imputer_avoir(&mut conn, av.id, vec![]).unwrap();
    reglements::imputer_avoir(&mut conn, av.id, vec![SaisieAffectation { echeance_id: g.paiement.as_ref().unwrap().echeances[0].id, montant: 60_00 }]).unwrap();
    assert_eq!(types(&conn).last().map(String::as_str), Some("imputation"));
    assert!(verification::verifier(&conn, true).unwrap().ok);
}

#[test]
fn horloge_revenue_en_arriere_signalee() {
    let (mut conn, client) = base();
    facture_emise(&mut conn, client, 100_00);
    // Le dernier enregistrement daté de demain (comme une horloge qui avançait puis a été remise).
    conn.execute_batch("DROP TRIGGER journal_scelle_fige").unwrap();
    conn.execute("UPDATE journal_scelle SET horodatage = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '+1 day') WHERE numero = (SELECT max(numero) FROM journal_scelle)", []).unwrap();
    let rapport = verification::verifier(&conn, false).unwrap();
    assert!(codes(&rapport, Gravite::Avertissement).contains(&"horloge".to_string()), "{:?}", rapport.anomalies);
    facture_emise(&mut conn, client, 100_00);
    assert!(types(&conn).contains(&"horloge_en_recul".to_string()), "{:?}", types(&conn));
}

#[test]
fn totaux_verification_et_attestation_imprimes() {
    let (mut conn, client) = base();
    let f = facture_emise(&mut conn, client, 100_00);
    encaisser(&mut conn, &f, 120_00);
    let jour = aujourd_hui();
    let t = super::periodes::par_date_de_piece(&conn, &jour, &jour).unwrap();
    let pdf = super::impression::pdf_totaux(&conn, &t, |c| c.to_string()).unwrap();
    assert!(pdf.octets.starts_with(b"%PDF-") && pdf.nom.ends_with(".pdf"), "{}", pdf.nom);
    let r = verification::verifier(&conn, true).unwrap();
    assert!(super::impression::pdf_verification(&conn, &r).unwrap().octets.starts_with(b"%PDF-"));
    let a = super::impression::pdf_attestation(&conn, super::impression::ContenuAttestation::Complete).unwrap();
    assert!(a.octets.starts_with(b"%PDF-"));
}

/// Le texte de l'attestation imprimée et celui de docs/attestation-modele.md ne divergent pas ;
/// le PDF se rend sans avertissement. Échantillon : `ANVAYA_ECHANTILLONS_DIR=…`.
#[test]
fn attestation_conforme_au_modele_documente() {
    use super::impression::{donnees_attestation, pdf_attestation, ContenuAttestation, COUVERT, NON_COUVERT};
    let doc = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/attestation-modele.md")).unwrap().replace('\r', "");
    for e in COUVERT.iter().chain(NON_COUVERT) {
        assert!(doc.contains(&format!("**{}**", e.gras)), "« {} » absent du modèle documenté", e.gras);
        assert!(e.suite.trim().is_empty() || doc.contains(e.suite.trim()), "« {} » absent du modèle documenté", e.suite.trim());
        for s in e.sous {
            assert!(doc.contains(&format!("- {s}")), "« {s} » absent du modèle documenté");
        }
    }
    // Version 0.x : modèle de la 1.0.0, blancs, filigrane. Le document complet est celui que
    // l'éditeur signe pour tous les utilisateurs : son volet 2 reste en blanc.
    let entreprise = "Menuiserie Exemple (SIREN 732829320)";
    let d = donnees_attestation("0.3.0", entreprise, Some("02/01/2027"), ContenuAttestation::Complete, None).to_string();
    for attendu in [
        "MODÈLE",
        "Je soussigné, GACHE Andrei, personne physique, éditeur du logiciel anvaya",
        "dans sa version n° 1.0.0",
        "racine suivante : 1 et",
        "mis sur le marché à compter du 22/12/2026",
        "Fait à Nantes, le 22/12/2026,",
        "représentant légal de ____________, certifie",
        "depuis le ____________.",
        "Cette attestation n'a de valeur que si son volet 2",
        "Société d'essai (fonction « école »).",
        "de chaque jour d'activité, de chaque mois et de chaque exercice",
    ] {
        assert!(d.contains(attendu), "« {attendu} » absent de l'attestation");
    }
    assert!(!d.contains("Menuiserie Exemple") && !d.contains("02/01/2027"), "volet 2 vierge dans le document à signer");
    assert!(!d.contains("numéro de licence") && !d.contains(" OU ") && !d.contains("sans trou"), "choix du modèle tranchés, rien d'excessif");
    // Version attestée : ni filigrane ni mention de modèle.
    let v1 = donnees_attestation("1.0.0", entreprise, None, ContenuAttestation::Complete, None).to_string();
    assert!(!v1.contains("MODÈLE") && !v1.contains("pas encore attesté") && v1.contains("dans sa version n° 1.0.0"), "{v1}");

    // Volet 2 seul, pour l'entreprise : prérempli (raison sociale, SIREN, mise en service), sans
    // le texte de l'éditeur ; il renvoie au volet 1 signé.
    let v2 = donnees_attestation("1.0.0", entreprise, Some("02/01/2027"), ContenuAttestation::Volet2, Some("ab12")).to_string();
    assert!(v2.contains("représentant légal de Menuiserie Exemple (SIREN 732829320), certifie") && v2.contains("depuis le 02/01/2027."), "{v2}");
    assert!(v2.contains("Volet 1 : l'attestation signée par l'éditeur") && v2.contains("empreinte SHA-256 : ab12"), "{v2}");
    assert!(!v2.contains("Je soussigné, GACHE Andrei") && !v2.contains("I. Volet 1"), "{v2}");

    // Le fichier signé de la version majeure compilée (src-tauri/attestation) est intégré tel quel ;
    // sans lui, rien n'est intégré.
    match super::impression::ATTESTATION_SIGNEE {
        Some(octets) => {
            assert!(octets.starts_with(b"%PDF-"));
            assert_eq!(super::impression::pdf_attestation_signee().unwrap().octets, octets);
            assert_eq!(super::impression::empreinte_attestation_signee().unwrap().len(), 64);
        }
        None => assert!(super::impression::pdf_attestation_signee().is_err()),
    }

    let (conn, _) = base();
    for (contenu, nom) in [(ContenuAttestation::Complete, "attestation.pdf"), (ContenuAttestation::Volet2, "attestation-volet2.pdf")] {
        let a = pdf_attestation(&conn, contenu).unwrap();
        assert!(a.octets.starts_with(b"%PDF-") && a.avertissements.is_empty(), "{contenu:?} : {:?}", a.avertissements);
        if let Ok(dossier) = std::env::var("ANVAYA_ECHANTILLONS_DIR") {
            std::fs::create_dir_all(&dossier).unwrap();
            std::fs::write(std::path::Path::new(&dossier).join(nom), &a.octets).unwrap();
        }
    }
}

#[test]
fn exercice_termine_sans_archive_rappele() {
    use super::archives;
    use super::commands::{exercices_sans_archive, ExerciceSansArchive};
    let d = Dossier::new("rappel-archive");
    let (mut conn, client) = base();
    let f = facture_emise(&mut conn, client, 1_000_00);
    let jour = aujourd_hui();
    let annee: i32 = jour[..4].parse().unwrap();
    let fin = format!("{annee}-12-31");
    let lendemain = format!("{}-01-01", annee + 1);
    // Exercice en cours : rien à archiver.
    assert!(exercices_sans_archive(&conn, &jour).unwrap().is_empty());
    // Exercice terminé avec une vente : à archiver, tant que l'archive ne le couvre pas.
    let attendu = vec![ExerciceSansArchive { du: format!("{annee}-01-01"), au: fin.clone() }];
    assert_eq!(exercices_sans_archive(&conn, &lendemain).unwrap(), attendu);
    archives::generer(&conn, &jour, &jour, &d.0).unwrap();
    assert_eq!(exercices_sans_archive(&conn, &lendemain).unwrap(), attendu, "une archive partielle ne couvre pas l'exercice");
    archives::generer(&conn, &format!("{annee}-01-01"), &fin, &d.0).unwrap();
    assert!(exercices_sans_archive(&conn, &lendemain).unwrap().is_empty());
    let _ = f;
}

#[test]
fn factice_sur_les_etats_et_lettres_d_une_societe_d_essai() {
    use super::impression::marquer_essai;
    use crate::i18n::Langue;
    let (conn, _) = base();
    let mut etat = serde_json::json!({ "filigrane": null });
    marquer_essai(&conn, Langue::Fr, &mut etat).unwrap();
    assert!(etat["filigrane"].is_null(), "une vraie société n'a pas de filigrane");
    conn.execute("UPDATE societe SET essai = 1 WHERE id = 1", []).unwrap();
    marquer_essai(&conn, Langue::Fr, &mut etat).unwrap();
    assert_eq!(etat["filigrane"], "FACTICE");
    let mut brouillon = serde_json::json!({ "filigrane": "BROUILLON" });
    marquer_essai(&conn, Langue::Fr, &mut brouillon).unwrap();
    assert_eq!(brouillon["filigrane"], "BROUILLON", "un brouillon garde son filigrane");
}
