//! Tests de non-régression du cinquième audit de l'assistant de chiffrage : sécurité (export,
//! sauvegarde), prix, robustesse, saisie et cohérence.

use rusqlite::Connection;
use serde_json::{json, Value};

use super::etat::SaisieConfiguration;
use super::exemple::{self, Exemple};
use super::modeles::{self, Element, SaisieEtape, SaisieModele, SaisieSousProduit};
use super::questions::{self, ModePrixReponse, PrixReponse, SaisieQuestion};
use super::{evaluer, DemandeConfiguration, EtatConfiguration};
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

fn poignee(reponse: &str) -> Value {
    json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "poignee": reponse } })
}

// --- Sécurité ----------------------------------------------------------------------------------

/// 2 : un texte qui commence comme une formule de tableur est neutralisé dans le CSV.
#[test]
fn csv_sans_formule() {
    // Relecture du sixième audit : sans apostrophe, Excel lisait « - Pose » comme une formule.
    for (t, attendu) in [
        ("=1+1", "'=1+1"),
        ("+33 6", "'+33 6"),
        ("-2", "'-2"),
        ("- Pose comprise", "'- Pose comprise"),
        ("-1+cmd|' /C calc'!A0", "'-1+cmd|' /C calc'!A0"),
        ("@SUM(A1)", "'@SUM(A1)"),
        ("Fenêtre", "Fenêtre"),
    ] {
        assert_eq!(crate::export::sans_formule(t), attendu);
    }
}

/// 3 : restaurer une sauvegarde venue d'ailleurs garde le dossier des sauvegardes de ce poste.
#[test]
fn restauration_garde_le_dossier_des_sauvegardes() {
    use crate::commun::preferences;
    use crate::sauvegarde::{restaurer_depuis, sauvegarder_vers};
    let dossier = std::env::temp_dir().join(format!("anvaya-audit5-{}", std::process::id()));
    std::fs::create_dir_all(&dossier).unwrap();
    let autre = ouvrir_en_memoire();
    preferences::ecrire(&autre, "sauvegarde.dossier", &json!("\\\\serveur\\partage")).unwrap();
    let fichier = dossier.join("recue.sqlite");
    sauvegarder_vers(&autre, &fichier).unwrap();

    let mut conn = ouvrir_en_memoire();
    preferences::ecrire(&conn, "sauvegarde.dossier", &json!("D:/Mien")).unwrap();
    restaurer_depuis(&mut conn, &fichier, &dossier).unwrap();
    assert_eq!(preferences::lire(&conn, "sauvegarde.dossier").unwrap(), Some(json!("D:/Mien")));

    // Sans choix sur ce poste : la préférence venue d'ailleurs ne reste pas.
    let mut neuf = ouvrir_en_memoire();
    restaurer_depuis(&mut neuf, &fichier, &dossier).unwrap();
    assert_eq!(preferences::lire(&neuf, "sauvegarde.dossier").unwrap(), None);
    let _ = std::fs::remove_dir_all(&dossier);
}

// --- Prix --------------------------------------------------------------------------------------

/// 4 : une remise d'achat (fournisseur) n'est pas une remise client sur un produit configuré.
#[test]
fn remise_d_achat_pas_une_promotion() {
    let (conn, fen, _) = fenetre();
    let avant = essai(&conn, fen, poignee("standard")).propose.map(|p| p.propose.prix_net);
    conn.execute_batch(&format!(
        "INSERT INTO baremes (id, catalogue_id, code, nom, sorte, type, remise) VALUES (9901, 1, 'ACHAT', 'Remise fournisseur', 'achat', 'public', 3000);
         INSERT INTO articles_baremes (article_id, bareme_id) VALUES ({fen}, 9901);"
    ))
    .unwrap();
    let apres = essai(&conn, fen, poignee("standard")).propose.map(|p| p.propose.prix_net);
    assert_eq!(apres, avant);
}

