//! Éditeur de modèles du configurateur (étape C6b) : étapes et emplacements de sous-produits
//! (rangés ensemble), questions placées dans les étapes, règles de configuration, texte de
//! ligne, dessin. Enregistré d'un bloc, par id ; chaque formule est vérifiée avec le
//! dictionnaire du modèle, l'erreur sous son champ.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::controles::{self, texte};
use super::usages;
use crate::catalogue::catalogue_propre;
use crate::commun::audit::{self, ActionAudit};
use crate::commun::saisie::code_depuis_nom;
use crate::error::{AppError, Resultat};
use crate::expression::syntaxe::Genre;
use crate::expression::{Dictionnaire, Expression, Usage};
use crate::tr;

const ENTITE: &str = "modele_configuration";
pub const ACTIONS: &[&str] = &["fixer_reponse", "visibilite", "ajouter_article", "retirer_article", "bloquer", "avertir", "ajuster_prix"];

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
    /// Gabarit du code de configuration (étape U5) ; vide : pas de code.
    #[serde(default)]
    pub gabarit_code: Option<String>,
    /// Le code s'imprime sous la ligne des devis et des commandes.
    #[serde(default)]
    pub imprimer_code: bool,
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
    let (code, nom, texte_devis, dessin, actif, (gabarit_code, imprimer_code)): (String, String, Option<String>, String, bool, (Option<String>, bool)) = conn
        .query_row(
            "SELECT code, nom, texte_devis, dessin, actif, gabarit_code, imprimer_code FROM modeles_configuration
              WHERE id = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, (r.get(5)?, r.get(6)?))),
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Modèle introuvable.")))?;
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
        gabarit_code,
        imprimer_code,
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
        PointDessin { libelle: tr!("Questions « largeur » et « hauteur » (cotes en mm)"), ok: codes.contains("largeur") && codes.contains("hauteur") },
        PointDessin {
            libelle: tr!("Vantaux : emplacement « vantaux », ou réponses qui fixent le nombre de vantaux"),
            ok: emplacement_vantaux || variables.contains("dessin_vantaux"),
        },
        PointDessin { libelle: tr!("Ouvertures : réponses qui fixent le symbole d'ouverture"), ok: variables.contains("dessin_ouverture") },
        PointDessin {
            libelle: tr!("Couleurs : réponses qui fixent la teinte ou les couleurs"),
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
            return erreur(champ("nom"), tr!("Le nom de la règle est obligatoire."));
        };
        if !noms.insert(nom.to_lowercase()) {
            return Err(AppError::Doublon { champ: champ("nom"), message: tr!("Deux règles du modèle portent ce nom.") });
        }
        // Les règles de ce modèle sont réécrites ensemble (noms échangés permis, audit) : seules
        // les autres comptent.
        let prise: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM regles WHERE catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')
                             AND nom = ?1 COLLATE NOCASE AND id IS NOT ?2
                             AND NOT (modele_configuration_id IS ?3 AND ?3 IS NOT NULL AND evenement = 'configuration'))",
            rusqlite::params![nom, r.id, s.id],
            |r| r.get(0),
        )?;
        if prise {
            return Err(AppError::Doublon { champ: champ("nom"), message: tr!("Une autre règle du catalogue porte déjà ce nom.") });
        }
        if !ACTIONS.contains(&r.action.as_str()) {
            return erreur(champ("action"), tr!("Action inconnue."));
        }
        // « Ajuster le prix » (étape U3) : la condition et le montant lisent aussi montant.….
        let avec_montants = Dictionnaire { montants: true, ..dico.clone() };
        let dico_regle = if r.action == "ajuster_prix" { &avec_montants } else { dico };
        controles::formule(dico_regle, &r.condition, Usage::Condition, &champ("condition"))?;
        match r.action.as_str() {
            "ajuster_prix" => {
                if texte(&r.expression).is_none() {
                    return erreur(champ("expression"), tr!("Indiquez le montant à ajouter, en euros (ex. montant.base * 0.10)."));
                }
                controles::formule(dico_regle, &r.expression, Usage::Nombre, &champ("expression"))?;
                controles::modele_texte(dico_regle, &r.message, &champ("message"))?;
            }
            "fixer_reponse" | "visibilite" => {
                let Some(cible) = texte(&r.cible) else {
                    return erreur(champ("cible"), tr!("Choisissez la question visée."));
                };
                if !questions_modele.contains_key(&cible) {
                    return erreur(champ("cible"), tr!("« {question} » n'est pas une question de ce modèle.", question = cible));
                }
                if r.action == "visibilite" {
                    controles::formule(dico, &r.expression, Usage::Condition, &champ("expression"))?;
                } else {
                    let genre = controles::formule(dico, &r.expression, Usage::Valeur, &champ("expression"))?;
                    // La valeur fixée a le type de la question (audit : un texte fixé à une
                    // question nombre devenait vide à l'évaluation).
                    if let (Some(g), Some(q)) = (genre, dico.questions.get(&cible)) {
                        // Un nombre ou un oui/non ne se lit pas dans un texte ; un texte peut
                        // désigner une réponse (« 2 »), une date ou des choix : laissé au moteur.
                        use crate::expression::TypeExpr as T;
                        let strict = matches!(q.genre, T::Nombre | T::Booleen);
                        if strict && g != T::Inconnu && g != q.genre {
                            return erreur(
                                champ("expression"),
                                tr!("La valeur fixée est {type_fixe}, « {question} » attend {type_attendu}.", type_fixe = g.libelle(), question = cible, type_attendu = q.genre.libelle()),
                            );
                        }
                    }
                    let reponses = dico.questions.get(&cible).filter(|q| q.choix_unique).map(|q| q.reponses.clone());
                    if let (Some(reponses), Some(l)) = (reponses, r.expression.as_deref().and_then(litteral)) {
                        if !reponses.iter().any(|c| c.eq_ignore_ascii_case(&l)) {
                            return erreur(champ("expression"), tr!("« {reponse} » n'est pas une réponse de « {question} » ({reponses}).", reponse = l, question = cible, reponses = reponses.join(", ")));
                        }
                    }
                }
            }
            "ajouter_article" | "retirer_article" => {
                let Some(cible) = texte(&r.cible) else {
                    return erreur(champ("cible"), tr!("Choisissez l'article."));
                };
                let statut: Option<(String, bool)> = tx
                    .query_row(
                        "SELECT statut, modele_configuration_id IS NOT NULL FROM articles WHERE code = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
                        [&cible],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                match statut {
                    None => return erreur(champ("cible"), tr!("L'article « {article} » n'existe pas dans « Mes articles ».", article = cible)),
                    Some((s, _)) if s != "actif" && r.action == "ajouter_article" => {
                        return erreur(champ("cible"), tr!("L'article « {article} » n'est pas actif.", article = cible))
                    }
                    Some((_, true)) if r.action == "ajouter_article" => {
                        return erreur(champ("cible"), tr!("L'article « {article} » se configure : une règle ne peut pas l'ajouter (il demanderait sa propre configuration).", article = cible))
                    }
                    _ => {}
                }
                if r.action == "ajouter_article" {
                    controles::formule(dico, &r.expression, Usage::Nombre, &champ("expression"))?;
                }
            }
            _ => {
                if texte(&r.message).is_none() {
                    return erreur(champ("message"), tr!("Le message est obligatoire."));
                }
                controles::modele_texte(dico, &r.message, &champ("message"))?;
            }
        }
    }
    Ok(())
}

