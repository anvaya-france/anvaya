//! Tests de l'étape U3 : valeurs standard des questions nombre, règles « ajuster le prix »,
//! lectures du tableau de prix (cote supérieure, inférieure, valeurs exactes).

use rusqlite::Connection;
use serde_json::{json, Value};

use super::etat::SaisieConfiguration;
use super::exemple::{self, Exemple};
use super::grille::{self, Lecture};
use super::modeles::{self, SaisieRegle};
use super::{deblocage, evaluer, publication, questions, reglages, DemandeConfiguration, EtatConfiguration, QuestionEtat};
use crate::db::ouvrir_en_memoire;
use crate::error::AppError;

fn fenetre() -> (Connection, i64, i64) {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let bilan = exemple::installer_exemple(&mut conn, Exemple::Fenetre).unwrap();
    let modele: i64 = conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [bilan.article_id], |r| r.get(0)).unwrap();
    (conn, bilan.article_id, modele)
}

fn essai(conn: &Connection, article_id: i64, saisie: Value) -> EtatConfiguration {
    evaluer(conn, &DemandeConfiguration { article_id, saisie: serde_json::from_value::<SaisieConfiguration>(saisie).unwrap(), ..Default::default() }).unwrap()
}

fn question<'a>(e: &'a EtatConfiguration, chemin: &str) -> &'a QuestionEtat {
    e.etapes.iter().flat_map(|x| x.questions.iter()).find(|q| q.chemin == chemin).unwrap_or_else(|| panic!("question {chemin} absente"))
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

/// Ajoute des règles au modèle de la fenêtre, par l'éditeur (contrôles compris).
fn ajouter_regles(conn: &mut Connection, modele: i64, regles: Vec<SaisieRegle>) -> crate::error::Resultat<()> {
    let mut m = modeles::lire(conn, modele)?.modele;
    m.regles.extend(regles);
    modeles::enregistrer(conn, m).map(|_| ())
}

fn regle(nom: &str, action: &str, condition: Option<&str>, expression: &str, message: Option<&str>) -> SaisieRegle {
    SaisieRegle {
        id: None,
        nom: nom.into(),
        action: action.into(),
        condition: condition.map(String::from),
        cible: None,
        expression: Some(expression.into()),
        message: message.map(String::from),
        actif: true,
    }
}

#[test]
fn valeurs_standard_heritees_et_exactes() {
    let (mut conn, fen, _) = fenetre();
    // Sans liste déclarée : les limites du tableau de prix de l'article.
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1250, "hauteur": 1400 } }));
    let l = question(&e, "largeur");
    assert_eq!((l.standards.clone(), l.exactes, l.hors_standard), (vec![800.0, 1200.0, 1800.0, 2400.0], false, true));
    assert!(!question(&e, "hauteur").hors_standard && l.erreur.is_none());

    // Valeurs exactes pour l'article : 1 250 mm est refusé, les deux voisines sont proposées.
    let mut r = reglages::lire(&conn, fen).unwrap();
    let q = r.questions.iter_mut().find(|q| q.code == "largeur").unwrap();
    assert_eq!(q.standards_modele, vec![800.0, 1200.0, 1800.0, 2400.0]);
    q.valeurs_exactes = Some(true);
    reglages::enregistrer(&mut conn, fen, r).unwrap();
    let saisie = json!({ "reponses": { "largeur": 1250, "hauteur": 1400 } });
    let e = essai(&conn, fen, saisie.clone());
    let l = question(&e, "largeur");
    assert_eq!(l.erreur.as_deref(), Some("Valeurs standard : 800, 1200, 1800 ou 2400 mm."));
    assert_eq!(l.propositions.iter().map(|p| p.valeur).collect::<Vec<_>>(), [1200.0, 1800.0]);
    let d = deblocage::debloquer(&conn, &DemandeConfiguration { article_id: fen, saisie: serde_json::from_value(saisie).unwrap(), ..Default::default() }, "largeur", None).unwrap();
    assert_eq!(d.propositions.iter().map(|p| p.texte.as_str()).collect::<Vec<_>>(), ["Largeur : 1200 mm", "Largeur : 1800 mm"]);

    // Une liste sur la question remplace celle du tableau ; celle de l'article remplace les deux.
    let id: i64 = conn.query_row("SELECT id FROM questions WHERE code = 'largeur'", [], |r| r.get(0)).unwrap();
    let mut sq = questions::lire(&conn, id).unwrap().question;
    sq.valeurs_standard = vec![1500.0, 1000.0, 1000.0];
    questions::enregistrer(&mut conn, sq).unwrap();
    assert_eq!(questions::lire(&conn, id).unwrap().question.valeurs_standard, vec![1000.0, 1500.0], "triées, sans doublon");
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1000, "hauteur": 1400 } }));
    assert_eq!((question(&e, "largeur").standards.clone(), question(&e, "largeur").erreur.clone()), (vec![1000.0, 1500.0], None));
    let mut r = reglages::lire(&conn, fen).unwrap();
    r.questions.iter_mut().find(|q| q.code == "largeur").unwrap().valeurs_standard = Some(vec![1100.0]);
    reglages::enregistrer(&mut conn, fen, r).unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1000, "hauteur": 1400 } }));
    assert_eq!(question(&e, "largeur").erreur.as_deref(), Some("Valeurs standard : 1100 mm."));
    // Une valeur standard hors des bornes de la question est refusée.
    let mut sq = questions::lire(&conn, id).unwrap().question;
    sq.valeurs_standard = vec![5000.0];
    assert_eq!(champ(questions::enregistrer(&mut conn, sq)).0, "valeursStandard.0");
}

