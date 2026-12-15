//! Tests de l'étape U4 : variantes d'une configuration, chiffrées à part et jamais comptées
//! dans le prix retenu.

use rusqlite::Connection;
use serde_json::{json, Value};

use super::etat::{SaisieConfiguration, VarianteSaisie};
use super::exemple::{self, Exemple};
use super::variantes::{d_une_reponse, VarianteEtat, VARIANTES_MAX};
use super::{evaluer, DemandeConfiguration, EtatConfiguration};
use crate::catalogue::remises::RemiseClient;
use crate::db::ouvrir_en_memoire;

fn fenetre() -> (Connection, i64) {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let bilan = exemple::installer_exemple(&mut conn, Exemple::Fenetre).unwrap();
    (conn, bilan.article_id)
}

fn eur(e: f64) -> i64 {
    (e * 10_000.0).round() as i64
}

/// Fenêtre 1 200 × 1 450 mm (870 € HT, 28 jours) et ses variantes.
fn demande(article_id: i64, variantes: Vec<VarianteSaisie>) -> DemandeConfiguration {
    let mut saisie: SaisieConfiguration = serde_json::from_value(json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } })).unwrap();
    saisie.variantes = variantes;
    DemandeConfiguration { article_id, saisie, ..Default::default() }
}

fn essai(conn: &Connection, article_id: i64, variantes: Vec<VarianteSaisie>) -> EtatConfiguration {
    evaluer(conn, &demande(article_id, variantes)).unwrap()
}

fn plusieurs(nom: &str, reponses: Value) -> VarianteSaisie {
    serde_json::from_value(json!({ "nom": nom, "reponses": reponses })).unwrap()
}

fn variante<'a>(e: &'a EtatConfiguration, nom: &str) -> &'a VarianteEtat {
    e.variantes.iter().find(|v| v.nom == nom).unwrap_or_else(|| panic!("variante {nom} absente : {:?}", e.variantes))
}

#[test]
fn variantes_chiffrees_a_part() {
    let (conn, fen) = fenetre();
    let e = essai(
        &conn,
        fen,
        vec![
            d_une_reponse(" Triple vitrage ", "vitrage", json!("tv")),
            plusieurs("Finition premium", json!({ "poignee": "cle", "couleur_ext": "ral7016" })),
            d_une_reponse("Soufflet à droite", "vantaux[2].ouverture", json!("soufflet")),
            plusieurs("Plus étroite", json!({ "largeur": 1000 })),
        ],
    );
    // La configuration retenue ne bouge pas.
    assert_eq!((e.prix.prix_unitaire, e.delai_jours, e.complet), (eur(870.0), 28, true));
    assert!(e.prix.options.iter().all(|o| !o.libelle.contains("Triple")), "{:?}", e.prix.options);

    // Un changement : 95 € le m² × 1,74 m² ; nom nettoyé, changement lisible.
    let tv = variante(&e, "Triple vitrage");
    assert_eq!(tv.changements, ["Vitrage : Triple vitrage 4/12/4/12/4"]);
    assert_eq!((tv.prix_unitaire, tv.ecart_catalogue, tv.ecart_delai, tv.possible, tv.motif.as_deref()), (Some(eur(1035.3)), Some(eur(165.3)), 0, true, None));
    // Sans client : le prix proposé est le prix catalogue.
    assert_eq!((tv.prix_client, tv.ecart_client), (Some(eur(1035.3)), Some(eur(165.3))));

    // Plusieurs changements : poignée à clé (+15 €) et RAL (+65 €, une semaine de plus).
    let premium = variante(&e, "Finition premium");
    assert_eq!(premium.changements, ["Couleur extérieure : Gris anthracite RAL 7016", "Poignée : Poignée à clé"], "ordre de l'assistant");
    assert_eq!((premium.ecart_catalogue, premium.delai_jours, premium.ecart_delai), (Some(eur(80.0)), 35, 7));

    // Une question d'un sous-produit, nommée avec lui.
    let soufflet = variante(&e, "Soufflet à droite");
    assert_eq!(soufflet.changements, ["Vantail 2 · Ouverture : À soufflet"]);
    assert_eq!((soufflet.ecart_catalogue, soufflet.possible), (Some(eur(45.0)), true));

    // Un nombre, avec son unité ; une variante peut coûter moins cher.
    let etroite = variante(&e, "Plus étroite");
    assert_eq!(etroite.changements, ["Largeur : 1000 mm"]);
    assert!(etroite.possible && etroite.ecart_catalogue.is_some_and(|e| e <= 0), "{etroite:?}");

    // La copie de la ligne garde la saisie des variantes et leurs résultats.
    let c = &e.configuration;
    assert_eq!(c["saisie"]["variantes"][0], json!({ "nom": " Triple vitrage ", "reponses": { "vitrage": "tv" } }));
    assert_eq!((c["variantes"][0]["nom"].as_str(), c["variantes"][0]["ecartCatalogue"].as_i64()), (Some("Triple vitrage"), Some(eur(165.3))));
    assert_eq!(c["variantes"].as_array().map(Vec::len), Some(4));
    assert_eq!(c["prixUnitaire"].as_i64(), Some(eur(870.0)), "la copie garde le prix retenu");

    // Sans variante : rien dans la saisie copiée.
    let sans = essai(&conn, fen, Vec::new());
    assert!(sans.variantes.is_empty() && sans.configuration["saisie"].get("variantes").is_none());
    assert_eq!(sans.configuration["variantes"], json!([]));
}

