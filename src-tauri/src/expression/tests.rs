//! Tests du langage d'expression : cas partagés (fixtures/expressions/cas.json),
//! conversions d'unités, dictionnaire du catalogue et essai d'une formule.

use std::collections::HashMap;
use std::str::FromStr;

use rust_decimal::Decimal;
use serde_json::Value;

use super::commands::{essayer, type_de, verifier_formule};
use super::dictionnaire::{type_donnee, type_question, Question};
use super::evaluation::{ContexteSimple, Valeur, ValeurAffichee};
use super::{unites, verifier, Dictionnaire, Expression, TypeExpr, Usage};
use crate::db::ouvrir_en_memoire;

fn valeur(v: &Value) -> Valeur {
    match v {
        Value::Null => Valeur::Null,
        Value::Bool(b) => Valeur::Booleen(*b),
        Value::Number(n) => Valeur::Nombre(Decimal::from_str(&n.to_string()).unwrap()),
        Value::String(s) => Valeur::Texte(s.clone()),
        Value::Array(a) => Valeur::Liste(a.iter().map(|x| x.as_str().unwrap().to_string()).collect()),
        Value::Object(_) => panic!("valeur inattendue : {v}"),
    }
}

fn contexte(c: &Value) -> ContexteSimple {
    let mut ctx = ContexteSimple::default();
    if let Some(v) = c["valeurs"].as_object() {
        ctx.valeurs = v.iter().map(|(k, x)| (k.clone(), valeur(x))).collect();
    }
    if let Some(l) = c["libelles"].as_object() {
        ctx.libelles = l.iter().map(|(k, x)| (k.clone(), x.as_str().unwrap().to_string())).collect();
    }
    if let Some(s) = c["sous_produits"].as_object() {
        ctx.sous_produits = s.iter().map(|(k, l)| (k.clone(), l.as_array().unwrap().iter().map(contexte).collect())).collect();
    }
    if c["parent"].is_object() {
        ctx.parent = Some(Box::new(contexte(&c["parent"])));
    }
    // Valeurs standard des questions nombre (étape U3).
    if let Some(s) = c["standards"].as_object() {
        ctx.standards = s
            .iter()
            .map(|(k, l)| (k.clone(), l.as_array().unwrap().iter().map(|x| Decimal::from_str(&x.to_string()).unwrap()).collect()))
            .collect();
    }
    ctx
}

