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
use crate::tr;

/// Les fichiers exportés avant le renommage (`ancien_nom::ANCIEN_FORMAT_CONFIGURATEUR`) se lisent aussi.
pub const FORMAT: &str = "anvaya-configurateur";
/// 1 : étape C6b-2 ; 2 : étape G1 (propriétés, prix de l'article, quantités, familles,
/// « Réponses proposées si ») ; 3 : étape U3 (valeurs standard, lecture du tableau de prix,
/// règles « ajuster le prix ») et U5 (codes externes des réponses, gabarit du code). Toutes se
/// lisent.
pub const VERSION: i64 = 4;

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
    /// Calcul du prix de vente des articles de la famille (format 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode_prix: Option<ModePrix>,
    /// Coefficient sur le prix de revient (« 1.35 »).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coefficient: Option<String>,
}

/// Éco-contribution d'un article, par filière : un montant en euros par unité, ou une formule.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EcoFichier {
    pub filiere: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub montant: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formule: Option<String>,
}

/// Composant d'un ouvrage : l'article (dans le fichier ou déjà dans la base), sa quantité pour
/// une unité de l'ouvrage (« 2.5 »), sa perte (centièmes de %), sa formule et sa condition.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposantFichier {
    pub article: String,
    pub quantite: String,
    #[serde(default)]
    pub perte: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formule: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inclure_si: Option<String>,
    #[serde(default)]
    pub facultatif: bool,
    #[serde(default)]
    pub imprimer: bool,
}

/// Ligne d'un barème à grille : un prix (euros) ou une remise (centièmes de %), une formule,
/// et ses conditions.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneBaremeFichier {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remise: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formule: Option<String>,
    #[serde(default)]
    pub priorite: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<crate::catalogue::model::SaisieConditionGrille>,
}

/// Barème de vente d'un article (autre que son tableau de prix) : prix pour `prix_pour`
/// unités, remise, prix minimal, période, priorité, lignes de grille.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaremeFichier {
    pub nom: String,
    #[serde(rename = "type")]
    pub type_bareme: crate::catalogue::tarification::TypeBareme,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remise: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prix_pour: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prix_min: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debut: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fin: Option<String>,
    #[serde(default)]
    pub priorite: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lignes: Vec<LigneBaremeFichier>,
}

/// Comment un article se vend (format 4 ; audit : le partage le perdait) : mode de prix (vide :
/// celui de sa famille), coefficient, perte, éco-contributions, composition et barèmes de vente.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VenteFichier {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode_prix: Option<ModePrix>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coefficient: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perte: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub eco: Vec<EcoFichier>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub composants: Vec<ComposantFichier>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub baremes: Vec<BaremeFichier>,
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
    #[serde(flatten, default)]
    pub vente: VenteFichier,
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
    /// Code de la réponse dans un code de configuration (étape U5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_externe: Option<String>,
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
    /// Valeurs standard d'une question nombre (format 3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub valeurs_standard: Vec<f64>,
    #[serde(default, skip_serializing_if = "faux")]
    pub valeurs_exactes: bool,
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
    /// Gabarit du code de configuration et son impression (étape U5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gabarit_code: Option<String>,
    #[serde(default, skip_serializing_if = "faux")]
    pub imprimer_code: bool,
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
    /// Lecture du tableau (format 3) ; absente : cote supérieure.
    #[serde(default, skip_serializing_if = "lecture_par_defaut")]
    pub lecture: grille::Lecture,
    /// Réglages du barème du tableau (format 4 ; audit, ils se perdaient) : type, prix pour N
    /// unités, prix minimum, période.
    #[serde(default, rename = "type")]
    pub type_bareme: crate::catalogue::tarification::TypeBareme,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prix_pour: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prix_min: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debut: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fin: Option<String>,
}

