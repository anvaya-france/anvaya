//! Tests de non-régression du deuxième audit de l'assistant de chiffrage : fichiers et import,
//! renommages qui cassaient des formules en silence, moteur et éditeurs.

use std::collections::HashMap;

use rusqlite::Connection;
use serde_json::{json, Value};

use super::etat::SaisieConfiguration;
use super::exemple::{self, Exemple};
use super::modeles::{self, Element, SaisieRegle};
use super::questions::{self, ModePrixReponse, PrixReponse};
use super::{evaluer, usages, DemandeConfiguration, EtatConfiguration, QuestionEtat};
use crate::db::ouvrir_en_memoire;
use crate::error::{AppError, Resultat};
use crate::expression::evaluation::{ContexteSimple, Valeur};
use crate::expression::Expression;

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

fn question<'a>(e: &'a EtatConfiguration, chemin: &str) -> &'a QuestionEtat {
    e.etapes
        .iter()
        .flat_map(|x| x.questions.iter().chain(x.emplacement.iter().flat_map(|m| m.instances.iter().flat_map(|i| i.questions.iter()))))
        .find(|q| q.chemin == chemin)
        .unwrap_or_else(|| panic!("question {chemin} absente"))
}

fn champ<T: std::fmt::Debug>(r: Resultat<T>) -> (String, String) {
    match r {
        Err(AppError::Validation { champ, message } | AppError::Doublon { champ, message }) => (champ, message),
        autre => panic!("erreur attendue, obtenu {autre:?}"),
    }
}

fn question_id(conn: &Connection, code: &str) -> i64 {
    conn.query_row("SELECT id FROM questions WHERE code = ?1", [code], |r| r.get(0)).unwrap()
}

// --- Lot S : fichiers et import -------------------------------------------------------------------

/// S3 : un modèle importé aux règles innombrables est refusé avant d'écrire quoi que ce soit.
#[test]
fn import_aux_regles_innombrables_refuse() {
    let (conn, _, modele) = fenetre();
    let mut f = super::partage::exporter(&conn, modele).unwrap();
    let racine = f.modele.clone();
    let m = f.modeles.iter_mut().find(|m| m.code == racine).unwrap();
    let r = m.regles[0].clone();
    m.regles = (0..=super::partage::REGLES_IMPORT_MAX).map(|_| r.clone()).collect();
    let mut autre = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut autre).unwrap();
    let tx = autre.transaction().unwrap();
    let e = super::partage::importer_dans(&tx, &f).unwrap_err().to_string();
    assert!(e.contains(&format!("{} règles (au plus 2000)", super::partage::REGLES_IMPORT_MAX + 1)), "{e}");
}

/// F4 : une image qui annonce des milliards de pixels est refusée ; le nom gardé est nettoyé.
#[test]
fn image_geante_refusee_et_nom_nettoye() {
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
    png.extend(60_000u32.to_be_bytes());
    png.extend(60_000u32.to_be_bytes());
    png.extend([8, 6, 0, 0, 0]);
    let Err(e) = crate::catalogue::medias::depuis_octets("plan.png", png) else { panic!("image géante acceptée") };
    let m = e.to_string();
    assert!(m.contains("Image trop grande (60000 × 60000 pixels)"), "{m}");
    let f = crate::catalogue::medias::depuis_octets("notice\u{200B}\u{202E}fdp.exe", b"%PDF-1.7".to_vec()).unwrap();
    assert_eq!(f.nom, "noticefdp.exe");
    assert!(!crate::commun::fichiers::ouvrable(&f.nom));
}

/// F5 : deux couleurs différentes (intérieure, extérieure) restent deux couleurs.
#[test]
fn deux_couleurs_du_dessin_gardees() {
    let valeurs: HashMap<String, String> =
        [("dessin_couleur_int".to_string(), "#ffffff".to_string()), ("dessin_couleur_ext".to_string(), "#333333".to_string())].into();
    let d = questions::dessin_depuis(&valeurs);
    assert_eq!((d.cible_couleur.as_deref(), d.couleur_exterieure.as_deref()), (Some("differentes"), Some("#333333")));
    let ecrites: HashMap<&str, String> = questions::valeurs_dessin(&d).into_iter().collect();
    assert_eq!((ecrites["dessin_couleur_int"].as_str(), ecrites["dessin_couleur_ext"].as_str()), ("#ffffff", "#333333"));
}

