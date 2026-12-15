//! Tests de l'étape U1 : pourquoi une réponse est grisée, ce qui la rend possible, et la
//! valeur acceptée la plus proche d'un nombre refusé.

use rusqlite::Connection;
use serde_json::{json, Value};

use super::deblocage::{self, ResultatDeblocage};
use super::etat::SaisieConfiguration;
use super::exemple::{self, Exemple};
use super::{evaluer, DemandeConfiguration, EtatConfiguration, QuestionEtat, ReponseEtat};
use crate::db::ouvrir_en_memoire;

fn avec(e: Exemple) -> (Connection, i64) {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let bilan = exemple::installer_exemple(&mut conn, e).unwrap();
    (conn, bilan.article_id)
}

fn demande(article_id: i64, saisie: Value) -> DemandeConfiguration {
    DemandeConfiguration { article_id, saisie: serde_json::from_value::<SaisieConfiguration>(saisie).unwrap(), ..Default::default() }
}

fn essai(conn: &Connection, article_id: i64, saisie: Value) -> EtatConfiguration {
    evaluer(conn, &demande(article_id, saisie)).unwrap()
}

fn question<'a>(e: &'a EtatConfiguration, chemin: &str) -> &'a QuestionEtat {
    e.etapes
        .iter()
        .flat_map(|x| x.questions.iter().chain(x.emplacement.iter().flat_map(|m| m.instances.iter().flat_map(|i| i.questions.iter()))))
        .find(|q| q.chemin == chemin)
        .unwrap_or_else(|| panic!("question {chemin} absente"))
}

fn reponse<'a>(e: &'a EtatConfiguration, chemin: &str, code: &str) -> &'a ReponseEtat {
    question(e, chemin).reponses.iter().find(|r| r.code == code).unwrap_or_else(|| panic!("réponse {code} absente"))
}

/// Les phrases qui expliquent une réponse grisée.
fn motifs(e: &EtatConfiguration, chemin: &str, code: &str) -> Vec<(String, bool)> {
    let r = reponse(e, chemin, code);
    assert!(!r.disponible, "{code} devrait être grisée");
    r.indisponibilite.as_ref().expect("explication").motifs.iter().map(|m| (m.texte.clone(), m.technique)).collect()
}

fn debloquer(conn: &Connection, article_id: i64, saisie: Value, chemin: &str, reponse: Option<&str>) -> ResultatDeblocage {
    deblocage::debloquer(conn, &demande(article_id, saisie), chemin, reponse).unwrap()
}

fn textes(r: &ResultatDeblocage) -> Vec<&str> {
    r.propositions.iter().map(|p| p.texte.as_str()).collect()
}

#[test]
fn fenetre_trop_etroite_pour_deux_vantaux() {
    let (conn, fen) = avec(Exemple::Fenetre);
    let saisie = json!({ "reponses": { "largeur": 600, "hauteur": 1450, "composition": "2v" } });
    let e = essai(&conn, fen, saisie.clone());
    assert_eq!(motifs(&e, "composition", "2v"), [("Largeur : au moins 700 mm (actuellement 600 mm)".to_string(), false)]);
    // Une réponse disponible n'a pas d'explication.
    assert!(reponse(&e, "composition", "1v").disponible && reponse(&e, "composition", "1v").indisponibilite.is_none());

    // Ce qui la rend possible : la largeur la plus proche qui convient (699 ne suffit pas).
    let r = debloquer(&conn, fen, saisie.clone(), "composition", Some("2v"));
    assert!(r.complet);
    assert_eq!(textes(&r), ["Largeur : 700 mm"]);
    assert_eq!((r.propositions[0].chemin.as_str(), &r.propositions[0].valeur), ("largeur", &json!(700)));
    // Appliquée, la proposition rend la réponse disponible.
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 700, "hauteur": 1450, "composition": "2v" } }));
    assert!(reponse(&e, "composition", "2v").disponible);
    assert_eq!(question(&e, "composition").valeur, json!("2v"));
    // Rien à chercher pour une réponse déjà disponible.
    assert!(debloquer(&conn, fen, saisie, "composition", Some("1v")).propositions.is_empty());
}

