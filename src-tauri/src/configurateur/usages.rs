//! Formules du catalogue qui lisent un code (question, variable, sous-produit) ou qui comparent
//! une question à une réponse : garde-fous des renommages et des suppressions (étape C6b).

use rusqlite::Connection;

use super::texte;
use crate::error::Resultat;
use crate::expression::syntaxe::{parcourir, Genre};
use crate::expression::Expression;

/// Colonnes qui contiennent des formules ; `true` : un modèle de texte (parties `{…}`).
pub const COLONNES: &[(&str, &str, bool)] = &[
    ("regles", "condition", false),
    ("regles", "expression", false),
    ("regles", "message", true),
    ("grilles_prix_conditions", "operande", false),
    ("grilles_prix_lignes", "formule", false),
    ("articles_eco_contributions", "expression_montant", false),
    ("articles_composants", "expression_quantite", false),
    ("articles_composants", "inclure_si", false),
    ("variables", "expression", false),
    ("modeles_sous_produits", "expression_nombre", false),
    ("questions", "visible_si", false),
    ("questions", "obligatoire_si", false),
    ("questions", "validation", false),
    ("questions", "reponses_si", false),
    ("questions_reponses", "disponible_si", false),
    ("questions_reponses", "quantite", false),
    ("modeles_configuration", "texte_devis", true),
];

/// Toutes les formules du catalogue : (texte tel qu'enregistré, formule analysée). Une formule
/// illisible est ignorée (elle sera signalée à son propre enregistrement).
fn formules(conn: &Connection) -> Resultat<Vec<(String, Expression)>> {
    let mut liste = Vec::new();
    for (table, colonne, modele) in COLONNES {
        let mut stmt = conn.prepare(&format!("SELECT {colonne} FROM {table} WHERE {colonne} IS NOT NULL AND trim({colonne}) <> ''"))?;
        for t in stmt.query_map([], |r| r.get::<_, String>(0))? {
            let t = t?;
            let parties = if *modele { texte::parties(&t).unwrap_or_default() } else { vec![t.clone()] };
            for p in parties {
                if let Ok(e) = Expression::analyser(&p) {
                    liste.push((t.clone(), e));
                }
            }
        }
    }
    Ok(liste)
}

/// La référence lit-elle ce code ? `code`, `parent.code`, `slot[].code`, `code[]` (sous-produit),
/// `code.propriete` (propriété de l'article choisi par la réponse).
fn lit(reference: &str, code: &str) -> bool {
    reference == code
        || reference == format!("parent.{code}")
        || reference.ends_with(&format!("[].{code}"))
        || reference == format!("{code}[]")
        || reference.starts_with(&format!("{code}[]."))
        || reference.starts_with(&format!("{code}."))
}

/// Formules (textes, sans doublon) qui lisent le code.
pub fn references_a(conn: &Connection, code: &str) -> Resultat<Vec<String>> {
    let mut textes: Vec<String> = Vec::new();
    for (t, e) in formules(conn)? {
        if e.references().iter().any(|r| lit(r, code)) && !textes.contains(&t) {
            textes.push(t);
        }
    }
    Ok(textes)
}

/// Formules qui lisent la question et contiennent le texte de la réponse (`essence = 'meleze'`,
/// `IN ('fixe', …)`), et conditions de grilles de prix sur la question et cette valeur.
pub fn litteraux_de(conn: &Connection, question: &str, reponse: &str) -> Resultat<Vec<String>> {
    let mut textes: Vec<String> = Vec::new();
    for (t, e) in formules(conn)? {
        if !e.references().iter().any(|r| lit(r, question)) {
            continue;
        }
        let mut trouve = false;
        parcourir(&e.racine, &mut |n| {
            if let Genre::Texte(s) = &n.genre {
                trouve |= s.eq_ignore_ascii_case(reponse);
            }
        });
        if trouve && !textes.contains(&t) {
            textes.push(t);
        }
    }
    let mut stmt = conn.prepare("SELECT valeur FROM grilles_prix_conditions WHERE operande = ?1")?;
    for v in stmt.query_map([question], |r| r.get::<_, String>(0))? {
        let v = v?;
        let dans_liste = serde_json::from_str::<Vec<String>>(&v).is_ok_and(|l| l.iter().any(|x| x.eq_ignore_ascii_case(reponse)));
        if v.trim().eq_ignore_ascii_case(reponse) || dans_liste {
            let t = format!("{question} = {v} (grille de prix)");
            if !textes.contains(&t) {
                textes.push(t);
            }
        }
    }
    Ok(textes)
}

/// Message de refus : combien de formules, et un exemple.
pub fn message(quoi: &str, usages: &[String], action: &str) -> String {
    let exemple = usages.first().map(|u| format!(" (par exemple : {u})")).unwrap_or_default();
    format!("{quoi} est utilisée par {} formule(s){exemple} : {action} impossible tant qu'elles l'utilisent.", usages.len())
}
