//! Formules du catalogue qui lisent un code (question, variable, sous-produit) ou qui comparent
//! une question à une réponse : garde-fous des renommages et des suppressions (étape C6b).

use rusqlite::Connection;

use super::texte;
use crate::error::Resultat;
use crate::expression::syntaxe::{parcourir, Genre};
use crate::expression::Expression;

/// Colonnes qui contiennent des formules ; `true` : un modèle de texte (parties `{…}`).
pub const COLONNES: &[(&str, &str, bool)] = &[
    ("regles", "condition", false),
    ("regles", "expression", false),
    ("regles", "message", true),
    ("grilles_prix_conditions", "operande", false),
    ("grilles_prix_lignes", "formule", false),
    ("articles_eco_contributions", "expression_montant", false),
    ("articles_composants", "expression_quantite", false),
    ("articles_composants", "inclure_si", false),
    ("variables", "expression", false),
    ("modeles_sous_produits", "expression_nombre", false),
    ("questions", "visible_si", false),
    ("questions", "obligatoire_si", false),
    ("questions", "validation", false),
    ("questions", "reponses_si", false),
    ("questions_reponses", "disponible_si", false),
    ("questions_reponses", "quantite", false),
    ("modeles_configuration", "texte_devis", true),
];

/// Toutes les formules du catalogue : (texte tel qu'enregistré, formule analysée). Une formule
/// illisible est ignorée (elle sera signalée à son propre enregistrement).
fn formules(conn: &Connection) -> Resultat<Vec<(String, Expression)>> {
    formules_hors(conn, None, None)
}

/// Les formules du catalogue, hors celles du modèle `hors` (ses règles, son texte, le nombre de
/// ses sous-produits : elles sont revérifiées quand il s'enregistre). Avec `emplacement`, les
/// formules des autres modèles qui ont leur propre emplacement de ce code sont laissées aussi :
/// elles lisent le leur (audit).
fn formules_hors(conn: &Connection, hors: Option<i64>, emplacement: Option<&str>) -> Resultat<Vec<(String, Expression)>> {
    let mut liste = Vec::new();
    let proprietaires = match (hors, emplacement) {
        (Some(m), Some(c)) => format!("(SELECT modele_id FROM modeles_sous_produits WHERE code = '{}' AND modele_id <> {m})", c.replace('\'', "''")),
        _ => "(SELECT NULL WHERE 0)".to_string(),
    };
    for (table, colonne, modele) in COLONNES {
        let filtre = match (hors, *table) {
            (Some(m), "regles") => format!(
                " AND modele_configuration_id IS NOT {m} AND (modele_configuration_id IS NULL OR modele_configuration_id NOT IN {proprietaires})"
            ),
            (Some(m), "modeles_configuration") => format!(" AND id <> {m} AND id NOT IN {proprietaires}"),
            (Some(m), "modeles_sous_produits") => format!(" AND modele_id <> {m} AND modele_id NOT IN {proprietaires}"),
            _ => String::new(),
        };
        let mut stmt = conn.prepare(&format!("SELECT {colonne} FROM {table} WHERE {colonne} IS NOT NULL AND trim({colonne}) <> ''{filtre}"))?;
        for t in stmt.query_map([], |r| r.get::<_, String>(0))? {
            let t = t?;
            let parties = if *modele { texte::parties(&t).unwrap_or_default() } else { vec![t.clone()] };
            for p in parties {
                if let Ok(e) = Expression::analyser(&p) {
                    liste.push((t.clone(), e));
                }
            }
        }
    }
    Ok(liste)
}

/// La référence lit-elle ce code ? `code`, `parent.code`, `slot[].code`, `code[]` (sous-produit),
/// `code.propriete` (propriété de l'article choisi par la réponse), `montant.code` (plus-value
/// de la question, règles « ajuster le prix », étape U3).
fn lit(reference: &str, code: &str) -> bool {
    reference == code
        || reference == format!("parent.{code}")
        || reference == format!("montant.{code}")
        || reference.ends_with(&format!("[].{code}"))
        || reference == format!("{code}[]")
        || reference.starts_with(&format!("{code}[]."))
        || reference.starts_with(&format!("{code}."))
}

