//! Tests de non-régression du troisième audit de l'assistant de chiffrage : variantes, codes,
//! partage, publication, garde-fous de l'éditeur et régressions du deuxième audit.

use rusqlite::Connection;
use serde_json::{json, Value};

use super::etat::SaisieConfiguration;
use super::exemple::{self, Exemple};
use super::modeles::{self, Element, SaisieEtape, SaisieModele, SaisieSousProduit};
use super::questions;
use super::{code, evaluer, DemandeConfiguration, EtatConfiguration};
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

fn question_id(conn: &Connection, code: &str) -> i64 {
    conn.query_row("SELECT id FROM questions WHERE code = ?1", [code], |r| r.get(0)).unwrap()
}

fn vantail(conn: &Connection, modele: i64) -> i64 {
    conn.query_row("SELECT modele_enfant_id FROM modeles_sous_produits WHERE modele_id = ?1", [modele], |r| r.get(0)).unwrap()
}

/// Un modèle « Porte-fenêtre » qui contient aussi le vantail, par son emplacement `code`.
fn porte_fenetre(conn: &mut Connection, vantail: i64, code: &str, texte: Option<&str>) -> i64 {
    modeles::enregistrer(
        conn,
        SaisieModele {
            id: None,
            code: Some("PORTE-FEN".into()),
            nom: "Porte-fenêtre".into(),
            texte_devis: texte.map(String::from),
            dessin: "aucun".into(),
            actif: true,
            elements: vec![
                Element::Etape(SaisieEtape { libelle: "Dimensions".into(), ..Default::default() }),
                Element::SousProduit(SaisieSousProduit { code: code.into(), libelle: "Battants".into(), modele_enfant_id: Some(vantail), ..Default::default() }),
            ],
            regles: Vec::new(),
            gabarit_code: None,
            imprimer_code: false,
        },
    )
    .unwrap()
    .modele
    .id
    .unwrap()
}

// --- Variantes ----------------------------------------------------------------------------------

/// 1 : l'écart d'une variante « sans pose » compte la pose que la règle n'ajoute plus.
#[test]
fn variante_sans_pose_compte_la_pose() {
    let (conn, fen, _) = fenetre();
    let e = essai(
        &conn,
        fen,
        json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "pose": true }, "variantes": [{ "nom": "Sans pose", "reponses": { "pose": false } }] }),
    );
    let v = &e.variantes[0];
    assert!(v.possible, "{v:?}");
    assert!(v.ecart_catalogue.is_some_and(|x| x < 0), "la pose (4 h) n'est plus comptée : {v:?}");
}

/// 5 : une variante dont le prix demande vérification n'est pas proposée avec ce prix.
#[test]
fn variante_au_prix_douteux_non_proposee() {
    let (conn, fen, _) = fenetre();
    conn.execute(
        "UPDATE grilles_prix_lignes SET formule = '95 * hauteur_imposte / 1000'
          WHERE grille_id = (SELECT b.grille_id FROM questions_reponses r JOIN baremes b ON b.id = r.bareme_id WHERE r.code = 'tv')",
        [],
    )
    .unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 }, "variantes": [{ "nom": "Triple", "reponses": { "vitrage": "tv" } }] }));
    let v = &e.variantes[0];
    assert!(!v.possible && v.motif.as_deref().is_some_and(|m| m.starts_with("Prix à vérifier")), "{v:?}");
}

/// 28 : un fichier joint ne se propose pas en variante.
#[test]
fn fichier_hors_des_variantes() {
    let (conn, fen, modele) = fenetre();
    // Une question « Fichier » dans le modèle.
    conn.execute_batch(
        "INSERT INTO questions (catalogue_id, code, type, libelle) SELECT catalogue_id, 'plan', 'fichier', 'Plan' FROM questions WHERE code = 'largeur';",
    )
    .unwrap();
    let plan = question_id(&conn, "plan");
    let etape: i64 = conn.query_row("SELECT id FROM modeles_etapes WHERE modele_id = ?1 ORDER BY ordre LIMIT 1", [modele], |r| r.get(0)).unwrap();
    conn.execute("INSERT INTO modeles_etapes_questions (modele_id, etape_id, question_id, ordre) VALUES (?1, ?2, ?3, 99)", [modele, etape, plan]).unwrap();
    let e = essai(
        &conn,
        fen,
        json!({ "reponses": { "largeur": 1200, "hauteur": 1450 }, "variantes": [{ "nom": "Autre plan", "reponses": { "plan": { "fichier": 1, "nom": "b.pdf" } } }] }),
    );
    let v = &e.variantes[0];
    assert!(!v.possible && v.motif.as_deref().is_some_and(|m| m.contains("ne se propose pas en variante")), "{v:?}");
}

// --- Codes de configuration ---------------------------------------------------------------------

