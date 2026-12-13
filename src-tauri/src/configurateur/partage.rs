//! Partage des modèles du configurateur (étape C6b-2) : un fichier JSON lisible porte un
//! modèle, ses sous-produits, ses questions (images comprises), les variables et articles
//! qu'ils nomment, et les articles qui l'utilisent (tableau de prix, coût, réglages).
//! L'exemple « Fenêtre bois sur mesure » est un fichier de ce format.
//!
//! Import d'un bloc : ce qui existe déjà (même code) est repris, le reste créé. Refusé, sans
//! rien créer, si le modèle ou un produit existe déjà, ou si une question du même code n'a pas
//! le même type ou les mêmes réponses : le message liste chaque différence.
//! Règles : docs/configurateur.md.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use base64::Engine;
use rusqlite::{Connection, OptionalExtension, Transaction};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::controles::{self, texte};
use super::grille::{self, GrilleDimensions};
use super::modeles::{self, Element, ModeleDetail, SaisieEtape, SaisieModele, SaisieRegle, SaisieSousProduit};
use super::questions::{self, dessin_depuis, valeurs_dessin, ModePrixReponse, PrixReponse, SaisieQuestion, SaisieReponse, VariableReponse, DESSIN_PAR_CHAMPS};
use super::reglages::{self, ReglageQuestion, ReglageReponse, ReglagesArticle, ValeurVariable};
use crate::catalogue::familles::{self, FamilleArticle};
use crate::catalogue::model::{SaisieArticle, SaisieProprieteArticle};
use crate::catalogue::proprietes::{self, Propriete, TypeDonnee, ValeurPropriete};
use crate::catalogue::{catalogue_propre, medias, repo, ModePrix, Nature};
use crate::commun::calcul::vers_unites;
use crate::error::{AppError, Resultat};
use crate::expression::dictionnaire::{type_donnee, type_question, Question as QuestionDico};
use crate::expression::{TypeExpr, Usage};

/// Les fichiers exportés avant le renommage (`ancien_nom::ANCIEN_FORMAT_CONFIGURATEUR`) se lisent aussi.
pub const FORMAT: &str = "anvaya-configurateur";
/// 1 : étape C6b-2 ; 2 : étape G1 (propriétés, prix de l'article, quantités, familles,
/// « Réponses proposées si »). Les deux se lisent.
pub const VERSION: i64 = 2;

fn vrai() -> bool {
    true
}

fn faux(b: &bool) -> bool {
    !*b
}

fn zero(n: &i64) -> bool {
    *n == 0
}

fn aucun() -> String {
    "aucun".into()
}

fn produit() -> Nature {
    Nature::Produit
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilleFichier {
    pub code: String,
    pub nom: String,
    /// Code de la famille parente (plus haut dans le fichier, ou déjà dans la base).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Taux en % (« 20 », « 5.5 »).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tva: Option<String>,
}

/// Article simple nommé par le modèle (poignée, main-d'œuvre…) ; prix en euros HT.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleFichier {
    pub code: String,
    pub designation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub nature: Nature,
    pub unite: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tva: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub famille: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prix_achat: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prix_vente: Option<String>,
    /// Valeurs des propriétés, par code (nombre au point, oui / non, code d'une valeur de liste).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub proprietes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValeurProprieteFichier {
    pub code: String,
    pub libelle: String,
}

/// Propriété des articles (Bibliothèque › Référentiel › Propriétés des articles).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProprieteFichier {
    pub code: String,
    pub nom: String,
    #[serde(rename = "type")]
    pub type_donnee: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unite: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groupe: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub valeurs: Vec<ValeurProprieteFichier>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VariableFichier {
    pub code: String,
    #[serde(rename = "type")]
    pub type_donnee: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unite: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaut: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageFichier {
    pub nom: String,
    pub base64: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReponseFichier {
    pub code: String,
    pub libelle: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "faux")]
    pub par_defaut: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disponible_si: Option<String>,
    /// Code de l'article ajouté par la réponse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub article: Option<String>,
    /// Plus-value fixe (€ HT) ou formule (en €).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formule: Option<String>,
    /// Chiffrée au prix de vente de son article.
    #[serde(default, skip_serializing_if = "faux")]
    pub prix_article: bool,
    /// Quantité (formule) ; vide : 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantite: Option<String>,
    #[serde(default, skip_serializing_if = "zero")]
    pub delai: i64,
    /// Valeurs des variables, celles du dessin comprises (`dessin_couleur`…).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<ImageFichier>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionFichier {
    pub code: String,
    #[serde(rename = "type")]
    pub type_question: String,
    pub libelle: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aide: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exemple: Option<String>,
    #[serde(default, skip_serializing_if = "faux")]
    pub obligatoire: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obligatoire_si: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_si: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub validation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choix_min: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choix_max: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unite: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pas: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaut: Option<String>,
    #[serde(default = "vrai")]
    pub imprimer: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub libelle_devis: Option<String>,
    /// « Réponses proposées si » (reponse.<propriété>).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reponses_si: Option<String>,
    /// Code de la famille d'où viennent les réponses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub famille: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reponses: Vec<ReponseFichier>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EtapeFichier {
    pub code: String,
    pub libelle: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub ordre: i64,
    #[serde(default, skip_serializing_if = "faux")]
    pub facultative: bool,
    /// Codes des questions, dans l'ordre.
    pub questions: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SousProduitFichier {
    pub code: String,
    pub libelle: String,
    /// Code du modèle enfant (plus haut dans le fichier).
    pub modele: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub article: Option<String>,
    #[serde(default)]
    pub min: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nombre: Option<String>,
    pub ordre: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegleFichier {
    pub nom: String,
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cible: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default = "vrai")]
    pub actif: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeleFichier {
    pub code: String,
    pub nom: String,
    #[serde(default = "aucun")]
    pub dessin: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texte_devis: Option<String>,
    #[serde(default = "vrai")]
    pub actif: bool,
    #[serde(default)]
    pub etapes: Vec<EtapeFichier>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sous_produits: Vec<SousProduitFichier>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regles: Vec<RegleFichier>,
}

/// Tableau largeur × hauteur : limites « jusqu'à », prix en euros HT (vide : sur demande).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrilleFichier {
    pub question_largeur: String,
    pub question_hauteur: String,
    pub largeurs: Vec<f64>,
    pub hauteurs: Vec<f64>,
    /// Une ligne par hauteur, une colonne par largeur.
    pub prix: Vec<Vec<Option<String>>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReglageQuestionFichier {
    pub question: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaut: Option<String>,
    /// Liste limitée aux réponses proposées.
    #[serde(default, skip_serializing_if = "faux")]
    pub liste: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReglageReponseFichier {
    pub question: String,
    pub reponse: String,
    #[serde(default, skip_serializing_if = "faux")]
    pub serie: bool,
    /// Proposée dans une liste limitée.
    #[serde(default, skip_serializing_if = "faux")]
    pub proposee: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formule: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReglagesFichier {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<ReglageQuestionFichier>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reponses: Vec<ReglageReponseFichier>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, String>,
}

impl ReglagesFichier {
    fn est_vide(&self) -> bool {
        self.questions.is_empty() && self.reponses.is_empty() && self.variables.is_empty()
    }
}

/// Article qui se chiffre avec le modèle.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProduitFichier {
    pub code: String,
    pub designation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default = "produit")]
    pub nature: Nature,
    pub unite: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tva: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub famille: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delai_jours: Option<i64>,
    pub modele: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prix_vente: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prix_achat: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grille: Option<GrilleFichier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formule_cout: Option<String>,
    #[serde(default, skip_serializing_if = "ReglagesFichier::est_vide")]
    pub reglages: ReglagesFichier,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub proprietes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FichierModele {
    pub format: String,
    pub version: i64,
    /// Code du modèle partagé ; les autres modèles sont ses sous-produits.
    pub modele: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub familles: Vec<FamilleFichier>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub proprietes: Vec<ProprieteFichier>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub articles: Vec<ArticleFichier>,
    #[serde(default)]
    pub variables: Vec<VariableFichier>,
    #[serde(default)]
    pub questions: Vec<QuestionFichier>,
    /// Les sous-produits avant le modèle qui les utilise.
    #[serde(default)]
    pub modeles: Vec<ModeleFichier>,
    #[serde(default)]
    pub produits: Vec<ProduitFichier>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanImportModele {
    pub modele_id: i64,
    pub modele: String,
    pub produit_ids: Vec<i64>,
    pub produits: Vec<String>,
    /// « question « essence » », « article « POI-FEN-STD » »…
    pub crees: Vec<String>,
    pub repris: Vec<String>,
    /// Règles renommées parce que leur nom était pris.
    pub renommes: Vec<String>,
    /// Articles simples et produits.
    pub articles_crees: usize,
    pub questions_creees: usize,
    pub modeles_crees: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanExport {
    pub fichier: String,
    pub modeles: usize,
    pub questions: usize,
    pub produits: usize,
    pub images: usize,
}

fn refus(message: impl Into<String>) -> AppError {
    AppError::validation("fichier", message)
}

/// Erreur d'un élément importé : rien n'est importé, l'élément est nommé.
fn dans(quoi: String) -> impl FnOnce(AppError) -> AppError {
    move |e| match e {
        AppError::Validation { message, .. } | AppError::Doublon { message, .. } => refus(format!("Rien n'a été importé. {quoi} : {message}")),
        autre => autre,
    }
}

/// Montant en 1/10 000 € écrit en euros (« 420 », « 12.5 »).
fn euros_texte(v: i64) -> String {
    Decimal::new(v, 4).normalize().to_string()
}

fn euros(t: &str, quoi: &str) -> Resultat<i64> {
    vers_unites(t, 4).filter(|v| *v >= 0).ok_or_else(|| refus(format!("Rien n'a été importé. {quoi} : prix « {t} » illisible.")))
}

fn euros_opt(t: &Option<String>, quoi: &str) -> Resultat<Option<i64>> {
    texte(t).map(|t| euros(&t, quoi)).transpose()
}

fn taux_texte(taux: i64) -> String {
    Decimal::new(taux, 2).normalize().to_string()
}

fn taux_tva(conn: &Connection, pourcent: &str) -> Resultat<Option<i64>> {
    let Some(taux) = vers_unites(pourcent, 2) else { return Ok(None) };
    Ok(conn
        .query_row("SELECT id FROM taux_tva WHERE taux = ?1 AND actif = 1 ORDER BY par_defaut DESC, ordre, id LIMIT 1", [taux], |r| r.get(0))
        .optional()?)
}

fn unite(conn: &Connection, code: &str) -> Resultat<Option<i64>> {
    Ok(conn.query_row("SELECT id FROM unites WHERE code = ?1", [code], |r| r.get(0)).optional()?)
}

fn article_par_code(conn: &Connection, code: &str) -> Resultat<Option<i64>> {
    Ok(conn
        .query_row("SELECT id FROM articles WHERE code = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')", [code], |r| r.get(0))
        .optional()?)
}

fn modele_par_code(conn: &Connection, code: &str) -> Resultat<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT id FROM modeles_configuration WHERE code = ?1 COLLATE NOCASE AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
            [code],
            |r| r.get(0),
        )
        .optional()?)
}

