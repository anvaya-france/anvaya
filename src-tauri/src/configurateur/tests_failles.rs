//! Tests de non-régression de l'audit de l'assistant de chiffrage : chaque test reproduit une
//! faille trouvée (plantage, gel, prix faux en silence…) et vérifie sa correction.

use rusqlite::Connection;
use rust_decimal::Decimal;
use serde_json::{json, Value};

use super::etat::SaisieConfiguration;
use super::exemple::{self, Exemple};
use super::modeles::{self, Element, SaisieEtape, SaisieModele, SaisieRegle, SaisieSousProduit};
use super::{code, deblocage, evaluer, DemandeConfiguration, EtatConfiguration, QuestionEtat};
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

fn saisie(v: Value) -> SaisieConfiguration {
    serde_json::from_value(v).unwrap()
}

fn essai(conn: &Connection, article_id: i64, v: Value) -> EtatConfiguration {
    evaluer(conn, &DemandeConfiguration { article_id, saisie: saisie(v), ..Default::default() }).unwrap()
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

fn eur(e: f64) -> i64 {
    (e * 10_000.0).round() as i64
}

// --- Lot 1 : plantages et gels ------------------------------------------------------------------

/// A1 : un nombre géant tapé (ou fixé par une règle) ne fait plus paniquer le moteur.
#[test]
fn nombre_geant_refuse_sans_plantage() {
    let (conn, fen, _) = fenetre();
    // Un pas décimal rendait `(n - depart) / pas` hors des limites de Decimal.
    conn.execute("UPDATE questions SET pas = 0.5 WHERE code = 'largeur'", []).unwrap();
    for texte in ["+79228162514264337593543950335", "1000000000000000", "-79228162514264337593543950335"] {
        let e = essai(&conn, fen, json!({ "reponses": { "largeur": texte, "hauteur": 1450 } }));
        assert_eq!(question(&e, "largeur").erreur.as_deref(), Some("Nombre trop grand (moins d'un million de milliards)."), "{texte}");
        assert!(!e.complet);
    }
    // Les calculs de propositions sur un nombre hors limites (fixé par une règle) : rien, sans panique.
    let preparation = super::preparer(&conn, &DemandeConfiguration { article_id: fen, ..Default::default() }).unwrap();
    let q = preparation.modele.question("largeur").unwrap().clone();
    // Hors des bornes : le maximum ou le minimum proposés, sans calcul sur le nombre géant.
    assert_eq!(super::etat::valeurs_proches(&q, Decimal::MAX), [Decimal::from(2400)]);
    assert_eq!(super::etat::valeurs_proches(&q, Decimal::MIN), [Decimal::from(400)]);
    // Sans bornes, avec un pas décimal : le calcul déborderait, rien n'est proposé.
    let libre = super::modele::Question { valeur_min: None, valeur_max: None, ..q };
    assert!(super::etat::valeurs_proches(&libre, Decimal::MAX).is_empty());
    // Seuils géants dans une condition : le déblocage les ignore, sans panique.
    conn.execute("UPDATE questions_reponses SET disponible_si = 'largeur > 70000000000000000000000000000' WHERE code = 'tv'", []).unwrap();
    let d = DemandeConfiguration { article_id: fen, saisie: saisie(json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } })), ..Default::default() };
    let r = deblocage::debloquer(&conn, &d, "vitrage", Some("tv")).unwrap();
    assert!(r.propositions.iter().all(|p| p.chemin != "largeur"), "{r:?}");
}

/// A1 : les bornes d'une question restent dans les limites d'une réponse.
#[test]
fn bornes_de_question_limitees() {
    let (mut conn, _, _) = fenetre();
    let id: i64 = conn.query_row("SELECT id FROM questions WHERE code = 'largeur'", [], |r| r.get(0)).unwrap();
    let q = super::questions::lire(&conn, id).unwrap().question;
    for (s, attendu) in [
        (super::questions::SaisieQuestion { valeur_max: Some(1e20), ..q.clone() }, "valeurMax"),
        (super::questions::SaisieQuestion { pas: Some(1e-9), ..q.clone() }, "pas"),
        (super::questions::SaisieQuestion { valeurs_standard: vec![1e300], ..q.clone() }, "valeursStandard"),
    ] {
        assert_eq!(champ(super::questions::enregistrer(&mut conn, s)).0, attendu);
    }
}

