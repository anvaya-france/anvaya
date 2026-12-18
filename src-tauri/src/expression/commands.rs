//! Commandes : contrôle d'une formule (champ de saisie) et essai (Aide › Formules de calcul).

use std::collections::HashMap;
use std::str::FromStr;

use rust_decimal::Decimal;
use serde::Serialize;
use tauri::State;

use super::evaluation::{ContexteSimple, Valeur, ValeurAffichee};
use super::syntaxe::Expression;
use super::types::{verifier, TypeExpr, Usage};
use super::{Dictionnaire, ErreurExpression};
use crate::catalogue::catalogue_propre;
use crate::db::Db;
use crate::error::Resultat;
use crate::tr;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Verification {
    pub valide: bool,
    pub type_resultat: Option<TypeExpr>,
    pub erreur: Option<ErreurExpression>,
    /// Références utilisées (codes à renseigner pour essayer la formule).
    pub references: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Essai {
    pub valide: bool,
    pub type_resultat: Option<TypeExpr>,
    pub resultat: Option<ValeurAffichee>,
    pub erreur: Option<ErreurExpression>,
    pub references: Vec<String>,
}

/// Valeur d'essai saisie en texte : vide → NULL ; oui/non ; nombre (virgule ou point) ;
/// liste « a; b » ; sinon texte.
pub fn valeur_d_essai(saisie: &str) -> Valeur {
    let s = saisie.trim();
    if s.is_empty() {
        return Valeur::Null;
    }
    match s.to_lowercase().as_str() {
        "oui" | "vrai" | "true" => return Valeur::Booleen(true),
        "non" | "faux" | "false" => return Valeur::Booleen(false),
        _ => {}
    }
    if s.contains(';') {
        return Valeur::Liste(s.split(';').map(str::trim).filter(|x| !x.is_empty()).map(String::from).collect());
    }
    let nombre: String = s.chars().filter(|c| !c.is_whitespace() && *c != '\u{202f}').map(|c| if c == ',' { '.' } else { c }).collect();
    match Decimal::from_str(&nombre) {
        Ok(n) => Valeur::Nombre(n),
        Err(_) => Valeur::Texte(s.to_string()),
    }
}

pub(crate) fn type_de(v: &Valeur) -> TypeExpr {
    match v {
        Valeur::Null => TypeExpr::Inconnu,
        Valeur::Nombre(_) => TypeExpr::Nombre,
        Valeur::Texte(_) => TypeExpr::Texte,
        Valeur::Booleen(_) => TypeExpr::Booleen,
        Valeur::Liste(_) => TypeExpr::Liste,
    }
}

/// Contrôle d'une formule ; vide = valide (champ facultatif). `ouvert` : tout code bien formé
/// est accepté ; sinon le dictionnaire du catalogue propre (et du modèle s'il est donné).
pub fn verifier_formule(dico: &Dictionnaire, texte: &str, usage: Usage) -> Verification {
    if texte.trim().is_empty() {
        return Verification { valide: true, type_resultat: None, erreur: None, references: Vec::new() };
    }
    match Expression::analyser(texte) {
        Err(e) => Verification { valide: false, type_resultat: None, erreur: Some(e), references: Vec::new() },
        Ok(expr) => {
            let references = expr.references();
            match verifier(&expr, usage, dico) {
                Ok(t) => Verification { valide: true, type_resultat: Some(t), erreur: None, references },
                Err(e) => Verification { valide: false, type_resultat: None, erreur: Some(e), references },
            }
        }
    }
}

/// Essai d'une formule avec des valeurs saisies (dictionnaire ouvert).
pub fn essayer(texte: &str, usage: Usage, valeurs: &HashMap<String, String>) -> Essai {
    let valeurs: HashMap<String, Valeur> = valeurs.iter().map(|(k, v)| (k.clone(), valeur_d_essai(v))).collect();
    let types = valeurs.iter().filter(|(_, v)| **v != Valeur::Null).map(|(k, v)| (k.clone(), type_de(v))).collect();
    let dico = Dictionnaire::ouvert(types);
    let v = verifier_formule(&dico, texte, usage);
    let echec = |erreur, references| Essai { valide: false, type_resultat: None, resultat: None, erreur, references };
    if !v.valide {
        return echec(v.erreur, v.references);
    }
    let Ok(expr) = Expression::analyser(texte) else {
        return echec(Some(ErreurExpression::new(super::Etendue::new(0, 0), tr!("Saisissez une formule."))), Vec::new());
    };
    // « parent.largeur » : réponse du produit parent.
    let (du_parent, valeurs): (HashMap<String, Valeur>, HashMap<String, Valeur>) =
        valeurs.into_iter().partition(|(k, _)| k.starts_with("parent."));
    let parent = ContexteSimple {
        valeurs: du_parent.into_iter().map(|(k, v)| (k.trim_start_matches("parent.").to_string(), v)).collect(),
        ..Default::default()
    };
    let ctx = ContexteSimple { valeurs, parent: Some(Box::new(parent)), ..Default::default() };
    match expr.evaluer(&ctx) {
        Ok(r) => Essai { valide: true, type_resultat: v.type_resultat, resultat: Some((&r).into()), erreur: None, references: v.references },
        Err(e) => echec(Some(e), v.references),
    }
}

#[tauri::command]
pub async fn verifier_expression(
    db: State<'_, Db>,
    texte: String,
    usage: Usage,
    modele_id: Option<i64>,
    ouvert: Option<bool>,
    validation: Option<bool>,
    montants: Option<bool>,
) -> Resultat<Verification> {
    let mut dico = if ouvert.unwrap_or(false) {
        Dictionnaire::ouvert(HashMap::new())
    } else {
        let conn = db.connexion()?;
        Dictionnaire::du_catalogue(&conn, catalogue_propre(&conn)?, modele_id)?
    };
    // Règles de validation des devis (étape C7b) : ligne.… et document.… permis.
    dico.validation = validation.unwrap_or(false);
    // Règles « ajuster le prix » du configurateur (étape U3) : montant.… permis.
    dico.montants = montants.unwrap_or(false);
    Ok(verifier_formule(&dico, &texte, usage))
}

#[tauri::command]
pub async fn essayer_expression(texte: String, usage: Usage, valeurs: HashMap<String, String>) -> Resultat<Essai> {
    Ok(essayer(&texte, usage, &valeurs))
}