#[test]
fn variantes_impossibles_et_motifs() {
    let (conn, fen) = fenetre();
    let e = essai(
        &conn,
        fen,
        vec![
            // Deux vantaux sous 700 mm : la réponse serait remplacée par le moteur.
            plusieurs("Étroite à deux vantaux", json!({ "largeur": 600, "composition": "2v" })),
            // Hors des bornes : erreur de saisie, prix sur demande.
            plusieurs("Très large", json!({ "largeur": 3000 })),
            // Trois vantaux sous 1 200 mm : blocage d'une règle.
            plusieurs("Trois vantaux", json!({ "largeur": 1100, "composition": "3v" })),
            plusieurs("Inconnue", json!({ "teinte": "rouge" })),
            plusieurs("Hors du modèle", json!({ "volets[1].lame": "alu" })),
        ],
    );
    assert!(e.complet, "la configuration retenue reste complète");
    let motif = |nom: &str| {
        let v = variante(&e, nom);
        assert!(!v.possible, "{v:?}");
        v.motif.clone().unwrap()
    };
    assert_eq!(motif("Étroite à deux vantaux"), "« Deux vantaux » n'est pas possible pour « Nombre de vantaux » avec ces choix.");
    assert_eq!(motif("Très large"), "Largeur : Au plus 2400 mm.");
    assert_eq!((variante(&e, "Très large").prix_client, variante(&e, "Très large").ecart_client), (None, None));
    assert_eq!(motif("Trois vantaux"), "Largeur insuffisante pour trois vantaux (1 200 mm minimum).");
    assert_eq!(motif("Inconnue"), "« teinte » n'est pas une question de ce modèle.");
    assert_eq!(motif("Hors du modèle"), "« volets[1].lame » n'existe pas dans cette configuration.");
    // Les changements dans l'ordre des questions de l'assistant.
    assert_eq!(variante(&e, "Étroite à deux vantaux").changements, ["Largeur : 600 mm", "Nombre de vantaux : Deux vantaux"]);

    // Seulement plus étroite : les deux vantaux deviennent un, la variante reste possible.
    let e = essai(&conn, fen, vec![plusieurs("Étroite", json!({ "largeur": 600 }))]);
    let etroite = variante(&e, "Étroite");
    assert!(etroite.possible && etroite.motif.is_none(), "{etroite:?}");
    assert_eq!(etroite.changements, ["Largeur : 600 mm"]);
}

#[test]
fn ecart_client_avec_remise_et_nombre_de_variantes() {
    let (mut conn, fen) = fenetre();
    // Client à −10 % sur les menuiseries extérieures : 870 € → 783 €.
    let client = crate::clients::repo_pour_tests::creer_particulier(&mut conn, "Durand");
    let famille: i64 = conn.query_row("SELECT id FROM familles_articles WHERE code = 'MENU_EXT'", [], |r| r.get(0)).unwrap();
    crate::clients::repo_pour_tests::definir_remises(&mut conn, client, vec![RemiseClient { famille_id: Some(famille), remise: 1000, ..Default::default() }]);
    let mut d = demande(fen, vec![d_une_reponse("Triple vitrage", "vitrage", json!("tv"))]);
    d.client_id = Some(client);
    let e = evaluer(&conn, &d).unwrap();
    assert_eq!(e.propose.as_ref().map(|p| p.propose.prix_net), Some(eur(783.0)));
    let tv = variante(&e, "Triple vitrage");
    // 1 035,30 € − 10 % = 931,77 € : 148,77 € de plus pour ce client.
    assert_eq!((tv.prix_client, tv.ecart_client, tv.ecart_catalogue), (Some(eur(931.77)), Some(eur(148.77)), Some(eur(165.3))));

    // Au plus cinq variantes chiffrées ; la saisie les garde toutes.
    let six: Vec<VarianteSaisie> = (1..=VARIANTES_MAX + 1).map(|i| d_une_reponse(&format!("V{i}"), "largeur", json!(800 + i * 100))).collect();
    let e = essai(&conn, fen, six);
    assert_eq!(e.variantes.len(), VARIANTES_MAX);
    assert_eq!(e.configuration["saisie"]["variantes"].as_array().map(Vec::len), Some(VARIANTES_MAX + 1));
}
