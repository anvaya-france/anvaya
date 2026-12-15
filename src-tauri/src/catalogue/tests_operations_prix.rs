//! Tests de l'étape U6 : opérations sur les prix en masse (sélection, calcul, aperçu, écartés,
//! impact sur les devis ouverts, application avec copie de la base, annulation, opérations
//! programmées, modèles de configuration publiés).

use rusqlite::{params, Connection};
use serde_json::json;

use super::operations_prix::{self, Apercu, Arrondi, Calcul, Cibles, ModeCalcul, SaisieOperation, Selection};
use crate::db::ouvrir_en_memoire;
use crate::error::{AppError, Resultat};

fn base() -> Connection {
    let mut conn = ouvrir_en_memoire();
    super::exemple::installer(&mut conn).unwrap();
    conn
}

fn id(conn: &Connection, table: &str, code: &str) -> i64 {
    conn.query_row(&format!("SELECT id FROM {table} WHERE code = ?1"), [code], |r| r.get(0)).unwrap()
}

fn eur(e: f64) -> i64 {
    (e * 10_000.0).round() as i64
}

fn champ<T: std::fmt::Debug>(r: Resultat<T>) -> (String, String) {
    match r {
        Err(AppError::Validation { champ, message } | AppError::Doublon { champ, message }) => (champ, message),
        autre => panic!("erreur attendue, obtenu {autre:?}"),
    }
}

fn pourcent(p: &str, arrondi: Arrondi) -> Calcul {
    Calcul { mode: ModeCalcul::Pourcent, valeur: Some(p.into()), formule: None, arrondi }
}

fn operation(selection: Selection, cibles: Cibles, calcul: Calcul) -> SaisieOperation {
    SaisieOperation { libelle: "Hausse".into(), selection, cibles, calcul, date_effet: None, publier_modeles: false }
}

fn vente() -> Cibles {
    Cibles { vente: true, ..Default::default() }
}

fn famille(conn: &Connection, code: &str) -> Selection {
    Selection { famille_id: Some(id(conn, "familles_articles", code)), ..Default::default() }
}

/// (libellé, ancien, nouveau) des prix qui changent.
fn changes(a: &Apercu) -> Vec<(String, i64, i64)> {
    a.lignes.iter().map(|l| (l.libelle.clone(), l.ancien, l.nouveau)).collect()
}

fn prix_vente(conn: &Connection, code: &str) -> i64 {
    conn.query_row("SELECT prix_vente FROM articles WHERE code = ?1", [code], |r| r.get(0)).unwrap()
}

