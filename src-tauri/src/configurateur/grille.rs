//! Prix d'un article configurable selon ses dimensions (étape C6b-2) : un tableau largeur ×
//! hauteur à limites « jusqu'à » (≤ 800, ≤ 1 200…), écrit en grille de prix de vente de
//! l'article (une ligne par case : `largeur ≤ L`, `> L précédente`, idem pour la hauteur) ; une
//! case vide n'a pas de ligne (« sur demande »). Le coût : une formule (barème d'achat).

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
use crate::expression::Usage;

pub const NOM_GRILLE: &str = "Prix selon les dimensions";
pub const NOM_COUT: &str = "Coût selon les dimensions";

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

/// Grille de vente lue comme tableau : (barème, question largeur, question hauteur, limites, prix).
type Matrice = (i64, String, String, Vec<f64>, Vec<f64>, Vec<Vec<Option<i64>>>);

/// Lit une grille comme un tableau, si chaque ligne a un prix et des conditions « jusqu'à » (ou
/// « entre ») sur deux questions.
fn matrice(conn: &Connection, bareme: i64, grille: i64) -> Resultat<Option<Matrice>> {
    let lignes: Vec<(i64, Option<i64>, Option<String>, Option<i64>)> = conn
        .prepare("SELECT id, prix_base, formule, remise FROM grilles_prix_lignes WHERE grille_id = ?1 ORDER BY id")?
        .query_map([grille], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if lignes.is_empty() {
        return Ok(None);
    }
    let mut axes: Vec<String> = Vec::new();
    let mut cases: Vec<(f64, f64, i64)> = Vec::new();
    for (lid, prix, formule, remise) in lignes {
        let (Some(prix), None, None) = (prix, formule, remise) else { return Ok(None) };
        let conditions: Vec<(String, String, String, Option<String>)> = conn
            .prepare("SELECT operande, operateur, valeur, valeur_max FROM grilles_prix_conditions WHERE ligne_id = ?1 ORDER BY id")?
            .query_map([lid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut limites: Vec<(String, f64)> = Vec::new();
        for (operande, operateur, valeur, valeur_max) in conditions {
            if !axes.contains(&operande) {
                if axes.len() == 2 {
                    return Ok(None);
                }
                axes.push(operande.clone());
            }
            let limite = match operateur.as_str() {
                "entre" => valeur_max.as_deref().and_then(decimal),
                "inf_egal" => decimal(&valeur),
                "sup" | "sup_egal" => continue,
                _ => return Ok(None),
            };
            let Some(l) = limite else { return Ok(None) };
            limites.push((operande, l));
        }
        if axes.len() != 2 || limites.len() != 2 {
            return Ok(None);
        }
        let l = limites.iter().find(|(o, _)| *o == axes[0]).map(|x| x.1);
        let h = limites.iter().find(|(o, _)| *o == axes[1]).map(|x| x.1);
        let (Some(l), Some(h)) = (l, h) else { return Ok(None) };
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
        prix[j][i] = Some(p);
    }
    Ok(Some((bareme, axes[0].clone(), axes[1].clone(), largeurs, hauteurs, prix)))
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

/// Tableau de vente de l'article (le premier lisible), et ce qui empêche de lire les autres.
fn chercher(conn: &Connection, article_id: i64) -> Resultat<(Option<Matrice>, Option<String>)> {
    let mut autre = None;
    for (id, sorte, grille) in baremes(conn, article_id)? {
        let Some(g) = grille.filter(|_| sorte == "vente") else { continue };
        match matrice(conn, id, g)? {
            Some(m) => return Ok((Some(m), None)),
            None => {
                let nom: String = conn.query_row("SELECT nom FROM baremes WHERE id = ?1", [id], |r| r.get(0))?;
                autre = Some(format!(
                    "Le prix de cet article vient de la grille « {nom} », que ce tableau ne sait pas lire : modifiez-la dans la fiche de l'article."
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
        return erreur("articleId", "Cet article n'a pas de modèle de configuration.");
    };
    Ok(questions_de_l_arbre(conn, modele)?
        .into_iter()
        .filter(|q| q.3 == "nombre")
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
        Some((_, ql, qh, largeurs, hauteurs, prix)) => {
            (GrilleDimensions { question_largeur: ql, question_hauteur: qh, largeurs, hauteurs, prix, formule_cout }, true)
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
                return erreur(champ, "Choisissez une question de type nombre du modèle.");
            }
        }
        if g.question_largeur == g.question_hauteur {
            return erreur("questionHauteur", "Choisissez deux questions différentes.");
        }
        for (champ, limites) in [("largeurs", &g.largeurs), ("hauteurs", &g.hauteurs)] {
            if limites.is_empty() {
                return erreur(champ, "Indiquez au moins une limite.");
            }
            for (i, l) in limites.iter().enumerate() {
                if !l.is_finite() || *l <= 0.0 {
                    return erreur(format!("{champ}.{i}"), "Une limite est un nombre positif.");
                }
                if i > 0 && *l <= limites[i - 1] {
                    return erreur(format!("{champ}.{i}"), "Les limites vont en croissant.");
                }
            }
        }
        if g.prix.len() != g.hauteurs.len() || g.prix.iter().any(|ligne| ligne.len() != g.largeurs.len()) {
            return erreur("prix", "Le tableau n'a pas une case par largeur et par hauteur.");
        }
        for (j, ligne) in g.prix.iter().enumerate() {
            for (i, p) in ligne.iter().enumerate() {
                if p.is_some_and(|p| p < 0) {
                    return erreur(format!("prix.{j}.{i}"), "Un prix est positif ou nul.");
                }
            }
        }
    }
    let dico = controles::dictionnaire_large(tx)?;
    controles::formule(&dico, &g.formule_cout, Usage::FormuleGrille, "formuleCout")?;

    // Tableau : l'ancien est remplacé ; un tableau vide n'en laisse aucun.
    if let Some((ancien, ..)) = existante {
        detacher(tx, article_id, ancien)?;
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
                let Some(p) = p else { continue };
                let mut conditions = vec![condition(&g.question_largeur, "inf_egal", g.largeurs[i])];
                if i > 0 {
                    conditions.push(condition(&g.question_largeur, "sup", g.largeurs[i - 1]));
                }
                conditions.push(condition(&g.question_hauteur, "inf_egal", g.hauteurs[j]));
                if j > 0 {
                    conditions.push(condition(&g.question_hauteur, "sup", g.hauteurs[j - 1]));
                }
                lignes.push(SaisieLigneGrille { prix: Some(*p), conditions, ..Default::default() });
            }
        }
        lier(tx, article_id, &SaisieBareme { nom: Some(NOM_GRILLE.into()), sorte: SorteBareme::Vente, lignes, ..Default::default() })?;
    }
    // Coût : la formule seule remplace l'ancienne ; vide, il n'y en a plus.
    if let Some((ancien, _)) = cout(tx, article_id)? {
        detacher(tx, article_id, ancien)?;
    }
    if let Some(f) = texte(&g.formule_cout) {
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
    audit::tracer(tx, "article", article_id, ActionAudit::Modification, Some(&json!({ "champs": ["grille de prix"] })))?;
    Ok(())
}