/// 5 : une réponse au prix de son article vendu par coefficient part du coût lu dans la
/// configuration (barème d'achat sur les dimensions).
#[test]
fn reponse_par_coefficient_sur_le_cout_de_la_configuration() {
    let (conn, fen, _) = fenetre();
    conn.execute_batch(
        "UPDATE questions_reponses SET bareme_id = NULL, prix_article = 1
           WHERE code = 'cle' AND question_id = (SELECT id FROM questions WHERE code = 'poignee');
         UPDATE articles SET mode_prix = 'coefficient', coefficient = 2000, prix_achat = 100000 WHERE code = 'POI-FEN-CLE';
         INSERT INTO grilles_prix (id, catalogue_id, code, nom) VALUES (9950, 1, 'ACH-POI', 'Achat poignée');
         INSERT INTO grilles_prix_lignes (id, grille_id, prix_base) VALUES (9951, 9950, 200000);
         INSERT INTO grilles_prix_conditions (ligne_id, operande, operateur, valeur) VALUES (9951, 'largeur', 'sup', '1000');
         INSERT INTO baremes (id, catalogue_id, code, nom, sorte, grille_id) VALUES (9952, 1, 'ACH-POI', 'Achat poignée', 'achat', 9950);
         INSERT INTO articles_baremes (article_id, bareme_id) SELECT id, 9952 FROM articles WHERE code = 'POI-FEN-CLE';",
    )
    .unwrap();
    let cle = essai(&conn, fen, poignee("cle")).prix.prix_unitaire;
    let standard = essai(&conn, fen, poignee("standard")).prix.prix_unitaire;
    // 20 € d'achat à cette largeur × 2, moins la poignée de série à 12 €.
    assert_eq!(cle - standard, eur(28.0));
}

/// 7 : une question lue par la formule de prix d'une réponse ne se retire pas du modèle.
#[test]
fn question_lue_par_le_prix_d_une_reponse() {
    let (mut conn, _, modele) = fenetre();
    conn.execute_batch(
        "INSERT INTO grilles_prix (id, catalogue_id, code, nom) VALUES (9960, 1, 'G-SEC', 'Sécurité');
         INSERT INTO grilles_prix_lignes (id, grille_id, formule) VALUES (9961, 9960, 'if(croisillons = ''quatre'', 90, 85)');
         INSERT INTO baremes (id, catalogue_id, code, nom, sorte, grille_id) VALUES (9962, 1, 'B-SEC', 'Sécurité', 'vente', 9960);
         UPDATE questions_reponses SET bareme_id = 9962
           WHERE code = 'renforcee' AND question_id = (SELECT id FROM questions WHERE code = 'securite');",
    )
    .unwrap();
    let croisillons: i64 = conn.query_row("SELECT id FROM questions WHERE code = 'croisillons'", [], |r| r.get(0)).unwrap();
    let mut m = modeles::lire(&conn, modele).unwrap().modele;
    for e in &mut m.elements {
        if let Element::Etape(etape) = e {
            etape.questions.retain(|q| *q != croisillons);
        }
    }
    let (_, message) = champ(modeles::enregistrer(&mut conn, m));
    assert!(message.contains("croisillons") && message.contains("la réponse"), "{message}");
}

/// 8 : une réponse avec un prix propre, non proposée dans une liste limitée, est refusée.
#[test]
fn reponse_avec_prix_non_proposee() {
    let (mut conn, fen, _) = fenetre();
    let mut r = super::reglages::lire(&conn, fen).unwrap();
    let q = r.questions.iter_mut().find(|q| q.code == "poignee").expect("poignee");
    q.liste = true;
    for x in &mut q.reponses {
        x.proposee = true;
    }
    let k = q.reponses.iter().position(|x| x.code == "cle").expect("cle");
    q.reponses[k].proposee = false;
    q.reponses[k].de_serie = false;
    q.reponses[k].prix = PrixReponse { mode: ModePrixReponse::Fixe, prix: Some(eur(30.0)), formule: None };
    let (c, m) = champ(super::reglages::enregistrer(&mut conn, fen, r));
    assert!(c.ends_with(".proposee") && m.contains("proposez-la"), "{c} : {m}");
}

/// 9 (sixième audit) : l'article d'une réponse retiré par une règle quitte la nomenclature et
/// le coût ; le prix suit les réponses, comme les vignettes l'annoncent.
#[test]
fn article_de_reponse_retire_non_facture() {
    let (conn, fen, modele) = fenetre();
    let avec = essai(&conn, fen, poignee("cle"));
    let cout_cle: i64 = conn.query_row("SELECT coalesce(prix_achat, 0) FROM articles WHERE code = 'POI-FEN-CLE'", [], |r| r.get(0)).unwrap();
    conn.execute(
        "INSERT INTO regles (catalogue_id, nom, evenement, condition, action, cible, modele_configuration_id)
         VALUES (1, 'Poignée fournie', 'configuration', NULL, 'retirer_article', 'POI-FEN-CLE', ?1)",
        [modele],
    )
    .unwrap();
    let sans = essai(&conn, fen, poignee("cle"));
    assert_eq!(avec.prix.prix_unitaire, sans.prix.prix_unitaire);
    assert_eq!(avec.prix.cout_unitaire - sans.prix.cout_unitaire, cout_cle);
    assert!(!sans.nomenclature.iter().any(|l| l.code == "POI-FEN-CLE"));
}

