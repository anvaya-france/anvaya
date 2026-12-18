//! Propriétés des articles (Bibliothèque › Référentiel › Propriétés des articles ; étape C4a, règles :
//! docs/catalogue.md) : définitions (type, unité, bornes, format, valeur par défaut), valeurs
//! permises d'une propriété « liste », et contrôle d'une valeur saisie sur un article.
//!
//! Une propriété se lit dans les formules : `article.<code>` (C2). Son code ne peut donc ni
//! reprendre un attribut de l'article (code, designation, famille, familles, nature), ni un
//! mot réservé ; ni changer, ni disparaître, tant qu'une formule l'utilise.

use std::collections::HashMap;

use regex::Regex;
use rusqlite::{Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::catalogue_propre;
use crate::commun::audit::{self, ActionAudit};
use crate::commun::saisie::{texte, texte_sql};
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::expression::evaluation::Valeur;
use crate::expression::types::ATTRIBUTS_ARTICLE;
use crate::expression::{refus_code, unites};

pub const ENTITE: &str = "propriete";

/// Longueur maximale d'un code construit à partir du nom.
const LONGUEUR_CODE: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeDonnee {
    #[default]
    Texte,
    Nombre,
    Booleen,
    Date,
    Liste,
}

impl TypeDonnee {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Texte => "texte",
            Self::Nombre => "nombre",
            Self::Booleen => "booleen",
            Self::Date => "date",
            Self::Liste => "liste",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "texte" => Self::Texte,
            "nombre" => Self::Nombre,
            "booleen" => Self::Booleen,
            "date" => Self::Date,
            "liste" => Self::Liste,
            _ => return None,
        })
    }
}
texte_sql!(TypeDonnee);

/// Valeur permise d'une propriété « liste ».
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValeurPropriete {
    #[serde(default)]
    pub id: Option<i64>,
    /// Vide : construit à partir du libellé (« Chêne » → chene).
    #[serde(default)]
    pub code: Option<String>,
    pub libelle: String,
    /// Articles qui ont cette valeur (lecture seule).
    #[serde(default)]
    pub articles: i64,
}

/// Définition d'une propriété.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Propriete {
    #[serde(default)]
    pub id: Option<i64>,
    /// Vide : construit à partir du nom (« Classe d'emploi » → classe_d_emploi).
    #[serde(default)]
    pub code: Option<String>,
    pub nom: String,
    #[serde(default)]
    pub groupe: Option<String>,
    #[serde(default)]
    pub type_donnee: TypeDonnee,
    /// Unité d'une propriété « nombre ».
    #[serde(default)]
    pub unite_id: Option<i64>,
    /// Obligatoire dès qu'une famille de l'article l'attend.
    #[serde(default)]
    pub obligatoire: bool,
    /// Proposée comme filtre dans la Bibliothèque.
    #[serde(default)]
    pub filtrable: bool,
    #[serde(default)]
    pub valeur_min: Option<f64>,
    #[serde(default)]
    pub valeur_max: Option<f64>,
    /// Format attendu d'une propriété « texte » (expression régulière, toute la valeur).
    #[serde(default)]
    pub regex_validation: Option<String>,
    /// Valeur proposée sur un nouvel article (code de la valeur pour une liste).
    #[serde(default)]
    pub valeur_defaut: Option<String>,
    #[serde(default)]
    pub ordre: i64,
    #[serde(default)]
    pub valeurs: Vec<ValeurPropriete>,
    /// Code de l'unité (lecture seule).
    #[serde(default)]
    pub unite: Option<String>,
    /// Articles qui ont une valeur, familles qui l'attendent (lecture seule).
    #[serde(default)]
    pub articles: i64,
    #[serde(default)]
    pub familles: i64,
}

