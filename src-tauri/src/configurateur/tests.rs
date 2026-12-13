//! Tests du configurateur (étape C6) : l'exemple « Fenêtre bois sur mesure » de bout en bout,
//! puis un modèle construit pour le test (table) pour les cas du moteur.

use rusqlite::Connection;
use serde_json::{json, Value};

use super::etat::SaisieConfiguration;
use super::{evaluer, exemple, lister, DemandeConfiguration, EtatConfiguration, QuestionEtat};
use crate::catalogue::model::SaisieArticle;
use crate::catalogue::regles::{self, ActionPrix, RegleDePrix};
use crate::catalogue::remises::RemiseClient;
use crate::catalogue::{repo, ModePrix, Nature};
use crate::db::ouvrir_en_memoire;

fn fenetre() -> (Connection, i64) {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let bilan = exemple::installer(&mut conn).unwrap();
    assert_eq!((bilan.articles_crees, bilan.questions, bilan.modeles), (3, 14, 2), "poignées et fenêtre créées, MO-POSE repris");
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

fn erreur<'a>(e: &'a EtatConfiguration, chemin: &str) -> Option<&'a str> {
    e.erreurs.iter().find(|x| x.chemin == chemin).map(|x| x.message.as_str())
}

/// 1/10 000 € depuis des euros.
fn eur(e: f64) -> i64 {
    (e * 10_000.0).round() as i64
}

