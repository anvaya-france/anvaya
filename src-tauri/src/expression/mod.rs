//! Langage d'expression du catalogue (étape C2) : formules de grille, quantités de
//! composants, conditions, règles, variables, éco-contribution… Règles : docs/expressions.md.
//!
//! Une expression est stockée en texte et analysée à chaque usage : `Expression::analyser`
//! (syntaxe), `verifier` (références et types, à l'enregistrement), puis `evaluer` avec un
//! `Contexte`. Les nombres sont des décimaux exacts, en unités courantes (quantité 2,5 ;
//! prix 12,50 € ; 10 pour 10 % ; dimensions telles que saisies) : `unites` convertit depuis
//! et vers les échelles de stockage.

// Les fonctions publiques (conversions d'unités, `refus_code`, `condition`, `nombre`…)
// servent aux étapes suivantes (grilles de prix C3, éco-contribution C4, configurateur C6).
#![allow(dead_code)]

pub mod commands;
pub mod dictionnaire;
pub mod evaluation;
mod lexique;
pub mod syntaxe;
pub mod types;
pub mod unites;

#[cfg(test)]
mod tests;

use serde::Serialize;

pub use dictionnaire::Dictionnaire;
#[allow(unused_imports)]
pub use evaluation::{Contexte, ContexteSimple, Valeur};
#[allow(unused_imports)]
pub use syntaxe::Expression;
#[allow(unused_imports)]
pub use types::{verifier, TypeExpr, Usage};

/// Longueur maximale d'une expression, en caractères.
pub const LONGUEUR_MAX: usize = 2000;
/// Profondeur maximale d'imbrication (parenthèses, opérateurs, fonctions).
pub const PROFONDEUR_MAX: usize = 50;

/// Mots réservés : ils ne peuvent pas servir de code (question, variable, sous-produit…).
pub const MOTS_RESERVES: &[&str] = &[
    "article", "parent", "reponse", "client", "quantite", "prix_base", "ligne", "document", "if", "count", "sum", "min", "max", "label", "least",
    "greatest", "floor", "ceil", "round", "and", "or", "not", "in", "is_null", "coalesce", "true", "false", "null", "montant", "est_standard",
    "standard_dessous", "standard_dessus",
];

/// Partie d'une expression, en caractères depuis le début (fin exclue).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Etendue {
    pub debut: usize,
    pub fin: usize,
}

impl Etendue {
    pub fn new(debut: usize, fin: usize) -> Self {
        Self { debut, fin }
    }

    /// Du début de `self` à la fin de `autre`.
    pub fn jusqua(self, autre: Etendue) -> Self {
        Self { debut: self.debut, fin: autre.fin }
    }
}

/// Erreur d'une expression : message en français et partie fautive (soulignée à l'écran).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErreurExpression {
    pub debut: usize,
    pub fin: usize,
    pub message: String,
}

impl ErreurExpression {
    pub fn new(etendue: Etendue, message: impl Into<String>) -> Self {
        Self { debut: etendue.debut, fin: etendue.fin, message: message.into() }
    }
}

impl std::fmt::Display for ErreurExpression {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&crate::tr!("{message} (caractère {position})", message = self.message, position = self.debut + 1))
    }
}

pub type ResultatExpr<T> = Result<T, ErreurExpression>;

/// Un code est-il bien formé (minuscules, chiffres et _, commence par une lettre ou _) ?
pub fn code_valide(code: &str) -> bool {
    let mut car = code.chars();
    matches!(car.next(), Some(c) if c.is_ascii_lowercase() || c == '_')
        && car.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Message si `code` ne peut pas servir de code d'expression ; `None` s'il convient.
pub fn refus_code(code: &str) -> Option<String> {
    if !code_valide(code) {
        return Some(crate::tr!("Le code s'écrit en minuscules sans accents : lettres, chiffres et _ (ex. largeur, nb_vantaux)."));
    }
    if MOTS_RESERVES.contains(&code) {
        return Some(crate::tr!("« {code} » est un mot réservé du langage des formules : choisissez un autre code.", code = code));
    }
    None
}

/// Distance d'édition (Levenshtein), pour proposer « Vouliez-vous dire … ? ».
pub(crate) fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut ligne: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut precedent = ligne[0];
        ligne[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let haut = ligne[j + 1];
            ligne[j + 1] = if ca == *cb { precedent } else { 1 + precedent.min(haut).min(ligne[j]) };
            precedent = haut;
        }
    }
    ligne[b.len()]
}

/// Le candidat le plus proche (distance ≤ 2), pour une suggestion.
pub(crate) fn plus_proche<'a>(mot: &str, candidats: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let mot = mot.to_lowercase();
    candidats
        .into_iter()
        .map(|c| (distance(&mot, c), c))
        .filter(|(d, c)| *d <= 2 && *d < c.chars().count())
        .min_by(|(d1, c1), (d2, c2)| d1.cmp(d2).then(c1.cmp(c2)))
        .map(|(_, c)| c)
}