fn erreur<T>(champ: impl Into<String>, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

/// Propriétés du catalogue propre, avec leurs valeurs permises, dans l'ordre d'affichage.
pub fn lister(conn: &Connection) -> Resultat<Vec<Propriete>> {
    let catalogue = catalogue_propre(conn)?;
    let mut stmt = conn.prepare(
        "SELECT p.id, p.code, p.nom, p.groupe, p.type_donnee, p.unite_id, p.obligatoire, p.filtrable,
                p.valeur_min, p.valeur_max, p.regex_validation, p.valeur_defaut, p.ordre, u.code,
                (SELECT count(*) FROM articles_proprietes ap WHERE ap.propriete_id = p.id),
                (SELECT count(*) FROM familles_proprietes fp WHERE fp.propriete_id = p.id)
           FROM proprietes p LEFT JOIN unites u ON u.id = p.unite_id
          WHERE p.catalogue_id = ?1
          ORDER BY p.ordre, p.nom COLLATE NOCASE, p.id",
    )?;
    let mut liste = stmt
        .query_map([catalogue], |r| {
            Ok(Propriete {
                id: r.get(0)?,
                code: r.get(1)?,
                nom: r.get(2)?,
                groupe: r.get(3)?,
                type_donnee: r.get(4)?,
                unite_id: r.get(5)?,
                obligatoire: r.get(6)?,
                filtrable: r.get(7)?,
                valeur_min: r.get(8)?,
                valeur_max: r.get(9)?,
                regex_validation: r.get(10)?,
                valeur_defaut: r.get(11)?,
                ordre: r.get(12)?,
                unite: r.get(13)?,
                articles: r.get(14)?,
                familles: r.get(15)?,
                valeurs: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut valeurs: HashMap<i64, Vec<ValeurPropriete>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT v.propriete_id, v.id, v.code, v.libelle,
                (SELECT count(*) FROM articles_proprietes ap WHERE ap.propriete_valeur_id = v.id)
           FROM proprietes_valeurs v ORDER BY v.propriete_id, v.ordre, v.id",
    )?;
    let lignes = stmt.query_map([], |r| {
        Ok((r.get::<_, i64>(0)?, ValeurPropriete { id: r.get(1)?, code: r.get(2)?, libelle: r.get(3)?, articles: r.get(4)? }))
    })?;
    for l in lignes {
        let (propriete, valeur) = l?;
        valeurs.entry(propriete).or_default().push(valeur);
    }
    for p in &mut liste {
        p.valeurs = p.id.and_then(|id| valeurs.remove(&id)).unwrap_or_default();
    }
    Ok(liste)
}

/// Une propriété, par son id.
pub fn lire(conn: &Connection, id: i64) -> Resultat<Option<Propriete>> {
    Ok(lister(conn)?.into_iter().find(|p| p.id == Some(id)))
}

/// Code lisible construit à partir d'un texte : minuscules sans accents, autres caractères
/// remplacés par _ (« Classe d'emploi » → classe_d_emploi).
pub(crate) fn code_depuis(texte: &str, longueur: usize) -> String {
    let mut code = String::new();
    for c in crate::commun::pays::sans_accents(texte).chars() {
        if c.is_ascii_alphanumeric() {
            code.push(c.to_ascii_lowercase());
        } else if !code.is_empty() && !code.ends_with('_') {
            code.push('_');
        }
    }
    let code: String = code.trim_end_matches('_').chars().take(longueur).collect();
    let code = code.trim_end_matches('_').to_string();
    if code.starts_with(|c: char| c.is_ascii_digit()) {
        format!("p_{code}")
    } else {
        code
    }
}

fn code_pris(conn: &Connection, catalogue: i64, code: &str, id: Option<i64>) -> Resultat<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM proprietes WHERE catalogue_id = ?1 AND code = ?2 AND id IS NOT ?3)",
        rusqlite::params![catalogue, code, id],
        |r| r.get(0),
    )?)
}

/// Code libre construit à partir du nom, suivi de _2, _3… s'il est déjà pris (ou réservé).
fn code_depuis_nom(conn: &Connection, catalogue: i64, nom: &str, id: Option<i64>) -> Resultat<String> {
    let mut base = code_depuis(nom, LONGUEUR_CODE);
    if base.is_empty() {
        base = "propriete".into();
    }
    for n in 1..10_000 {
        let code = if n == 1 { base.clone() } else { format!("{base}_{n}") };
        if refus(&code).is_none() && !code_pris(conn, catalogue, &code, id)? {
            return Ok(code);
        }
    }
    Err(AppError::base(tr!("Aucun code libre pour cette propriété : saisissez-en un.")))
}

