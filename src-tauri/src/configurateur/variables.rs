//! Variables du configurateur (étape C6b) : valeur donnée par une réponse, par un article,
//! par une formule ou par défaut. Les variables `dessin_*` sont réservées au dessin (type fixe).

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::controles::{self, texte};
use super::questions::VARIABLES_DESSIN;
use super::usages;
use crate::catalogue::catalogue_propre;
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::expression::dictionnaire::type_donnee;
use crate::expression::{TypeExpr, Usage};

const ENTITE: &str = "variable";
const TYPES: &[&str] = &["nombre", "texte", "booleen", "date"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Variable {
    pub id: Option<i64>,
    pub code: String,
    #[serde(rename = "type")]
    pub type_donnee: String,
    pub unite_id: Option<i64>,
    pub valeur_defaut: Option<String>,
    pub expression: Option<String>,
    pub description: Option<String>,
    /// Lecture seule : variable réservée au dessin.
    #[serde(default, skip_deserializing)]
    pub dessin: bool,
    /// Lecture seule : réponses et articles qui lui donnent une valeur ; formules qui la lisent.
    #[serde(default, skip_deserializing)]
    pub reponses: i64,
    #[serde(default, skip_deserializing)]
    pub articles: i64,
    #[serde(default, skip_deserializing)]
    pub formules: i64,
}

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message.into()))
}

/// Le type d'une variable en clair, pour un message (jamais son code « booleen »).
fn libelle_type(type_donnee: &str) -> String {
    match type_donnee {
        "nombre" => tr!(sens = "type de variable"; "nombre"),
        "texte" => tr!(sens = "type de variable"; "texte"),
        "booleen" => tr!(sens = "type de variable"; "oui ou non"),
        "date" => tr!(sens = "type de variable"; "date"),
        autre => autre.to_string(),
    }
}

fn dessin(code: &str) -> Option<&'static str> {
    VARIABLES_DESSIN.iter().find(|(c, ..)| *c == code).map(|(_, t, _)| *t)
}