// --- Lot M : renommages et prix faux ----------------------------------------------------------------

/// M4 : un sous-produit lu par une formule hors de son modèle garde son code.
#[test]
fn sous_produit_lu_ailleurs_garde_son_code() {
    let (mut conn, _, modele) = fenetre();
    conn.execute("UPDATE questions SET visible_si = 'count(vantaux) >= 1' WHERE code = 'croisillons'", []).unwrap();
    let mut m = modeles::lire(&conn, modele).unwrap().modele;
    for e in &mut m.elements {
        if let Element::SousProduit(sp) = e {
            sp.code = "battants".into();
        }
    }
    let (c, msg) = champ(modeles::enregistrer(&mut conn, m));
    assert!(c == "elements" && msg.starts_with("Le sous-produit « vantaux »") && msg.contains("changer son code"), "{c} {msg}");
}

/// M5 : une question visée par une règle (« fixer la réponse ») garde son code.
#[test]
fn question_visee_par_une_regle_garde_son_code() {
    let (mut conn, _, _) = fenetre();
    let mut q = questions::lire(&conn, question_id(&conn, "poignee")).unwrap().question;
    q.code = Some("poignee_porte".into());
    let (c, m) = champ(questions::enregistrer(&mut conn, q));
    assert_eq!(c, "code");
    assert!(m.contains("règle « Sécurité renforcée : poignée à clé » du modèle « Fenêtre bois »") || m.contains("formule"), "{m}");
    assert_eq!(usages::regles_visant(&conn, "poignee", true).unwrap(), ["règle « Sécurité renforcée : poignée à clé » du modèle « Fenêtre bois »"]);
}

/// M6 : une réponse nommée par une règle ou prise par défaut par un article garde son code.
#[test]
fn reponse_nommee_garde_son_code() {
    let (mut conn, fen, _) = fenetre();
    let u = usages::reponse_nommee(&conn, "poignee", "CLE").unwrap();
    assert_eq!(u, ["règle « Sécurité renforcée : poignée à clé » ('cle')"]);
    let essence = question_id(&conn, "essence");
    conn.execute(
        "INSERT INTO articles_questions (article_id, question_id, valeur_defaut) VALUES (?1, ?2, 'pin')
         ON CONFLICT (article_id, question_id) DO UPDATE SET valeur_defaut = 'pin'",
        [fen, essence],
    )
    .unwrap();
    assert!(usages::reponse_nommee(&conn, "essence", "pin").unwrap().contains(&"réponse par défaut de l'article « FEN-BOIS-SM »".to_string()));
    let mut q = questions::lire(&conn, question_id(&conn, "poignee")).unwrap().question;
    let i = q.reponses.iter().position(|r| r.code.as_deref() == Some("cle")).unwrap();
    q.reponses[i].code = Some("a_cle".into());
    let (c, m) = champ(questions::enregistrer(&mut conn, q));
    assert!(c == format!("reponses.{i}.code") && m.starts_with("La réponse"), "{c} {m}");
}

/// M8 : une question retirée du modèle alors qu'une de ses règles la lit : refusé.
#[test]
fn question_retiree_encore_lue() {
    let (mut conn, _, modele) = fenetre();
    let securite = question_id(&conn, "securite");
    let mut m = modeles::lire(&conn, modele).unwrap().modele;
    for e in &mut m.elements {
        if let Element::Etape(et) = e {
            et.questions.retain(|q| *q != securite);
        }
    }
    let (c, msg) = champ(modeles::enregistrer(&mut conn, m));
    assert!(c == "elements" && msg.contains("« securite » est encore lue par la règle « Sécurité renforcée : poignée à clé »"), "{c} {msg}");
}

/// M9 : le prix d'une réponse ne compte pas les sous-produits (il les verrait à 0).
#[test]
fn prix_de_reponse_sans_sous_produits() {
    let (mut conn, _, _) = fenetre();
    let mut q = questions::lire(&conn, question_id(&conn, "vitrage")).unwrap().question;
    q.reponses[1].prix = PrixReponse { mode: ModePrixReponse::Formule, prix: None, formule: Some("40 * count(vantaux)".into()) };
    let (c, m) = champ(questions::enregistrer(&mut conn, q.clone()));
    assert!(c == "reponses.1.prix" && m.contains("count() compte les sous-produits"), "{c} {m}");
    q.reponses[1].prix.formule = Some("if(est_standard(largeur), 0, 30)".into());
    let (_, m) = champ(questions::enregistrer(&mut conn, q));
    assert!(m.contains("est_standard() lit les valeurs standard"), "{m}");
}

