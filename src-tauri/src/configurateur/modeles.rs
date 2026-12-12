//! Éditeur de modèles du configurateur (étape C6b) : étapes et emplacements de sous-produits
//! (rangés ensemble), questions placées dans les étapes, règles de configuration, texte de
//! ligne, dessin. Enregistré d'un bloc, par id ; chaque formule est vérifiée avec le
//! dictionnaire du modèle, l'erreur sous son champ.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::controles::{self, texte};
use crate::catalogue::catalogue_propre;
use crate::commun::audit::{self, ActionAudit};
use crate::commun::saisie::code_depuis_nom;
use crate::error::{AppError, Resultat};
use crate::expression::syntaxe::Genre;
use crate::expression::{Dictionnaire, Expression, Usage};

const ENTITE: &str = "modele_configuration";
pub const ACTIONS: &[&str] = &["fixer_reponse", "visibilite", "ajouter_article", "retirer_article", "bloquer", "avertir"];

fn vrai() -> bool {
    true
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieEtape {
    pub id: Option<i64>,
    pub code: Option<String>,
    pub libelle: String,
    pub description: Option<String>,
    #[serde(default)]
    pub facultative: bool,
    #[serde(default)]
    pub questions: Vec<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieSousProduit {
    pub id: Option<i64>,
    pub code: String,
    pub libelle: String,
    pub modele_enfant_id: Option<i64>,
    pub article_id: Option<i64>,
    #[serde(default)]
    pub nombre_min: i64,
    pub nombre_max: Option<i64>,
    pub expression_nombre: Option<String>,
}

/// Élément de la liste des étapes : une étape, ou un emplacement de sous-produits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "genre", rename_all = "camelCase")]
pub enum Element {
    Etape(SaisieEtape),
    SousProduit(SaisieSousProduit),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieRegle {
    pub id: Option<i64>,
    pub nom: String,
    pub action: String,
    pub condition: Option<String>,
    pub cible: Option<String>,
    pub expression: Option<String>,
    pub message: Option<String>,
    #[serde(default = "vrai")]
    pub actif: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieModele {
    pub id: Option<i64>,
    pub code: Option<String>,
    pub nom: String,
    pub texte_devis: Option<String>,
    #[serde(default = "aucun")]
    pub dessin: String,
    #[serde(default = "vrai")]
    pub actif: bool,
    #[serde(default)]
    pub elements: Vec<Element>,
    #[serde(default)]
    pub regles: Vec<SaisieRegle>,
}

fn aucun() -> String {
    "aucun".into()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionPlacee {
    pub id: i64,
    pub code: String,
    pub libelle: String,
    #[serde(rename = "type")]
    pub type_question: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleLie {
    pub id: i64,
    pub code: String,
    pub designation: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PointDessin {
    pub libelle: String,
    pub ok: bool,
}

/// Fiche du modèle pour l'éditeur.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeleDetail {
    #[serde(flatten)]
    pub modele: SaisieModele,
    /// Questions placées dans les étapes (libellé, type), par id.
    pub questions: Vec<QuestionPlacee>,
    pub articles: Vec<ArticleLie>,
    /// Modèles qui l'utilisent comme sous-produit.
    pub parents: Vec<super::questions::ModeleUtilisateur>,
    /// Ce que le dessin de menuiserie trouve dans le modèle.
    pub controle_dessin: Vec<PointDessin>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeleResume {
    pub id: i64,
    pub code: String,
    pub nom: String,
    pub actif: bool,
    pub dessin: String,
    pub etapes: i64,
    pub questions: i64,
    pub regles: i64,
    pub articles: Vec<ArticleLie>,
    pub parents: Vec<String>,
}

fn erreur<T>(champ: impl Into<String>, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ.into(), message.into()))
}

pub fn lister(conn: &Connection) -> Resultat<Vec<ModeleResume>> {
    let mut liste: Vec<ModeleResume> = conn
        .prepare(
            "SELECT m.id, m.code, m.nom, m.actif, m.dessin,
                    (SELECT count(*) FROM modeles_etapes e WHERE e.modele_id = m.id),
                    (SELECT count(*) FROM modeles_etapes_questions q WHERE q.modele_id = m.id),
                    (SELECT count(*) FROM regles r WHERE r.modele_configuration_id = m.id),
                    (SELECT group_concat(p.nom, '|') FROM modeles_sous_produits s JOIN modeles_configuration p ON p.id = s.modele_id
                      WHERE s.modele_enfant_id = m.id)
               FROM modeles_configuration m WHERE m.catalogue_id = ?1 ORDER BY m.nom COLLATE NOCASE",
        )?
        .query_map([catalogue_propre(conn)?], |r| {
            let parents: Option<String> = r.get(8)?;
            Ok(ModeleResume {
                id: r.get(0)?,
                code: r.get(1)?,
                nom: r.get(2)?,
                actif: r.get(3)?,
                dessin: r.get(4)?,
                etapes: r.get(5)?,
                questions: r.get(6)?,
                regles: r.get(7)?,
                articles: Vec::new(),
                parents: parents.map(|p| p.split('|').map(String::from).collect()).unwrap_or_default(),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    for m in &mut liste {
        m.articles = articles_de(conn, m.id)?;
    }
    Ok(liste)
}

fn articles_de(conn: &Connection, modele: i64) -> Resultat<Vec<ArticleLie>> {
    Ok(conn
        .prepare("SELECT id, code, designation FROM articles WHERE modele_configuration_id = ?1 ORDER BY code COLLATE NOCASE")?
        .query_map([modele], |r| Ok(ArticleLie { id: r.get(0)?, code: r.get(1)?, designation: r.get(2)? }))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<ModeleDetail> {
    let (code, nom, texte_devis, dessin, actif): (String, String, Option<String>, String, bool) = conn
        .query_row(
            "SELECT code, nom, texte_devis, dessin, actif FROM modeles_configuration
              WHERE id = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", "Modèle introuvable."))?;
    let mut elements: Vec<(i64, u8, Element)> = Vec::new();
    let etapes: Vec<(i64, i64, SaisieEtape)> = conn
        .prepare("SELECT id, ordre, code, libelle, description, facultative FROM modeles_etapes WHERE modele_id = ?1 ORDER BY ordre, id")?
        .query_map([id], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                SaisieEtape { id: r.get(0)?, code: r.get(2)?, libelle: r.get(3)?, description: r.get(4)?, facultative: r.get(5)?, questions: Vec::new() },
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    for (eid, ordre, mut e) in etapes {
        e.questions = conn
            .prepare("SELECT question_id FROM modeles_etapes_questions WHERE etape_id = ?1 ORDER BY ordre, question_id")?
            .query_map([eid], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        elements.push((ordre, 0, Element::Etape(e)));
    }
    let sous: Vec<(i64, SaisieSousProduit)> = conn
        .prepare(
            "SELECT ordre, id, code, libelle, modele_enfant_id, article_id, nombre_min, nombre_max, expression_nombre
               FROM modeles_sous_produits WHERE modele_id = ?1 ORDER BY ordre, id",
        )?
        .query_map([id], |r| {
            Ok((
                r.get(0)?,
                SaisieSousProduit {
                    id: r.get(1)?,
                    code: r.get(2)?,
                    libelle: r.get(3)?,
                    modele_enfant_id: r.get(4)?,
                    article_id: r.get(5)?,
                    nombre_min: r.get(6)?,
                    nombre_max: r.get(7)?,
                    expression_nombre: r.get(8)?,
                },
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    for (ordre, s) in sous {
        elements.push((ordre, 1, Element::SousProduit(s)));
    }
    elements.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let regles: Vec<SaisieRegle> = conn
        .prepare(
            "SELECT id, nom, action, condition, cible, expression, message, actif FROM regles
              WHERE modele_configuration_id = ?1 AND evenement = 'configuration' ORDER BY priorite DESC, id",
        )?
        .query_map([id], |r| {
            Ok(SaisieRegle {
                id: r.get(0)?,
                nom: r.get(1)?,
                action: r.get(2)?,
                condition: r.get(3)?,
                cible: r.get(4)?,
                expression: r.get(5)?,
                message: r.get(6)?,
                actif: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let questions: Vec<QuestionPlacee> = conn
        .prepare(
            "SELECT q.id, q.code, q.libelle, q.type FROM modeles_etapes_questions m JOIN questions q ON q.id = m.question_id
              WHERE m.modele_id = ?1",
        )?
        .query_map([id], |r| Ok(QuestionPlacee { id: r.get(0)?, code: r.get(1)?, libelle: r.get(2)?, type_question: r.get(3)? }))?
        .collect::<rusqlite::Result<_>>()?;
    let parents: Vec<super::questions::ModeleUtilisateur> = conn
        .prepare(
            "SELECT DISTINCT p.id, p.code, p.nom FROM modeles_sous_produits s JOIN modeles_configuration p ON p.id = s.modele_id
              WHERE s.modele_enfant_id = ?1 ORDER BY p.nom",
        )?
        .query_map([id], |r| Ok(super::questions::ModeleUtilisateur { id: r.get(0)?, code: r.get(1)?, nom: r.get(2)? }))?
        .collect::<rusqlite::Result<_>>()?;
    let modele = SaisieModele {
        id: Some(id),
        code: Some(code),
        nom,
        texte_devis,
        dessin: dessin.clone(),
        actif,
        elements: elements.into_iter().map(|(_, _, e)| e).collect(),
        regles,
    };
    let controle_dessin = if dessin == "menuiserie" { controle_dessin(conn, &modele)? } else { Vec::new() };
    Ok(ModeleDetail { modele, questions, articles: articles_de(conn, id)?, parents, controle_dessin })
}

/// Questions du modèle et de ses modèles enfants (récursivement) : ids.
fn questions_profondes(conn: &Connection, modele: &SaisieModele, vus: &mut HashSet<i64>) -> Resultat<Vec<i64>> {
    let mut ids: Vec<i64> = modele
        .elements
        .iter()
        .filter_map(|e| match e {
            Element::Etape(e) => Some(e.questions.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    for e in &modele.elements {
        if let Element::SousProduit(s) = e {
            if let Some(enfant) = s.modele_enfant_id.filter(|m| vus.insert(*m)) {
                if let Ok(d) = lire(conn, enfant) {
                    ids.extend(questions_profondes(conn, &d.modele, vus)?);
                }
            }
        }
    }
    Ok(ids)
}

/// Ce que le dessin de menuiserie trouvera dans le modèle (avertissements, pas des refus).
fn controle_dessin(conn: &Connection, modele: &SaisieModele) -> Resultat<Vec<PointDessin>> {
    let ids = questions_profondes(conn, modele, &mut HashSet::new())?;
    let mut codes: HashSet<String> = HashSet::new();
    let mut variables: HashSet<String> = HashSet::new();
    for id in &ids {
        if let Some(c) = conn.query_row("SELECT code FROM questions WHERE id = ?1", [id], |r| r.get::<_, String>(0)).optional()? {
            codes.insert(c);
        }
        let mut stmt = conn.prepare(
            "SELECT DISTINCT x.code FROM questions_reponses r JOIN questions_reponses_variables v ON v.reponse_id = r.id
               JOIN variables x ON x.id = v.variable_id WHERE r.question_id = ?1",
        )?;
        for v in stmt.query_map([id], |r| r.get::<_, String>(0))? {
            variables.insert(v?);
        }
    }
    let emplacement_vantaux = modele.elements.iter().any(|e| matches!(e, Element::SousProduit(s) if s.code == super::dessin::EMPLACEMENT_VANTAUX));
    Ok(vec![
        PointDessin { libelle: "Questions « largeur » et « hauteur » (cotes en mm)".into(), ok: codes.contains("largeur") && codes.contains("hauteur") },
        PointDessin {
            libelle: "Vantaux : emplacement « vantaux », ou réponses qui fixent le nombre de vantaux".into(),
            ok: emplacement_vantaux || variables.contains("dessin_vantaux"),
        },
        PointDessin { libelle: "Ouvertures : réponses qui fixent le symbole d'ouverture".into(), ok: variables.contains("dessin_ouverture") },
        PointDessin {
            libelle: "Couleurs : réponses qui fixent la teinte ou les couleurs".into(),
            ok: ["dessin_couleur", "dessin_couleur_int", "dessin_couleur_ext"].iter().any(|c| variables.contains(*c)),
        },
    ])
}

/// Le modèle `depart` mène-t-il à `cible` par ses sous-produits (en tenant compte de la saisie) ?
fn mene_a(conn: &Connection, depart: i64, cible: i64, modele_saisi: Option<i64>, enfants_saisis: &[i64], vus: &mut HashSet<i64>) -> Resultat<bool> {
    if depart == cible {
        return Ok(true);
    }
    if !vus.insert(depart) {
        return Ok(false);
    }
    let enfants: Vec<i64> = if Some(depart) == modele_saisi {
        enfants_saisis.to_vec()
    } else {
        conn.prepare("SELECT modele_enfant_id FROM modeles_sous_produits WHERE modele_id = ?1")?
            .query_map([depart], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    for e in enfants {
        if mene_a(conn, e, cible, modele_saisi, enfants_saisis, vus)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Texte littéral d'une formule réduite à une chaîne (`'cle'`).
fn litteral(t: &str) -> Option<String> {
    match Expression::analyser(t).ok()?.racine.genre {
        Genre::Texte(s) => Some(s),
        _ => None,
    }
}

fn verifier_regles(tx: &Transaction<'_>, s: &SaisieModele, dico: &Dictionnaire, questions_modele: &HashMap<String, i64>) -> Resultat<()> {
    let mut noms: HashSet<String> = HashSet::new();
    for (i, r) in s.regles.iter().enumerate() {
        let champ = |c: &str| format!("regles.{i}.{c}");
        let Some(nom) = texte(&Some(r.nom.clone())) else {
            return erreur(champ("nom"), "Le nom de la règle est obligatoire.");
        };
        if !noms.insert(nom.to_lowercase()) {
            return Err(AppError::Doublon { champ: champ("nom"), message: "Deux règles du modèle portent ce nom.".into() });
        }
        let prise: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM regles WHERE catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')
                             AND nom = ?1 COLLATE NOCASE AND id IS NOT ?2)",
            rusqlite::params![nom, r.id],
            |r| r.get(0),
        )?;
        if prise {
            return Err(AppError::Doublon { champ: champ("nom"), message: "Une autre règle du catalogue porte déjà ce nom.".into() });
        }
        if !ACTIONS.contains(&r.action.as_str()) {
            return erreur(champ("action"), "Action inconnue.");
        }
        controles::formule(dico, &r.condition, Usage::Condition, &champ("condition"))?;
        match r.action.as_str() {
            "fixer_reponse" | "visibilite" => {
                let Some(cible) = texte(&r.cible) else {
                    return erreur(champ("cible"), "Choisissez la question visée.");
                };
                if !questions_modele.contains_key(&cible) {
                    return erreur(champ("cible"), format!("« {cible} » n'est pas une question de ce modèle."));
                }
                if r.action == "visibilite" {
                    controles::formule(dico, &r.expression, Usage::Condition, &champ("expression"))?;
                } else {
                    controles::formule(dico, &r.expression, Usage::Valeur, &champ("expression"))?;
                    let reponses = dico.questions.get(&cible).filter(|q| q.choix_unique).map(|q| q.reponses.clone());
                    if let (Some(reponses), Some(l)) = (reponses, r.expression.as_deref().and_then(litteral)) {
                        if !reponses.iter().any(|c| c.eq_ignore_ascii_case(&l)) {
                            return erreur(champ("expression"), format!("« {l} » n'est pas une réponse de « {cible} » ({}).", reponses.join(", ")));
                        }
                    }
                }
            }
            "ajouter_article" | "retirer_article" => {
                let Some(cible) = texte(&r.cible) else {
                    return erreur(champ("cible"), "Choisissez l'article.");
                };
                let statut: Option<String> = tx
                    .query_row(
                        "SELECT statut FROM articles WHERE code = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
                        [&cible],
                        |r| r.get(0),
                    )
                    .optional()?;
                match statut.as_deref() {
                    None => return erreur(champ("cible"), format!("L'article « {cible} » n'existe pas dans « Mes articles »." )),
                    Some(s) if s != "actif" && r.action == "ajouter_article" => {
                        return erreur(champ("cible"), format!("L'article « {cible} » n'est pas actif."))
                    }
                    _ => {}
                }
                if r.action == "ajouter_article" {
                    controles::formule(dico, &r.expression, Usage::Nombre, &champ("expression"))?;
                }
            }
            _ => {
                if texte(&r.message).is_none() {
                    return erreur(champ("message"), "Le message est obligatoire.");
                }
                controles::modele_texte(dico, &r.message, &champ("message"))?;
            }
        }
    }
    Ok(())
}

/// Enregistre un modèle ; renvoie sa fiche.
pub fn enregistrer(conn: &mut Connection, s: SaisieModele) -> Resultat<ModeleDetail> {
    let tx = conn.transaction()?;
    let id = enregistrer_dans(&tx, &s)?;
    tx.commit()?;
    lire(conn, id)
}

pub(crate) fn enregistrer_dans(tx: &Transaction<'_>, s: &SaisieModele) -> Resultat<i64> {
    let catalogue = catalogue_propre(tx)?;
    let Some(nom) = texte(&Some(s.nom.clone())) else {
        return erreur("nom", "Le nom du modèle est obligatoire.");
    };
    if !["aucun", "menuiserie"].contains(&s.dessin.as_str()) {
        return erreur("dessin", "Dessin inconnu.");
    }
    if let Some(id) = s.id {
        let existe: bool =
            tx.query_row("SELECT EXISTS (SELECT 1 FROM modeles_configuration WHERE id = ?1 AND catalogue_id = ?2)", [id, catalogue], |r| r.get(0))?;
        if !existe {
            return erreur("id", "Modèle introuvable.");
        }
    }
    let pris = |c: &str| -> Resultat<bool> {
        Ok(tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM modeles_configuration WHERE catalogue_id = ?1 AND code = ?2 COLLATE NOCASE AND id IS NOT ?3)",
            rusqlite::params![catalogue, c, s.id],
            |r| r.get(0),
        )?)
    };
    let code = match texte(&s.code) {
        Some(c) => {
            if pris(&c)? {
                return Err(AppError::Doublon { champ: "code".into(), message: "Un autre modèle porte déjà ce code.".into() });
            }
            c
        }
        None => match s.id {
            Some(id) => tx.query_row("SELECT code FROM modeles_configuration WHERE id = ?1", [id], |r| r.get(0))?,
            None => code_depuis_nom(&nom, 30, "MODELE", pris)?,
        },
    };

    // Éléments : au moins une étape ; codes uniques ; une question une seule fois.
    if !s.elements.iter().any(|e| matches!(e, Element::Etape(_))) {
        return erreur("elements", "Le modèle a au moins une étape.");
    }
    let mut codes_etapes: Vec<String> = Vec::new();
    let mut placees: HashMap<i64, String> = HashMap::new();
    let mut codes_questions: HashMap<String, i64> = HashMap::new();
    let mut codes_emplacements: HashSet<String> = HashSet::new();
    let mut enfants: Vec<i64> = Vec::new();
    for (i, e) in s.elements.iter().enumerate() {
        match e {
            Element::Etape(et) => {
                let Some(libelle) = texte(&Some(et.libelle.clone())) else {
                    return erreur(format!("elements.{i}.libelle"), "Le libellé de l'étape est obligatoire.");
                };
                let c = match texte(&et.code) {
                    Some(c) => c,
                    None => controles::code_minuscule(&libelle, "etape", |c| Ok(codes_etapes.iter().any(|x| x == c)))?,
                };
                if codes_etapes.iter().any(|x| x.eq_ignore_ascii_case(&c)) {
                    return Err(AppError::Doublon { champ: format!("elements.{i}.code"), message: "Deux étapes portent ce code.".into() });
                }
                codes_etapes.push(c);
                for q in &et.questions {
                    let lue: Option<(String, String)> = tx
                        .query_row("SELECT code, libelle FROM questions WHERE id = ?1 AND catalogue_id = ?2", [*q, catalogue], |r| Ok((r.get(0)?, r.get(1)?)))
                        .optional()?;
                    let Some((qcode, qlibelle)) = lue else {
                        return erreur(format!("elements.{i}.questions"), "Une question n'existe pas ou plus.");
                    };
                    if let Some(autre) = placees.insert(*q, libelle.clone()) {
                        return erreur(format!("elements.{i}.questions"), format!("« {qlibelle} » est déjà dans l'étape « {autre} »."));
                    }
                    codes_questions.insert(qcode, *q);
                }
            }
            Element::SousProduit(sp) => {
                let champ = |c: &str| format!("elements.{i}.{c}");
                let c = sp.code.trim().to_string();
                if c.is_empty() {
                    return erreur(champ("code"), "Le code de l'emplacement est obligatoire (ex. vantaux).");
                }
                controles::code_valide(&c, &champ("code"))?;
                if !codes_emplacements.insert(c.clone()) {
                    return Err(AppError::Doublon { champ: champ("code"), message: "Deux emplacements portent ce code.".into() });
                }
                let question_ou_variable: bool = tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM questions WHERE code = ?1 AND catalogue_id = ?2)
                         OR EXISTS (SELECT 1 FROM variables WHERE code = ?1 AND catalogue_id = ?2)",
                    rusqlite::params![c, catalogue],
                    |r| r.get(0),
                )?;
                if question_ou_variable {
                    return erreur(champ("code"), format!("« {c} » est déjà le code d'une question ou d'une variable."));
                }
                if texte(&Some(sp.libelle.clone())).is_none() {
                    return erreur(champ("libelle"), "Le libellé de l'emplacement est obligatoire.");
                }
                let Some(enfant) = sp.modele_enfant_id else {
                    return erreur(champ("modeleEnfantId"), "Choisissez le modèle de chaque sous-produit.");
                };
                let existe: bool =
                    tx.query_row("SELECT EXISTS (SELECT 1 FROM modeles_configuration WHERE id = ?1 AND catalogue_id = ?2)", [enfant, catalogue], |r| r.get(0))?;
                if !existe {
                    return erreur(champ("modeleEnfantId"), "Ce modèle n'existe pas.");
                }
                if Some(enfant) == s.id {
                    return erreur(champ("modeleEnfantId"), "Un modèle ne peut pas être son propre sous-produit.");
                }
                enfants.push(enfant);
                if sp.nombre_min < 0 {
                    return erreur(champ("nombreMin"), "Au moins 0.");
                }
                if sp.nombre_max.is_some_and(|m| m < sp.nombre_min) {
                    return erreur(champ("nombreMax"), "Le maximum est plus petit que le minimum.");
                }
                if let Some(a) = sp.article_id {
                    let ok: bool = tx.query_row(
                        "SELECT EXISTS (SELECT 1 FROM articles WHERE id = ?1 AND catalogue_id = ?2 AND statut = 'actif')",
                        [a, catalogue],
                        |r| r.get(0),
                    )?;
                    if !ok {
                        return erreur(champ("articleId"), "Choisissez un article actif de « Mes articles ».");
                    }
                }
            }
        }
    }
    // Sous-produits en boucle : un enfant ne doit pas mener au modèle.
    if let Some(id) = s.id {
        for (i, e) in s.elements.iter().enumerate() {
            if let Element::SousProduit(sp) = e {
                if let Some(enfant) = sp.modele_enfant_id {
                    if mene_a(tx, enfant, id, Some(id), &enfants, &mut HashSet::new())? {
                        let nom_enfant: String = tx.query_row("SELECT nom FROM modeles_configuration WHERE id = ?1", [enfant], |r| r.get(0))?;
                        return erreur(format!("elements.{i}.modeleEnfantId"), format!("Sous-produits en boucle : « {nom_enfant} » contient déjà « {nom} »."));
                    }
                }
            }
        }
    }

    // Formules : dictionnaire du catalogue et des emplacements du modèle.
    let mut dico = Dictionnaire::du_catalogue(tx, catalogue, None)?;
    dico.sous_produits.extend(codes_emplacements.iter().cloned());
    for (i, e) in s.elements.iter().enumerate() {
        if let Element::SousProduit(sp) = e {
            controles::formule(&dico, &sp.expression_nombre, Usage::Nombre, &format!("elements.{i}.expressionNombre"))?;
        }
    }
    controles::modele_texte(&dico, &s.texte_devis, "texteDevis")?;
    verifier_regles(tx, s, &dico, &codes_questions)?;

    // Écriture : le modèle, puis étapes, emplacements et règles par id.
    let id = match s.id {
        Some(id) => {
            tx.execute(
                "UPDATE modeles_configuration SET code = ?1, nom = ?2, texte_devis = ?3, dessin = ?4, actif = ?5 WHERE id = ?6",
                rusqlite::params![code, nom, texte(&s.texte_devis), s.dessin, s.actif, id],
            )?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO modeles_configuration (catalogue_id, code, nom, texte_devis, dessin, actif) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![catalogue, code, nom, texte(&s.texte_devis), s.dessin, s.actif],
            )?;
            tx.last_insert_rowid()
        }
    };
    let etapes_avant: Vec<i64> =
        tx.prepare("SELECT id FROM modeles_etapes WHERE modele_id = ?1")?.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let sous_avant: Vec<i64> =
        tx.prepare("SELECT id FROM modeles_sous_produits WHERE modele_id = ?1")?.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let regles_avant: Vec<i64> = tx
        .prepare("SELECT id FROM regles WHERE modele_configuration_id = ?1 AND evenement = 'configuration'")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let gardees = |e: &Element| match e {
        Element::Etape(et) => et.id.filter(|x| etapes_avant.contains(x)),
        Element::SousProduit(sp) => sp.id.filter(|x| sous_avant.contains(x)),
    };
    for ancien in &etapes_avant {
        if !s.elements.iter().any(|e| matches!(e, Element::Etape(_)) && gardees(e) == Some(*ancien)) {
            tx.execute("DELETE FROM modeles_etapes WHERE id = ?1", [ancien])?;
        }
    }
    for ancien in &sous_avant {
        if !s.elements.iter().any(|e| matches!(e, Element::SousProduit(_)) && gardees(e) == Some(*ancien)) {
            tx.execute("DELETE FROM modeles_sous_produits WHERE id = ?1", [ancien])?;
        }
    }
    tx.execute("DELETE FROM modeles_etapes_questions WHERE modele_id = ?1", [id])?;
    let mut rang_etape = 0;
    for (i, e) in s.elements.iter().enumerate() {
        let ordre = (i as i64 + 1) * 10;
        match e {
            Element::Etape(et) => {
                let ecode = codes_etapes[rang_etape].clone();
                rang_etape += 1;
                let libelle = et.libelle.trim();
                let eid = match gardees(e) {
                    Some(eid) => {
                        tx.execute(
                            "UPDATE modeles_etapes SET code = ?1, libelle = ?2, description = ?3, ordre = ?4, facultative = ?5 WHERE id = ?6",
                            rusqlite::params![ecode, libelle, texte(&et.description), ordre, et.facultative, eid],
                        )?;
                        eid
                    }
                    None => {
                        tx.execute(
                            "INSERT INTO modeles_etapes (modele_id, code, libelle, description, ordre, facultative) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                            rusqlite::params![id, ecode, libelle, texte(&et.description), ordre, et.facultative],
                        )?;
                        tx.last_insert_rowid()
                    }
                };
                for (k, q) in et.questions.iter().enumerate() {
                    tx.execute(
                        "INSERT INTO modeles_etapes_questions (modele_id, etape_id, question_id, ordre) VALUES (?1, ?2, ?3, ?4)",
                        rusqlite::params![id, eid, q, k as i64],
                    )?;
                }
            }
            Element::SousProduit(sp) => {
                let valeurs = rusqlite::params![
                    sp.code.trim(),
                    sp.libelle.trim(),
                    sp.modele_enfant_id,
                    sp.article_id,
                    sp.nombre_min,
                    sp.nombre_max,
                    texte(&sp.expression_nombre),
                    ordre,
                ];
                match gardees(e) {
                    Some(sid) => {
                        tx.execute(
                            "UPDATE modeles_sous_produits SET code = ?1, libelle = ?2, modele_enfant_id = ?3, article_id = ?4, nombre_min = ?5,
                                    nombre_max = ?6, expression_nombre = ?7, ordre = ?8 WHERE id = ?9",
                            rusqlite::params_from_iter(valeurs.iter().copied().chain(std::iter::once(&sid as &dyn rusqlite::ToSql))),
                        )?;
                    }
                    None => {
                        tx.execute(
                            &format!(
                                "INSERT INTO modeles_sous_produits (modele_id, code, libelle, modele_enfant_id, article_id, nombre_min, nombre_max,
                                        expression_nombre, ordre) VALUES ({id}, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"
                            ),
                            valeurs,
                        )?;
                    }
                }
            }
        }
    }
    for ancien in &regles_avant {
        if !s.regles.iter().any(|r| r.id == Some(*ancien)) {
            tx.execute("DELETE FROM regles WHERE id = ?1", [ancien])?;
        }
    }
    let n = s.regles.len() as i64;
    for (i, r) in s.regles.iter().enumerate() {
        let priorite = n - i as i64;
        let valeurs = rusqlite::params![
            r.nom.trim(),
            priorite,
            r.actif,
            texte(&r.condition),
            r.action,
            texte(&r.cible),
            texte(&r.expression),
            texte(&r.message),
        ];
        match r.id.filter(|x| regles_avant.contains(x)) {
            Some(rid) => {
                tx.execute(
                    "UPDATE regles SET nom = ?1, priorite = ?2, actif = ?3, condition = ?4, action = ?5, cible = ?6, expression = ?7, message = ?8
                      WHERE id = ?9",
                    rusqlite::params_from_iter(valeurs.iter().copied().chain(std::iter::once(&rid as &dyn rusqlite::ToSql))),
                )?;
            }
            None => {
                tx.execute(
                    &format!(
                        "INSERT INTO regles (catalogue_id, nom, evenement, priorite, actif, condition, action, cible, expression, message,
                                modele_configuration_id) VALUES ({catalogue}, ?1, 'configuration', ?2, ?3, ?4, ?5, ?6, ?7, ?8, {id})"
                    ),
                    valeurs,
                )?;
            }
        }
    }
    let action = if s.id.is_some() { ActionAudit::Modification } else { ActionAudit::Creation };
    audit::tracer(tx, ENTITE, id, action, Some(&json!({ "code": code, "nom": nom, "etapes": codes_etapes })))?;
    Ok(id)
}

/// Active ou désactive un modèle.
pub fn activer(conn: &mut Connection, id: i64, actif: bool) -> Resultat<()> {
    let tx = conn.transaction()?;
    let n = tx.execute(
        "UPDATE modeles_configuration SET actif = ?1 WHERE id = ?2 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
        rusqlite::params![actif, id],
    )?;
    if n == 0 {
        return erreur("id", "Modèle introuvable.");
    }
    audit::tracer(&tx, ENTITE, id, ActionAudit::Modification, Some(&json!({ "actif": actif })))?;
    tx.commit()?;
    Ok(())
}

/// Supprime un modèle qu'aucun article ni autre modèle n'utilise.
pub fn supprimer(conn: &mut Connection, id: i64) -> Resultat<()> {
    let fiche = lire(conn, id)?;
    if !fiche.articles.is_empty() {
        let noms: Vec<String> = fiche.articles.iter().map(|a| format!("« {} »", a.designation)).collect();
        return erreur("id", format!("Ce modèle chiffre {} : changez d'abord le modèle de ces articles.", noms.join(", ")));
    }
    if !fiche.parents.is_empty() {
        let noms: Vec<String> = fiche.parents.iter().map(|p| format!("« {} »", p.nom)).collect();
        return erreur("id", format!("Ce modèle est le sous-produit de {} : retirez-le d'abord de leurs emplacements.", noms.join(", ")));
    }
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM modeles_configuration WHERE id = ?1", [id])?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Suppression, Some(&json!({ "code": fiche.modele.code, "nom": fiche.modele.nom })))?;
    tx.commit()?;
    Ok(())
}