#[test]
fn apercu_selection_calcul_et_ecartes() {
    let conn = base();
    // +5 % sur la main-d'œuvre, au ,90 au-dessus : 52 → 54,60 → 54,90.
    let a = operations_prix::apercu(&conn, &operation(famille(&conn, "MAIN_OEUVRE"), vente(), pourcent("5", Arrondi::Fin90))).unwrap();
    assert_eq!(
        changes(&a),
        [
            ("DEP-FOR · prix de vente".to_string(), eur(45.0), eur(47.9)),
            ("MO-ATE · prix de vente".to_string(), eur(52.0), eur(54.9)),
            ("MO-FIN · prix de vente".to_string(), eur(48.0), eur(50.9)),
            ("MO-POSE · prix de vente".to_string(), eur(55.0), eur(57.9)),
        ]
    );
    assert_eq!((a.nombre, a.par_genre.clone(), a.inchanges), (4, vec![("prix_vente".to_string(), 4)], 0));

    // Condition sur l'article ; formule du nouveau prix qui lit l'ancien et le coût.
    let sel = Selection { condition: Some("article.nature = 'prestation'".into()), ..famille(&conn, "MAIN_OEUVRE") };
    let a = operations_prix::apercu(&conn, &operation(sel, vente(), pourcent("10", Arrondi::Euro))).unwrap();
    assert_eq!(changes(&a), [("DEP-FOR · prix de vente".to_string(), eur(45.0), eur(50.0))], "45 × 1,10 = 49,50 → 50");
    let formule = |f: &str| Calcul { mode: ModeCalcul::Formule, valeur: None, formule: Some(f.into()), arrondi: Arrondi::Aucun };
    let mo_ate = Selection { article_ids: vec![id(&conn, "articles", "MO-ATE")], ..Default::default() };
    let a = operations_prix::apercu(&conn, &operation(mo_ate.clone(), vente(), formule("round(prix * 1.04, 1) - 0.10"))).unwrap();
    assert_eq!(a.lignes[0].nouveau, eur(54.0), "52 × 1,04 = 54,08 → 54,1 − 0,10");
    let a = operations_prix::apercu(&conn, &operation(mo_ate.clone(), vente(), formule("greatest(prix, cout * 2)"))).unwrap();
    assert_eq!(a.lignes[0].nouveau, eur(64.0), "coût 32 € × 2");
    let a = operations_prix::apercu(&conn, &operation(mo_ate, vente(), formule("prix - 100"))).unwrap();
    assert_eq!(a.lignes[0].nouveau, 0, "jamais sous 0");

    // Écartés, avec leur raison : ouvrages, prix par coefficient ; le coefficient lui-même.
    let a = operations_prix::apercu(&conn, &operation(famille(&conn, "OUVRAGES"), vente(), pourcent("5", Arrondi::Aucun))).unwrap();
    assert!(a.nombre == 0 && a.ecartes.iter().any(|e| e.libelle == "OUV-PARQ · prix de vente" && e.motif == "ouvrage : son prix suit ses composants"), "{:?}", a.ecartes);
    let plateau = Selection { article_ids: vec![id(&conn, "articles", "CHE-PLA-27")], ..Default::default() };
    let tout = Cibles { vente: true, coefficient: true, ..Default::default() };
    let a = operations_prix::apercu(&conn, &operation(plateau.clone(), tout.clone(), pourcent("10", Arrondi::Fin90))).unwrap();
    assert_eq!(changes(&a), [("CHE-PLA-27 · coefficient".to_string(), 1350, 1485)], "coefficient : au millième, sans arrondi de prix");
    assert!(a.ecartes.iter().any(|e| e.motif.starts_with("calculé par coefficient")), "{:?}", a.ecartes);
    let montant = Calcul { mode: ModeCalcul::Montant, valeur: Some("2".into()), formule: None, arrondi: Arrondi::Aucun };
    let a = operations_prix::apercu(&conn, &operation(plateau, tout, montant)).unwrap();
    assert!(a.nombre == 0 && a.ecartes.iter().any(|e| e.motif == "un montant en euros ne s'ajoute pas à un coefficient"));

    // Contrôles de la saisie.
    let bonne = operation(famille(&conn, "MAIN_OEUVRE"), vente(), pourcent("5", Arrondi::Aucun));
    for (s, attendu) in [
        (SaisieOperation { selection: Selection::default(), ..bonne.clone() }, "selection"),
        (SaisieOperation { cibles: Cibles::default(), ..bonne.clone() }, "cibles"),
        (SaisieOperation { cibles: Cibles { reponses: true, ..Default::default() }, ..bonne.clone() }, "cibles.reponses"),
        (SaisieOperation { calcul: pourcent("0", Arrondi::Aucun), ..bonne.clone() }, "calcul.valeur"),
        (SaisieOperation { calcul: pourcent("-95", Arrondi::Aucun), ..bonne.clone() }, "calcul.valeur"),
        (SaisieOperation { calcul: formule("prix * "), ..bonne.clone() }, "calcul.formule"),
        (SaisieOperation { calcul: formule("article.code"), ..bonne.clone() }, "calcul.formule"),
        (SaisieOperation { selection: Selection { condition: Some("article.inconnue = 1".into()), ..Default::default() }, ..bonne.clone() }, "selection.condition"),
        (SaisieOperation { libelle: " ".into(), ..bonne.clone() }, "libelle"),
    ] {
        assert_eq!(champ(operations_prix::apercu(&conn, &s)).0, attendu);
    }
}

#[test]
fn baremes_listes_et_fournisseur_principal() {
    let mut conn = base();
    let tablette = id(&conn, "articles", "TAB-CHE-SM");
    let scierie = crate::fournisseurs::repo::creer(
        &mut conn,
        crate::fournisseurs::model::SaisieFournisseur { raison_sociale: Some("Scierie du Jura".into()), ..Default::default() },
    )
    .unwrap()
    .id;
    // Une liste de prix à prix net et une à remise ; un fournisseur principal.
    conn.execute_batch(&format!(
        "INSERT INTO tarifs (id, nom) VALUES (50, 'Professionnels');
         INSERT INTO prix_particuliers (article_id, tarif_id, quantite_min, prix) VALUES ({tablette}, 50, 0, 1700000);
         INSERT INTO prix_particuliers (article_id, tarif_id, quantite_min, remise) VALUES ({tablette}, 50, 10000, 500);
         INSERT INTO articles_fournisseurs (article_id, fournisseur_id, prix_achat, principal) VALUES ({tablette}, {scierie}, 900000, 1);"
    ))
    .unwrap();
    let sel = Selection { article_ids: vec![tablette], ..Default::default() };
    let cibles = Cibles { vente: true, achat: true, baremes: true, listes: true, ..Default::default() };
    let a = operations_prix::apercu(&conn, &operation(sel.clone(), cibles.clone(), pourcent("10", Arrondi::Euro))).unwrap();
    let mut vus = changes(&a);
    vus.sort();
    assert_eq!(
        vus,
        [
            ("TAB-CHE-SM · liste « Professionnels »".to_string(), eur(170.0), eur(187.0)),
            ("TAB-CHE-SM · prix d'achat".to_string(), eur(95.0), eur(105.0)),
            ("TAB-CHE-SM · prix de Scierie du Jura".to_string(), eur(90.0), eur(99.0)),
            ("TAB-CHE-SM · prix de vente".to_string(), eur(180.0), eur(198.0)),
            ("TAB-CHE-SM · « Prix par quantité », ligne 2".to_string(), eur(165.0), eur(182.0)),
        ],
        "165 × 1,10 = 181,50 → 182 ; écartés : {:?}",
        a.ecartes
    );
    assert!(a.ecartes.iter().any(|e| e.libelle == "TAB-CHE-SM · liste « Professionnels » dès 10" && e.motif.starts_with("remise en %")), "{:?}", a.ecartes);
    assert!(a.ecartes.iter().any(|e| e.libelle == "TAB-CHE-SM · « Prix par quantité », ligne 1" && e.motif.starts_with("remise en %")), "palier en remise : {:?}", a.ecartes);

    // Un barème partagé avec un article hors de la sélection n'est pas touché.
    conn.execute("INSERT INTO articles_baremes (article_id, bareme_id) SELECT ?1, bareme_id FROM articles_baremes WHERE article_id = ?2", [id(&conn, "articles", "MO-ATE"), tablette]).unwrap();
    let a = operations_prix::apercu(&conn, &operation(sel, cibles, pourcent("10", Arrondi::Euro))).unwrap();
    assert!(a.lignes.iter().all(|l| l.genre != "grille"));
    assert!(a.ecartes.iter().any(|e| e.libelle == "TAB-CHE-SM · barème « Prix par quantité »" && e.motif == "partagé avec des articles hors de la sélection"));
}

