//! Prix d'un article configurable selon ses dimensions (étape C6b-2) : un tableau largeur ×
//! hauteur écrit en grille de prix de vente de l'article, une ligne par case ; une case vide
//! n'a pas de ligne (« sur demande »). Le coût : une formule (barème d'achat).
//!
//! Lecture du tableau (étape U3), déduite des opérateurs des lignes :
//! - cote supérieure : limites « jusqu'à » (`largeur ≤ L`, `> L précédente`) ;
//! - cote inférieure : limites « à partir de » (`largeur ≥ L`, `< L suivante`) ;
//! - valeurs exactes : seulement les limites (`largeur = L`).

use std::collections::BTreeSet;

use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
use rust_decimal::Decimal;
use rusqlite::{Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::controles::{self, texte};
use super::reglages::questions_de_l_arbre;
use crate::catalogue::model::{SaisieBareme, SaisieConditionGrille, SaisieLigneGrille};
use crate::catalogue::repo;
use crate::catalogue::tarification::SorteBareme;
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::expression::Usage;

pub const NOM_GRILLE: &str = "Prix selon les dimensions";
pub const NOM_COUT: &str = "Coût selon les dimensions";

/// Limites (largeurs, hauteurs) d'un tableau de prix au plus.
pub const LIMITES_MAX: usize = 100;

/// Comment une valeur trouve sa colonne (ou sa ligne) dans le tableau (étape U3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lecture {
    /// La première limite au-dessus : « jusqu'à 800 ».
    #[default]
    Superieure,
    /// La dernière limite en dessous : « à partir de 800 » ; sous la première, sur demande.
    Inferieure,
    /// Seulement les limites elles-mêmes ; les autres valeurs sont sur demande.
    Exacte,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrilleDimensions {
    pub question_largeur: String,
    pub question_hauteur: String,
    /// Limites « jusqu'à », croissantes (unités des questions, mm d'ordinaire).
    pub largeurs: Vec<f64>,
    pub hauteurs: Vec<f64>,
    /// Une ligne par hauteur, une colonne par largeur ; 1/10 000 € HT ; vide : sur demande.
    pub prix: Vec<Vec<Option<i64>>>,
    pub formule_cout: Option<String>,
    #[serde(default)]
    pub lecture: Lecture,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionNombre {
    pub code: String,
    pub libelle: String,
    pub unite: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatGrille {
    pub article_id: i64,
    pub grille: GrilleDimensions,
    /// Un tableau est enregistré pour l'article.
    pub existe: bool,
    /// Questions de type nombre du modèle (largeur, hauteur…).
    pub questions: Vec<QuestionNombre>,
    /// La grille de vente de l'article a d'autres conditions : à modifier dans la fiche article.
    pub autre_grille: Option<String>,
}

fn erreur<T>(champ: impl Into<String>, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ.into(), message.into()))
}

fn decimal(t: &str) -> Option<f64> {
    super::etat::decimal(t).and_then(|d| d.to_f64())
}

/// Limite écrite dans une condition de grille (« 1200 », « 1200.5 »).
fn texte_limite(v: f64) -> String {
    Decimal::from_f64(v).map(|d| d.round_dp(6).normalize().to_string()).unwrap_or_else(|| v.to_string())
}

/// Grille de vente lue comme tableau : (barème, question largeur, question hauteur, limites,
/// prix, lecture).
type Matrice = (i64, String, String, Vec<f64>, Vec<f64>, Vec<Vec<Option<i64>>>, Lecture);

/// Formule d'une case vide du tableau : pas de prix, « sur demande ».
pub const CASE_VIDE: &str = "null";

/// Limite d'un axe dans les conditions d'une ligne, et la lecture qu'elle suppose : « jusqu'à »
/// (`inf_egal`, ou `entre` des anciennes grilles), « à partir de » (`sup_egal`), « égal ».
fn limite_axe(conditions: &[(String, String, String, Option<String>)], axe: &str) -> Option<(f64, Lecture)> {
    let de = |op: &str| conditions.iter().find(|c| c.0 == axe && c.1 == op);
    if let Some(c) = de("entre") {
        return c.3.as_deref().and_then(decimal).map(|l| (l, Lecture::Superieure));
    }
    if let Some(c) = de("inf_egal") {
        return decimal(&c.2).map(|l| (l, Lecture::Superieure));
    }
    if let Some(c) = de("sup_egal") {
        return decimal(&c.2).map(|l| (l, Lecture::Inferieure));
    }
    de("egal").and_then(|c| decimal(&c.2)).map(|l| (l, Lecture::Exacte))
}

/// Lit une grille comme un tableau, si chaque ligne a un prix et des conditions sur deux
/// questions, toutes dans la même lecture.
fn matrice(conn: &Connection, bareme: i64, grille: i64) -> Resultat<Option<Matrice>> {
    let lignes: Vec<(i64, Option<i64>, Option<String>, Option<i64>)> = conn
        .prepare("SELECT id, prix_base, formule, remise FROM grilles_prix_lignes WHERE grille_id = ?1 ORDER BY id")?
        .query_map([grille], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if lignes.is_empty() {
        return Ok(None);
    }
    let mut axes: Vec<String> = Vec::new();
    let mut cases: Vec<(f64, f64, Option<i64>)> = Vec::new();
    let mut lecture: Option<Lecture> = None;
    for (lid, prix, formule, remise) in lignes {
        // Une case vide est une ligne sans prix (`CASE_VIDE`) : elle garde ses limites.
        let prix = match (prix, formule.as_deref(), remise) {
            (Some(p), None, None) => Some(p),
            (None, Some(f), None) if f.trim() == CASE_VIDE => None,
            _ => return Ok(None),
        };
        let conditions: Vec<(String, String, String, Option<String>)> = conn
            .prepare("SELECT operande, operateur, valeur, valeur_max FROM grilles_prix_conditions WHERE ligne_id = ?1 ORDER BY id")?
            .query_map([lid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (operande, operateur, ..) in &conditions {
            if !["entre", "inf_egal", "sup", "sup_egal", "inf", "egal"].contains(&operateur.as_str()) {
                return Ok(None);
            }
            if !axes.contains(operande) {
                if axes.len() == 2 {
                    return Ok(None);
                }
                axes.push(operande.clone());
            }
        }
        if axes.len() != 2 {
            return Ok(None);
        }
        let (Some((l, ll)), Some((h, lh))) = (limite_axe(&conditions, &axes[0]), limite_axe(&conditions, &axes[1])) else { return Ok(None) };
        // Une seule lecture pour tout le tableau.
        if ll != lh || lecture.is_some_and(|x| x != ll) {
            return Ok(None);
        }
        lecture = Some(ll);
        cases.push((l, h, prix));
    }
    let tri = |v: BTreeSet<i64>| v.into_iter().map(|x| x as f64 / 1_000_000.0).collect::<Vec<f64>>();
    let cle = |x: f64| (x * 1_000_000.0).round() as i64;
    let largeurs = tri(cases.iter().map(|c| cle(c.0)).collect());
    let hauteurs = tri(cases.iter().map(|c| cle(c.1)).collect());
    let mut prix = vec![vec![None; largeurs.len()]; hauteurs.len()];
    for (l, h, p) in cases {
        let i = largeurs.iter().position(|x| cle(*x) == cle(l)).unwrap_or(0);
        let j = hauteurs.iter().position(|x| cle(*x) == cle(h)).unwrap_or(0);
        prix[j][i] = p;
    }
    Ok(Some((bareme, axes[0].clone(), axes[1].clone(), largeurs, hauteurs, prix, lecture.unwrap_or_default())))
}

/// Limites du tableau de l'article, par question : ses valeurs standard quand la question n'en
/// déclare pas (étape U3).
pub fn limites_par_question(conn: &Connection, article_id: i64) -> Resultat<Vec<(String, Vec<f64>)>> {
    Ok(match chercher(conn, article_id)?.0 {
        Some((_, ql, qh, largeurs, hauteurs, ..)) => vec![(ql, largeurs), (qh, hauteurs)],
        None => Vec::new(),
    })
}

/// Barèmes de l'article : (id, sorte, grille).
fn baremes(conn: &Connection, article_id: i64) -> Resultat<Vec<(i64, String, Option<i64>)>> {
    Ok(conn
        .prepare("SELECT b.id, b.sorte, b.grille_id FROM articles_baremes ab JOIN baremes b ON b.id = ab.bareme_id WHERE ab.article_id = ?1 ORDER BY b.id")?
        .query_map([article_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Barème d'achat « formule seule » de l'article : (id, formule).
fn cout(conn: &Connection, article_id: i64) -> Resultat<Option<(i64, String)>> {
    for (id, sorte, grille) in baremes(conn, article_id)? {
        let Some(g) = grille.filter(|_| sorte == "achat") else { continue };
        let lignes: Vec<(i64, Option<String>)> = conn
            .prepare("SELECT id, formule FROM grilles_prix_lignes WHERE grille_id = ?1")?
            .query_map([g], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        if let [(ligne, Some(f))] = lignes.as_slice() {
            let conditions: i64 = conn.query_row("SELECT count(*) FROM grilles_prix_conditions WHERE ligne_id = ?1", [ligne], |r| r.get(0))?;
            if conditions == 0 {
                return Ok(Some((id, f.clone())));
            }
        }
    }
    Ok(None)
}

/// Barèmes que le tableau de prix et la formule de coût représentent : le partage d'un modèle
/// écrit les autres à part.
pub(crate) fn baremes_representes(conn: &Connection, article_id: i64) -> Resultat<Vec<i64>> {
    let mut ids: Vec<i64> = bareme_du_tableau(conn, article_id)?.into_iter().collect();
    if let Some((id, _)) = cout(conn, article_id)? {
        ids.push(id);
    }
    Ok(ids)
}

/// Le barème que le tableau de prix lit et écrit.
pub(crate) fn bareme_du_tableau(conn: &Connection, article_id: i64) -> Resultat<Option<i64>> {
    Ok(chercher(conn, article_id)?.0.map(|m| m.0))
}

/// Tableau de vente de l'article (le premier lisible, celui en vigueur aujourd'hui d'abord :
/// audit, un tableau échu était modifié à la place du tarif du moment), et ce qui empêche de
/// lire les autres.
fn chercher(conn: &Connection, article_id: i64) -> Resultat<(Option<Matrice>, Option<String>)> {
    let mut autre = None;
    let aujourdhui = crate::ventes::repo::aujourd_hui();
    let mut liste = baremes(conn, article_id)?;
    let mut en_vigueur: std::collections::HashMap<i64, bool> = std::collections::HashMap::new();
    for (id, ..) in &liste {
        let (debut, fin): (Option<String>, Option<String>) = conn.query_row("SELECT debut, fin FROM baremes WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        en_vigueur.insert(*id, debut.is_none_or(|d| d <= aujourdhui) && fin.is_none_or(|f| f >= aujourdhui));
    }
    liste.sort_by_key(|(id, ..)| !en_vigueur.get(id).copied().unwrap_or(false));
    for (id, sorte, grille) in liste {
        let Some(g) = grille.filter(|_| sorte == "vente") else { continue };
        match matrice(conn, id, g)? {
            Some(m) => return Ok((Some(m), None)),
            None => {
                let nom: String = conn.query_row("SELECT nom FROM baremes WHERE id = ?1", [id], |r| r.get(0))?;
                autre = Some(tr!(
                    "Le prix de cet article vient de la grille « {nom} », que ce tableau ne sait pas lire : modifiez-la dans la fiche de l'article.",
                    nom = nom
                ));
            }
        }
    }
    Ok((None, autre))
}

fn questions_nombre(conn: &Connection, article_id: i64) -> Resultat<Vec<QuestionNombre>> {
    let modele: Option<i64> =
        conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [article_id], |r| r.get(0)).optional()?.flatten();
    let Some(modele) = modele else {
        return erreur("articleId", tr!("Cet article n'a pas de modèle de configuration."));
    };
    // Les questions du produit lui-même : le tableau se lit dans son contexte, sans les
    // réponses des sous-produits (sixième audit : un axe de sous-produit ne trouvait jamais
    // de prix).
    let propres: std::collections::HashSet<i64> = conn
        .prepare("SELECT question_id FROM modeles_etapes_questions WHERE modele_id = ?1")?
        .query_map([modele], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(questions_de_l_arbre(conn, modele)?
        .into_iter()
        .filter(|q| q.3 == "nombre" && propres.contains(&q.0))
        .map(|q| QuestionNombre { code: q.1, libelle: q.2, unite: q.4 })
        .collect())
}

pub fn lire(conn: &Connection, article_id: i64) -> Resultat<EtatGrille> {
    let questions = questions_nombre(conn, article_id)?;
    let (m, autre_grille) = chercher(conn, article_id)?;
    let formule_cout = cout(conn, article_id)?.map(|c| c.1);
    let defaut = |code: &str, rang: usize| {
        if questions.iter().any(|q| q.code == code) {
            code.to_string()
        } else {
            questions.get(rang).map(|q| q.code.clone()).unwrap_or_default()
        }
    };
    let (grille, existe) = match m {
        Some((_, ql, qh, largeurs, hauteurs, prix, lecture)) => {
            (GrilleDimensions { question_largeur: ql, question_hauteur: qh, largeurs, hauteurs, prix, formule_cout, lecture }, true)
        }
        None => (
            GrilleDimensions { question_largeur: defaut("largeur", 0), question_hauteur: defaut("hauteur", 1), formule_cout, ..Default::default() },
            false,
        ),
    };
    Ok(EtatGrille { article_id, grille, existe, questions, autre_grille })
}

/// Enregistre le tableau et la formule de coût ; renvoie l'état relu.
pub fn enregistrer(conn: &mut Connection, article_id: i64, g: GrilleDimensions) -> Resultat<EtatGrille> {
    let tx = conn.transaction()?;
    enregistrer_dans(&tx, article_id, &g)?;
    tx.commit()?;
    lire(conn, article_id)
}

fn detacher(tx: &Transaction<'_>, article_id: i64, bareme: i64) -> Resultat<()> {
    tx.execute("DELETE FROM articles_baremes WHERE article_id = ?1 AND bareme_id = ?2", [article_id, bareme])?;
    controles::supprimer_bareme(tx, bareme)
}

fn lier(tx: &Transaction<'_>, article_id: i64, bareme: &SaisieBareme) -> Resultat<()> {
    let id = repo::inserer_bareme(tx, bareme)?;
    tx.execute("INSERT INTO articles_baremes (article_id, bareme_id) VALUES (?1, ?2)", [article_id, id])?;
    Ok(())
}

pub(crate) fn enregistrer_dans(tx: &Transaction<'_>, article_id: i64, g: &GrilleDimensions) -> Resultat<()> {
    let questions = questions_nombre(tx, article_id)?;
    let (existante, autre) = chercher(tx, article_id)?;
    let vide = g.largeurs.is_empty() && g.hauteurs.is_empty();
    if !vide {
        if let Some(m) = autre.filter(|_| existante.is_none()) {
            return erreur("grille", m);
        }
        for (champ, code) in [("questionLargeur", &g.question_largeur), ("questionHauteur", &g.question_hauteur)] {
            if !questions.iter().any(|q| q.code == *code) {
                return erreur(champ, tr!("Choisissez une question de type nombre du modèle."));
            }
        }
        if g.question_largeur == g.question_hauteur {
            return erreur("questionHauteur", tr!("Choisissez deux questions différentes."));
        }
        for (champ, limites) in [("largeurs", &g.largeurs), ("hauteurs", &g.hauteurs)] {
            if limites.is_empty() {
                return erreur(champ, tr!("Indiquez au moins une limite."));
            }
            // Borné : un tableau venu d'un fichier de modèle pouvait compter des millions de cases
            // (sixième audit : mémoire épuisée, chaque évaluation relisait tout).
            if limites.len() > LIMITES_MAX {
                return erreur(champ, tr!("{limites_max} limites au plus.", limites_max = LIMITES_MAX));
            }
            for (i, l) in limites.iter().enumerate() {
                if !l.is_finite() || *l <= 0.0 || *l > 1e9 {
                    return erreur(format!("{champ}.{i}"), tr!("Une limite est un nombre positif, de moins d'un milliard."));
                }
                // Assez distinctes pour rester deux limites une fois relues (au millième).
                if i > 0 && *l - limites[i - 1] < 0.001 {
                    return erreur(format!("{champ}.{i}"), tr!("Les limites vont en croissant."));
                }
            }
        }
        if g.prix.len() != g.hauteurs.len() || g.prix.iter().any(|ligne| ligne.len() != g.largeurs.len()) {
            return erreur("prix", tr!("Le tableau n'a pas une case par largeur et par hauteur."));
        }
        for (j, ligne) in g.prix.iter().enumerate() {
            for (i, p) in ligne.iter().enumerate() {
                if p.is_some_and(|p| p < 0) {
                    return erreur(format!("prix.{j}.{i}"), tr!("Un prix est positif ou nul."));
                }
                if p.is_some_and(|p| p > 100_000_000_000_000) {
                    return erreur(format!("prix.{j}.{i}"), tr!("Un prix de moins de dix milliards d'euros."));
                }
            }
        }
    }
    let dico = controles::dictionnaire_large(tx)?;
    controles::formule(&dico, &g.formule_cout, Usage::FormuleGrille, "formuleCout")?;

    // Tableau : ses lignes sont réécrites dans son barème, qui garde ses réglages (dates,
    // prix minimum, type, « prix pour » : audit, ils disparaissaient) ; un tableau vide n'en
    // laisse aucun.
    let ancien = existante.map(|(b, ..)| b);
    if let (Some(b), true) = (ancien, vide) {
        detacher(tx, article_id, b)?;
    }
    if !vide {
        let condition = |operande: &str, operateur: &str, v: f64| SaisieConditionGrille {
            operande: operande.into(),
            operateur: operateur.into(),
            valeur: texte_limite(v),
            valeur_max: None,
        };
        let mut lignes = Vec::new();
        for (j, ligne) in g.prix.iter().enumerate() {
            for (i, p) in ligne.iter().enumerate() {
                let mut conditions = Vec::new();
                for (question, limites, k) in [(&g.question_largeur, &g.largeurs, i), (&g.question_hauteur, &g.hauteurs, j)] {
                    match g.lecture {
                        Lecture::Superieure => {
                            conditions.push(condition(question, "inf_egal", limites[k]));
                            if k > 0 {
                                conditions.push(condition(question, "sup", limites[k - 1]));
                            }
                        }
                        Lecture::Inferieure => {
                            conditions.push(condition(question, "sup_egal", limites[k]));
                            if k + 1 < limites.len() {
                                conditions.push(condition(question, "inf", limites[k + 1]));
                            }
                        }
                        Lecture::Exacte => conditions.push(condition(question, "egal", limites[k])),
                    }
                }
                // Case vide : une ligne sans prix, pour que la colonne ou la ligne entièrement
                // vides gardent leurs limites (audit de l'assistant : elles disparaissaient, et
                // la colonne voisine s'étendait à leurs tailles).
                lignes.push(match p {
                    Some(p) => SaisieLigneGrille { prix: Some(*p), conditions, ..Default::default() },
                    None => SaisieLigneGrille { formule: Some(CASE_VIDE.into()), conditions, ..Default::default() },
                });
            }
        }
        match ancien {
            Some(b) => {
                let grille: Option<i64> = tx.query_row("SELECT grille_id FROM baremes WHERE id = ?1", [b], |r| r.get(0))?;
                let grille = grille.ok_or_else(|| crate::error::AppError::base(tr!("Tableau de prix sans grille.")))?;
                tx.execute("DELETE FROM grilles_prix_lignes WHERE grille_id = ?1", [grille])?;
                repo::ecrire_lignes(tx, grille, &lignes)?;
            }
            None => lier(tx, article_id, &SaisieBareme { nom: Some(NOM_GRILLE.into()), sorte: SorteBareme::Vente, lignes, ..Default::default() })?,
        }
    }
    // Coût : la formule seule remplace l'ancienne, dans son barème (sixième audit : recréé à
    // chaque enregistrement, il changeait d'ordre et le modèle paraissait « modifié ») ; vide,
    // il n'y en a plus.
    match (cout(tx, article_id)?, texte(&g.formule_cout)) {
        (Some((_, ancienne)), Some(f)) if ancienne == f => {}
        (Some((bareme, _)), Some(f)) => {
            tx.execute(
                "UPDATE grilles_prix_lignes SET formule = ?1 WHERE grille_id = (SELECT grille_id FROM baremes WHERE id = ?2)",
                rusqlite::params![f, bareme],
            )?;
        }
        (Some((bareme, _)), None) => detacher(tx, article_id, bareme)?,
        (None, Some(f)) => {
            lier(
                tx,
                article_id,
                &SaisieBareme {
                    nom: Some(NOM_COUT.into()),
                    sorte: SorteBareme::Achat,
                    lignes: vec![SaisieLigneGrille { formule: Some(f), ..Default::default() }],
                    ..Default::default()
                },
            )?;
        }
        (None, None) => {}
    }
    audit::tracer(tx, "article", article_id, ActionAudit::Modification, Some(&json!({ "champs": ["grille de prix"] })))?; // i18n-ignorer : donnée (journal d'audit)
    Ok(())
}
