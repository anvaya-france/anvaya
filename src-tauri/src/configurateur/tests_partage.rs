//! Tests de l'étape C6b-2 : réglages par article, tableau de prix largeur × hauteur, partage
//! des modèles (export, import, copie), exemple installé par l'import.

use rusqlite::Connection;
use serde_json::{json, Value};

use super::etat::SaisieConfiguration;
use super::grille::{self, GrilleDimensions};
use super::partage::{self, FichierModele};
use super::questions::{ModePrixReponse, PrixReponse};
use super::reglages::{self, ReglagesArticle};
use super::{evaluer, exemple, DemandeConfiguration, EtatConfiguration, QuestionEtat};
use crate::catalogue::model::{SaisieArticle, SaisieBareme, SaisieConditionGrille, SaisieLigneGrille};
use crate::catalogue::tarification::SorteBareme;
use crate::catalogue::{medias, repo, ModePrix};
use crate::db::ouvrir_en_memoire;
use crate::error::{AppError, Resultat};

fn neuve() -> Connection {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    conn
}

fn fenetre() -> (Connection, i64) {
    let mut conn = neuve();
    let bilan = exemple::installer(&mut conn).unwrap();
    (conn, bilan.article_id)
}

fn essai(conn: &Connection, article_id: i64, saisie: Value) -> EtatConfiguration {
    let demande = DemandeConfiguration { article_id, saisie: serde_json::from_value::<SaisieConfiguration>(saisie).unwrap(), ..Default::default() };
    evaluer(conn, &demande).unwrap()
}

fn question<'a>(e: &'a EtatConfiguration, chemin: &str) -> &'a QuestionEtat {
    e.etapes
        .iter()
        .flat_map(|x| x.questions.iter().chain(x.emplacement.iter().flat_map(|m| m.instances.iter().flat_map(|i| i.questions.iter()))))
        .find(|q| q.chemin == chemin)
        .unwrap_or_else(|| panic!("question {chemin} absente"))
}

fn erreur<'a>(e: &'a EtatConfiguration, chemin: &str) -> Option<&'a str> {
    e.erreurs.iter().find(|x| x.chemin == chemin).map(|x| x.message.as_str())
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

fn modele_id(conn: &Connection, code: &str) -> i64 {
    conn.query_row("SELECT id FROM modeles_configuration WHERE code = ?1", [code], |r| r.get(0)).unwrap()
}

fn compte(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0)).unwrap()
}

/// Rang d'une question et d'une réponse dans les réglages lus.
fn rang(r: &ReglagesArticle, question: &str, reponse: Option<&str>) -> (usize, usize) {
    let i = r.questions.iter().position(|q| q.code == question).unwrap_or_else(|| panic!("question {question}"));
    let k = reponse.map(|c| r.questions[i].reponses.iter().position(|x| x.code == c).unwrap_or_else(|| panic!("réponse {c}"))).unwrap_or(0);
    (i, k)
}