/// Où une formule lit les questions du modèle : directement (les formules du modèle, de ses
/// questions et de ses articles), par un emplacement (un modèle qui le contient :
/// `vantaux[].q`, ou `q` tout court dans une condition de `count(vantaux, …)` quand ce modèle-là
/// ne pose pas `q`), ou par `parent.q` (un de ses sous-produits).
enum Portee {
    Directe,
    Parent { emplacements: Vec<String>, poses: HashSet<String> },
    Enfant,
}

/// Où se trouve une formule qui lit encore une question retirée : une phrase entière par cas
/// (`message_encore_lue`).
enum Lieu {
    /// Une règle du modèle : son nom.
    Regle(String),
    TexteDevis,
    /// Le nombre d'un emplacement : son libellé.
    NombreDe(String),
    /// Une question : son code.
    Question(String),
    /// Une réponse : son libellé.
    Reponse(String),
    /// Le tableau de prix d'un article : son code.
    TableauPrix(String),
    /// Le prix d'une réponse pour un article : son code.
    PrixReponse(String),
    /// La composition d'un article : son code.
    Composition(String),
    /// Le texte du devis d'un autre modèle : son nom.
    TexteDevisDe(String),
    /// Une règle d'un autre modèle : son nom, le nom du modèle.
    RegleDe(String, String),
}

