//! Tests de non-régression du quatrième audit de l'assistant de chiffrage : prix (tableau,
//! éco-contribution, promotions, quantités), codes, partage, garde-fous et robustesse.

use rusqlite::Connection;
use serde_json::{json, Value};

use super::etat::SaisieConfiguration;
use super::exemple::{self, Exemple};
use super::modeles::{self, Element, SaisieEtape, SaisieModele, SaisieSousProduit};
use super::questions;
use super::{evaluer, DemandeConfiguration, EtatConfiguration};
use crate::catalogue::evaluation::EcoDetail;
use crate::db::ouvrir_en_memoire;
use crate::error::{AppError, Resultat};

fn fenetre() -> (Connection, i64, i64) {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let bilan = exemple::installer_exemple(&mut conn, Exemple::Fenetre).unwrap();
    let modele: i64 = conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [bilan.article_id], |r| r.get(0)).unwrap();
    (conn, bilan.article_id, modele)
}

fn essai(conn: &Connection, article_id: i64, v: Value) -> EtatConfiguration {
    let saisie: SaisieConfiguration = serde_json::from_value(v).unwrap();
    evaluer(conn, &DemandeConfiguration { article_id, saisie, ..Default::default() }).unwrap()
}

fn champ<T: std::fmt::Debug>(r: Resultat<T>) -> (String, String) {
    match r {
        Err(AppError::Validation { champ, message } | AppError::Doublon { champ, message }) => (champ, message),
        autre => panic!("erreur attendue, obtenu {autre:?}"),
    }
}

fn eur(e: f64) -> i64 {
    (e * 10_000.0).round() as i64
}

fn dimensions() -> Value {
    json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } })
}

// --- Prix --------------------------------------------------------------------------------------

/// 1 : enregistrer le tableau de prix garde les réglages de son barème (prix minimum, dates…).
#[test]
fn tableau_garde_les_reglages_de_son_bareme() {
    let (mut conn, fen, _) = fenetre();
    let b = super::grille::bareme_du_tableau(&conn, fen).unwrap().expect("tableau");
    conn.execute("UPDATE baremes SET prix_min = 1000000, type = 'promotion', fin = '2099-12-31' WHERE id = ?1", [b]).unwrap();
    let mut g = super::grille::lire(&conn, fen).unwrap().grille;
    g.prix[0][0] = g.prix[0][0].map(|p| p + eur(1.0));
    super::grille::enregistrer(&mut conn, fen, g).unwrap();
    let apres = super::grille::bareme_du_tableau(&conn, fen).unwrap().expect("tableau");
    let (min, genre, fin): (Option<i64>, String, Option<String>) =
        conn.query_row("SELECT prix_min, type, fin FROM baremes WHERE id = ?1", [apres], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
    assert_eq!((apres, min, genre.as_str(), fin.as_deref()), (b, Some(1_000_000), "promotion", Some("2099-12-31")));
}

/// 2 : une éco-contribution en formule lit les réponses de la configuration.
#[test]
fn eco_contribution_qui_lit_les_dimensions() {
    let (conn, fen, _) = fenetre();
    conn.execute("INSERT INTO articles_eco_contributions (article_id, filiere, expression_montant) VALUES (?1, 'ameublement', '0.001 * largeur')", [fen]).unwrap();
    let e = essai(&conn, fen, dimensions());
    assert_eq!(e.prix.eco_contribution, eur(1.2), "{:?} {:?}", e.prix, e.avertissements);
}

/// 5 : les montants d'une même filière se compensent, quel que soit le code de leur barème.
#[test]
fn eco_compensee_par_filiere() {
    let ligne = |code: &str, montant: f64| EcoDetail { filiere: "ameublement".into(), code: Some(code.into()), libelle: None, montant: eur(montant) };
    let c = super::prix::Chiffrage { eco: vec![ligne("AM-12", 12.0), ligne("AM-PT1", -0.8), ligne("AM-PT2", 1.2)], ..Default::default() };
    let e = super::prix::eco_positive(&c);
    assert_eq!((e.len(), e[0].montant, e[0].code.as_deref()), (1, eur(12.4), Some("AM-12")));
}

/// 6 : une promotion en % avec un prix minimum reste un candidat pour un produit configuré.
#[test]
fn promotion_ramenee_a_son_minimum() {
    let (conn, fen, _) = fenetre();
    let prix = essai(&conn, fen, dimensions()).prix.prix_unitaire;
    let minimum = prix - eur(50.0);
    conn.execute_batch(&format!(
        "INSERT INTO baremes (id, catalogue_id, code, nom, sorte, type, remise, prix_min) VALUES (9901, 1, 'PROMO', 'Promo', 'vente', 'promotion', 3000, {minimum});
         INSERT INTO articles_baremes (article_id, bareme_id) VALUES ({fen}, 9901);"
    ))
    .unwrap();
    let e = essai(&conn, fen, dimensions());
    assert_eq!(e.propose.map(|p| p.propose.prix_net), Some(minimum));
}

/// 11 : un oui/non posé sans réponse vaut « non ».
#[test]
fn oui_non_sans_reponse_vaut_non() {
    let (conn, fen, _) = fenetre();
    let e = essai(&conn, fen, dimensions());
    let pose = e.etapes.iter().flat_map(|x| x.questions.iter()).find(|q| q.code == "pose").expect("pose");
    assert_eq!(pose.valeur, json!(false));
}

/// 14 : la quantité d'un article ajouté par une règle s'arrondit une fois, sur la ligne.
#[test]
fn quantite_ajoutee_arrondie_sur_la_ligne() {
    let (conn, fen, _) = fenetre();
    conn.execute("UPDATE regles SET expression = '1 / 3' WHERE nom = 'Pose de la fenêtre'", []).unwrap();
    let saisie = json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "pose": true } });
    let p = crate::ventes::prix::preparer_lignes(
        &conn,
        &crate::ventes::model::ContexteLignes::default(),
        &[crate::ventes::model::DemandeLigne { article_id: fen, quantite: Some(300_000), configuration: Some(serde_json::from_value(saisie).unwrap()) }],
    )
    .unwrap()
    .remove(0);
    let pose = p.sous_lignes.iter().find(|s| s.ligne.code.as_deref() == Some("MO-POSE")).expect("pose");
    assert_eq!(pose.ligne.quantite, 100_000, "⅓ h × 300 = 100 h");
}