/// M10 : une règle ne fixe pas un texte à une question nombre.
#[test]
fn valeur_fixee_du_bon_type() {
    let (mut conn, _, modele) = fenetre();
    let mut m = modeles::lire(&conn, modele).unwrap().modele;
    m.regles.push(SaisieRegle {
        nom: "Largeur imposée".into(),
        action: "fixer_reponse".into(),
        cible: Some("largeur".into()),
        expression: Some("'grande'".into()),
        actif: true,
        ..Default::default()
    });
    let n = m.regles.len() - 1;
    let (c, msg) = champ(modeles::enregistrer(&mut conn, m));
    assert_eq!((c.as_str(), msg.as_str()), (format!("regles.{n}.expression").as_str(), "La valeur fixée est un texte, « largeur » attend un nombre."));
}

// --- Lot E : moteur -------------------------------------------------------------------------------

/// E2 : label() lit la réponse d'un sous-produit numéroté.
#[test]
fn libelle_d_un_sous_produit() {
    let (conn, fen, modele) = fenetre();
    conn.execute("UPDATE modeles_configuration SET texte_devis = 'Fenêtre : {label(vantaux[1].ouverture)}' WHERE id = ?1", [modele]).unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }));
    assert!(e.texte.starts_with("Fenêtre : ") && e.texte.len() > "Fenêtre : ".len(), "{} {:?}", e.texte, e.anomalies);
    assert!(!e.anomalies.iter().any(|a| a.contains("label")), "{:?}", e.anomalies);
}

/// E3 : l'erreur de la formule du nombre de sous-produits se voit.
#[test]
fn erreur_du_nombre_de_sous_produits_visible() {
    let (conn, fen, modele) = fenetre();
    conn.execute("UPDATE modeles_sous_produits SET expression_nombre = 'vantaux[0].largeur' WHERE modele_id = ?1", [modele]).unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }));
    assert!(e.anomalies.iter().any(|a| a.starts_with("Nombre de « ")), "{:?}", e.anomalies);
}

/// E4 : une règle qui fixe une réponse impossible bloque, au lieu d'en choisir une autre en silence.
#[test]
fn reponse_fixee_impossible_bloque() {
    let (conn, fen, _) = fenetre();
    conn.execute("UPDATE questions_reponses SET disponible_si = 'false' WHERE code = 'cle'", []).unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "securite": "renforcee" } }));
    assert!(e.blocages.iter().any(|b| b.starts_with("Règle « Sécurité renforcée : poignée à clé » :") && b.contains("n'est pas possible")), "{:?}", e.blocages);
    assert!(!e.complet);
}

/// E5 : une valeur par défaut écrite dans une autre casse prend le code du modèle, et une
/// réponse grisée n'est pas prise par défaut.
#[test]
fn defaut_dans_une_autre_casse() {
    let (conn, fen, _) = fenetre();
    conn.execute("UPDATE questions SET valeur_defaut = 'PIN' WHERE code = 'essence'", []).unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }));
    assert_eq!(question(&e, "essence").valeur, json!("pin"));
    conn.execute("UPDATE questions_reponses SET disponible_si = 'false' WHERE code = 'pin'", []).unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }));
    assert_ne!(question(&e, "essence").valeur, json!("pin"));
    assert_ne!(question(&e, "essence").valeur, json!("PIN"));
}

/// E6 : une valeur par défaut hors des bornes est refusée à l'enregistrement.
#[test]
fn defaut_hors_bornes_refuse() {
    let (mut conn, _, _) = fenetre();
    let mut q = questions::lire(&conn, question_id(&conn, "largeur")).unwrap().question;
    q.valeur_defaut = Some("3000".into());
    let (c, m) = champ(questions::enregistrer(&mut conn, q));
    assert_eq!((c.as_str(), m.as_str()), ("valeurDefaut", "Valeur par défaut : au plus 2400."));
}

