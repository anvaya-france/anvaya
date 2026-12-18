//! Contrôles communs à l'administration du configurateur (étape C6b) : formules et modèles
//! de texte vérifiés avec le dictionnaire, codes en minuscules construits à partir d'un libellé.

use rusqlite::{Connection, OptionalExtension, Transaction};

use super::texte;
use crate::catalogue::catalogue_propre;
use crate::commun::saisie::code_depuis_nom;
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::expression::{self, refus_code, Dictionnaire, Expression, TypeExpr, Usage};

/// Dictionnaire d'une question ou d'une variable (partagées entre modèles) : le catalogue, plus
/// les codes de sous-produits de tous les modèles.
pub fn dictionnaire_large(conn: &Connection) -> Resultat<Dictionnaire> {
    let mut d = Dictionnaire::du_catalogue(conn, catalogue_propre(conn)?, None)?;
    let mut stmt = conn.prepare("SELECT DISTINCT code FROM modeles_sous_produits")?;
    for c in stmt.query_map([], |r| r.get::<_, String>(0))? {
        d.sous_produits.insert(c?);
    }
    Ok(d)
}

/// Texte renseigné (sans espaces autour), sinon vide.
pub fn texte(t: &Option<String>) -> Option<String> {
    t.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(String::from)
}

/// Vérifie une formule facultative ; l'erreur va sous `champ`. Renvoie le type du résultat.
pub fn formule(dico: &Dictionnaire, t: &Option<String>, usage: Usage, champ: &str) -> Resultat<Option<TypeExpr>> {
    let Some(t) = texte(t) else { return Ok(None) };
    let e = Expression::analyser(&t).map_err(|e| AppError::validation(champ, e.message))?;
    let genre = expression::verifier(&e, usage, dico).map_err(|e| AppError::validation(champ, e.message))?;
    Ok(Some(genre))
}

/// Formule de prix d'une réponse : elle est calculée comme une ligne de tableau de prix, avec
/// les réponses et les dimensions de son produit, sans ses sous-produits ni les valeurs standard
/// (audit : `count(vantaux)` ou `est_standard(largeur)` y valaient 0 ou vrai, sans rien dire).
pub fn formule_prix_reponse(dico: &Dictionnaire, t: &Option<String>, champ: &str) -> Resultat<()> {
    let Some(t) = texte(t) else { return Ok(()) };
    let Ok(e) = Expression::analyser(&t) else { return Ok(()) };
    let mut refus: Option<String> = None;
    crate::expression::syntaxe::parcourir(&e.racine, &mut |n| {
        let motif = match &n.genre {
            // count(question à choix multiple) compte les réponses choisies : permis.
            crate::expression::syntaxe::Genre::Appel { nom, arguments, .. }
                if ["count", "sum", "min", "max"].contains(&nom.as_str())
                    && !matches!(arguments.first().map(|a| &a.genre), Some(crate::expression::syntaxe::Genre::Reference(r))
                        if r.index.is_none() && r.champ.is_none() && dico.questions.contains_key(&r.racine)) =>
            {
                Some(tr!(
                    "Le prix d'une réponse ne voit que les réponses et les dimensions de son produit : {fonction}() compte les sous-produits. Utilisez plutôt une règle « Ajuster le prix » du modèle.",
                    fonction = nom
                ))
            }
            crate::expression::syntaxe::Genre::Appel { nom, .. } if nom == "est_standard" || nom.starts_with("standard_") => {
                Some(tr!(
                    "Le prix d'une réponse ne voit que les réponses et les dimensions de son produit : {fonction}() lit les valeurs standard. Utilisez plutôt une règle « Ajuster le prix » du modèle.",
                    fonction = nom
                ))
            }
            crate::expression::syntaxe::Genre::Reference(r) if r.index.is_some() || dico.sous_produits.contains(&r.racine) => {
                Some(tr!(
                    "Le prix d'une réponse ne voit que les réponses et les dimensions de son produit : « {code} » est un sous-produit. Utilisez plutôt une règle « Ajuster le prix » du modèle.",
                    code = r.racine
                ))
            }
            _ => None,
        };
        if refus.is_none() {
            refus = motif;
        }
    });
    match refus {
        Some(m) => Err(AppError::validation(champ, m)),
        None => Ok(()),
    }
}