/// Raison de refuser un code de propriété (format, mot réservé, attribut de l'article).
pub fn refus(code: &str) -> Option<String> {
    if let Some(r) = refus_code(code) {
        return Some(r);
    }
    if ATTRIBUTS_ARTICLE.contains(&code) {
        return Some(tr!("« {code} » se lit déjà dans les formules (article.{code}) : choisissez un autre code.", code = code));
    }
    None
}

/// Colonnes qui contiennent des expressions (formules et conditions).
const COLONNES_EXPRESSION: &[(&str, &str)] = &[
    ("regles", "condition"),
    ("regles", "expression"),
    ("grilles_prix_conditions", "operande"),
    ("grilles_prix_lignes", "formule"),
    ("articles_eco_contributions", "expression_montant"),
    ("articles_composants", "expression_quantite"),
    ("articles_composants", "inclure_si"),
    ("variables", "expression"),
    ("modeles_sous_produits", "expression_nombre"),
    // Configurateur (étape C6b) : conditions des questions et des réponses, modèles de texte.
    ("questions", "visible_si"),
    ("questions", "obligatoire_si"),
    ("questions", "validation"),
    ("questions_reponses", "disponible_si"),
    // Étape G1 : « Réponses proposées si » (reponse.<code>) et quantités des réponses.
    ("questions", "reponses_si"),
    ("questions_reponses", "quantite"),
    ("modeles_configuration", "texte_devis"),
    ("regles", "message"),
];

/// Expressions qui lisent la propriété (`article.<code>`, ou `<question>.<code>` : propriété
/// de l'article choisi par une réponse).
pub fn usages_expression(conn: &Connection, code: &str) -> Resultat<Vec<String>> {
    let motif = Regex::new(&format!(r"[A-Za-z0-9_]\.{}($|[^A-Za-z0-9_])", regex::escape(code)))
        .map_err(|e| AppError::base(e.to_string()))?;
    let mut usages = Vec::new();
    for (table, colonne) in COLONNES_EXPRESSION {
        let mut stmt = conn.prepare(&format!("SELECT {colonne} FROM {table} WHERE {colonne} LIKE '%.' || ?1 || '%'"))?;
        let textes = stmt.query_map([code], |r| r.get::<_, String>(0))?;
        for t in textes {
            let t = t?;
            if motif.is_match(&t) {
                usages.push(t);
            }
        }
    }
    Ok(usages)
}

/// Ce qu'on voulait faire d'une propriété que des formules lisent encore.
#[derive(Clone, Copy)]
enum ActionBloquee {
    ChangerCode,
    ChangerType,
    Supprimer,
}

/// Refus d'une action sur une propriété lue par des formules ; `usages` n'est jamais vide
/// (la première formule sert d'exemple).
fn message_usages(code: &str, usages: &[String], action: ActionBloquee) -> String {
    let nombre = usages.len();
    let exemple = usages.first().map(String::as_str).unwrap_or_default();
    match action {
        ActionBloquee::ChangerCode => tr!(
            "« article.{code} » est utilisée par {nombre} formule(s) (par exemple : {exemple}) : changer son code est impossible tant qu'elles l'utilisent.",
            code = code,
            nombre = nombre,
            exemple = exemple
        ),
        ActionBloquee::ChangerType => tr!(
            "« article.{code} » est utilisée par {nombre} formule(s) (par exemple : {exemple}) : changer son type est impossible tant qu'elles l'utilisent.",
            code = code,
            nombre = nombre,
            exemple = exemple
        ),
        ActionBloquee::Supprimer => tr!(
            "« article.{code} » est utilisée par {nombre} formule(s) (par exemple : {exemple}) : la supprimer est impossible tant qu'elles l'utilisent.",
            code = code,
            nombre = nombre,
            exemple = exemple
        ),
    }
}

/// Valeur d'une propriété, telle qu'elle est écrite dans `articles_proprietes`.
#[derive(Debug, Clone, PartialEq)]
pub enum ValeurEcrite {
    Texte(String),
    Nombre(f64),
    Valeur(i64),
}