/// E8 : un code de réponse « 2 » est le nombre 2 dans IN ; un texte garde ses retours à la ligne.
#[test]
fn dans_une_liste_et_lignes_du_texte() {
    let ctx = ContexteSimple { valeurs: [("vantaux".to_string(), Valeur::Texte("2".into()))].into(), ..Default::default() };
    assert_eq!(Expression::analyser("vantaux IN (1, 2)").unwrap().evaluer(&ctx).unwrap(), Valeur::Booleen(true));
    assert_eq!(Expression::analyser("vantaux IN (1, 3)").unwrap().evaluer(&ctx).unwrap(), Valeur::Booleen(false));
    assert_eq!(super::texte::rendre("Fenêtre  {vantaux}\nvantaux", &ctx, crate::i18n::Langue::Fr).unwrap(), "Fenêtre 2\nvantaux");
}

// --- Lot A : éditeurs -----------------------------------------------------------------------------

/// A1 : deux réponses échangent leurs codes en un seul enregistrement.
#[test]
fn codes_de_reponses_echanges() {
    let (mut conn, _, _) = fenetre();
    let id = question_id(&conn, "croisillons");
    let mut q = questions::lire(&conn, id).unwrap().question;
    let (a, b) = (q.reponses[1].code.clone(), q.reponses[2].code.clone());
    q.reponses[1].code = b.clone();
    q.reponses[2].code = a.clone();
    questions::enregistrer(&mut conn, q).unwrap();
    let codes: Vec<String> = conn
        .prepare("SELECT code FROM questions_reponses WHERE question_id = ?1 ORDER BY ordre")
        .unwrap()
        .query_map([id], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(codes, ["aucun".to_string(), b.unwrap(), a.unwrap()]);
}

/// A2 : deux règles du modèle échangent leurs noms en un seul enregistrement.
#[test]
fn noms_de_regles_echanges() {
    let (mut conn, _, modele) = fenetre();
    let mut m = modeles::lire(&conn, modele).unwrap().modele;
    let (a, b) = (m.regles[0].nom.clone(), m.regles[1].nom.clone());
    m.regles[0].nom = b.clone();
    m.regles[1].nom = a.clone();
    let lu = modeles::enregistrer(&mut conn, m).unwrap().modele;
    assert_eq!((lu.regles[0].nom.as_str(), lu.regles[1].nom.as_str()), (b.as_str(), a.as_str()));
}

/// A4 : la version en vigueur est celle du modèle ; un article qui n'y est pas suit le brouillon
/// (et non une version plus ancienne du modèle).
#[test]
fn version_en_vigueur_du_modele() {
    let (mut conn, fen, modele) = fenetre();
    conn.execute(
        "INSERT INTO articles (catalogue_id, code, designation, nature, type, famille_id, unite_id, taux_tva_id, modele_configuration_id, statut, prix_vente, mode_prix)
         SELECT catalogue_id, 'FEN-BOIS-2', designation, nature, type, famille_id, unite_id, taux_tva_id, modele_configuration_id, statut, 1000000, 'fixe' FROM articles WHERE id = ?1",
        [fen],
    )
    .unwrap();
    let deux = conn.last_insert_rowid();
    super::publication::publier(&mut conn, modele, None, None).unwrap();
    conn.execute("UPDATE articles SET modele_configuration_id = NULL WHERE id = ?1", [deux]).unwrap();
    super::publication::publier(&mut conn, modele, None, None).unwrap();
    conn.execute("UPDATE articles SET modele_configuration_id = ?1 WHERE id = ?2", [modele, deux]).unwrap();
    let aujourdhui = crate::ventes::repo::aujourd_hui();
    assert_eq!(super::publication::version_en_vigueur(&conn, modele, fen, &aujourdhui).unwrap().map(|v| v.numero), Some(2));
    assert!(super::publication::version_en_vigueur(&conn, modele, deux, &aujourdhui).unwrap().is_none());
}

/// A5 : une règle n'ajoute pas un article qui se configure (il demanderait sa configuration).
#[test]
fn regle_n_ajoute_pas_un_produit_configurable() {
    let (mut conn, _, modele) = fenetre();
    let mut m = modeles::lire(&conn, modele).unwrap().modele;
    let pose = m.regles.iter_mut().find(|r| r.action == "ajouter_article").unwrap();
    pose.cible = Some("FEN-BOIS-SM".into());
    let (c, msg) = champ(modeles::enregistrer(&mut conn, m));
    assert!(c.ends_with(".cible") && msg.contains("se configure"), "{c} {msg}");
}