/// A2 : un rang de sous-produit géant (gabarit, variante) n'alloue plus rien.
#[test]
fn rang_de_sous_produit_borne() {
    let (mut conn, fen, modele) = fenetre();
    let m = code::analyser("{vantaux[100000000].ouverture}").unwrap_err();
    assert!(m.contains("de 1 à 50"), "{m}");
    // Rang au-delà du maximum de l'emplacement : refusé par le contrôle du gabarit.
    conn.execute_batch(
        "UPDATE modeles_sous_produits SET nombre_max = 3 WHERE code = 'vantaux';
         UPDATE questions_reponses SET code_externe = upper(code) WHERE question_id = (SELECT id FROM questions WHERE code = 'ouverture');",
    )
    .unwrap();
    let mut s = modeles::lire(&conn, modele).unwrap().modele;
    s.gabarit_code = Some("{vantaux[4].ouverture}".into());
    let (c, m) = champ(modeles::enregistrer(&mut conn, s));
    assert_eq!(c, "gabaritCode");
    assert!(m.contains("a au plus 3 sous-produit"), "{m}");
    // Variante qui vise un rang géant : écartée (« n'existe pas »), évaluée tout de suite.
    let depart = std::time::Instant::now();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 }, "variantes": [ { "nom": "Folle", "reponses": { "vantaux[999999999].ouverture": "fixe" } } ] }));
    assert!(depart.elapsed().as_secs() < 5);
    assert!(!e.variantes[0].possible);
}

/// A3 : un modèle qui pourrait créer trop de sous-produits est refusé (enregistrement et essai).
#[test]
fn trop_de_sous_produits_refuse() {
    let (mut conn, fen, modele) = fenetre();
    conn.execute("UPDATE modeles_sous_produits SET nombre_max = NULL WHERE code = 'vantaux'", []).unwrap();
    let petit = modeles::enregistrer(
        &mut conn,
        SaisieModele {
            id: None,
            code: Some("PETIT".into()),
            nom: "Petit".into(),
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
    // Le vantail contient jusqu'à 50 « petits » : la fenêtre en aurait 50 × (1 + 50) = 2 550.
    let vantail: i64 = conn.query_row("SELECT modele_enfant_id FROM modeles_sous_produits WHERE modele_id = ?1", [modele], |r| r.get(0)).unwrap();
    let mut v = modeles::lire(&conn, vantail).unwrap().modele;
    v.elements.push(Element::SousProduit(SaisieSousProduit { code: "petits".into(), libelle: "Petits".into(), modele_enfant_id: Some(petit), ..Default::default() }));
    let (c, m) = champ(modeles::enregistrer(&mut conn, v.clone()));
    assert_eq!(c, "elements");
    assert!(m.contains("jusqu'à 2550 sous-produits") && m.contains("2000 au plus"), "{m}");
    // Avec un maximum de 10 : 50 × 11 = 550, accepté.
    if let Some(Element::SousProduit(sp)) = v.elements.last_mut() {
        sp.nombre_max = Some(10);
    }
    modeles::enregistrer(&mut conn, v).unwrap();
    // Une base d'avant l'audit (maximum vide) : l'essai est refusé, pas évalué.
    conn.execute("UPDATE modeles_sous_produits SET nombre_max = NULL WHERE code = 'petits'", []).unwrap();
    let r = evaluer(&conn, &DemandeConfiguration { article_id: fen, ..Default::default() });
    assert!(champ(r).1.contains("2550"));
}

/// A4 : un montant ou une quantité trop grands sont signalés, jamais comptés 0 en silence.
#[test]
fn montants_trop_grands_signales() {
    let (mut conn, fen, modele) = fenetre();
    let mut m = modeles::lire(&conn, modele).unwrap().modele;
    m.regles.push(SaisieRegle {
        nom: "Énorme".into(),
        action: "ajuster_prix".into(),
        expression: Some("100000000000000000000".into()),
        actif: true,
        ..Default::default()
    });
    modeles::enregistrer(&mut conn, m).unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }));
    assert_eq!(e.prix.prix_unitaire, eur(870.0), "l'ajustement trop grand n'est pas compté");
    assert!(e.avertissements.iter().any(|a| a == "Règle « Énorme » : le montant est trop grand, il n'est pas compté."), "{:?}", e.avertissements);
}