/// Nombre saisi : espaces ignorés, marque décimale selon la langue de l'interface (`point_decimal`).
fn nombre(texte: &str) -> Option<f64> {
    let t = crate::commun::saisie::point_decimal(&texte.chars().filter(|c| !c.is_whitespace() && *c != '\u{202f}').collect::<String>());
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn lisible(v: f64) -> String {
    unites::mesure(v).normalize().to_string().replace('.', ",")
}

/// Contrôle et convertit une valeur saisie (texte, ou id de valeur pour une liste) ;
/// vide → `None`. Le message d'erreur est prêt à afficher.
pub fn valeur_saisie(def: &Propriete, saisie: Option<&str>, valeur_id: Option<i64>) -> Result<Option<ValeurEcrite>, String> {
    let saisie = saisie.map(str::trim).filter(|s| !s.is_empty());
    match def.type_donnee {
        TypeDonnee::Liste => {
            let valeur = match (valeur_id, saisie) {
                (Some(id), _) => def.valeurs.iter().find(|v| v.id == Some(id)),
                (None, Some(t)) => def.valeurs.iter().find(|v| {
                    v.code.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(t)) || v.libelle.trim().eq_ignore_ascii_case(t)
                }),
                (None, None) => return Ok(None),
            };
            match valeur.and_then(|v| v.id) {
                Some(id) => Ok(Some(ValeurEcrite::Valeur(id))),
                None => Err(tr!("Choisissez une des valeurs de « {propriete} ».", propriete = def.nom)),
            }
        }
        _ if saisie.is_none() => Ok(None),
        TypeDonnee::Texte => {
            let t = saisie.unwrap_or_default().to_string();
            if let Some(format) = def.regex_validation.as_deref().filter(|f| !f.trim().is_empty()) {
                let motif = Regex::new(&format!("^(?:{format})$")).map_err(|_| tr!("Le format attendu de la propriété est mal écrit."))?;
                if !motif.is_match(&t) {
                    return Err(tr!("« {saisie} » ne respecte pas le format attendu de « {propriete} ».", saisie = t, propriete = def.nom));
                }
            }
            Ok(Some(ValeurEcrite::Texte(t)))
        }
        TypeDonnee::Nombre => {
            let t = saisie.unwrap_or_default();
            let Some(v) = nombre(t) else { return Err(tr!("« {saisie} » n'est pas un nombre (ex. 18,5).", saisie = t)) };
            let unite = def.unite.as_deref().map(|u| format!(" {u}")).unwrap_or_default();
            match (def.valeur_min, def.valeur_max) {
                (Some(min), Some(max)) if v < min || v > max => {
                    Err(tr!("La valeur doit être comprise entre {minimum} et {maximum}.", minimum = lisible(min), maximum = format!("{}{unite}", lisible(max))))
                }
                (Some(min), None) if v < min => Err(tr!("La valeur doit être d'au moins {minimum}.", minimum = format!("{}{unite}", lisible(min)))),
                (None, Some(max)) if v > max => Err(tr!("La valeur doit être d'au plus {maximum}.", maximum = format!("{}{unite}", lisible(max)))),
                _ => Ok(Some(ValeurEcrite::Nombre(v))),
            }
        }
        TypeDonnee::Booleen => match saisie.unwrap_or_default().to_lowercase().as_str() {
            "true" | "oui" | "vrai" | "1" => Ok(Some(ValeurEcrite::Nombre(1.0))),
            "false" | "non" | "faux" | "0" => Ok(Some(ValeurEcrite::Nombre(0.0))),
            t => Err(tr!("« {saisie} » : répondez oui ou non.", saisie = t)),
        },
        TypeDonnee::Date => {
            let t = saisie.unwrap_or_default();
            chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d")
                .map(|d| Some(ValeurEcrite::Texte(d.format("%Y-%m-%d").to_string())))
                .map_err(|_| tr!("« {saisie} » n'est pas une date (aaaa-mm-jj).", saisie = t))
        }
    }
}