fn gabarit(conn: &mut Connection, modele: i64, codes_essence: &str, gabarit: &str) {
    conn.execute(&format!("UPDATE questions_reponses SET code_externe = {codes_essence} WHERE question_id = (SELECT id FROM questions WHERE code = 'essence')"), [])
        .unwrap();
    let mut m = modeles::lire(conn, modele).unwrap().modele;
    m.gabarit_code = Some(gabarit.into());
    modeles::enregistrer(conn, m).unwrap();
}

/// 6 : un code qui se relirait autrement (un champ vide devant un nombre) n'est pas écrit ; un
/// oui/non sans réponse s'écrit « non ».
#[test]
fn code_ambigu_non_ecrit() {
    let (mut conn, fen, modele) = fenetre();
    // Codes « 1 », « 2 », « 3 » : sans essence, « 1200 » se relirait essence 1, largeur 200.
    gabarit(&mut conn, modele, "CASE code WHEN 'chene' THEN '1' WHEN 'pin' THEN '2' ELSE '3' END", "{essence}{largeur}");
    conn.execute("UPDATE questions SET visible_si = 'largeur > 5000' WHERE code = 'essence'", []).unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }));
    assert!(e.code.is_none(), "{:?}", e.code);
    assert!(e.code_absent.as_deref().is_some_and(|m| m.contains("relirait autrement")), "{:?}", e.code_absent);
    conn.execute("UPDATE questions SET visible_si = NULL WHERE code = 'essence'", []).unwrap();
    gabarit(&mut conn, modele, "CASE code WHEN 'chene' THEN '1' WHEN 'pin' THEN '2' ELSE '3' END", "{essence}{pose}");
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "essence": "chene" } }));
    assert_eq!(e.code.as_deref(), Some("1N"), "{:?}", e.code_absent);
}

/// 4 : un code collé qui ne donne pas sa configuration (réponse grisée) le dit sur la ligne.
#[test]
fn code_colle_verifie() {
    let (mut conn, _, modele) = fenetre();
    gabarit(&mut conn, modele, "upper(substr(code, 1, 2))", "{essence}{largeur:4}{hauteur:4}");
    conn.execute("UPDATE questions_reponses SET disponible_si = 'false' WHERE code = 'pin'", []).unwrap();
    let contexte = crate::ventes::model::ContexteLignes::default();
    let r = code::preparer_lignes(&conn, &contexte, &[code::CodeColle { texte: "PI12001450".into(), quantite: None, brut: None }]).unwrap();
    let l = r[0].ligne.as_ref().unwrap_or_else(|| panic!("{:?}", r[0].erreur));
    assert!(l.avertissements[0].contains("la configuration obtenue s'écrit « CH12001450 »"), "{:?}", l.avertissements);
}

/// 31 : « 1200×1450 » collé se lit d'abord comme un code entier.
#[test]
fn ligne_collee_lue_entiere() {
    let (mut conn, _, modele) = fenetre();
    gabarit(&mut conn, modele, "upper(substr(code, 1, 2))", "{largeur:4}×{hauteur:4}");
    let contexte = crate::ventes::model::ContexteLignes::default();
    let colle = code::CodeColle { texte: "1450".into(), quantite: Some(1_200_000), brut: Some("1200×1450".into()) };
    let r = code::preparer_lignes(&conn, &contexte, &[colle]).unwrap();
    let l = r[0].ligne.as_ref().unwrap_or_else(|| panic!("{:?}", r[0].erreur));
    assert_eq!((l.ligne.quantite, r[0].texte.as_str()), (1000, "1200×1450"));
}

// --- Éditeurs : régressions du deuxième audit --------------------------------------------------

/// 23 : un code externe de 30 caractères ne bloque plus l'enregistrement de la question.
#[test]
fn code_externe_long_enregistre() {
    let (mut conn, _, _) = fenetre();
    let id = question_id(&conn, "essence");
    let mut q = questions::lire(&conn, id).unwrap().question;
    q.reponses[0].code_externe = Some("C".repeat(30));
    questions::enregistrer(&mut conn, q.clone()).unwrap();
    q.reponses[0].libelle = "Chêne massif".into();
    questions::enregistrer(&mut conn, q).unwrap();
}

/// 24 : un autre modèle qui a son propre emplacement « vantaux » ne bloque pas le renommage.
#[test]
fn emplacement_homonyme_ailleurs() {
    let (mut conn, _, modele) = fenetre();
    let v = vantail(&conn, modele);
    porte_fenetre(&mut conn, v, "vantaux", Some("Porte-fenêtre {count(vantaux)} vantaux"));
    let mut m = modeles::lire(&conn, modele).unwrap().modele;
    for e in &mut m.elements {
        if let Element::SousProduit(sp) = e {
            sp.code = "battants".into();
        }
    }
    modeles::enregistrer(&mut conn, m).unwrap();
}