#[test]
fn reglages_de_l_article() {
    let (mut conn, fen) = fenetre();
    let r = reglages::lire(&conn, fen).unwrap();
    // Toutes les questions de l'arbre, celles du vantail comprises ; séries de l'exemple.
    assert_eq!(r.questions.len(), 14);
    let (i, k) = rang(&r, "essence", Some("chene"));
    assert!(r.questions[i].reponses[k].de_serie && !r.questions[i].liste);
    assert_eq!(r.questions[i].reponses[k].prix_reponse, PrixReponse { mode: ModePrixReponse::Fixe, prix: Some(eur(90.0)), formule: None });
    let (o, _) = rang(&r, "ouverture", None);
    assert_eq!(r.questions[o].etape, "Vantail › Ouverture");
    assert_eq!(r.questions[o].reponses.iter().filter(|x| x.de_serie).count(), 2);

    // Liste limitée (pas de pin), largeur 2 000 au plus, hauteur 1 450 par défaut, poignée à
    // clé à 20 €, triple vitrage selon une variable de l'article.
    conn.execute("INSERT INTO variables (catalogue_id, code, type) VALUES ((SELECT id FROM catalogues WHERE type = 'propre'), 'prix_m2_tv', 'nombre')", [])
        .unwrap();
    let mut s = reglages::lire(&conn, fen).unwrap();
    let (i, pin) = rang(&s, "essence", Some("pin"));
    s.questions[i].liste = true;
    for (k, x) in s.questions[i].reponses.iter_mut().enumerate() {
        x.proposee = k != pin;
    }
    let (l, _) = rang(&s, "largeur", None);
    s.questions[l].max = Some(2000.0);
    let (h, _) = rang(&s, "hauteur", None);
    s.questions[h].defaut = Some("1450".into());
    let (p, cle) = rang(&s, "poignee", Some("cle"));
    s.questions[p].reponses[cle].prix = PrixReponse { mode: ModePrixReponse::Fixe, prix: Some(eur(20.0)), formule: None };
    let (v, tv) = rang(&s, "vitrage", Some("tv"));
    s.questions[v].reponses[tv].prix = PrixReponse { mode: ModePrixReponse::Formule, prix: None, formule: Some("prix_m2_tv * largeur * hauteur / 1000000".into()) };
    let x = s.variables.iter().position(|x| x.code == "prix_m2_tv").unwrap();
    s.variables[x].valeur = Some("100".into());
    let lus = reglages::enregistrer(&mut conn, fen, s.clone()).unwrap();
    let (i2, pin2) = rang(&lus, "essence", Some("pin"));
    assert!(lus.questions[i2].liste && !lus.questions[i2].reponses[pin2].proposee);
    assert_eq!(lus.questions[rang(&lus, "largeur", None).0].max, Some(2000.0));

    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200 } }));
    assert_eq!(question(&e, "essence").reponses.iter().map(|r| r.code.as_str()).collect::<Vec<_>>(), ["chene", "meleze"]);
    assert_eq!(question(&e, "hauteur").valeur, json!(1450.0));
    assert_eq!(question(&e, "poignee").reponses.iter().find(|r| r.code == "cle").unwrap().surcout, Some(eur(8.0)), "20 € face aux 12 € de la poignée de série");
    assert_eq!(question(&e, "vitrage").reponses.iter().find(|r| r.code == "tv").unwrap().surcout, Some(eur(174.0)), "100 € le m² × 1,74 m²");
    assert_eq!(e.prix.prix_unitaire, eur(870.0));
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "poignee": "cle" } }));
    assert_eq!(e.prix.prix_unitaire, eur(878.0));
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 2100 } }));
    assert_eq!(erreur(&e, "largeur"), Some("Au plus 2000 mm."));

    // Refus, sous leur champ.
    let mut t = s.clone();
    let (i, chene) = rang(&t, "essence", Some("chene"));
    t.questions[i].reponses[chene].proposee = false;
    assert_eq!(champ(reglages::enregistrer(&mut conn, fen, t)).0, format!("questions.{i}.reponses.{chene}.deSerie"));
    let mut t = s.clone();
    t.questions[l].min = Some(2500.0);
    assert_eq!(champ(reglages::enregistrer(&mut conn, fen, t)).0, format!("questions.{l}.max"));
    let mut t = s.clone();
    let (i, _) = rang(&t, "essence", None);
    t.questions[i].defaut = Some("pin".into());
    assert_eq!(champ(reglages::enregistrer(&mut conn, fen, t)).0, format!("questions.{i}.defaut"));
    let mut t = s.clone();
    t.questions[v].reponses[tv].prix.formule = Some("inconnue * 2".into());
    assert_eq!(champ(reglages::enregistrer(&mut conn, fen, t)).0, format!("questions.{v}.reponses.{tv}.prix"));

    // Plus de réglages : l'article revient au modèle ; ses prix propres disparaissent.
    let baremes = compte(&conn, "baremes");
    let mut vide = reglages::lire(&conn, fen).unwrap();
    for q in &mut vide.questions {
        q.min = None;
        q.max = None;
        q.defaut = None;
        q.liste = false;
        for x in &mut q.reponses {
            x.prix = PrixReponse::default();
        }
    }
    reglages::enregistrer(&mut conn, fen, vide).unwrap();
    assert_eq!(compte(&conn, "baremes"), baremes - 2);
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }));
    assert_eq!(question(&e, "essence").reponses.len(), 3);
}