/// Écriture canonique d'une valeur stockée (texte, nombre ou valeur de liste), telle que la
/// relisent le formulaire et l'historique : nombre au point (18.5), booléen true/false, date
/// ISO, code de la valeur pour une liste.
pub fn canonique(type_donnee: TypeDonnee, texte: Option<&str>, nombre: Option<f64>, code_valeur: Option<&str>) -> Option<String> {
    match type_donnee {
        TypeDonnee::Texte | TypeDonnee::Date => texte.map(str::to_string),
        TypeDonnee::Nombre => nombre.map(|n| unites::mesure(n).normalize().to_string()),
        TypeDonnee::Booleen => nombre.map(|n| if n != 0.0 { "true" } else { "false" }.to_string()),
        TypeDonnee::Liste => code_valeur.map(str::to_string),
    }
}

/// Valeur d'une propriété dans une formule : nombre, booléen, ou texte (date ISO, code de la
/// valeur d'une liste).
pub fn valeur_expression(type_donnee: TypeDonnee, texte: Option<String>, nombre: Option<f64>, code_valeur: Option<String>) -> Valeur {
    match type_donnee {
        TypeDonnee::Texte | TypeDonnee::Date => texte.map_or(Valeur::Null, Valeur::Texte),
        TypeDonnee::Nombre => nombre.map_or(Valeur::Null, |n| Valeur::Nombre(unites::mesure(n))),
        TypeDonnee::Booleen => nombre.map_or(Valeur::Null, |n| Valeur::Booleen(n != 0.0)),
        TypeDonnee::Liste => code_valeur.map_or(Valeur::Null, Valeur::Texte),
    }
}

/// Valeurs des propriétés des articles, par article puis code, pour les formules.
pub fn valeurs_des_articles(conn: &Connection) -> Resultat<HashMap<i64, HashMap<String, Valeur>>> {
    let mut stmt = conn.prepare(
        "SELECT ap.article_id, p.code, p.type_donnee, ap.valeur_texte, ap.valeur_nombre, v.code
           FROM articles_proprietes ap
           JOIN proprietes p ON p.id = ap.propriete_id
           LEFT JOIN proprietes_valeurs v ON v.id = ap.propriete_valeur_id",
    )?;
    let mut valeurs: HashMap<i64, HashMap<String, Valeur>> = HashMap::new();
    let lignes = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, TypeDonnee>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<f64>>(4)?,
            r.get::<_, Option<String>>(5)?,
        ))
    })?;
    for l in lignes {
        let (article, code, type_donnee, texte, nombre, code_valeur) = l?;
        valeurs.entry(article).or_default().insert(code, valeur_expression(type_donnee, texte, nombre, code_valeur));
    }
    Ok(valeurs)
}

/// Enregistre une propriété (création ou modification), tracée dans l'historique.
pub fn enregistrer(conn: &mut Connection, saisie: Propriete) -> Resultat<i64> {
    let tx = conn.transaction()?;
    let id = enregistrer_dans(&tx, saisie)?;
    tx.commit()?;
    Ok(id)
}