fn dossier_temporaire(nom: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("anvaya-test-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn application_impact_et_annulation() {
    let mut conn = base();
    crate::ventes::tests::societe_complete(&conn);
    let t20 = crate::ventes::tests::taux(&conn, 2000);
    let client = crate::ventes::tests::particulier(&mut conn, "Dupont", Some(t20));
    let pose = id(&conn, "articles", "MO-POSE");
    let ligne = crate::ventes::model::SaisieLigne {
        type_ligne: crate::commun::calcul::TypeLigne::Article,
        article_id: Some(pose),
        ..crate::ventes::model::SaisieLigne::libre("Pose", 2_000, eur(55.0), t20)
    };
    let devis = crate::ventes::repo::creer(&mut conn, crate::ventes::tests::devis(client, vec![ligne.clone()])).unwrap();
    // Une entreprise (sans nom de personne) : son devis est lu par le nom gardé sur le document.
    let pro = crate::ventes::tests::entreprise(&mut conn, "Menuiserie Roux", None);
    let devis_pro = crate::ventes::repo::creer(&mut conn, crate::ventes::tests::devis(pro, vec![ligne])).unwrap();
    let saisie = SaisieOperation { libelle: "Main-d'œuvre 2027".into(), ..operation(famille(&conn, "MAIN_OEUVRE"), vente(), pourcent("5", Arrondi::Fin90)) };

    // Aperçu : chaque devis ouvert gagnerait 2 × 2,90 € s'il était rechiffré ; rien n'est écrit.
    let a = operations_prix::apercu(&conn, &saisie).unwrap();
    assert_eq!(a.documents.iter().map(|d| (d.id, d.ecart)).collect::<Vec<_>>(), [(devis.id, 580), (devis_pro.id, 580)]);
    assert_eq!(a.documents[1].client, devis_pro.client_nom);
    assert_eq!(prix_vente(&conn, "MO-POSE"), eur(55.0));

    // Appliquée aujourd'hui : copie de la base d'abord, chaque prix et son ancien gardés.
    let dossier = dossier_temporaire("operations-prix");
    let o = operations_prix::creer(&mut conn, saisie.clone(), Some(&dossier)).unwrap();
    assert_eq!((o.etat.as_str(), o.lignes.len()), ("appliquee", 4));
    assert!(o.lignes.iter().all(|l| l.etat.as_deref() == Some("appliquee")));
    assert_eq!(prix_vente(&conn, "MO-POSE"), eur(57.9));
    let copie = o.sauvegarde.clone().unwrap();
    assert!(copie.starts_with("avant-prix-") && dossier.join(&copie).is_file(), "{copie}");
    assert_eq!(crate::sauvegarde::lister_sauvegardes(&dossier)[0].origine, "avant_prix");
    assert_eq!(o.bilan.as_ref().unwrap()["appliques"], json!(4));
    let audit: i64 = conn.query_row("SELECT count(*) FROM journal_audit WHERE entite = 'article' AND details LIKE '%Main-d''œuvre 2027%'", [], |r| r.get(0)).unwrap();
    assert_eq!(audit, 4, "une trace par article");
    assert_eq!(devis.lignes[0].prix_unitaire, crate::ventes::repo::lire(&conn, devis.id).unwrap().lignes[0].prix_unitaire, "le devis garde son prix");
    // Rien de plus à changer : refusé.
    let deja = SaisieOperation { calcul: pourcent("0", Arrondi::Fin90), ..saisie };
    assert_eq!(champ(operations_prix::creer(&mut conn, deja, None)).1, "Aucun prix ne change avec ces choix (voir les prix écartés).");

    // Annulée : chaque prix revient, sauf celui changé depuis (gardé et listé).
    conn.execute("UPDATE articles SET prix_vente = ?1 WHERE code = 'MO-ATE'", [eur(60.0)]).unwrap();
    let b = operations_prix::annuler(&mut conn, o.id).unwrap();
    assert_eq!((b.supprimee, b.retablis), (false, 3));
    assert_eq!(b.gardes.iter().map(|l| (l.libelle.as_str(), l.motif.as_deref())).collect::<Vec<_>>(), [("MO-ATE · prix de vente", Some("changé depuis (60,00 €) : gardé"))]);
    assert_eq!((prix_vente(&conn, "MO-POSE"), prix_vente(&conn, "MO-ATE")), (eur(55.0), eur(60.0)));
    let o = operations_prix::lire(&conn, o.id).unwrap();
    assert_eq!(o.etat, "annulee");
    assert_eq!(o.lignes.iter().filter(|l| l.etat.as_deref() == Some("annulee")).count(), 3);
    assert_eq!(champ(operations_prix::annuler(&mut conn, o.id)).0, "etat");
    let _ = std::fs::remove_dir_all(&dossier);
}

#[test]
fn operation_programmee() {
    let mut conn = base();
    let demain = (chrono::Local::now().date_naive() + chrono::Days::new(1)).format("%Y-%m-%d").to_string();
    let hier = (chrono::Local::now().date_naive() - chrono::Days::new(1)).format("%Y-%m-%d").to_string();
    let saisie = SaisieOperation { date_effet: Some(demain.clone()), ..operation(famille(&conn, "MAIN_OEUVRE"), vente(), pourcent("10", Arrondi::Aucun)) };
    assert_eq!(champ(operations_prix::creer(&mut conn, SaisieOperation { date_effet: Some(hier), ..saisie.clone() }, None)).0, "dateEffet");

    // Demain : programmée, rien n'est écrit ; à l'ouverture d'avant sa date, rien ne se passe.
    let o = operations_prix::creer(&mut conn, saisie.clone(), None).unwrap();
    assert_eq!((o.etat.as_str(), o.date_effet.as_str(), o.lignes.len()), ("programmee", demain.as_str(), 0));
    assert!(operations_prix::appliquer_programmees(&mut conn, None).is_empty());
    assert_eq!(prix_vente(&conn, "MO-POSE"), eur(55.0));
    // Le jour venu (ici : sa date ramenée à aujourd'hui), l'ouverture l'applique, sur les prix du jour.
    conn.execute("UPDATE articles SET prix_vente = ?1 WHERE code = 'MO-POSE'", [eur(60.0)]).unwrap();
    conn.execute("UPDATE operations_prix SET date_effet = date('now', 'localtime') WHERE id = ?1", [o.id]).unwrap();
    let r = operations_prix::appliquer_programmees(&mut conn, None);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].as_ref().unwrap().etat, "appliquee");
    assert_eq!(prix_vente(&conn, "MO-POSE"), eur(66.0));
    assert_eq!(champ(operations_prix::appliquer(&mut conn, o.id, None)).0, "etat");

    // Une autre, programmée puis annulée : supprimée.
    let o = operations_prix::creer(&mut conn, saisie, None).unwrap();
    assert!(operations_prix::annuler(&mut conn, o.id).unwrap().supprimee);
    assert_eq!(operations_prix::lister(&conn).unwrap().len(), 1);
}