fn famille_par_code(conn: &Connection, code: &str) -> Resultat<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT id FROM familles_articles WHERE code = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
            [code],
            |r| r.get(0),
        )
        .optional()?)
}

/// Propriété du catalogue : (id, type).
fn propriete_par_code(conn: &Connection, code: &str) -> Resultat<Option<(i64, String)>> {
    Ok(conn
        .query_row(
            "SELECT id, type_donnee FROM proprietes WHERE code = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
            [code],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

/// Valeurs de propriétés d'un article du fichier, prêtes pour sa saisie.
fn valeurs_proprietes(tx: &Transaction<'_>, valeurs: &BTreeMap<String, String>) -> Resultat<Vec<SaisieProprieteArticle>> {
    let mut l = Vec::new();
    for (code, valeur) in valeurs {
        if let Some((id, _)) = propriete_par_code(tx, code)? {
            l.push(SaisieProprieteArticle { propriete_id: Some(id), valeur: Some(valeur.clone()), valeur_id: None });
        }
    }
    Ok(l)
}

/// Variable du catalogue : (id, type).
fn variable_par_code(conn: &Connection, code: &str) -> Resultat<Option<(i64, String)>> {
    Ok(conn
        .query_row(
            "SELECT id, type FROM variables WHERE code = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
            [code],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

/// Question du catalogue : (id, type, codes des réponses).
fn question_par_code(conn: &Connection, code: &str) -> Resultat<Option<(i64, String, Vec<String>)>> {
    let q: Option<(i64, String)> = conn
        .query_row(
            "SELECT id, type FROM questions WHERE code = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
            [code],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((id, genre)) = q else { return Ok(None) };
    let reponses = conn
        .prepare("SELECT code FROM questions_reponses WHERE question_id = ?1 ORDER BY ordre, id")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Some((id, genre, reponses)))
}

/// Nom de règle libre dans le catalogue (et parmi `pris`) : le nom, sinon « nom (2) »…
fn nom_libre(conn: &Connection, nom: &str, pris: &mut HashSet<String>) -> Resultat<String> {
    let occupe = |n: &str, pris: &HashSet<String>| -> Resultat<bool> {
        let base: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM regles WHERE nom = ?1 COLLATE NOCASE AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre'))",
            [n],
            |r| r.get(0),
        )?;
        Ok(base || pris.contains(&n.to_lowercase()))
    };
    let mut choisi = nom.trim().to_string();
    let mut rang = 2;
    while occupe(&choisi, pris)? {
        choisi = format!("{} ({rang})", nom.trim());
        rang += 1;
    }
    pris.insert(choisi.to_lowercase());
    Ok(choisi)
}

/// Lit un fichier de modèle (format et version contrôlés).
pub fn lire_json(t: &str) -> Resultat<FichierModele> {
    let v: serde_json::Value = serde_json::from_str(t).map_err(|_| refus("Ce fichier n'est pas un fichier JSON lisible."))?;
    let format = v.get("format").and_then(|f| f.as_str());
    if format != Some(FORMAT) && format != Some(crate::ancien_nom::ANCIEN_FORMAT_CONFIGURATEUR) {
        return Err(refus(format!("Ce fichier n'est pas un modèle du configurateur {}.", crate::application::NOM)));
    }
    if v.get("version").and_then(|x| x.as_i64()).unwrap_or(0) > VERSION {
        return Err(refus(format!("Ce modèle vient d'une version plus récente de {} : mettez le logiciel à jour pour l'importer.", crate::application::NOM)));
    }
    serde_json::from_value(v).map_err(|e| refus(format!("Modèle illisible : {e}.")))
}

// --- Import ---------------------------------------------------------------------------------

/// Importe un fichier de modèle ; rien n'est créé en cas d'erreur.
pub fn importer(conn: &mut Connection, chemin: &Path) -> Resultat<BilanImportModele> {
    let t = std::fs::read_to_string(chemin).map_err(|e| refus(format!("Fichier illisible : {e}")))?;
    let fichier = lire_json(&t)?;
    let tx = conn.transaction()?;
    let bilan = importer_dans(&tx, &fichier)?;
    tx.commit()?;
    Ok(bilan)
}

/// Ce qui empêche l'import : chaque différence avec la base, chaque référence absente.
fn conflits(tx: &Transaction<'_>, f: &FichierModele) -> Resultat<Vec<String>> {
    let mut c: Vec<String> = Vec::new();
    if !f.modeles.iter().any(|m| m.code == f.modele) {
        c.push(format!("le modèle « {} » manque dans le fichier", f.modele));
    }
    if modele_par_code(tx, &f.modele)?.is_some() {
        c.push(format!("le modèle « {} » existe déjà", f.modele));
    }
    let mut produits_vus = HashSet::new();
    for p in &f.produits {
        if article_par_code(tx, &p.code)?.is_some() {
            c.push(format!("l'article « {} » existe déjà", p.code));
        }
        if !produits_vus.insert(p.code.to_lowercase()) {
            c.push(format!("l'article « {} » est deux fois dans le fichier", p.code));
        }
        if !f.modeles.iter().any(|m| m.code == p.modele) {
            c.push(format!("le modèle « {} » de l'article « {} » manque dans le fichier", p.modele, p.code));
        }
    }

    // Familles : la parente plus haut dans le fichier, ou déjà là.
    let mut familles_vues: HashSet<&str> = HashSet::new();
    for x in &f.familles {
        if let Some(p) = &x.parent {
            if !familles_vues.contains(p.as_str()) && famille_par_code(tx, p)?.is_none() {
                c.push(format!("famille {} : la famille parente « {p} » manque", x.code));
            }
        }
        familles_vues.insert(x.code.as_str());
    }
    let famille_connue = |code: &str| -> Resultat<bool> { Ok(familles_vues.contains(code) || famille_par_code(tx, code)?.is_some()) };
    for q in &f.questions {
        if let Some(fam) = &q.famille {
            if !famille_connue(fam)? {
                c.push(format!("{} : la famille « {fam} » manque", q.code));
            }
        }
    }

    // Propriétés : même code, même type.
    let proprietes_fichier: HashSet<&str> = f.proprietes.iter().map(|p| p.code.as_str()).collect();
    for p in &f.proprietes {
        if TypeDonnee::parse(&p.type_donnee).is_none() {
            c.push(format!("propriété {} : type « {} » inconnu", p.code, p.type_donnee));
        }
        if let Some((_, genre)) = propriete_par_code(tx, &p.code)? {
            if genre != p.type_donnee {
                c.push(format!("propriété {} : type {genre} ici, {} dans le fichier", p.code, p.type_donnee));
            }
        }
    }
    let valeurs_articles = f.articles.iter().map(|a| (&a.code, &a.proprietes)).chain(f.produits.iter().map(|p| (&p.code, &p.proprietes)));
    for (article, valeurs) in valeurs_articles {
        for code in valeurs.keys() {
            if !proprietes_fichier.contains(code.as_str()) && propriete_par_code(tx, code)?.is_none() {
                c.push(format!("article {article} : propriété « {code} » absente"));
            }
        }
    }

    // Unités et taux de TVA nommés.
    let mut unites: BTreeSet<&str> = BTreeSet::new();
    let mut taux: BTreeSet<&str> = BTreeSet::new();
    unites.extend(f.questions.iter().filter_map(|q| q.unite.as_deref()));
    unites.extend(f.variables.iter().filter_map(|v| v.unite.as_deref()));
    unites.extend(f.proprietes.iter().filter_map(|p| p.unite.as_deref()));
    unites.extend(f.produits.iter().map(|p| p.unite.as_str()));
    taux.extend(f.produits.iter().filter_map(|p| p.tva.as_deref()));
    taux.extend(f.familles.iter().filter_map(|x| x.tva.as_deref()));
    for a in &f.articles {
        if article_par_code(tx, &a.code)?.is_none() {
            unites.insert(&a.unite);
            taux.extend(a.tva.as_deref());
        }
    }
    for u in unites {
        if unite(tx, u)?.is_none() {
            c.push(format!("l'unité « {u} » n'existe pas ici"));
        }
    }
    for t in taux {
        if taux_tva(tx, t)?.is_none() {
            c.push(format!("aucun taux de TVA actif à {t} %"));
        }
    }

    // Variables et questions : même code, même nature.
    let variables_fichier: HashSet<&str> = f.variables.iter().map(|v| v.code.as_str()).collect();
    for v in &f.variables {
        match variable_par_code(tx, &v.code)? {
            Some((_, genre)) if genre != v.type_donnee => c.push(format!("variable {} : type {genre} ici, {} dans le fichier", v.code, v.type_donnee)),
            Some(_) => {}
            None => {
                if question_par_code(tx, &v.code)?.is_some() {
                    c.push(format!("« {} » est ici le code d'une question, une variable dans le fichier", v.code));
                }
            }
        }
    }
    let mut questions_fichier: HashMap<&str, HashSet<String>> = HashMap::new();
    for q in &f.questions {
        let codes: Vec<String> = q.reponses.iter().map(|r| r.code.clone()).collect();
        questions_fichier.insert(q.code.as_str(), codes.iter().map(|x| x.to_lowercase()).collect());
        match question_par_code(tx, &q.code)? {
            Some((_, genre, _)) if genre != q.type_question => c.push(format!("{} : type {genre} ici, {} dans le fichier", q.code, q.type_question)),
            Some((_, _, ici)) => {
                for r in codes.iter().filter(|r| !ici.iter().any(|x| x.eq_ignore_ascii_case(r))) {
                    c.push(format!("{} : réponse « {r} » absente ici", q.code));
                }
                for r in ici.iter().filter(|r| !codes.iter().any(|x| x.eq_ignore_ascii_case(r))) {
                    c.push(format!("{} : réponse « {r} » absente du fichier", q.code));
                }
            }
            None => {
                if variable_par_code(tx, &q.code)?.is_some() {
                    c.push(format!("« {} » est ici le code d'une variable, une question dans le fichier", q.code));
                }
            }
        }
        for r in &q.reponses {
            for code in r.variables.keys() {
                if !variables_fichier.contains(code.as_str()) && variable_par_code(tx, code)?.is_none() {
                    c.push(format!("{} : variable « {code} » absente", q.code));
                }
            }
        }
    }

    // Références du fichier : questions des étapes, sous-produits, articles.
    let articles_fichier: HashSet<String> = f.articles.iter().map(|a| a.code.to_lowercase()).collect();
    let article_connu = |code: &str| -> Resultat<bool> { Ok(articles_fichier.contains(&code.to_lowercase()) || article_par_code(tx, code)?.is_some()) };
    for q in &f.questions {
        for r in &q.reponses {
            if let Some(a) = &r.article {
                if !article_connu(a)? {
                    c.push(format!("{} : article « {a} » absent", q.code));
                }
            }
        }
    }
    let mut modeles_vus: HashSet<&str> = HashSet::new();
    for m in &f.modeles {
        for e in &m.etapes {
            for q in &e.questions {
                if !questions_fichier.contains_key(q.as_str()) {
                    c.push(format!("modèle {} : la question « {q} » manque dans le fichier", m.code));
                }
            }
        }
        for s in &m.sous_produits {
            if !modeles_vus.contains(s.modele.as_str()) {
                c.push(format!("modèle {} : le sous-produit « {} » doit être plus haut dans le fichier", m.code, s.modele));
            }
            if let Some(a) = &s.article {
                if !article_connu(a)? {
                    c.push(format!("modèle {} : article « {a} » absent", m.code));
                }
            }
        }
        for r in &m.regles {
            if ["ajouter_article", "retirer_article"].contains(&r.action.as_str()) {
                if let Some(a) = texte(&r.cible) {
                    if !article_connu(&a)? {
                        c.push(format!("règle « {} » : article « {a} » absent", r.nom));
                    }
                }
            }
        }
        modeles_vus.insert(m.code.as_str());
    }
    for p in &f.produits {
        let r = &p.reglages;
        for x in r.questions.iter().map(|x| &x.question).chain(r.reponses.iter().map(|x| &x.question)) {
            if !questions_fichier.contains_key(x.as_str()) {
                c.push(format!("article {} : la question « {x} » manque dans le fichier", p.code));
            }
        }
        for x in &r.reponses {
            if questions_fichier.get(x.question.as_str()).is_some_and(|codes| !codes.contains(&x.reponse.to_lowercase())) {
                c.push(format!("article {} : la réponse « {} » manque à la question « {} »", p.code, x.reponse, x.question));
            }
        }
        for code in r.variables.keys() {
            if !variables_fichier.contains(code.as_str()) && variable_par_code(tx, code)?.is_none() {
                c.push(format!("article {} : variable « {code} » absente", p.code));
            }
        }
    }
    c.dedup();
    Ok(c)
}

fn prix_reponse(prix: &Option<String>, formule: &Option<String>, quoi: &str) -> Resultat<PrixReponse> {
    Ok(match (texte(formule), euros_opt(prix, quoi)?) {
        (Some(f), _) => PrixReponse { mode: ModePrixReponse::Formule, prix: None, formule: Some(f) },
        (None, Some(p)) => PrixReponse { mode: ModePrixReponse::Fixe, prix: Some(p), formule: None },
        (None, None) => PrixReponse::default(),
    })
}

/// Importe le fichier dans la transaction : refusé avant toute écriture s'il y a des conflits.
pub fn importer_dans(tx: &Transaction<'_>, f: &FichierModele) -> Resultat<BilanImportModele> {
    let c = conflits(tx, f)?;
    if !c.is_empty() {
        return Err(refus(format!("Rien n'a été importé : {}.", c.join(" ; "))));
    }
    let mut bilan = BilanImportModele::default();
    let catalogue = catalogue_propre(tx)?;

    // Familles et articles simples : repris par code, sinon créés.
    for x in &f.familles {
        if famille_par_code(tx, &x.code)?.is_some() {
            continue;
        }
        let taux_tva_id = match &x.tva {
            Some(t) => taux_tva(tx, t)?,
            None => None,
        };
        let parent_id = match &x.parent {
            Some(p) => famille_par_code(tx, p)?,
            None => None,
        };
        familles::enregistrer(tx, FamilleArticle { code: Some(x.code.clone()), parent_id, nom: x.nom.clone(), taux_tva_id, actif: true, ..Default::default() })
            .map_err(dans(format!("Famille « {} »", x.nom)))?;
        bilan.crees.push(format!("famille « {} »", x.nom));
    }
    // Propriétés des articles : reprises par code, sinon créées avec leurs valeurs.
    for p in &f.proprietes {
        if propriete_par_code(tx, &p.code)?.is_some() {
            bilan.repris.push(format!("propriété « {} »", p.code));
            continue;
        }
        let unite_id = match &p.unite {
            Some(u) => unite(tx, u)?,
            None => None,
        };
        proprietes::enregistrer_dans(
            tx,
            Propriete {
                code: Some(p.code.clone()),
                nom: p.nom.clone(),
                groupe: p.groupe.clone(),
                type_donnee: TypeDonnee::parse(&p.type_donnee).unwrap_or_default(),
                unite_id,
                valeurs: p.valeurs.iter().map(|v| ValeurPropriete { code: Some(v.code.clone()), libelle: v.libelle.clone(), ..Default::default() }).collect(),
                ..Default::default()
            },
        )
        .map_err(dans(format!("Propriété « {} »", p.code)))?;
        bilan.crees.push(format!("propriété « {} »", p.code));
    }
    let famille_id = |code: &Option<String>| -> Resultat<Option<i64>> {
        match code {
            Some(c) => Ok(famille_par_code(tx, c)?),
            None => Ok(None),
        }
    };
    for a in &f.articles {
        if article_par_code(tx, &a.code)?.is_some() {
            bilan.repris.push(format!("article « {} »", a.code));
            continue;
        }
        let quoi = format!("Article « {} »", a.code);
        let taux_tva_id = match &a.tva {
            Some(t) => taux_tva(tx, t)?,
            None => None,
        };
        repo::creer_dans(
            tx,
            SaisieArticle {
                code: Some(a.code.clone()),
                designation: Some(a.designation.clone()),
                description: texte(&a.description),
                nature: a.nature,
                famille_id: famille_id(&a.famille)?,
                unite_id: unite(tx, &a.unite)?,
                taux_tva_id,
                prix_achat: euros_opt(&a.prix_achat, &quoi)?,
                mode_prix: Some(ModePrix::Fixe),
                prix_vente: euros_opt(&a.prix_vente, &quoi)?,
                proprietes: valeurs_proprietes(tx, &a.proprietes)?,
                ..Default::default()
            },
        )
        .map_err(dans(quoi))?;
        bilan.crees.push(format!("article « {} »", a.code));
        bilan.articles_crees += 1;
    }

    // Variables : créées telles quelles ; leurs formules sont vérifiées à la fin.
    let mut variables_creees: Vec<&VariableFichier> = Vec::new();
    for v in &f.variables {
        if variable_par_code(tx, &v.code)?.is_some() {
            bilan.repris.push(format!("variable « {} »", v.code));
            continue;
        }
        controles::code_valide(&v.code, "code").map_err(dans(format!("Variable « {} »", v.code)))?;
        if !["nombre", "texte", "booleen", "date"].contains(&v.type_donnee.as_str()) {
            return Err(refus(format!("Rien n'a été importé. Variable « {} » : type « {} » inconnu.", v.code, v.type_donnee)));
        }
        let unite_id = match &v.unite {
            Some(u) => unite(tx, u)?,
            None => None,
        };
        tx.execute(
            "INSERT INTO variables (catalogue_id, code, type, unite_id, valeur_defaut, expression, description) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![catalogue, v.code, v.type_donnee, unite_id, texte(&v.defaut), texte(&v.expression), texte(&v.description)],
        )?;
        variables_creees.push(v);
        bilan.crees.push(format!("variable « {} »", v.code));
    }

    // Questions : les formules peuvent nommer celles du fichier pas encore créées.
    let en_plus: HashMap<String, QuestionDico> = f
        .questions
        .iter()
        .map(|q| {
            let (genre, choix_unique) = type_question(&q.type_question);
            (q.code.clone(), QuestionDico { genre, choix_unique, reponses: q.reponses.iter().map(|r| r.code.clone()).collect() })
        })
        .collect();
    let mut questions_ids: HashMap<String, i64> = HashMap::new();
    for q in &f.questions {
        if let Some((id, ..)) = question_par_code(tx, &q.code)? {
            questions_ids.insert(q.code.clone(), id);
            bilan.repris.push(format!("question « {} »", q.code));
            continue;
        }
        let quoi = format!("Question « {} »", q.code);
        let mut reponses = Vec::new();
        for r in &q.reponses {
            let quoi_r = format!("{quoi}, réponse « {} »", r.code);
            let media_id = match &r.image {
                None => None,
                Some(img) => {
                    let octets = base64::engine::general_purpose::STANDARD
                        .decode(img.base64.trim())
                        .map_err(|_| refus(format!("Rien n'a été importé. {quoi_r} : image illisible.")))?;
                    let fichier = medias::depuis_octets(&img.nom, octets).map_err(dans(quoi_r.clone()))?;
                    if fichier.type_media != "image" {
                        return Err(refus(format!("Rien n'a été importé. {quoi_r} : « {} » n'est pas une image.", img.nom)));
                    }
                    Some(medias::stocker(tx, &fichier)?)
                }
            };
            let dessin: HashMap<String, String> =
                r.variables.iter().filter(|(c, _)| DESSIN_PAR_CHAMPS.contains(&c.as_str())).map(|(c, v)| (c.clone(), v.clone())).collect();
            let mut variables = Vec::new();
            for (code, valeur) in r.variables.iter().filter(|(c, _)| !DESSIN_PAR_CHAMPS.contains(&c.as_str())) {
                let (variable_id, _) = variable_par_code(tx, code)?.ok_or_else(|| refus(format!("Rien n'a été importé. {quoi_r} : variable « {code} » absente.")))?;
                variables.push(VariableReponse { variable_id, valeur: valeur.clone(), code: String::new() });
            }
            reponses.push(SaisieReponse {
                id: None,
                code: Some(r.code.clone()),
                libelle: r.libelle.clone(),
                description: r.description.clone(),
                par_defaut: r.par_defaut,
                disponible_si: r.disponible_si.clone(),
                article_id: match &r.article {
                    Some(a) => article_par_code(tx, a)?,
                    None => None,
                },
                delai: r.delai,
                media_id,
                prix: if r.prix_article {
                    PrixReponse { mode: ModePrixReponse::Article, prix: None, formule: None }
                } else {
                    prix_reponse(&r.prix, &r.formule, &quoi_r)?
                },
                dessin: dessin_depuis(&dessin),
                variables,
                quantite: r.quantite.clone(),
                articles_regles: 0,
            });
        }
        let saisie = SaisieQuestion {
            id: None,
            code: Some(q.code.clone()),
            type_question: q.type_question.clone(),
            libelle: q.libelle.clone(),
            aide: q.aide.clone(),
            exemple: q.exemple.clone(),
            obligatoire: q.obligatoire,
            obligatoire_si: q.obligatoire_si.clone(),
            visible_si: q.visible_si.clone(),
            validation: q.validation.clone(),
            choix_min: q.choix_min,
            choix_max: q.choix_max,
            unite_id: match &q.unite {
                Some(u) => unite(tx, u)?,
                None => None,
            },
            valeur_min: q.min,
            valeur_max: q.max,
            pas: q.pas,
            valeur_defaut: q.defaut.clone(),
            imprimer_devis: q.imprimer,
            libelle_devis: q.libelle_devis.clone(),
            reponses_si: q.reponses_si.clone(),
            famille_id: match &q.famille {
                Some(fam) => famille_par_code(tx, fam)?,
                None => None,
            },
            reponses,
        };
        let (id, _) = questions::enregistrer_dans_avec(tx, &saisie, &en_plus).map_err(dans(quoi))?;
        questions_ids.insert(q.code.clone(), id);
        bilan.crees.push(format!("question « {} »", q.code));
        bilan.questions_creees += 1;
    }

    // Modèles : les sous-produits déjà là sont repris ; le modèle partagé est créé.
    let mut modeles_ids: HashMap<String, i64> = HashMap::new();
    let mut regles_prises: HashSet<String> = HashSet::new();
    for m in &f.modeles {
        if m.code != f.modele {
            if let Some(id) = modele_par_code(tx, &m.code)? {
                modeles_ids.insert(m.code.clone(), id);
                bilan.repris.push(format!("modèle « {} »", m.code));
                continue;
            }
        }
        let quoi = format!("Modèle « {} »", m.code);
        let mut elements: Vec<(i64, u8, Element)> = Vec::new();
        for e in &m.etapes {
            elements.push((
                e.ordre,
                0,
                Element::Etape(SaisieEtape {
                    id: None,
                    code: Some(e.code.clone()),
                    libelle: e.libelle.clone(),
                    description: e.description.clone(),
                    facultative: e.facultative,
                    questions: e.questions.iter().filter_map(|q| questions_ids.get(q).copied()).collect(),
                }),
            ));
        }
        for s in &m.sous_produits {
            elements.push((
                s.ordre,
                1,
                Element::SousProduit(SaisieSousProduit {
                    id: None,
                    code: s.code.clone(),
                    libelle: s.libelle.clone(),
                    modele_enfant_id: modeles_ids.get(&s.modele).copied(),
                    article_id: match &s.article {
                        Some(a) => article_par_code(tx, a)?,
                        None => None,
                    },
                    nombre_min: s.min,
                    nombre_max: s.max,
                    expression_nombre: s.nombre.clone(),
                }),
            ));
        }
        elements.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut regles = Vec::new();
        for r in &m.regles {
            let nom = nom_libre(tx, &r.nom, &mut regles_prises)?;
            if nom != r.nom.trim() {
                bilan.renommes.push(format!("règle « {} » → « {nom} »", r.nom.trim()));
            }
            regles.push(SaisieRegle {
                id: None,
                nom,
                action: r.action.clone(),
                condition: r.condition.clone(),
                cible: r.cible.clone(),
                expression: r.expression.clone(),
                message: r.message.clone(),
                actif: r.actif,
            });
        }
        let saisie = SaisieModele {
            id: None,
            code: Some(m.code.clone()),
            nom: m.nom.clone(),
            texte_devis: m.texte_devis.clone(),
            dessin: m.dessin.clone(),
            actif: m.actif,
            elements: elements.into_iter().map(|(_, _, e)| e).collect(),
            regles,
        };
        let id = modeles::enregistrer_dans(tx, &saisie).map_err(dans(quoi))?;
        modeles_ids.insert(m.code.clone(), id);
        bilan.crees.push(format!("modèle « {} »", m.code));
        bilan.modeles_crees += 1;
    }

    // Produits : l'article, son tableau de prix et son coût, ses réglages.
    for p in &f.produits {
        let quoi = format!("Article « {} »", p.code);
        let modele = modeles_ids[&p.modele];
        let taux_tva_id = match &p.tva {
            Some(t) => taux_tva(tx, t)?,
            None => None,
        };
        let id = repo::creer_dans(
            tx,
            SaisieArticle {
                code: Some(p.code.clone()),
                modele_configuration_id: Some(modele),
                designation: Some(p.designation.clone()),
                description: texte(&p.description),
                nature: p.nature,
                famille_id: famille_id(&p.famille)?,
                unite_id: unite(tx, &p.unite)?,
                taux_tva_id,
                prix_achat: euros_opt(&p.prix_achat, &quoi)?,
                mode_prix: Some(ModePrix::Fixe),
                prix_vente: euros_opt(&p.prix_vente, &quoi)?,
                proprietes: valeurs_proprietes(tx, &p.proprietes)?,
                ..Default::default()
            },
        )
        .map_err(dans(quoi.clone()))?;
        if let Some(d) = p.delai_jours {
            tx.execute("UPDATE articles SET delai_jours = ?1 WHERE id = ?2", [d.max(0), id])?;
        }
        if p.grille.is_some() || texte(&p.formule_cout).is_some() {
            let mut g = GrilleDimensions { formule_cout: texte(&p.formule_cout), ..Default::default() };
            if let Some(x) = &p.grille {
                g.question_largeur = x.question_largeur.clone();
                g.question_hauteur = x.question_hauteur.clone();
                g.largeurs = x.largeurs.clone();
                g.hauteurs = x.hauteurs.clone();
                g.prix = x
                    .prix
                    .iter()
                    .map(|ligne| ligne.iter().map(|c| euros_opt(c, &quoi)).collect::<Resultat<Vec<_>>>())
                    .collect::<Resultat<Vec<_>>>()?;
            }
            grille::enregistrer_dans(tx, id, &g).map_err(dans(format!("{quoi}, tableau de prix")))?;
        }
        if !p.reglages.est_vide() {
            let r = reglages_depuis(tx, &p.reglages, &questions_ids, &quoi)?;
            reglages::enregistrer_dans(tx, id, &r).map_err(dans(format!("{quoi}, réglages")))?;
        }
        bilan.crees.push(format!("article « {} »", p.code));
        bilan.articles_crees += 1;
        bilan.produit_ids.push(id);
        bilan.produits.push(p.designation.clone());
    }

    // Formules des variables créées : vérifiées maintenant que tout est là.
    let dico = controles::dictionnaire_large(tx)?;
    for v in variables_creees {
        let genre = controles::formule(&dico, &v.expression, Usage::Valeur, "expression").map_err(dans(format!("Variable « {} »", v.code)))?;
        if genre.is_some_and(|g| g != TypeExpr::Inconnu && g != type_donnee(&v.type_donnee)) {
            return Err(refus(format!("Rien n'a été importé. Variable « {} » : la formule ne donne pas une valeur de type « {} ».", v.code, v.type_donnee)));
        }
    }
    bilan.modele_id = modeles_ids[&f.modele];
    bilan.modele = f.modeles.iter().find(|m| m.code == f.modele).map(|m| m.nom.clone()).unwrap_or_default();
    Ok(bilan)
}

/// Réglages d'un produit du fichier, en identifiants : chaque question réglée avec toutes ses
/// réponses (celles du fichier portent leurs réglages).
fn reglages_depuis(tx: &Transaction<'_>, r: &ReglagesFichier, questions_ids: &HashMap<String, i64>, quoi: &str) -> Resultat<ReglagesArticle> {
    let mut codes: Vec<&str> = Vec::new();
    for c in r.questions.iter().map(|x| x.question.as_str()).chain(r.reponses.iter().map(|x| x.question.as_str())) {
        if !codes.contains(&c) {
            codes.push(c);
        }
    }
    let mut questions = Vec::new();
    for code in codes {
        let question_id = questions_ids[code];
        let q = r.questions.iter().find(|x| x.question == code);
        let toutes: Vec<(i64, String)> = tx
            .prepare("SELECT id, code FROM questions_reponses WHERE question_id = ?1 ORDER BY ordre, id")?
            .query_map([question_id], |x| Ok((x.get(0)?, x.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut reponses = Vec::new();
        for (reponse_id, rcode) in toutes {
            let e = r.reponses.iter().find(|x| x.question == code && x.reponse.eq_ignore_ascii_case(&rcode));
            reponses.push(ReglageReponse {
                reponse_id,
                proposee: e.is_some_and(|e| e.proposee || e.serie),
                de_serie: e.is_some_and(|e| e.serie),
                prix: match e {
                    Some(e) => prix_reponse(&e.prix, &e.formule, quoi)?,
                    None => PrixReponse::default(),
                },
                ..Default::default()
            });
        }
        questions.push(ReglageQuestion {
            question_id,
            min: q.and_then(|q| q.min),
            max: q.and_then(|q| q.max),
            defaut: q.and_then(|q| q.defaut.clone()),
            liste: q.is_some_and(|q| q.liste),
            reponses,
            ..Default::default()
        });
    }
    let mut variables = Vec::new();
    for (code, valeur) in &r.variables {
        let (variable_id, _) = variable_par_code(tx, code)?.ok_or_else(|| refus(format!("Rien n'a été importé. {quoi} : variable « {code} » absente.")))?;
        variables.push(ValeurVariable { variable_id, valeur: Some(valeur.clone()), ..Default::default() });
    }
    Ok(ReglagesArticle { questions, variables, ..Default::default() })
}

// --- Export ---------------------------------------------------------------------------------

/// Mots d'un texte qui peuvent être des codes (questions, variables).
fn mots(t: &str) -> impl Iterator<Item = &str> {
    t.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|m| !m.is_empty())
}

/// Modèles de l'arbre, sous-produits d'abord.
fn arbre(conn: &Connection, modele: i64, liste: &mut Vec<i64>, en_cours: &mut HashSet<i64>) -> Resultat<()> {
    if liste.contains(&modele) || !en_cours.insert(modele) {
        return Ok(());
    }
    let enfants: Vec<i64> = conn
        .prepare("SELECT modele_enfant_id FROM modeles_sous_produits WHERE modele_id = ?1 AND modele_enfant_id IS NOT NULL ORDER BY ordre, id")?
        .query_map([modele], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for e in enfants {
        arbre(conn, e, liste, en_cours)?;
    }
    liste.push(modele);
    Ok(())
}

fn code_article(conn: &Connection, id: i64) -> Resultat<String> {
    Ok(conn.query_row("SELECT code FROM articles WHERE id = ?1", [id], |r| r.get(0))?)
}

/// Valeurs des propriétés d'un article, écrites comme dans le formulaire (nombre au point,
/// true / false, code d'une valeur de liste).
fn proprietes_article(conn: &Connection, id: i64) -> Resultat<BTreeMap<String, String>> {
    let lignes: Vec<(String, TypeDonnee, Option<String>, Option<f64>, Option<String>)> = conn
        .prepare(
            "SELECT p.code, p.type_donnee, ap.valeur_texte, ap.valeur_nombre, v.code
               FROM articles_proprietes ap JOIN proprietes p ON p.id = ap.propriete_id
               LEFT JOIN proprietes_valeurs v ON v.id = ap.propriete_valeur_id
              WHERE ap.article_id = ?1",
        )?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(lignes
        .into_iter()
        .filter_map(|(code, genre, texte, nombre, valeur)| proprietes::canonique(genre, texte.as_deref(), nombre, valeur.as_deref()).map(|v| (code, v)))
        .collect())
}

/// Article tel qu'écrit dans le fichier, avec le code de sa famille.
fn article_fichier(conn: &Connection, id: i64) -> Resultat<(ArticleFichier, Option<i64>)> {
    let (mut a, famille) = conn.query_row(
        "SELECT a.code, a.designation, a.description, a.nature, u.code, t.taux, f.code, a.prix_achat, a.prix_vente, a.famille_id
           FROM articles a JOIN unites u ON u.id = a.unite_id LEFT JOIN taux_tva t ON t.id = a.taux_tva_id
           LEFT JOIN familles_articles f ON f.id = a.famille_id WHERE a.id = ?1",
        [id],
        |r| {
            let nature: String = r.get(3)?;
            Ok((
                ArticleFichier {
                    code: r.get(0)?,
                    designation: r.get(1)?,
                    description: r.get(2)?,
                    nature: serde_json::from_value(serde_json::Value::String(nature)).unwrap_or_default(),
                    unite: r.get(4)?,
                    tva: r.get::<_, Option<i64>>(5)?.map(taux_texte),
                    famille: r.get(6)?,
                    prix_achat: r.get::<_, Option<i64>>(7)?.map(euros_texte),
                    prix_vente: r.get::<_, Option<i64>>(8)?.map(euros_texte),
                    proprietes: BTreeMap::new(),
                },
                r.get::<_, Option<i64>>(9)?,
            ))
        },
    )?;
    a.proprietes = proprietes_article(conn, id)?;
    Ok((a, famille))
}

/// Le modèle, ses sous-produits, ses questions, les variables et articles nommés, les
/// articles qui l'utilisent.
pub fn exporter(conn: &Connection, modele_id: i64) -> Resultat<FichierModele> {
    let racine = modeles::lire(conn, modele_id)?;
    let mut ids = Vec::new();
    arbre(conn, modele_id, &mut ids, &mut HashSet::new())?;

    let mut codes_questions: HashMap<i64, String> = HashMap::new();
    let mut ordre_questions: Vec<i64> = Vec::new();
    let mut articles: BTreeSet<i64> = BTreeSet::new();
    let mut codes_articles: Vec<String> = Vec::new();
    let mut textes: Vec<String> = Vec::new();
    let mut codes_modeles: HashMap<i64, String> = HashMap::new();
    let mut modeles_fichier = Vec::new();
    for id in &ids {
        let fiche: ModeleDetail = if *id == modele_id { racine.clone() } else { modeles::lire(conn, *id)? };
        let m = fiche.modele;
        let code = m.code.clone().unwrap_or_default();
        codes_modeles.insert(*id, code.clone());
        let mut etapes = Vec::new();
        let mut sous_produits = Vec::new();
        for (i, e) in m.elements.iter().enumerate() {
            let ordre = (i as i64 + 1) * 10;
            match e {
                Element::Etape(et) => {
                    let mut qs = Vec::new();
                    for q in &et.questions {
                        let c = match codes_questions.get(q) {
                            Some(c) => c.clone(),
                            None => {
                                let c: String = conn.query_row("SELECT code FROM questions WHERE id = ?1", [q], |r| r.get(0))?;
                                codes_questions.insert(*q, c.clone());
                                ordre_questions.push(*q);
                                c
                            }
                        };
                        qs.push(c);
                    }
                    etapes.push(EtapeFichier {
                        code: et.code.clone().unwrap_or_default(),
                        libelle: et.libelle.clone(),
                        description: et.description.clone(),
                        ordre,
                        facultative: et.facultative,
                        questions: qs,
                    });
                }
                Element::SousProduit(sp) => {
                    textes.extend(sp.expression_nombre.clone());
                    articles.extend(sp.article_id);
                    sous_produits.push(SousProduitFichier {
                        code: sp.code.clone(),
                        libelle: sp.libelle.clone(),
                        modele: sp.modele_enfant_id.and_then(|x| codes_modeles.get(&x).cloned()).unwrap_or_default(),
                        article: sp.article_id.map(|a| code_article(conn, a)).transpose()?,
                        min: sp.nombre_min,
                        max: sp.nombre_max,
                        nombre: sp.expression_nombre.clone(),
                        ordre,
                    });
                }
            }
        }
        textes.extend(m.texte_devis.clone());
        let mut regles = Vec::new();
        for r in &m.regles {
            textes.extend(r.condition.clone());
            textes.extend(r.expression.clone());
            textes.extend(r.message.clone());
            if ["ajouter_article", "retirer_article"].contains(&r.action.as_str()) {
                codes_articles.extend(texte(&r.cible));
            }
            regles.push(RegleFichier {
                nom: r.nom.clone(),
                action: r.action.clone(),
                condition: r.condition.clone(),
                cible: r.cible.clone(),
                expression: r.expression.clone(),
                message: r.message.clone(),
                actif: r.actif,
            });
        }
        modeles_fichier.push(ModeleFichier { code, nom: m.nom, dessin: m.dessin, texte_devis: m.texte_devis, actif: m.actif, etapes, sous_produits, regles });
    }

    // Questions et réponses (images en base64).
    let mut variables_nommees: BTreeSet<String> = BTreeSet::new();
    let mut questions_fichier = Vec::new();
    let mut familles_ids: BTreeSet<i64> = BTreeSet::new();
    for id in &ordre_questions {
        let q = questions::lire(conn, *id)?.question;
        textes.extend(q.reponses_si.clone());
        familles_ids.extend(q.famille_id);
        textes.extend(q.visible_si.clone());
        textes.extend(q.obligatoire_si.clone());
        textes.extend(q.validation.clone());
        let mut reponses = Vec::new();
        for r in &q.reponses {
            textes.extend(r.disponible_si.clone());
            textes.extend(r.prix.formule.clone());
            textes.extend(r.quantite.clone());
            articles.extend(r.article_id);
            let mut variables: BTreeMap<String, String> = valeurs_dessin(&r.dessin).into_iter().map(|(c, v)| (c.to_string(), v)).collect();
            for v in &r.variables {
                variables.insert(v.code.clone(), v.valeur.clone());
            }
            variables_nommees.extend(variables.keys().cloned());
            let image = match r.media_id {
                None => None,
                Some(m) => medias::contenu(conn, m)?
                    .map(|(octets, _, nom)| ImageFichier { nom, base64: base64::engine::general_purpose::STANDARD.encode(octets) }),
            };
            reponses.push(ReponseFichier {
                code: r.code.clone().unwrap_or_default(),
                libelle: r.libelle.clone(),
                description: r.description.clone(),
                par_defaut: r.par_defaut,
                disponible_si: r.disponible_si.clone(),
                article: r.article_id.map(|a| code_article(conn, a)).transpose()?,
                prix: (r.prix.mode == ModePrixReponse::Fixe).then(|| r.prix.prix.map(euros_texte)).flatten(),
                formule: (r.prix.mode == ModePrixReponse::Formule).then(|| r.prix.formule.clone()).flatten(),
                prix_article: r.prix.mode == ModePrixReponse::Article,
                quantite: r.quantite.clone(),
                delai: r.delai,
                variables,
                image,
            });
        }
        let unite: Option<String> = match q.unite_id {
            Some(u) => conn.query_row("SELECT code FROM unites WHERE id = ?1", [u], |r| r.get(0)).optional()?,
            None => None,
        };
        questions_fichier.push(QuestionFichier {
            code: q.code.clone().unwrap_or_default(),
            type_question: q.type_question,
            libelle: q.libelle,
            aide: q.aide,
            exemple: q.exemple,
            obligatoire: q.obligatoire,
            obligatoire_si: q.obligatoire_si,
            visible_si: q.visible_si,
            validation: q.validation,
            choix_min: q.choix_min,
            choix_max: q.choix_max,
            unite,
            min: q.valeur_min,
            max: q.valeur_max,
            pas: q.pas,
            defaut: q.valeur_defaut,
            imprimer: q.imprimer_devis,
            libelle_devis: q.libelle_devis,
            reponses_si: q.reponses_si,
            famille: match q.famille_id {
                Some(f) => conn.query_row("SELECT code FROM familles_articles WHERE id = ?1", [f], |r| r.get(0)).optional()?,
                None => None,
            },
            reponses,
        });
    }

    // Produits : tableau de prix, coût et réglages.
    let produits_ids: Vec<i64> = conn
        .prepare("SELECT id FROM articles WHERE modele_configuration_id = ?1 ORDER BY code COLLATE NOCASE")?
        .query_map([modele_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut produits = Vec::new();
    for id in &produits_ids {
        let (a, famille) = article_fichier(conn, *id)?;
        familles_ids.extend(famille);
        let delai_jours: Option<i64> = conn.query_row("SELECT delai_jours FROM articles WHERE id = ?1", [id], |r| r.get(0))?;
        let etat = grille::lire(conn, *id)?;
        textes.extend(etat.grille.formule_cout.clone());
        let grille = etat.existe.then(|| GrilleFichier {
            question_largeur: etat.grille.question_largeur.clone(),
            question_hauteur: etat.grille.question_hauteur.clone(),
            largeurs: etat.grille.largeurs.clone(),
            hauteurs: etat.grille.hauteurs.clone(),
            prix: etat.grille.prix.iter().map(|l| l.iter().map(|p| p.map(euros_texte)).collect()).collect(),
        });
        let lus = reglages::lire(conn, *id)?;
        let mut r = ReglagesFichier::default();
        for q in &lus.questions {
            if q.min.is_some() || q.max.is_some() || texte(&q.defaut).is_some() || q.liste {
                r.questions.push(ReglageQuestionFichier { question: q.code.clone(), min: q.min, max: q.max, defaut: texte(&q.defaut), liste: q.liste });
            }
            for x in &q.reponses {
                let propre = x.prix.mode != ModePrixReponse::Aucun;
                if x.de_serie || propre || (q.liste && x.proposee) {
                    textes.extend(x.prix.formule.clone());
                    r.reponses.push(ReglageReponseFichier {
                        question: q.code.clone(),
                        reponse: x.code.clone(),
                        serie: x.de_serie,
                        proposee: q.liste && x.proposee,
                        prix: (x.prix.mode == ModePrixReponse::Fixe).then(|| x.prix.prix.map(euros_texte)).flatten(),
                        formule: (x.prix.mode == ModePrixReponse::Formule).then(|| x.prix.formule.clone()).flatten(),
                    });
                }
            }
        }
        for v in &lus.variables {
            if let Some(val) = texte(&v.valeur) {
                variables_nommees.insert(v.code.clone());
                r.variables.insert(v.code.clone(), val);
            }
        }
        produits.push(ProduitFichier {
            code: a.code,
            designation: a.designation,
            description: a.description,
            nature: a.nature,
            unite: a.unite,
            tva: a.tva,
            famille: a.famille,
            delai_jours,
            modele: codes_modeles[&modele_id].clone(),
            prix_vente: a.prix_vente,
            prix_achat: a.prix_achat,
            grille,
            formule_cout: etat.grille.formule_cout,
            reglages: r,
            proprietes: a.proprietes,
        });
    }

    // Variables : celles des réponses et des réglages, celles que les formules nomment, et les
    // variables calculées du dessin qui lisent une question du modèle ; avec celles qu'elles lisent.
    let catalogue: Vec<VariableFichier> = conn
        .prepare(
            "SELECT v.code, v.type, u.code, v.valeur_defaut, v.expression, v.description FROM variables v LEFT JOIN unites u ON u.id = v.unite_id
              WHERE v.catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre') ORDER BY v.code",
        )?
        .query_map([], |r| {
            Ok(VariableFichier {
                code: r.get(0)?,
                type_donnee: r.get(1)?,
                unite: r.get(2)?,
                defaut: r.get(3)?,
                expression: r.get(4)?,
                description: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let codes_q: HashSet<&str> = codes_questions.values().map(String::as_str).collect();
    for v in &catalogue {
        if v.code.starts_with("dessin_") && v.expression.as_deref().is_some_and(|e| mots(e).any(|m| codes_q.contains(m))) {
            variables_nommees.insert(v.code.clone());
        }
    }
    for t in &textes {
        for m in mots(t) {
            if catalogue.iter().any(|v| v.code == m) {
                variables_nommees.insert(m.to_string());
            }
        }
    }
    loop {
        let lues: Vec<String> = catalogue
            .iter()
            .filter(|v| variables_nommees.contains(&v.code))
            .flat_map(|v| v.expression.as_deref().map(mots).into_iter().flatten())
            .filter(|m| catalogue.iter().any(|x| x.code == *m) && !variables_nommees.contains(*m))
            .map(String::from)
            .collect();
        if lues.is_empty() {
            break;
        }
        variables_nommees.extend(lues);
    }
    let variables: Vec<VariableFichier> = catalogue.into_iter().filter(|v| variables_nommees.contains(&v.code)).collect();

    // Articles nommés (hors produits du modèle) et familles.
    for c in &codes_articles {
        articles.extend(article_par_code(conn, c)?);
    }
    let mut articles_fichier = Vec::new();
    for id in articles.iter().filter(|a| !produits_ids.contains(a)) {
        let (a, famille) = article_fichier(conn, *id)?;
        familles_ids.extend(famille);
        articles_fichier.push(a);
    }
    articles_fichier.sort_by(|a, b| a.code.cmp(&b.code));
    // Familles et leurs parentes, les parentes d'abord.
    let mut familles_fichier: Vec<FamilleFichier> = Vec::new();
    fn ajouter_famille(conn: &Connection, id: i64, liste: &mut Vec<FamilleFichier>, vues: &mut HashSet<i64>) -> Resultat<()> {
        if !vues.insert(id) {
            return Ok(());
        }
        let (code, nom, taux, parent): (String, String, Option<i64>, Option<i64>) = conn.query_row(
            "SELECT f.code, f.nom, t.taux, f.parent_id FROM familles_articles f LEFT JOIN taux_tva t ON t.id = f.taux_tva_id WHERE f.id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        let code_parent = match parent {
            Some(p) => {
                ajouter_famille(conn, p, liste, vues)?;
                conn.query_row("SELECT code FROM familles_articles WHERE id = ?1", [p], |r| r.get(0)).optional()?
            }
            None => None,
        };
        liste.push(FamilleFichier { code, nom, parent: code_parent, tva: taux.map(taux_texte) });
        Ok(())
    }
    let mut vues = HashSet::new();
    for id in familles_ids {
        ajouter_famille(conn, id, &mut familles_fichier, &mut vues)?;
    }

    // Propriétés que les articles du fichier renseignent.
    let codes_proprietes: BTreeSet<&String> = articles_fichier.iter().flat_map(|a| a.proprietes.keys()).chain(produits.iter().flat_map(|p| p.proprietes.keys())).collect();
    let proprietes_fichier: Vec<ProprieteFichier> = proprietes::lister(conn)?
        .into_iter()
        .filter(|p| p.code.as_ref().is_some_and(|c| codes_proprietes.contains(c)))
        .map(|p| ProprieteFichier {
            code: p.code.unwrap_or_default(),
            nom: p.nom,
            type_donnee: p.type_donnee.as_str().to_string(),
            unite: p.unite,
            groupe: p.groupe,
            valeurs: p.valeurs.into_iter().map(|v| ValeurProprieteFichier { code: v.code.unwrap_or_default(), libelle: v.libelle }).collect(),
        })
        .collect();

    Ok(FichierModele {
        format: FORMAT.into(),
        version: VERSION,
        modele: codes_modeles[&modele_id].clone(),
        familles: familles_fichier,
        proprietes: proprietes_fichier,
        articles: articles_fichier,
        variables,
        questions: questions_fichier,
        modeles: modeles_fichier,
        produits,
    })
}

/// Écrit le modèle dans un fichier JSON lisible.
pub fn exporter_vers(conn: &Connection, modele_id: i64, chemin: &Path) -> Resultat<BilanExport> {
    let f = exporter(conn, modele_id)?;
    let json = serde_json::to_string_pretty(&f).map_err(|e| AppError::base(e.to_string()))?;
    std::fs::write(chemin, json).map_err(|e| refus(format!("Écriture impossible : {e}")))?;
    Ok(BilanExport {
        fichier: chemin.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        modeles: f.modeles.len(),
        questions: f.questions.len(),
        produits: f.produits.len(),
        images: f.questions.iter().flat_map(|q| &q.reponses).filter(|r| r.image.is_some()).count(),
    })
}

// --- Copie ----------------------------------------------------------------------------------

/// Copie un modèle : mêmes étapes, questions, sous-produits et règles (« (copie) ») ; aucun
/// article n'y est lié.
pub fn dupliquer(conn: &mut Connection, modele_id: i64) -> Resultat<ModeleDetail> {
    let mut s = modeles::lire(conn, modele_id)?.modele;
    let base = format!("{}_COPIE", s.code.clone().unwrap_or_default());
    let mut code = base.clone();
    let mut rang = 2;
    while modele_par_code(conn, &code)?.is_some() {
        code = format!("{base}_{rang}");
        rang += 1;
    }
    s.id = None;
    s.code = Some(code);
    s.nom = format!("{} (copie)", s.nom.trim());
    for e in &mut s.elements {
        match e {
            Element::Etape(et) => et.id = None,
            Element::SousProduit(sp) => sp.id = None,
        }
    }
    let mut pris = HashSet::new();
    for r in &mut s.regles {
        r.id = None;
        r.nom = nom_libre(conn, &format!("{} (copie)", r.nom.trim()), &mut pris)?;
    }
    let tx = conn.transaction()?;
    let id = modeles::enregistrer_dans(&tx, &s)?;
    tx.commit()?;
    modeles::lire(conn, id)
}
