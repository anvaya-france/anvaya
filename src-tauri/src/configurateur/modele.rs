//! Chargement d'un modèle de configuration pour un article (étape C6) : étapes, questions et
//! réponses avec les réglages de l'article, sous-produits (modèles enfants, chargés à leur
//! tour), variables du catalogue et règles de configuration.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, Resultat};
use crate::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeQuestion {
    ChoixUnique,
    ChoixMultiple,
    Texte,
    Nombre,
    Booleen,
    Date,
    Couleur,
    Fichier,
}

impl TypeQuestion {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "choix_unique" => Self::ChoixUnique,
            "choix_multiple" => Self::ChoixMultiple,
            "texte" => Self::Texte,
            "nombre" => Self::Nombre,
            "booleen" => Self::Booleen,
            "date" => Self::Date,
            "couleur" => Self::Couleur,
            "fichier" => Self::Fichier,
            _ => return None,
        })
    }

    pub fn est_choix(self) -> bool {
        matches!(self, Self::ChoixUnique | Self::ChoixMultiple)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeDessin {
    Aucun,
    Menuiserie,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reponse {
    pub code: String,
    pub libelle: String,
    pub description: Option<String>,
    pub par_defaut: bool,
    pub disponible_si: Option<String>,
    pub article_id: Option<i64>,
    /// Barème de la plus-value : celui de l'article configuré, sinon celui de la réponse.
    pub bareme_id: Option<i64>,
    /// Chiffrée au prix de vente de son article (sans prix propre pour l'article configuré).
    pub prix_article: bool,
    /// Quantité (formule) ; vide : 1.
    pub quantite: Option<String>,
    pub media_id: Option<i64>,
    pub delai: i64,
    /// Réponse de série pour l'article : choisie par défaut, comprise dans son prix.
    pub de_serie: bool,
    /// Valeurs des variables quand la réponse est choisie : celles de l'article d'abord.
    pub variables: Vec<(String, String)>,
    /// Code de la réponse dans un code de configuration (étape U5) ; absent des versions
    /// publiées avant.
    #[serde(default)]
    pub code_externe: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Question {
    pub code: String,
    pub type_question: TypeQuestion,
    pub libelle: String,
    pub aide: Option<String>,
    pub exemple: Option<String>,
    pub obligatoire: bool,
    pub obligatoire_si: Option<String>,
    pub visible_si: Option<String>,
    pub validation: Option<String>,
    pub choix_min: Option<i64>,
    pub choix_max: Option<i64>,
    /// Code de l'unité (mm, m…).
    pub unite: Option<String>,
    /// Bornes et valeur par défaut : celles de l'article, sinon celles de la question.
    pub valeur_min: Option<f64>,
    pub valeur_max: Option<f64>,
    pub pas: Option<f64>,
    pub valeur_defaut: Option<String>,
    pub imprimer_devis: bool,
    pub libelle_devis: Option<String>,
    /// « Réponses proposées si » : condition évaluée pour chaque réponse (reponse.<propriété>).
    pub reponses_si: Option<String>,
    pub reponses: Vec<Reponse>,
    /// Rang de son étape dans `ModeleCharge::etapes`.
    pub etape: usize,
    /// Valeurs standard d'une question nombre, croissantes (étape U3) : celles de l'article,
    /// sinon celles de la question, sinon les limites du tableau de prix de l'article.
    #[serde(default)]
    pub standards: Vec<f64>,
    /// Seules les valeurs standard sont acceptées.
    #[serde(default)]
    pub exactes: bool,
}

impl Question {
    pub fn reponse(&self, code: &str) -> Option<&Reponse> {
        self.reponses.iter().find(|r| r.code.eq_ignore_ascii_case(code))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Etape {
    pub code: String,
    pub libelle: String,
    pub description: Option<String>,
    pub ordre: i64,
    pub facultative: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SousProduit {
    pub code: String,
    pub libelle: String,
    pub modele: ModeleCharge,
    /// Article de chaque sous-produit (son prix s'ajoute) ; vide : le prix de ses réponses.
    pub article_id: Option<i64>,
    pub nombre_min: i64,
    pub nombre_max: Option<i64>,
    pub expression_nombre: Option<String>,
    pub ordre: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionConfiguration {
    FixerReponse,
    Visibilite,
    AjouterArticle,
    RetirerArticle,
    Bloquer,
    Avertir,
    /// Ajoute au prix un montant calculé (majoration, minimum, forfait…) (étape U3).
    AjusterPrix,
}

impl ActionConfiguration {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "fixer_reponse" => Self::FixerReponse,
            "visibilite" => Self::Visibilite,
            "ajouter_article" => Self::AjouterArticle,
            "retirer_article" => Self::RetirerArticle,
            "bloquer" => Self::Bloquer,
            "avertir" => Self::Avertir,
            "ajuster_prix" => Self::AjusterPrix,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegleConfiguration {
    pub nom: String,
    pub condition: Option<String>,
    pub action: ActionConfiguration,
    pub cible: Option<String>,
    pub expression: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Variable {
    pub code: String,
    pub type_donnee: String,
    pub valeur_defaut: Option<String>,
    pub expression: Option<String>,
    /// Valeur propre à l'article du nœud.
    pub valeur_article: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModeleCharge {
    pub id: i64,
    pub code: String,
    pub nom: String,
    pub texte_devis: Option<String>,
    pub dessin: TypeDessin,
    pub etapes: Vec<Etape>,
    /// Questions dans l'ordre d'affichage (étapes, puis ordre dans l'étape).
    pub questions: Vec<Question>,
    pub sous_produits: Vec<SousProduit>,
    /// Règles du modèle (et, pour le produit, celles de tout le catalogue), par priorité.
    pub regles: Vec<RegleConfiguration>,
    pub variables: Vec<Variable>,
    /// Gabarit du code de configuration (étape U5) ; vide : pas de code.
    #[serde(default)]
    pub gabarit_code: Option<String>,
    /// Le code s'imprime sous la ligne des devis et des commandes.
    #[serde(default)]
    pub imprimer_code: bool,
}

impl ModeleCharge {
    pub fn question(&self, code: &str) -> Option<&Question> {
        self.questions.iter().find(|q| q.code == code)
    }
}

/// Sous-produits au plus qu'une configuration peut créer, à toute profondeur (audit de
/// l'assistant : au-delà, une évaluation et ses essais prendraient trop de temps).
pub const SOUS_PRODUITS_MAX: u64 = 2_000;

/// Nombre maximum d'instances d'un emplacement (vide : `INSTANCES_MAX`).
fn instances_au_plus(nombre_max: Option<i64>) -> u64 {
    let limite = super::etat::INSTANCES_MAX as i64;
    nombre_max.unwrap_or(limite).clamp(0, limite) as u64
}

/// Sous-produits qu'une configuration de ce modèle chargé peut créer au plus (à l'évaluation :
/// un emplacement à 0 n'en crée aucun ; le chargement, lui, est borné à l'enregistrement par
/// `sous_produits_en_base`).
pub fn sous_produits_au_plus(m: &ModeleCharge) -> u64 {
    m.sous_produits
        .iter()
        .fold(0u64, |t, sp| t.saturating_add(instances_au_plus(sp.nombre_max).saturating_mul(sous_produits_au_plus(&sp.modele).saturating_add(1))))
}

/// Niveaux de sous-produits imbriqués au plus (produit › sous-produit › … : 5 niveaux sous le
/// produit) : au-delà, chaque niveau multiplie le temps d'évaluation (décision du 2026-12-15).
pub const PROFONDEUR_MAX: usize = 5;

/// Profondeur des sous-produits sous ce modèle, lue en base (0 : aucun) ; arrêtée un niveau
/// au-delà du maximum.
pub fn profondeur_en_base(conn: &Connection, modele_id: i64) -> Resultat<usize> {
    // Hauteur sous chaque modèle, retenue : un sous-modèle partagé n'est parcouru qu'une fois
    // (audit : le parcours était exponentiel).
    fn hauteur(conn: &Connection, modele: i64, niveau: usize, memo: &mut HashMap<i64, usize>) -> Resultat<usize> {
        if niveau > PROFONDEUR_MAX {
            return Ok(0);
        }
        if let Some(h) = memo.get(&modele) {
            return Ok(*h);
        }
        let enfants: Vec<i64> = conn
            .prepare("SELECT DISTINCT modele_enfant_id FROM modeles_sous_produits WHERE modele_id = ?1")?
            .query_map([modele], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut h = 0;
        for e in enfants {
            h = h.max(1 + hauteur(conn, e, niveau + 1, memo)?);
        }
        // Une hauteur coupée par la limite n'est pas retenue : elle dépend du niveau d'arrivée.
        if niveau + h <= PROFONDEUR_MAX {
            memo.insert(modele, h);
        }
        Ok(h)
    }
    Ok(hauteur(conn, modele_id, 0, &mut HashMap::new())?.min(PROFONDEUR_MAX + 1))
}

/// Le même compte, lu en base (le brouillon) ; les boucles sont refusées ailleurs.
pub fn sous_produits_en_base(conn: &Connection, modele_id: i64) -> Resultat<u64> {
    // Compte retenu par modèle : un sous-modèle partagé n'est compté qu'une fois (audit).
    fn compte(conn: &Connection, modele: i64, profondeur: usize, memo: &mut HashMap<i64, u64>) -> Resultat<u64> {
        if profondeur > 16 {
            return Ok(u64::MAX);
        }
        if let Some(n) = memo.get(&modele) {
            return Ok(*n);
        }
        let lus: Vec<(i64, Option<i64>)> = conn
            .prepare("SELECT modele_enfant_id, nombre_max FROM modeles_sous_produits WHERE modele_id = ?1")?
            .query_map([modele], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut total = 0u64;
        for (enfant, maximum) in lus {
            // Additions saturées (audit : `1 + u64::MAX` remettait le compte à 0 et désactivait
            // la limite) ; un emplacement à 0 ne crée rien (sixième audit : le compter bloquait
            // des modèles existants ; son chargement est borné par `emplacements_en_base`).
            if maximum == Some(0) {
                continue;
            }
            total = total.saturating_add(instances_au_plus(maximum).saturating_mul(compte(conn, enfant, profondeur + 1, memo)?.saturating_add(1)));
        }
        memo.insert(modele, total);
        Ok(total)
    }
    compte(conn, modele_id, 0, &mut HashMap::new())
}

/// Charge d'évaluation au plus d'un modèle (voir `charge_en_base`).
pub const CHARGE_MAX: u64 = 2_000_000;

/// Estimation du travail d'une évaluation, lue en base : pour chaque sous-produit possible,
/// (questions + règles + 2)², les passes croissant avec la taille du modèle (sixième audit :
/// un modèle importé très imbriqué et chargé de règles figeait l'application des heures).
pub fn charge_en_base(conn: &Connection, modele_id: i64) -> Resultat<u64> {
    fn charge(conn: &Connection, modele: i64, profondeur: usize, memo: &mut HashMap<i64, u64>) -> Resultat<u64> {
        if profondeur > 16 {
            return Ok(u64::MAX);
        }
        if let Some(n) = memo.get(&modele) {
            return Ok(*n);
        }
        let (questions, regles): (i64, i64) = conn.query_row(
            "SELECT (SELECT count(*) FROM modeles_etapes_questions WHERE modele_id = ?1),
                    (SELECT count(*) FROM regles WHERE modele_configuration_id = ?1 AND evenement = 'configuration')",
            [modele],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let cote = (questions.max(0) as u64).saturating_add(regles.max(0) as u64).saturating_add(2);
        let mut total = cote.saturating_mul(cote);
        let lus: Vec<(i64, Option<i64>)> = conn
            .prepare("SELECT modele_enfant_id, nombre_max FROM modeles_sous_produits WHERE modele_id = ?1")?
            .query_map([modele], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (enfant, maximum) in lus {
            if maximum == Some(0) {
                continue;
            }
            total = total.saturating_add(instances_au_plus(maximum).saturating_mul(charge(conn, enfant, profondeur + 1, memo)?));
        }
        memo.insert(modele, total);
        Ok(total)
    }
    charge(conn, modele_id, 0, &mut HashMap::new())
}

/// Sous-modèles chargés au plus, emplacements à 0 compris (chacun charge son modèle une fois).
pub const EMPLACEMENTS_MAX: u64 = 20_000;

/// Emplacements chargés avec ce modèle, à toute profondeur (lu en base) : des emplacements à 0
/// en cascade se chargent même s'ils ne créent rien (audit).
pub fn emplacements_en_base(conn: &Connection, modele_id: i64) -> Resultat<u64> {
    fn compte(conn: &Connection, modele: i64, profondeur: usize, memo: &mut HashMap<i64, u64>) -> Resultat<u64> {
        if profondeur > 16 {
            return Ok(u64::MAX);
        }
        if let Some(n) = memo.get(&modele) {
            return Ok(*n);
        }
        let enfants: Vec<i64> = conn
            .prepare("SELECT modele_enfant_id FROM modeles_sous_produits WHERE modele_id = ?1")?
            .query_map([modele], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut total = 0u64;
        for e in enfants {
            total = total.saturating_add(compte(conn, e, profondeur + 1, memo)?.saturating_add(1));
        }
        memo.insert(modele, total);
        Ok(total)
    }
    compte(conn, modele_id, 0, &mut HashMap::new())
}

/// Refus d'un modèle qui peut créer trop de sous-produits.
pub fn controler_sous_produits(nom: &str, n: u64) -> Resultat<()> {
    if n > SOUS_PRODUITS_MAX {
        let message = if n == u64::MAX {
            tr!(
                "« {modele} » peut créer un nombre illimité de sous-produits en tout ({maximum} au plus) : réduisez le nombre maximum d'un emplacement.",
                modele = nom,
                maximum = SOUS_PRODUITS_MAX
            )
        } else {
            tr!(
                "« {modele} » peut créer jusqu'à {nombre} sous-produits en tout ({maximum} au plus) : réduisez le nombre maximum d'un emplacement.",
                modele = nom,
                nombre = n,
                maximum = SOUS_PRODUITS_MAX
            )
        };
        return Err(AppError::validation("elements", message));
    }
    Ok(())
}

/// Liste de valeurs standard enregistrée en JSON, croissante et sans doublon.
pub fn valeurs_standard(json: &str) -> Vec<f64> {
    let mut v: Vec<f64> = serde_json::from_str::<Vec<f64>>(json).unwrap_or_default().into_iter().filter(|x| x.is_finite()).collect();
    v.sort_by(|a, b| a.total_cmp(b));
    v.dedup();
    v
}

/// Modèle de configuration d'un article ; refus si l'article n'est pas configurable.
pub fn modele_de(conn: &Connection, article_id: i64) -> Resultat<i64> {
    let ligne: Option<(Option<i64>, String)> = conn
        .query_row("SELECT modele_configuration_id, designation FROM articles WHERE id = ?1", [article_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    match ligne {
        None => Err(AppError::validation("articleId", tr!("Cet article n'existe pas."))),
        Some((None, designation)) => Err(AppError::validation("articleId", tr!("« {designation} » n'est pas un article configurable.", designation = designation))),
        Some((Some(m), _)) => Ok(m),
    }
}

/// Charge le modèle `modele_id` avec les réglages de `article_id` (l'article configuré ; pour
/// un sous-produit, son article, sinon celui du produit). `racine` : les règles de tout le
/// catalogue s'appliquent au produit seulement.
pub fn charger(conn: &Connection, modele_id: i64, article_id: Option<i64>, racine: bool) -> Resultat<ModeleCharge> {
    charger_avec(conn, modele_id, article_id, racine, &mut Vec::new())
}

fn charger_avec(conn: &Connection, modele_id: i64, article_id: Option<i64>, racine: bool, pile: &mut Vec<(i64, String)>) -> Resultat<ModeleCharge> {
    let (code, nom, texte_devis, dessin, actif, (gabarit_code, imprimer_code)): (String, String, Option<String>, String, bool, (Option<String>, bool)) = conn
        .query_row("SELECT code, nom, texte_devis, dessin, actif, gabarit_code, imprimer_code FROM modeles_configuration WHERE id = ?1", [modele_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, (r.get(5)?, r.get(6)?)))
        })
        .optional()?
        .ok_or_else(|| AppError::validation("modele", tr!("Ce modèle de configuration n'existe pas.")))?;
    if pile.iter().any(|(id, _)| *id == modele_id) {
        let chemin: Vec<&str> = pile.iter().map(|(_, c)| c.as_str()).chain(std::iter::once(code.as_str())).collect();
        return Err(AppError::validation("sousProduits", tr!("Sous-produits en boucle : {chemin}.", chemin = chemin.join(" → "))));
    }
    // Une base d'avant la limite : le chargement s'arrête au lieu de descendre sans fin (audit).
    if pile.len() > PROFONDEUR_MAX {
        return Err(AppError::validation("sousProduits", tr!("Sous-produits imbriqués sur plus de {profondeur_max} niveaux : regroupez des niveaux du modèle.", profondeur_max = PROFONDEUR_MAX)));
    }
    if !actif && pile.is_empty() {
        return Err(AppError::validation("modele", tr!("Le modèle de configuration « {modele} » est désactivé.", modele = nom)));
    }
    pile.push((modele_id, code.clone()));

    let etapes_lues: Vec<(i64, Etape)> = conn
        .prepare("SELECT id, code, libelle, description, ordre, facultative FROM modeles_etapes WHERE modele_id = ?1 ORDER BY ordre, id")?
        .query_map([modele_id], |r| {
            Ok((r.get(0)?, Etape { code: r.get(1)?, libelle: r.get(2)?, description: r.get(3)?, ordre: r.get(4)?, facultative: r.get(5)? }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let rang_etape: HashMap<i64, usize> = etapes_lues.iter().enumerate().map(|(i, (id, _))| (*id, i)).collect();

    // Réglages de l'article : bornes, valeur par défaut, liste blanche des réponses, valeurs
    // standard (étape U3).
    let mut reglages: HashMap<i64, (Option<f64>, Option<f64>, Option<String>, bool)> = HashMap::new();
    let mut standards_article: HashMap<i64, (Option<String>, Option<bool>)> = HashMap::new();
    if let Some(a) = article_id {
        let mut stmt = conn.prepare(
            "SELECT question_id, valeur_min, valeur_max, valeur_defaut, filtre_reponses = 'liste', valeurs_standard, valeurs_exactes
               FROM articles_questions WHERE article_id = ?1",
        )?;
        for l in stmt.query_map([a], |r| Ok((r.get::<_, i64>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?), (r.get(5)?, r.get(6)?))))? {
            let (q, reglage, standards) = l?;
            reglages.insert(q, reglage);
            standards_article.insert(q, standards);
        }
    }
    // Limites du tableau de prix de l'article : valeurs standard par défaut de ses questions.
    let limites_grille: HashMap<String, Vec<f64>> = match article_id {
        Some(a) => super::grille::limites_par_question(conn, a)?.into_iter().collect(),
        None => HashMap::new(),
    };
    let mut reglages_reponses: HashMap<i64, (Option<i64>, bool)> = HashMap::new();
    if let Some(a) = article_id {
        let mut stmt = conn.prepare("SELECT reponse_id, bareme_id, de_serie FROM articles_questions_reponses WHERE article_id = ?1")?;
        for l in stmt.query_map([a], |r| Ok((r.get::<_, i64>(0)?, (r.get(1)?, r.get(2)?))))? {
            let (rep, reglage) = l?;
            reglages_reponses.insert(rep, reglage);
        }
    }

    // Variables des réponses : celles de l'article d'abord.
    let mut variables_reponses: HashMap<i64, Vec<(String, String)>> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT v.reponse_id, x.code, v.valeur FROM questions_reponses_variables v
               JOIN variables x ON x.id = v.variable_id
               JOIN questions_reponses r ON r.id = v.reponse_id
               JOIN modeles_etapes_questions m ON m.question_id = r.question_id AND m.modele_id = ?1
              WHERE v.article_id IS NULL OR v.article_id = ?2
              ORDER BY v.article_id IS NULL, v.id",
        )?;
        for l in stmt.query_map(rusqlite::params![modele_id, article_id], |r| Ok((r.get::<_, i64>(0)?, (r.get(1)?, r.get(2)?))))? {
            let (rep, valeur) = l?;
            variables_reponses.entry(rep).or_default().push(valeur);
        }
    }

    let mut reponses: HashMap<i64, Vec<Reponse>> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT r.id, r.question_id, r.code, r.libelle, r.description, r.par_defaut, r.disponible_si, r.article_id, r.bareme_id,
                    r.media_id, r.delai_supplementaire_jours, r.prix_article, r.quantite,
                    (SELECT am.media_id FROM articles_medias am WHERE am.article_id = r.article_id AND am.role = 'principal'), r.code_externe
               FROM questions_reponses r JOIN modeles_etapes_questions m ON m.question_id = r.question_id AND m.modele_id = ?1
               LEFT JOIN articles a ON a.id = r.article_id
              WHERE a.id IS NULL OR a.statut <> 'archive'
              ORDER BY r.ordre, r.id",
        )?;
        let lignes = stmt.query_map([modele_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, bool>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, Option<i64>>(7)?,
                r.get::<_, Option<i64>>(8)?,
                r.get::<_, Option<i64>>(9)?,
                r.get::<_, i64>(10)?,
                (r.get::<_, bool>(11)?, r.get::<_, Option<String>>(12)?, r.get::<_, Option<i64>>(13)?, r.get::<_, Option<String>>(14)?),
            ))
        })?;
        // Une réponse dont l'article est archivé n'est plus proposée (étape G1).
        for l in lignes {
            let (id, question, code, libelle, description, par_defaut, disponible_si, article, bareme, media, delai, (prix_article, quantite, image_article, code_externe)) = l?;
            let (bareme_article, de_serie) = reglages_reponses.get(&id).copied().unwrap_or((None, false));
            // Liste blanche de l'article : seules les réponses réglées pour lui.
            if reglages.get(&question).is_some_and(|r| r.3) && !reglages_reponses.contains_key(&id) {
                continue;
            }
            reponses.entry(question).or_default().push(Reponse {
                code,
                libelle,
                description,
                par_defaut,
                disponible_si,
                article_id: article,
                bareme_id: bareme_article.or(bareme),
                prix_article: prix_article && bareme_article.is_none(),
                quantite: quantite.filter(|q| !q.trim().is_empty()),
                // Vignette : l'image de la réponse, sinon l'image principale de son article.
                media_id: media.or(image_article),
                delai,
                de_serie,
                variables: variables_reponses.remove(&id).unwrap_or_default(),
                code_externe,
            });
        }
    }

    let mut questions = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT q.id, m.etape_id, q.code, q.type, q.libelle, q.aide, q.exemple, q.obligatoire, q.obligatoire_si, q.visible_si,
                    q.validation, q.choix_min, q.choix_max, u.code, q.valeur_min, q.valeur_max, q.pas, q.valeur_defaut,
                    q.imprimer_devis, q.libelle_devis, q.reponses_si, q.valeurs_standard, q.valeurs_exactes
               FROM modeles_etapes_questions m
               JOIN questions q ON q.id = m.question_id
               JOIN modeles_etapes e ON e.id = m.etape_id
               LEFT JOIN unites u ON u.id = q.unite_id
              WHERE m.modele_id = ?1
              ORDER BY e.ordre, e.id, m.ordre, q.id",
        )?;
        let lignes = stmt.query_map([modele_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                Question {
                    code: String::new(),
                    type_question: TypeQuestion::Texte,
                    libelle: r.get(4)?,
                    aide: r.get(5)?,
                    exemple: r.get(6)?,
                    obligatoire: r.get(7)?,
                    obligatoire_si: r.get(8)?,
                    visible_si: r.get(9)?,
                    validation: r.get(10)?,
                    choix_min: r.get(11)?,
                    choix_max: r.get(12)?,
                    unite: r.get(13)?,
                    valeur_min: r.get(14)?,
                    valeur_max: r.get(15)?,
                    pas: r.get(16)?,
                    valeur_defaut: r.get(17)?,
                    imprimer_devis: r.get(18)?,
                    libelle_devis: r.get(19)?,
                    reponses_si: r.get::<_, Option<String>>(20)?.filter(|t| !t.trim().is_empty()),
                    reponses: Vec::new(),
                    etape: 0,
                    standards: Vec::new(),
                    exactes: false,
                },
                (r.get::<_, Option<String>>(21)?, r.get::<_, bool>(22)?),
            ))
        })?;
        for l in lignes {
            let (id, etape, code, genre, mut q, (standards_question, exactes_question)) = l?;
            q.type_question = TypeQuestion::parse(&genre).ok_or_else(|| AppError::validation("questions", tr!("Type de question inconnu : {type_question}.", type_question = genre)))?;
            q.code = code;
            q.etape = rang_etape.get(&etape).copied().unwrap_or(0);
            if let Some((min, max, defaut, _)) = reglages.get(&id) {
                q.valeur_min = min.or(q.valeur_min);
                q.valeur_max = max.or(q.valeur_max);
                q.valeur_defaut = defaut.clone().or(q.valeur_defaut.take());
            }
            q.reponses = reponses.remove(&id).unwrap_or_default();
            if q.type_question == TypeQuestion::Nombre {
                let (standards_art, exactes_art) = standards_article.remove(&id).unwrap_or_default();
                q.standards = match standards_art.as_deref().or(standards_question.as_deref()) {
                    Some(json) => valeurs_standard(json),
                    None => limites_grille.get(&q.code).cloned().unwrap_or_default(),
                };
                q.exactes = exactes_art.unwrap_or(exactes_question) && !q.standards.is_empty();
            }
            questions.push(q);
        }
    }

    let regles: Vec<RegleConfiguration> = conn
        .prepare(
            "SELECT nom, condition, action, cible, expression, message FROM regles
              WHERE evenement = 'configuration' AND actif = 1
                AND (modele_configuration_id = ?1 OR (?2 AND modele_configuration_id IS NULL))
              ORDER BY priorite DESC, id",
        )?
        .query_map(rusqlite::params![modele_id, racine], |r| {
            Ok((r.get::<_, String>(0)?, r.get(1)?, r.get::<_, String>(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
        })?
        .filter_map(|l| match l {
            Ok((nom, condition, action, cible, expression, message)) => ActionConfiguration::parse(&action)
                .map(|action| Ok(RegleConfiguration { nom, condition, action, cible, expression, message })),
            Err(e) => Some(Err(e)),
        })
        .collect::<rusqlite::Result<_>>()?;

    let mut valeurs_article: HashMap<String, String> = HashMap::new();
    if let Some(a) = article_id {
        let mut stmt = conn.prepare("SELECT x.code, v.valeur FROM articles_variables v JOIN variables x ON x.id = v.variable_id WHERE v.article_id = ?1")?;
        for l in stmt.query_map([a], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (c, v) = l?;
            valeurs_article.insert(c, v);
        }
    }
    let variables: Vec<Variable> = conn
        .prepare(
            "SELECT code, type, valeur_defaut, expression FROM variables
              WHERE catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre') ORDER BY id",
        )?
        .query_map([], |r| {
            Ok(Variable { code: r.get(0)?, type_donnee: r.get(1)?, valeur_defaut: r.get(2)?, expression: r.get(3)?, valeur_article: None })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .map(|mut v| {
            v.valeur_article = valeurs_article.remove(&v.code);
            v
        })
        .collect();

    let lus: Vec<(String, String, i64, Option<i64>, i64, Option<i64>, Option<String>, i64)> = conn
        .prepare(
            "SELECT code, libelle, modele_enfant_id, article_id, nombre_min, nombre_max, expression_nombre, ordre
               FROM modeles_sous_produits WHERE modele_id = ?1 ORDER BY ordre, id",
        )?
        .query_map([modele_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut sous_produits = Vec::new();
    for (code, libelle, enfant, article, nombre_min, nombre_max, expression_nombre, ordre) in lus {
        // Réglages de l'enfant : son article, sinon celui du produit.
        let modele = charger_avec(conn, enfant, article.or(article_id), false, pile)?;
        sous_produits.push(SousProduit { code, libelle, modele, article_id: article, nombre_min, nombre_max, expression_nombre, ordre });
    }
    pile.pop();

    Ok(ModeleCharge {
        id: modele_id,
        code,
        nom,
        texte_devis,
        dessin: if dessin == "menuiserie" { TypeDessin::Menuiserie } else { TypeDessin::Aucun },
        etapes: etapes_lues.into_iter().map(|(_, e)| e).collect(),
        questions,
        sous_produits,
        regles,
        variables,
        gabarit_code,
        imprimer_code,
    })
}