#[test]
fn modele_de_configuration_publie() {
    let mut conn = base();
    let fen = crate::configurateur::exemple::installer(&mut conn).unwrap().article_id;
    let modele: i64 = conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [fen], |r| r.get(0)).unwrap();
    let prix = |conn: &Connection| {
        let d = crate::configurateur::DemandeConfiguration {
            article_id: fen,
            saisie: serde_json::from_value(json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "poignee": "cle" } })).unwrap(),
            ..Default::default()
        };
        crate::configurateur::evaluer(conn, &d).unwrap().prix.prix_unitaire
    };
    // Publié (version 1), avec un cas de test : 750 € (tableau) + 120 € (vantaux) + 15 € (clé).
    let cas = crate::configurateur::cas_test::SaisieCasTest {
        article_id: fen,
        nom: "Fenêtre à clé".into(),
        saisie: serde_json::from_value(json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "poignee": "cle" } })).unwrap(),
        quantite: None,
    };
    crate::configurateur::cas_test::enregistrer(&mut conn, modele, cas).unwrap();
    crate::configurateur::publication::publier(&mut conn, modele, None, None).unwrap();
    assert_eq!(prix(&conn), eur(885.0));

    // +10 % sur le tableau de la fenêtre et les plus-values de ses réponses, à l'euro.
    let saisie = SaisieOperation {
        libelle: "Menuiseries 2027".into(),
        selection: Selection { modele_id: Some(modele), ..Default::default() },
        cibles: Cibles { baremes: true, reponses: true, ..Default::default() },
        calcul: pourcent("10", Arrondi::Euro),
        date_effet: None,
        publier_modeles: false,
    };
    let a = operations_prix::apercu(&conn, &saisie).unwrap();
    assert!(a.lignes.iter().any(|l| l.libelle.starts_with("FEN-BOIS-SM · « Prix selon les dimensions »") && l.ancien == eur(750.0) && l.nouveau == eur(825.0)), "{:?}", changes(&a));
    let cle = a.lignes.iter().find(|l| l.libelle == "Poignée › Poignée à clé").unwrap_or_else(|| panic!("{:?}", changes(&a)));
    assert_eq!(cle.nouveau % 10_000, 0, "arrondi à l'euro");
    assert!(a.ecartes.iter().any(|e| e.libelle.starts_with("Vitrage › Triple vitrage") && e.motif.starts_with("formule")), "le prix au m² suit sa formule : {:?}", a.ecartes);
    assert_eq!(a.modeles.len(), 1);

    // Sans publication : le brouillon change, les devis gardent la version 1.
    let o = operations_prix::creer(&mut conn, saisie.clone(), None).unwrap();
    assert_eq!(prix(&conn), eur(885.0), "version publiée");
    let brouillon = crate::configurateur::cas_test::lancer(&conn, modele, None).unwrap();
    assert_eq!(brouillon[0].statut, crate::configurateur::cas_test::StatutCas::Ecart, "le brouillon a les nouveaux prix");
    operations_prix::annuler(&mut conn, o.id).unwrap();

    // Avec publication : cas de test acceptés, version 2 publiée, les devis suivent.
    let o = operations_prix::creer(&mut conn, SaisieOperation { publier_modeles: true, ..saisie }, None).unwrap();
    let publies = o.bilan.as_ref().unwrap()["publies"].clone();
    assert_eq!(publies, json!(["« Fenêtre bois », version 2"]), "{:?}", o.bilan);
    assert!(prix(&conn) > eur(885.0));
    assert_eq!(crate::configurateur::cas_test::lancer(&conn, modele, None).unwrap()[0].statut, crate::configurateur::cas_test::StatutCas::Ok);

    // Annulée : la version d'avant est republiée (version 3) et le cas de test reprend son prix
    // (audit, C6 : les devis gardaient la hausse annulée).
    let b = operations_prix::annuler(&mut conn, o.id).unwrap();
    assert_eq!((b.republies.clone(), b.refus.clone()), (vec!["« Fenêtre bois » republié (version 3)".to_string()], Vec::<String>::new()));
    assert_eq!(prix(&conn), eur(885.0));
    assert_eq!(crate::configurateur::cas_test::lancer(&conn, modele, None).unwrap()[0].statut, crate::configurateur::cas_test::StatutCas::Ok);

    // Un brouillon déjà modifié n'est pas publié avec l'opération (C4) : la raison est dans le bilan.
    let tablette = conn.query_row("SELECT id FROM grilles_prix_lignes WHERE prix_base = ?1", [eur(750.0)], |r| r.get::<_, i64>(0)).unwrap();
    conn.execute("UPDATE grilles_prix_lignes SET prix_base = ?1 WHERE id = ?2", params![eur(760.0), tablette]).unwrap();
    let saisie = SaisieOperation {
        libelle: "Poignées".into(),
        selection: Selection { modele_id: Some(modele), ..Default::default() },
        cibles: Cibles { reponses: true, ..Default::default() },
        calcul: pourcent("10", Arrondi::Euro),
        date_effet: None,
        publier_modeles: true,
    };
    let o = operations_prix::creer(&mut conn, saisie, None).unwrap();
    let bilan = o.bilan.unwrap();
    assert_eq!(bilan["publies"], json!([]));
    assert!(bilan["refusPublication"][0].as_str().unwrap().contains("déjà des changements non publiés"), "{bilan}");
}