fn dictionnaire_json(d: &Value) -> Dictionnaire {
    let mut dico = Dictionnaire::default();
    for (code, q) in d["questions"].as_object().unwrap() {
        let (genre, choix_unique) = type_question(q["type"].as_str().unwrap());
        let reponses = q["reponses"].as_array().map(|r| r.iter().map(|x| x.as_str().unwrap().to_string()).collect()).unwrap_or_default();
        dico.questions.insert(code.clone(), Question { genre, choix_unique, reponses });
    }
    for (code, t) in d["variables"].as_object().unwrap() {
        dico.variables.insert(code.clone(), type_donnee(t.as_str().unwrap()));
    }
    for (code, t) in d["proprietes"].as_object().unwrap() {
        dico.proprietes.insert(code.clone(), type_donnee(t.as_str().unwrap()));
    }
    dico.sous_produits = d["sous_produits"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
    dico
}

#[test]
fn cas_partages() {
    let fichier: Value = serde_json::from_str(include_str!("../../../fixtures/expressions/cas.json")).unwrap();
    let commun = dictionnaire_json(&fichier["dictionnaire_commun"]);
    let cas = fichier["cas"].as_array().unwrap();
    assert!(cas.len() >= 100, "{} cas", cas.len());
    for c in cas {
        let nom = c["nom"].as_str().unwrap();
        let texte = c["expression"].as_str().unwrap();
        let usage: Usage = serde_json::from_value(c.get("usage").cloned().unwrap_or(Value::String("valeur".into()))).unwrap();
        let ctx = contexte(c);
        let dico = if c["dictionnaire"] == Value::Bool(true) {
            commun.clone()
        } else {
            Dictionnaire::ouvert(ctx.valeurs.iter().filter(|(_, v)| **v != Valeur::Null).map(|(k, v)| (k.clone(), type_de(v))).collect())
        };
        let resultat = Expression::analyser(texte).and_then(|e| {
            verifier(&e, usage, &dico)?;
            e.evaluer(&ctx)
        });
        match (c.get("attendu"), c.get("erreur")) {
            (Some(attendu), None) => {
                let obtenu = resultat.unwrap_or_else(|e| panic!("« {nom} » ({texte}) : erreur inattendue {e}"));
                assert_eq!(&serde_json::to_value(ValeurAffichee::from(&obtenu)).unwrap(), attendu, "« {nom} » ({texte})");
            }
            (None, Some(erreur)) => {
                let e = match resultat {
                    Ok(v) => panic!("« {nom} » ({texte}) : erreur attendue, obtenu {v:?}"),
                    Err(e) => e,
                };
                let contient = erreur["contient"].as_str().unwrap();
                assert!(e.message.contains(contient), "« {nom} » ({texte}) : « {} » ne contient pas « {contient} »", e.message);
                assert_eq!(e.debut as u64, erreur["debut"].as_u64().unwrap(), "« {nom} » ({texte}) : position de « {} »", e.message);
                assert!(e.fin >= e.debut, "« {nom} » : fin avant début");
            }
            _ => panic!("« {nom} » : ni attendu ni erreur"),
        }
    }
}

#[test]
fn conversions_d_unites() {
    assert_eq!(unites::quantite(2_500), Decimal::from_str("2.5").unwrap());
    assert_eq!(unites::prix(125_000), Decimal::from_str("12.5").unwrap());
    assert_eq!(unites::pourcentage(1_000), Decimal::TEN);
    assert_eq!(unites::coefficient(1_350), Decimal::from_str("1.35").unwrap());
    assert_eq!(unites::mesure(0.1), Decimal::from_str("0.1").unwrap());
    assert_eq!(unites::mesure(1200.0), Decimal::from(1200));
    // Retour au stockage : au plus proche, la moitié en s'éloignant de zéro.
    let d = |s: &str| Decimal::from_str(s).unwrap();
    assert_eq!(unites::vers_prix(d("137.7")), Some(1_377_000));
    assert_eq!(unites::vers_prix(d("0.01235")), Some(124));
    assert_eq!(unites::vers_prix(d("-0.00005")), Some(-1));
    assert_eq!(unites::vers_quantite(d("2.0005")), Some(2_001));
    assert_eq!(unites::vers_quantite(d("1.9994")), Some(1_999));
    assert_eq!(unites::vers_pourcentage(d("12.345")), Some(1_235));
    assert_eq!(unites::vers_coefficient(d("1.35")), Some(1_350));
    assert_eq!(unites::vers_prix(d("99999999999999999999")), None, "trop grand pour un entier");
}

#[test]
fn dictionnaire_du_catalogue() {
    let conn = ouvrir_en_memoire();
    conn.execute_batch(
        "INSERT INTO questions (id, catalogue_id, code, type, libelle) VALUES
            (1, 1, 'largeur', 'nombre', 'Largeur'), (2, 1, 'ouverture', 'choix_unique', 'Ouverture'),
            (3, 1, 'options', 'choix_multiple', 'Options'), (4, 1, 'pose', 'booleen', 'Pose');
         INSERT INTO questions_reponses (question_id, code, libelle, ordre) VALUES
            (2, 'ob', 'Oscillo-battant', 1), (2, 'fixe', 'Fixe', 2), (3, 'cle', 'Serrure à clé', 1);
         INSERT INTO variables (catalogue_id, code, type) VALUES (1, 'deduction_largeur', 'nombre');
         INSERT INTO proprietes (catalogue_id, code, nom, type_donnee) VALUES (1, 'essence', 'Essence', 'liste');
         INSERT INTO modeles_configuration (id, catalogue_id, code, nom) VALUES (1, 1, 'FENETRE', 'Fenêtre'), (2, 1, 'VANTAIL', 'Vantail');
         INSERT INTO modeles_sous_produits (modele_id, code, libelle, modele_enfant_id) VALUES (1, 'vantaux', 'Vantaux', 2);",
    )
    .unwrap();
    let d = Dictionnaire::du_catalogue(&conn, 1, Some(1)).unwrap();
    assert_eq!(d.questions["ouverture"].reponses, vec!["ob", "fixe"]);
    assert!(d.questions["ouverture"].choix_unique);
    assert_eq!(d.type_code("options"), Some(TypeExpr::Liste));
    assert_eq!(d.type_code("pose"), Some(TypeExpr::Booleen));
    assert_eq!(d.type_code("deduction_largeur"), Some(TypeExpr::Nombre));
    assert_eq!(d.proprietes["essence"], TypeExpr::Texte);
    assert!(d.sous_produits.contains("vantaux"));
    // Sans modèle : pas de sous-produits.
    assert!(Dictionnaire::du_catalogue(&conn, 1, None).unwrap().sous_produits.is_empty());

    let v = verifier_formule(&d, "count(vantaux, ouverture = 'ob') + largeur - deduction_largeur", Usage::Nombre);
    assert!(v.valide, "{:?}", v.erreur);
    assert_eq!(v.type_resultat, Some(TypeExpr::Nombre));
    assert_eq!(v.references, vec!["vantaux", "ouverture", "largeur", "deduction_largeur"]);
    let v = verifier_formule(&d, "ouverture = 'pivot'", Usage::Condition);
    assert!(v.erreur.unwrap().message.contains("réponses : ob, fixe"));
    let v = verifier_formule(&d, "prix_base * 2", Usage::Nombre);
    assert!(!v.valide);
    assert!(verifier_formule(&d, "prix_base * largeur", Usage::FormuleGrille).valide);
    // Un champ facultatif vide est valide.
    assert!(verifier_formule(&d, "  ", Usage::Condition).valide);
}

#[test]
fn essai_d_une_formule() {
    let valeurs: HashMap<String, String> =
        [("prix_base", "85,00"), ("largeur", "1 200"), ("hauteur", "1350")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let e = essayer("prix_base * largeur * hauteur / 1000000", Usage::Valeur, &valeurs);
    assert!(e.valide, "{:?}", e.erreur);
    assert_eq!(e.resultat, Some(ValeurAffichee::Nombre("137.7".into())));
    assert_eq!(e.references, vec!["prix_base", "largeur", "hauteur"]);
    // Valeur laissée vide : le résultat est vide.
    let mut sans_hauteur = valeurs.clone();
    sans_hauteur.insert("hauteur".into(), String::new());
    assert_eq!(essayer("prix_base * largeur * hauteur / 1000000", Usage::Valeur, &sans_hauteur).resultat, Some(ValeurAffichee::Vide));
    // Oui/non, liste et texte saisis.
    let valeurs: HashMap<String, String> =
        [("pose", "oui"), ("options", "cle; laiton"), ("ouverture", "ob")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let e = essayer("pose AND 'laiton' IN options AND ouverture = 'OB'", Usage::Condition, &valeurs);
    assert_eq!(e.resultat, Some(ValeurAffichee::Booleen(true)), "{:?}", e.erreur);
    // Réponse du produit parent.
    let valeurs: HashMap<String, String> = [("parent.largeur", "1200"), ("largeur", "600")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    assert_eq!(essayer("parent.largeur - largeur", Usage::Nombre, &valeurs).resultat, Some(ValeurAffichee::Nombre("600".into())));
    // Erreur : position et message.
    let e = essayer("largeur * 1,5", Usage::Valeur, &HashMap::new());
    let erreur = e.erreur.unwrap();
    assert_eq!((erreur.debut, erreur.fin), (11, 12));
    assert!(erreur.message.contains("point"));
}

#[test]
fn codes_refuses() {
    assert!(super::refus_code("largeur_2").is_none());
    assert!(super::refus_code("Largeur").is_some());
    assert!(super::refus_code("2largeur").is_some());
    assert!(super::refus_code("épaisseur").is_some());
    assert!(super::refus_code("quantite").unwrap().contains("mot réservé"));
}

#[test]
fn valeurs_d_essai_booleennes_dans_les_trois_langues() {
    use super::commands::valeur_d_essai;
    for oui in ["oui", "OUI", "vrai", "true", "Yes", "sí", "SÍ", "si", "verdadero"] {
        assert_eq!(valeur_d_essai(oui), Valeur::Booleen(true), "{oui}");
    }
    for non in ["non", "Non", "faux", "FALSE", "no", "NO", "falso"] {
        assert_eq!(valeur_d_essai(non), Valeur::Booleen(false), "{non}");
    }
    // Le reste ne change pas : vide, nombre, liste, texte.
    assert_eq!(valeur_d_essai("  "), Valeur::Null);
    assert_eq!(valeur_d_essai("1,5"), Valeur::Nombre(Decimal::from_str("1.5").unwrap()));
    assert_eq!(valeur_d_essai("cle; laiton"), Valeur::Liste(vec!["cle".into(), "laiton".into()]));
    assert_eq!(valeur_d_essai("noyer"), Valeur::Texte("noyer".into()));
}
