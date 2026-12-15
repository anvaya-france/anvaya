//! Tests de l'étape U2 : brouillon, cas de test, publication datée et retour arrière des
//! modèles de configuration.

use rusqlite::Connection;
use serde_json::{json, Value};

use super::cas_test::{self, SaisieCasTest, StatutCas};
use super::etat::SaisieConfiguration;
use super::exemple::{self, Exemple};
use super::publication::{self, EtatVersion};
use super::questions;
use super::{evaluer, DemandeConfiguration, EtatConfiguration};
use crate::db::ouvrir_en_memoire;
use crate::error::AppError;
use crate::ventes::repo::aujourd_hui;

fn avec(e: Exemple) -> (Connection, i64, i64) {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let bilan = exemple::installer_exemple(&mut conn, e).unwrap();
    let modele: i64 = conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [bilan.article_id], |r| r.get(0)).unwrap();
    (conn, bilan.article_id, modele)
}

fn saisie(v: Value) -> SaisieConfiguration {
    serde_json::from_value(v).unwrap()
}

/// Évaluation : le brouillon, ou la version en vigueur à la date (aujourd'hui par défaut).
fn essai(conn: &Connection, article_id: i64, v: Value, brouillon: bool, date: Option<&str>) -> EtatConfiguration {
    evaluer(conn, &DemandeConfiguration { article_id, saisie: saisie(v), brouillon, date: date.map(String::from), ..Default::default() }).unwrap()
}

fn eur(e: f64) -> i64 {
    (e * 10_000.0).round() as i64
}

fn champ<T: std::fmt::Debug>(r: crate::error::Resultat<T>) -> (String, String) {
    match r {
        Err(AppError::Validation { champ, message } | AppError::Doublon { champ, message }) => (champ, message),
        autre => panic!("erreur attendue, obtenu {autre:?}"),
    }
}

/// Le jour suivant (AAAA-MM-JJ).
fn lendemain(jour: &str) -> String {
    (chrono::NaiveDate::parse_from_str(jour, "%Y-%m-%d").unwrap() + chrono::Duration::days(1)).format("%Y-%m-%d").to_string()
}

/// Change le prix de la réponse « Deux vantaux » dans le brouillon (par l'éditeur de questions :
/// les barèmes des réponses sont recréés).
fn prix_deux_vantaux(conn: &mut Connection, euros: f64) {
    let id: i64 = conn.query_row("SELECT id FROM questions WHERE code = 'composition'", [], |r| r.get(0)).unwrap();
    let mut q = questions::lire(conn, id).unwrap().question;
    let r = q.reponses.iter_mut().find(|r| r.code.as_deref() == Some("2v")).unwrap();
    r.prix.prix = Some(eur(euros));
    questions::enregistrer(conn, q).unwrap();
}

#[test]
fn instantane_identique_au_direct() {
    for exemple in [Exemple::Fenetre, Exemple::Pc, Exemple::Velo] {
        let (mut conn, article, modele) = avec(exemple);
        let brouillon = essai(&conn, article, json!({}), true, None);
        assert!(brouillon.brouillon && brouillon.version.is_none());
        publication::publier(&mut conn, modele, None, Some("Première version")).unwrap();
        let depart = std::time::Instant::now();
        let publie = essai(&conn, article, json!({}), false, None);
        assert!(depart.elapsed().as_millis() < 1500, "évaluation publiée trop lente");
        assert_eq!(publie.version.as_ref().map(|v| v.numero), Some(1), "{exemple:?}");
        // Même configuration, mêmes prix, mêmes vignettes : seule la version les distingue.
        assert_eq!(
            (&publie.prix, &publie.etapes, &publie.texte, &publie.nomenclature, &publie.description),
            (&brouillon.prix, &brouillon.etapes, &brouillon.texte, &brouillon.nomenclature, &brouillon.description),
            "{exemple:?}"
        );
        assert_eq!(publie.configuration["modele"]["version"]["numero"], json!(1), "la copie de la ligne garde la version");
        assert_eq!(brouillon.configuration["modele"]["version"], Value::Null);
        // Rien n'a changé depuis : le brouillon est identique à la version.
        let etat = publication::etat(&conn, modele).unwrap();
        assert!(etat.articles.iter().all(|a| a.version == Some(1) && !a.modifie), "{etat:?}");
    }
}