fn lecture_par_defaut(l: &grille::Lecture) -> bool {
    *l == grille::Lecture::Superieure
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
    /// Valeurs standard et valeurs exactes propres à l'article (format 3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valeurs_standard: Option<Vec<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valeurs_exactes: Option<bool>,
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
    #[serde(flatten, default)]
    pub vente: VenteFichier,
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
    /// Ce qui diffère entre le fichier et ce qui a été repris de la base (prix, codes, formules) :
    /// le modèle importé suit la base (audit : rien ne le disait).
    pub differences: Vec<String>,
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

/// Le message d'une erreur, sans son préfixe technique.
fn message_erreur(e: AppError) -> String {
    match e {
        AppError::Validation { message, .. } | AppError::Doublon { message, .. } => message,
        autre => autre.to_string(),
    }
}

fn refus(message: impl Into<String>) -> AppError {
    AppError::validation("fichier", message)
}

/// Erreur d'un élément importé : rien n'est importé, l'élément est nommé.
fn dans(quoi: String) -> impl FnOnce(AppError) -> AppError {
    move |e| match e {
        AppError::Validation { message, .. } | AppError::Doublon { message, .. } => refus(tr!("Rien n'a été importé. {element} : {message}", element = quoi, message = message)),
        autre => autre,
    }
}

/// Montant en 1/10 000 € écrit en euros (« 420 », « 12.5 »).
fn euros_texte(v: i64) -> String {
    Decimal::new(v, 4).normalize().to_string()
}

fn euros(t: &str, quoi: &str) -> Resultat<i64> {
    vers_unites(t, 4).filter(|v| *v >= 0).ok_or_else(|| refus(tr!("Rien n'a été importé. {element} : prix « {prix} » illisible.", element = quoi, prix = t)))
}

fn euros_opt(t: &Option<String>, quoi: &str) -> Resultat<Option<i64>> {
    texte(t).map(|t| euros(&t, quoi)).transpose()
}

fn taux_texte(taux: i64) -> String {
    Decimal::new(taux, 2).normalize().to_string()
}

/// Millièmes (coefficient, quantité) écrits « 1.35 », relus.
fn milliemes_texte(v: i64) -> String {
    Decimal::new(v, 3).normalize().to_string()
}

fn milliemes(t: &str, quoi: &str) -> Resultat<i64> {
    vers_unites(t, 3).filter(|v| *v > 0).ok_or_else(|| refus(tr!("Rien n'a été importé. {element} : nombre « {nombre} » illisible.", element = quoi, nombre = t)))
}

/// Ce qui diffère entre une question reprise de la base et celle du fichier : réponses absentes,
/// prix, codes externes, quantités, bornes.
fn differences_question(conn: &Connection, id: i64, q: &QuestionFichier) -> Resultat<Vec<String>> {
    let ici = questions::lire(conn, id)?.question;
    let mut d = Vec::new();
    let prix_lisible = |prix: Option<i64>, formule: Option<String>, article: bool| match (prix, formule, article) {
        (_, _, true) => tr!(sens = "prix d'une réponse, comparé entre la base et le fichier"; "le prix de l'article"),
        (_, Some(f), _) => tr!(sens = "prix d'une réponse, comparé entre la base et le fichier"; "la formule {formule}", formule = f),
        (Some(p), None, _) => tr!("{montant} €", montant = euros_texte(p)),
        (None, None, _) => tr!(sens = "prix d'une réponse, comparé entre la base et le fichier"; "aucun prix"),
    };
    for rf in &q.reponses {
        let Some(r) = ici.reponses.iter().find(|r| r.code.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(&rf.code))) else {
            d.push(tr!("question « {question} » : la réponse « {reponse} » du fichier n'existe pas ici", question = q.code, reponse = rf.code));
            continue;
        };
        let (prix_ici, formule_ici, article_ici) = match r.prix.mode {
            ModePrixReponse::Fixe => (r.prix.prix, None, false),
            ModePrixReponse::Formule => (None, texte(&r.prix.formule), false),
            ModePrixReponse::Article => (None, None, true),
            ModePrixReponse::Aucun => (None, None, false),
        };
        let prix_fichier = rf.prix.as_deref().and_then(|t| vers_unites(t, 4));
        if prix_ici != prix_fichier || formule_ici != texte(&rf.formule) || article_ici != rf.prix_article {
            // Les deux prix : « le prix de l'article », « la formule … », « 12.5 € » ou « aucun prix ».
            d.push(tr!(
                "question « {question} », réponse « {reponse} » : {prix_ici} ici, {prix_fichier} dans le fichier",
                question = q.code,
                reponse = rf.code,
                prix_ici = prix_lisible(prix_ici, formule_ici, article_ici),
                prix_fichier = prix_lisible(prix_fichier, texte(&rf.formule), rf.prix_article)
            ));
        }
        if texte(&r.code_externe) != texte(&rf.code_externe) {
            d.push(tr!("question « {question} », réponse « {reponse} » : code externe différent", question = q.code, reponse = rf.code));
        }
        if texte(&r.quantite) != texte(&rf.quantite) {
            d.push(tr!("question « {question} », réponse « {reponse} » : quantité différente", question = q.code, reponse = rf.code));
        }
    }
    if ici.valeur_min != q.min || ici.valeur_max != q.max || texte(&ici.valeur_defaut) != texte(&q.defaut) {
        d.push(tr!("question « {question} » : bornes ou valeur par défaut différentes", question = q.code));
    }
    Ok(d)
}