/// Une référence du texte (formule, ou modèle de texte avec ses parties `{…}`) répond-elle au
/// critère ?
pub fn texte_lit_si(t: &str, modele_texte: bool, critere: impl Fn(&str) -> bool) -> bool {
    let parties = if modele_texte { texte::parties(t).unwrap_or_default() } else { vec![t.to_string()] };
    parties.iter().any(|p| Expression::analyser(p).is_ok_and(|e| e.references().iter().any(|r| critere(r))))
}

/// Lecture directe d'une question par une formule de son modèle : `q`, `q.propriete`,
/// `montant.q` (pas `parent.q`, ni `emplacement[].q` qui lisent un autre modèle).
pub fn lit_directement(reference: &str, code: &str) -> bool {
    reference == code || reference == format!("montant.{code}") || reference.starts_with(&format!("{code}."))
}

/// Formules (textes, sans doublon) qui lisent le code.
/// Devis et commandes encore modifiables, et cas de test, qui gardent une configuration d'un
/// produit de ces modèles (ou d'un modèle qui les contient en sous-produit) : leurs réponses
/// sont rangées par code (décision du 2026-12-15 : un renommage est alors refusé). Quatre au plus.
pub fn configurations_enregistrees(conn: &Connection, modeles: &[i64]) -> Resultat<Vec<String>> {
    if modeles.is_empty() {
        return Ok(Vec::new());
    }
    let ids = modeles.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    Ok(conn
        .prepare(&format!(
            "WITH RECURSIVE m(id) AS (SELECT id FROM modeles_configuration WHERE id IN ({ids})
                 UNION SELECT s.modele_id FROM modeles_sous_produits s JOIN m ON s.modele_enfant_id = m.id)
             SELECT * FROM (
               SELECT DISTINCT CASE d.type WHEN 'devis' THEN 'le devis ' WHEN 'commande_client' THEN 'la commande '
                        WHEN 'facture' THEN 'la facture ' ELSE 'le bon de livraison ' END || coalesce(d.numero, 'brouillon')
                 FROM documents_vente_lignes l JOIN documents_vente d ON d.id = l.document_id LEFT JOIN articles a ON a.id = l.article_id
                WHERE l.configuration IS NOT NULL
                  AND (a.modele_configuration_id IN (SELECT id FROM m) OR json_extract(l.configuration, '$.modele.id') IN (SELECT id FROM m))
                  -- Documents qui peuvent encore être reconfigurés (relecture : brouillons de facture
                  -- et de bon de livraison compris).
                  AND ((d.type = 'devis' AND d.etat IN ('en_cours', 'en_attente')) OR (d.type = 'commande_client' AND d.etat = 'en_cours')
                       OR (d.type IN ('facture', 'bon_livraison') AND d.etat = 'brouillon'))
               UNION ALL
               SELECT DISTINCT 'le cas de test « ' || c.nom || ' »' FROM modeles_cas_test c WHERE c.modele_id IN (SELECT id FROM m))
             LIMIT 4"
        ))?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn references_a(conn: &Connection, code: &str) -> Resultat<Vec<String>> {
    references_hors_modele(conn, code, None)
}

/// Formules qui lisent le code, hors celles du modèle `hors`.
pub fn references_hors_modele(conn: &Connection, code: &str, hors: Option<i64>) -> Resultat<Vec<String>> {
    let mut textes: Vec<String> = Vec::new();
    for (t, e) in formules_hors(conn, hors, hors.map(|_| code))? {
        if e.references().iter().any(|r| lit(r, code)) && !textes.contains(&t) {
            textes.push(t);
        }
    }
    Ok(textes)
}

/// Formules qui lisent la question et contiennent le texte de la réponse (`essence = 'meleze'`,
/// `IN ('fixe', …)`), et conditions de grilles de prix sur la question et cette valeur.
pub fn litteraux_de(conn: &Connection, question: &str, reponse: &str) -> Resultat<Vec<String>> {
    let mut textes: Vec<String> = Vec::new();
    for (t, e) in formules(conn)? {
        if !e.references().iter().any(|r| lit(r, question)) {
            continue;
        }
        let mut trouve = false;
        parcourir(&e.racine, &mut |n| {
            if let Genre::Texte(s) = &n.genre {
                trouve |= s.eq_ignore_ascii_case(reponse);
            }
        });
        if trouve && !textes.contains(&t) {
            textes.push(t);
        }
    }
    let mut stmt = conn.prepare("SELECT valeur FROM grilles_prix_conditions WHERE operande = ?1")?;
    for v in stmt.query_map([question], |r| r.get::<_, String>(0))? {
        let v = v?;
        let dans_liste = serde_json::from_str::<Vec<String>>(&v).is_ok_and(|l| l.iter().any(|x| x.eq_ignore_ascii_case(reponse)));
        if v.trim().eq_ignore_ascii_case(reponse) || dans_liste {
            let t = format!("{question} = {v} (grille de prix)");
            if !textes.contains(&t) {
                textes.push(t);
            }
        }
    }
    Ok(textes)
}

/// Règles de modèle qui visent ce code (colonne `cible`, pas une formule) : question dont elles
/// fixent la réponse ou qu'elles montrent (`question`), ou article qu'elles ajoutent ou retirent
/// (audit : un renommage les cassait sans rien dire).
pub fn regles_visant(conn: &Connection, code: &str, question: bool) -> Resultat<Vec<String>> {
    let actions = if question { "('fixer_reponse', 'visibilite')" } else { "('ajouter_article', 'retirer_article')" };
    let liste = conn
        .prepare(&format!(
            "SELECT r.nom, coalesce(m.nom, '') FROM regles r LEFT JOIN modeles_configuration m ON m.id = r.modele_configuration_id
              WHERE r.action IN {actions} AND r.cible = ?1 COLLATE NOCASE ORDER BY m.nom, r.nom"
        ))?
        .query_map([code], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .map(|x| x.map(|(r, m)| if m.is_empty() { format!("règle « {r} »") } else { format!("règle « {r} » du modèle « {m} »") }))
        .collect::<rusqlite::Result<_>>()?;
    Ok(liste)
}

/// Ce qui choisit cette réponse par son code, hors formules : règles « fixer la réponse » de la
/// question dont le montant la nomme, et articles qui la prennent par défaut.
pub fn reponse_nommee(conn: &Connection, question: &str, reponse: &str) -> Resultat<Vec<String>> {
    let mut textes = Vec::new();
    let regles: Vec<(String, String)> = conn
        .prepare("SELECT nom, expression FROM regles WHERE action = 'fixer_reponse' AND cible = ?1 COLLATE NOCASE AND expression IS NOT NULL")?
        .query_map([question], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (nom, t) in regles {
        let Ok(e) = Expression::analyser(&t) else { continue };
        let mut trouve = false;
        parcourir(&e.racine, &mut |n| {
            if let Genre::Texte(s) = &n.genre {
                trouve |= s.eq_ignore_ascii_case(reponse);
            }
        });
        if trouve {
            textes.push(format!("règle « {nom} » ({t})"));
        }
    }
    let defauts: Vec<(String, String)> = conn
        .prepare(
            "SELECT a.code, aq.valeur_defaut FROM articles_questions aq JOIN questions q ON q.id = aq.question_id JOIN articles a ON a.id = aq.article_id
              WHERE q.code = ?1 COLLATE NOCASE AND aq.valeur_defaut IS NOT NULL",
        )?
        .query_map([question], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (article, v) in defauts {
        let dans_liste = serde_json::from_str::<Vec<String>>(&v).is_ok_and(|l| l.iter().any(|x| x.eq_ignore_ascii_case(reponse)));
        // Choix multiple : « a;b » (sixième audit : seul le texte entier était comparé).
        let dans_choix = v.split(';').any(|x| x.trim().eq_ignore_ascii_case(reponse));
        if v.trim().eq_ignore_ascii_case(reponse) || dans_liste || dans_choix {
            textes.push(format!("réponse par défaut de l'article « {article} »"));
        }
    }
    Ok(textes)
}

/// Message de refus : combien de formules, et un exemple.
pub fn message(quoi: &str, usages: &[String], action: &str) -> String {
    let exemple = usages.first().map(|u| format!(" (par exemple : {u})")).unwrap_or_default();
    format!("{quoi} est utilisée par {} formule(s){exemple} : {action} impossible tant qu'elles l'utilisent.", usages.len())
}
