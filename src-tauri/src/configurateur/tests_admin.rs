//! Tests de l'administration du configurateur (étape C6b) : dictionnaire des questions,
//! variables, éditeur de modèles, lien article ↔ modèle.

use rusqlite::Connection;
use serde_json::json;

use super::modeles::{self, Element, SaisieEtape, SaisieModele, SaisieRegle, SaisieSousProduit};
use super::questions::{self, DessinReponse, ModePrixReponse, PrixReponse, SaisieQuestion, SaisieReponse};
use super::variables::{self, Variable};
use super::{evaluer, exemple, DemandeConfiguration};
use crate::catalogue::model::SaisieArticle;
use crate::catalogue::{repo, ModePrix};
use crate::db::ouvrir_en_memoire;
use crate::error::{AppError, Resultat};

fn base() -> Connection {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    exemple::installer(&mut conn).unwrap();
    conn
}

fn champ<T: std::fmt::Debug>(r: Resultat<T>) -> (String, String) {
    match r {
        Err(AppError::Validation { champ, message } | AppError::Doublon { champ, message }) => (champ, message),
        autre => panic!("erreur attendue, obtenu {autre:?}"),
    }
}

fn id_question(conn: &Connection, code: &str) -> i64 {
    conn.query_row("SELECT id FROM questions WHERE code = ?1", [code], |r| r.get(0)).unwrap()
}

fn reponse(libelle: &str) -> SaisieReponse {
    SaisieReponse { libelle: libelle.into(), ..Default::default() }
}

/// « Type de lames » : pleines (de série dans les faits, sans prix), persiennes 60 € le m².
fn lames() -> SaisieQuestion {
    SaisieQuestion {
        type_question: "choix_unique".into(),
        libelle: "Type de lames".into(),
        reponses: vec![
            SaisieReponse {
                par_defaut: true,
                dessin: DessinReponse { remplissage: Some("panneau".into()), ..Default::default() },
                ..reponse("Lames pleines")
            },
            SaisieReponse {
                prix: PrixReponse { mode: ModePrixReponse::Formule, prix: None, formule: Some("60 * largeur * hauteur / 1000000".into()) },
                dessin: DessinReponse { remplissage: Some("panneau".into()), croisillons_h: Some(4), ..Default::default() },
                ..reponse("Persiennes")
            },
        ],
        ..Default::default()
    }
}

fn battants() -> SaisieQuestion {
    SaisieQuestion {
        type_question: "choix_unique".into(),
        libelle: "Battants".into(),
        code: Some("battants".into()),
        reponses: vec![
            SaisieReponse { code: Some("1".into()), dessin: DessinReponse { vantaux: Some(1), ouverture: Some("francaise_g".into()), ..Default::default() }, ..reponse("Un battant") },
            SaisieReponse {
                code: Some("2".into()),
                par_defaut: true,
                dessin: DessinReponse { vantaux: Some(2), ..Default::default() },
                ..reponse("Deux battants")
            },
        ],
        ..Default::default()
    }
}