#[test]
fn le_devis_garde_la_version_publiee() {
    let (mut conn, fen, modele) = avec(Exemple::Fenetre);
    let dimensions = json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } });
    // Jamais publié : le brouillon s'applique partout (rien ne change pour une base existante).
    prix_deux_vantaux(&mut conn, 130.0);
    assert_eq!(essai(&conn, fen, dimensions.clone(), false, None).prix.prix_unitaire, eur(880.0));
    prix_deux_vantaux(&mut conn, 120.0);

    publication::publier(&mut conn, modele, None, None).unwrap();
    prix_deux_vantaux(&mut conn, 150.0);
    // Le devis (version publiée) garde 870 € ; l'essai du brouillon montre 900 €.
    let devis = essai(&conn, fen, dimensions.clone(), false, None);
    assert_eq!((devis.prix.prix_unitaire, devis.version.as_ref().map(|v| v.numero)), (eur(870.0), Some(1)));
    assert_eq!(essai(&conn, fen, dimensions.clone(), true, None).prix.prix_unitaire, eur(900.0));
    let etat = publication::etat(&conn, modele).unwrap();
    assert!(etat.articles.iter().any(|a| a.article_id == fen && a.modifie), "brouillon modifié depuis la version 1");

    // Publication datée de demain : un devis d'aujourd'hui garde la version 1.
    let aujourdhui = aujourd_hui();
    let demain = lendemain(&aujourdhui);
    let v2 = publication::publier(&mut conn, modele, Some(&demain), Some("Hausse des vantaux")).unwrap();
    assert_eq!((v2.numero, v2.etat), (2, EtatVersion::Programmee));
    assert_eq!(essai(&conn, fen, dimensions.clone(), false, Some(&aujourdhui)).prix.prix_unitaire, eur(870.0));
    assert_eq!(essai(&conn, fen, dimensions.clone(), false, Some(&demain)).prix.prix_unitaire, eur(900.0));
    // Une date d'effet passée est refusée.
    let hier = (chrono::NaiveDate::parse_from_str(&aujourdhui, "%Y-%m-%d").unwrap() - chrono::Duration::days(1)).format("%Y-%m-%d").to_string();
    assert_eq!(champ(publication::publier(&mut conn, modele, Some(&hier), None)).0, "dateEffet");

    // Annuler la version programmée ; une version en vigueur ne s'annule pas.
    publication::annuler_programmee(&mut conn, v2.id).unwrap();
    assert_eq!(essai(&conn, fen, dimensions.clone(), false, Some(&demain)).prix.prix_unitaire, eur(870.0));
    let v1 = publication::etat(&conn, modele).unwrap().versions.into_iter().find(|v| v.numero == 1).unwrap();
    assert_eq!(v1.etat, EtatVersion::EnVigueur);
    assert_eq!(champ(publication::annuler_programmee(&mut conn, v1.id)).0, "version");

    // Retour arrière : republier la version 1 après en avoir publié une autre.
    let v3 = publication::publier(&mut conn, modele, None, None).unwrap();
    assert_eq!(essai(&conn, fen, dimensions.clone(), false, None).prix.prix_unitaire, eur(900.0));
    let v4 = publication::republier(&mut conn, v1.id, None, None).unwrap();
    assert_eq!((v4.numero, v4.source_numero, v4.note.as_deref()), (4, Some(1), Some("Reprise de la version 1")));
    let devis = essai(&conn, fen, dimensions, false, None);
    assert_eq!((devis.prix.prix_unitaire, devis.version.map(|v| v.numero)), (eur(870.0), Some(4)));
    let etat = publication::etat(&conn, modele).unwrap();
    assert_eq!(etat.versions.iter().map(|v| (v.numero, v.etat)).collect::<Vec<_>>(), [(4, EtatVersion::EnVigueur), (3, EtatVersion::Ancienne), (1, EtatVersion::Ancienne)]);
    assert_ne!(v3.id, v4.id);
    // Une version publiée ne se modifie pas.
    assert!(conn.execute("UPDATE modeles_versions SET note = 'x' WHERE id = ?1", [v4.id]).is_err());
}