pub(crate) fn enregistrer_dans(tx: &Transaction<'_>, mut saisie: Propriete) -> Resultat<i64> {
    let Some(nom) = texte(Some(saisie.nom.clone())) else {
        return erreur("nom", tr!("Le nom de la propriété est obligatoire."));
    };
    let catalogue = catalogue_propre(tx)?;
    let ancienne = match saisie.id {
        Some(id) => Some(lire(tx, id)?.ok_or_else(|| AppError::validation("id", tr!("Propriété introuvable.")))?),
        None => None,
    };
    // Code : saisi, sinon construit à partir du nom (le code d'une propriété existante est gardé).
    let code = match texte(saisie.code.clone()) {
        Some(c) => {
            if let Some(r) = refus(&c) {
                return erreur("code", r);
            }
            if code_pris(tx, catalogue, &c, saisie.id)? {
                return Err(AppError::Doublon { champ: "code".into(), message: tr!("Une propriété porte déjà ce code.") });
            }
            c
        }
        None => match ancienne.as_ref().and_then(|a| a.code.clone()) {
            Some(c) => c,
            None => code_depuis_nom(tx, catalogue, &nom, saisie.id)?,
        },
    };
    if let Some(a) = &ancienne {
        let ancien_code = a.code.clone().unwrap_or_default();
        if ancien_code != code {
            let usages = usages_expression(tx, &ancien_code)?;
            if !usages.is_empty() {
                return erreur("code", message_usages(&ancien_code, &usages, ActionBloquee::ChangerCode));
            }
        }
        if a.type_donnee != saisie.type_donnee {
            if a.articles > 0 {
                return erreur(
                    "typeDonnee",
                    tr!("{nombre} article(s) ont une valeur pour cette propriété : son type ne peut plus changer.", nombre = a.articles),
                );
            }
            let usages = usages_expression(tx, &ancien_code)?;
            if !usages.is_empty() {
                return erreur("typeDonnee", message_usages(&ancien_code, &usages, ActionBloquee::ChangerType));
            }
        }
    }

    // Ce qui ne sert qu'à certains types est effacé.
    let groupe = texte(saisie.groupe.clone());
    if saisie.type_donnee != TypeDonnee::Nombre {
        saisie.unite_id = None;
        saisie.valeur_min = None;
        saisie.valeur_max = None;
    }
    let format = if saisie.type_donnee == TypeDonnee::Texte { texte(saisie.regex_validation.clone()) } else { None };
    if let Some(f) = &format {
        if Regex::new(&format!("^(?:{f})$")).is_err() {
            return erreur("regexValidation", tr!("Le format attendu est mal écrit (expression régulière)."));
        }
    }
    if let (Some(min), Some(max)) = (saisie.valeur_min, saisie.valeur_max) {
        if max < min {
            return erreur("valeurMax", tr!("Le maximum doit être supérieur ou égal au minimum."));
        }
    }
    if let Some(u) = saisie.unite_id {
        let existe: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM unites WHERE id = ?1)", [u], |r| r.get(0))?;
        if !existe {
            return erreur("uniteId", tr!("Unité introuvable."));
        }
    }

    // Valeurs permises (liste) : libellé obligatoire, code construit à partir du libellé.
    let mut valeurs: Vec<ValeurPropriete> = Vec::new();
    if saisie.type_donnee == TypeDonnee::Liste {
        for (j, v) in saisie.valeurs.iter().enumerate() {
            let Some(libelle) = texte(Some(v.libelle.clone())) else {
                if v.id.is_none() && texte(v.code.clone()).is_none() {
                    continue; // ligne laissée vide
                }
                return erreur(format!("valeurs.{j}.libelle"), tr!("Le libellé de la valeur est obligatoire."));
            };
            let code = texte(v.code.clone()).unwrap_or_else(|| code_depuis(&libelle, LONGUEUR_CODE));
            if code.is_empty() {
                return erreur(format!("valeurs.{j}.code"), tr!("Indiquez un code pour cette valeur."));
            }
            if valeurs.iter().any(|w| w.code.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(&code))) {
                return erreur(format!("valeurs.{j}.code"), tr!("La valeur « {code} » figure déjà dans la liste.", code = code));
            }
            valeurs.push(ValeurPropriete { id: v.id, code: Some(code), libelle, articles: 0 });
        }
        if valeurs.is_empty() {
            return erreur("valeurs", tr!("Une propriété « liste » a au moins une valeur."));
        }
    }
    // Valeurs retirées : seulement si aucun article ne les a.
    if let Some(a) = &ancienne {
        for v in &a.valeurs {
            let gardee = saisie.type_donnee == TypeDonnee::Liste && valeurs.iter().any(|w| w.id == v.id);
            if !gardee && v.articles > 0 {
                return erreur(
                    "valeurs",
                    tr!("La valeur « {valeur} » sert à {nombre} article(s) : elle ne peut pas être retirée.", valeur = v.libelle, nombre = v.articles),
                );
            }
        }
    }

    // Valeur par défaut, contrôlée comme une valeur d'article.
    let defaut = texte(saisie.valeur_defaut.clone());
    let unite = match saisie.unite_id {
        Some(u) => tx.query_row("SELECT code FROM unites WHERE id = ?1", [u], |r| r.get(0)).optional()?,
        None => None,
    };
    let def = Propriete { type_donnee: saisie.type_donnee, regex_validation: format.clone(), unite, valeurs: valeurs.clone(), ..saisie.clone() };
    let defaut = match &defaut {
        None => None,
        Some(d) if saisie.type_donnee == TypeDonnee::Liste => {
            // Défaut d'une liste : le code (ou le libellé) d'une valeur de la liste.
            match valeurs.iter().find(|v| v.code.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(d)) || v.libelle.eq_ignore_ascii_case(d)) {
                Some(v) => v.code.clone(),
                None => return erreur("valeurDefaut", tr!("La valeur par défaut doit être une des valeurs de la liste.")),
            }
        }
        Some(d) => match valeur_saisie(&def, Some(d), None) {
            Ok(Some(ValeurEcrite::Texte(t))) => Some(t),
            Ok(Some(ValeurEcrite::Nombre(n))) => canonique(saisie.type_donnee, None, Some(n), None),
            Ok(_) => None,
            Err(m) => return erreur("valeurDefaut", m),
        },
    };

    let id = match &ancienne {
        Some(a) => {
            let id = a.id.unwrap_or_default();
            tx.execute(
                "UPDATE proprietes SET code = ?1, nom = ?2, groupe = ?3, type_donnee = ?4, unite_id = ?5, obligatoire = ?6,
                        filtrable = ?7, valeur_min = ?8, valeur_max = ?9, regex_validation = ?10, valeur_defaut = ?11
                  WHERE id = ?12",
                rusqlite::params![
                    code,
                    nom,
                    groupe,
                    saisie.type_donnee,
                    saisie.unite_id,
                    saisie.obligatoire,
                    saisie.filtrable,
                    saisie.valeur_min,
                    saisie.valeur_max,
                    format,
                    defaut,
                    id
                ],
            )?;
            audit::tracer(tx, ENTITE, id, ActionAudit::Modification, Some(&json!({ "nom": nom, "code": code })))?;
            id
        }
        None => {
            let ordre: i64 =
                tx.query_row("SELECT coalesce(max(ordre), 0) + 1 FROM proprietes WHERE catalogue_id = ?1", [catalogue], |r| r.get(0))?;
            tx.execute(
                "INSERT INTO proprietes (catalogue_id, code, nom, groupe, type_donnee, unite_id, obligatoire, filtrable,
                                         valeur_min, valeur_max, regex_validation, valeur_defaut, ordre)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                rusqlite::params![
                    catalogue,
                    code,
                    nom,
                    groupe,
                    saisie.type_donnee,
                    saisie.unite_id,
                    saisie.obligatoire,
                    saisie.filtrable,
                    saisie.valeur_min,
                    saisie.valeur_max,
                    format,
                    defaut,
                    ordre
                ],
            )?;
            let id = tx.last_insert_rowid();
            audit::tracer(tx, ENTITE, id, ActionAudit::Creation, Some(&json!({ "nom": nom, "code": code })))?;
            id
        }
    };

    // Valeurs écrites par id : renommer une valeur garde les articles qui l'ont.
    let gardees: Vec<i64> = valeurs.iter().filter_map(|v| v.id).collect();
    if let Some(a) = &ancienne {
        for v in &a.valeurs {
            if let Some(vid) = v.id.filter(|vid| !gardees.contains(vid)) {
                tx.execute("DELETE FROM proprietes_valeurs WHERE id = ?1", [vid])?;
            }
        }
    }
    // Codes provisoires d'abord : deux valeurs peuvent échanger leurs codes.
    for vid in &gardees {
        tx.execute("UPDATE proprietes_valeurs SET code = '~' || id WHERE id = ?1 AND propriete_id = ?2", rusqlite::params![vid, id])?;
    }
    for (ordre, v) in valeurs.iter().enumerate() {
        match v.id {
            Some(vid) => {
                let n = tx.execute(
                    "UPDATE proprietes_valeurs SET code = ?1, libelle = ?2, ordre = ?3 WHERE id = ?4 AND propriete_id = ?5",
                    rusqlite::params![v.code, v.libelle, ordre as i64, vid, id],
                )?;
                if n == 0 {
                    return erreur(format!("valeurs.{ordre}.libelle"), tr!("Valeur introuvable."));
                }
            }
            None => {
                tx.execute(
                    "INSERT INTO proprietes_valeurs (propriete_id, code, libelle, ordre) VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![id, v.code, v.libelle, ordre as i64],
                )?;
            }
        }
    }
    Ok(id)
}