#[test]
fn grille_largeur_hauteur() {
    let (mut conn, fen) = fenetre();
    // L'exemple, lu comme tableau.
    let etat = grille::lire(&conn, fen).unwrap();
    assert!(etat.existe && etat.autre_grille.is_none());
    let g = etat.grille.clone();
    assert_eq!((g.question_largeur.as_str(), g.question_hauteur.as_str()), ("largeur", "hauteur"));
    assert_eq!((g.largeurs.clone(), g.hauteurs.clone()), (vec![800.0, 1200.0, 1800.0, 2400.0], vec![900.0, 1400.0, 1800.0, 2250.0]));
    assert_eq!((g.prix[2][1], g.prix[3][3]), (Some(eur(750.0)), Some(eur(1350.0))));
    assert_eq!(g.formule_cout.as_deref(), Some("150 + 210 * largeur * hauteur / 1000000"));
    assert!(etat.questions.iter().any(|q| q.code == "hauteur_imposte") && etat.questions.iter().all(|q| q.code != "essence"));

    // Une case changée, une colonne ajoutée (≤ 3 000), une case vide, un autre coût.
    let mut g2 = g.clone();
    g2.prix[2][1] = Some(eur(780.0));
    g2.largeurs.push(3000.0);
    for (j, ligne) in g2.prix.iter_mut().enumerate() {
        ligne.push(Some(eur(1500.0 + 100.0 * j as f64)));
    }
    g2.prix[0][0] = None;
    g2.formule_cout = Some("200 + 200 * largeur * hauteur / 1000000".into());
    let relu = grille::enregistrer(&mut conn, fen, g2.clone()).unwrap();
    assert_eq!(relu.grille, g2);
    let mut r = reglages::lire(&conn, fen).unwrap();
    let l = r.questions.iter().position(|q| q.code == "largeur").unwrap();
    r.questions[l].max = Some(3000.0);
    reglages::enregistrer(&mut conn, fen, r).unwrap();

    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }));
    assert_eq!((e.prix.base, e.prix.prix_unitaire, e.prix.cout_unitaire), (Some(eur(780.0)), eur(900.0), eur(548.0)));
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 2600, "hauteur": 1450 } }));
    assert_eq!(e.prix.base, Some(eur(1700.0)), "la nouvelle colonne");
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 700, "hauteur": 800, "composition": "1v" } }));
    assert!(e.prix.sur_demande && e.prix.base.is_none(), "case vide : sur demande");
    assert_eq!(compte(&conn, "baremes WHERE nom = 'Prix selon les dimensions'"), 1, "l'ancien tableau est remplacé");

    // Refus.
    let mut x = g.clone();
    x.largeurs[1] = 700.0;
    assert_eq!(champ(grille::enregistrer(&mut conn, fen, x)).0, "largeurs.1");
    let mut x = g.clone();
    x.question_largeur = "essence".into();
    assert_eq!(champ(grille::enregistrer(&mut conn, fen, x)).0, "questionLargeur");
    let mut x = g.clone();
    x.question_hauteur = "largeur".into();
    assert_eq!(champ(grille::enregistrer(&mut conn, fen, x)).0, "questionHauteur");
    let mut x = g.clone();
    x.prix.pop();
    assert_eq!(champ(grille::enregistrer(&mut conn, fen, x)).0, "prix");
    let mut x = g.clone();
    x.formule_cout = Some("largeur *".into());
    assert_eq!(champ(grille::enregistrer(&mut conn, fen, x)).0, "formuleCout");

    // Une grille que le tableau ne sait pas lire : signalée, jamais écrasée.
    let tx = conn.transaction().unwrap();
    let autre = repo::creer_dans(
        &tx,
        SaisieArticle {
            code: Some("FEN-ESSAI".into()),
            designation: Some("Fenêtre d'essai".into()),
            modele_configuration_id: Some(modele_id(&tx, "FEN-BOIS")),
            unite_id: Some(tx.query_row("SELECT id FROM unites WHERE code = 'u'", [], |r| r.get(0)).unwrap()),
            taux_tva_id: Some(tx.query_row("SELECT id FROM taux_tva WHERE taux = 2000 AND actif = 1 LIMIT 1", [], |r| r.get(0)).unwrap()),
            mode_prix: Some(ModePrix::Fixe),
            baremes: vec![SaisieBareme {
                nom: Some("Selon l'essence".into()),
                sorte: SorteBareme::Vente,
                lignes: vec![SaisieLigneGrille {
                    prix: Some(eur(500.0)),
                    conditions: vec![SaisieConditionGrille { operande: "essence".into(), operateur: "egal".into(), valeur: "chene".into(), valeur_max: None }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        },
    )
    .unwrap();
    tx.commit().unwrap();
    let etat = grille::lire(&conn, autre).unwrap();
    assert!(!etat.existe && etat.autre_grille.as_deref().is_some_and(|m| m.contains("Selon l'essence")), "{:?}", etat.autre_grille);
    assert_eq!(champ(grille::enregistrer(&mut conn, autre, g.clone())).0, "grille");
    // La formule de coût seule reste possible.
    grille::enregistrer(&mut conn, autre, GrilleDimensions { formule_cout: Some("100".into()), ..etat.grille }).unwrap();
}

/// Petite image PNG (1 × 1).
const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08,
    0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0x00,
    0x05, 0x00, 0x01, 0xFF, 0x56, 0xC7, 0x2F, 0x0D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// Le fichier de « Fenêtre bois », relu comme après un passage sur disque.
fn fichier_fenetre(conn: &Connection) -> FichierModele {
    let f = partage::exporter(conn, modele_id(conn, "FEN-BOIS")).unwrap();
    partage::lire_json(&serde_json::to_string_pretty(&f).unwrap()).unwrap()
}

fn importer(conn: &mut Connection, f: &FichierModele) -> Resultat<partage::BilanImportModele> {
    let tx = conn.transaction()?;
    let b = partage::importer_dans(&tx, f)?;
    tx.commit()?;
    Ok(b)
}

#[test]
fn export_et_import_d_un_modele() {
    let (mut conn, fen) = fenetre();
    // Une image sur le chêne, une poignée à clé à 20 € pour l'article.
    let tx = conn.transaction().unwrap();
    let media = medias::stocker(&tx, &medias::depuis_octets("chene.png", PNG.to_vec()).unwrap()).unwrap();
    tx.execute("UPDATE questions_reponses SET media_id = ?1 WHERE code = 'chene'", [media]).unwrap();
    tx.commit().unwrap();
    let mut r = reglages::lire(&conn, fen).unwrap();
    let p = r.questions.iter().position(|q| q.code == "poignee").unwrap();
    let cle = r.questions[p].reponses.iter().position(|x| x.code == "cle").unwrap();
    r.questions[p].reponses[cle].prix = PrixReponse { mode: ModePrixReponse::Fixe, prix: Some(eur(20.0)), formule: None };
    reglages::enregistrer(&mut conn, fen, r).unwrap();

    let f = fichier_fenetre(&conn);
    assert_eq!((f.modele.as_str(), f.questions.len()), ("FEN-BOIS", 14));
    assert_eq!(f.modeles.iter().map(|m| m.code.as_str()).collect::<Vec<_>>(), ["VANTAIL", "FEN-BOIS"], "sous-produit d'abord");
    assert_eq!(f.articles.iter().map(|a| a.code.as_str()).collect::<Vec<_>>(), ["MO-POSE", "POI-FEN-CLE", "POI-FEN-STD"]);
    assert!(f.variables.iter().any(|v| v.code == "dessin_imposte_hauteur"), "variable calculée du dessin");
    assert!(f.variables.iter().any(|v| v.code == "dessin_vantaux"));
    let chene = f.questions.iter().find(|q| q.code == "essence").unwrap().reponses.iter().find(|r| r.code == "chene").unwrap();
    assert_eq!((chene.prix.as_deref(), chene.variables.get("dessin_couleur").map(String::as_str)), (Some("90"), Some("#b5814a")));
    assert!(chene.image.as_ref().is_some_and(|i| i.nom == "chene.png" && !i.base64.is_empty()));
    let produit = &f.produits[0];
    assert_eq!((produit.code.as_str(), produit.delai_jours, produit.famille.as_deref()), ("FEN-BOIS-SM", Some(28), Some("MENU_EXT")));
    let grille = produit.grille.as_ref().unwrap();
    assert_eq!((grille.largeurs.len(), grille.prix[2][1].as_deref()), (4, Some("750")));
    assert_eq!(produit.reglages.reponses.iter().filter(|x| x.serie).count(), 11);
    assert!(produit.reglages.reponses.iter().any(|x| x.reponse == "cle" && x.prix.as_deref() == Some("20")));

    // Dans une base sans la fenêtre : même prix, mêmes étapes, image reprise.
    let mut autre = neuve();
    let b = importer(&mut autre, &f).unwrap();
    assert_eq!((b.questions_creees, b.modeles_crees, b.articles_crees, b.produits.as_slice()), (14, 2, 3, ["Fenêtre bois sur mesure".to_string()].as_slice()));
    assert!(b.repris.contains(&"article « MO-POSE »".to_string()), "{:?}", b.repris);
    let fen2 = b.produit_ids[0];
    let e = essai(&autre, fen2, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }));
    assert_eq!(e.prix.prix_unitaire, eur(870.0));
    assert_eq!(e.etapes.iter().map(|x| x.code.as_str()).collect::<Vec<_>>(), ["bois", "dimensions", "composition", "vantaux", "vitrage", "couleurs", "quincaillerie", "pose"]);
    assert_eq!(question(&e, "poignee").reponses.iter().find(|r| r.code == "cle").unwrap().surcout, Some(eur(8.0)));
    assert_eq!(compte(&autre, "medias WHERE nom_fichier = 'chene.png'"), 1);
    assert!(e.dessin.is_some(), "{:?}", e.dessin_absent);

    // Une seconde fois : refusé, rien de créé.
    let questions = compte(&autre, "questions");
    let (_, m) = champ(importer(&mut autre, &f));
    assert!(m.contains("le modèle « FEN-BOIS » existe déjà") && m.contains("l'article « FEN-BOIS-SM » existe déjà"), "{m}");
    assert_eq!(compte(&autre, "questions"), questions);

    // Sous d'autres codes, dans la base d'origine : questions et vantail repris, règles renommées.
    let mut g = f.clone();
    g.modele = "FEN-BOIS-2".into();
    g.modeles[1].code = "FEN-BOIS-2".into();
    g.produits[0].code = "FEN-BOIS-SM-2".into();
    g.produits[0].modele = "FEN-BOIS-2".into();
    let b = importer(&mut conn, &g).unwrap();
    assert_eq!((b.questions_creees, b.modeles_crees), (0, 1));
    assert!(b.repris.contains(&"modèle « VANTAIL »".to_string()) && b.repris.contains(&"question « essence »".to_string()));
    assert!(b.renommes.contains(&"règle « Pose de la fenêtre » → « Pose de la fenêtre (2) »".to_string()), "{:?}", b.renommes);
    let e = essai(&conn, b.produit_ids[0], json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "pose": true } }));
    assert_eq!(e.nomenclature.iter().map(|l| l.code.as_str()).collect::<Vec<_>>(), ["FEN-BOIS-SM-2", "POI-FEN-STD", "MO-POSE"]);

    // Conflit : « essence » n'a pas les mêmes réponses ici ; la liste des différences, rien de créé.
    let mut c = neuve();
    c.execute_batch(
        "INSERT INTO questions (catalogue_id, code, type, libelle) VALUES ((SELECT id FROM catalogues WHERE type = 'propre'), 'essence', 'choix_unique', 'Essence');
         INSERT INTO questions_reponses (question_id, code, libelle, ordre) VALUES (last_insert_rowid(), 'chene', 'Chêne', 0);
         INSERT INTO questions_reponses (question_id, code, libelle, ordre) SELECT question_id, 'noyer', 'Noyer', 1 FROM questions_reponses WHERE code = 'chene';
         INSERT INTO questions (catalogue_id, code, type, libelle) VALUES ((SELECT id FROM catalogues WHERE type = 'propre'), 'largeur', 'texte', 'Largeur');",
    )
    .unwrap();
    let avant = (compte(&c, "questions"), compte(&c, "articles"), compte(&c, "variables"));
    let (_, m) = champ(importer(&mut c, &f));
    for attendu in ["essence : réponse « pin » absente ici", "essence : réponse « meleze » absente ici", "essence : réponse « noyer » absente du fichier", "largeur : type texte ici, nombre dans le fichier"] {
        assert!(m.contains(attendu), "{attendu} - {m}");
    }
    assert_eq!((compte(&c, "questions"), compte(&c, "articles"), compte(&c, "variables")), avant);

    // Une formule fausse dans le fichier : refusée, en la nommant ; rien de créé.
    let mut c = neuve();
    let avant = (compte(&c, "questions"), compte(&c, "articles"), compte(&c, "variables"));
    let mut h = f.clone();
    h.questions.iter_mut().find(|q| q.code == "hauteur_imposte").unwrap().visible_si = Some("imposte <> 'aucune' AND inconnue > 2".into());
    let (_, m) = champ(importer(&mut c, &h));
    assert!(m.starts_with("Rien n'a été importé. Question « hauteur_imposte »"), "{m}");
    let mut h = f.clone();
    h.variables.iter_mut().find(|v| v.code == "dessin_imposte_hauteur").unwrap().expression = Some("if(imposte <> 'aucune', hauteur_absente, null)".into());
    let (_, m) = champ(importer(&mut c, &h));
    assert!(m.starts_with("Rien n'a été importé. Variable « dessin_imposte_hauteur »"), "{m}");
    assert_eq!((compte(&c, "questions"), compte(&c, "articles"), compte(&c, "variables")), avant);

    // Format inconnu, version plus récente.
    assert!(partage::lire_json("{\"format\": \"autre\"}").unwrap_err().to_string().contains("n'est pas un modèle"));
    assert!(partage::lire_json("{\"format\": \"anvaya-configurateur\", \"version\": 9}").unwrap_err().to_string().contains("plus récente"));
}