pub fn lister(conn: &Connection) -> Resultat<Vec<Variable>> {
    let mut liste: Vec<Variable> = conn
        .prepare(
            "SELECT v.id, v.code, v.type, v.unite_id, v.valeur_defaut, v.expression, v.description,
                    (SELECT count(DISTINCT reponse_id) FROM questions_reponses_variables x WHERE x.variable_id = v.id),
                    (SELECT count(*) FROM articles_variables a WHERE a.variable_id = v.id)
               FROM variables v WHERE v.catalogue_id = ?1 ORDER BY v.code",
        )?
        .query_map([catalogue_propre(conn)?], |r| {
            Ok(Variable {
                id: r.get(0)?,
                code: r.get(1)?,
                type_donnee: r.get(2)?,
                unite_id: r.get(3)?,
                valeur_defaut: r.get(4)?,
                expression: r.get(5)?,
                description: r.get(6)?,
                dessin: false,
                reponses: r.get(7)?,
                articles: r.get(8)?,
                formules: 0,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    for v in &mut liste {
        v.dessin = dessin(&v.code).is_some();
        v.formules = usages::references_a(conn, &v.code)?.len() as i64;
    }
    Ok(liste)
}

fn lire(conn: &Connection, id: i64) -> Resultat<Variable> {
    lister(conn)?.into_iter().find(|v| v.id == Some(id)).ok_or_else(|| AppError::validation("id", tr!("Variable introuvable.")))
}

/// Enregistre une variable (création ou modification) ; son identifiant.
pub fn enregistrer(conn: &mut Connection, s: Variable) -> Resultat<i64> {
    let code = s.code.trim().to_string();
    if code.is_empty() {
        return erreur("code", tr!("Le code de la variable est obligatoire."));
    }
    controles::code_valide(&code, "code")?;
    if !TYPES.contains(&s.type_donnee.as_str()) {
        return erreur("type", tr!("Type inconnu."));
    }
    if let Some(t) = dessin(&code) {
        if t != s.type_donnee {
            return erreur("type", tr!("« {code} » est réservée au dessin : son type est « {type_variable} ».", code = code, type_variable = libelle_type(t)));
        }
    }
    if let Some(m) = controles::code_occupe(conn, &code, None, s.id)? {
        return Err(AppError::Doublon { champ: "code".into(), message: m });
    }
    let ancienne = match s.id {
        Some(id) => Some(lire(conn, id)?),
        None => None,
    };
    if let Some(a) = &ancienne {
        let utilisee = a.reponses > 0 || a.articles > 0 || a.formules > 0;
        if a.code != code && a.formules > 0 {
            let u = usages::references_a(conn, &a.code)?;
            let message = match u.first() {
                Some(exemple) => tr!(
                    "La variable « {variable} » est utilisée par {nombre} formule(s) (par exemple : {exemple}) : changer son code est impossible tant qu'elles l'utilisent.",
                    variable = a.code,
                    nombre = u.len(),
                    exemple = exemple
                ),
                None => tr!(
                    "La variable « {variable} » est utilisée par {nombre} formule(s) : changer son code est impossible tant qu'elles l'utilisent.",
                    variable = a.code,
                    nombre = u.len()
                ),
            };
            return erreur("code", message);
        }
        if a.type_donnee != s.type_donnee && utilisee {
            return erreur("type", tr!("Cette variable a déjà des valeurs ou des formules : son type ne change plus."));
        }
    }
    if let Some(d) = texte(&s.valeur_defaut) {
        if super::etat::valeur_typee(&s.type_donnee, &d) == crate::expression::Valeur::Null {
            return erreur("valeurDefaut", tr!("Valeur par défaut : {type_variable} attendu.", type_variable = libelle_type(&s.type_donnee)));
        }
    }
    let mut dico = controles::dictionnaire_large(conn)?;
    if let Some(a) = &ancienne {
        dico.variables.remove(&a.code);
    }
    if let Some(genre) = controles::formule(&dico, &s.expression, Usage::Valeur, "expression")? {
        let attendu = type_donnee(&s.type_donnee);
        if genre != TypeExpr::Inconnu && genre != attendu {
            return erreur("expression", tr!("La formule ne donne pas une valeur de type « {type_variable} ».", type_variable = libelle_type(&s.type_donnee)));
        }
    }
    let tx = conn.transaction()?;
    let catalogue = catalogue_propre(&tx)?;
    let id = match s.id {
        Some(id) => {
            tx.execute(
                "UPDATE variables SET code = ?1, type = ?2, unite_id = ?3, valeur_defaut = ?4, expression = ?5, description = ?6 WHERE id = ?7",
                rusqlite::params![code, s.type_donnee, s.unite_id, texte(&s.valeur_defaut), texte(&s.expression), texte(&s.description), id],
            )?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO variables (catalogue_id, code, type, unite_id, valeur_defaut, expression, description) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                rusqlite::params![catalogue, code, s.type_donnee, s.unite_id, texte(&s.valeur_defaut), texte(&s.expression), texte(&s.description)],
            )?;
            tx.last_insert_rowid()
        }
    };
    let action = if s.id.is_some() { ActionAudit::Modification } else { ActionAudit::Creation };
    audit::tracer(&tx, ENTITE, id, action, Some(&json!({ "code": code })))?;
    tx.commit()?;
    Ok(id)
}

/// Supprime une variable que rien n'utilise.
pub fn supprimer(conn: &mut Connection, id: i64) -> Resultat<()> {
    let v = lire(conn, id)?;
    if v.formules > 0 {
        let u = usages::references_a(conn, &v.code)?;
        let message = match u.first() {
            Some(exemple) => tr!(
                "La variable « {variable} » est utilisée par {nombre} formule(s) (par exemple : {exemple}) : la supprimer est impossible tant qu'elles l'utilisent.",
                variable = v.code,
                nombre = u.len(),
                exemple = exemple
            ),
            None => tr!(
                "La variable « {variable} » est utilisée par {nombre} formule(s) : la supprimer est impossible tant qu'elles l'utilisent.",
                variable = v.code,
                nombre = u.len()
            ),
        };
        return erreur("id", message);
    }
    if v.reponses > 0 || v.articles > 0 {
        return erreur(
            "id",
            tr!(
                "« {variable} » reçoit une valeur de {reponses} réponse(s) et {articles} article(s) : retirez ces valeurs d'abord.",
                variable = v.code,
                reponses = v.reponses,
                articles = v.articles
            ),
        );
    }
    let tx = conn.transaction()?;
    let existe: Option<i64> = tx.query_row("SELECT id FROM variables WHERE id = ?1", [id], |r| r.get(0)).optional()?;
    if existe.is_some() {
        tx.execute("DELETE FROM variables WHERE id = ?1", [id])?;
        audit::tracer(&tx, ENTITE, id, ActionAudit::Suppression, Some(&json!({ "code": v.code })))?;
    }
    tx.commit()?;
    Ok(())
}