#[test]
fn dictionnaire_des_questions() {
    let mut conn = base();
    // Codes construits en minuscules ; prix par formule ; dessin écrit dans les variables.
    let q = questions::enregistrer(&mut conn, lames()).unwrap();
    assert_eq!(q.question.code.as_deref(), Some("type_de_lames"));
    assert_eq!(q.question.reponses.iter().map(|r| r.code.clone().unwrap()).collect::<Vec<_>>(), ["lames_pleines", "persiennes"]);
    let p = &q.question.reponses[1];
    assert_eq!((p.prix.mode, p.prix.formule.as_deref()), (ModePrixReponse::Formule, Some("60 * largeur * hauteur / 1000000")));
    assert_eq!((p.dessin.remplissage.as_deref(), p.dessin.croisillons_h), (Some("panneau"), Some(4)));
    let ids: Vec<Option<i64>> = q.question.reponses.iter().map(|r| r.id).collect();
    // Réenregistrée telle quelle : les réponses gardent leur identifiant ; le prix fixe remplace la formule.
    let mut s = q.question.clone();
    s.reponses[1].prix = PrixReponse { mode: ModePrixReponse::Fixe, prix: Some(450_000), formule: None };
    let q2 = questions::enregistrer(&mut conn, s).unwrap();
    assert_eq!(q2.question.reponses.iter().map(|r| r.id).collect::<Vec<_>>(), ids);
    assert_eq!((q2.question.reponses[1].prix.mode, q2.question.reponses[1].prix.prix), (ModePrixReponse::Fixe, Some(450_000)));
    let orphelins: i64 = conn
        .query_row(
            "SELECT count(*) FROM baremes b WHERE b.nom LIKE 'Type de lames%'
               AND NOT EXISTS (SELECT 1 FROM questions_reponses r WHERE r.bareme_id = b.id)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(orphelins, 0, "l'ancien barème de la réponse est supprimé");

    // Refus : mot réservé, code d'une variable, formule fausse placée sous son champ.
    assert_eq!(champ(questions::enregistrer(&mut conn, SaisieQuestion { code: Some("quantite".into()), ..lames() })).0, "code");
    assert_eq!(champ(questions::enregistrer(&mut conn, SaisieQuestion { code: Some("dessin_vantaux".into()), ..lames() })).0, "code");
    let mut faux = lames();
    faux.code = Some("lames_2".into());
    faux.reponses[1].disponible_si = Some("largeur >".into());
    assert_eq!(champ(questions::enregistrer(&mut conn, faux)).0, "reponses.1.disponibleSi");
    let mut seule = lames();
    seule.code = Some("lames_3".into());
    seule.reponses.truncate(1);
    assert_eq!(champ(questions::enregistrer(&mut conn, seule)).0, "reponses");

    // Une question lue par des formules ne change ni de code ni de type.
    let largeur = questions::lire(&conn, id_question(&conn, "largeur")).unwrap().question;
    let (c, m) = champ(questions::enregistrer(&mut conn, SaisieQuestion { code: Some("largeur_mm".into()), ..largeur.clone() }));
    assert!(c == "code" && m.contains("est utilisée par") && m.contains("par exemple"), "{m}");
    assert_eq!(champ(questions::enregistrer(&mut conn, SaisieQuestion { type_question: "texte".into(), ..largeur })).0, "type");
    // Une réponse comparée dans une formule ne se retire pas ; une réponse de série, si (ses réglages partent).
    let mut imposte = questions::lire(&conn, id_question(&conn, "imposte")).unwrap().question;
    imposte.reponses.remove(0);
    let (c, m) = champ(questions::enregistrer(&mut conn, imposte));
    assert!(c == "reponses" && m.contains("« Sans imposte »"), "{m}");
    let mut croisillons = questions::lire(&conn, id_question(&conn, "croisillons")).unwrap().question;
    croisillons.reponses.remove(0);
    let q = questions::enregistrer(&mut conn, croisillons).unwrap();
    assert_eq!(q.remarques, ["Réponse « Sans petits bois » retirée avec ses réglages pour 1 article(s)."]);

    // Suppression : refusée si la question est dans un modèle ; sinon ses barèmes partent avec elle.
    let essence_id = id_question(&conn, "essence");
    let (_, m) = champ(questions::supprimer(&mut conn, essence_id));
    assert!(m.contains("« Fenêtre bois »"), "{m}");
    let baremes = |conn: &Connection| conn.query_row("SELECT count(*) FROM baremes", [], |r| r.get::<_, i64>(0)).unwrap();
    let avant = baremes(&conn);
    let lames_id = id_question(&conn, "type_de_lames");
    questions::supprimer(&mut conn, lames_id).unwrap();
    assert_eq!(baremes(&conn), avant - 1);

    // Image d'une réponse : rangée une fois ; retirée de la réponse, elle disparaît.
    let dossier = std::env::temp_dir().join(format!("anvaya-c6b-{}", std::process::id()));
    std::fs::create_dir_all(&dossier).unwrap();
    let image = dossier.join("chene.gif");
    std::fs::write(&image, b"GIF89a\x01\x00\x01\x00\x00\x00\x00;").unwrap();
    let media = questions::ajouter_image(&mut conn, &image).unwrap();
    assert_eq!(questions::ajouter_image(&mut conn, &image).unwrap(), media);
    let texte = dossier.join("note.txt");
    std::fs::write(&texte, b"bonjour").unwrap();
    assert_eq!(champ(questions::ajouter_image(&mut conn, &texte)).0, "fichier");
    let mut essence = questions::lire(&conn, id_question(&conn, "essence")).unwrap().question;
    essence.reponses[0].media_id = Some(media);
    let q = questions::enregistrer(&mut conn, essence).unwrap();
    assert_eq!(q.question.reponses[0].media_id, Some(media));
    let mut essence = q.question;
    essence.reponses[0].media_id = None;
    questions::enregistrer(&mut conn, essence).unwrap();
    let reste: i64 = conn.query_row("SELECT count(*) FROM medias WHERE id = ?1", [media], |r| r.get(0)).unwrap();
    assert_eq!(reste, 0, "image orpheline supprimée");
    let _ = std::fs::remove_dir_all(&dossier);
}

#[test]
fn variables_du_configurateur() {
    let mut conn = base();
    let v = |code: &str, genre: &str| Variable { code: code.into(), type_donnee: genre.into(), ..Default::default() };
    let coef = variables::enregistrer(&mut conn, Variable { valeur_defaut: Some("1,5".into()), ..v("coef_pose", "nombre") }).unwrap();
    assert_eq!(champ(variables::enregistrer(&mut conn, Variable { expression: Some("'abc'".into()), ..v("surface", "nombre") })).0, "expression");
    assert_eq!(champ(variables::enregistrer(&mut conn, v("dessin_vantaux", "texte"))).0, "type");
    assert_eq!(champ(variables::enregistrer(&mut conn, v("largeur", "nombre"))).0, "code");
    // Lue par une formule : ni renommée ni supprimée.
    let mut q = battants();
    q.validation = Some("coef_pose > 0".into());
    questions::enregistrer(&mut conn, q).unwrap();
    let (_, m) = champ(variables::enregistrer(&mut conn, Variable { id: Some(coef), ..v("coef", "nombre") }));
    assert!(m.contains("coef_pose > 0"), "{m}");
    assert!(champ(variables::supprimer(&mut conn, coef)).1.contains("est utilisée par"));
    // Valeurs données par des réponses : supprimée seulement sans elles.
    let ouverture: i64 = conn.query_row("SELECT id FROM variables WHERE code = 'dessin_ouverture'", [], |r| r.get(0)).unwrap();
    assert!(champ(variables::supprimer(&mut conn, ouverture)).1.contains("reçoit une valeur"));
    let libre = variables::enregistrer(&mut conn, v("note_atelier", "texte")).unwrap();
    variables::supprimer(&mut conn, libre).unwrap();
    let liste = variables::lister(&conn).unwrap();
    assert!(liste.iter().any(|x| x.code == "dessin_ouverture" && x.dessin && x.reponses > 0));
}

/// Modèle « Volet battant bois » : dimensions, battants, lames ; un avertissement ; un texte.
fn volet(conn: &mut Connection) -> SaisieModele {
    let lames = questions::enregistrer(conn, lames()).unwrap().question.id.unwrap();
    let battants = questions::enregistrer(conn, battants()).unwrap().question.id.unwrap();
    SaisieModele {
        id: None,
        code: None,
        nom: "Volet battant bois".into(),
        texte_devis: Some("Volet bois {label(type_de_lames)} {largeur} × {hauteur} mm".into()),
        dessin: "menuiserie".into(),
        actif: true,
        elements: vec![
            Element::Etape(SaisieEtape { libelle: "Dimensions".into(), questions: vec![id_question(conn, "largeur"), id_question(conn, "hauteur")], ..Default::default() }),
            Element::Etape(SaisieEtape { libelle: "Volet".into(), questions: vec![battants, lames], ..Default::default() }),
        ],
        regles: vec![SaisieRegle {
            nom: "Grand volet".into(),
            action: "avertir".into(),
            condition: Some("hauteur > 1800".into()),
            message: Some("Volet de plus de 1,8 m : ferrure renforcée ({hauteur} mm).".into()),
            actif: true,
            ..Default::default()
        }],
        gabarit_code: None,
        imprimer_code: false,
    }
}

#[test]
fn modeles_construits_et_essayes() {
    let mut conn = base();
    let saisie = volet(&mut conn);
    let m = modeles::enregistrer(&mut conn, saisie.clone()).unwrap();
    let id = m.modele.id.unwrap();
    assert_eq!(m.modele.code.as_deref(), Some("VOLET_BATTANT_BOIS"));
    assert_eq!(
        m.modele.elements.iter().map(|e| match e { Element::Etape(e) => e.code.clone().unwrap(), Element::SousProduit(s) => s.code.clone() }).collect::<Vec<_>>(),
        ["dimensions", "volet"]
    );
    assert_eq!(m.controle_dessin.iter().map(|p| p.ok).collect::<Vec<_>>(), [true, true, true, false], "{:?}", m.controle_dessin);
    // Article lié : 180 € + persiennes 60 € le m² ; dessin de deux battants pleins ; avertissement.
    let u: i64 = conn.query_row("SELECT id FROM unites WHERE code = 'u'", [], |r| r.get(0)).unwrap();
    let t20: i64 = conn.query_row("SELECT id FROM taux_tva WHERE taux = 2000", [], |r| r.get(0)).unwrap();
    let article = repo::creer(
        &mut conn,
        SaisieArticle {
            designation: Some("Volet battant bois".into()),
            unite_id: Some(u),
            taux_tva_id: Some(t20),
            mode_prix: Some(ModePrix::Fixe),
            prix_vente: Some(1_800_000),
            prix_achat: Some(1_000_000),
            modele_configuration_id: Some(id),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(article.modele_configuration_id, Some(id));
    let essai = |conn: &Connection, saisie: serde_json::Value| {
        evaluer(conn, &DemandeConfiguration { article_id: article.id, saisie: serde_json::from_value(saisie).unwrap(), ..Default::default() }).unwrap()
    };
    let e = essai(&conn, json!({ "reponses": { "largeur": 1200, "hauteur": 1400, "type_de_lames": "persiennes" } }));
    assert_eq!(e.prix.prix_unitaire, 1_800_000 + 1_008_000, "{:?}", e.prix);
    assert_eq!(e.texte, "Volet bois Persiennes 1200 × 1400 mm");
    let d = e.dessin.unwrap();
    assert_eq!((d.vantaux.len(), d.vantaux[0].remplissage.as_str(), d.vantaux[0].croisillons_h), (2, "panneau", 4));
    assert!(e.avertissements.is_empty());
    let e = essai(&conn, json!({ "reponses": { "largeur": 1200, "hauteur": 1900 } }));
    assert_eq!(e.avertissements, ["Volet de plus de 1,8 m : ferrure renforcée (1900 mm)."]);

    // Refus placés sous leur champ.
    let mut x = saisie.clone();
    x.id = Some(id);
    if let Element::Etape(e) = &mut x.elements[1] {
        e.questions.push(id_question(&conn, "largeur"));
    }
    let (c, msg) = champ(modeles::enregistrer(&mut conn, x));
    assert!(c == "elements.1.questions" && msg.contains("déjà dans l'étape « Dimensions »"), "{msg}");
    let mut x = saisie.clone();
    x.id = Some(id);
    x.regles = vec![SaisieRegle { nom: "Hors modèle".into(), action: "fixer_reponse".into(), cible: Some("essence".into()), ..Default::default() }];
    assert_eq!(champ(modeles::enregistrer(&mut conn, x.clone())).0, "regles.0.cible");
    x.regles = vec![SaisieRegle { nom: "Lames fixées".into(), action: "fixer_reponse".into(), cible: Some("type_de_lames".into()), expression: Some("'bois'".into()), ..Default::default() }];
    let (c, msg) = champ(modeles::enregistrer(&mut conn, x.clone()));
    assert!(c == "regles.0.expression" && msg.contains("lames_pleines"), "{msg}");
    x.regles = vec![SaisieRegle { nom: "Pose de la fenêtre".into(), action: "avertir".into(), message: Some("x".into()), ..Default::default() }];
    assert_eq!(champ(modeles::enregistrer(&mut conn, x.clone())).0, "regles.0.nom");
    x.regles = vec![SaisieRegle { nom: "Condition fausse".into(), action: "avertir".into(), condition: Some("hauteur >".into()), message: Some("x".into()), ..Default::default() }];
    assert_eq!(champ(modeles::enregistrer(&mut conn, x.clone())).0, "regles.0.condition");
    x.regles = Vec::new();
    x.texte_devis = Some("Volet {largeur +}".into());
    assert_eq!(champ(modeles::enregistrer(&mut conn, x.clone())).0, "texteDevis");
    x.texte_devis = None;
    let vantail: i64 = conn.query_row("SELECT id FROM modeles_configuration WHERE code = 'VANTAIL'", [], |r| r.get(0)).unwrap();
    x.elements.push(Element::SousProduit(SaisieSousProduit {
        code: "largeur".into(),
        libelle: "Battants".into(),
        modele_enfant_id: Some(vantail),
        nombre_min: 1,
        nombre_max: Some(2),
        ..Default::default()
    }));
    assert_eq!(champ(modeles::enregistrer(&mut conn, x.clone())).0, "elements.2.code");
    // Sous-produits en boucle : VANTAIL ne peut pas contenir le volet qui le contient.
    if let Element::SousProduit(s) = &mut x.elements[2] {
        s.code = "battants_volet".into();
        s.expression_nombre = Some("dessin_vantaux".into());
    }
    modeles::enregistrer(&mut conn, x).unwrap();
    let mut v = modeles::lire(&conn, vantail).unwrap().modele;
    v.elements.push(Element::SousProduit(SaisieSousProduit { code: "volet".into(), libelle: "Volet".into(), modele_enfant_id: Some(id), ..Default::default() }));
    let (c, msg) = champ(modeles::enregistrer(&mut conn, v));
    assert!(c == "elements.1.modeleEnfantId" && msg.contains("boucle"), "{msg}");
    // Suppression refusée : un article l'utilise ; VANTAIL est un sous-produit.
    assert!(champ(modeles::supprimer(&mut conn, id)).1.contains("« Volet battant bois »"));
    assert!(champ(modeles::supprimer(&mut conn, vantail)).1.contains("sous-produit"));
    // Désactivé : l'essai est refusé ; un nouvel article ne peut pas le prendre.
    modeles::activer(&mut conn, id, false).unwrap();
    assert!(evaluer(&conn, &DemandeConfiguration { article_id: article.id, ..Default::default() }).is_err());
    let refus = repo::creer(&mut conn, SaisieArticle { designation: Some("Autre volet".into()), unite_id: Some(u), taux_tva_id: Some(t20), mode_prix: Some(ModePrix::Fixe), prix_vente: Some(1), modele_configuration_id: Some(id), ..Default::default() });
    assert_eq!(champ(refus).0, "modeleConfigurationId");
    modeles::activer(&mut conn, id, true).unwrap();
    assert!(modeles::lister(&conn).unwrap().iter().any(|m| m.code == "VOLET_BATTANT_BOIS" && m.articles.len() == 1 && m.etapes == 2));
}

#[test]
fn exemple_reconstruit_par_l_editeur() {
    let mut conn = base();
    let fenetre: i64 = conn.query_row("SELECT id FROM modeles_configuration WHERE code = 'FEN-BOIS'", [], |r| r.get(0)).unwrap();
    let mut copie = modeles::lire(&conn, fenetre).unwrap().modele;
    copie.id = None;
    copie.code = Some("FEN-BOIS-2".into());
    copie.nom = "Fenêtre bois (reconstruite)".into();
    for e in &mut copie.elements {
        match e {
            Element::Etape(e) => e.id = None,
            Element::SousProduit(s) => s.id = None,
        }
    }
    for r in &mut copie.regles {
        r.id = None;
        r.nom = format!("{} (2)", r.nom);
    }
    let m = modeles::enregistrer(&mut conn, copie).unwrap();
    assert_eq!(m.controle_dessin.iter().filter(|p| p.ok).count(), 4);
    conn.execute("UPDATE articles SET modele_configuration_id = ?1 WHERE code = 'FEN-BOIS-SM'", [m.modele.id.unwrap()]).unwrap();
    let article: i64 = conn.query_row("SELECT id FROM articles WHERE code = 'FEN-BOIS-SM'", [], |r| r.get(0)).unwrap();
    let e = evaluer(&conn, &DemandeConfiguration { article_id: article, saisie: serde_json::from_value(json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } })).unwrap(), ..Default::default() }).unwrap();
    assert_eq!((e.prix.prix_unitaire, e.etapes.len(), e.texte.as_str()), (8_700_000, 8, "Fenêtre bois Chêne Deux vantaux, 1200 × 1450 mm"));
}

#[test]
fn toutes_les_colonnes_de_formules_sont_surveillees() {
    let conn = ouvrir_en_memoire();
    let noms = ["condition", "expression", "formule", "operande", "texte_devis", "expression_montant", "expression_quantite", "expression_nombre", "inclure_si", "visible_si", "obligatoire_si", "disponible_si", "validation", "reponses_si"];
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    for t in tables {
        let colonnes: Vec<String> = conn
            .prepare(&format!("SELECT name FROM pragma_table_info('{t}')"))
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        for c in colonnes.iter().filter(|c| noms.contains(&c.as_str())) {
            assert!(
                super::usages::COLONNES.iter().any(|(table, colonne, _)| *table == t && colonne == c),
                "colonne de formules non surveillée : {t}.{c}"
            );
        }
    }
    for (table, colonne, _) in super::usages::COLONNES {
        assert!(conn.prepare(&format!("SELECT {colonne} FROM {table} LIMIT 0")).is_ok(), "{table}.{colonne} n'existe pas");
    }
}