pub fn supprimer(conn: &mut Connection, id: i64) -> Resultat<()> {
    let tx = conn.transaction()?;
    let Some(p) = lire(&tx, id)? else { return erreur("id", tr!("Propriété introuvable.")) };
    if p.articles > 0 {
        return erreur(
            "id",
            tr!("La propriété « {propriete} » a une valeur sur {nombre} article(s) : retirez-les d'abord.", propriete = p.nom, nombre = p.articles),
        );
    }
    let code = p.code.clone().unwrap_or_default();
    let usages = usages_expression(&tx, &code)?;
    if !usages.is_empty() {
        return erreur("id", message_usages(&code, &usages, ActionBloquee::Supprimer));
    }
    tx.execute("DELETE FROM proprietes WHERE id = ?1", [id])?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Suppression, Some(&json!({ "nom": p.nom, "code": code })))?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_construits_a_partir_du_nom() {
        assert_eq!(code_depuis("Classe d'emploi", 30), "classe_d_emploi");
        assert_eq!(code_depuis("  Épaisseur (mm) ", 30), "epaisseur_mm");
        assert_eq!(code_depuis("3 plis", 30), "p_3_plis");
        assert_eq!(code_depuis("Chêne", 30), "chene");
        assert!(refus("designation").is_some());
        assert!(refus("quantite").is_some());
        assert!(refus("Essence").is_some());
        assert!(refus("essence").is_none());
    }

    fn def(type_donnee: TypeDonnee) -> Propriete {
        Propriete { nom: "Essai".into(), type_donnee, ..Default::default() }
    }

    #[test]
    fn valeurs_saisies() {
        let mut n = def(TypeDonnee::Nombre);
        n.valeur_min = Some(1.0);
        n.valeur_max = Some(5.0);
        assert_eq!(valeur_saisie(&n, Some(" 3,5 "), None), Ok(Some(ValeurEcrite::Nombre(3.5))));
        assert_eq!(valeur_saisie(&n, Some(""), None), Ok(None));
        assert!(valeur_saisie(&n, Some("7"), None).unwrap_err().contains("entre 1 et 5"));
        assert!(valeur_saisie(&n, Some("abc"), None).is_err());
        let b = def(TypeDonnee::Booleen);
        assert_eq!(valeur_saisie(&b, Some("true"), None), Ok(Some(ValeurEcrite::Nombre(1.0))));
        assert_eq!(valeur_saisie(&b, Some("Non"), None), Ok(Some(ValeurEcrite::Nombre(0.0))));
        let d = def(TypeDonnee::Date);
        assert_eq!(valeur_saisie(&d, Some("2026-12-11"), None), Ok(Some(ValeurEcrite::Texte("2026-12-11".into()))));
        assert!(valeur_saisie(&d, Some("11/12/2026"), None).is_err());
        let mut t = def(TypeDonnee::Texte);
        t.regex_validation = Some("[A-Z]{2}-[0-9]+".into());
        assert!(valeur_saisie(&t, Some("AB-12"), None).is_ok());
        assert!(valeur_saisie(&t, Some("AB-12x"), None).is_err());
        let mut l = def(TypeDonnee::Liste);
        l.valeurs = vec![ValeurPropriete { id: Some(4), code: Some("chene".into()), libelle: "Chêne".into(), articles: 0 }];
        assert_eq!(valeur_saisie(&l, None, Some(4)), Ok(Some(ValeurEcrite::Valeur(4))));
        assert_eq!(valeur_saisie(&l, Some("CHENE"), None), Ok(Some(ValeurEcrite::Valeur(4))));
        assert_eq!(valeur_saisie(&l, Some("Chêne"), None), Ok(Some(ValeurEcrite::Valeur(4))));
        assert!(valeur_saisie(&l, None, Some(5)).is_err());
        assert_eq!(canonique(TypeDonnee::Nombre, None, Some(18.5), None).as_deref(), Some("18.5"));
        assert_eq!(canonique(TypeDonnee::Nombre, None, Some(3.0), None).as_deref(), Some("3"));
        assert_eq!(canonique(TypeDonnee::Booleen, None, Some(0.0), None).as_deref(), Some("false"));
    }
}