#[test]
fn fenetre_bois_de_l_exemple() {
    let (mut conn, fen) = fenetre();
    let depart = std::time::Instant::now();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }));
    let duree = depart.elapsed();
    assert!(duree.as_millis() < 1500, "évaluation trop lente : {duree:?}");
    // Étapes et emplacement rangés par ordre ; l'imposte cachée n'est pas demandée.
    let codes: Vec<&str> = e.etapes.iter().map(|x| x.code.as_str()).collect();
    assert_eq!(codes, ["bois", "dimensions", "composition", "vantaux", "vitrage", "couleurs", "quincaillerie", "pose"]);
    assert!(e.etapes[2].questions.iter().all(|q| q.code != "hauteur_imposte"));
    assert_eq!(e.etapes[3].emplacement.as_ref().unwrap().instances.iter().map(|i| i.libelle.as_str()).collect::<Vec<_>>(), ["Vantail 1", "Vantail 2"]);
    // Prix : grille 750 € (≤ 1 200 × ≤ 1 800) + deux vantaux 120 € ; coût par formule.
    assert_eq!((e.prix.base, e.prix.prix_unitaire, e.prix.cout_unitaire), (Some(eur(750.0)), eur(870.0), eur(515.4)));
    assert_eq!(e.prix.options.iter().map(|o| (o.libelle.as_str(), o.montant)).collect::<Vec<_>>(), [("Nombre de vantaux : Deux vantaux (au lieu de Un vantail)", eur(120.0))]);
    assert!(e.complet && e.erreurs.is_empty() && e.blocages.is_empty() && e.anomalies.is_empty(), "{:?} {:?} {:?}", e.erreurs, e.blocages, e.anomalies);
    assert_eq!(e.delai_jours, 28);
    assert_eq!(e.texte, "Fenêtre bois Chêne Deux vantaux, 1200 × 1450 mm");
    assert!(e.description.contains(&"Largeur : 1200 mm".to_string()) && e.description.contains(&"Vantail 2 : Oscillo-battant, paumelles à gauche".to_string()), "{:?}", e.description);
    assert_eq!(e.nomenclature.iter().map(|l| (l.code.as_str(), l.quantite)).collect::<Vec<_>>(), [("FEN-BOIS-SM", 1000), ("POI-FEN-STD", 1000)]);
    // Dessin : deux vantaux de 600 mm, teinte du chêne.
    let d = e.dessin.as_ref().unwrap();
    assert_eq!((d.largeur, d.hauteur, d.vantaux.len(), d.vantaux[1].largeur, d.couleur_interieure.as_str()), (1200.0, 1450.0, 2, 600.0, "#b5814a"));
    assert_eq!((d.vantaux[0].ouverture.as_str(), d.vantaux[1].chemin.as_deref(), d.imposte.is_none()), ("oscillo_g", Some("vantaux[2]"), true));
    // Vignettes : série, plus-values face à la série, visuels.
    let poignee = question(&e, "poignee");
    let cle = poignee.reponses.iter().find(|r| r.code == "cle").unwrap();
    assert_eq!((cle.surcout, poignee.reponses[0].de_serie), (Some(eur(15.0)), true));
    let essence = question(&e, "essence");
    assert_eq!(essence.reponses.iter().map(|r| r.surcout).collect::<Vec<_>>(), [Some(0), Some(eur(-90.0)), Some(eur(50.0))]);
    assert!(matches!(&essence.reponses[0].visuel, Some(super::dessin::Visuel::Couleur { couleur }) if couleur == "#b5814a"));
    let tv = question(&e, "vitrage").reponses.iter().find(|r| r.code == "tv").unwrap();
    assert_eq!(tv.surcout, Some(eur(165.3)), "95 € le m² × 1,74 m²");
    assert!(matches!(&question(&e, "vantaux[1].ouverture").reponses[4].visuel, Some(super::dessin::Visuel::Ouverture { ouverture }) if ouverture == "soufflet"));
    assert!(matches!(&question(&e, "composition").reponses[2].visuel, Some(super::dessin::Visuel::Vantaux { nombre: 3 })));
    // Copie pour la ligne de devis (étape C7a) : de quoi la relire et la rouvrir sans le modèle.
    let c = &e.configuration;
    assert_eq!((c["version"].as_i64(), c["modele"]["code"].as_str(), c["prixUnitaire"].as_i64()), (Some(1), Some("FEN-BOIS"), Some(eur(870.0))));
    assert_eq!((c["article"]["id"].as_i64(), c["article"]["unite"].as_str(), c["coutUnitaire"].as_i64()), (Some(fen), Some("u"), Some(eur(515.4))));
    assert_eq!(c["saisie"], json!({ "reponses": { "largeur": 1200, "hauteur": 1450 }, "sousProduits": {} }), "saisie brute, pas les valeurs par défaut");
    assert_eq!(c["sousProduits"][0]["instances"].as_array().unwrap().len(), 2);
    assert_eq!(c["sousProduits"][0]["instances"][1]["sousProduits"], json!([]), "sous-produits à toute profondeur");
    assert_eq!((c["texte"].as_str(), c["delaiJours"].as_i64(), c["dessin"]["largeur"].as_f64()), (Some(e.texte.as_str()), Some(28), Some(1200.0)));
    assert_eq!((c["ajouts"].as_array().map(Vec::len), c["eco"].as_array().map(Vec::len), c["ecoContribution"].as_i64()), (Some(0), Some(0), Some(0)));
    assert_eq!(c["nomenclature"].as_array().unwrap().len(), 2);

    // Options : triple vitrage au m², poignée à clé (+15 €), RAL (délai), ouvertures des vantaux.
    let e = essai(
        &conn,
        fen,
        json!({
            "reponses": { "largeur": 1200, "hauteur": 1450, "vitrage": "tv", "poignee": "cle", "couleur_ext": "ral7016" },
            "sousProduits": { "vantaux": [ { "reponses": { "ouverture": "fixe" } }, { "reponses": { "ouverture": "soufflet" } } ] }
        }),
    );
    assert_eq!(e.prix.prix_unitaire, eur(870.0 + 165.3 + 15.0 + 65.0 - 30.0 + 45.0));
    assert!(e.prix.options.iter().any(|o| o.libelle == "Vantail 1 - Ouverture : Fixe (au lieu de Oscillo-battant, paumelles à gauche)" && o.montant == eur(-30.0)), "{:?}", e.prix.options);
    assert_eq!(e.delai_jours, 35, "RAL : une semaine de plus");
    let d = e.dessin.as_ref().unwrap();
    assert_eq!((d.couleur_exterieure.as_str(), d.couleur_interieure.as_str(), d.poignee.as_str()), ("#383e42", "#b5814a", "cle"));
    assert_eq!(d.vantaux.iter().map(|v| v.ouverture.as_str()).collect::<Vec<_>>(), ["fixe", "soufflet"]);
    assert!(e.nomenclature.iter().any(|l| l.code == "POI-FEN-CLE") && !e.nomenclature.iter().any(|l| l.code == "POI-FEN-STD"));
    // Moins de vantaux : les réponses du premier restent.
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "composition": "1v" }, "sousProduits": { "vantaux": [ { "reponses": { "ouverture": "fixe" } } ] } }));
    assert_eq!((e.dessin.as_ref().unwrap().vantaux.len(), question(&e, "vantaux[1].ouverture").valeur.as_str()), (1, Some("fixe")));

    // Saisies refusées : borne, pas ; hors grille → sur demande.
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 3000, "hauteur": 1450.5 } }));
    assert_eq!((erreur(&e, "largeur"), erreur(&e, "hauteur")), (Some("Au plus 2400 mm."), Some("Par pas de 1 mm.")));
    assert!(!e.complet && e.prix.sur_demande && e.propose.is_none());
    assert_eq!(e.etapes.iter().find(|x| x.code == "dimensions").map(|x| x.complete), Some(false));
    // Trois vantaux sous 1 200 mm : bloqué ; deux vantaux sous 700 mm : grisé, un vantail repris.
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1100, "hauteur": 1450, "composition": "3v" } }));
    assert_eq!(e.blocages, ["Largeur insuffisante pour trois vantaux (1 200 mm minimum)."]);
    assert!(!e.complet);
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 600, "hauteur": 1450, "composition": "2v" } }));
    assert_eq!(question(&e, "composition").valeur.as_str(), Some("1v"));
    assert!(!question(&e, "composition").reponses[1].disponible);
    assert_eq!(e.notices, ["« Deux vantaux » n'est plus possible pour « Nombre de vantaux » avec ces choix."]);
    // Imposte : sa hauteur est demandée et dessinée.
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "imposte": "soufflet" } }));
    assert_eq!(question(&e, "hauteur_imposte").valeur.as_f64(), Some(400.0));
    assert_eq!(e.dessin.as_ref().unwrap().imposte.as_ref().map(|z| (z.hauteur, z.ouverture.as_str())), Some((400.0, "soufflet")));
    // Sécurité renforcée : la poignée à clé est imposée par une règle.
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "securite": "renforcee", "poignee": "standard" } }));
    let p = question(&e, "poignee");
    assert_eq!((p.valeur.as_str(), p.fixee_par.as_deref()), (Some("cle"), Some("Sécurité renforcée : poignée à clé")));
    assert_eq!(e.prix.prix_unitaire, eur(870.0 + 85.0 + 15.0));
    // Pose : heures selon la surface ; au-delà de 2,5 m², un avertissement.
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 2000, "hauteur": 1500, "pose": true } }));
    let pose = e.nomenclature.iter().find(|l| l.code == "MO-POSE").unwrap();
    assert_eq!((pose.quantite, pose.unite.as_str()), (6000, "h"), "ceil(3 m² × 1,5 + 1)");
    // La pose n'est plus dans le prix du produit (étape C7a) : une sous-ligne au prix du client.
    assert_eq!(e.prix.prix_unitaire, eur(1190.0 + 120.0));
    assert_eq!(
        e.prix.ajouts.iter().map(|a| (a.code.as_str(), a.quantite, a.prix_unitaire, a.regles.len())).collect::<Vec<_>>(),
        [("MO-POSE", 6000, eur(55.0), 1)]
    );
    assert!(!e.prix.options.iter().any(|o| o.libelle.contains("Pose")), "{:?}", e.prix.options);
    assert_eq!(e.configuration["ajouts"][0]["quantite"].as_i64(), Some(6000));
    assert_eq!(e.avertissements, ["Au-delà de 2,5 m², prévoir deux poseurs."]);

    // Prix proposé : remise client sur la famille ; une règle de prix lit une réponse.
    let regle = RegleDePrix {
        id: None,
        nom: "Mélèze : −5 %".into(),
        priorite: 0,
        actif: true,
        condition: Some("essence = 'meleze'".into()),
        action: ActionPrix::RemisePourcent,
        expression: Some("5".into()),
        bareme_id: None,
    };
    regles::enregistrer(&mut conn, regle).unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "essence": "meleze" } }));
    let p = &e.propose.as_ref().unwrap().propose;
    assert_eq!((p.prix_unitaire, p.remise, p.origine), (eur(920.0), 500, crate::catalogue::prix::OriginePrix::Regle));
    let client = crate::clients::repo_pour_tests::creer_particulier(&mut conn, "Durand");
    let famille: i64 = conn.query_row("SELECT id FROM familles_articles WHERE code = 'MENU_EXT'", [], |r| r.get(0)).unwrap();
    crate::clients::repo_pour_tests::definir_remises(&mut conn, client, vec![RemiseClient { famille_id: Some(famille), remise: 1000, ..Default::default() }]);
    let e = evaluer(&conn, &DemandeConfiguration { client_id: Some(client), ..demande(fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } })) }).unwrap();
    let p = &e.propose.as_ref().unwrap().propose;
    assert_eq!((p.prix_net, p.origine), (eur(783.0), crate::catalogue::prix::OriginePrix::RemiseClient));

    // « Tarifs et promotions » : la grille de dimensions n'est pas un prix pour tous.
    assert!(!crate::catalogue::prix::lister(&conn, None, false).unwrap().iter().any(|p| p.article_id == fen));
    // Liste des produits configurables ; second exemple refusé ; sans ses réponses, refusé sur une ligne.
    let liste = lister(&conn).unwrap();
    assert_eq!(liste.iter().map(|p| (p.code.as_str(), p.modele_code.as_str(), p.etapes)).collect::<Vec<_>>(), [("FEN-BOIS-SM", "FEN-BOIS", 7)]);
    assert!(exemple::installer(&mut conn).unwrap_err().to_string().contains("déjà installé"));
    let refus = crate::ventes::prix::preparer_lignes(&conn, &Default::default(), &[crate::ventes::model::DemandeLigne { article_id: fen, quantite: None, configuration: None }]);
    assert!(refus.unwrap_err().to_string().contains("se configure"));
    // Un article qui n'est pas configurable est refusé.
    let simple: i64 = conn.query_row("SELECT id FROM articles WHERE code = 'MO-POSE'", [], |r| r.get(0)).unwrap();
    assert!(evaluer(&conn, &demande(simple, json!({}))).unwrap_err().to_string().contains("n'est pas un article configurable"));
}