/// Un modèle exporté avant le renommage (format `carpentrius-configurateur`) se lit toujours.
#[test]
fn modele_exporte_avant_le_renommage() {
    let t = include_str!("../../donnees/configurateur-exemple.json").replacen(partage::FORMAT, "carpentrius-configurateur", 1);
    assert!(t.contains("\"carpentrius-configurateur\""));
    let f = partage::lire_json(&t).unwrap();
    assert_eq!(f.modele, partage::lire_json(include_str!("../../donnees/configurateur-exemple.json")).unwrap().modele);
}

#[test]
fn copie_d_un_modele() {
    let (mut conn, _) = fenetre();
    let origine = modele_id(&conn, "FEN-BOIS");
    let copie = partage::dupliquer(&mut conn, origine).unwrap();
    let m = &copie.modele;
    assert_eq!((m.code.as_deref(), m.nom.as_str()), (Some("FEN-BOIS_COPIE"), "Fenêtre bois (copie)"));
    assert!(copie.articles.is_empty());
    assert_eq!(m.regles.len(), 4);
    assert!(m.regles.iter().all(|r| r.nom.ends_with("(copie)")), "{:?}", m.regles);
    let seconde = partage::dupliquer(&mut conn, origine).unwrap();
    assert_eq!(seconde.modele.code.as_deref(), Some("FEN-BOIS_COPIE_2"));
    assert!(seconde.modele.regles.iter().all(|r| r.nom.ends_with("(copie) (2)")), "{:?}", seconde.modele.regles);

    // Un article sur la copie se configure comme la fenêtre (son prix : sur demande).
    let tx = conn.transaction().unwrap();
    let a = repo::creer_dans(
        &tx,
        SaisieArticle {
            code: Some("FEN-COPIE".into()),
            designation: Some("Fenêtre copiée".into()),
            modele_configuration_id: m.id,
            unite_id: Some(tx.query_row("SELECT id FROM unites WHERE code = 'u'", [], |r| r.get(0)).unwrap()),
            taux_tva_id: Some(tx.query_row("SELECT id FROM taux_tva WHERE taux = 2000 AND actif = 1 LIMIT 1", [], |r| r.get(0)).unwrap()),
            mode_prix: Some(ModePrix::Fixe),
            ..Default::default()
        },
    )
    .unwrap();
    tx.commit().unwrap();
    let e = essai(&conn, a, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }));
    assert_eq!(e.etapes.len(), 8);
    assert!(e.prix.sur_demande);
    assert!(e.blocages.is_empty() && e.anomalies.is_empty(), "{:?} {:?}", e.blocages, e.anomalies);
}

