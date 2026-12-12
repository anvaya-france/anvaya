//! Réglages d'un article configurable (étape C6b-2) : bornes et valeur par défaut des
//! questions, réponses proposées (liste limitée), réponses de série, prix propres des réponses,
//! valeurs des variables. Tables `articles_questions`, `articles_questions_reponses`,
//! `articles_variables` ; le moteur (C6a) les lit déjà.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::controles::{self, texte};
use super::modele::TypeQuestion;
use super::questions::{prix_de, ModePrixReponse, PrixReponse, VARIABLES_DESSIN};
use crate::catalogue::model::{SaisieBareme, SaisieLigneGrille};
use crate::catalogue::repo;
use crate::catalogue::tarification::SorteBareme;
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::expression::{Usage, Valeur};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReglageReponse {
    pub reponse_id: i64,
    #[serde(default, skip_deserializing)]
    pub code: String,
    #[serde(default, skip_deserializing)]
    pub libelle: String,
    /// Proposée quand la liste est limitée.
    #[serde(default)]
    pub proposee: bool,
    #[serde(default)]
    pub de_serie: bool,
    /// Prix propre à l'article ; « aucun » : le prix de la réponse.
    #[serde(default)]
    pub prix: PrixReponse,
    /// Lecture seule : le prix de la réponse elle-même.
    #[serde(default, skip_deserializing)]
    pub prix_reponse: PrixReponse,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReglageQuestion {
    pub question_id: i64,
    #[serde(default, skip_deserializing)]
    pub code: String,
    #[serde(default, skip_deserializing)]
    pub libelle: String,
    #[serde(default, skip_deserializing, rename = "type")]
    pub type_question: String,
    /// Lecture seule : l'étape (« Vantail › Ouverture » pour un sous-produit).
    #[serde(default, skip_deserializing)]
    pub etape: String,
    #[serde(default, skip_deserializing)]
    pub unite: Option<String>,
    /// Lecture seule : bornes et valeur par défaut de la question.
    #[serde(default, skip_deserializing)]
    pub min_question: Option<f64>,
    #[serde(default, skip_deserializing)]
    pub max_question: Option<f64>,
    #[serde(default, skip_deserializing)]
    pub defaut_question: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub defaut: Option<String>,
    /// Liste limitée : seules les réponses proposées.
    #[serde(default)]
    pub liste: bool,
    #[serde(default)]
    pub reponses: Vec<ReglageReponse>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValeurVariable {
    pub variable_id: i64,
    #[serde(default, skip_deserializing)]
    pub code: String,
    #[serde(default, skip_deserializing, rename = "type")]
    pub type_donnee: String,
    #[serde(default, skip_deserializing)]
    pub dessin: bool,
    #[serde(default, skip_deserializing)]
    pub defaut: Option<String>,
    pub valeur: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReglagesArticle {
    #[serde(default, skip_deserializing)]
    pub article_id: i64,
    #[serde(default, skip_deserializing)]
    pub designation: String,
    #[serde(default)]
    pub questions: Vec<ReglageQuestion>,
    #[serde(default)]
    pub variables: Vec<ValeurVariable>,
}

fn erreur<T>(champ: impl Into<String>, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ.into(), message.into()))
}

/// Modèle de configuration de l'article.
fn modele_de(conn: &Connection, article_id: i64) -> Resultat<(i64, String)> {
    let ligne: Option<(Option<i64>, String)> = conn
        .query_row("SELECT modele_configuration_id, designation FROM articles WHERE id = ?1", [article_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    match ligne {
        None => erreur("articleId", "Cet article n'existe pas."),
        Some((None, d)) => erreur("articleId", format!("« {d} » n'a pas de modèle de configuration.")),
        Some((Some(m), d)) => Ok((m, d)),
    }
}

/// Questions de l'arbre du modèle (produit puis sous-produits), dans l'ordre des étapes,
/// sans doublon : (id, code, libellé, type, unité, min, max, défaut, étape).
#[allow(clippy::type_complexity)]
pub(crate) fn questions_de_l_arbre(
    conn: &Connection,
    modele: i64,
) -> Resultat<Vec<(i64, String, String, String, Option<String>, Option<f64>, Option<f64>, Option<String>, String)>> {
    let mut liste = Vec::new();
    let mut vues: HashSet<i64> = HashSet::new();
    let mut modeles_vus: HashSet<i64> = HashSet::new();
    fn parcourir(
        conn: &Connection,
        modele: i64,
        prefixe: &str,
        liste: &mut Vec<(i64, String, String, String, Option<String>, Option<f64>, Option<f64>, Option<String>, String)>,
        vues: &mut HashSet<i64>,
        modeles_vus: &mut HashSet<i64>,
    ) -> Resultat<()> {
        if !modeles_vus.insert(modele) {
            return Ok(());
        }
        let mut stmt = conn.prepare(
            "SELECT q.id, q.code, q.libelle, q.type, u.code, q.valeur_min, q.valeur_max, q.valeur_defaut, e.libelle
               FROM modeles_etapes_questions m JOIN questions q ON q.id = m.question_id
               JOIN modeles_etapes e ON e.id = m.etape_id LEFT JOIN unites u ON u.id = q.unite_id
              WHERE m.modele_id = ?1 ORDER BY e.ordre, e.id, m.ordre",
        )?;
        let lignes: Vec<_> = stmt
            .query_map([modele], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get::<_, String>(8)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for (id, code, libelle, genre, unite, min, max, defaut, etape) in lignes {
            if vues.insert(id) {
                liste.push((id, code, libelle, genre, unite, min, max, defaut, format!("{prefixe}{etape}")));
            }
        }
        let enfants: Vec<(i64, String)> = conn
            .prepare(
                "SELECT s.modele_enfant_id, m.nom FROM modeles_sous_produits s JOIN modeles_configuration m ON m.id = s.modele_enfant_id
                  WHERE s.modele_id = ?1 ORDER BY s.ordre, s.id",
            )?
            .query_map([modele], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (enfant, nom) in enfants {
            parcourir(conn, enfant, &format!("{nom} › "), liste, vues, modeles_vus)?;
        }
        Ok(())
    }
    parcourir(conn, modele, "", &mut liste, &mut vues, &mut modeles_vus)?;
    Ok(liste)
}

pub fn lire(conn: &Connection, article_id: i64) -> Resultat<ReglagesArticle> {
    let (modele, designation) = modele_de(conn, article_id)?;
    let reglages: HashMap<i64, (Option<f64>, Option<f64>, Option<String>, bool)> = conn
        .prepare("SELECT question_id, valeur_min, valeur_max, valeur_defaut, filtre_reponses = 'liste' FROM articles_questions WHERE article_id = ?1")?
        .query_map([article_id], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))))?
        .collect::<rusqlite::Result<_>>()?;
    let reponses_article: HashMap<i64, (Option<i64>, bool)> = conn
        .prepare("SELECT reponse_id, bareme_id, de_serie FROM articles_questions_reponses WHERE article_id = ?1")?
        .query_map([article_id], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
        .collect::<rusqlite::Result<_>>()?;
    let mut questions = Vec::new();
    for (id, code, libelle, genre, unite, min_q, max_q, defaut_q, etape) in questions_de_l_arbre(conn, modele)? {
        let (min, max, defaut, liste) = reglages.get(&id).cloned().unwrap_or((None, None, None, false));
        let lues: Vec<(i64, String, String, Option<i64>, bool)> = conn
            .prepare("SELECT id, code, libelle, bareme_id, prix_article FROM questions_reponses WHERE question_id = ?1 ORDER BY ordre, id")?
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut reponses = Vec::new();
        for (rid, rcode, rlibelle, bareme, prix_article) in lues {
            let article = reponses_article.get(&rid);
            reponses.push(ReglageReponse {
                reponse_id: rid,
                code: rcode,
                libelle: rlibelle,
                proposee: !liste || article.is_some(),
                de_serie: article.is_some_and(|a| a.1),
                prix: prix_de(conn, article.and_then(|a| a.0))?,
                prix_reponse: if prix_article {
                    PrixReponse { mode: ModePrixReponse::Article, prix: None, formule: None }
                } else {
                    prix_de(conn, bareme)?
                },
            });
        }
        questions.push(ReglageQuestion {
            question_id: id,
            code,
            libelle,
            type_question: genre,
            etape,
            unite,
            min_question: min_q,
            max_question: max_q,
            defaut_question: defaut_q,
            min,
            max,
            defaut,
            liste,
            reponses,
        });
    }
    let valeurs: HashMap<i64, String> = conn
        .prepare("SELECT variable_id, valeur FROM articles_variables WHERE article_id = ?1")?
        .query_map([article_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let variables = conn
        .prepare("SELECT id, code, type, valeur_defaut FROM variables WHERE catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre') ORDER BY code")?
        .query_map([], |r| {
            let code: String = r.get(1)?;
            Ok(ValeurVariable {
                variable_id: r.get(0)?,
                dessin: VARIABLES_DESSIN.iter().any(|(c, ..)| *c == code),
                code,
                type_donnee: r.get(2)?,
                defaut: r.get(3)?,
                valeur: None,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .map(|mut v| {
            v.valeur = valeurs.get(&v.variable_id).cloned();
            v
        })
        .collect();
    Ok(ReglagesArticle { article_id, designation, questions, variables })
}

/// Enregistre les réglages de l'article ; renvoie ce qui est enregistré.
pub fn enregistrer(conn: &mut Connection, article_id: i64, s: ReglagesArticle) -> Resultat<ReglagesArticle> {
    let tx = conn.transaction()?;
    enregistrer_dans(&tx, article_id, &s)?;
    tx.commit()?;
    lire(conn, article_id)
}

pub(crate) fn enregistrer_dans(tx: &Transaction<'_>, article_id: i64, s: &ReglagesArticle) -> Resultat<()> {
    let (modele, _) = modele_de(tx, article_id)?;
    let arbre: HashMap<i64, String> = questions_de_l_arbre(tx, modele)?.into_iter().map(|q| (q.0, q.3)).collect();
    let dico = controles::dictionnaire_large(tx)?;
    let mut vues: HashSet<i64> = HashSet::new();
    for (i, q) in s.questions.iter().enumerate() {
        let champ = |c: &str| format!("questions.{i}.{c}");
        let Some(genre) = arbre.get(&q.question_id).and_then(|g| TypeQuestion::parse(g)) else {
            return erreur(format!("questions.{i}"), "Cette question n'est pas dans le modèle de l'article.");
        };
        if !vues.insert(q.question_id) {
            return erreur(format!("questions.{i}"), "Question en double.");
        }
        if let (Some(min), Some(max)) = (q.min, q.max) {
            if max < min {
                return erreur(champ("max"), "Le maximum est plus petit que le minimum.");
            }
        }
        let reponses: HashMap<i64, String> = tx
            .prepare("SELECT id, code FROM questions_reponses WHERE question_id = ?1")?
            .query_map([q.question_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (k, r) in q.reponses.iter().enumerate() {
            if !reponses.contains_key(&r.reponse_id) {
                return erreur(format!("questions.{i}.reponses.{k}"), "Cette réponse n'est pas celle de la question.");
            }
        }
        let proposees: Vec<&ReglageReponse> = q.reponses.iter().filter(|r| !q.liste || r.proposee).collect();
        if genre.est_choix() && q.liste {
            if proposees.is_empty() {
                return erreur(champ("reponses"), "Une liste limitée propose au moins une réponse.");
            }
            if let Some((k, r)) = q.reponses.iter().enumerate().find(|(_, r)| r.de_serie && !r.proposee) {
                return erreur(format!("questions.{i}.reponses.{k}.deSerie"), format!("« {} » est de série : elle doit être proposée.", r.libelle));
            }
        }
        if let Some(d) = texte(&q.defaut) {
            let ok = match genre {
                TypeQuestion::ChoixUnique | TypeQuestion::ChoixMultiple => d.split(';').map(str::trim).filter(|x| !x.is_empty()).all(|x| {
                    q.reponses.iter().any(|r| reponses.get(&r.reponse_id).is_some_and(|c| c.eq_ignore_ascii_case(x)) && (!q.liste || r.proposee))
                }),
                TypeQuestion::Nombre => super::etat::decimal(&d).is_some(),
                TypeQuestion::Booleen => super::etat::valeur_typee("booleen", &d) != Valeur::Null,
                _ => true,
            };
            if !ok {
                let attendu = if genre.est_choix() { "le code d'une réponse proposée" } else { "une valeur du bon type" };
                return erreur(champ("defaut"), format!("Valeur par défaut : {attendu} est attendu."));
            }
        }
        for (k, r) in q.reponses.iter().enumerate() {
            let champ_prix = format!("questions.{i}.reponses.{k}.prix");
            match r.prix.mode {
                ModePrixReponse::Aucun => {}
                ModePrixReponse::Article => return erreur(champ_prix, "Pour cet article : un prix fixe ou une formule."),
                ModePrixReponse::Fixe => {
                    if !r.prix.prix.is_some_and(|p| p >= 0) {
                        return erreur(champ_prix, "Indiquez le prix (0 ou plus).");
                    }
                }
                ModePrixReponse::Formule => {
                    if texte(&r.prix.formule).is_none() {
                        return erreur(champ_prix, "Indiquez la formule du prix (en euros).");
                    }
                    controles::formule(&dico, &r.prix.formule, Usage::FormuleGrille, &champ_prix)?;
                }
            }
        }
    }
    for (k, v) in s.variables.iter().enumerate() {
        let genre: Option<String> = tx.query_row("SELECT type FROM variables WHERE id = ?1", [v.variable_id], |r| r.get(0)).optional()?;
        let Some(genre) = genre else {
            return erreur(format!("variables.{k}"), "Variable introuvable.");
        };
        if let Some(t) = texte(&v.valeur) {
            if super::etat::valeur_typee(&genre, &t) == Valeur::Null {
                return erreur(format!("variables.{k}.valeur"), format!("Valeur attendue : {genre}."));
            }
        }
    }

    // Écriture : les réglages de l'article sont réécrits ; ses anciens prix propres supprimés.
    let anciens: Vec<i64> = tx
        .prepare("SELECT bareme_id FROM articles_questions_reponses WHERE article_id = ?1 AND bareme_id IS NOT NULL")?
        .query_map([article_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute("DELETE FROM articles_questions WHERE article_id = ?1", [article_id])?;
    tx.execute("DELETE FROM articles_questions_reponses WHERE article_id = ?1", [article_id])?;
    tx.execute("DELETE FROM articles_variables WHERE article_id = ?1", [article_id])?;
    for q in &s.questions {
        let genre = arbre.get(&q.question_id).and_then(|g| TypeQuestion::parse(g));
        let nombre = genre == Some(TypeQuestion::Nombre);
        let liste = q.liste && genre.is_some_and(TypeQuestion::est_choix);
        let (min, max) = if nombre { (q.min, q.max) } else { (None, None) };
        let defaut = texte(&q.defaut);
        if min.is_some() || max.is_some() || defaut.is_some() || liste {
            tx.execute(
                "INSERT INTO articles_questions (article_id, question_id, filtre_reponses, valeur_min, valeur_max, valeur_defaut)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![article_id, q.question_id, if liste { "liste" } else { "toutes" }, min, max, defaut],
            )?;
        }
        for r in &q.reponses {
            let propre = r.prix.mode != ModePrixReponse::Aucun;
            if !(r.de_serie || propre || (liste && r.proposee)) {
                continue;
            }
            let bareme = if propre {
                let nom: String = tx.query_row("SELECT libelle FROM questions_reponses WHERE id = ?1", [r.reponse_id], |x| x.get(0))?;
                Some(repo::inserer_bareme(
                    tx,
                    &SaisieBareme {
                        nom: Some(format!("{nom} (article {article_id})")),
                        sorte: SorteBareme::Vente,
                        prix: if r.prix.mode == ModePrixReponse::Fixe { r.prix.prix } else { None },
                        lignes: if r.prix.mode == ModePrixReponse::Formule {
                            vec![SaisieLigneGrille { formule: texte(&r.prix.formule), ..Default::default() }]
                        } else {
                            Vec::new()
                        },
                        ..Default::default()
                    },
                )?)
            } else {
                None
            };
            tx.execute(
                "INSERT INTO articles_questions_reponses (article_id, question_id, reponse_id, bareme_id, de_serie) VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![article_id, q.question_id, r.reponse_id, bareme, r.de_serie],
            )?;
        }
    }
    for v in &s.variables {
        if let Some(t) = texte(&v.valeur) {
            tx.execute("INSERT INTO articles_variables (article_id, variable_id, valeur) VALUES (?1, ?2, ?3)", rusqlite::params![article_id, v.variable_id, t])?;
        }
    }
    for b in anciens {
        controles::supprimer_bareme(tx, b)?;
    }
    audit::tracer(tx, "article", article_id, ActionAudit::Modification, Some(&json!({ "champs": ["configuration"] })))?;
    Ok(())
}