/// Modèle « TABLE » construit pour le test : composants à formules, variables, choix
/// multiple, sous-produits avec article, règles.
fn table(conn: &mut Connection) -> i64 {
    let u: i64 = conn.query_row("SELECT id FROM unites WHERE code = 'u'", [], |r| r.get(0)).unwrap();
    let t20: i64 = conn.query_row("SELECT id FROM taux_tva WHERE taux = 2000", [], |r| r.get(0)).unwrap();
    let simple = |conn: &mut Connection, code: &str, achat: f64, vente: f64| {
        repo::creer(
            conn,
            SaisieArticle {
                code: Some(code.into()),
                designation: Some(format!("Article {code}")),
                unite_id: Some(u),
                taux_tva_id: Some(t20),
                prix_achat: Some(eur(achat)),
                mode_prix: Some(ModePrix::Fixe),
                prix_vente: Some(eur(vente)),
                ..Default::default()
            },
        )
        .unwrap()
        .id
    };
    let plateau = simple(conn, "PLA-M", 60.0, 100.0);
    let pied = simple(conn, "PIED", 10.0, 20.0);
    let vernis = simple(conn, "VERNIS", 15.0, 30.0);
    let tiroir = simple(conn, "TIR", 12.0, 25.0);
    let ouvrage = repo::creer(
        conn,
        SaisieArticle {
            code: Some("TAB-CONF".into()),
            designation: Some("Table sur mesure".into()),
            nature: Nature::Ouvrage,
            mode_prix: Some(ModePrix::Composants),
            unite_id: Some(u),
            taux_tva_id: Some(t20),
            composants: [(plateau, 1000), (pied, 4000), (vernis, 1000)]
                .into_iter()
                .map(|(a, q)| crate::catalogue::model::SaisieComposant { article_id: Some(a), quantite: Some(q), perte: 0 })
                .collect(),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let che: i64 = conn.query_row("SELECT id FROM articles WHERE code = 'CHE-PLA-27'", [], |r| r.get(0)).unwrap();
    conn.execute(
        "INSERT INTO modeles_configuration (id, catalogue_id, code, nom, texte_devis) VALUES (60, 1, 'TABLE', 'Table', ?1)",
        ["Table {longueur} mm ({bois.essence}), {count(tiroirs)} tiroir(s) {tiroirs[1].poignee_t}, épaisseur {epaisseur}"],
    )
    .unwrap();
    conn.execute_batch(&format!(
        "UPDATE articles_composants SET expression_quantite = 'longueur / 1000' WHERE ouvrage_id = {ouvrage} AND article_id = {plateau};
         UPDATE articles_composants SET facultatif = 1 WHERE ouvrage_id = {ouvrage} AND article_id = {pied};
         UPDATE articles_composants SET inclure_si = 'finition = ''vernis''' WHERE ouvrage_id = {ouvrage} AND article_id = {vernis};
         INSERT INTO variables (id, catalogue_id, code, type, valeur_defaut) VALUES (901, 1, 'epaisseur', 'nombre', '20');
         INSERT INTO variables (id, catalogue_id, code, type, expression) VALUES (902, 1, 'surface', 'nombre', 'longueur * 0.8 / 1000');
         INSERT INTO articles_variables (article_id, variable_id, valeur) VALUES ({ouvrage}, 901, '25');
         INSERT INTO questions (id, catalogue_id, code, type, libelle, valeur_min, valeur_max, pas, valeur_defaut, unite_id, obligatoire)
              VALUES (801, 1, 'longueur', 'nombre', 'Longueur', 600, 3000, 10, '1200', (SELECT id FROM unites WHERE code = 'mm'), 1);
         INSERT INTO questions (id, catalogue_id, code, type, libelle) VALUES (802, 1, 'finition', 'choix_unique', 'Finition');
         INSERT INTO questions_reponses (id, question_id, code, libelle, par_defaut, ordre) VALUES (8021, 802, 'brut', 'Brut', 1, 0), (8022, 802, 'vernis', 'Vernis', 0, 1);
         INSERT INTO questions_reponses_variables (reponse_id, variable_id, valeur) VALUES (8022, 901, '30');
         INSERT INTO questions_reponses_variables (reponse_id, article_id, variable_id, valeur) VALUES (8022, {ouvrage}, 901, '35');
         INSERT INTO questions (id, catalogue_id, code, type, libelle) VALUES (803, 1, 'fixation', 'choix_unique', 'Fixation');
         INSERT INTO questions_reponses (id, question_id, code, libelle, par_defaut, ordre) VALUES (8031, 803, 'pieds', 'Sur pieds', 1, 0), (8032, 803, 'murale', 'Murale', 0, 1);
         INSERT INTO baremes (id, catalogue_id, code, nom, prix_base) VALUES (701, 1, 'BT1', 'Tiroir', 400000), (702, 1, 'BT2', 'Rangement', 600000), (703, 1, 'BT3', 'Rangement (table)', 450000);
         INSERT INTO questions (id, catalogue_id, code, type, libelle, choix_max) VALUES (804, 1, 'options', 'choix_multiple', 'Options', 1);
         INSERT INTO questions_reponses (id, question_id, code, libelle, ordre, bareme_id) VALUES (8041, 804, 'tiroir', 'Tiroir', 0, 701), (8042, 804, 'rangement', 'Rangement', 1, 702);
         INSERT INTO articles_questions_reponses (article_id, question_id, reponse_id, bareme_id) VALUES ({ouvrage}, 804, 8042, 703);
         INSERT INTO questions (id, catalogue_id, code, type, libelle, obligatoire_si) VALUES (805, 1, 'note', 'texte', 'Note', 'finition = ''vernis''');
         INSERT INTO questions (id, catalogue_id, code, type, libelle) VALUES (806, 1, 'cache', 'texte', 'Cache');
         INSERT INTO questions (id, catalogue_id, code, type, libelle) VALUES (807, 1, 'bois', 'choix_unique', 'Bois');
         INSERT INTO questions_reponses (id, question_id, code, libelle, par_defaut, ordre, article_id) VALUES (8071, 807, 'chene', 'Chêne', 1, 0, {che});
         INSERT INTO articles_questions_reponses (article_id, question_id, reponse_id, de_serie) VALUES ({ouvrage}, 807, 8071, 1);
         INSERT INTO questions (id, catalogue_id, code, type, libelle) VALUES (811, 1, 'poignee_t', 'choix_unique', 'Poignée du tiroir');
         INSERT INTO questions_reponses (question_id, code, libelle, par_defaut, ordre) VALUES (811, 'bouton', 'Bouton', 1, 0), (811, 'barre', 'Barre', 0, 1);
         INSERT INTO questions (id, catalogue_id, code, type, libelle, visible_si) VALUES (812, 1, 'vernis_tiroir', 'booleen', 'Tiroir verni', 'parent.finition = ''vernis''');
         INSERT INTO modeles_configuration (id, catalogue_id, code, nom, texte_devis) VALUES (61, 1, 'TIROIR', 'Tiroir', NULL);
         INSERT INTO modeles_etapes (id, modele_id, code, libelle, ordre) VALUES (611, 61, 'tiroir', 'Tiroir', 10);
         INSERT INTO modeles_etapes_questions (modele_id, etape_id, question_id, ordre) VALUES (61, 611, 811, 0), (61, 611, 812, 1);
         INSERT INTO modeles_etapes (id, modele_id, code, libelle, ordre) VALUES (601, 60, 'principal', 'Principal', 10), (602, 60, 'vide', 'Vide', 20);
         INSERT INTO modeles_etapes_questions (modele_id, etape_id, question_id, ordre) VALUES
              (60, 601, 801, 0), (60, 601, 802, 1), (60, 601, 803, 2), (60, 601, 804, 3), (60, 601, 805, 4), (60, 601, 806, 5), (60, 601, 807, 6);
         INSERT INTO modeles_sous_produits (modele_id, code, libelle, modele_enfant_id, article_id, nombre_min, nombre_max, expression_nombre, ordre)
              VALUES (60, 'tiroirs', 'Tiroirs', 61, {tiroir}, 0, 4, 'if(''tiroir'' IN options, 2, 0)', 15);
         INSERT INTO regles (catalogue_id, nom, evenement, condition, action, cible, expression, modele_configuration_id)
              VALUES (1, 'Murale : sans pieds', 'configuration', 'fixation = ''murale''', 'retirer_article', 'PIED', NULL, 60),
                     (1, 'Murale : rien à cacher', 'configuration', 'fixation = ''murale''', 'visibilite', 'cache', 'false', 60);
         UPDATE articles SET modele_configuration_id = 60 WHERE id = {ouvrage};"
    ))
    .unwrap();
    ouvrage
}

#[test]
fn moteur_sur_un_modele_construit() {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let tab = table(&mut conn);
    // Par défaut : 1 200 mm brut sur pieds → plateau 1,2 × 100 + 4 pieds × 20 ; vernis exclu.
    let e = essai(&conn, tab, json!({}));
    assert_eq!((e.prix.base, e.prix.prix_unitaire, e.prix.cout_unitaire), (Some(eur(200.0)), eur(200.0), eur(112.0)));
    // Le chêne, réponse de série, est dans la nomenclature sans changer le coût.
    assert_eq!(e.nomenclature.iter().map(|l| (l.code.as_str(), l.quantite)).collect::<Vec<_>>(), [("PLA-M", 1200), ("PIED", 4000), ("CHE-PLA-27", 1000)]);
    assert_eq!(e.texte, "Table 1200 mm (chene), 0 tiroir(s) , épaisseur 25", "propriété de l'article choisi ; variable de l'article");
    assert!(e.etapes.iter().all(|x| x.code != "vide"), "étape sans question visible : pas affichée");
    assert!(e.etapes[0].questions.iter().any(|q| q.code == "cache"));

    // Vernis, 1 500 mm, deux tiroirs (dont la question lit parent.finition) ; variable de la réponse pour l'article.
    let saisie = json!({
        "reponses": { "longueur": 1500, "finition": "vernis", "options": ["tiroir"], "note": "Coins arrondis" },
        "sousProduits": { "tiroirs": [ {}, { "reponses": { "poignee_t": "barre" } } ] }
    });
    let e = essai(&conn, tab, saisie);
    assert_eq!(e.prix.base, Some(eur(150.0 + 80.0 + 30.0)), "plateau 1,5 m, pieds, vernis");
    assert_eq!(e.prix.prix_unitaire, eur(260.0 + 40.0 + 2.0 * 25.0));
    assert_eq!(e.prix.options.iter().map(|o| o.libelle.as_str()).collect::<Vec<_>>(), ["Options : Tiroir", "Tiroir 1", "Tiroir 2"]);
    assert_eq!(e.texte, "Table 1500 mm (chene), 2 tiroir(s) bouton, épaisseur 35");
    assert_eq!(question(&e, "tiroirs[2].poignee_t").valeur.as_str(), Some("barre"));
    assert_eq!(question(&e, "tiroirs[1].vernis_tiroir").libelle, "Tiroir verni");
    assert!(e.nomenclature.iter().any(|l| l.code == "TIR" && l.origine == "Tiroir 2 · Article"), "{:?}", e.nomenclature);
    assert!(e.complet, "{:?}", e.erreurs);
    // Barème de la réponse propre à l'article ; choix au plus 1 ; pas de 10 ; note obligatoire si vernis.
    let e = essai(&conn, tab, json!({ "reponses": { "longueur": 1505, "finition": "vernis", "options": ["tiroir", "rangement"] } }));
    assert_eq!((erreur(&e, "longueur"), erreur(&e, "options"), erreur(&e, "note")), (Some("Par pas de 10 mm."), Some("Choisissez au plus 1 réponse."), Some("Réponse obligatoire.")));
    let rangement = question(&e, "options").reponses.iter().find(|r| r.code == "rangement").unwrap();
    assert_eq!(rangement.surcout, Some(eur(45.0)), "barème de la table, pas celui de la réponse");
    // Murale : les pieds (facultatifs) sont retirés, la question « cache » est masquée.
    let e = essai(&conn, tab, json!({ "reponses": { "fixation": "murale" } }));
    assert_eq!(e.prix.base, Some(eur(120.0)));
    assert!(e.etapes[0].questions.iter().all(|q| q.code != "cache"));
    assert_eq!(e.configuration["composantsRetires"], json!(["PIED"]));
    assert_eq!(question(&e, "longueur").valeur.as_f64(), Some(1200.0));

    // Règles qui se contredisent : signalées, sans boucle infinie.
    conn.execute_batch(
        "INSERT INTO regles (catalogue_id, nom, evenement, condition, action, cible, expression, modele_configuration_id) VALUES
             (1, 'A', 'configuration', 'finition = ''brut''', 'fixer_reponse', 'finition', '''vernis''', 60),
             (1, 'B', 'configuration', 'finition = ''vernis''', 'fixer_reponse', 'finition', '''brut''', 60);",
    )
    .unwrap();
    let e = essai(&conn, tab, json!({}));
    assert!(e.blocages.iter().any(|b| b.contains("se contredisent") && b.contains("Finition")), "{:?}", e.blocages);
    assert!(!e.complet);
    // Une formule fausse est signalée comme anomalie, pas comme une erreur fatale.
    conn.execute("DELETE FROM regles WHERE nom IN ('A', 'B')", []).unwrap();
    conn.execute("UPDATE questions SET visible_si = 'longueur + ''x'' > 1' WHERE code = 'note'", []).unwrap();
    let e = essai(&conn, tab, json!({}));
    assert!(e.anomalies.iter().any(|a| a.starts_with("« Note », condition d'affichage")), "{:?}", e.anomalies);
}

#[test]
fn modeles_en_boucle_refuses() {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let tab = table(&mut conn);
    conn.execute(
        "INSERT INTO modeles_sous_produits (modele_id, code, libelle, modele_enfant_id, nombre_min, nombre_max) VALUES (61, 'boucle', 'Boucle', 60, 0, 1)",
        [],
    )
    .unwrap();
    let refus = evaluer(&conn, &demande(tab, json!({}))).unwrap_err().to_string();
    assert!(refus.contains("Sous-produits en boucle : TABLE → TIROIR → TABLE"), "{refus}");
}