/// A5 : un code collé démesuré est refusé tout de suite.
#[test]
fn code_trop_long_refuse() {
    let (mut conn, fen, modele) = fenetre();
    conn.execute("UPDATE questions_reponses SET code_externe = upper(substr(code, 1, 2)) WHERE question_id = (SELECT id FROM questions WHERE code = 'essence')", []).unwrap();
    let mut m = modeles::lire(&conn, modele).unwrap().modele;
    m.gabarit_code = Some("{essence}{largeur}".into());
    modeles::enregistrer(&mut conn, m).unwrap();
    let long = format!("CH{}", "1".repeat(1_000_000));
    let depart = std::time::Instant::now();
    let r = code::lire_code(&conn, &long, Some(fen), None, false);
    assert!(depart.elapsed().as_secs() < 2);
    assert_eq!(champ(r).1, "Un code a 200 caractères au plus.");
}

/// B10 : un nombre de décimales ou un rang écrits « 2.00 » valent 2.
#[test]
fn decimales_ecrites_avec_des_zeros() {
    let ctx = ContexteSimple::default();
    let v = Expression::analyser("round(12.345, 2.00)").unwrap().evaluer(&ctx).unwrap();
    assert_eq!(v, Valeur::Nombre(Decimal::new(1235, 2)));
}

/// B5 : une formule de prix de réponse qui échoue est signalée (comptée 0 €).
#[test]
fn formule_de_prix_de_reponse_qui_echoue() {
    let (conn, fen, _) = fenetre();
    // Le triple vitrage au m² lit une question cachée (l'imposte n'est pas choisie).
    conn.execute(
        "UPDATE grilles_prix_lignes SET formule = '95 * hauteur_imposte / 1000'
          WHERE grille_id = (SELECT b.grille_id FROM questions_reponses r JOIN baremes b ON b.id = r.bareme_id WHERE r.code = 'tv')",
        [],
    )
    .unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "vitrage": "tv" } }));
    assert!(
        e.avertissements.iter().any(|a| a.starts_with("« Vitrage », réponse « Triple vitrage") && a.ends_with("(compté 0 €).")),
        "{:?}",
        e.avertissements
    );
}

// --- Lot 2 : prix du moteur -----------------------------------------------------------------------

/// B1 : une promotion en % d'un produit configurable s'applique, une fois, au prix configuré.
#[test]
fn promotion_en_pourcentage_appliquee() {
    let (conn, fen, _) = fenetre();
    conn.execute_batch(&format!(
        "INSERT INTO baremes (id, catalogue_id, code, nom, sorte, type, remise) VALUES (900, 1, 'PROMO-FEN', 'Promotion fenêtres', 'vente', 'promotion', 1000);
         INSERT INTO articles_baremes (article_id, bareme_id) VALUES ({fen}, 900);"
    ))
    .unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }));
    assert_eq!((e.prix.base, e.prix.prix_unitaire), (Some(eur(750.0)), eur(870.0)), "le prix catalogue garde le tableau");
    let p = &e.propose.as_ref().unwrap().propose;
    assert_eq!((p.prix_unitaire, p.remise, p.prix_net), (eur(870.0), 1000, eur(783.0)), "−10 % sur 870 €, pas sur 750 €");
}