impl Lieu {
    /// Depuis la sorte lue en SQL (`question`, `reponse`, `tableau`, `prix_reponse`, `composition`).
    fn depuis_sql(sorte: &str, nom: String) -> Lieu {
        match sorte {
            "question" => Lieu::Question(nom),
            "reponse" => Lieu::Reponse(nom),
            "tableau" => Lieu::TableauPrix(nom),
            "prix_reponse" => Lieu::PrixReponse(nom),
            _ => Lieu::Composition(nom),
        }
    }
}

/// « La question « q » est encore lue par … (formule) : retirez-la d'abord de cette formule. »
fn message_encore_lue(question: &str, lieu: &Lieu, formule: &str) -> String {
    match lieu {
        Lieu::Regle(regle) => tr!(
            "La question « {question} » est encore lue par la règle « {regle} » ({formule}) : retirez-la d'abord de cette formule.",
            question = question,
            regle = regle,
            formule = formule
        ),
        Lieu::TexteDevis => {
            tr!("La question « {question} » est encore lue par le texte du devis ({formule}) : retirez-la d'abord de cette formule.", question = question, formule = formule)
        }
        Lieu::NombreDe(emplacement) => tr!(
            "La question « {question} » est encore lue par le nombre de « {emplacement} » ({formule}) : retirez-la d'abord de cette formule.",
            question = question,
            emplacement = emplacement,
            formule = formule
        ),
        Lieu::Question(code) => tr!(
            "La question « {question} » est encore lue par la question « {autre} » ({formule}) : retirez-la d'abord de cette formule.",
            question = question,
            autre = code,
            formule = formule
        ),
        Lieu::Reponse(reponse) => tr!(
            "La question « {question} » est encore lue par la réponse « {reponse} » ({formule}) : retirez-la d'abord de cette formule.",
            question = question,
            reponse = reponse,
            formule = formule
        ),
        Lieu::TableauPrix(article) => tr!(
            "La question « {question} » est encore lue par le tableau de prix de « {article} » ({formule}) : retirez-la d'abord de cette formule.",
            question = question,
            article = article,
            formule = formule
        ),
        Lieu::PrixReponse(article) => tr!(
            "La question « {question} » est encore lue par le prix d'une réponse pour « {article} » ({formule}) : retirez-la d'abord de cette formule.",
            question = question,
            article = article,
            formule = formule
        ),
        Lieu::Composition(article) => tr!(
            "La question « {question} » est encore lue par la composition de « {article} » ({formule}) : retirez-la d'abord de cette formule.",
            question = question,
            article = article,
            formule = formule
        ),
        Lieu::TexteDevisDe(modele) => tr!(
            "La question « {question} » est encore lue par le texte du devis de « {modele} » ({formule}) : retirez-la d'abord de cette formule.",
            question = question,
            modele = modele,
            formule = formule
        ),
        Lieu::RegleDe(regle, modele) => tr!(
            "La question « {question} » est encore lue par la règle « {regle} » de « {modele} » ({formule}) : retirez-la d'abord de cette formule.",
            question = question,
            regle = regle,
            modele = modele,
            formule = formule
        ),
    }
}

impl Portee {
    fn lit(&self, reference: &str, q: &str) -> bool {
        match self {
            Self::Directe => usages::lit_directement(reference, q),
            Self::Parent { emplacements, poses } => {
                emplacements.iter().any(|e| reference == format!("{e}[].{q}") || reference.starts_with(&format!("{e}[].{q}.")))
                    || (!poses.contains(&q.to_lowercase()) && usages::lit_directement(reference, q))
            }
            Self::Enfant => reference == format!("parent.{q}") || reference.starts_with(&format!("parent.{q}.")),
        }
    }
}