/// 16 : un avertissement que la configuration retenue a aussi ne rend pas les variantes
/// impossibles.
#[test]
fn variante_et_avertissement_commun() {
    let (conn, fen, _) = fenetre();
    conn.execute("UPDATE articles SET prix_vente = NULL, prix_achat = NULL WHERE code = 'MO-POSE'", []).unwrap();
    let e = essai(
        &conn,
        fen,
        json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "pose": true }, "variantes": [{ "nom": "Chêne", "reponses": { "essence": "chene" } }] }),
    );
    assert!(e.avertissements.iter().any(|a| a.contains("sur demande")), "{:?}", e.avertissements);
    assert!(e.variantes[0].possible, "{:?}", e.variantes[0]);
}

// --- Codes -------------------------------------------------------------------------------------

/// 37 : un code dont la fin est un champ vide (et des espaces) s'écrit et se relit.
#[test]
fn code_qui_finit_sur_un_champ_vide() {
    let (mut conn, fen, modele) = fenetre();
    conn.execute("UPDATE questions_reponses SET code_externe = upper(substr(code, 1, 2)) WHERE question_id = (SELECT id FROM questions WHERE code = 'essence')", [])
        .unwrap();
    let mut m = modeles::lire(&conn, modele).unwrap().modele;
    m.gabarit_code = Some("{essence} {largeur:4} {hauteur_imposte:4}".into());
    modeles::enregistrer(&mut conn, m).unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "essence": "chene", "imposte": "aucune" } }));
    assert_eq!(e.code.as_deref(), Some("CH 1200"), "{:?}", e.code_absent);
}

// --- Éditeurs et garde-fous --------------------------------------------------------------------

/// 28 : « l'intérieur, et l'extérieur d'une autre couleur » s'enregistre.
#[test]
fn deux_couleurs_enregistrees() {
    let (mut conn, _, _) = fenetre();
    let id: i64 = conn.query_row("SELECT id FROM questions WHERE code = 'couleur_ext'", [], |r| r.get(0)).unwrap();
    let mut q = questions::lire(&conn, id).unwrap().question;
    q.reponses[0].dessin.couleur = Some("#ffffff".into());
    q.reponses[0].dessin.cible_couleur = Some("differentes".into());
    q.reponses[0].dessin.couleur_exterieure = Some("#333333".into());
    questions::enregistrer(&mut conn, q.clone()).unwrap();
    let relue = questions::lire(&conn, id).unwrap().question;
    assert_eq!(relue.reponses[0].dessin.couleur_exterieure.as_deref(), Some("#333333"));
    q.reponses[0].dessin.couleur_exterieure = Some("gris".into());
    assert!(champ(questions::enregistrer(&mut conn, q)).0.ends_with("couleurExterieure"));
}