/// 9 (relecture) : une réponse de série remplacée garde sa valeur même si une règle retire son
/// article : elle est toujours déduite.
#[test]
fn reponse_de_serie_retiree_toujours_deduite() {
    let (conn, fen, modele) = fenetre();
    let avant = essai(&conn, fen, poignee("cle")).prix.prix_unitaire;
    conn.execute(
        "INSERT INTO regles (catalogue_id, nom, evenement, condition, action, cible, modele_configuration_id)
         VALUES (1, 'Sans poignée standard', 'configuration', NULL, 'retirer_article', 'POI-FEN-STD', ?1)",
        [modele],
    )
    .unwrap();
    assert_eq!(essai(&conn, fen, poignee("cle")).prix.prix_unitaire, avant);
}

/// 7 (relecture) : le prix propre d'une réponse d'une question retirée en même temps ne bloque
/// pas l'enregistrement.
#[test]
fn reglage_d_une_question_retiree_ne_bloque_pas() {
    let (mut conn, fen, modele) = fenetre();
    conn.execute_batch(&format!(
        "INSERT INTO grilles_prix (id, catalogue_id, code, nom) VALUES (9970, 1, 'G-CRO', 'Croisillons');
         INSERT INTO grilles_prix_lignes (id, grille_id, formule) VALUES (9971, 9970, 'if(croisillons = ''quatre'', 40, 35)');
         INSERT INTO baremes (id, catalogue_id, code, nom, sorte, grille_id) VALUES (9972, 1, 'B-CRO', 'Croisillons', 'vente', 9970);
         INSERT INTO articles_questions_reponses (article_id, question_id, reponse_id, bareme_id)
           SELECT {fen}, r.question_id, r.id, 9972 FROM questions_reponses r
            WHERE r.code = 'quatre' AND r.question_id = (SELECT id FROM questions WHERE code = 'croisillons');"
    ))
    .unwrap();
    let croisillons: i64 = conn.query_row("SELECT id FROM questions WHERE code = 'croisillons'", [], |r| r.get(0)).unwrap();
    let mut m = modeles::lire(&conn, modele).unwrap().modele;
    for e in &mut m.elements {
        if let Element::Etape(etape) = e {
            etape.questions.retain(|q| *q != croisillons);
        }
    }
    modeles::enregistrer(&mut conn, m).unwrap();
}

/// 10 : un article ajouté par une règle en très petite quantité compte sur une grande ligne.
#[test]
fn petite_quantite_ajoutee_comptee() {
    let (conn, fen, _) = fenetre();
    conn.execute("UPDATE regles SET expression = '0.0004' WHERE nom = 'Pose de la fenêtre'", []).unwrap();
    let saisie = json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "pose": true } });
    let p = crate::ventes::prix::preparer_lignes(
        &conn,
        &crate::ventes::model::ContexteLignes::default(),
        &[crate::ventes::model::DemandeLigne { article_id: fen, quantite: Some(5_000_000), configuration: Some(serde_json::from_value(saisie).unwrap()) }],
    )
    .unwrap()
    .remove(0);
    let pose = p.sous_lignes.iter().find(|s| s.ligne.code.as_deref() == Some("MO-POSE")).expect("pose");
    assert_eq!(pose.ligne.quantite, 2_000, "0,0004 h × 5 000 = 2 h");
}

/// 13 (relecture) : un modèle qui ne se charge pas ne bloque pas la lecture d'un code pour les
/// autres produits (le refuser bloquait toute liste collée).
#[test]
fn code_lu_malgre_un_modele_qui_ne_se_charge_pas() {
    let (mut conn, fen, modele) = fenetre();
    let pc = exemple::installer_exemple(&mut conn, Exemple::Pc).unwrap().article_id;
    let modele_pc: i64 = conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [pc], |r| r.get(0)).unwrap();
    conn.execute("UPDATE modeles_configuration SET gabarit_code = '{largeur}' WHERE id = ?1", [modele]).unwrap();
    assert_eq!(super::code::lire_code(&conn, "1200", None, None, false).unwrap().article_id, fen);
    // Le modèle du PC ne se charge plus : une boucle PC → B → PC (une base modifiée).
    let b = modeles::enregistrer(
        &mut conn,
        SaisieModele {
            id: None,
            code: Some("BCL5".into()),
            nom: "Boucle".into(),
            texte_devis: None,
            dessin: "aucun".into(),
            actif: true,
            elements: vec![Element::Etape(SaisieEtape { libelle: "A".into(), ..Default::default() })],
            regles: Vec::new(),
            gabarit_code: None,
            imprimer_code: false,
        },
    )
    .unwrap()
    .modele
    .id
    .unwrap();
    conn.execute_batch(&format!(
        "UPDATE modeles_configuration SET gabarit_code = 'PC-{{largeur}}' WHERE id = {modele_pc};
         INSERT INTO modeles_sous_produits (modele_id, code, libelle, modele_enfant_id, nombre_min, nombre_max, ordre)
              VALUES ({modele_pc}, 'boucle', 'Boucle', {b}, 0, 1, 99), ({b}, 'retour', 'Retour', {modele_pc}, 0, 1, 99);"
    ))
    .unwrap();
    assert_eq!(super::code::lire_code(&conn, "1200", None, None, false).unwrap().article_id, fen);
    // L'article choisi : le code se lit aussi ; le produit cassé, lui, dit pourquoi.
    assert!(super::code::lire_code(&conn, "PC-1200", Some(pc), None, false).is_err());
    assert_eq!(super::code::lire_code(&conn, "1200", Some(fen), None, false).unwrap().article_id, fen);
}