#[test]
fn zero_reste_zero_et_bareme_au_cent() {
    let conn = base();
    // C1 : « finir en ,90 » ne fait pas payer un prix nul.
    conn.execute("UPDATE articles SET prix_vente = 0 WHERE code = 'MO-POSE'", []).unwrap();
    let pose = Selection { article_ids: vec![id(&conn, "articles", "MO-POSE")], ..Default::default() };
    let a = operations_prix::apercu(&conn, &operation(pose, vente(), pourcent("5", Arrondi::Fin90))).unwrap();
    assert_eq!((a.nombre, a.inchanges), (0, 1));
    // C2 : barème « le cent » à 100 € (1 € l'unité) : + 0,50 € l'unité donne 150 € le cent.
    let atelier = id(&conn, "articles", "MO-ATE");
    conn.execute_batch(&format!(
        "INSERT INTO baremes (id, catalogue_id, code, nom, sorte, prix_base, prix_pour) VALUES (901, 1, 'CENT', 'Le cent', 'vente', {}, 100000);
         INSERT INTO articles_baremes (article_id, bareme_id) VALUES ({atelier}, 901);",
        eur(100.0)
    ))
    .unwrap();
    let sel = Selection { article_ids: vec![atelier], ..Default::default() };
    let montant = Calcul { mode: ModeCalcul::Montant, valeur: Some("0,5".into()), formule: None, arrondi: Arrondi::Aucun };
    let a = operations_prix::apercu(&conn, &operation(sel, Cibles { baremes: true, ..Default::default() }, montant)).unwrap();
    assert_eq!(changes(&a), [("MO-ATE · « Le cent »".to_string(), eur(100.0), eur(150.0))]);
}