#[test]
fn les_cas_de_test_bloquent_un_prix_inattendu() {
    let (mut conn, fen, modele) = avec(Exemple::Fenetre);
    let cas = SaisieCasTest { article_id: fen, nom: "Fenêtre 1200 × 1450".into(), saisie: saisie(json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } })), quantite: None };
    let c = cas_test::enregistrer(&mut conn, modele, cas.clone()).unwrap();
    assert_eq!((c.prix_attendu, c.quantite, c.article_code.as_str()), (eur(870.0), 1000, "FEN-BOIS-SM"));
    assert_eq!(champ(cas_test::enregistrer(&mut conn, modele, cas)).0, "nom", "nom déjà pris");
    // Une configuration incomplète ne sert pas de cas de test.
    let incomplet = SaisieCasTest { article_id: fen, nom: "Trop large".into(), saisie: saisie(json!({ "reponses": { "largeur": 3000 } })), quantite: None };
    let (champ_, message) = champ(cas_test::enregistrer(&mut conn, modele, incomplet));
    assert!(champ_ == "saisie" && message.contains("complète"), "{message}");

    // Le brouillon change de prix : le cas est en écart et la publication est refusée.
    prix_deux_vantaux(&mut conn, 150.0);
    let r = cas_test::lancer(&conn, modele, None).unwrap();
    assert_eq!((r[0].statut, r[0].prix_obtenu), (StatutCas::Ecart, Some(eur(900.0))));
    let (champ_, message) = champ(publication::publier(&mut conn, modele, None, None));
    assert!(champ_ == "tests" && message.starts_with("1 cas de test sur 1"), "{message}");
    assert!(publication::etat(&conn, modele).unwrap().versions.is_empty());

    // Le nouveau prix est accepté : la publication passe, et les cas rejoués sur la version
    // publiée donnent le même prix.
    let c = cas_test::accepter_prix(&mut conn, c.id).unwrap();
    assert_eq!(c.prix_attendu, eur(900.0));
    let v = publication::publier(&mut conn, modele, None, None).unwrap();
    let r = cas_test::lancer(&conn, modele, Some(v.id)).unwrap();
    assert_eq!(r[0].statut, StatutCas::Ok);

    // Une réponse retirée rend le cas incomplet ; un cas supprimé ne compte plus.
    conn.execute("UPDATE questions_reponses SET disponible_si = 'largeur >= 1500' WHERE code = '2v'", []).unwrap();
    let r = cas_test::lancer(&conn, modele, None).unwrap();
    assert_eq!(r[0].statut, StatutCas::Ecart, "deux vantaux retirés : un vantail, autre prix");
    cas_test::supprimer(&mut conn, c.id).unwrap();
    assert!(cas_test::lister(&conn, modele).unwrap().is_empty());
}