#[test]
fn regles_ajuster_le_prix() {
    let (mut conn, fen, modele) = fenetre();
    let standard = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1400 } }));
    let hors = essai(&conn, fen, json!({ "reponses": { "largeur": 1250, "hauteur": 1400 } }));
    let base_hors = hors.prix.base.unwrap();
    ajouter_regles(
        &mut conn,
        modele,
        vec![
            regle(
                "Hors standard",
                "ajuster_prix",
                Some("NOT est_standard(largeur) OR NOT est_standard(hauteur)"),
                "montant.base * 0.10",
                Some("Hors standard : {largeur} × {hauteur} mm"),
            ),
            regle("Triple vitrage majoré", "ajuster_prix", None, "montant.vitrage * 0.5", None),
            regle("Prix minimum", "ajuster_prix", None, "greatest(0, 500 - montant.total)", Some("Minimum de commande")),
        ],
    )
    .unwrap();

    // Hors standard : 10 % du prix de base, sous le nom écrit dans le message.
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1250, "hauteur": 1400 } }));
    let ligne = e.prix.options.iter().find(|o| o.libelle == "Hors standard : 1250 × 1400 mm").expect("majoration dans le détail");
    assert_eq!(ligne.montant, (base_hors as f64 * 0.10).round() as i64);
    assert_eq!(e.prix.prix_unitaire, hors.prix.prix_unitaire + ligne.montant);
    assert!(e.anomalies.is_empty() && e.avertissements.is_empty(), "{:?} {:?}", e.anomalies, e.avertissements);
    // Dimensions standard : pas de majoration ; le minimum ne joue pas au-dessus de 500 €.
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1400 } }));
    assert_eq!(e.prix.prix_unitaire, standard.prix.prix_unitaire);
    // Une question : la moitié de la plus-value du triple vitrage, sous le nom de la règle.
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1400, "vitrage": "tv" } }));
    let tv = e.prix.options.iter().find(|o| o.libelle.starts_with("Vitrage")).unwrap().montant;
    assert_eq!(e.prix.options.iter().find(|o| o.libelle == "Triple vitrage majoré").map(|o| o.montant), Some((tv as f64 * 0.5).round() as i64));
    // Le minimum : une petite fenêtre (420 € au tableau) est portée à 500 €.
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 500, "hauteur": 500, "composition": "1v" } }));
    assert_eq!(e.prix.prix_unitaire, eur(500.0));
    assert!(e.prix.options.iter().any(|o| o.libelle == "Minimum de commande"));
    // Le prix client et la copie de ligne suivent.
    assert_eq!(e.configuration["prixUnitaire"].as_i64(), Some(eur(500.0)));

    // Contrôles à l'enregistrement : montant.… inconnu, montant.… hors d'un ajustement, formule vide.
    let (c, m) = champ(ajouter_regles(&mut conn, modele, vec![regle("Faute", "ajuster_prix", None, "montant.inconnu", None)]));
    assert!(c.ends_with(".expression") && m.contains("montant.inconnu"), "{c} {m}");
    let mut bloquer = regle("Bloque", "bloquer", Some("montant.total > 1"), "1", Some("Trop cher"));
    bloquer.expression = None;
    let (c, m) = champ(ajouter_regles(&mut conn, modele, vec![bloquer]));
    assert!(c.ends_with(".condition") && m.contains("Ajuster le prix"), "{c} {m}");
    let mut vide = regle("Vide", "ajuster_prix", None, "", None);
    vide.expression = None;
    assert!(champ(ajouter_regles(&mut conn, modele, vec![vide])).0.ends_with(".expression"));
    // La base refuse un ajustement sans formule.
    assert!(conn
        .execute(
            "INSERT INTO regles (catalogue_id, nom, evenement, action) VALUES ((SELECT id FROM catalogues WHERE type = 'propre'), 'x', 'configuration', 'ajuster_prix')",
            [],
        )
        .is_err());
}