#[test]
fn nombres_refuses_et_valeurs_proposees() {
    let (conn, fen) = avec(Exemple::Fenetre);
    // Bornes et pas : les valeurs acceptées les plus proches, sous le message.
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 3000, "hauteur": 1450.5 } }));
    let largeur = question(&e, "largeur");
    assert_eq!(largeur.erreur.as_deref(), Some("Au plus 2400 mm."));
    assert_eq!(largeur.propositions.iter().map(|p| (p.valeur, p.texte.as_str())).collect::<Vec<_>>(), [(2400.0, "2400 mm")]);
    let hauteur = question(&e, "hauteur");
    assert_eq!(hauteur.erreur.as_deref(), Some("Par pas de 1 mm."));
    assert_eq!(hauteur.propositions.iter().map(|p| p.valeur).collect::<Vec<_>>(), [1450.0, 1451.0]);
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 300, "hauteur": 1450 } }));
    assert_eq!(question(&e, "largeur").propositions.iter().map(|p| p.valeur).collect::<Vec<_>>(), [400.0]);
    assert!(question(&e, "hauteur").propositions.is_empty(), "une valeur acceptée n'a pas de proposition");

    // La commande donne les mêmes valeurs, vérifiées par une évaluation.
    let r = debloquer(&conn, fen, json!({ "reponses": { "largeur": 3000, "hauteur": 1450 } }), "largeur", None);
    assert_eq!(textes(&r), ["Largeur : 2400 mm"]);

    // Formule de validation : la recherche se fait pas à pas autour de la valeur refusée.
    conn.execute("UPDATE questions SET validation = 'hauteur <> 1450 AND hauteur <> 1451' WHERE code = 'hauteur'", []).unwrap();
    let saisie = json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } });
    let e = essai(&conn, fen, saisie.clone());
    assert_eq!(question(&e, "hauteur").erreur.as_deref(), Some("Valeur non valide."));
    assert!(question(&e, "hauteur").propositions.is_empty(), "une formule ne se résout pas sans essayer");
    let r = debloquer(&conn, fen, saisie, "hauteur", None);
    assert_eq!(textes(&r), ["Hauteur : 1449 mm", "Hauteur : 1452 mm"]);
}

#[test]
fn valeurs_proches_par_pas_et_bornes() {
    use super::etat::valeurs_proches;
    let (conn, fen) = avec(Exemple::Fenetre);
    let preparation = super::preparer(&conn, &demande(fen, json!({}))).unwrap();
    let mut q = preparation.modele.question("largeur").unwrap().clone();
    let d = |t: &str| t.parse::<rust_decimal::Decimal>().unwrap();
    (q.valeur_min, q.valeur_max, q.pas) = (None, Some(512.0), Some(64.0));
    assert_eq!(valeurs_proches(&q, d("96")), [d("64"), d("128")], "96 par pas de 64 : 64 ou 128");
    assert_eq!(valeurs_proches(&q, d("600")), [d("512")]);
    assert!(valeurs_proches(&q, d("128")).is_empty());
    (q.valeur_min, q.valeur_max, q.pas) = (Some(10.0), Some(100.0), Some(25.0));
    assert_eq!(valeurs_proches(&q, d("5")), [d("10")]);
    assert_eq!(valeurs_proches(&q, d("101")), [d("85")], "le maximum ramené sur le pas compté depuis le minimum");
    assert_eq!(valeurs_proches(&q, d("40")), [d("35"), d("60")]);
    (q.valeur_min, q.valeur_max, q.pas) = (None, None, Some(0.5));
    assert_eq!(valeurs_proches(&q, d("1.2")), [d("1"), d("1.5")]);
}