/// Vérifie un modèle de texte : accolades, puis chaque partie `{…}`.
pub fn modele_texte(dico: &Dictionnaire, t: &Option<String>, champ: &str) -> Resultat<()> {
    let Some(t) = texte(t) else { return Ok(()) };
    for p in texte::parties(&t).map_err(|m| AppError::validation(champ, m))? {
        // La partie citée avec ses accolades, telle qu'écrite dans le modèle de texte.
        let partie = format!("{{{p}}}");
        let e = Expression::analyser(&p).map_err(|e| AppError::validation(champ, tr!("{partie} : {message}", partie = partie, message = e.message)))?;
        expression::verifier(&e, Usage::Valeur, dico)
            .map_err(|e| AppError::validation(champ, tr!("{partie} : {message}", partie = partie, message = e.message)))?;
    }
    Ok(())
}

/// Code en minuscules (questions, variables, sous-produits, étapes) construit à partir d'un
/// libellé ; préfixé quand il commence par un chiffre ou est un mot réservé.
pub fn code_minuscule(libelle: &str, prefixe: &str, mut pris: impl FnMut(&str) -> Resultat<bool>) -> Resultat<String> {
    let minuscule = |c: &str| {
        let m = c.to_lowercase();
        if refus_code(&m).is_some() {
            format!("{prefixe}_{m}")
        } else {
            m
        }
    };
    let code = code_depuis_nom(libelle, 30, prefixe, |c| pris(&minuscule(c)))?;
    Ok(minuscule(&code))
}

/// Code saisi en minuscules : format et mot réservé.
pub fn code_valide(code: &str, champ: &str) -> Resultat<()> {
    match refus_code(code) {
        Some(m) => Err(AppError::validation(champ, m)),
        None => Ok(()),
    }
}

/// Le code est-il celui d'une question, d'une variable ou d'un sous-produit (autre que l'élément
/// enregistré) ? Le message à afficher.
pub fn code_occupe(conn: &Connection, code: &str, sauf_question: Option<i64>, sauf_variable: Option<i64>) -> Resultat<Option<String>> {
    let question: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM questions WHERE code = ?1 AND id IS NOT ?2 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre'))",
        rusqlite::params![code, sauf_question],
        |r| r.get(0),
    )?;
    if question {
        return Ok(Some(tr!("« {code} » est déjà le code d'une question.", code = code)));
    }
    let variable: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM variables WHERE code = ?1 AND id IS NOT ?2 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre'))",
        rusqlite::params![code, sauf_variable],
        |r| r.get(0),
    )?;
    if variable {
        return Ok(Some(tr!("« {code} » est déjà le code d'une variable.", code = code)));
    }
    let sous_produit: Option<String> = rusqlite::OptionalExtension::optional(conn.query_row(
        "SELECT m.nom FROM modeles_sous_produits s JOIN modeles_configuration m ON m.id = s.modele_id WHERE s.code = ?1 LIMIT 1",
        [code],
        |r| r.get(0),
    ))?;
    Ok(sous_produit.map(|m| tr!("« {code} » est déjà le code d'un sous-produit (modèle « {modele} »).", code = code, modele = m)))
}

/// Supprime un barème (réponse, réglage d'article, grille) s'il ne sert à rien d'autre.
pub fn supprimer_bareme(tx: &Transaction<'_>, bareme: i64) -> Resultat<()> {
    let utilise: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM articles_baremes WHERE bareme_id = ?1)
             OR EXISTS (SELECT 1 FROM regles WHERE bareme_id = ?1)
             OR EXISTS (SELECT 1 FROM questions_reponses WHERE bareme_id = ?1)
             OR EXISTS (SELECT 1 FROM articles_questions_reponses WHERE bareme_id = ?1)",
        [bareme],
        |r| r.get(0),
    )?;
    if !utilise {
        let grille: Option<i64> = tx.query_row("SELECT grille_id FROM baremes WHERE id = ?1", [bareme], |r| r.get(0)).optional()?.flatten();
        tx.execute("DELETE FROM baremes WHERE id = ?1", [bareme])?;
        if let Some(g) = grille {
            tx.execute("DELETE FROM grilles_prix WHERE id = ?1", [g])?;
        }
    }
    Ok(())
}