#[test]
fn lectures_du_tableau_de_prix() {
    let (mut conn, fen, _) = fenetre();
    let etat = grille::lire(&conn, fen).unwrap();
    assert_eq!(etat.grille.lecture, Lecture::Superieure);
    let prix = |g: &grille::GrilleDimensions, l: f64, h: f64| {
        let i = g.largeurs.iter().position(|x| *x == l).unwrap();
        let j = g.hauteurs.iter().position(|x| *x == h).unwrap();
        g.prix[j][i]
    };
    let base = |conn: &Connection, l: i64, h: i64| essai(conn, fen, json!({ "reponses": { "largeur": l, "hauteur": h, "composition": "1v" } })).prix.base;
    // Cote supérieure (« jusqu'à ») : 1 250 × 1 450 se lit dans la case 1 800 × 1 800.
    assert_eq!(base(&conn, 1250, 1450), prix(&etat.grille, 1800.0, 1800.0));

    // Cote inférieure (« à partir de ») : la case 1 200 × 1 400 ; sous la première limite, sur demande.
    let mut g = etat.grille.clone();
    g.lecture = Lecture::Inferieure;
    let relue = grille::enregistrer(&mut conn, fen, g.clone()).unwrap();
    assert_eq!((relue.grille.lecture, relue.grille.largeurs.clone(), relue.grille.prix.clone()), (Lecture::Inferieure, g.largeurs.clone(), g.prix.clone()));
    assert_eq!(base(&conn, 1250, 1450), prix(&g, 1200.0, 1400.0));
    assert_eq!(base(&conn, 2500, 2300), prix(&g, 2400.0, 2250.0), "au-delà de la dernière limite : la dernière case");
    assert_eq!(base(&conn, 700, 1450), None, "sous la première limite : sur demande");

    // Valeurs exactes : seulement les limites.
    g.lecture = Lecture::Exacte;
    assert_eq!(grille::enregistrer(&mut conn, fen, g.clone()).unwrap().grille.lecture, Lecture::Exacte);
    assert_eq!(base(&conn, 1200, 1400), prix(&g, 1200.0, 1400.0));
    assert_eq!(base(&conn, 1250, 1400), None);
    // Les limites restent les valeurs standard, quelle que soit la lecture.
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1250, "hauteur": 1400 } }));
    assert_eq!(question(&e, "largeur").standards, vec![800.0, 1200.0, 1800.0, 2400.0]);

    // Le partage garde la lecture (depuis le format 3).
    let modele: i64 = conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [fen], |r| r.get(0)).unwrap();
    let f = super::partage::exporter(&conn, modele).unwrap();
    assert!(f.version >= 3);
    assert_eq!(f.produits[0].grille.as_ref().map(|g| g.lecture), Some(Lecture::Exacte));
}

#[test]
fn versions_publiees_avant_u3_toujours_lues() {
    let (mut conn, fen, modele) = fenetre();
    publication::publier(&mut conn, modele, None, None).unwrap();
    // Une version publiée avant l'étape U3 n'a ni « standards » ni « exactes » : elle se lit.
    let contenu: String = conn.query_row("SELECT contenu FROM modeles_versions_articles WHERE article_id = ?1", [fen], |r| r.get(0)).unwrap();
    let mut v: Value = serde_json::from_str(&contenu).unwrap();
    fn retirer(v: &mut Value) {
        match v {
            Value::Object(o) => {
                o.remove("standards");
                o.remove("exactes");
                o.values_mut().for_each(retirer);
            }
            Value::Array(l) => l.iter_mut().for_each(retirer),
            _ => {}
        }
    }
    retirer(&mut v);
    let i: publication::Instantane = serde_json::from_value(v).expect("ancienne version lisible");
    assert!(i.modele.questions.iter().all(|q| q.standards.is_empty() && !q.exactes));
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1250, "hauteur": 1400 } }));
    assert_eq!(e.version.map(|v| v.numero), Some(1));
}