/// 36 : le coût d'une ligne de situation suit son montant, au prorata.
#[test]
fn cout_d_une_ligne_de_situation_au_prorata() {
    use crate::commun::calcul::{LigneCalcul, TypeLigne};
    let ligne = LigneCalcul { type_ligne: TypeLigne::Article, quantite: 10_000, prix_unitaire: eur(1000.0), montant: Some(300_000), ..Default::default() };
    // 10 u × 600 € = 6 000 € de coût ; 3 000 € facturés sur 10 000 € : 1 800 €.
    assert_eq!(crate::ventes::repo::cout_ligne(10_000, eur(600.0), &ligne), 180_000);
    let pleine = LigneCalcul { montant: None, ..ligne };
    assert_eq!(crate::ventes::repo::cout_ligne(10_000, eur(600.0), &pleine), 600_000);
}

/// 37 : les unités offertes prennent le coût de leur ligne.
#[test]
fn unites_offertes_au_cout_de_leur_ligne() {
    use crate::ventes::model::SaisieLigne;
    use crate::ventes::rattachement::{aligner, Rattachement};
    let mut lignes = vec![
        SaisieLigne { quantite: 20_000, prix_unitaire: eur(900.0), cout_unitaire: Some(eur(450.0)), ..Default::default() },
        SaisieLigne {
            quantite: 2_000,
            cout_unitaire: Some(eur(500.0)),
            rattachement: Some(Rattachement::QuantiteOfferte),
            rattachee_a: Some(0),
            ..Default::default()
        },
    ];
    aligner(crate::i18n::Langue::Fr, &mut lignes);
    assert_eq!((lignes[1].cout_unitaire, lignes[1].prix_unitaire), (Some(eur(450.0)), 0));
}

// --- Robustesse --------------------------------------------------------------------------------

/// 14 : une longue formule « à plat » est permise ; une chaîne trop profonde reste refusée.
#[test]
fn formule_longue_mais_peu_profonde() {
    let groupe = format!("({})", vec!["1"; 90].join("+"));
    let f = vec![groupe.as_str(); 3].join(" * ");
    assert!(crate::expression::Expression::analyser(&f).is_ok(), "267 opérations, profondeur 92");
    assert!(crate::expression::Expression::analyser(&vec!["1"; 300].join("+")).is_err());
    // 199 conditions « x = 1 OR … » : acceptées comme avant (les comparaisons ne comptent pas).
    let conditions: Vec<String> = (0..199).map(|k| format!("x={}", k % 10)).collect();
    assert!(crate::expression::Expression::analyser(&conditions.join(" OR ")).is_ok());
}

/// 18 : un nombre de 28 chiffres dans un tarif importé ne plante pas.
#[test]
fn nombre_enorme_d_un_tarif() {
    let d: rust_decimal::Decimal = "9999999999999999999999999999".parse().unwrap();
    assert_eq!(crate::catalogue::import::valeurs::en_unites(d, 4), None);
}