#[test]
fn articles_images_et_archives_apres_publication() {
    let (mut conn, pc, modele) = avec(Exemple::Pc);
    // Une image de vignette publiée survit au nettoyage des images orphelines.
    conn.execute(
        "INSERT INTO medias (catalogue_id, code, type, nom_fichier, type_mime, chemin)
         VALUES ((SELECT id FROM catalogues WHERE type = 'propre'), 'MV1', 'document', 'Vignette', 'text/html', 'https://exemple.fr/vignette')",
        [],
    )
    .unwrap();
    let media: i64 = conn.last_insert_rowid();
    conn.execute("UPDATE questions_reponses SET media_id = ?1 WHERE code = 'ssd-1t'", [media]).unwrap();
    publication::publier(&mut conn, modele, None, None).unwrap();
    conn.execute("UPDATE questions_reponses SET media_id = NULL WHERE code = 'ssd-1t'", []).unwrap();
    {
        let tx = conn.transaction().unwrap();
        crate::catalogue::medias::supprimer_orphelins(&tx, &[media]).unwrap();
        tx.commit().unwrap();
    }
    let reste: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM medias WHERE id = ?1)", [media], |r| r.get(0)).unwrap();
    assert!(reste, "l'image de la version publiée est gardée");

    // Un article archivé après la publication n'est plus proposé, comme en direct.
    conn.execute("UPDATE articles SET statut = 'archive' WHERE code = 'SSD-4T'", []).unwrap();
    let e = essai(&conn, pc, json!({}), false, None);
    let stockage: Vec<&str> = e.etapes.iter().flat_map(|x| x.questions.iter()).find(|q| q.code == "stockage").unwrap().reponses.iter().map(|r| r.code.as_str()).collect();
    assert_eq!((stockage, e.version.map(|v| v.numero)), (vec!["ssd-1t", "ssd-2t"], Some(1)));

    // Un article relié au modèle après la publication reste en direct jusqu'à la suivante.
    let u: i64 = conn.query_row("SELECT id FROM unites WHERE code = 'u'", [], |r| r.get(0)).unwrap();
    let t20: i64 = conn.query_row("SELECT id FROM taux_tva WHERE taux = 2000 LIMIT 1", [], |r| r.get(0)).unwrap();
    let autre = crate::catalogue::repo::creer(
        &mut conn,
        crate::catalogue::model::SaisieArticle {
            code: Some("PC-BUREAU".into()),
            designation: Some("PC de bureau".into()),
            unite_id: Some(u),
            taux_tva_id: Some(t20),
            mode_prix: Some(crate::catalogue::ModePrix::Fixe),
            prix_vente: Some(eur(89.0)),
            modele_configuration_id: Some(modele),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    assert!(essai(&conn, autre, json!({}), false, None).version.is_none());
    let etat = publication::etat(&conn, modele).unwrap();
    assert_eq!(etat.articles.iter().map(|a| (a.code.as_str(), a.version)).collect::<Vec<_>>(), [("PC-SUR-MESURE", Some(1)), ("PC-BUREAU", None)]);
    // Liste des produits configurables : la version en vigueur.
    let produits = super::lister(&conn).unwrap();
    assert_eq!(produits.iter().find(|p| p.article_id == pc).and_then(|p| p.version), Some(1));
    assert_eq!(produits.iter().find(|p| p.article_id == autre).and_then(|p| p.version), None);

    // Un sous-modèle sans article ne se publie pas seul ; un modèle désactivé ne se chiffre plus.
    conn.execute("UPDATE modeles_configuration SET actif = 0 WHERE id = ?1", [modele]).unwrap();
    let r = evaluer(&conn, &DemandeConfiguration { article_id: pc, ..Default::default() });
    assert!(matches!(r, Err(AppError::Validation { ref message, .. }) if message.contains("désactivé")), "{r:?}");
}

#[test]
fn sous_modele_seul_non_publiable() {
    let (mut conn, _, _) = avec(Exemple::Fenetre);
    let vantail: i64 = conn.query_row("SELECT id FROM modeles_configuration WHERE code = 'VANTAIL'", [], |r| r.get(0)).unwrap();
    let (champ_, message) = champ(publication::publier(&mut conn, vantail, None, None));
    assert!(champ_ == "modele" && message.contains("sous-produit"), "{message}");
}