/// Comment l'article se vend (voir `VenteFichier`), sans les barèmes `exclus` (son tableau de
/// prix et sa formule de coût, écrits à part) ; et les articles de sa composition.
fn vente_fichier(conn: &Connection, id: i64, exclus: &[i64]) -> Resultat<(VenteFichier, Vec<i64>)> {
    // Le mode tel que l'article le voit : « somme des composants » est rangé à part
    // (`prix_compose`, audit : il revenait « prix propre » à l'import).
    let (mode, coefficient, perte): (Option<String>, Option<i64>, i64) = conn.query_row(
        &format!("SELECT {}, coefficient, perte_defaut FROM articles WHERE id = ?1", crate::catalogue::mode_prix_sql("")),
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let mut v = VenteFichier {
        mode_prix: mode.and_then(|m| serde_json::from_value(serde_json::Value::String(m)).ok()),
        coefficient: coefficient.map(milliemes_texte),
        perte: (perte > 0).then_some(perte),
        ..Default::default()
    };
    v.eco = conn
        .prepare(
            "SELECT e.filiere, coalesce(e.montant, s.montant), e.expression_montant FROM articles_eco_contributions e
               LEFT JOIN eco_contributions s ON s.id = e.eco_contribution_id WHERE e.article_id = ?1 ORDER BY e.filiere",
        )?
        .query_map([id], |r| {
            let (montant, formule): (Option<i64>, Option<String>) = (r.get(1)?, r.get(2)?);
            Ok(EcoFichier { filiere: r.get(0)?, montant: if formule.is_some() { None } else { montant.map(euros_texte) }, formule })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut composants_ids = Vec::new();
    let composants: Vec<(ComposantFichier, i64)> = conn
        .prepare(
            "SELECT a.code, c.article_id, c.quantite, c.perte, c.expression_quantite, c.inclure_si, c.facultatif, c.imprimer_devis
               FROM articles_composants c JOIN articles a ON a.id = c.article_id WHERE c.ouvrage_id = ?1 ORDER BY c.ordre, c.id",
        )?
        .query_map([id], |r| {
            Ok((
                ComposantFichier {
                    article: r.get(0)?,
                    quantite: milliemes_texte(r.get(2)?),
                    perte: r.get(3)?,
                    formule: r.get(4)?,
                    inclure_si: r.get(5)?,
                    facultatif: r.get(6)?,
                    imprimer: r.get(7)?,
                },
                r.get(1)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    for (c, a) in composants {
        composants_ids.push(a);
        v.composants.push(c);
    }
    let baremes: Vec<(i64, String, String, Option<i64>, Option<i64>, i64, Option<i64>, Option<String>, Option<String>, i64, Option<i64>)> = conn
        .prepare(
            "SELECT b.id, b.nom, b.type, b.prix_base, b.remise, b.prix_pour, b.prix_min, b.debut, b.fin, b.priorite, b.grille_id
               FROM articles_baremes ab JOIN baremes b ON b.id = ab.bareme_id WHERE ab.article_id = ?1 AND b.sorte = 'vente' ORDER BY b.id",
        )?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (b, nom, genre, prix, remise, pour, prix_min, debut, fin, priorite, grille) in baremes {
        if exclus.contains(&b) {
            continue;
        }
        let mut lignes = Vec::new();
        if let Some(g) = grille {
            let lues: Vec<(i64, Option<i64>, Option<i64>, Option<String>, i64)> = conn
                .prepare("SELECT id, prix_base, remise, formule, priorite FROM grilles_prix_lignes WHERE grille_id = ?1 ORDER BY id")?
                .query_map([g], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for (ligne, prix, remise, formule, priorite) in lues {
                let conditions = conn
                    .prepare("SELECT operande, operateur, valeur, valeur_max FROM grilles_prix_conditions WHERE ligne_id = ?1 ORDER BY id")?
                    .query_map([ligne], |r| {
                        Ok(crate::catalogue::model::SaisieConditionGrille { operande: r.get(0)?, operateur: r.get(1)?, valeur: r.get(2)?, valeur_max: r.get(3)? })
                    })?
                    .collect::<rusqlite::Result<_>>()?;
                lignes.push(LigneBaremeFichier { prix: prix.map(euros_texte), remise, formule, priorite, conditions });
            }
        }
        v.baremes.push(BaremeFichier {
            nom,
            type_bareme: serde_json::from_value(serde_json::Value::String(genre)).unwrap_or_default(),
            prix: prix.map(euros_texte),
            remise,
            prix_pour: (pour != 1000).then_some(pour),
            prix_min: prix_min.map(euros_texte),
            debut,
            fin,
            priorite,
            lignes,
        });
    }
    Ok((v, composants_ids))
}

/// Écrit ce que `vente_fichier` a lu sur l'article créé (les articles de sa composition existent
/// déjà : la composition s'écrit après tous les articles).
fn ecrire_vente(tx: &Transaction<'_>, id: i64, v: &VenteFichier, quoi: &str, format4: bool) -> Resultat<()> {
    let coefficient = v.coefficient.as_deref().map(|c| milliemes(c, quoi)).transpose()?;
    // Un fichier d'avant le format 4 ne dit rien : l'article reste à prix fixe, comme avant.
    if format4 {
        let (mode, compose) = match v.mode_prix {
            Some(m) => m.colonnes(),
            None => (None, "propre"),
        };
        tx.execute(
            "UPDATE articles SET mode_prix = ?1, prix_compose = ?2, coefficient = ?3, perte_defaut = ?4 WHERE id = ?5",
            rusqlite::params![mode, compose, coefficient, v.perte.unwrap_or(0).clamp(0, 10_000), id],
        )?;
    }
    for e in &v.eco {
        let montant = euros_opt(&e.montant, quoi)?;
        let formule = texte(&e.formule);
        if montant.is_none() && formule.is_none() {
            continue;
        }
        tx.execute(
            "INSERT OR REPLACE INTO articles_eco_contributions (article_id, filiere, montant, expression_montant) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![id, e.filiere, if formule.is_some() { None } else { montant }, formule],
        )
        .map_err(|e2| refus(tr!("Rien n'a été importé. {element} : éco-contribution « {filiere} » refusée ({erreur}).", element = quoi, filiere = e.filiere, erreur = e2)))?;
    }
    for (ordre, c) in v.composants.iter().enumerate() {
        let article = article_par_code(tx, &c.article)?.ok_or_else(|| refus(tr!("Rien n'a été importé. {element} : composant « {composant} » absent.", element = quoi, composant = c.article)))?;
        tx.execute(
            "INSERT INTO articles_composants (ouvrage_id, article_id, quantite, expression_quantite, inclure_si, perte, facultatif, imprimer_devis, ordre)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![
                id,
                article,
                milliemes(&c.quantite, quoi)?,
                texte(&c.formule),
                texte(&c.inclure_si),
                c.perte.clamp(0, 10_000),
                c.facultatif,
                c.imprimer,
                ordre as i64
            ],
        )?;
    }
    for b in &v.baremes {
        let mut lignes = Vec::new();
        for l in &b.lignes {
            lignes.push(crate::catalogue::model::SaisieLigneGrille {
                prix: euros_opt(&l.prix, quoi)?,
                remise: l.remise,
                formule: texte(&l.formule),
                priorite: l.priorite,
                conditions: l.conditions.clone(),
            });
        }
        let saisie = crate::catalogue::model::SaisieBareme {
            nom: Some(b.nom.clone()),
            sorte: crate::catalogue::tarification::SorteBareme::Vente,
            type_bareme: b.type_bareme,
            prix: euros_opt(&b.prix, quoi)?,
            remise: b.remise,
            prix_pour: b.prix_pour,
            prix_min: euros_opt(&b.prix_min, quoi)?,
            debut: b.debut.clone(),
            fin: b.fin.clone(),
            priorite: b.priorite,
            lignes,
            ..Default::default()
        };
        // Les contrôles de la fiche article (sixième audit : un fichier pouvait poser un prix qui
        // débordait dans les calculs, des dates illisibles…).
        crate::catalogue::validation::verifier_bareme(0, &saisie, crate::catalogue::Nature::Fourniture)
            .map_err(dans(tr!("{element}, barème « {bareme} »", element = quoi, bareme = b.nom)))?;
        let bareme = repo::inserer_bareme(tx, &saisie).map_err(dans(tr!("{element}, barème « {bareme} »", element = quoi, bareme = b.nom)))?;
        tx.execute("INSERT INTO articles_baremes (article_id, bareme_id) VALUES (?1, ?2)", [id, bareme])?;
    }
    Ok(())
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

/// Noms de règles déjà pris (catalogue propre, puis ceux donnés pendant l'opération), lus une
/// seule fois : un fichier de mille règles au même nom ne relance pas mille fois la recherche
/// (audit).
struct NomsPris {
    noms: HashSet<String>,
    /// Prochain rang à essayer pour un nom (en minuscules).
    rangs: HashMap<String, u32>,
}

impl NomsPris {
    fn charger(conn: &Connection) -> Resultat<Self> {
        // Mis en minuscules par Rust, comme les noms cherchés (le lower() de SQLite ne touche
        // pas « É »).
        let noms = conn
            .prepare("SELECT nom FROM regles WHERE catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')")?
            .query_map([], |r| r.get::<_, String>(0))?
            .map(|n| n.map(|n| n.to_lowercase()))
            .collect::<rusqlite::Result<HashSet<_>>>()?;
        Ok(Self { noms, rangs: HashMap::new() })
    }
}

/// Nom de règle libre : le nom, sinon « nom (2) »…
fn nom_libre(nom: &str, pris: &mut NomsPris) -> String {
    let base = nom.trim();
    let mut choisi = base.to_string();
    let rang = pris.rangs.entry(base.to_lowercase()).or_insert(2);
    while pris.noms.contains(&choisi.to_lowercase()) {
        choisi = format!("{base} ({rang})");
        *rang += 1;
    }
    pris.noms.insert(choisi.to_lowercase());
    choisi
}

/// Taille maximale d'un fichier de modèle (images comprises, en base64).
const FICHIER_MAX: u64 = 64 * 1024 * 1024;
/// Nombre maximal de règles d'un modèle importé.
pub const REGLES_IMPORT_MAX: usize = 2000;

/// Lit un fichier de modèle (format et version contrôlés).
pub fn lire_json(t: &str) -> Resultat<FichierModele> {
    let v: serde_json::Value = serde_json::from_str(t).map_err(|_| refus(tr!("Ce fichier n'est pas un fichier JSON lisible.")))?;
    let format = v.get("format").and_then(|f| f.as_str());
    if format != Some(FORMAT) && format != Some(crate::ancien_nom::ANCIEN_FORMAT_CONFIGURATEUR) {
        return Err(refus(tr!("Ce fichier n'est pas un modèle du configurateur {application}.", application = crate::application::NOM)));
    }
    if v.get("version").and_then(|x| x.as_i64()).unwrap_or(0) > VERSION {
        return Err(refus(tr!("Ce modèle vient d'une version plus récente de {application} : mettez le logiciel à jour pour l'importer.", application = crate::application::NOM)));
    }
    serde_json::from_value(v).map_err(|e| refus(tr!("Modèle illisible : {erreur}.", erreur = e)))
}

// --- Import ---------------------------------------------------------------------------------

/// Importe un fichier de modèle ; rien n'est créé en cas d'erreur.
pub fn importer(conn: &mut Connection, chemin: &Path) -> Resultat<BilanImportModele> {
    let taille = std::fs::metadata(chemin).map_err(|e| refus(tr!("Fichier illisible : {erreur}", erreur = e)))?.len();
    if taille > FICHIER_MAX {
        return Err(refus(tr!("Ce fichier dépasse 64 Mo : ce n'est pas un modèle exporté par anvaya.")));
    }
    let t = std::fs::read_to_string(chemin).map_err(|e| refus(tr!("Fichier illisible : {erreur}", erreur = e)))?;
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
        c.push(tr!("le modèle « {modele} » manque dans le fichier", modele = f.modele));
    }
    if modele_par_code(tx, &f.modele)?.is_some() {
        c.push(tr!("le modèle « {modele} » existe déjà", modele = f.modele));
    }
    // Les composants des ouvrages : dans le fichier, ou déjà dans la base.
    let dans_le_fichier: HashSet<String> = f.articles.iter().map(|a| a.code.to_lowercase()).chain(f.produits.iter().map(|p| p.code.to_lowercase())).collect();
    for (code, vente) in f.articles.iter().map(|a| (&a.code, &a.vente)).chain(f.produits.iter().map(|p| (&p.code, &p.vente))) {
        for comp in &vente.composants {
            if !dans_le_fichier.contains(&comp.article.to_lowercase()) && article_par_code(tx, &comp.article)?.is_none() {
                c.push(tr!("le composant « {composant} » de « {article} » manque", composant = comp.article, article = code));
            }
        }
    }
    for m in f.modeles.iter().filter(|m| m.regles.len() > REGLES_IMPORT_MAX) {
        c.push(tr!("le modèle « {modele} » a {nombre} règles (au plus {maximum})", modele = m.code, nombre = m.regles.len(), maximum = REGLES_IMPORT_MAX));
    }
    let mut produits_vus = HashSet::new();
    for p in &f.produits {
        if article_par_code(tx, &p.code)?.is_some() {
            c.push(tr!("l'article « {article} » existe déjà", article = p.code));
        }
        if !produits_vus.insert(p.code.to_lowercase()) {
            c.push(tr!("l'article « {article} » est deux fois dans le fichier", article = p.code));
        }
        if !f.modeles.iter().any(|m| m.code == p.modele) {
            c.push(tr!("le modèle « {modele} » de l'article « {article} » manque dans le fichier", modele = p.modele, article = p.code));
        }
    }

    // Familles : la parente plus haut dans le fichier, ou déjà là.
    let mut familles_vues: HashSet<&str> = HashSet::new();
    for x in &f.familles {
        if let Some(p) = &x.parent {
            if !familles_vues.contains(p.as_str()) && famille_par_code(tx, p)?.is_none() {
                c.push(tr!("famille {famille} : la famille parente « {parente} » manque", famille = x.code, parente = p));
            }
        }
        familles_vues.insert(x.code.as_str());
    }
    let famille_connue = |code: &str| -> Resultat<bool> { Ok(familles_vues.contains(code) || famille_par_code(tx, code)?.is_some()) };
    for q in &f.questions {
        if let Some(fam) = &q.famille {
            if !famille_connue(fam)? {
                c.push(tr!("{question} : la famille « {famille} » manque", question = q.code, famille = fam));
            }
        }
    }

    // Propriétés : même code, même type.
    let proprietes_fichier: HashSet<&str> = f.proprietes.iter().map(|p| p.code.as_str()).collect();
    for p in &f.proprietes {
        if TypeDonnee::parse(&p.type_donnee).is_none() {
            c.push(tr!("propriété {propriete} : type « {type_donnee} » inconnu", propriete = p.code, type_donnee = p.type_donnee));
        }
        if let Some((_, genre)) = propriete_par_code(tx, &p.code)? {
            if genre != p.type_donnee {
                // Les types sont les codes du fichier (« nombre », « liste »…).
                c.push(tr!("propriété {propriete} : type {type_ici} ici, {type_fichier} dans le fichier", propriete = p.code, type_ici = genre, type_fichier = p.type_donnee));
            }
        }
    }
    let valeurs_articles = f.articles.iter().map(|a| (&a.code, &a.proprietes)).chain(f.produits.iter().map(|p| (&p.code, &p.proprietes)));
    for (article, valeurs) in valeurs_articles {
        for code in valeurs.keys() {
            if !proprietes_fichier.contains(code.as_str()) && propriete_par_code(tx, code)?.is_none() {
                c.push(tr!("article {article} : propriété « {propriete} » absente", article = article, propriete = code));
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
            c.push(tr!("l'unité « {unite} » n'existe pas ici", unite = u));
        }
    }
    for t in taux {
        if taux_tva(tx, t)?.is_none() {
            c.push(tr!("aucun taux de TVA actif à {taux} %", taux = t));
        }
    }

    // Variables et questions : même code, même nature.
    let variables_fichier: HashSet<&str> = f.variables.iter().map(|v| v.code.as_str()).collect();
    for v in &f.variables {
        match variable_par_code(tx, &v.code)? {
            Some((_, genre)) if genre != v.type_donnee => {
                c.push(tr!("variable {variable} : type {type_ici} ici, {type_fichier} dans le fichier", variable = v.code, type_ici = genre, type_fichier = v.type_donnee))
            }
            Some(_) => {}
            None => {
                if question_par_code(tx, &v.code)?.is_some() {
                    c.push(tr!("« {code} » est ici le code d'une question, une variable dans le fichier", code = v.code));
                }
            }
        }
    }
    let mut questions_fichier: HashMap<&str, HashSet<String>> = HashMap::new();
    for q in &f.questions {
        let codes: Vec<String> = q.reponses.iter().map(|r| r.code.clone()).collect();
        questions_fichier.insert(q.code.as_str(), codes.iter().map(|x| x.to_lowercase()).collect());
        match question_par_code(tx, &q.code)? {
            Some((_, genre, _)) if genre != q.type_question => {
                c.push(tr!("{question} : type {type_ici} ici, {type_fichier} dans le fichier", question = q.code, type_ici = genre, type_fichier = q.type_question))
            }
            Some((_, _, ici)) => {
                for r in codes.iter().filter(|r| !ici.iter().any(|x| x.eq_ignore_ascii_case(r))) {
                    c.push(tr!("{question} : réponse « {reponse} » absente ici", question = q.code, reponse = r));
                }
                for r in ici.iter().filter(|r| !codes.iter().any(|x| x.eq_ignore_ascii_case(r))) {
                    c.push(tr!("{question} : réponse « {reponse} » absente du fichier", question = q.code, reponse = r));
                }
            }
            None => {
                if variable_par_code(tx, &q.code)?.is_some() {
                    c.push(tr!("« {code} » est ici le code d'une variable, une question dans le fichier", code = q.code));
                }
            }
        }
        for r in &q.reponses {
            for code in r.variables.keys() {
                if !variables_fichier.contains(code.as_str()) && variable_par_code(tx, code)?.is_none() {
                    c.push(tr!("{question} : variable « {variable} » absente", question = q.code, variable = code));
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
                    c.push(tr!("{question} : article « {article} » absent", question = q.code, article = a));
                }
            }
        }
    }
    let mut modeles_vus: HashSet<&str> = HashSet::new();
    for m in &f.modeles {
        for e in &m.etapes {
            for q in &e.questions {
                if !questions_fichier.contains_key(q.as_str()) {
                    c.push(tr!("modèle {modele} : la question « {question} » manque dans le fichier", modele = m.code, question = q));
                }
            }
        }
        for s in &m.sous_produits {
            if !modeles_vus.contains(s.modele.as_str()) {
                c.push(tr!("modèle {modele} : le sous-produit « {sous_produit} » doit être plus haut dans le fichier", modele = m.code, sous_produit = s.modele));
            }
            if let Some(a) = &s.article {
                if !article_connu(a)? {
                    c.push(tr!("modèle {modele} : article « {article} » absent", modele = m.code, article = a));
                }
            }
        }
        for r in &m.regles {
            if ["ajouter_article", "retirer_article"].contains(&r.action.as_str()) {
                if let Some(a) = texte(&r.cible) {
                    if !article_connu(&a)? {
                        c.push(tr!("règle « {regle} » : article « {article} » absent", regle = r.nom, article = a));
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
                c.push(tr!("article {article} : la question « {question} » manque dans le fichier", article = p.code, question = x));
            }
        }
        for x in &r.reponses {
            if questions_fichier.get(x.question.as_str()).is_some_and(|codes| !codes.contains(&x.reponse.to_lowercase())) {
                c.push(tr!("article {article} : la réponse « {reponse} » manque à la question « {question} »", article = p.code, reponse = x.reponse, question = x.question));
            }
        }
        for code in r.variables.keys() {
            if !variables_fichier.contains(code.as_str()) && variable_par_code(tx, code)?.is_none() {
                c.push(tr!("article {article} : variable « {variable} » absente", article = p.code, variable = code));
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
        let liste = c.into_iter().reduce(|liste, suivant| tr!(sens = "liste de conflits d'import"; "{liste} ; {suivant}", liste = liste, suivant = suivant)).unwrap_or_default();
        return Err(refus(tr!("Rien n'a été importé : {conflits}.", conflits = liste)));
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
        let coefficient = x.coefficient.as_deref().map(|c| milliemes(c, &tr!("Famille « {famille} »", famille = x.nom))).transpose()?;
        familles::enregistrer(
            tx,
            FamilleArticle { code: Some(x.code.clone()), parent_id, nom: x.nom.clone(), taux_tva_id, mode_prix: x.mode_prix, coefficient, actif: true, ..Default::default() },
        )
            .map_err(dans(tr!("Famille « {famille} »", famille = x.nom)))?;
        bilan.crees.push(tr!("famille « {famille} »", famille = x.nom));
    }
    // Propriétés des articles : reprises par code, sinon créées avec leurs valeurs.
    for p in &f.proprietes {
        if propriete_par_code(tx, &p.code)?.is_some() {
            bilan.repris.push(tr!("propriété « {propriete} »", propriete = p.code));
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
        .map_err(dans(tr!("Propriété « {propriete} »", propriete = p.code)))?;
        bilan.crees.push(tr!("propriété « {propriete} »", propriete = p.code));
    }
    let famille_id = |code: &Option<String>| -> Resultat<Option<i64>> {
        match code {
            Some(c) => Ok(famille_par_code(tx, c)?),
            None => Ok(None),
        }
    };
    // Comment chaque article créé se vend : écrit quand tous les articles existent (composition).
    let mut ventes: Vec<(i64, &VenteFichier, String)> = Vec::new();
    for a in &f.articles {
        if let Some(ici) = article_par_code(tx, &a.code)? {
            bilan.repris.push(tr!("article « {article} »", article = a.code));
            // Repris tel qu'il est ici : un prix ou un mode de vente différent est signalé.
            let (prix_vente, mode, coefficient): (Option<i64>, Option<String>, Option<i64>) =
                tx.query_row(&format!("SELECT prix_vente, {}, coefficient FROM articles WHERE id = ?1", crate::catalogue::mode_prix_sql("")), [ici], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })?;
            let mode_ici: Option<ModePrix> = mode.and_then(|m| serde_json::from_value(serde_json::Value::String(m)).ok());
            let prix_fichier = a.prix_vente.as_deref().and_then(|t| vers_unites(t, 4));
            let coefficient_fichier = a.vente.coefficient.as_deref().and_then(|t| vers_unites(t, 3));
            if prix_vente != prix_fichier || (f.version >= 4 && (mode_ici != a.vente.mode_prix || coefficient != coefficient_fichier)) {
                bilan.differences.push(tr!("article « {article} » : son prix ou son mode de vente diffère du fichier", article = a.code));
            }
            continue;
        }
        let quoi = tr!("Article « {article} »", article = a.code);
        let taux_tva_id = match &a.tva {
            Some(t) => taux_tva(tx, t)?,
            None => None,
        };
        let id = repo::creer_dans(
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
        .map_err(dans(quoi.clone()))?;
        ventes.push((id, &a.vente, quoi));
        bilan.crees.push(tr!("article « {article} »", article = a.code));
        bilan.articles_crees += 1;
    }

    // Variables : créées telles quelles ; leurs formules sont vérifiées à la fin.
    let mut variables_creees: Vec<&VariableFichier> = Vec::new();
    for v in &f.variables {
        if variable_par_code(tx, &v.code)?.is_some() {
            bilan.repris.push(tr!("variable « {variable} »", variable = v.code));
            let (genre, defaut, expression): (String, Option<String>, Option<String>) =
                tx.query_row("SELECT type, valeur_defaut, expression FROM variables WHERE code = ?1", [&v.code], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            if genre != v.type_donnee || texte(&defaut) != texte(&v.defaut) || texte(&expression) != texte(&v.expression) {
                let decrire = |d: &Option<String>, e: &Option<String>| match (texte(e), texte(d)) {
                    (Some(e), _) => tr!(sens = "variable, comparée entre la base et le fichier"; "formule {formule}", formule = e),
                    (None, Some(d)) => tr!(sens = "variable, comparée entre la base et le fichier"; "valeur {valeur}", valeur = d),
                    (None, None) => tr!(sens = "variable, comparée entre la base et le fichier"; "vide"),
                };
                // Les deux descriptions : « formule … », « valeur … » ou « vide ».
                bilan.differences.push(tr!(
                    "variable « {variable} » : {variable_ici} ici, {variable_fichier} dans le fichier",
                    variable = v.code,
                    variable_ici = decrire(&defaut, &expression),
                    variable_fichier = decrire(&v.defaut, &v.expression)
                ));
            }
            continue;
        }
        controles::code_valide(&v.code, "code").map_err(dans(tr!("Variable « {variable} »", variable = v.code)))?;
        if !["nombre", "texte", "booleen", "date"].contains(&v.type_donnee.as_str()) {
            return Err(refus(tr!("Rien n'a été importé. Variable « {variable} » : type « {type_donnee} » inconnu.", variable = v.code, type_donnee = v.type_donnee)));
        }
        let unite_id = match &v.unite {
            Some(u) => unite(tx, u)?,
            None => None,
        };
        // Valeur par défaut du bon type, comme dans l'éditeur (audit de l'assistant).
        if let Some(d) = texte(&v.defaut) {
            if super::etat::valeur_typee(&v.type_donnee, &d) == crate::expression::Valeur::Null {
                // Le type est le code du fichier (« nombre », « date »…).
                return Err(refus(tr!(
                    "Rien n'a été importé. Variable « {variable} » : valeur par défaut « {valeur} » ({type_donnee} attendu).",
                    variable = v.code,
                    valeur = d,
                    type_donnee = v.type_donnee
                )));
            }
        }
        tx.execute(
            "INSERT INTO variables (catalogue_id, code, type, unite_id, valeur_defaut, expression, description) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![catalogue, v.code, v.type_donnee, unite_id, texte(&v.defaut), texte(&v.expression), texte(&v.description)],
        )?;
        variables_creees.push(v);
        bilan.crees.push(tr!("variable « {variable} »", variable = v.code));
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
    // Le dictionnaire du catalogue et du fichier, construit une fois pour tout l'import.
    let mut dico_import = controles::dictionnaire_large(tx)?;
    for (c, q) in &en_plus {
        dico_import.questions.entry(c.clone()).or_insert_with(|| q.clone());
    }
    let mut questions_ids: HashMap<String, i64> = HashMap::new();
    for q in &f.questions {
        if let Some((id, ..)) = question_par_code(tx, &q.code)? {
            questions_ids.insert(q.code.clone(), id);
            bilan.repris.push(tr!("question « {question} »", question = q.code));
            bilan.differences.extend(differences_question(tx, id, q)?);
            continue;
        }
        let quoi = tr!("Question « {question} »", question = q.code);
        let mut reponses = Vec::new();
        for r in &q.reponses {
            let quoi_r = tr!("{element}, réponse « {reponse} »", element = quoi, reponse = r.code);
            let media_id = match &r.image {
                None => None,
                Some(img) => {
                    // Taille contrôlée avant de décoder (4 caractères base64 pour 3 octets).
                    if img.base64.trim().len() as u64 > medias::TAILLE_MAX / 3 * 4 + 8 {
                        return Err(refus(tr!("Rien n'a été importé. {element} : l'image dépasse 10 Mo.", element = quoi_r)));
                    }
                    let octets = base64::engine::general_purpose::STANDARD
                        .decode(img.base64.trim())
                        .map_err(|_| refus(tr!("Rien n'a été importé. {element} : image illisible.", element = quoi_r)))?;
                    let fichier = medias::depuis_octets(&img.nom, octets).map_err(dans(quoi_r.clone()))?;
                    if fichier.type_media != "image" {
                        return Err(refus(tr!("Rien n'a été importé. {element} : « {fichier} » n'est pas une image.", element = quoi_r, fichier = img.nom)));
                    }
                    Some(medias::stocker(tx, &fichier)?)
                }
            };
            let dessin: HashMap<String, String> =
                r.variables.iter().filter(|(c, _)| DESSIN_PAR_CHAMPS.contains(&c.as_str())).map(|(c, v)| (c.clone(), v.clone())).collect();
            let mut variables = Vec::new();
            for (code, valeur) in r.variables.iter().filter(|(c, _)| !DESSIN_PAR_CHAMPS.contains(&c.as_str())) {
                let (variable_id, _) = variable_par_code(tx, code)?.ok_or_else(|| refus(tr!("Rien n'a été importé. {element} : variable « {variable} » absente.", element = quoi_r, variable = code)))?;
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
                code_externe: r.code_externe.clone(),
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
            valeurs_standard: q.valeurs_standard.clone(),
            valeurs_exactes: q.valeurs_exactes,
            reponses,
        };
        let (id, _) = questions::enregistrer_dans_dico(tx, &saisie, &en_plus, Some(&mut dico_import)).map_err(dans(quoi))?;
        questions_ids.insert(q.code.clone(), id);
        bilan.crees.push(tr!("question « {question} »", question = q.code));
        bilan.questions_creees += 1;
    }

    // Modèles : les sous-produits déjà là sont repris ; le modèle partagé est créé.
    let mut modeles_ids: HashMap<String, i64> = HashMap::new();
    let mut regles_prises = NomsPris::charger(tx)?;
    for m in &f.modeles {
        if m.code != f.modele {
            if let Some(id) = modele_par_code(tx, &m.code)? {
                modeles_ids.insert(m.code.clone(), id);
                bilan.repris.push(tr!("modèle « {modele} »", modele = m.code));
                if let Some(ici) = exporter(tx, id)?.modeles.into_iter().find(|x| x.code.eq_ignore_ascii_case(&m.code)) {
                    // Une phrase entière par partie qui diffère.
                    if ici.etapes != m.etapes {
                        bilan.differences.push(tr!("modèle « {modele} » : ses étapes diffèrent du fichier (celui d'ici est gardé)", modele = m.code));
                    }
                    if ici.sous_produits != m.sous_produits {
                        bilan.differences.push(tr!("modèle « {modele} » : ses sous-produits diffèrent du fichier (celui d'ici est gardé)", modele = m.code));
                    }
                    if ici.regles != m.regles {
                        bilan.differences.push(tr!("modèle « {modele} » : ses règles diffèrent du fichier (celui d'ici est gardé)", modele = m.code));
                    }
                    if texte(&ici.texte_devis) != texte(&m.texte_devis) || texte(&ici.gabarit_code) != texte(&m.gabarit_code) {
                        bilan.differences.push(tr!("modèle « {modele} » : son texte ou son code diffèrent du fichier (celui d'ici est gardé)", modele = m.code));
                    }
                }
                continue;
            }
        }
        let quoi = tr!("Modèle « {modele} »", modele = m.code);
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
            let nom = nom_libre(&r.nom, &mut regles_prises);
            if nom != r.nom.trim() {
                bilan.renommes.push(tr!("règle « {ancien} » → « {nouveau} »", ancien = r.nom.trim(), nouveau = nom));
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
            gabarit_code: m.gabarit_code.clone(),
            imprimer_code: m.imprimer_code,
        };
        let id = modeles::enregistrer_dans(tx, &saisie).map_err(dans(quoi))?;
        modeles_ids.insert(m.code.clone(), id);
        bilan.crees.push(tr!("modèle « {modele} »", modele = m.code));
        bilan.modeles_crees += 1;
    }

    // Produits : l'article, son tableau de prix et son coût, ses réglages.
    for p in &f.produits {
        let quoi = tr!("Article « {article} »", article = p.code);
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
        ventes.push((id, &p.vente, quoi.clone()));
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
                g.lecture = x.lecture;
                g.prix = x
                    .prix
                    .iter()
                    .map(|ligne| ligne.iter().map(|c| euros_opt(c, &quoi)).collect::<Resultat<Vec<_>>>())
                    .collect::<Resultat<Vec<_>>>()?;
            }
            grille::enregistrer_dans(tx, id, &g).map_err(dans(tr!("{element}, tableau de prix", element = quoi)))?;
            if let (Some(x), Some(b)) = (&p.grille, grille::bareme_du_tableau(tx, id)?) {
                let genre = serde_json::to_value(x.type_bareme).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_else(|| "public".into());
                tx.execute(
                    "UPDATE baremes SET type = ?1, prix_pour = ?2, prix_min = ?3, debut = ?4, fin = ?5 WHERE id = ?6",
                    rusqlite::params![genre, x.prix_pour.unwrap_or(1000).max(1), euros_opt(&x.prix_min, &quoi)?, texte(&x.debut), texte(&x.fin), b],
                )
                .map_err(|e| refus(tr!("Rien n'a été importé. {element}, tableau de prix : réglages refusés ({erreur}).", element = quoi, erreur = e)))?;
            }
        }
        if !p.reglages.est_vide() {
            let mut r = reglages_depuis(tx, &p.reglages, &questions_ids, &quoi)?;
            // Réglages de questions que l'article ne règle plus (sous-produit qui a son propre
            // article) : ignorés plutôt que de refuser tout le fichier (relecture du sixième audit).
            let modele_article: Option<i64> = tx.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [id], |x| x.get(0))?;
            if let Some(m) = modele_article {
                let arbre: HashSet<i64> = reglages::questions_de_l_arbre(tx, m)?.into_iter().map(|q| q.0).collect();
                r.questions.retain(|q| arbre.contains(&q.question_id));
            }
            reglages::enregistrer_dans(tx, id, &r).map_err(dans(tr!("{element}, réglages", element = quoi)))?;
        }
        bilan.crees.push(tr!("article « {article} »", article = p.code));
        bilan.articles_crees += 1;
        bilan.produit_ids.push(id);
        bilan.produits.push(p.designation.clone());
    }

    for (id, vente, quoi) in ventes {
        ecrire_vente(tx, id, vente, &quoi, f.version >= 4)?;
    }
    // Compositions importées : circulaires ou trop profondes avec celles de la base, elles sont
    // refusées comme dans la fiche article (audit : rien ne les contrôlait).
    crate::catalogue::evaluation::Catalogue::charger(tx)?
        .evaluer_tout()
        .map_err(|e| refus(tr!("Rien n'a été importé. {message}", message = message_erreur(e))))?;

    // Formules des variables créées : vérifiées maintenant que tout est là.
    let dico = controles::dictionnaire_large(tx)?;
    for v in variables_creees {
        let genre = controles::formule(&dico, &v.expression, Usage::Valeur, "expression").map_err(dans(tr!("Variable « {variable} »", variable = v.code)))?;
        if genre.is_some_and(|g| g != TypeExpr::Inconnu && g != type_donnee(&v.type_donnee)) {
            return Err(refus(tr!(
                "Rien n'a été importé. Variable « {variable} » : la formule ne donne pas une valeur de type « {type_donnee} ».",
                variable = v.code,
                type_donnee = v.type_donnee
            )));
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
            valeurs_standard: q.and_then(|q| q.valeurs_standard.clone()),
            valeurs_exactes: q.and_then(|q| q.valeurs_exactes),
            reponses,
            ..Default::default()
        });
    }
    let mut variables = Vec::new();
    for (code, valeur) in &r.variables {
        let (variable_id, _) = variable_par_code(tx, code)?.ok_or_else(|| refus(tr!("Rien n'a été importé. {element} : variable « {variable} » absente.", element = quoi, variable = code)))?;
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
                    vente: VenteFichier::default(),
                },
                r.get::<_, Option<i64>>(9)?,
            ))
        },
    )?;
    a.proprietes = proprietes_article(conn, id)?;
    // Tous ses barèmes de vente, tableau compris ; un produit configurable écrit son tableau
    // à part (`grille`) et le retire de ceux-ci (audit : le tableau d'un article simple se
    // perdait).
    a.vente = vente_fichier(conn, id, &[])?.0;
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
        modeles_fichier.push(ModeleFichier {
            code,
            nom: m.nom,
            dessin: m.dessin,
            texte_devis: m.texte_devis,
            actif: m.actif,
            etapes,
            sous_produits,
            regles,
            gabarit_code: m.gabarit_code,
            imprimer_code: m.imprimer_code,
        });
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
                code_externe: r.code_externe.clone(),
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
            valeurs_standard: q.valeurs_standard,
            valeurs_exactes: q.valeurs_exactes,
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
        let reglages_tableau: Option<(String, i64, Option<i64>, Option<String>, Option<String>)> = match grille::bareme_du_tableau(conn, *id)? {
            Some(b) => conn
                .query_row("SELECT type, prix_pour, prix_min, debut, fin FROM baremes WHERE id = ?1", [b], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
                .optional()?,
            None => None,
        };
        let grille = etat.existe.then(|| {
            let (genre, pour, minimum, debut, fin) = reglages_tableau.clone().unwrap_or_else(|| ("public".into(), 1000, None, None, None));
            GrilleFichier {
                question_largeur: etat.grille.question_largeur.clone(),
                question_hauteur: etat.grille.question_hauteur.clone(),
                largeurs: etat.grille.largeurs.clone(),
                hauteurs: etat.grille.hauteurs.clone(),
                prix: etat.grille.prix.iter().map(|l| l.iter().map(|p| p.map(euros_texte)).collect()).collect(),
                lecture: etat.grille.lecture,
                type_bareme: serde_json::from_value(serde_json::Value::String(genre)).unwrap_or_default(),
                prix_pour: (pour != 1000).then_some(pour),
                prix_min: minimum.map(euros_texte),
                debut,
                fin,
            }
        });
        let lus = reglages::lire(conn, *id)?;
        let mut r = ReglagesFichier::default();
        for q in &lus.questions {
            if q.min.is_some() || q.max.is_some() || texte(&q.defaut).is_some() || q.liste || q.valeurs_standard.is_some() || q.valeurs_exactes.is_some() {
                r.questions.push(ReglageQuestionFichier {
                    question: q.code.clone(),
                    min: q.min,
                    max: q.max,
                    defaut: texte(&q.defaut),
                    liste: q.liste,
                    valeurs_standard: q.valeurs_standard.clone(),
                    valeurs_exactes: q.valeurs_exactes,
                });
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
            vente: vente_fichier(conn, *id, &grille::baremes_representes(conn, *id)?)?.0,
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

    // Articles nommés (hors produits du modèle) et familles ; les articles de leurs
    // compositions, à toute profondeur.
    for c in &codes_articles {
        articles.extend(article_par_code(conn, c)?);
    }
    let mut a_voir: Vec<i64> = articles.iter().copied().chain(produits_ids.iter().copied()).collect();
    let mut vus: HashSet<i64> = HashSet::new();
    while let Some(a) = a_voir.pop() {
        if !vus.insert(a) {
            continue;
        }
        let composants: Vec<i64> = conn.prepare("SELECT article_id FROM articles_composants WHERE ouvrage_id = ?1")?.query_map([a], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        for c in composants {
            if !produits_ids.contains(&c) {
                articles.insert(c);
            }
            a_voir.push(c);
        }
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
        let (code, nom, taux, parent, mode, coefficient): (String, String, Option<i64>, Option<i64>, Option<String>, Option<i64>) = conn.query_row(
            "SELECT f.code, f.nom, t.taux, f.parent_id, f.mode_prix, f.coefficient FROM familles_articles f LEFT JOIN taux_tva t ON t.id = f.taux_tva_id WHERE f.id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )?;
        let code_parent = match parent {
            Some(p) => {
                ajouter_famille(conn, p, liste, vues)?;
                conn.query_row("SELECT code FROM familles_articles WHERE id = ?1", [p], |r| r.get(0)).optional()?
            }
            None => None,
        };
        liste.push(FamilleFichier {
            code,
            nom,
            parent: code_parent,
            tva: taux.map(taux_texte),
            mode_prix: mode.and_then(|m| serde_json::from_value(serde_json::Value::String(m)).ok()),
            coefficient: coefficient.map(milliemes_texte),
        });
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
    // L'import refuse au-delà : l'export aussi, en le disant (sixième audit : le fichier se
    // créait, puis l'import disait « pas un modèle exporté par anvaya »).
    if json.len() as u64 > FICHIER_MAX {
        return Err(AppError::validation(
            "fichier",
            tr!("Le fichier dépasserait {taille} Mo (images comprises) : allégez les images des réponses, puis réessayez.", taille = FICHIER_MAX / 1024 / 1024),
        ));
    }
    std::fs::write(chemin, json).map_err(|e| refus(tr!("Écriture impossible : {erreur}", erreur = e)))?;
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
    let mut pris = NomsPris::charger(conn)?;
    for r in &mut s.regles {
        r.id = None;
        r.nom = nom_libre(&format!("{} (copie)", r.nom.trim()), &mut pris);
    }
    let tx = conn.transaction()?;
    let id = modeles::enregistrer_dans(&tx, &s)?;
    tx.commit()?;
    modeles::lire(conn, id)
}