#[test]
fn question_partagee_ecartee() {
    let mut conn = base();
    crate::configurateur::exemple::installer(&mut conn).unwrap();
    let modele = id(&conn, "modeles_configuration", "FEN-BOIS");
    let vitrage = id(&conn, "questions", "vitrage");
    // Un autre modèle pose la même question « Vitrage ».
    crate::configurateur::modeles::enregistrer(
        &mut conn,
        crate::configurateur::modeles::SaisieModele {
            id: None,
            code: Some("VERRIERE".into()),
            nom: "Verrière".into(),
            texte_devis: None,
            dessin: "aucun".into(),
            actif: true,
            elements: vec![crate::configurateur::modeles::Element::Etape(crate::configurateur::modeles::SaisieEtape {
                libelle: "Vitrage".into(),
                questions: vec![vitrage],
                ..Default::default()
            })],
            regles: Vec::new(),
            gabarit_code: None,
            imprimer_code: false,
        },
    )
    .unwrap();
    let sel = Selection { modele_id: Some(modele), ..Default::default() };
    let a = operations_prix::apercu(&conn, &operation(sel, Cibles { reponses: true, ..Default::default() }, pourcent("10", Arrondi::Aucun))).unwrap();
    assert!(a.lignes.iter().all(|l| !l.libelle.starts_with("Vitrage")), "{:?}", changes(&a));
    assert!(a.ecartes.iter().any(|e| e.libelle.starts_with("Vitrage ›") && e.motif == "question partagée avec « Verrière »"), "{:?}", a.ecartes);
}

#[test]
fn annulation_apres_ligne_recreee_et_echec_programme() {
    let mut conn = base();
    let tablette = id(&conn, "articles", "TAB-CHE-SM");
    conn.execute_batch(&format!(
        "INSERT INTO tarifs (id, nom) VALUES (50, 'Professionnels');
         INSERT INTO prix_particuliers (article_id, tarif_id, quantite_min, prix) VALUES ({tablette}, 50, 0, 1700000);"
    ))
    .unwrap();
    let sel = Selection { article_ids: vec![tablette], ..Default::default() };
    let o = operations_prix::creer(&mut conn, operation(sel, Cibles { listes: true, ..Default::default() }, pourcent("10", Arrondi::Euro)), None).unwrap();
    // L'article est réenregistré : ses prix de liste sont recréés (autre identifiant).
    conn.execute_batch(&format!(
        "DELETE FROM prix_particuliers WHERE article_id = {tablette};
         INSERT INTO prix_particuliers (article_id, tarif_id, quantite_min, prix) VALUES ({tablette}, 50, 0, {});",
        eur(187.0)
    ))
    .unwrap();
    let b = operations_prix::annuler(&mut conn, o.id).unwrap();
    assert_eq!((b.retablis, b.gardes.len()), (1, 0), "retrouvée par sa clé (C5)");
    let prix: i64 = conn.query_row("SELECT prix FROM prix_particuliers WHERE article_id = ?1", [tablette], |r| r.get(0)).unwrap();
    assert_eq!(prix, eur(170.0));

    // C8 : une opération programmée qui échoue à l'ouverture garde la raison dans son bilan.
    let demain = (chrono::Local::now().date_naive() + chrono::Days::new(1)).format("%Y-%m-%d").to_string();
    let saisie = SaisieOperation { date_effet: Some(demain), ..operation(famille(&conn, "MAIN_OEUVRE"), vente(), pourcent("5", Arrondi::Aucun)) };
    let o = operations_prix::creer(&mut conn, saisie, None).unwrap();
    conn.execute(
        "UPDATE operations_prix SET date_effet = date('now', 'localtime'), selection = json_set(selection, '$.condition', 'article.inconnue = 1') WHERE id = ?1",
        [o.id],
    )
    .unwrap();
    let r = operations_prix::appliquer_programmees(&mut conn, None);
    assert!(r[0].is_err());
    let o = operations_prix::lire(&conn, o.id).unwrap();
    assert_eq!(o.etat, "programmee");
    assert!(o.bilan.unwrap()["echec"]["motif"].as_str().is_some_and(|m| !m.is_empty()));
}

#[test]
fn impact_des_articles_par_coefficient() {
    let mut conn = base();
    crate::ventes::tests::societe_complete(&conn);
    let t20 = crate::ventes::tests::taux(&conn, 2000);
    let client = crate::ventes::tests::particulier(&mut conn, "Dupont", Some(t20));
    let plateau = id(&conn, "articles", "CHE-PLA-27");
    let ligne = crate::ventes::model::SaisieLigne {
        type_ligne: crate::commun::calcul::TypeLigne::Article,
        article_id: Some(plateau),
        ..crate::ventes::model::SaisieLigne::libre("Plateau", 2_000, eur(2497.5), t20)
    };
    let devis = crate::ventes::repo::creer(&mut conn, crate::ventes::tests::devis(client, vec![ligne])).unwrap();
    // Coût 1 850 € → 2 035 € ; vendu × 1,35 : 2 497,50 € → 2 747,25 €, soit + 249,75 € × 2.
    let sel = Selection { article_ids: vec![plateau], ..Default::default() };
    let a = operations_prix::apercu(&conn, &operation(sel, Cibles { achat: true, ..Default::default() }, pourcent("10", Arrondi::Aucun))).unwrap();
    assert_eq!(a.documents.iter().map(|d| (d.id, d.ecart)).collect::<Vec<_>>(), [(devis.id, 49_950)]);
}