/// 13 : les valeurs standard d'un article restent dans ses bornes.
#[test]
fn valeurs_standard_de_l_article_bornees() {
    let (mut conn, fen, _) = fenetre();
    let mut r = super::reglages::lire(&conn, fen).unwrap();
    let i = r.questions.iter().position(|x| x.code == "largeur").unwrap();
    r.questions[i].valeurs_standard = Some(vec![800.0, 80_012_001_800.0]);
    let (c, _) = champ(super::reglages::enregistrer(&mut conn, fen, r));
    assert!(c.ends_with(".valeursStandard"), "{c}");
}

/// 18-20 : six niveaux de sous-produits imbriqués sont refusés.
#[test]
fn profondeur_des_sous_produits_bornee() {
    let (mut conn, _, _) = fenetre();
    let mut enfant: Option<i64> = None;
    let mut refus = None;
    for k in 0..7 {
        let mut elements = vec![Element::Etape(SaisieEtape { libelle: "A".into(), ..Default::default() })];
        if let Some(e) = enfant {
            elements.push(Element::SousProduit(SaisieSousProduit {
                code: "s".into(),
                libelle: "S".into(),
                modele_enfant_id: Some(e),
                nombre_min: 1,
                nombre_max: Some(1),
                ..Default::default()
            }));
        }
        let saisie = SaisieModele {
            id: None,
            code: Some(format!("NIV{k}")),
            nom: format!("Niveau {k}"),
            texte_devis: None,
            dessin: "aucun".into(),
            actif: true,
            elements,
            regles: Vec::new(),
            gabarit_code: None,
            imprimer_code: false,
        };
        match modeles::enregistrer(&mut conn, saisie) {
            Ok(m) => enfant = m.modele.id,
            Err(e) => {
                refus = Some((k, e));
                break;
            }
        }
    }
    let (k, e) = refus.expect("refusé avant 7 niveaux");
    assert_eq!(k, 6, "le 6e niveau sous le produit est refusé : {e}");
    assert!(e.to_string().contains("plus de 5 niveaux"), "{e}");
}

/// 33 : une nouvelle étape au libellé d'une étape plus bas dans la liste prend un autre code.
#[test]
fn code_d_etape_construit_sans_conflit() {
    let (mut conn, _, modele) = fenetre();
    let mut m = modeles::lire(&conn, modele).unwrap().modele;
    let libelle = m
        .elements
        .iter()
        .find_map(|e| match e {
            Element::Etape(et) => Some(et.libelle.clone()),
            _ => None,
        })
        .unwrap();
    m.elements.insert(0, Element::Etape(SaisieEtape { libelle, ..Default::default() }));
    modeles::enregistrer(&mut conn, m).unwrap();
}

/// 40 : une variable du dessin ajoutée après la publication marque le modèle « modifié ».
#[test]
fn variable_du_dessin_comptee() {
    let (mut conn, _, modele) = fenetre();
    super::publication::publier(&mut conn, modele, None, None).unwrap();
    conn.execute("INSERT INTO variables (catalogue_id, code, type, valeur_defaut) SELECT catalogue_id, 'dessin_essai', 'nombre', '3' FROM variables LIMIT 1", [])
        .unwrap();
    assert!(super::publication::etat(&conn, modele).unwrap().articles.iter().any(|a| a.modifie));
}

// --- Robustesse --------------------------------------------------------------------------------

/// 24 : une chaîne de 300 additions est refusée, sans débordement de pile.
#[test]
fn chaine_d_operations_bornee() {
    let f = vec!["1"; 300].join("+");
    let e = crate::expression::Expression::analyser(&f).unwrap_err();
    assert!(e.message.contains("opérations enchaînées"), "{}", e.message);
    assert!(crate::expression::Expression::analyser(&vec!["1"; 100].join("+")).is_ok());
}

/// 26 : un « É » dans un code APE ou un identifiant SEPA est refusé, sans planter.
#[test]
fn identifiants_non_ascii() {
    assert!(!crate::commun::identifiants::ape_valide("123É"));
    assert!(!crate::commun::identifiants::ics_valide("FR12ABÉ12345"));
}

/// 42 : un JPEG avec des octets de remplissage entre deux segments donne ses dimensions.
#[test]
fn jpeg_avec_remplissage() {
    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
    jpeg.extend([0u8; 14]);
    jpeg.extend([0x00, 0x00]);
    jpeg.extend([0xFF, 0xC0, 0x00, 0x11, 0x08, 0x01, 0xE0, 0x02, 0x80]);
    assert_eq!(crate::commun::fichiers::dimensions_image(&jpeg), Some((640, 480)));
}
