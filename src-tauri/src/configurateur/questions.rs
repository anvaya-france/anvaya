//! Dictionnaire des questions du configurateur (étape C6b) : questions partagées entre
//! modèles, avec leurs réponses (prix, image, dessin, variables). Enregistrées par id : les
//! réponses gardent leur identifiant (réglages des articles, copies des devis). Rien d'utilisé
//! ne disparaît ni ne change de code en silence.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::controles::{self, texte};
use super::dessin::{OUVERTURES, REMPLISSAGES};
use super::modele::TypeQuestion;
use super::usages;
use crate::catalogue::model::{SaisieBareme, SaisieLigneGrille};
use crate::catalogue::tarification::SorteBareme;
use crate::catalogue::{catalogue_propre, medias, repo};
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::expression::dictionnaire::{type_question, Question as QuestionDico};
use crate::expression::Usage;
use crate::tr;

const ENTITE: &str = "question";

/// Variables réservées du dessin : code, type, description (créées au premier usage).
pub const VARIABLES_DESSIN: &[(&str, &str, &str)] = &[
    ("dessin_ouverture", "texte", "Ouverture d'un vantail, pour le dessin."),
    ("dessin_vantaux", "nombre", "Nombre de vantaux, pour le dessin."),
    ("dessin_couleur", "texte", "Teinte du bois, pour le dessin (#RRVVBB)."),
    ("dessin_couleur_int", "texte", "Couleur intérieure, pour le dessin."),
    ("dessin_couleur_ext", "texte", "Couleur extérieure, pour le dessin."),
    ("dessin_remplissage", "texte", "Vitrage clair, dépoli ou panneau, pour le dessin."),
    ("dessin_poignee", "texte", "Poignée dessinée : standard, cle ou aucune."),
    ("dessin_croisillons_h", "nombre", "Petits bois horizontaux par vantail."),
    ("dessin_croisillons_v", "nombre", "Petits bois verticaux par vantail."),
    ("dessin_imposte_ouverture", "texte", "Ouverture de l'imposte, pour le dessin."),
    ("dessin_imposte_hauteur", "nombre", "Hauteur de l'imposte (mm), pour le dessin."),
    ("dessin_imposte_remplissage", "texte", "Remplissage de l'imposte, pour le dessin."),
    ("dessin_allege_hauteur", "nombre", "Hauteur de l'allège (mm), pour le dessin."),
    ("dessin_allege_ouverture", "texte", "Ouverture de l'allège, pour le dessin."),
    ("dessin_allege_remplissage", "texte", "Remplissage de l'allège, pour le dessin."),
    ("dessin_largeur_vantail", "nombre", "Largeur d'un vantail (mm), pour le dessin."),
];

/// Ce que la réponse change au dessin (écrit dans les variables `dessin_*`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DessinReponse {
    pub ouverture: Option<String>,
    pub vantaux: Option<i64>,
    pub couleur: Option<String>,
    /// teinte (le bois), interieure, exterieure, les_deux, differentes.
    pub cible_couleur: Option<String>,
    /// Couleur extérieure quand elle diffère de l'intérieure (`cible_couleur` = differentes).
    #[serde(default)]
    pub couleur_exterieure: Option<String>,
    pub remplissage: Option<String>,
    pub poignee: Option<String>,
    pub croisillons_h: Option<i64>,
    pub croisillons_v: Option<i64>,
    pub imposte_ouverture: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModePrixReponse {
    #[default]
    Aucun,
    Fixe,
    Formule,
    /// Le prix de vente de l'article de la réponse (étape G1).
    Article,
}