#[test]
fn pc_compatibilites_expliquees() {
    let (conn, pc) = avec(Exemple::Pc);
    // Processeur Intel : les cartes mères AM5 sont grisées par leur socket.
    let saisie = json!({ "reponses": { "processeur": "cpu-i5-14400f" } });
    let e = essai(&conn, pc, saisie.clone());
    assert_eq!(motifs(&e, "carte_mere", "cm-b650m"), [("Socket : LGA 1700, comme « Processeur » (cette réponse : AM5)".to_string(), false)]);
    let r = debloquer(&conn, pc, saisie, "carte_mere", Some("cm-b650m"));
    assert!(!r.propositions.is_empty() && r.propositions.iter().all(|p| p.chemin == "processeur"), "{r:?}");
    let processeurs: Vec<&str> = r.propositions.iter().filter_map(|p| p.valeur.as_str()).collect();
    assert!(processeurs.contains(&"cpu-r5-7600") && processeurs.iter().all(|c| c.starts_with("cpu-r")), "seulement des AM5 : {processeurs:?}");

    // Alimentation trop faible pour 125 + 320 + 150 W.
    let e = essai(&conn, pc, json!({ "reponses": { "processeur": "cpu-i7-14700k", "carte_mere": "cm-z790", "carte_graphique": "gpu-4080s" } }));
    assert_eq!(motifs(&e, "alimentation", "alim-550"), [("Puissance (W) : au moins 595 (cette réponse : 550)".to_string(), false)]);

    // Carte ATX : le boîtier compact ne convient pas (deux conditions, l'une ou l'autre).
    let m = motifs(&e, "boitier", "boi-compact");
    assert_eq!(m.len(), 1);
    assert!(m[0].0.starts_with("Format de carte mère : Micro-ATX (« Carte mère » : ATX) ; ou Accepte une carte ATX : oui (cette réponse :"), "{m:?}");
    assert!(!m[0].1);
}

#[test]
fn velo_question_fixee_par_une_regle() {
    let (conn, velo) = avec(Exemple::Velo);
    // Le cadre carbone n'existe pas en taille S ; la taille du cadre est fixée par celle du
    // cycliste : c'est elle qu'il faut changer.
    conn.execute(
        "UPDATE questions_reponses SET disponible_si = 'taille_cadre <> ''s''' WHERE code = 'carbone' AND question_id = (SELECT id FROM questions WHERE code = 'cadre')",
        [],
    )
    .unwrap();
    let saisie = json!({ "reponses": { "taille_cycliste": 160, "cadre": "carbone" } });
    let e = essai(&conn, velo, saisie.clone());
    assert_eq!(motifs(&e, "cadre", "carbone"), [("Taille du cadre : autre que S (150 à 164 cm) (actuellement S (150 à 164 cm))".to_string(), false)]);
    let r = debloquer(&conn, velo, saisie, "cadre", Some("carbone"));
    assert_eq!(textes(&r), ["Taille du cycliste : 165 cm"], "{r:?}");
}

#[test]
fn formule_citee_quand_elle_ne_se_traduit_pas() {
    let (conn, fen) = avec(Exemple::Fenetre);
    conn.execute("UPDATE questions_reponses SET disponible_si = 'largeur * hauteur > 2000000' WHERE code = 'tv'", []).unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }));
    let m = motifs(&e, "vitrage", "tv");
    assert_eq!(m, [("« largeur * hauteur » : plus de 2\u{202f}000\u{202f}000 (actuellement 1\u{202f}740\u{202f}000)".to_string(), true)]);
    // Ce qui la rend possible : une des deux dimensions, la plus proche.
    let r = debloquer(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }), "vitrage", Some("tv"));
    assert!(r.propositions.iter().any(|p| p.chemin == "largeur" || p.chemin == "hauteur"), "{r:?}");
    assert!(r.propositions.iter().all(|p| p.valeur.as_f64().is_some()));
}