/// B2 : rangé dans une famille par coefficient sans coût, le produit garde le prix du tableau.
#[test]
fn coefficient_sans_cout_ne_vaut_pas_zero() {
    let (conn, fen, _) = fenetre();
    conn.execute_batch(&format!(
        "UPDATE articles SET mode_prix = 'coefficient', coefficient = 1350, prix_vente = NULL, prix_achat = NULL WHERE id = {fen};
         DELETE FROM articles_baremes WHERE article_id = {fen} AND bareme_id IN (SELECT id FROM baremes WHERE sorte = 'achat');"
    ))
    .unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }));
    assert_eq!(e.prix.base, Some(eur(750.0)));
}

/// B3 : une colonne entièrement vide du tableau garde ses limites après relecture.
#[test]
fn colonne_vide_du_tableau_gardee() {
    let (mut conn, fen, _) = fenetre();
    let mut g = super::grille::lire(&conn, fen).unwrap().grille;
    // Une colonne « jusqu'à 1 000 mm », toute vide, entre 800 et 1 200.
    let i = g.largeurs.iter().position(|l| *l == 1200.0).unwrap();
    g.largeurs.insert(i, 1000.0);
    for ligne in &mut g.prix {
        ligne.insert(i, None);
    }
    super::grille::enregistrer(&mut conn, fen, g.clone()).unwrap();
    let relue = super::grille::lire(&conn, fen).unwrap().grille;
    assert_eq!(relue.largeurs, g.largeurs, "la limite 1 000 mm reste");
    // Réenregistré tel quel : 900 mm reste « sur demande », 1 100 mm garde le prix de 1 200.
    super::grille::enregistrer(&mut conn, fen, relue).unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 900, "hauteur": 1450 } }));
    assert!(e.prix.sur_demande, "{:?}", e.prix);
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1100, "hauteur": 1450 } }));
    assert_eq!(e.prix.base, Some(eur(750.0)));
}

/// B4 : un prix configuré négatif est ramené à 0, avec un message.
#[test]
fn prix_negatif_ramene_a_zero() {
    let (mut conn, fen, modele) = fenetre();
    let mut m = modeles::lire(&conn, modele).unwrap().modele;
    m.regles.push(SaisieRegle { nom: "Geste".into(), action: "ajuster_prix".into(), expression: Some("-2000".into()), actif: true, ..Default::default() });
    modeles::enregistrer(&mut conn, m).unwrap();
    let e = essai(&conn, fen, json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } }));
    assert_eq!(e.prix.prix_unitaire, 0);
    assert!(e.anomalies.iter().any(|a| a.starts_with("Le prix calculé était négatif (-1130")), "{:?}", e.anomalies);
}

/// B6 : un ouvrage n'a pas de coût « au contexte » à 0 : son coût vient de sa composition.
#[test]
fn cout_d_un_ouvrage_par_sa_composition() {
    let (conn, _, _) = fenetre();
    let catalogue = crate::catalogue::evaluation::Catalogue::charger(&conn).unwrap();
    let parquet: i64 = conn.query_row("SELECT id FROM articles WHERE code = 'OUV-PARQ'", [], |r| r.get(0)).unwrap();
    let ctx = catalogue.contexte(parquet, 1000);
    assert_eq!(catalogue.cout_au_contexte(parquet, &ctx), None);
    assert!(catalogue.evaluer(parquet).unwrap().cout > 0);
}

/// B8 : « sur demande » : pas d'écart de variante, et la copie le dit.
#[test]
fn sur_demande_sans_ecart_trompeur() {
    let (conn, fen, _) = fenetre();
    let e = essai(
        &conn,
        fen,
        json!({ "reponses": { "largeur": 2500, "hauteur": 1450 }, "variantes": [ { "nom": "Triple", "reponses": { "vitrage": "tv" } } ] }),
    );
    assert!(e.prix.sur_demande);
    assert_eq!(e.configuration["surDemande"], json!(true));
    assert_eq!((e.variantes[0].prix_unitaire, e.variantes[0].ecart_catalogue), (None, None));
}

// --- Lot 5 : intégrité ----------------------------------------------------------------------------