/// 25 : un sous-produit qui lit `parent.croisillons` empêche de retirer « croisillons » du parent.
#[test]
fn question_lue_par_un_sous_produit() {
    let (mut conn, _, modele) = fenetre();
    let v = vantail(&conn, modele);
    conn.execute(
        "INSERT INTO regles (catalogue_id, nom, evenement, action, condition, message, modele_configuration_id)
         SELECT catalogue_id, 'Vantail à croisillons', 'configuration', 'avertir', 'parent.croisillons = ''six''', 'Six', ?1 FROM modeles_configuration WHERE id = ?1",
        [v],
    )
    .unwrap();
    let croisillons = question_id(&conn, "croisillons");
    let mut m = modeles::lire(&conn, modele).unwrap().modele;
    for e in &mut m.elements {
        if let Element::Etape(et) = e {
            et.questions.retain(|q| *q != croisillons);
        }
    }
    let (c, msg) = champ(modeles::enregistrer(&mut conn, m));
    assert!(c == "elements" && msg.contains("« croisillons » est encore lue par la règle « Vantail à croisillons »"), "{c} {msg}");
}

/// 26 : une règle au nom accentué se copie deux fois.
#[test]
fn copie_d_une_regle_accentuee() {
    let (mut conn, _, modele) = fenetre();
    conn.execute("UPDATE regles SET nom = 'Équerre de pose' WHERE nom = 'Pose de la fenêtre'", []).unwrap();
    super::partage::dupliquer(&mut conn, modele).unwrap();
    super::partage::dupliquer(&mut conn, modele).unwrap();
}

/// 27 : `count()` d'une question à choix multiple reste permis dans un prix de réponse.
#[test]
fn count_d_une_question_permis() {
    let mut dico = crate::expression::Dictionnaire::default();
    dico.questions.insert(
        "options".into(),
        crate::expression::dictionnaire::Question { genre: crate::expression::TypeExpr::Liste, choix_unique: false, reponses: vec!["a".into()] },
    );
    dico.sous_produits.insert("vantaux".into());
    assert!(super::controles::formule_prix_reponse(&dico, &Some("5 * count(options)".into()), "prix").is_ok());
    assert!(super::controles::formule_prix_reponse(&dico, &Some("5 * count(vantaux)".into()), "prix").is_err());
}

/// 38 : un article qui resserre ses bornes au-dessus de la valeur par défaut de la question est
/// refusé ; une question qui resserre les siennes sous celle d'un article aussi.
#[test]
fn valeurs_par_defaut_heritees_controlees() {
    let (mut conn, fen, _) = fenetre();
    let id = question_id(&conn, "largeur");
    let mut q = questions::lire(&conn, id).unwrap().question;
    q.valeur_defaut = Some("1000".into());
    questions::enregistrer(&mut conn, q.clone()).unwrap();
    let mut r = super::reglages::lire(&conn, fen).unwrap();
    let i = r.questions.iter().position(|x| x.code == "largeur").unwrap();
    r.questions[i].min = Some(1200.0);
    let (c, m) = champ(super::reglages::enregistrer(&mut conn, fen, r.clone()));
    assert!(c.ends_with(".min") && m.contains("au moins 1200"), "{c} {m}");
    // L'article fixe sa propre valeur (1500) : accepté ; la question ne peut plus descendre son
    // maximum sous 1500.
    r.questions[i].defaut = Some("1500".into());
    super::reglages::enregistrer(&mut conn, fen, r).unwrap();
    q.valeur_max = Some(1400.0);
    q.valeur_defaut = Some("1000".into());
    let (c, m) = champ(questions::enregistrer(&mut conn, q));
    assert!(c == "valeurMin" && m.contains("FEN-BOIS-SM"), "{c} {m}");
}

// --- Publication et opérations sur les prix -----------------------------------------------------

/// 36 : une variable sans rapport ne marque pas le modèle publié « modifié ».
#[test]
fn variable_sans_rapport_ignoree() {
    let (mut conn, _, modele) = fenetre();
    super::publication::publier(&mut conn, modele, None, None).unwrap();
    conn.execute("INSERT INTO variables (catalogue_id, code, type, valeur_defaut) SELECT catalogue_id, 'sans_rapport', 'nombre', '3' FROM variables LIMIT 1", [])
        .unwrap();
    let etat = super::publication::etat(&conn, modele).unwrap();
    assert!(etat.articles.iter().all(|a| !a.modifie), "{:?}", etat.articles);
}

/// 35 : la liste des produits suit la version du modèle ; un article absent suit le brouillon.
#[test]
fn version_du_jour_du_modele() {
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
    let v = super::publication::versions_du_jour(&conn).unwrap();
    assert_eq!((v.get(&fen).copied(), v.get(&deux).copied()), (Some(2), None));
}