/// Troisième audit (15) : le fichier emporte comment un article se vend (coefficient,
/// éco-contribution) ; l'import les écrit.
#[test]
fn partage_garde_la_vente_des_articles() {
    let (conn, fen) = fenetre();
    let modele: i64 = conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [fen], |r| r.get(0)).unwrap();
    // Un article de réponse, renommé pour ne pas exister dans la base d'arrivée.
    let code = "POI-PARTAGE".to_string();
    conn.execute("UPDATE articles SET code = ?1 WHERE id = (SELECT article_id FROM questions_reponses WHERE article_id IS NOT NULL LIMIT 1)", [&code]).unwrap();
    conn.execute("UPDATE articles SET mode_prix = 'coefficient', coefficient = 1500, prix_achat = 100000, prix_vente = NULL WHERE code = ?1", [&code]).unwrap();
    conn.execute("INSERT INTO articles_eco_contributions (article_id, filiere, montant) SELECT id, 'pmcb', 5000 FROM articles WHERE code = ?1", [&code]).unwrap();
    let f = partage::exporter(&conn, modele).unwrap();
    let f = partage::lire_json(&serde_json::to_string_pretty(&f).unwrap()).unwrap();
    let a = f.articles.iter().find(|a| a.code == code).unwrap();
    assert_eq!((a.vente.mode_prix, a.vente.coefficient.as_deref(), a.vente.eco.len()), (Some(ModePrix::Coefficient), Some("1.5"), 1));
    let mut autre = neuve();
    let tx = autre.transaction().unwrap();
    partage::importer_dans(&tx, &f).unwrap();
    tx.commit().unwrap();
    let (mode, coefficient): (Option<String>, Option<i64>) =
        autre.query_row("SELECT mode_prix, coefficient FROM articles WHERE code = ?1", [&code], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!((mode.as_deref(), coefficient), (Some("coefficient"), Some(1500)));
    let eco: i64 = autre
        .query_row("SELECT montant FROM articles_eco_contributions e JOIN articles a ON a.id = e.article_id WHERE a.code = ?1", [&code], |r| r.get(0))
        .unwrap();
    assert_eq!(eco, 5000);
}

