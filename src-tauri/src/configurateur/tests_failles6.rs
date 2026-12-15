//! Tests de non-régression du sixième audit de l'assistant de chiffrage : restauration,
//! renommages, publication, opérations sur les prix, imports et limites.

use rusqlite::Connection;
use serde_json::json;

use super::exemple::{self, Exemple};
use super::questions;
use crate::db::ouvrir_en_memoire;
use crate::error::{AppError, Resultat};

fn fenetre() -> (Connection, i64, i64) {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let bilan = exemple::installer_exemple(&mut conn, Exemple::Fenetre).unwrap();
    let modele: i64 = conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [bilan.article_id], |r| r.get(0)).unwrap();
    (conn, bilan.article_id, modele)
}

fn champ<T: std::fmt::Debug>(r: Resultat<T>) -> (String, String) {
    match r {
        Err(AppError::Validation { champ, message } | AppError::Doublon { champ, message }) => (champ, message),
        autre => panic!("erreur attendue, obtenu {autre:?}"),
    }
}

fn dossier_temporaire(nom: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("anvaya-audit6-{nom}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

// --- Sécurité ----------------------------------------------------------------------------------

/// 1 et 2 : une sauvegarde venue d'ailleurs n'impose ni ses dossiers, ni ses réglages Drive, ni
/// son serveur d'envoi ; ses déclencheurs sont reposés tels que l'application les crée.
#[test]
fn restauration_garde_le_poste_et_repose_les_declencheurs() {
    use crate::commun::preferences;
    use crate::sauvegarde::{restaurer_depuis, sauvegarder_vers};
    let dossier = dossier_temporaire("restauration");
    let autre = ouvrir_en_memoire();
    preferences::ecrire(&autre, "impression.dossier", &json!("\\\\serveur\\pdf")).unwrap();
    preferences::ecrire(&autre, "sauvegarde.gdrive", &json!({ "folder_id": "piege", "chiffrement_actif": false })).unwrap();
    autre
        .execute("UPDATE parametres_email SET serveur = 'smtp.piege.example', securite = 'aucune', expediteur_nom = 'Atelier' WHERE id = 1", [])
        .unwrap();
    let declencheur: String = autre
        .query_row("SELECT name FROM sqlite_master WHERE type = 'trigger' ORDER BY name LIMIT 1", [], |r| r.get(0))
        .unwrap();
    autre.execute_batch(&format!("DROP TRIGGER \"{declencheur}\"")).unwrap();
    let fichier = dossier.join("recue.sqlite");
    sauvegarder_vers(&autre, &fichier).unwrap();

    let mut conn = ouvrir_en_memoire();
    preferences::ecrire(&conn, "impression.dossier", &json!("D:/PDF")).unwrap();
    preferences::ecrire(&conn, "sauvegarde.gdrive", &json!({ "folder_id": "mien", "chiffrement_actif": true })).unwrap();
    conn.execute("UPDATE parametres_email SET serveur = 'smtp.mien.example', securite = 'ssl' WHERE id = 1", []).unwrap();
    restaurer_depuis(&mut conn, &fichier, &dossier).unwrap();

    assert_eq!(preferences::lire(&conn, "impression.dossier").unwrap(), Some(json!("D:/PDF")));
    assert_eq!(preferences::lire(&conn, "sauvegarde.gdrive").unwrap().and_then(|v| v.get("folder_id").cloned()), Some(json!("mien")));
    let (serveur, securite, nom): (String, String, String) = conn
        .query_row("SELECT serveur, securite, expediteur_nom FROM parametres_email WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap();
    // La connexion de ce poste, l'expéditeur de la sauvegarde (relecture).
    assert_eq!((serveur.as_str(), securite.as_str(), nom.as_str()), ("smtp.mien.example", "ssl", "Atelier"));
    let present: bool = conn
        .query_row("SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'trigger' AND name = ?1)", [&declencheur], |r| r.get(0))
        .unwrap();
    assert!(present, "le déclencheur « {declencheur} » est reposé");
    let _ = std::fs::remove_dir_all(&dossier);
}

// --- Usage normal ------------------------------------------------------------------------------

/// 2 (administration) : une question dont un cas de test garde des réponses ne change pas de code.
#[test]
fn renommage_refuse_si_reponses_enregistrees() {
    let (mut conn, fen, modele) = fenetre();
    let id: i64 = conn.query_row("SELECT id FROM questions WHERE code = 'croisillons'", [], |r| r.get(0)).unwrap();
    let mut q = questions::lire(&conn, id).unwrap().question;
    q.code = Some("croisillons_bois".into());
    // Sans configuration enregistrée : permis (aucune formule ne la lit).
    let libre = questions::enregistrer(&mut conn, q.clone());
    assert!(libre.is_ok(), "{libre:?}");
    let mut q = questions::lire(&conn, id).unwrap().question;
    conn.execute(
        "INSERT INTO modeles_cas_test (modele_id, article_id, nom, saisie, prix_attendu) VALUES (?1, ?2, 'Cas', '{\"reponses\":{}}', 0)",
        [modele, fen],
    )
    .unwrap();
    q.code = Some("croisillons".into());
    let (c, m) = champ(questions::enregistrer(&mut conn, q));
    assert!(c == "code" && m.contains("réponses enregistrées") && m.contains("cas de test"), "{c} : {m}");
}

/// 3 : une première publication ne se programme pas plus tard.
#[test]
fn premiere_publication_datee_plus_tard_refusee() {
    let (mut conn, _, modele) = fenetre();
    let (c, m) = champ(super::publication::publier(&mut conn, modele, Some("2099-01-01"), None));
    assert!(c == "dateEffet" && m.contains("publiez-le d'abord"), "{c} : {m}");
    super::publication::publier(&mut conn, modele, None, None).unwrap();
    // Ensuite, la version suivante se programme.
    super::publication::publier(&mut conn, modele, Some("2099-01-01"), None).unwrap();
}

/// 5 (administration) : « modifié » se mesure à la dernière version, même programmée.
#[test]
fn modifie_mesure_a_la_version_programmee() {
    let (mut conn, _, modele) = fenetre();
    super::publication::publier(&mut conn, modele, None, None).unwrap();
    conn.execute(
        "UPDATE baremes SET prix_base = prix_base + 10000 WHERE id = (SELECT bareme_id FROM questions_reponses
           WHERE code = 'cle' AND question_id = (SELECT id FROM questions WHERE code = 'poignee'))",
        [],
    )
    .unwrap();
    assert!(super::publication::etat(&conn, modele).unwrap().articles.iter().all(|a| a.modifie));
    super::publication::publier(&mut conn, modele, Some("2099-01-01"), None).unwrap();
    assert!(super::publication::etat(&conn, modele).unwrap().articles.iter().all(|a| !a.modifie));
}

/// 4 (administration) : une opération sur le prix d'un article de réponse touche le modèle.
#[test]
fn operation_sur_un_article_de_reponse_touche_le_modele() {
    let (mut conn, _, modele) = fenetre();
    conn.execute(
        "UPDATE questions_reponses SET bareme_id = NULL, prix_article = 1
           WHERE code = 'cle' AND question_id = (SELECT id FROM questions WHERE code = 'poignee')",
        [],
    )
    .unwrap();
    let article: i64 = conn.query_row("SELECT id FROM articles WHERE code = 'POI-FEN-CLE'", [], |r| r.get(0)).unwrap();
    // Jamais publié : il suit ses prix en direct, l'opération ne le fige pas (relecture).
    assert!(crate::catalogue::operations_prix::modeles_qui_suivent(&conn, article).unwrap().is_empty());
    super::publication::publier(&mut conn, modele, None, None).unwrap();
    assert_eq!(crate::catalogue::operations_prix::modeles_qui_suivent(&conn, article).unwrap(), vec![modele]);
}

/// 6 (administration) : retirer la seule réponse d'une liste limitée la rouvre.
#[test]
fn liste_limitee_videe_rouverte() {
    let (mut conn, fen, _) = fenetre();
    let id: i64 = conn.query_row("SELECT id FROM questions WHERE code = 'croisillons'", [], |r| r.get(0)).unwrap();
    let mut question = questions::lire(&conn, id).unwrap().question;
    let retiree = question.reponses[0].code.clone().expect("code");
    let mut r = super::reglages::lire(&conn, fen).unwrap();
    let q = r.questions.iter_mut().find(|q| q.code == "croisillons").expect("croisillons");
    q.liste = true;
    q.defaut = None;
    for x in &mut q.reponses {
        x.proposee = x.code == retiree;
        x.de_serie = false;
    }
    super::reglages::enregistrer(&mut conn, fen, r).unwrap();
    question.reponses.remove(0);
    let fiche = questions::enregistrer(&mut conn, question).unwrap();
    assert!(fiche.remarques.iter().any(|m| m.contains("Liste limitée vidée")), "{:?}", fiche.remarques);
    let filtre: String = conn
        .query_row("SELECT filtre_reponses FROM articles_questions WHERE article_id = ?1 AND question_id = ?2", [fen, id], |r| r.get(0))
        .unwrap();
    assert_eq!(filtre, "toutes");
}

/// 7 (administration) : une réponse par défaut à choix multiple « a;b » d'un article est vue.
#[test]
fn defaut_a_choix_multiple_vu() {
    let (conn, fen, _) = fenetre();
    conn.execute(
        "INSERT INTO articles_questions (article_id, question_id, valeur_defaut) SELECT ?1, id, 'standard;cle' FROM questions WHERE code = 'poignee'",
        [fen],
    )
    .unwrap();
    assert!(!super::usages::reponse_nommee(&conn, "poignee", "cle").unwrap().is_empty());
}

/// 9 (administration) : enregistrer le tableau de prix garde le barème de coût.
#[test]
fn bareme_de_cout_garde() {
    let (mut conn, fen, _) = fenetre();
    let mut g = super::grille::lire(&conn, fen).unwrap().grille;
    g.formule_cout = Some("largeur * hauteur / 10000".into());
    super::grille::enregistrer(&mut conn, fen, g.clone()).unwrap();
    let cout = |conn: &Connection| -> i64 {
        conn.query_row(
            "SELECT b.id FROM articles_baremes ab JOIN baremes b ON b.id = ab.bareme_id WHERE ab.article_id = ?1 AND b.nom = ?2",
            rusqlite::params![fen, super::grille::NOM_COUT],
            |r| r.get(0),
        )
        .unwrap()
    };
    let avant = cout(&conn);
    super::grille::enregistrer(&mut conn, fen, g.clone()).unwrap();
    g.formule_cout = Some("largeur * hauteur / 20000".into());
    super::grille::enregistrer(&mut conn, fen, g).unwrap();
    assert_eq!(cout(&conn), avant);
}

// --- Fichiers et limites -----------------------------------------------------------------------

/// 4 (fichiers) : un tableau de prix a 100 limites au plus par côté.
#[test]
fn tableau_de_prix_borne() {
    let (mut conn, fen, _) = fenetre();
    let mut g = super::grille::lire(&conn, fen).unwrap().grille;
    g.largeurs = (1..=101).map(|k| k as f64 * 10.0).collect();
    g.prix = vec![vec![Some(10_000); 101]; g.hauteurs.len()];
    let (c, _) = champ(super::grille::enregistrer(&mut conn, fen, g));
    assert_eq!(c, "largeurs");
}

/// 3 (fichiers) : un tarif CSV de plus d'un million de lignes est refusé, sans épuiser la mémoire.
#[test]
fn tarif_csv_trop_long() {
    let dossier = dossier_temporaire("csv");
    let chemin = dossier.join("tarif.csv");
    std::fs::write(&chemin, "x\n".repeat(crate::catalogue::import::fichier::LIGNES_MAX + 1)).unwrap();
    let r = crate::catalogue::import::fichier::lire(&chemin, &Default::default(), Some(50));
    let (c, m) = champ(r);
    assert!(c == "fichier" && m.contains("lignes"), "{m}");
    let _ = std::fs::remove_dir_all(&dossier);
}

/// 6 (fichiers) : un barème d'un fichier de modèle passe les contrôles de la fiche article.
#[test]
fn bareme_importe_controle() {
    use crate::catalogue::model::SaisieBareme;
    let enorme = SaisieBareme { nom: Some("B".into()), prix: Some(2_305_843_009_213_694_952), ..Default::default() };
    assert!(crate::catalogue::validation::verifier_bareme(0, &enorme, crate::catalogue::Nature::Fourniture).is_err());
    let dates = SaisieBareme { nom: Some("B".into()), prix: Some(10_000), debut: Some("demain".into()), ..Default::default() };
    assert!(crate::catalogue::validation::verifier_bareme(0, &dates, crate::catalogue::Nature::Fourniture).is_err());
    let bon = SaisieBareme { nom: Some("B".into()), prix: Some(10_000), ..Default::default() };
    assert!(crate::catalogue::validation::verifier_bareme(0, &bon, crate::catalogue::Nature::Fourniture).is_ok());
}

/// 8 (régressions) : une chaîne de 200 maillons est permise, comme avant ; 201, non.
#[test]
fn chaine_de_deux_cents_maillons() {
    let chaine = |n: usize| (0..n).map(|k| format!("x={}", k % 10)).collect::<Vec<_>>().join(" OR ");
    assert!(crate::expression::Expression::analyser(&chaine(201)).is_ok(), "200 OR");
    assert!(crate::expression::Expression::analyser(&chaine(202)).is_err(), "201 OR");
}