fn gabarit(conn: &mut Connection, modele: i64, g: &str) {
    conn.execute(
        "UPDATE questions_reponses SET code_externe = upper(code) WHERE question_id IN (SELECT id FROM questions WHERE code IN ('essence', 'ouverture'))",
        [],
    )
    .unwrap();
    let mut m = modeles::lire(conn, modele).unwrap().modele;
    m.gabarit_code = Some(g.into());
    modeles::enregistrer(conn, m).unwrap();
}

/// E1 : un gabarit de code ne vise jamais une question renommée ou retirée.
#[test]
fn gabarit_protege() {
    let (mut conn, fen, modele) = fenetre();
    gabarit(&mut conn, modele, "{essence}-{vantaux[1].ouverture}");
    // Renommer « essence » : refusé, le gabarit la lit (le texte du devis, qui la lit aussi, est
    // retiré pour que seul le gabarit compte).
    conn.execute("UPDATE modeles_configuration SET texte_devis = NULL WHERE id = ?1", [modele]).unwrap();
    let id: i64 = conn.query_row("SELECT id FROM questions WHERE code = 'essence'", [], |r| r.get(0)).unwrap();
    let mut q = super::questions::lire(&conn, id).unwrap().question;
    q.code = Some("bois".into());
    let (c, m) = champ(super::questions::enregistrer(&mut conn, q));
    assert!(c == "code" && m.contains("code de configuration de « Fenêtre bois »"), "{c} {m}");
    // Retirer « ouverture » du vantail : refusé, le gabarit du parent la lit.
    let vantail: i64 = conn.query_row("SELECT modele_enfant_id FROM modeles_sous_produits WHERE modele_id = ?1", [modele], |r| r.get(0)).unwrap();
    let mut v = modeles::lire(&conn, vantail).unwrap().modele;
    if let Some(Element::Etape(e)) = v.elements.first_mut() {
        e.questions.clear();
    }
    let (c, m) = champ(modeles::enregistrer(&mut conn, v));
    assert!(c == "elements" && m.starts_with("Code de configuration du modèle « Fenêtre bois »"), "{c} {m}");
    // Un gabarit cassé (par la base) ne se publie pas.
    conn.execute("UPDATE modeles_configuration SET gabarit_code = '{inconnue}' WHERE id = ?1", [modele]).unwrap();
    let (c, m) = champ(super::publication::publier(&mut conn, modele, None, None));
    assert!(c == "modele" && m.starts_with("Code de configuration"), "{c} {m}");
    let _ = fen;
}