/// Plus-value de la réponse : aucune, un prix fixe (1/10 000 € HT), une formule (en euros) ou
/// le prix de son article.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrixReponse {
    #[serde(default)]
    pub mode: ModePrixReponse,
    pub prix: Option<i64>,
    pub formule: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VariableReponse {
    pub variable_id: i64,
    pub valeur: String,
    /// Lecture seule : le code de la variable.
    #[serde(default, skip_deserializing)]
    pub code: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieReponse {
    pub id: Option<i64>,
    pub code: Option<String>,
    pub libelle: String,
    pub description: Option<String>,
    #[serde(default)]
    pub par_defaut: bool,
    pub disponible_si: Option<String>,
    pub article_id: Option<i64>,
    #[serde(default)]
    pub delai: i64,
    pub media_id: Option<i64>,
    #[serde(default)]
    pub prix: PrixReponse,
    #[serde(default)]
    pub dessin: DessinReponse,
    #[serde(default)]
    pub variables: Vec<VariableReponse>,
    /// Quantité (formule, ex. nombre_barrettes) ; vide : 1.
    #[serde(default)]
    pub quantite: Option<String>,
    /// Lecture seule : articles qui ont des réglages pour cette réponse.
    #[serde(default, skip_deserializing)]
    pub articles_regles: i64,
    /// Code de la réponse dans un code de configuration (étape U5), unique dans la question.
    #[serde(default)]
    pub code_externe: Option<String>,
}

fn vrai() -> bool {
    true
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieQuestion {
    pub id: Option<i64>,
    pub code: Option<String>,
    #[serde(rename = "type")]
    pub type_question: String,
    pub libelle: String,
    pub aide: Option<String>,
    pub exemple: Option<String>,
    #[serde(default)]
    pub obligatoire: bool,
    pub obligatoire_si: Option<String>,
    pub visible_si: Option<String>,
    pub validation: Option<String>,
    pub choix_min: Option<i64>,
    pub choix_max: Option<i64>,
    pub unite_id: Option<i64>,
    pub valeur_min: Option<f64>,
    pub valeur_max: Option<f64>,
    pub pas: Option<f64>,
    pub valeur_defaut: Option<String>,
    #[serde(default = "vrai")]
    pub imprimer_devis: bool,
    pub libelle_devis: Option<String>,
    /// « Réponses proposées si » : condition lue pour chaque réponse (reponse.<propriété>).
    #[serde(default)]
    pub reponses_si: Option<String>,
    /// Réponses tirées de cette famille du catalogue (et de ses sous-familles).
    #[serde(default)]
    pub famille_id: Option<i64>,
    /// Valeurs standard d'une question nombre (étape U3) ; vide : celles du tableau de prix de
    /// chaque article, s'il en a un.
    #[serde(default)]
    pub valeurs_standard: Vec<f64>,
    /// Seules les valeurs standard sont acceptées.
    #[serde(default)]
    pub valeurs_exactes: bool,
    #[serde(default)]
    pub reponses: Vec<SaisieReponse>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeleUtilisateur {
    pub id: i64,
    pub code: String,
    pub nom: String,
}

/// Fiche d'une question : sa saisie (ids remplis) et les modèles qui l'utilisent.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionDetail {
    #[serde(flatten)]
    pub question: SaisieQuestion,
    pub modeles: Vec<ModeleUtilisateur>,
    /// Remarques de l'enregistrement (réglages d'articles retirés avec une réponse…).
    pub remarques: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionResume {
    pub id: i64,
    pub code: String,
    #[serde(rename = "type")]
    pub type_question: String,
    pub libelle: String,
    pub unite: Option<String>,
    pub reponses: i64,
    pub modeles: Vec<String>,
    /// Famille d'où viennent les réponses.
    pub famille: Option<String>,
}

fn erreur<T>(champ: impl Into<String>, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ.into(), message.into()))
}

pub fn lister(conn: &Connection) -> Resultat<Vec<QuestionResume>> {
    let mut stmt = conn.prepare(
        "SELECT q.id, q.code, q.type, q.libelle, u.code,
                (SELECT count(*) FROM questions_reponses r WHERE r.question_id = q.id),
                (SELECT group_concat(nom, '|') FROM (SELECT DISTINCT m.nom FROM modeles_etapes_questions mq
                    JOIN modeles_configuration m ON m.id = mq.modele_id WHERE mq.question_id = q.id ORDER BY m.nom)),
                f.nom
           FROM questions q LEFT JOIN unites u ON u.id = q.unite_id LEFT JOIN familles_articles f ON f.id = q.famille_id
          WHERE q.catalogue_id = ?1 ORDER BY q.libelle COLLATE NOCASE",
    )?;
    let liste = stmt
        .query_map([catalogue_propre(conn)?], |r| {
            let modeles: Option<String> = r.get(6)?;
            Ok(QuestionResume {
                id: r.get(0)?,
                code: r.get(1)?,
                type_question: r.get(2)?,
                libelle: r.get(3)?,
                unite: r.get(4)?,
                reponses: r.get(5)?,
                modeles: modeles.map(|m| m.split('|').map(String::from).collect()).unwrap_or_default(),
                famille: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(liste)
}

fn modeles_de(conn: &Connection, id: i64) -> Resultat<Vec<ModeleUtilisateur>> {
    Ok(conn
        .prepare(
            "SELECT DISTINCT m.id, m.code, m.nom FROM modeles_etapes_questions mq JOIN modeles_configuration m ON m.id = mq.modele_id
              WHERE mq.question_id = ?1 ORDER BY m.nom COLLATE NOCASE",
        )?
        .query_map([id], |r| Ok(ModeleUtilisateur { id: r.get(0)?, code: r.get(1)?, nom: r.get(2)? }))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Plus-value lue dans le barème de la réponse : prix fixe, ou formule de sa ligne de grille.
pub(crate) fn prix_de(conn: &Connection, bareme: Option<i64>) -> Resultat<PrixReponse> {
    let Some(b) = bareme else { return Ok(PrixReponse::default()) };
    let (prix, grille): (Option<i64>, Option<i64>) =
        conn.query_row("SELECT prix_base, grille_id FROM baremes WHERE id = ?1", [b], |r| Ok((r.get(0)?, r.get(1)?)))?;
    if let Some(g) = grille {
        let ligne: Option<(Option<String>, Option<i64>)> = conn
            .query_row("SELECT formule, prix_base FROM grilles_prix_lignes WHERE grille_id = ?1 ORDER BY id LIMIT 1", [g], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        return Ok(match ligne {
            Some((Some(f), _)) => PrixReponse { mode: ModePrixReponse::Formule, prix: None, formule: Some(f) },
            Some((None, p)) => PrixReponse { mode: ModePrixReponse::Fixe, prix: p, formule: None },
            None => PrixReponse::default(),
        });
    }
    Ok(PrixReponse { mode: ModePrixReponse::Fixe, prix, formule: None })
}

/// Champs du dessin lus dans les valeurs de variables d'une réponse.
pub(crate) fn dessin_depuis(valeurs: &HashMap<String, String>) -> DessinReponse {
    let v = |c: &str| valeurs.get(c).cloned();
    let n = |c: &str| valeurs.get(c).and_then(|x| super::etat::decimal(x)).and_then(|d| rust_decimal::prelude::ToPrimitive::to_i64(&d));
    // Deux couleurs différentes restent deux couleurs (audit : l'extérieure se perdait au
    // premier enregistrement de la réponse).
    let (couleur, cible, couleur_exterieure) = match (v("dessin_couleur_int"), v("dessin_couleur_ext"), v("dessin_couleur")) {
        (Some(i), Some(e), _) if i.eq_ignore_ascii_case(&e) => (Some(i), Some("les_deux"), None),
        (Some(i), Some(e), _) => (Some(i), Some("differentes"), Some(e)),
        (Some(i), None, _) => (Some(i), Some("interieure"), None),
        (None, Some(e), _) => (Some(e), Some("exterieure"), None),
        (None, None, Some(t)) => (Some(t), Some("teinte"), None),
        _ => (None, None, None),
    };
    DessinReponse {
        ouverture: v("dessin_ouverture"),
        vantaux: n("dessin_vantaux"),
        couleur,
        cible_couleur: cible.map(String::from),
        couleur_exterieure,
        remplissage: v("dessin_remplissage"),
        poignee: v("dessin_poignee"),
        croisillons_h: n("dessin_croisillons_h"),
        croisillons_v: n("dessin_croisillons_v"),
        imposte_ouverture: v("dessin_imposte_ouverture"),
    }
}

/// Valeurs des variables du dessin pour une réponse.
pub(crate) fn valeurs_dessin(d: &DessinReponse) -> Vec<(&'static str, String)> {
    let mut v = Vec::new();
    if let Some(o) = &d.ouverture {
        v.push(("dessin_ouverture", o.clone()));
    }
    if let Some(n) = d.vantaux {
        v.push(("dessin_vantaux", n.to_string()));
    }
    if let Some(c) = &d.couleur {
        match d.cible_couleur.as_deref().unwrap_or("les_deux") {
            "teinte" => v.push(("dessin_couleur", c.clone())),
            "interieure" => v.push(("dessin_couleur_int", c.clone())),
            "exterieure" => v.push(("dessin_couleur_ext", c.clone())),
            "differentes" => {
                v.push(("dessin_couleur_int", c.clone()));
                v.push(("dessin_couleur_ext", d.couleur_exterieure.clone().filter(|e| !e.trim().is_empty()).unwrap_or_else(|| c.clone())));
            }
            _ => {
                v.push(("dessin_couleur_int", c.clone()));
                v.push(("dessin_couleur_ext", c.clone()));
            }
        }
    }
    if let Some(r) = &d.remplissage {
        v.push(("dessin_remplissage", r.clone()));
    }
    if let Some(p) = &d.poignee {
        v.push(("dessin_poignee", p.clone()));
    }
    if let Some(n) = d.croisillons_h {
        v.push(("dessin_croisillons_h", n.to_string()));
    }
    if let Some(n) = d.croisillons_v {
        v.push(("dessin_croisillons_v", n.to_string()));
    }
    if let Some(o) = &d.imposte_ouverture {
        v.push(("dessin_imposte_ouverture", o.clone()));
    }
    v
}

/// Couvertes par les champs du dessin (les autres variables `dessin_*` restent « autres »).
pub(crate) const DESSIN_PAR_CHAMPS: &[&str] = &[
    "dessin_ouverture",
    "dessin_vantaux",
    "dessin_couleur",
    "dessin_couleur_int",
    "dessin_couleur_ext",
    "dessin_remplissage",
    "dessin_poignee",
    "dessin_croisillons_h",
    "dessin_croisillons_v",
    "dessin_imposte_ouverture",
];

pub fn lire(conn: &Connection, id: i64) -> Resultat<QuestionDetail> {
    let mut q = conn
        .query_row(
            "SELECT id, code, type, libelle, aide, exemple, obligatoire, obligatoire_si, visible_si, validation, choix_min, choix_max,
                    unite_id, valeur_min, valeur_max, pas, valeur_defaut, imprimer_devis, libelle_devis, reponses_si, famille_id,
                    valeurs_standard, valeurs_exactes
               FROM questions WHERE id = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
            [id],
            |r| {
                Ok(SaisieQuestion {
                    id: r.get(0)?,
                    code: r.get(1)?,
                    type_question: r.get(2)?,
                    libelle: r.get(3)?,
                    aide: r.get(4)?,
                    exemple: r.get(5)?,
                    obligatoire: r.get(6)?,
                    obligatoire_si: r.get(7)?,
                    visible_si: r.get(8)?,
                    validation: r.get(9)?,
                    choix_min: r.get(10)?,
                    choix_max: r.get(11)?,
                    unite_id: r.get(12)?,
                    valeur_min: r.get(13)?,
                    valeur_max: r.get(14)?,
                    pas: r.get(15)?,
                    valeur_defaut: r.get(16)?,
                    imprimer_devis: r.get(17)?,
                    libelle_devis: r.get(18)?,
                    reponses_si: r.get(19)?,
                    famille_id: r.get(20)?,
                    valeurs_standard: r.get::<_, Option<String>>(21)?.map(|j| super::modele::valeurs_standard(&j)).unwrap_or_default(),
                    valeurs_exactes: r.get(22)?,
                    reponses: Vec::new(),
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Question introuvable.")))?;
    let lues: Vec<(i64, SaisieReponse, (Option<i64>, bool))> = conn
        .prepare(
            "SELECT id, code, libelle, description, par_defaut, disponible_si, article_id, delai_supplementaire_jours, media_id, bareme_id,
                    (SELECT count(*) FROM articles_questions_reponses a WHERE a.reponse_id = r.id), prix_article, quantite, code_externe
               FROM questions_reponses r WHERE question_id = ?1 ORDER BY ordre, id",
        )?
        .query_map([id], |r| {
            Ok((
                r.get(0)?,
                SaisieReponse {
                    id: r.get(0)?,
                    code: r.get(1)?,
                    libelle: r.get(2)?,
                    description: r.get(3)?,
                    par_defaut: r.get(4)?,
                    disponible_si: r.get(5)?,
                    article_id: r.get(6)?,
                    delai: r.get(7)?,
                    media_id: r.get(8)?,
                    articles_regles: r.get(10)?,
                    quantite: r.get(12)?,
                    code_externe: r.get(13)?,
                    ..Default::default()
                },
                (r.get(9)?, r.get::<_, bool>(11)?),
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    for (rid, mut r, (bareme, prix_article)) in lues {
        r.prix = if prix_article { PrixReponse { mode: ModePrixReponse::Article, prix: None, formule: None } } else { prix_de(conn, bareme)? };
        let valeurs: Vec<(i64, String, String)> = conn
            .prepare(
                "SELECT x.id, x.code, v.valeur FROM questions_reponses_variables v JOIN variables x ON x.id = v.variable_id
                  WHERE v.reponse_id = ?1 AND v.article_id IS NULL ORDER BY x.code",
            )?
            .query_map([rid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let dessin: HashMap<String, String> =
            valeurs.iter().filter(|(_, c, _)| DESSIN_PAR_CHAMPS.contains(&c.as_str())).map(|(_, c, v)| (c.clone(), v.clone())).collect();
        r.dessin = dessin_depuis(&dessin);
        r.variables = valeurs
            .into_iter()
            .filter(|(_, c, _)| !DESSIN_PAR_CHAMPS.contains(&c.as_str()))
            .map(|(variable_id, code, valeur)| VariableReponse { variable_id, valeur, code })
            .collect();
        q.reponses.push(r);
    }
    Ok(QuestionDetail { question: q, modeles: modeles_de(conn, id)?, remarques: Vec::new() })
}

/// Identifiant d'une variable du dessin, créée au premier usage.
fn variable_dessin(tx: &Transaction<'_>, code: &str) -> Resultat<i64> {
    let catalogue = catalogue_propre(tx)?;
    if let Some(id) = tx
        .query_row("SELECT id FROM variables WHERE catalogue_id = ?1 AND code = ?2", rusqlite::params![catalogue, code], |r| r.get(0))
        .optional()?
    {
        return Ok(id);
    }
    let (_, genre, description) = VARIABLES_DESSIN.iter().find(|(c, ..)| *c == code).copied().unwrap_or((code, "texte", ""));
    tx.execute(
        "INSERT INTO variables (catalogue_id, code, type, description) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![catalogue, code, genre, description],
    )?;
    Ok(tx.last_insert_rowid())
}

fn hex(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
}

/// Contrôle les champs du dessin d'une réponse.
fn verifier_dessin(d: &DessinReponse, champ: &str) -> Resultat<()> {
    // Une phrase entière par champ (le message reçoit la valeur refusée).
    let dans = |v: &Option<String>, liste: &[&str], sous: &str, message: fn(&str) -> String| -> Resultat<()> {
        match v {
            Some(x) if !liste.contains(&x.as_str()) => erreur(format!("{champ}.{sous}"), message(x)),
            _ => Ok(()),
        }
    };
    let ouverture: fn(&str) -> String = |x| tr!("Ouverture inconnue : « {valeur} ».", valeur = x);
    let valeur: fn(&str) -> String = |x| tr!("Valeur inconnue : « {valeur} ».", valeur = x);
    dans(&d.ouverture, OUVERTURES, "ouverture", ouverture)?;
    dans(&d.imposte_ouverture, OUVERTURES, "imposteOuverture", ouverture)?;
    dans(&d.remplissage, REMPLISSAGES, "remplissage", valeur)?;
    dans(&d.poignee, &["standard", "cle", "aucune"], "poignee", |x| tr!("Poignée inconnue : « {valeur} ».", valeur = x))?;
    // « differentes » : l'intérieur, et l'extérieur d'une autre couleur (audit : la valeur
    // proposée par l'écran était refusée ici).
    dans(&d.cible_couleur, &["teinte", "interieure", "exterieure", "les_deux", "differentes"], "cibleCouleur", valeur)?;
    if let Some(c) = &d.couleur {
        if !hex(c) {
            return erreur(format!("{champ}.couleur"), tr!("Couleur attendue au format #RRVVBB."));
        }
    }
    if let Some(c) = d.couleur_exterieure.as_ref().filter(|c| !c.trim().is_empty()) {
        if !hex(c) {
            return erreur(format!("{champ}.couleurExterieure"), tr!("Couleur attendue au format #RRVVBB."));
        }
    }
    if d.vantaux.is_some_and(|n| !(1..=8).contains(&n)) {
        return erreur(format!("{champ}.vantaux"), tr!("De 1 à 8 vantaux."));
    }
    for (n, sous) in [(d.croisillons_h, "croisillonsH"), (d.croisillons_v, "croisillonsV")] {
        if n.is_some_and(|n| !(0..=10).contains(&n)) {
            return erreur(format!("{champ}.{sous}"), tr!("De 0 à 10 petits bois."));
        }
    }
    Ok(())
}

/// Articles actifs d'une famille et de ses sous-familles (hors produits configurables) :
/// (id, code, désignation), par désignation.
fn articles_de_famille(tx: &Transaction<'_>, famille: i64) -> Resultat<Vec<(i64, String, String)>> {
    Ok(tx
        .prepare(
            "WITH RECURSIVE f(id) AS (SELECT ?1 UNION SELECT fa.id FROM familles_articles fa JOIN f ON fa.parent_id = f.id)
             SELECT a.id, a.code, a.designation FROM articles a
              WHERE a.famille_id IN (SELECT id FROM f) AND a.statut = 'actif' AND a.modele_configuration_id IS NULL
                AND a.catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')
              ORDER BY a.designation COLLATE NOCASE, a.id",
        )?
        .query_map([famille], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Code d'une réponse : saisi, sinon construit à partir du libellé (minuscules).
fn code_reponse(saisi: &Option<String>, libelle: &str, pris: &HashSet<String>) -> Resultat<String> {
    match texte(saisi) {
        Some(c) => Ok(c),
        None => controles::code_minuscule(libelle, "r", |c| Ok(pris.contains(c))),
    }
}

/// Enregistre une question et ses réponses ; renvoie sa fiche (ids remplis).
pub fn enregistrer(conn: &mut Connection, saisie: SaisieQuestion) -> Resultat<QuestionDetail> {
    let tx = conn.transaction()?;
    let (id, remarques) = enregistrer_dans(&tx, &saisie)?;
    tx.commit()?;
    let mut fiche = lire(conn, id)?;
    fiche.remarques = remarques;
    Ok(fiche)
}

fn enregistrer_dans(tx: &Transaction<'_>, s: &SaisieQuestion) -> Resultat<(i64, Vec<String>)> {
    enregistrer_dans_avec(tx, s, &HashMap::new())
}

/// Comme `enregistrer_dans`, les formules pouvant aussi nommer `en_plus` : les questions d'un
/// modèle importé, pas encore créées.
pub(crate) fn enregistrer_dans_avec(tx: &Transaction<'_>, s: &SaisieQuestion, en_plus: &HashMap<String, QuestionDico>) -> Resultat<(i64, Vec<String>)> {
    enregistrer_dans_dico(tx, s, en_plus, None)
}

/// Comme `enregistrer_dans_avec`, avec le dictionnaire d'un import déjà construit (complété au
/// fil des questions) : l'import ne le relit pas pour chaque question (audit : quadratique).
pub(crate) fn enregistrer_dans_dico(
    tx: &Transaction<'_>,
    s: &SaisieQuestion,
    en_plus: &HashMap<String, QuestionDico>,
    partage: Option<&mut crate::expression::Dictionnaire>,
) -> Resultat<(i64, Vec<String>)> {
    let catalogue = catalogue_propre(tx)?;
    let Some(libelle) = texte(&Some(s.libelle.clone())) else {
        return erreur("libelle", tr!("Le libellé de la question est obligatoire."));
    };
    let Some(genre) = TypeQuestion::parse(&s.type_question) else {
        return erreur("type", tr!("Type de question inconnu."));
    };
    let ancienne = match s.id {
        Some(id) => Some(lire(tx, id)?),
        None => None,
    };
    let ancien_code = ancienne.as_ref().and_then(|a| a.question.code.clone());

    // Réponses tirées d'une famille du catalogue : ses articles qui n'ont pas encore de réponse.
    let famille: Option<(String, Vec<(i64, String, String)>)> = match s.famille_id {
        Some(_) if !genre.est_choix() => return erreur("familleId", tr!("Seules les questions à choix tirent leurs réponses d'une famille.")),
        Some(f) => {
            let nom: Option<String> = tx
                .query_row("SELECT nom FROM familles_articles WHERE id = ?1 AND catalogue_id = ?2", [f, catalogue], |r| r.get(0))
                .optional()?;
            let Some(nom) = nom else {
                return erreur("familleId", tr!("Cette famille n'existe pas dans « Mes articles »."));
            };
            Some((nom, articles_de_famille(tx, f)?))
        }
        None => None,
    };
    let nouveaux_articles: Vec<&(i64, String, String)> = famille
        .iter()
        .flat_map(|(_, l)| l.iter())
        .filter(|(a, ..)| !s.reponses.iter().any(|r| r.article_id == Some(*a)))
        .collect();

    // Code : saisi, sinon gardé, sinon construit à partir du libellé.
    let code = match texte(&s.code) {
        Some(c) => c,
        None => match &ancien_code {
            Some(c) => c.clone(),
            None => controles::code_minuscule(&libelle, "q", |c| Ok(controles::code_occupe(tx, c, None, None)?.is_some()))?,
        },
    };
    controles::code_valide(&code, "code")?;
    if let Some(m) = controles::code_occupe(tx, &code, s.id, None)? {
        return Err(AppError::Doublon { champ: "code".into(), message: m });
    }
    if let (Some(a), Some(ancien)) = (&ancienne, &ancien_code) {
        if *ancien != code {
            let u = usages::references_a(tx, ancien)?;
            if !u.is_empty() {
                return erreur(
                    "code",
                    tr!(
                        "La question « {question} » est utilisée par {nombre} formule(s) (par exemple : {exemple}) : changer son code impossible tant qu'elles l'utilisent.",
                        question = ancien,
                        nombre = u.len(),
                        exemple = u[0],
                    ),
                );
            }
            let regles = usages::regles_visant(tx, ancien, true)?;
            if let Some(r) = regles.first() {
                return erreur("code", tr!("La question « {question} » est visée par la {regle} : changez d'abord sa cible.", question = ancien, regle = r));
            }
            // Un gabarit de code la cite aussi par son code (audit de l'assistant).
            let gabarits = super::code::modeles_qui_citent(tx, ancien)?;
            if !gabarits.is_empty() {
                let noms = gabarits.iter().map(|(_, n)| format!("« {n} »")).collect::<Vec<_>>().join(", ");
                return erreur("code", tr!("La question « {question} » est lue par le code de configuration de {modeles} : changez d'abord le gabarit.", question = ancien, modeles = noms));
            }
            // Les configurations enregistrées rangent leurs réponses par code : renommée, la
            // question reprendrait sa valeur par défaut sans prévenir (audit ; décision du
            // 2026-12-15 : refusé tant qu'un devis, une commande ou un cas de test en dépend).
            let modeles: Vec<i64> = tx
                .prepare("SELECT DISTINCT modele_id FROM modeles_etapes_questions WHERE question_id = ?1")?
                .query_map([a.question.id.unwrap_or_default()], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let u = usages::configurations_enregistrees(tx, &modeles)?;
            if !u.is_empty() {
                return erreur(
                    "code",
                    tr!(
                        "La question « {question} » a des réponses enregistrées ({documents}) : son code ne change pas tant que ces documents sont modifiables et que ces cas de test existent.",
                        question = ancien,
                        documents = u.join(", "),
                    ),
                );
            }
        }
        if a.question.type_question != s.type_question {
            let u = usages::references_a(tx, ancien)?;
            if !a.modeles.is_empty() || !u.is_empty() {
                return erreur("type", tr!("Cette question est utilisée (modèles ou formules) : son type ne change plus. Créez une autre question."));
            }
        }
    }

    // Bornes et choix : dans les limites d'une réponse (audit de l'assistant : au-delà, les
    // calculs de pas et de propositions déborderaient).
    let limite = 1e15;
    for (champ, v) in [("valeurMin", s.valeur_min), ("valeurMax", s.valeur_max), ("pas", s.pas)] {
        if v.is_some_and(|x| !x.is_finite() || x.abs() >= limite) {
            return erreur(champ, tr!("Un nombre de moins d'un million de milliards."));
        }
    }
    if s.pas.is_some_and(|p| p > 0.0 && p < 0.000_001) {
        return erreur("pas", tr!("Le pas est d'au moins 0,000001."));
    }
    if s.valeurs_standard.iter().any(|v| v.abs() >= limite) {
        return erreur("valeursStandard", tr!("Un nombre de moins d'un million de milliards."));
    }
    if let (Some(min), Some(max)) = (s.valeur_min, s.valeur_max) {
        if max < min {
            return erreur("valeurMax", tr!("Le maximum est plus petit que le minimum."));
        }
    }
    if s.pas.is_some_and(|p| p <= 0.0) {
        return erreur("pas", tr!("Le pas est un nombre positif."));
    }
    // Valeurs standard (étape U3) : des nombres dans les bornes.
    if genre == TypeQuestion::Nombre {
        for (i, v) in s.valeurs_standard.iter().enumerate() {
            if !v.is_finite() || s.valeur_min.is_some_and(|m| *v < m) || s.valeur_max.is_some_and(|m| *v > m) {
                return erreur(format!("valeursStandard.{i}"), tr!("Une valeur standard est un nombre compris entre le minimum et le maximum."));
            }
        }
    }
    if genre.est_choix() {
        if s.reponses.len() + nouveaux_articles.len() < 2 {
            let message = if s.famille_id.is_some() {
                tr!("Une question à choix a au moins deux réponses : la famille n'a pas assez d'articles actifs.")
            } else {
                tr!("Une question à choix a au moins deux réponses.")
            };
            return erreur("reponses", message);
        }
    } else if !s.reponses.is_empty() {
        return erreur("reponses", tr!("Seules les questions à choix ont des réponses."));
    }
    if genre == TypeQuestion::ChoixMultiple {
        if s.choix_min.is_some_and(|m| m < 0) {
            return erreur("choixMin", tr!("Au moins 0."));
        }
        if let (Some(min), Some(max)) = (s.choix_min, s.choix_max) {
            if max < min {
                return erreur("choixMax", tr!("Le maximum est plus petit que le minimum."));
            }
        }
        // Les réponses tirées de la famille comptent aussi (audit : au premier enregistrement,
        // elles n'existaient pas encore et le maximum était refusé).
        let nombre = s.reponses.len() + nouveaux_articles.len();
        if s.choix_max.is_some_and(|m| m < 1 || m as usize > nombre) {
            return erreur("choixMax", tr!("Entre 1 et {nombre} (le nombre de réponses).", nombre = nombre));
        }
    }
    if genre == TypeQuestion::ChoixUnique && s.reponses.iter().filter(|r| r.par_defaut).count() > 1 {
        return erreur("reponses", tr!("Une seule réponse par défaut pour une question à choix unique."));
    }

    // Codes des réponses : uniques, construits à partir du libellé quand ils sont vides.
    let mut codes: Vec<String> = Vec::new();
    let mut vus: HashSet<String> = HashSet::new();
    let mut pris: HashSet<String> = s.reponses.iter().filter_map(|r| texte(&r.code)).map(|c| c.to_lowercase()).collect();
    for (i, r) in s.reponses.iter().enumerate() {
        if texte(&Some(r.libelle.clone())).is_none() {
            return erreur(format!("reponses.{i}.libelle"), tr!("Le libellé de la réponse est obligatoire."));
        }
        let c = code_reponse(&r.code, &r.libelle, &pris)?;
        if !vus.insert(c.to_lowercase()) {
            return Err(AppError::Doublon { champ: format!("reponses.{i}.code"), message: tr!("Deux réponses portent ce code.") });
        }
        pris.insert(c.to_lowercase());
        codes.push(c);
    }
    // Codes externes (étape U5) : ce qui s'écrit dans un code de configuration ; uniques.
    let mut externes: HashSet<String> = HashSet::new();
    for (i, r) in s.reponses.iter().enumerate() {
        let Some(c) = texte(&r.code_externe) else { continue };
        if c.chars().count() > 30 || c.contains(['{', '}']) {
            return erreur(format!("reponses.{i}.codeExterne"), tr!("30 caractères au plus, sans accolades."));
        }
        if !externes.insert(c.to_lowercase()) {
            return Err(AppError::Doublon { champ: format!("reponses.{i}.codeExterne"), message: tr!("Deux réponses portent ce code externe.") });
        }
    }
    // Valeur par défaut : du bon type (un code de réponse pour un choix) ; jamais pour un
    // fichier joint (étape C7b : on joint un fichier sur chaque devis).
    if genre == TypeQuestion::Fichier && texte(&s.valeur_defaut).is_some() {
        return erreur("valeurDefaut", tr!("Une question « Fichier » n'a pas de valeur par défaut : le fichier se joint sur chaque devis."));
    }
    if let Some(d) = texte(&s.valeur_defaut) {
        let ok = match genre {
            TypeQuestion::ChoixUnique => vus.contains(&d.to_lowercase()),
            TypeQuestion::ChoixMultiple => d.split(';').map(str::trim).filter(|x| !x.is_empty()).all(|x| vus.contains(&x.to_lowercase())),
            TypeQuestion::Nombre => super::etat::decimal(&d).is_some(),
            TypeQuestion::Booleen => ["oui", "non", "1", "0", "true", "false", "vrai", "faux"].contains(&d.to_lowercase().as_str()),
            TypeQuestion::Couleur => hex(&d),
            _ => true,
        };
        if !ok {
            let message = match genre {
                TypeQuestion::ChoixUnique | TypeQuestion::ChoixMultiple => tr!("Valeur par défaut : le code d'une réponse est attendu."),
                TypeQuestion::Nombre => tr!("Valeur par défaut : un nombre est attendu."),
                TypeQuestion::Booleen => tr!("Valeur par défaut : oui ou non est attendu."),
                TypeQuestion::Couleur => tr!("Valeur par défaut : une couleur #RRVVBB est attendu."),
                _ => tr!("Valeur par défaut : une valeur est attendu."),
            };
            return erreur("valeurDefaut", message);
        }
        // Dans les limites de la question (audit : une valeur par défaut hors bornes rendait
        // chaque configuration neuve invalide).
        if genre == TypeQuestion::Nombre {
            if let Some(m) = defaut_hors_bornes(&d, s.valeur_min, s.valeur_max) {
                return erreur("valeurDefaut", m);
            }
        }
        if genre == TypeQuestion::ChoixMultiple {
            let n = d.split(';').map(str::trim).filter(|x| !x.is_empty()).count() as i64;
            if s.choix_max.is_some_and(|m| n > m) || s.choix_min.is_some_and(|m| n < m) {
                return erreur("valeurDefaut", tr!("Valeur par défaut : le nombre de réponses sort des limites de choix de la question."));
            }
        }
    }
    // Articles réglés : leur valeur par défaut (la leur, sinon celle de la question) dans leurs
    // bornes (les leurs, sinon celles de la question), une fois la question changée (audit).
    if let (TypeQuestion::Nombre, Some(qid)) = (genre, s.id) {
        let reglages: Vec<(String, Option<f64>, Option<f64>, Option<String>)> = tx
            .prepare(
                "SELECT a.code, x.valeur_min, x.valeur_max, x.valeur_defaut FROM articles_questions x JOIN articles a ON a.id = x.article_id
                  WHERE x.question_id = ?1 ORDER BY a.code",
            )?
            .query_map([qid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let defaut_change = ancienne.as_ref().is_some_and(|a| texte(&a.question.valeur_defaut) != texte(&s.valeur_defaut));
        for (article, min, max, defaut) in reglages {
            let Some(d) = texte(&defaut).or_else(|| texte(&s.valeur_defaut)) else { continue };
            if let Some(borne) = borne_depassee(&d, min.or(s.valeur_min), max.or(s.valeur_max)) {
                let champ = if defaut_change { "valeurDefaut" } else { "valeurMin" };
                let message = match borne {
                    BorneDepassee::Min(min) => tr!("Pour l'article « {article} » : la valeur par défaut : au moins {minimum}.", article = article, minimum = min),
                    BorneDepassee::Max(max) => tr!("Pour l'article « {article} » : la valeur par défaut : au plus {maximum}.", article = article, maximum = max),
                };
                return erreur(champ, message);
            }
        }
    }

    // Formules : le dictionnaire de tout le catalogue, la question elle-même comprise.
    let mut propre;
    let dico_mut: &mut crate::expression::Dictionnaire = match partage {
        Some(d) => d,
        None => {
            propre = controles::dictionnaire_large(tx)?;
            for (c, q) in en_plus {
                propre.questions.entry(c.clone()).or_insert_with(|| q.clone());
            }
            &mut propre
        }
    };
    if let Some(a) = &ancien_code {
        dico_mut.questions.remove(a);
    }
    let (genre_dico, choix_unique) = type_question(&s.type_question);
    dico_mut.questions.insert(code.clone(), QuestionDico { genre: genre_dico, choix_unique, reponses: codes.clone() });
    let dico: &crate::expression::Dictionnaire = dico_mut;
    controles::formule(&dico, &s.visible_si, Usage::Condition, "visibleSi")?;
    controles::formule(&dico, &s.obligatoire_si, Usage::Condition, "obligatoireSi")?;
    controles::formule(&dico, &s.validation, Usage::Condition, "validation")?;
    // reponse.<propriété> : seulement dans les conditions lues pour chaque réponse.
    let mut dico_reponse = dico.clone();
    dico_reponse.reponse = true;
    if genre.est_choix() {
        controles::formule(&dico_reponse, &s.reponses_si, Usage::Condition, "reponsesSi")?;
    }
    for (i, r) in s.reponses.iter().enumerate() {
        controles::formule(&dico_reponse, &r.disponible_si, Usage::Condition, &format!("reponses.{i}.disponibleSi"))?;
        controles::formule(&dico, &r.quantite, Usage::Nombre, &format!("reponses.{i}.quantite"))?;
        match r.prix.mode {
            ModePrixReponse::Aucun => {}
            ModePrixReponse::Article => {
                if r.article_id.is_none() {
                    return erreur(format!("reponses.{i}.prix"), tr!("Choisissez l'article de la réponse : elle sera chiffrée à son prix."));
                }
            }
            ModePrixReponse::Fixe => {
                if !r.prix.prix.is_some_and(|p| p >= 0) {
                    return erreur(format!("reponses.{i}.prix"), tr!("Indiquez le prix (0 ou plus)."));
                }
            }
            ModePrixReponse::Formule => {
                if texte(&r.prix.formule).is_none() {
                    return erreur(format!("reponses.{i}.prix"), tr!("Indiquez la formule du prix (en euros)."));
                }
                controles::formule(&dico, &r.prix.formule, Usage::FormuleGrille, &format!("reponses.{i}.prix"))?;
                controles::formule_prix_reponse(&dico, &r.prix.formule, &format!("reponses.{i}.prix"))?;
            }
        }
        if r.delai < 0 {
            return erreur(format!("reponses.{i}.delai"), tr!("Le délai supplémentaire est positif ou nul."));
        }
        if let Some(a) = r.article_id {
            let existe: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM articles WHERE id = ?1 AND catalogue_id = ?2)",
                rusqlite::params![a, catalogue],
                |r| r.get(0),
            )?;
            if !existe {
                return erreur(format!("reponses.{i}.articleId"), tr!("Cet article n'existe pas dans « Mes articles »."));
            }
        }
        if let Some(m) = r.media_id {
            let image: Option<String> = tx.query_row("SELECT type FROM medias WHERE id = ?1", [m], |r| r.get(0)).optional()?;
            if image.as_deref() != Some("image") {
                return erreur(format!("reponses.{i}.mediaId"), tr!("Choisissez une image."));
            }
        }
        verifier_dessin(&r.dessin, &format!("reponses.{i}.dessin"))?;
        for (k, v) in r.variables.iter().enumerate() {
            let def: Option<(String, String)> =
                tx.query_row("SELECT code, type FROM variables WHERE id = ?1", [v.variable_id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            let Some((vcode, vtype)) = def else {
                return erreur(format!("reponses.{i}.variables.{k}.variableId"), tr!("Variable introuvable."));
            };
            if DESSIN_PAR_CHAMPS.contains(&vcode.as_str()) {
                return erreur(format!("reponses.{i}.variables.{k}.variableId"), tr!("Cette variable se règle dans les champs du dessin."));
            }
            if super::etat::valeur_typee(&vtype, &v.valeur) == crate::expression::Valeur::Null && !v.valeur.trim().is_empty() {
                return erreur(format!("reponses.{i}.variables.{k}.valeur"), match vtype.as_str() {
                    "nombre" => tr!("Valeur attendue : nombre."),
                    "booleen" => tr!("Valeur attendue : oui ou non."),
                    autre => tr!("Valeur attendue : {type_variable}.", type_variable = autre),
                });
            }
        }
    }

    // Réponses retirées ou renommées : refusé si une formule les compare.
    let mut remarques = Vec::new();
    if let Some(a) = &ancienne {
        let question = ancien_code.clone().unwrap_or_default();
        for r in &a.question.reponses {
            let ancien = r.code.clone().unwrap_or_default();
            let suite = s.reponses.iter().position(|x| x.id == r.id);
            let change = suite.map(|k| !codes[k].eq_ignore_ascii_case(&ancien));
            if suite.is_none() || change == Some(true) {
                let mut u = usages::litteraux_de(tx, &question, &ancien)?;
                u.extend(usages::reponse_nommee(tx, &question, &ancien)?);
                if !u.is_empty() {
                    let champ = suite.map_or("reponses".to_string(), |k| format!("reponses.{k}.code"));
                    let message = if suite.is_none() {
                        tr!(
                            "La réponse « {reponse} » est utilisée par {nombre} formule(s) (par exemple : {exemple}) : la retirer impossible tant qu'elles l'utilisent.",
                            reponse = r.libelle,
                            nombre = u.len(),
                            exemple = u[0],
                        )
                    } else {
                        tr!(
                            "La réponse « {reponse} » est utilisée par {nombre} formule(s) (par exemple : {exemple}) : changer son code impossible tant qu'elles l'utilisent.",
                            reponse = r.libelle,
                            nombre = u.len(),
                            exemple = u[0],
                        )
                    };
                    return erreur(champ, message);
                }
            }
            if suite.is_none() && r.articles_regles > 0 {
                remarques.push(tr!(
                    "Réponse « {reponse} » retirée avec ses réglages pour {nombre} article(s).",
                    reponse = r.libelle,
                    nombre = r.articles_regles,
                ));
            }
        }
    }

    // Écriture.
    let valeur_min = if genre == TypeQuestion::Nombre { s.valeur_min } else { None };
    let valeur_max = if genre == TypeQuestion::Nombre { s.valeur_max } else { None };
    let pas = if genre == TypeQuestion::Nombre { s.pas } else { None };
    let (choix_min, choix_max) = if genre == TypeQuestion::ChoixMultiple { (s.choix_min, s.choix_max) } else { (None, None) };
    let parametres = rusqlite::params![
        code,
        s.type_question,
        libelle,
        texte(&s.aide),
        texte(&s.exemple),
        s.obligatoire,
        texte(&s.obligatoire_si),
        texte(&s.visible_si),
        texte(&s.validation),
        choix_min,
        choix_max,
        if genre == TypeQuestion::Nombre { s.unite_id } else { None },
        valeur_min,
        valeur_max,
        pas,
        texte(&s.valeur_defaut),
        s.imprimer_devis,
        texte(&s.libelle_devis),
        if genre.est_choix() { texte(&s.reponses_si) } else { None },
        if genre.est_choix() { s.famille_id } else { None },
    ];
    let id = match s.id {
        Some(id) => {
            tx.execute(
                "UPDATE questions SET code = ?1, type = ?2, libelle = ?3, aide = ?4, exemple = ?5, obligatoire = ?6, obligatoire_si = ?7,
                        visible_si = ?8, validation = ?9, choix_min = ?10, choix_max = ?11, unite_id = ?12, valeur_min = ?13,
                        valeur_max = ?14, pas = ?15, valeur_defaut = ?16, imprimer_devis = ?17, libelle_devis = ?18,
                        reponses_si = ?19, famille_id = ?20
                  WHERE id = ?21",
                rusqlite::params_from_iter(parametres.iter().copied().chain(std::iter::once(&id as &dyn rusqlite::ToSql))),
            )?;
            id
        }
        None => {
            tx.execute(
                &format!(
                    "INSERT INTO questions (catalogue_id, code, type, libelle, aide, exemple, obligatoire, obligatoire_si, visible_si,
                            validation, choix_min, choix_max, unite_id, valeur_min, valeur_max, pas, valeur_defaut, imprimer_devis, libelle_devis,
                            reponses_si, famille_id)
                     VALUES ({catalogue}, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)"
                ),
                parametres,
            )?;
            tx.last_insert_rowid()
        }
    };
    // Valeurs standard d'une question nombre (étape U3), croissantes et sans doublon.
    let (standards, exactes) = if genre == TypeQuestion::Nombre {
        let mut v: Vec<f64> = s.valeurs_standard.clone();
        v.sort_by(|a, b| a.total_cmp(b));
        v.dedup();
        ((!v.is_empty()).then(|| serde_json::to_string(&v).unwrap_or_default()), s.valeurs_exactes)
    } else {
        (None, false)
    };
    tx.execute("UPDATE questions SET valeurs_standard = ?1, valeurs_exactes = ?2 WHERE id = ?3", rusqlite::params![standards, exactes, id])?;

    // Réponses retirées : leurs barèmes ; puis les réponses gardées, par id, et les nouvelles.
    let mut medias_avant: Vec<i64> = Vec::new();
    let mut baremes_avant: Vec<i64> = Vec::new();
    {
        let mut stmt = tx.prepare("SELECT id, bareme_id, media_id FROM questions_reponses WHERE question_id = ?1")?;
        let existantes: Vec<(i64, Option<i64>, Option<i64>)> =
            stmt.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        for (rid, bareme, media) in existantes {
            baremes_avant.extend(bareme);
            medias_avant.extend(media);
            if !s.reponses.iter().any(|r| r.id == Some(rid)) {
                tx.execute("DELETE FROM questions_reponses WHERE id = ?1", [rid])?;
            }
        }
        // Une liste limitée d'un article qui n'a plus aucune réponse ne proposerait plus rien :
        // elle redevient « toutes les réponses » (sixième audit : la question restait vide).
        let videes: Vec<String> = tx
            .prepare(
                "SELECT a.code FROM articles_questions q JOIN articles a ON a.id = q.article_id
                  WHERE q.question_id = ?1 AND q.filtre_reponses = 'liste'
                    AND NOT EXISTS (SELECT 1 FROM articles_questions_reponses r WHERE r.article_id = q.article_id AND r.question_id = q.question_id)",
            )?
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        if !videes.is_empty() {
            tx.execute(
                "UPDATE articles_questions SET filtre_reponses = 'toutes' WHERE question_id = ?1 AND filtre_reponses = 'liste'
                   AND NOT EXISTS (SELECT 1 FROM articles_questions_reponses r WHERE r.article_id = articles_questions.article_id AND r.question_id = ?1)",
                [id],
            )?;
            remarques.push(tr!(
                "Liste limitée vidée pour {articles} : toutes les réponses lui sont de nouveau proposées.",
                articles = videes.join(", "),
            ));
        }
    }
    // Codes échangés entre réponses gardées (A ↔ B) : codes provisoires d'abord, l'index
    // d'unicité de la question refuserait sinon la première mise à jour (audit).
    // Le code externe passe par « vide » (un code provisoire plus long dépasserait ses 30
    // caractères) ; chaque réponse reprend le sien juste après.
    tx.execute("UPDATE questions_reponses SET code = '~' || id || '~' || code, code_externe = NULL WHERE question_id = ?1", [id])?;
    for (ordre, (r, rcode)) in s.reponses.iter().zip(&codes).enumerate() {
        let bareme = match r.prix.mode {
            ModePrixReponse::Aucun | ModePrixReponse::Article => None,
            mode => Some(repo::inserer_bareme(
                tx,
                &SaisieBareme {
                    nom: Some(format!("{libelle} : {}", r.libelle.trim())),
                    sorte: SorteBareme::Vente,
                    prix: if mode == ModePrixReponse::Fixe { r.prix.prix } else { None },
                    lignes: if mode == ModePrixReponse::Formule {
                        vec![SaisieLigneGrille { formule: texte(&r.prix.formule), ..Default::default() }]
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                },
            )?),
        };
        let valeurs = rusqlite::params![
            rcode,
            r.libelle.trim(),
            texte(&r.description),
            r.par_defaut,
            texte(&r.disponible_si),
            ordre as i64,
            r.article_id,
            bareme,
            r.media_id,
            r.delai,
            r.prix.mode == ModePrixReponse::Article,
            texte(&r.quantite),
            texte(&r.code_externe),
        ];
        let rid = match r.id.filter(|rid| ancienne.as_ref().is_some_and(|a| a.question.reponses.iter().any(|x| x.id == Some(*rid)))) {
            Some(rid) => {
                tx.execute(
                    "UPDATE questions_reponses SET code = ?1, libelle = ?2, description = ?3, par_defaut = ?4, disponible_si = ?5,
                            ordre = ?6, article_id = ?7, bareme_id = ?8, media_id = ?9, delai_supplementaire_jours = ?10,
                            prix_article = ?11, quantite = ?12, code_externe = ?13
                      WHERE id = ?14",
                    rusqlite::params_from_iter(valeurs.iter().copied().chain(std::iter::once(&rid as &dyn rusqlite::ToSql))),
                )?;
                rid
            }
            None => {
                tx.execute(
                    &format!(
                        "INSERT INTO questions_reponses (question_id, code, libelle, description, par_defaut, disponible_si, ordre,
                                article_id, bareme_id, media_id, delai_supplementaire_jours, prix_article, quantite, code_externe)
                         VALUES ({id}, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)"
                    ),
                    valeurs,
                )?;
                tx.last_insert_rowid()
            }
        };
        // Variables générales de la réponse : dessin, puis les autres.
        tx.execute("DELETE FROM questions_reponses_variables WHERE reponse_id = ?1 AND article_id IS NULL", [rid])?;
        let mut ecrites: BTreeMap<i64, String> = BTreeMap::new();
        for (vcode, valeur) in valeurs_dessin(&r.dessin) {
            ecrites.insert(variable_dessin(tx, vcode)?, valeur);
        }
        for v in r.variables.iter().filter(|v| !v.valeur.trim().is_empty()) {
            ecrites.insert(v.variable_id, v.valeur.trim().to_string());
        }
        for (variable, valeur) in ecrites {
            tx.execute(
                "INSERT INTO questions_reponses_variables (reponse_id, variable_id, valeur) VALUES (?1, ?2, ?3)",
                rusqlite::params![rid, variable, valeur],
            )?;
        }
    }
    // Famille : une réponse par nouvel article (prix de l'article), à la suite.
    if let Some((nom, articles)) = &famille {
        let mut pris: HashSet<String> = codes.iter().map(|c| c.to_lowercase()).collect();
        let mut ordre = s.reponses.len() as i64;
        for (article, code_article, designation) in &nouveaux_articles {
            let base = code_article.to_lowercase();
            let mut rcode = base.clone();
            let mut rang = 2;
            while pris.contains(&rcode) {
                rcode = format!("{base}_{rang}");
                rang += 1;
            }
            pris.insert(rcode.clone());
            tx.execute(
                "INSERT INTO questions_reponses (question_id, code, libelle, ordre, article_id, prix_article) VALUES (?1, ?2, ?3, ?4, ?5, 1)",
                rusqlite::params![id, rcode, designation, ordre, article],
            )?;
            ordre += 1;
        }
        if !nouveaux_articles.is_empty() {
            remarques.push(tr!("{nombre} réponse(s) ajoutée(s) depuis la famille « {famille} ».", nombre = nouveaux_articles.len(), famille = nom));
        }
        let hors: Vec<String> = s
            .reponses
            .iter()
            .filter(|r| r.article_id.is_some_and(|a| !articles.iter().any(|x| x.0 == a)))
            .map(|r| format!("« {} »", r.libelle.trim()))
            .collect();
        if !hors.is_empty() {
            remarques.push(tr!(
                "Articles hors de la famille ou archivés : {reponses} (réponses gardées ; celle d'un article archivé n'est plus proposée).",
                reponses = hors.join(", "),
            ));
        }
    }
    for b in baremes_avant {
        controles::supprimer_bareme(tx, b)?;
    }
    medias::supprimer_orphelins(tx, &medias_avant)?;
    // Les codes de configuration qui citent la question (étape U5) s'écrivent toujours.
    for (modele, nom) in super::code::modeles_qui_citent(tx, &code)? {
        match super::code::verifier_en_base(tx, modele) {
            Ok(()) => {}
            Err(AppError::Validation { message, .. }) => return erreur("reponses", tr!("Code de configuration du modèle « {modele} » : {message}", modele = nom, message = message)),
            Err(e) => return Err(e),
        }
    }
    let action = if s.id.is_some() { ActionAudit::Modification } else { ActionAudit::Creation };
    audit::tracer(tx, ENTITE, id, action, Some(&json!({ "code": code, "libelle": libelle, "reponses": codes })))?;
    Ok((id, remarques))
}

/// Borne qu'une valeur par défaut dépasse, écrite lisiblement (« 1 200 »).
pub(crate) enum BorneDepassee {
    Min(String),
    Max(String),
}

/// La borne dépassée par la valeur par défaut d'un nombre, s'il y en a une.
pub(crate) fn borne_depassee(d: &str, min: Option<f64>, max: Option<f64>) -> Option<BorneDepassee> {
    use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
    let n = super::etat::decimal(d)?.to_f64()?;
    let lisible = |x: f64| rust_decimal::Decimal::from_f64(x).map_or_else(|| x.to_string(), super::etat::nombre_lisible);
    if let Some(m) = min.filter(|m| n < *m) {
        return Some(BorneDepassee::Min(lisible(m)));
    }
    if let Some(m) = max.filter(|m| n > *m) {
        return Some(BorneDepassee::Max(lisible(m)));
    }
    None
}

/// Valeur par défaut d'un nombre hors des bornes : le message.
pub(crate) fn defaut_hors_bornes(d: &str, min: Option<f64>, max: Option<f64>) -> Option<String> {
    borne_depassee(d, min, max).map(|borne| match borne {
        BorneDepassee::Min(min) => tr!("Valeur par défaut : au moins {minimum}.", minimum = min),
        BorneDepassee::Max(max) => tr!("Valeur par défaut : au plus {maximum}.", maximum = max),
    })
}

/// Supprime une question qui n'est ni dans un modèle ni lue par une formule.
pub fn supprimer(conn: &mut Connection, id: i64) -> Resultat<()> {
    let fiche = lire(conn, id)?;
    let code = fiche.question.code.clone().unwrap_or_default();
    if !fiche.modeles.is_empty() {
        let noms: Vec<String> = fiche.modeles.iter().map(|m| format!("« {} »", m.nom)).collect();
        return erreur("id", tr!("Cette question est dans le(s) modèle(s) {modeles} : retirez-la d'abord de leurs étapes.", modeles = noms.join(", ")));
    }
    let u = usages::references_a(conn, &code)?;
    if !u.is_empty() {
        return erreur(
            "id",
            tr!(
                "La question « {question} » est utilisée par {nombre} formule(s) (par exemple : {exemple}) : la supprimer impossible tant qu'elles l'utilisent.",
                question = code,
                nombre = u.len(),
                exemple = u[0],
            ),
        );
    }
    let tx = conn.transaction()?;
    let lus: Vec<(Option<i64>, Option<i64>)> = tx
        .prepare("SELECT bareme_id, media_id FROM questions_reponses WHERE question_id = ?1")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    tx.execute("DELETE FROM questions WHERE id = ?1", [id])?;
    for (b, _) in &lus {
        if let Some(b) = b {
            controles::supprimer_bareme(&tx, *b)?;
        }
    }
    medias::supprimer_orphelins(&tx, &lus.iter().filter_map(|(_, m)| *m).collect::<Vec<_>>())?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Suppression, Some(&json!({ "code": code, "libelle": fiche.question.libelle })))?;
    tx.commit()?;
    Ok(())
}

/// Range une image pour une réponse (vignette) : son identifiant de média.
pub fn ajouter_image(conn: &mut Connection, chemin: &Path) -> Resultat<i64> {
    let fichier = medias::lire_fichier(chemin)?;
    if fichier.type_media != "image" {
        return erreur("fichier", tr!("Choisissez une image (PNG, JPEG, WebP, SVG…)."));
    }
    let tx = conn.transaction()?;
    let id = medias::stocker(&tx, &fichier)?;
    tx.commit()?;
    Ok(id)
}