/// M13 (deuxième audit) : la question réenregistrée recrée les barèmes de ses réponses ;
/// l'annulation retrouve le nouveau barème par la réponse qu'il porte.
#[test]
fn annulation_apres_question_reenregistree() {
    let mut conn = base();
    let fen = crate::configurateur::exemple::installer(&mut conn).unwrap().article_id;
    let modele: i64 = conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [fen], |r| r.get(0)).unwrap();
    let prix_cle = |conn: &Connection| -> (i64, i64) {
        conn.query_row(
            "SELECT b.id, b.prix_base FROM questions_reponses r JOIN questions q ON q.id = r.question_id JOIN baremes b ON b.id = r.bareme_id
              WHERE q.code = 'poignee' AND r.code = 'cle'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
    };
    let (bareme_avant, avant) = prix_cle(&conn);
    let saisie = SaisieOperation {
        libelle: "Poignées".into(),
        selection: Selection { modele_id: Some(modele), ..Default::default() },
        cibles: Cibles { reponses: true, ..Default::default() },
        calcul: pourcent("10", Arrondi::Euro),
        date_effet: None,
        publier_modeles: false,
    };
    let o = operations_prix::creer(&mut conn, saisie, None).unwrap();
    let (_, hausse) = prix_cle(&conn);
    assert!(hausse > avant);
    // La question se réenregistre telle quelle : ses barèmes sont recréés.
    let id: i64 = conn.query_row("SELECT id FROM questions WHERE code = 'poignee'", [], |r| r.get(0)).unwrap();
    let q = crate::configurateur::questions::lire(&conn, id).unwrap().question;
    crate::configurateur::questions::enregistrer(&mut conn, q).unwrap();
    let (bareme_apres, encore) = prix_cle(&conn);
    assert_ne!(bareme_apres, bareme_avant, "barème recréé");
    assert_eq!(encore, hausse);
    let b = operations_prix::annuler(&mut conn, o.id).unwrap();
    assert!(b.gardes.iter().all(|g| !g.libelle.contains("Poignée à clé")), "{:?}", b.gardes);
    assert_eq!(prix_cle(&conn).1, avant);
}

fn fenetre_et_modele(conn: &mut Connection) -> (i64, i64) {
    let fen = crate::configurateur::exemple::installer(conn).unwrap().article_id;
    let modele: i64 = conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [fen], |r| r.get(0)).unwrap();
    (fen, modele)
}

fn poignees(modele: i64, date_effet: Option<String>) -> SaisieOperation {
    SaisieOperation {
        libelle: "Poignées".into(),
        selection: Selection { modele_id: Some(modele), ..Default::default() },
        cibles: Cibles { reponses: true, ..Default::default() },
        calcul: pourcent("10", Arrondi::Euro),
        date_effet,
        publier_modeles: true,
    }
}