/// E2 : republier une ancienne version garde les articles liés depuis.
#[test]
fn republication_complete() {
    let (mut conn, fen, modele) = fenetre();
    let v1 = super::publication::publier(&mut conn, modele, None, None).unwrap();
    conn.execute(
        "INSERT INTO articles (catalogue_id, code, designation, nature, type, famille_id, unite_id, taux_tva_id, modele_configuration_id, statut, prix_vente, mode_prix)
         SELECT catalogue_id, 'FEN-BOIS-2', designation, nature, type, famille_id, unite_id, taux_tva_id, modele_configuration_id, statut, 1000000, 'fixe' FROM articles WHERE id = ?1",
        [fen],
    )
    .unwrap();
    let autre = conn.last_insert_rowid();
    super::publication::publier(&mut conn, modele, None, None).unwrap();
    let v3 = super::publication::republier(&mut conn, v1.id, None, None).unwrap();
    let articles: Vec<i64> =
        conn.prepare("SELECT article_id FROM modeles_versions_articles WHERE version_id = ?1 ORDER BY article_id").unwrap().query_map([v3.id], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    assert_eq!(articles, [fen, autre]);
    let jour = crate::ventes::repo::aujourd_hui();
    assert_eq!(super::publication::version_en_vigueur(&conn, modele, autre, &jour).unwrap().map(|v| v.numero), Some(3));
}

/// E3 : un cas de test dont l'article a changé de modèle ne bloque plus, et ne s'accepte pas.
#[test]
fn cas_d_un_article_retire() {
    let (mut conn, fen, modele) = fenetre();
    let cas = super::cas_test::SaisieCasTest { article_id: fen, nom: "Défaut".into(), saisie: SaisieConfiguration::default(), quantite: None };
    let c = super::cas_test::enregistrer(&mut conn, modele, cas).unwrap();
    // L'article passe sur un autre modèle (le vantail).
    let vantail: i64 = conn.query_row("SELECT modele_enfant_id FROM modeles_sous_produits WHERE modele_id = ?1", [modele], |r| r.get(0)).unwrap();
    conn.execute("UPDATE articles SET modele_configuration_id = ?1 WHERE id = ?2", [vantail, fen]).unwrap();
    let r = super::cas_test::lancer(&conn, modele, None).unwrap();
    assert_eq!(r[0].statut, super::cas_test::StatutCas::HorsModele);
    assert!(!r[0].statut.bloque());
    assert!(champ(super::cas_test::accepter_prix(&mut conn, c.id)).1.contains("n'utilise plus ce modèle"));
}

/// E4 : un fichier joint cité par un cas de test n'est pas nettoyé.
#[test]
fn fichier_d_un_cas_de_test_garde() {
    let (conn, fen, modele) = fenetre();
    conn.execute(
        "INSERT INTO fichiers_configuration (id, sha256, nom, type_mime, taille, cree_le, contenu)
         VALUES (77, ?1, 'plan.pdf', 'application/pdf', 3, strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-5 days'), x'010203')",
        ["a".repeat(64)],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO modeles_cas_test (modele_id, article_id, nom, saisie, prix_attendu) VALUES (?1, ?2, 'Avec plan', '{\"reponses\": {\"plan\": {\"fichier\": 77, \"nom\": \"plan.pdf\"}}}', 0)",
        [modele, fen],
    )
    .unwrap();
    super::fichiers::nettoyer(&conn).unwrap();
    let reste: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM fichiers_configuration WHERE id = 77)", [], |r| r.get(0)).unwrap();
    assert!(reste);
}

/// E6 : l'import refuse une valeur par défaut de variable du mauvais type.
#[test]
fn import_variable_mal_typee() {
    let (conn, _, modele) = fenetre();
    let mut f = super::partage::exporter(&conn, modele).unwrap();
    let v = f.variables.iter_mut().find(|v| v.type_donnee == "nombre").expect("une variable nombre");
    v.defaut = Some("abc".into());
    let code = v.code.clone();
    let mut autre = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut autre).unwrap();
    let tx = autre.transaction().unwrap();
    let m = super::partage::importer_dans(&tx, &f).unwrap_err().to_string();
    assert!(m.contains(&format!("Variable « {code} » : valeur par défaut « abc »")), "{m}");
}

/// E7 : supprimer un modèle supprime aussi les images que seules ses versions gardaient.
#[test]
fn images_des_versions_supprimees() {
    let (mut conn, fen, modele) = fenetre();
    let png: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, b'I', b'H', b'D', b'R', 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4, 0x89, 0, 0, 0, 0x0A, b'I', b'D', b'A', b'T', 0x78, 0x9C, 0x63, 0, 1, 0, 0, 5, 0, 1, 0x0D, 0x0A, 0x2D, 0xB4, 0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82];
    let tx = conn.transaction().unwrap();
    let media = crate::catalogue::medias::stocker(&tx, &crate::catalogue::medias::depuis_octets("chene.png", png).unwrap()).unwrap();
    tx.execute("UPDATE questions_reponses SET media_id = ?1 WHERE code = 'chene'", [media]).unwrap();
    tx.commit().unwrap();
    super::publication::publier(&mut conn, modele, None, None).unwrap();
    // L'image n'est plus sur la réponse, plus d'article sur le modèle : seule la version la garde.
    conn.execute_batch(&format!("UPDATE questions_reponses SET media_id = NULL WHERE code = 'chene'; UPDATE articles SET modele_configuration_id = NULL WHERE id = {fen};"))
        .unwrap();
    modeles::supprimer(&mut conn, modele).unwrap();
    let reste: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM medias WHERE id = ?1)", [media], |r| r.get(0)).unwrap();
    assert!(!reste);
}