/// Question retirée du modèle : refusé si une formule qui sert à ce modèle la lit encore (audit :
/// le catalogue la connaît toujours, la formule passait et lisait « vide »). Formules vues : les
/// règles, le texte et les sous-produits du modèle tel qu'il sera, les questions et réponses
/// qui y restent, les tableaux de prix, compositions et éco-contributions de ses articles, les
/// règles et le texte des modèles qui le contiennent, et ce que ses sous-produits lisent par
/// `parent.` (voir `Portee` : une question du même code lue ailleurs pour elle-même ne compte
/// pas).
fn verifier_questions_retirees(tx: &Transaction<'_>, id: i64, s: &SaisieModele, gardees: &HashMap<String, i64>) -> Resultat<()> {
    let avant: Vec<String> = tx
        .prepare("SELECT q.code FROM modeles_etapes_questions m JOIN questions q ON q.id = m.question_id WHERE m.modele_id = ?1")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let retirees: Vec<String> = avant.into_iter().filter(|c| !gardees.keys().any(|g| g.eq_ignore_ascii_case(c))).collect();
    if retirees.is_empty() {
        return Ok(());
    }
    // (où, texte, modèle de texte ?, portée)
    let mut formules: Vec<(Lieu, String, bool, std::rc::Rc<Portee>)> = Vec::new();
    let directe = std::rc::Rc::new(Portee::Directe);
    for r in &s.regles {
        for (t, modele_texte) in [(&r.condition, false), (&r.expression, false), (&r.message, true)] {
            if let Some(t) = texte(t) {
                formules.push((Lieu::Regle(r.nom.trim().to_string()), t, modele_texte, directe.clone()));
            }
        }
    }
    if let Some(t) = texte(&s.texte_devis) {
        formules.push((Lieu::TexteDevis, t, true, directe.clone()));
    }
    for e in &s.elements {
        if let Element::SousProduit(sp) = e {
            if let Some(t) = texte(&sp.expression_nombre) {
                formules.push((Lieu::NombreDe(sp.libelle.trim().to_string()), t, false, directe.clone()));
            }
        }
    }
    // Formules des questions (et de leurs réponses) d'un ensemble de questions.
    // (sorte, nom, formule) : la sorte donne le `Lieu` (`Lieu::depuis_sql`).
    let formules_questions = |ids: &str| -> Resultat<Vec<(String, String, String)>> {
        let mut v: Vec<(String, String, String)> = tx
            .prepare(&format!(
                "SELECT 'question', code, t FROM (
                   SELECT code, visible_si AS t FROM questions WHERE id IN ({ids}) UNION ALL SELECT code, obligatoire_si FROM questions WHERE id IN ({ids})
                   UNION ALL SELECT code, validation FROM questions WHERE id IN ({ids}) UNION ALL SELECT code, reponses_si FROM questions WHERE id IN ({ids}))
                 WHERE t IS NOT NULL"
            ))?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let reponses: Vec<(String, String, String)> = tx
            .prepare(&format!(
                "SELECT 'reponse', r.libelle, t FROM (
                   SELECT id, disponible_si AS t FROM questions_reponses WHERE question_id IN ({ids})
                   UNION ALL SELECT id, quantite FROM questions_reponses WHERE question_id IN ({ids})
                   UNION ALL SELECT qr.id, g.formule FROM questions_reponses qr JOIN baremes b ON b.id = qr.bareme_id
                     JOIN grilles_prix_lignes g ON g.grille_id = b.grille_id WHERE qr.question_id IN ({ids})
                   UNION ALL SELECT qr.id, c.operande FROM questions_reponses qr JOIN baremes b ON b.id = qr.bareme_id
                     JOIN grilles_prix_lignes g ON g.grille_id = b.grille_id JOIN grilles_prix_conditions c ON c.ligne_id = g.id
                     WHERE qr.question_id IN ({ids})) x JOIN questions_reponses r ON r.id = x.id
                 WHERE t IS NOT NULL"
            ))?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        v.extend(reponses);
        Ok(v)
    };
    let ids: Vec<String> = gardees.values().map(|v| v.to_string()).collect();
    let ids = if ids.is_empty() { "0".to_string() } else { ids.join(",") };
    formules.extend(formules_questions(&ids)?.into_iter().map(|(sorte, nom, t)| (Lieu::depuis_sql(&sorte, nom), t, false, directe.clone())));
    let articles: Vec<(String, String, String)> = tx
        .prepare(&format!(
            "SELECT 'tableau', a.code, t FROM (
               SELECT g.formule AS t, b.id AS bareme FROM grilles_prix_lignes g JOIN baremes b ON b.grille_id = g.grille_id
               UNION ALL SELECT c.operande, b.id FROM grilles_prix_conditions c JOIN grilles_prix_lignes g ON g.id = c.ligne_id JOIN baremes b ON b.grille_id = g.grille_id)
               x JOIN articles_baremes ab ON ab.bareme_id = x.bareme JOIN articles a ON a.id = ab.article_id
             WHERE a.modele_configuration_id = ?1 AND t IS NOT NULL
             UNION ALL
             SELECT 'prix_reponse', a.code, t FROM (
               -- Seulement les questions gardées : les réglages d'une question retirée ne comptent
               -- plus (relecture du cinquième audit).
               SELECT aqr.article_id AS article, g.formule AS t FROM articles_questions_reponses aqr JOIN baremes b ON b.id = aqr.bareme_id
                 JOIN grilles_prix_lignes g ON g.grille_id = b.grille_id WHERE aqr.question_id IN ({ids})
               UNION ALL SELECT aqr.article_id, c.operande FROM articles_questions_reponses aqr JOIN baremes b ON b.id = aqr.bareme_id
                 JOIN grilles_prix_lignes g ON g.grille_id = b.grille_id JOIN grilles_prix_conditions c ON c.ligne_id = g.id
                 WHERE aqr.question_id IN ({ids}))
               x JOIN articles a ON a.id = x.article
             WHERE a.modele_configuration_id = ?1 AND t IS NOT NULL
             UNION ALL
             SELECT 'composition', a.code, t FROM (
               SELECT ouvrage_id AS article, expression_quantite AS t FROM articles_composants UNION ALL SELECT ouvrage_id, inclure_si FROM articles_composants
               UNION ALL SELECT article_id, expression_montant FROM articles_eco_contributions) x JOIN articles a ON a.id = x.article
             WHERE a.modele_configuration_id = ?1 AND t IS NOT NULL"
        ))?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    formules.extend(articles.into_iter().map(|(sorte, nom, t)| (Lieu::depuis_sql(&sorte, nom), t, false, directe.clone())));
    // Modèles parents : leurs règles et leur texte, par leurs emplacements vers ce modèle.
    let parents: Vec<(String, Option<String>, i64)> = tx
        .prepare("SELECT DISTINCT m.nom, m.texte_devis, m.id FROM modeles_sous_produits s JOIN modeles_configuration m ON m.id = s.modele_id WHERE s.modele_enfant_id = ?1")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (nom, texte_devis, parent) in parents {
        let emplacements: Vec<String> = tx
            .prepare("SELECT code FROM modeles_sous_produits WHERE modele_id = ?1 AND modele_enfant_id = ?2")?
            .query_map([parent, id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let poses: HashSet<String> = tx
            .prepare("SELECT lower(q.code) FROM modeles_etapes_questions m JOIN questions q ON q.id = m.question_id WHERE m.modele_id = ?1")?
            .query_map([parent], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let portee = std::rc::Rc::new(Portee::Parent { emplacements, poses });
        if let Some(t) = texte_devis {
            formules.push((Lieu::TexteDevisDe(nom.clone()), t, true, portee.clone()));
        }
        let regles: Vec<(String, Option<String>, Option<String>, Option<String>)> = tx
            .prepare("SELECT nom, condition, expression, message FROM regles WHERE modele_configuration_id = ?1")?
            .query_map([parent], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (r, c, e, m) in regles {
            for (t, modele_texte) in [(c, false), (e, false), (m, true)] {
                if let Some(t) = t {
                    formules.push((Lieu::RegleDe(r.clone(), nom.clone()), t, modele_texte, portee.clone()));
                }
            }
        }
    }
    // Sous-produits du modèle tel qu'il sera : ce qu'ils lisent par `parent.`.
    let enfant = std::rc::Rc::new(Portee::Enfant);
    for e in &s.elements {
        let Element::SousProduit(sp) = e else { continue };
        let Some(m) = sp.modele_enfant_id else { continue };
        let (nom, texte_devis): (String, Option<String>) =
            tx.query_row("SELECT nom, texte_devis FROM modeles_configuration WHERE id = ?1", [m], |r| Ok((r.get(0)?, r.get(1)?)))?;
        if let Some(t) = texte_devis {
            formules.push((Lieu::TexteDevisDe(nom.clone()), t, true, enfant.clone()));
        }
        let regles: Vec<(String, Option<String>, Option<String>, Option<String>)> = tx
            .prepare("SELECT nom, condition, expression, message FROM regles WHERE modele_configuration_id = ?1")?
            .query_map([m], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (r, c, e, msg) in regles {
            for (t, modele_texte) in [(c, false), (e, false), (msg, true)] {
                if let Some(t) = t {
                    formules.push((Lieu::RegleDe(r.clone(), nom.clone()), t, modele_texte, enfant.clone()));
                }
            }
        }
        let ids_enfant: Vec<String> = tx
            .prepare("SELECT question_id FROM modeles_etapes_questions WHERE modele_id = ?1")?
            .query_map([m], |r| r.get::<_, i64>(0))?
            .map(|x| x.map(|v| v.to_string()))
            .collect::<rusqlite::Result<_>>()?;
        if !ids_enfant.is_empty() {
            formules.extend(formules_questions(&ids_enfant.join(","))?.into_iter().map(|(sorte, nom, t)| (Lieu::depuis_sql(&sorte, nom), t, false, enfant.clone())));
        }
    }
    for q in &retirees {
        if let Some((ou, t, ..)) = formules.iter().find(|(_, t, m, portee)| usages::texte_lit_si(t, *m, |r| portee.lit(r, q))) {
            return erreur("elements", message_encore_lue(q, ou, t));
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
        return erreur("nom", tr!(sens = "modèle de configuration"; "Le nom du modèle est obligatoire."));
    };
    if !["aucun", "menuiserie"].contains(&s.dessin.as_str()) {
        return erreur("dessin", tr!("Dessin inconnu."));
    }
    if let Some(id) = s.id {
        let existe: bool =
            tx.query_row("SELECT EXISTS (SELECT 1 FROM modeles_configuration WHERE id = ?1 AND catalogue_id = ?2)", [id, catalogue], |r| r.get(0))?;
        if !existe {
            return erreur("id", tr!("Modèle introuvable."));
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
                return Err(AppError::Doublon { champ: "code".into(), message: tr!("Un autre modèle porte déjà ce code.") });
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
        return erreur("elements", tr!("Le modèle a au moins une étape."));
    }
    let mut codes_etapes: Vec<String> = Vec::new();
    // Les codes déjà donnés à des étapes, où qu'elles soient dans la liste : un code construit
    // pour une nouvelle étape les évite (audit : « Deux étapes portent ce code. » visait un
    // champ que l'écran n'a pas).
    let codes_donnes: Vec<String> = s
        .elements
        .iter()
        .filter_map(|e| match e {
            Element::Etape(et) => texte(&et.code).map(|c| c.to_lowercase()),
            _ => None,
        })
        .collect();
    let mut placees: HashMap<i64, String> = HashMap::new();
    let mut codes_questions: HashMap<String, i64> = HashMap::new();
    let mut codes_emplacements: HashSet<String> = HashSet::new();
    let mut enfants: Vec<i64> = Vec::new();
    for (i, e) in s.elements.iter().enumerate() {
        match e {
            Element::Etape(et) => {
                let Some(libelle) = texte(&Some(et.libelle.clone())) else {
                    return erreur(format!("elements.{i}.libelle"), tr!("Le libellé de l'étape est obligatoire."));
                };
                let c = match texte(&et.code) {
                    Some(c) => c,
                    None => controles::code_minuscule(&libelle, "etape", |c| {
                        Ok(codes_etapes.iter().any(|x| x.eq_ignore_ascii_case(c)) || codes_donnes.contains(&c.to_lowercase()))
                    })?,
                };
                if codes_etapes.iter().any(|x| x.eq_ignore_ascii_case(&c)) {
                    return Err(AppError::Doublon { champ: format!("elements.{i}.libelle"), message: tr!("Deux étapes portent ce code : changez le libellé de l'une d'elles.") });
                }
                codes_etapes.push(c);
                for q in &et.questions {
                    let lue: Option<(String, String)> = tx
                        .query_row("SELECT code, libelle FROM questions WHERE id = ?1 AND catalogue_id = ?2", [*q, catalogue], |r| Ok((r.get(0)?, r.get(1)?)))
                        .optional()?;
                    let Some((qcode, qlibelle)) = lue else {
                        return erreur(format!("elements.{i}.questions"), tr!("Une question n'existe pas ou plus."));
                    };
                    if let Some(autre) = placees.insert(*q, libelle.clone()) {
                        return erreur(format!("elements.{i}.questions"), tr!("« {question} » est déjà dans l'étape « {etape} ».", question = qlibelle, etape = autre));
                    }
                    codes_questions.insert(qcode, *q);
                }
            }
            Element::SousProduit(sp) => {
                let champ = |c: &str| format!("elements.{i}.{c}");
                let c = sp.code.trim().to_string();
                if c.is_empty() {
                    return erreur(champ("code"), tr!("Le code de l'emplacement est obligatoire (ex. vantaux)."));
                }
                controles::code_valide(&c, &champ("code"))?;
                if !codes_emplacements.insert(c.clone()) {
                    return Err(AppError::Doublon { champ: champ("code"), message: tr!("Deux emplacements portent ce code.") });
                }
                let question_ou_variable: bool = tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM questions WHERE code = ?1 AND catalogue_id = ?2)
                         OR EXISTS (SELECT 1 FROM variables WHERE code = ?1 AND catalogue_id = ?2)",
                    rusqlite::params![c, catalogue],
                    |r| r.get(0),
                )?;
                if question_ou_variable {
                    return erreur(champ("code"), tr!("« {code} » est déjà le code d'une question ou d'une variable.", code = c));
                }
                if texte(&Some(sp.libelle.clone())).is_none() {
                    return erreur(champ("libelle"), tr!("Le libellé de l'emplacement est obligatoire."));
                }
                let Some(enfant) = sp.modele_enfant_id else {
                    return erreur(champ("modeleEnfantId"), tr!("Choisissez le modèle de chaque sous-produit."));
                };
                let existe: bool =
                    tx.query_row("SELECT EXISTS (SELECT 1 FROM modeles_configuration WHERE id = ?1 AND catalogue_id = ?2)", [enfant, catalogue], |r| r.get(0))?;
                if !existe {
                    return erreur(champ("modeleEnfantId"), tr!("Ce modèle n'existe pas."));
                }
                if Some(enfant) == s.id {
                    return erreur(champ("modeleEnfantId"), tr!("Un modèle ne peut pas être son propre sous-produit."));
                }
                enfants.push(enfant);
                if sp.nombre_min < 0 {
                    return erreur(champ("nombreMin"), tr!("Au moins 0."));
                }
                if sp.nombre_max.is_some_and(|m| m < sp.nombre_min) {
                    return erreur(champ("nombreMax"), tr!("Le maximum est plus petit que le minimum."));
                }
                if let Some(a) = sp.article_id {
                    let ok: bool = tx.query_row(
                        "SELECT EXISTS (SELECT 1 FROM articles WHERE id = ?1 AND catalogue_id = ?2 AND statut = 'actif')",
                        [a, catalogue],
                        |r| r.get(0),
                    )?;
                    if !ok {
                        return erreur(champ("articleId"), tr!("Choisissez un article actif de « Mes articles »."));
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
                        return erreur(format!("elements.{i}.modeleEnfantId"), tr!("Sous-produits en boucle : « {sous_produit} » contient déjà « {modele} ».", sous_produit = nom_enfant, modele = nom));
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
    if let Some(id) = s.id {
        verifier_questions_retirees(tx, id, s, &codes_questions)?;
    }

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
    // Sous-produit renommé ou retiré : refusé si une formule hors de ce modèle lit son code
    // (audit : `vantaux[1].largeur` d'une question ou d'une grille de prix renvoyait vide).
    let codes_sous_avant: Vec<(i64, String)> = tx
        .prepare("SELECT id, code FROM modeles_sous_produits WHERE modele_id = ?1")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (sid, ancien) in &codes_sous_avant {
        let encore = s.elements.iter().any(|e| matches!(e, Element::SousProduit(sp) if sp.code.trim().eq_ignore_ascii_case(ancien)));
        if encore {
            continue;
        }
        let u = usages::references_hors_modele(tx, ancien, Some(id))?;
        let garde = s.elements.iter().any(|e| gardees(e) == Some(*sid) && matches!(e, Element::SousProduit(_)));
        if !u.is_empty() {
            // Phrases entières (auparavant `usages::message`, qui assemblait sujet et action).
            let (nombre, formule) = (u.len(), &u[0]);
            return erreur(
                "elements",
                if garde {
                    tr!(
                        "Le sous-produit « {sous_produit} » est utilisé par {nombre} formule(s) (par exemple : {formule}) : changer son code est impossible tant qu'elles l'utilisent.",
                        sous_produit = ancien,
                        nombre = nombre,
                        formule = formule
                    )
                } else {
                    tr!(
                        "Le sous-produit « {sous_produit} » est utilisé par {nombre} formule(s) (par exemple : {formule}) : le retirer est impossible tant qu'elles l'utilisent.",
                        sous_produit = ancien,
                        nombre = nombre,
                        formule = formule
                    )
                },
            );
        }
        // Renommé : les configurations enregistrées rangent ses sous-produits par code (audit ;
        // décision du 2026-12-15 : refusé tant qu'un devis, une commande ou un cas de test en dépend).
        if garde {
            let u = usages::configurations_enregistrees(tx, &[id])?;
            if !u.is_empty() {
                return erreur(
                    "elements",
                    tr!(
                        "Le sous-produit « {sous_produit} » a des réponses enregistrées ({documents}) : son code ne change pas tant que ces documents sont modifiables et que ces cas de test existent.",
                        sous_produit = ancien,
                        documents = u.join(", ")
                    ),
                );
            }
        }
    }
    // Codes échangés entre étapes ou entre sous-produits gardés : d'abord des codes provisoires
    // (index d'unicité par modèle), puis les codes définitifs (audit).
    tx.execute("UPDATE modeles_etapes SET code = '~' || id || '~' || code WHERE modele_id = ?1", [id])?;
    tx.execute("UPDATE modeles_sous_produits SET code = '_tmp' || id || '_' || code WHERE modele_id = ?1", [id])?;
    tx.execute(
        "UPDATE regles SET nom = '~' || id || '~' || nom WHERE modele_configuration_id = ?1 AND evenement = 'configuration'",
        [id],
    )?;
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
    // Sous-produits au plus, à toute profondeur : ce modèle et ceux qui le contiennent.
    let ancetres: Vec<(i64, String)> = tx
        .prepare(
            "WITH RECURSIVE parents(id) AS (SELECT ?1 UNION SELECT s.modele_id FROM modeles_sous_produits s JOIN parents p ON s.modele_enfant_id = p.id)
             SELECT m.id, m.nom FROM modeles_configuration m JOIN parents p ON p.id = m.id",
        )?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (m, nom_m) in &ancetres {
        // La profondeur d'abord : elle borne le parcours du compte.
        if super::modele::profondeur_en_base(tx, *m)? > super::modele::PROFONDEUR_MAX {
            return erreur(
                "elements",
                tr!("Sous-produits imbriqués sur plus de {niveaux} niveaux dans « {modele} » : regroupez des niveaux.", niveaux = super::modele::PROFONDEUR_MAX, modele = nom_m),
            );
        }
        super::modele::controler_sous_produits(nom_m, super::modele::sous_produits_en_base(tx, *m)?)?;
        if super::modele::charge_en_base(tx, *m)? > super::modele::CHARGE_MAX {
            return erreur(
                "elements",
                tr!("« {modele} » serait trop long à évaluer (trop de sous-produits possibles ou de règles) : réduisez le nombre maximum d'un emplacement.", modele = nom_m),
            );
        }
        if super::modele::emplacements_en_base(tx, *m)? > super::modele::EMPLACEMENTS_MAX {
            return erreur(
                "elements",
                tr!("« {modele} » charge plus de {maximum} sous-modèles : retirez des emplacements inutilisés.", modele = nom_m, maximum = super::modele::EMPLACEMENTS_MAX),
            );
        }
    }

    // Code de configuration (étape U5) : contrôlé sur le modèle tel qu'il vient d'être écrit.
    let gabarit = texte(&s.gabarit_code);
    if s.imprimer_code && gabarit.is_none() {
        return erreur("imprimerCode", tr!("Écrivez d'abord le gabarit du code."));
    }
    tx.execute("UPDATE modeles_configuration SET gabarit_code = ?1, imprimer_code = ?2 WHERE id = ?3", rusqlite::params![gabarit, s.imprimer_code, id])?;
    super::code::verifier_en_base(tx, id)?;
    // Les gabarits des modèles qui contiennent celui-ci lisent ses questions (audit) : ils
    // doivent toujours s'écrire.
    for (m, nom_m) in ancetres.iter().filter(|(m, _)| *m != id) {
        match super::code::verifier_en_base(tx, *m) {
            Ok(()) => {}
            Err(AppError::Validation { message, .. }) => return erreur("elements", tr!("Code de configuration du modèle « {modele} » : {message}", modele = nom_m, message = message)),
            Err(e) => return Err(e),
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
        return erreur("id", tr!("Modèle introuvable."));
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
        return erreur("id", tr!("Ce modèle chiffre {articles} : changez d'abord le modèle de ces articles.", articles = noms.join(", ")));
    }
    if !fiche.parents.is_empty() {
        let noms: Vec<String> = fiche.parents.iter().map(|p| format!("« {} »", p.nom)).collect();
        return erreur("id", tr!("Ce modèle est le sous-produit de {modeles} : retirez-le d'abord de leurs emplacements.", modeles = noms.join(", ")));
    }
    let tx = conn.transaction()?;
    // Images gardées pour ses versions publiées : supprimées avec elles si plus rien ne les
    // utilise (audit de l'assistant : elles restaient orphelines).
    let images: Vec<i64> = tx
        .prepare("SELECT DISTINCT m.media_id FROM modeles_versions_medias m JOIN modeles_versions v ON v.id = m.version_id WHERE v.modele_id = ?1")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute("DELETE FROM modeles_configuration WHERE id = ?1", [id])?;
    crate::catalogue::medias::supprimer_orphelins(&tx, &images)?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Suppression, Some(&json!({ "code": fiche.modele.code, "nom": fiche.modele.nom })))?;
    tx.commit()?;
    Ok(())
}