/// 20 : un emplacement à 0 compte dans la limite des sous-modèles chargés.
#[test]
fn emplacement_a_zero_compte() {
    let (mut conn, _, _) = fenetre();
    let modele = |code: &str, elements: Vec<Element>| SaisieModele {
        id: None,
        code: Some(code.into()),
        nom: code.into(),
        texte_devis: None,
        dessin: "aucun".into(),
        actif: true,
        elements,
        regles: Vec::new(),
        gabarit_code: None,
        imprimer_code: false,
    };
    let etape = || Element::Etape(SaisieEtape { libelle: "A".into(), ..Default::default() });
    let enfant = modeles::enregistrer(&mut conn, modele("ENF5", vec![etape()])).unwrap().modele.id.unwrap();
    let sp = SaisieSousProduit { code: "s".into(), libelle: "S".into(), modele_enfant_id: Some(enfant), nombre_min: 1, nombre_max: Some(1), ..Default::default() };
    let parent = modeles::enregistrer(&mut conn, modele("PAR5", vec![etape(), Element::SousProduit(sp)])).unwrap().modele.id.unwrap();
    conn.execute("UPDATE modeles_sous_produits SET nombre_min = 0, nombre_max = 0 WHERE modele_id = ?1", [parent]).unwrap();
    // Sixième audit : il ne crée rien (la limite des 2 000 sous-produits l'ignore), mais il se
    // charge (la limite des sous-modèles chargés le compte).
    assert_eq!(super::modele::sous_produits_en_base(&conn, parent).unwrap(), 0);
    assert_eq!(super::modele::emplacements_en_base(&conn, parent).unwrap(), 1);
}

/// 21 : mille colonnes « Prix » sont nommées vite et sans doublon.
#[test]
fn mille_colonnes_de_meme_nom() {
    use crate::catalogue::import::valeurs::Cellule;
    let entete = vec![Cellule::Texte("Prix".into()); 1_000];
    let noms = crate::catalogue::import::correspondance::intitules(&entete, 1_000);
    let uniques: std::collections::HashSet<String> = noms.iter().map(|n| n.to_lowercase()).collect();
    assert_eq!((noms.len(), uniques.len(), noms[1].as_str()), (1_000, 1_000, "Prix (2)"));
}

/// 25 : le SIREN se lit en chiffres, sans découper un caractère accentué.
#[test]
fn siren_lu_en_chiffres() {
    let conn = ouvrir_en_memoire();
    conn.execute("UPDATE societe SET siret = '12345678900012' WHERE id = 1", []).unwrap();
    assert_eq!(crate::compta::echanges::export::siren(&conn).unwrap(), "123456789");
    // Une base ancienne ou modifiée, hors de la contrainte du schéma.
    conn.execute_batch("PRAGMA ignore_check_constraints = ON").unwrap();
    conn.execute("UPDATE societe SET siret = '123 456 789 00012' WHERE id = 1", []).unwrap();
    assert_eq!(crate::compta::echanges::export::siren(&conn).unwrap(), "123456789");
    conn.execute("UPDATE societe SET siret = 'É2345678900012' WHERE id = 1", []).unwrap();
    assert_eq!(crate::compta::echanges::export::siren(&conn).unwrap(), "234567890");
    conn.execute("UPDATE societe SET siret = 'É234' WHERE id = 1", []).unwrap();
    assert!(crate::compta::echanges::export::siren(&conn).is_err());
}

// --- Saisie et cohérence -----------------------------------------------------------------------

/// 28 : « 500 600 700 » n'est pas lu 500 600 700 ; les milliers restent permis.
#[test]
fn espaces_seulement_des_milliers() {
    use rust_decimal::Decimal;
    let d = super::etat::decimal;
    assert_eq!(d("500 600 700"), None);
    assert_eq!(d("1 200"), Some(Decimal::from(1200)));
    assert_eq!(d("1 200 000"), Some(Decimal::from(1_200_000)));
    assert_eq!(d("1\u{202f}200,5"), Some(Decimal::new(12005, 1)));
    assert_eq!(d("12 5"), None);
    // Comme avant : plusieurs espaces, ou une espace après le signe.
    assert_eq!(d("1  200"), Some(Decimal::from(1200)));
    assert_eq!(d("- 1200"), Some(Decimal::from(-1200)));
}

/// 35 : une question tirée d'une famille accepte son maximum de choix dès le premier
/// enregistrement.
#[test]
fn famille_et_maximum_de_choix() {
    let (mut conn, _, _) = fenetre();
    let famille: i64 = conn
        .query_row(
            "SELECT famille_id FROM articles WHERE statut = 'actif' AND modele_configuration_id IS NULL AND famille_id IS NOT NULL
               AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')
             GROUP BY famille_id HAVING count(*) >= 3 ORDER BY famille_id LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let s = SaisieQuestion {
        type_question: "choix_multiple".into(),
        libelle: "Accessoires".into(),
        famille_id: Some(famille),
        choix_max: Some(2),
        imprimer_devis: true,
        ..Default::default()
    };
    let q = questions::enregistrer(&mut conn, s).unwrap();
    assert_eq!(q.question.choix_max, Some(2));
}
