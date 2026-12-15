//! Ce qu'une expression peut nommer : questions, variables, propriétés et sous-produits du
//! catalogue, avec leur type. Un code absent du produit vaut NULL à l'évaluation ; un code
//! inconnu du catalogue est refusé dès l'enregistrement.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;

use super::types::TypeExpr;
use crate::error::Resultat;

/// Question du catalogue : type de sa valeur et, pour une question à choix, codes des réponses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub genre: TypeExpr,
    /// Question à choix unique (sa valeur est le code de la réponse ; ses réponses peuvent
    /// choisir un article, dont on lit les propriétés : poignee.couleur).
    pub choix_unique: bool,
    pub reponses: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Dictionnaire {
    /// Dictionnaire ouvert (Aide › Formules de calcul) : tout code bien formé est accepté.
    pub ouvert: bool,
    pub questions: HashMap<String, Question>,
    pub variables: HashMap<String, TypeExpr>,
    pub proprietes: HashMap<String, TypeExpr>,
    pub sous_produits: HashSet<String>,
    /// Dictionnaire ouvert : type des références dont une valeur d'essai est donnée.
    pub types_connus: HashMap<String, TypeExpr>,
    /// `reponse.<propriété>` permis : « Réponses proposées si » et « disponible si » d'une
    /// réponse (étape G1) ; la propriété est celle de l'article de la réponse examinée.
    pub reponse: bool,
    /// `ligne.…` et `document.…` permis : règles de validation des devis (étape C7b).
    pub validation: bool,
    /// `montant.…` permis : règles « ajuster le prix » du configurateur (étape U3).
    pub montants: bool,
}

/// Type de la valeur d'une question, et s'il s'agit d'un choix unique.
pub fn type_question(type_question: &str) -> (TypeExpr, bool) {
    match type_question {
        "choix_unique" => (TypeExpr::Texte, true),
        "choix_multiple" => (TypeExpr::Liste, false),
        "nombre" => (TypeExpr::Nombre, false),
        "booleen" => (TypeExpr::Booleen, false),
        "date" => (TypeExpr::Date, false),
        _ => (TypeExpr::Texte, false), // texte, couleur, fichier
    }
}

/// Type d'une variable ou d'une propriété (`liste` : le code de la valeur choisie).
pub fn type_donnee(type_donnee: &str) -> TypeExpr {
    match type_donnee {
        "nombre" => TypeExpr::Nombre,
        "booleen" => TypeExpr::Booleen,
        "date" => TypeExpr::Date,
        _ => TypeExpr::Texte,
    }
}

impl Dictionnaire {
    pub fn ouvert(types_connus: HashMap<String, TypeExpr>) -> Self {
        Self { ouvert: true, types_connus, ..Default::default() }
    }

    /// Questions, variables et propriétés du catalogue ; sous-produits du modèle s'il est donné.
    pub fn du_catalogue(conn: &Connection, catalogue_id: i64, modele_id: Option<i64>) -> Resultat<Self> {
        let mut d = Self::default();
        let mut reponses: HashMap<i64, Vec<String>> = HashMap::new();
        let mut stmt = conn.prepare(
            "SELECT r.question_id, r.code FROM questions_reponses r JOIN questions q ON q.id = r.question_id
              WHERE q.catalogue_id = ?1 ORDER BY r.question_id, r.ordre, r.id",
        )?;
        for ligne in stmt.query_map([catalogue_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (q, code) = ligne?;
            reponses.entry(q).or_default().push(code);
        }
        let mut stmt = conn.prepare("SELECT id, code, type FROM questions WHERE catalogue_id = ?1")?;
        for ligne in stmt.query_map([catalogue_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))? {
            let (id, code, genre) = ligne?;
            let (genre, choix_unique) = type_question(&genre);
            d.questions.insert(code, Question { genre, choix_unique, reponses: reponses.remove(&id).unwrap_or_default() });
        }
        let mut stmt = conn.prepare("SELECT code, type FROM variables WHERE catalogue_id = ?1")?;
        for ligne in stmt.query_map([catalogue_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (code, genre) = ligne?;
            d.variables.insert(code, type_donnee(&genre));
        }
        let mut stmt = conn.prepare("SELECT code, type_donnee FROM proprietes WHERE catalogue_id = ?1")?;
        for ligne in stmt.query_map([catalogue_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (code, genre) = ligne?;
            d.proprietes.insert(code, type_donnee(&genre));
        }
        if let Some(modele) = modele_id {
            let mut stmt = conn.prepare("SELECT code FROM modeles_sous_produits WHERE modele_id = ?1")?;
            for code in stmt.query_map([modele], |r| r.get::<_, String>(0))? {
                d.sous_produits.insert(code?);
            }
        }
        Ok(d)
    }

    /// Type d'une question ou d'une variable.
    pub fn type_code(&self, code: &str) -> Option<TypeExpr> {
        self.questions.get(code).map(|q| q.genre).or_else(|| self.variables.get(code).copied())
    }

    /// Codes qui peuvent s'écrire seuls (pour les suggestions).
    pub fn codes(&self) -> Vec<&str> {
        let mut codes: Vec<&str> = self
            .questions
            .keys()
            .chain(self.variables.keys())
            .chain(self.sous_produits.iter())
            .chain(self.types_connus.keys())
            .map(String::as_str)
            .chain(["quantite", "prix_base"])
            .collect();
        codes.sort_unstable();
        codes.dedup();
        codes
    }
}