/// Troisième audit (14) : une question reprise de la base dont les prix diffèrent du fichier
/// est signalée.
#[test]
fn import_signale_les_differences() {
    let (conn, fen) = fenetre();
    let modele: i64 = conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [fen], |r| r.get(0)).unwrap();
    let mut f = partage::exporter(&conn, modele).unwrap();
    // Un autre modèle et un autre produit, mêmes questions : le prix de la clé a changé.
    let ancien = f.modele.clone();
    f.modele = "FEN-BOIS-B".into();
    for m in f.modeles.iter_mut().filter(|m| m.code == ancien) {
        m.code = "FEN-BOIS-B".into();
    }
    for p in &mut f.produits {
        p.code = format!("{}-B", p.code);
        p.modele = "FEN-BOIS-B".into();
    }
    let poignee = f.questions.iter_mut().find(|q| q.code == "poignee").unwrap();
    let cle = poignee.reponses.iter_mut().find(|r| r.code == "cle").unwrap();
    cle.prix = Some("99".into());
    cle.formule = None;
    cle.prix_article = false;
    let (mut b, _) = fenetre();
    let tx = b.transaction().unwrap();
    let bilan = partage::importer_dans(&tx, &f).unwrap();
    assert!(bilan.differences.iter().any(|d| d.starts_with("question « poignee », réponse « cle »") && d.contains("99 € dans le fichier")), "{:?}", bilan.differences);
}