/// Troisième audit (10) : une opération datée appliquée en avance (« Appliquer maintenant »),
/// puis annulée : sa version programmée est annulée aussi.
#[test]
fn annulation_retire_la_version_programmee() {
    let mut conn = base();
    let (_, modele) = fenetre_et_modele(&mut conn);
    crate::configurateur::publication::publier(&mut conn, modele, None, None).unwrap();
    let demain = conn.query_row("SELECT date('now', 'localtime', '+1 day')", [], |r| r.get::<_, String>(0)).unwrap();
    let o = operations_prix::creer(&mut conn, poignees(modele, Some(demain.clone())), None).unwrap();
    let o = operations_prix::appliquer(&mut conn, o.id, None).unwrap();
    assert_eq!(o.etat, "appliquee");
    let programmees = |conn: &Connection| conn.query_row("SELECT count(*) FROM modeles_versions WHERE modele_id = ?1 AND date_effet = ?2", params![modele, demain], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(programmees(&conn), 1);
    let b = operations_prix::annuler(&mut conn, o.id).unwrap();
    assert_eq!(programmees(&conn), 0, "{b:?}");
    assert!(b.republies.iter().any(|r| r.contains("version programmée par l'opération est annulée")), "{b:?}");
}

/// Troisième audit (11) : une version publiée après l'opération n'est pas effacée par son
/// annulation ; l'annulation dit de publier le brouillon.
#[test]
fn annulation_garde_les_versions_suivantes() {
    let mut conn = base();
    let (_, modele) = fenetre_et_modele(&mut conn);
    crate::configurateur::publication::publier(&mut conn, modele, None, None).unwrap();
    let o = operations_prix::creer(&mut conn, poignees(modele, None), None).unwrap();
    let v = crate::configurateur::publication::publier(&mut conn, modele, None, None).unwrap();
    let b = operations_prix::annuler(&mut conn, o.id).unwrap();
    assert!(b.republies.is_empty() && b.refus.iter().any(|r| r.contains("une version a été publiée depuis")), "{b:?}");
    let derniere: i64 = conn.query_row("SELECT max(numero) FROM modeles_versions WHERE modele_id = ?1", [modele], |r| r.get(0)).unwrap();
    assert_eq!(derniere, v.numero, "aucune version de plus");
}

/// Troisième audit (12) : dans la copie « avant opération », l'opération n'est pas appliquée :
/// restaurée, la copie ne la réapplique pas à l'ouverture.
#[test]
fn copie_avant_operation_sans_reapplication() {
    let mut conn = base();
    let dossier = dossier_temporaire("copie-avant-prix");
    let saisie = operation(famille(&conn, "MAIN_OEUVRE"), vente(), pourcent("5", Arrondi::Centime));
    let o = operations_prix::creer(&mut conn, saisie, Some(&dossier)).unwrap();
    let copie = Connection::open(dossier.join(o.sauvegarde.as_deref().expect("copie"))).unwrap();
    let etat: String = copie.query_row("SELECT etat FROM operations_prix WHERE id = ?1", [o.id], |r| r.get(0)).unwrap();
    assert_eq!(etat, "annulee");
    assert!(o.sauvegarde.as_deref().unwrap().ends_with(&format!("-{}.sqlite", o.id)), "une copie par opération");
}

/// Troisième audit (13) : un sous-modèle qui sert aussi dans un autre modèle : ses plus-values
/// sont écartées (« question partagée »).
#[test]
fn sous_modele_partage_ecarte() {
    let mut conn = base();
    let (_, modele) = fenetre_et_modele(&mut conn);
    let vantail: i64 = conn.query_row("SELECT modele_enfant_id FROM modeles_sous_produits WHERE modele_id = ?1", [modele], |r| r.get(0)).unwrap();
    let id: i64 = conn.query_row("SELECT id FROM questions WHERE code = 'ouverture'", [], |r| r.get(0)).unwrap();
    let mut q = crate::configurateur::questions::lire(&conn, id).unwrap().question;
    let i = q.reponses.iter().position(|r| r.code.as_deref() == Some("fixe")).unwrap();
    q.reponses[i].prix = crate::configurateur::questions::PrixReponse { mode: crate::configurateur::questions::ModePrixReponse::Fixe, prix: Some(eur(20.0)), formule: None };
    crate::configurateur::questions::enregistrer(&mut conn, q).unwrap();
    conn.execute_batch(&format!(
        "INSERT INTO modeles_configuration (catalogue_id, code, nom, dessin, actif) SELECT catalogue_id, 'PORTE-FEN', 'Porte-fenêtre', 'aucun', 1 FROM modeles_configuration WHERE id = {modele};
         INSERT INTO modeles_sous_produits (modele_id, code, libelle, modele_enfant_id, ordre) VALUES (last_insert_rowid(), 'battants', 'Battants', {vantail}, 10);"
    ))
    .unwrap();
    let a = operations_prix::apercu(&conn, &poignees(modele, None)).unwrap();
    assert!(a.ecartes.iter().any(|e| e.libelle.contains("Fixe") && e.motif.contains("« Porte-fenêtre »")), "{:?}", a.ecartes);
}

/// Troisième audit (18) : un montant géant est refusé, une formule géante écarte la ligne, sans
/// arrêter l'application.
#[test]
fn montants_geants_sans_plantage() {
    let conn = base();
    let mut s = operation(famille(&conn, "MAIN_OEUVRE"), vente(), Calcul { mode: ModeCalcul::Montant, valeur: Some("79228162514264337593543950335".into()), ..Default::default() });
    assert_eq!(champ(operations_prix::apercu(&conn, &s)).0, "calcul.valeur");
    s.calcul = Calcul { mode: ModeCalcul::Formule, formule: Some("prix * 100000000000000000000000000".into()), ..Default::default() };
    let a = operations_prix::apercu(&conn, &s).unwrap();
    assert!(a.lignes.is_empty() && a.ecartes.iter().all(|e| e.motif.contains("trop grand")), "{:?}", a.ecartes);
}

/// Quatrième audit (3) : un barème « le cent » s'arrondit sur son prix pour 100 (12 € le cent
/// + 10 % à l'euro donne 13 €, pas 0 €).
#[test]
fn bareme_au_cent_arrondi_sur_son_prix() {
    let conn = base();
    let atelier = id(&conn, "articles", "MO-ATE");
    conn.execute_batch(&format!(
        "INSERT INTO baremes (id, catalogue_id, code, nom, sorte, prix_base, prix_pour) VALUES (902, 1, 'CENT2', 'Le cent', 'vente', {}, 100000);
         INSERT INTO articles_baremes (article_id, bareme_id) VALUES ({atelier}, 902);",
        eur(12.0)
    ))
    .unwrap();
    let sel = Selection { article_ids: vec![atelier], ..Default::default() };
    let a = operations_prix::apercu(&conn, &operation(sel, Cibles { baremes: true, ..Default::default() }, pourcent("10", Arrondi::Euro))).unwrap();
    assert_eq!(changes(&a), [("MO-ATE · « Le cent »".to_string(), eur(12.0), eur(13.0))]);
}
