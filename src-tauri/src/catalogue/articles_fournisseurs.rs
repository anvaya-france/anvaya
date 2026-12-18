//! Articles d'un catalogue fournisseur (étape C5a) : recherche paginée côté serveur (un
//! catalogue peut compter des dizaines de milliers d'articles), fiche en lecture seule avec
//! l'explication du prix. Seule la page affichée est évaluée.

use rusqlite::{params_from_iter, types::Value, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::catalogues;
use super::tarif_fournisseur::{ArticleSource, PrixFournisseur, TarifsFournisseurs};
use crate::tr;
use crate::db::Db;
use crate::error::{AppError, Resultat};

/// Taille de page maximale.
const TAILLE_MAX: i64 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriArticles {
    #[default]
    Code,
    Designation,
    PrixPublic,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RechercheArticles {
    #[serde(default)]
    pub texte: String,
    /// Famille (et ses sous-familles).
    #[serde(default)]
    pub famille_id: Option<i64>,
    /// Articles sans famille seulement.
    #[serde(default)]
    pub sans_famille: bool,
    #[serde(default)]
    pub inclure_archives: bool,
    #[serde(default)]
    pub tri: TriArticles,
    /// Ordre décroissant.
    #[serde(default)]
    pub decroissant: bool,
    /// À partir de 0.
    #[serde(default)]
    pub page: i64,
    #[serde(default)]
    pub taille: i64,
}

/// Un article dans la liste d'un catalogue fournisseur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleFournisseur {
    pub id: i64,
    pub code: String,
    pub designation: String,
    pub famille_id: Option<i64>,
    pub famille: Option<String>,
    pub unite: String,
    pub marque: Option<String>,
    pub ean: Option<String>,
    /// actif, fin_de_vie, arrete.
    pub etat: String,
    pub archive: bool,
    pub prix: PrixFournisseur,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageArticles {
    pub articles: Vec<ArticleFournisseur>,
    pub total: i64,
    pub page: i64,
    pub taille: i64,
}

/// Fiche d'un article importé.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FicheArticleFournisseur {
    #[serde(flatten)]
    pub article: ArticleFournisseur,
    pub catalogue_id: i64,
    pub catalogue: String,
    pub fournisseur_id: i64,
    pub fournisseur: String,
    pub description: Option<String>,
    pub reference_fabricant: Option<String>,
    pub prix_fichier: Option<i64>,
    pub quantite_prix: i64,
    pub date_prix: Option<String>,
    pub taux_tva: Option<String>,
    /// Comptes de vente et d'achat retenus (famille liée, sinon nature), et leur origine.
    pub compte_vente: Option<String>,
    pub compte_achat: Option<String>,
    pub origine_comptes: Option<String>,
    pub modifie_le: String,
    /// Ouvrages de « Mes articles » qui l'utilisent (étape C5b).
    pub utilise_dans: Vec<super::model::OuvrageUtilisateur>,
}

/// Échappe un mot pour LIKE (… ESCAPE '\').
fn motif(mot: &str) -> String {
    let echappe: String = mot.chars().flat_map(|c| if matches!(c, '%' | '_' | '\\') { vec!['\\', c] } else { vec![c] }).collect();
    format!("%{echappe}%")
}

type LigneBrute = (i64, String, String, Option<i64>, String, Option<String>, Option<String>, String, bool, Option<i64>, Option<i64>);

const SELECT: &str = "SELECT a.id, a.code, a.designation, a.famille_id, u.code, i.marque, a.code_barre, coalesce(i.etat, 'actif'),
                              a.statut = 'archive', a.prix_vente, a.taux_tva_id
                         FROM articles a
                         JOIN unites u ON u.id = a.unite_id
                         LEFT JOIN articles_importes i ON i.article_id = a.id";

fn ligne(r: &rusqlite::Row<'_>) -> rusqlite::Result<LigneBrute> {
    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?))
}

fn evaluer(tarifs: &TarifsFournisseurs, catalogue_id: i64, b: LigneBrute) -> ArticleFournisseur {
    let (id, code, designation, famille_id, unite, marque, ean, etat, archive, prix_vente, taux_tva_id) = b;
    ArticleFournisseur {
        prix: tarifs.evaluer(&ArticleSource { catalogue_id, famille_id, prix_public: prix_vente, taux_tva_id }),
        famille: famille_id.map(|f| tarifs.chemin(f)),
        id,
        code,
        designation,
        famille_id,
        unite,
        marque,
        ean,
        etat,
        archive,
    }
}

/// Une page d'articles d'un catalogue fournisseur.
pub fn chercher(conn: &Connection, catalogue_id: i64, r: &RechercheArticles) -> Resultat<PageArticles> {
    catalogues::lire(conn, catalogue_id)?;
    let taille = if r.taille <= 0 { 50 } else { r.taille.min(TAILLE_MAX) };
    let page = r.page.max(0);
    let mut conditions = vec!["a.catalogue_id = ?".to_string()];
    let mut valeurs: Vec<Value> = vec![Value::Integer(catalogue_id)];
    if !r.inclure_archives {
        conditions.push("a.statut <> 'archive'".into());
    }
    for mot in super::import::valeurs::recherche(&[&r.texte]).split_whitespace() {
        conditions.push("coalesce(i.recherche, lower(a.code || ' ' || a.designation)) LIKE ? ESCAPE '\\'".into());
        valeurs.push(Value::Text(motif(mot)));
    }
    if r.sans_famille {
        conditions.push("a.famille_id IS NULL".into()); // i18n-ignorer : SQL
    } else if let Some(f) = r.famille_id {
        conditions.push(
            "a.famille_id IN (WITH RECURSIVE sous(id) AS (SELECT ? UNION ALL SELECT f.id FROM familles_articles f JOIN sous s ON f.parent_id = s.id)
                              SELECT id FROM sous)"
                .into(),
        );
        valeurs.push(Value::Integer(f));
    }
    let filtre = conditions.join(" AND ");
    let total: i64 = conn.query_row(
        &format!("SELECT count(*) FROM articles a LEFT JOIN articles_importes i ON i.article_id = a.id WHERE {filtre}"),
        params_from_iter(valeurs.iter()),
        |r| r.get(0),
    )?;
    let ordre = match r.tri {
        TriArticles::Code => "a.code",
        TriArticles::Designation => "a.designation COLLATE NOCASE", // i18n-ignorer : SQL
        TriArticles::PrixPublic => "a.prix_vente",
    };
    let sens = if r.decroissant { "DESC" } else { "ASC" };
    let mut stmt = conn.prepare(&format!("{SELECT} WHERE {filtre} ORDER BY {ordre} {sens}, a.id LIMIT {taille} OFFSET {}", page * taille))?;
    let brutes = stmt.query_map(params_from_iter(valeurs.iter()), ligne)?.collect::<rusqlite::Result<Vec<_>>>()?;
    let tarifs = TarifsFournisseurs::charger(conn, &[catalogue_id])?;
    Ok(PageArticles { articles: brutes.into_iter().map(|b| evaluer(&tarifs, catalogue_id, b)).collect(), total, page, taille })
}

/// Fiche d'un article d'un catalogue fournisseur.
pub fn lire(conn: &Connection, id: i64) -> Resultat<FicheArticleFournisseur> {
    type Infos = (i64, String, i64, String, Option<String>, Option<String>, Option<i64>, i64, Option<String>, String);
    let (catalogue_id, catalogue, fournisseur_id, fournisseur, description, reference_fabricant, prix_fichier, quantite_prix, date_prix, modifie_le): Infos = conn
        .query_row(
            "SELECT c.id, c.nom, f.id, f.raison_sociale, a.description, i.reference_fabricant, i.prix_fichier,
                    coalesce(i.quantite_prix, 1000), i.date_prix, a.modifie_le
               FROM articles a
               JOIN catalogues c ON c.id = a.catalogue_id AND c.type = 'fournisseur'
               JOIN fournisseurs f ON f.id = c.fournisseur_id
               LEFT JOIN articles_importes i ON i.article_id = a.id
              WHERE a.id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Cet article de catalogue fournisseur n'existe pas.")))?;
    let brute = conn.query_row(&format!("{SELECT} WHERE a.id = ?1"), [id], ligne)?;
    let tarifs = TarifsFournisseurs::charger(conn, &[catalogue_id])?;
    let article = evaluer(&tarifs, catalogue_id, brute);
    let taux_tva = match article.prix.taux_tva_id {
        Some(t) => conn.query_row("SELECT libelle FROM taux_tva WHERE id = ?1", [t], |r| r.get(0)).optional()?,
        None => None,
    };
    // Comptes : ceux de la famille liée (ou de ses parentes), sinon ceux de la nature (fourniture).
    let lien = article.prix.famille_liee.as_ref().map(|f| f.id);
    let vente = super::familles::compte_herite(conn, lien, true)?;
    let achat = super::familles::compte_herite(conn, lien, false)?;
    let defaut = |cle: &str| -> Resultat<Option<String>> {
        Ok(conn.query_row("SELECT compte FROM comptes_defaut WHERE cle = ?1", [cle], |r| r.get(0)).optional()?.flatten())
    };
    let origine_comptes = match (&vente, &achat) {
        (Some((_, nom)), _) | (None, Some((_, nom))) => Some(tr!("famille liée « {nom} »", nom = nom)),
        _ => Some(tr!("nature fourniture")),
    };
    let nature = super::Nature::Fourniture;
    let utilise_dans = conn
        .prepare(
            "SELECT o.id, o.code, o.designation, c.quantite, o.statut
               FROM articles_composants c JOIN articles o ON o.id = c.ouvrage_id
              WHERE c.article_id = ?1 ORDER BY o.code COLLATE NOCASE",
        )?
        .query_map([id], |r| {
            Ok(super::model::OuvrageUtilisateur { id: r.get(0)?, code: r.get(1)?, designation: r.get(2)?, quantite: r.get(3)?, statut: r.get(4)? })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(FicheArticleFournisseur {
        utilise_dans,
        compte_vente: match vente {
            Some((c, _)) => Some(c),
            None => defaut(nature.cle_compte_vente())?,
        },
        compte_achat: match achat {
            Some((c, _)) => Some(c),
            None => match nature.cle_compte_achat() {
                Some(cle) => defaut(cle)?,
                None => None,
            },
        },
        origine_comptes,
        article,
        catalogue_id,
        catalogue,
        fournisseur_id,
        fournisseur,
        description,
        reference_fabricant,
        prix_fichier,
        quantite_prix,
        date_prix,
        taux_tva,
        modifie_le,
    })
}

/// Article d'un catalogue fournisseur proposé à la saisie d'une ligne (devis, composition).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleProposable {
    pub id: i64,
    pub code: String,
    pub designation: String,
    pub unite: String,
    pub catalogue_id: i64,
    pub catalogue: String,
    /// 1/10 000 € HT.
    pub prix_vente: i64,
    pub cout: i64,
    pub sur_demande: bool,
    /// Centièmes de % du taux retenu (famille liée, sinon fichier).
    pub taux_tva: Option<i64>,
    pub nature: &'static str,
}

/// Articles actifs des catalogues fournisseurs actifs qui répondent au texte (chaque mot, sans
/// accents, dans le code, la désignation, la marque ou l'EAN) : code exact d'abord, puis début
/// de code, puis par catalogue et code ; `limite` au plus.
pub fn chercher_pour_lignes(conn: &Connection, texte: &str, limite: i64) -> Resultat<Vec<ArticleProposable>> {
    let recherche = super::import::valeurs::recherche(&[texte]);
    let mots: Vec<&str> = recherche.split_whitespace().collect();
    if mots.is_empty() {
        return Ok(Vec::new());
    }
    let mut conditions = Vec::new();
    let mut valeurs: Vec<Value> = Vec::new();
    for mot in &mots {
        conditions.push("coalesce(i.recherche, lower(a.code || ' ' || a.designation)) LIKE ? ESCAPE '\\'");
        valeurs.push(Value::Text(motif(mot)));
    }
    let exact = texte.trim().to_ascii_lowercase();
    let debut: String = exact.chars().flat_map(|c| if matches!(c, '%' | '_' | '\\') { vec!['\\', c] } else { vec![c] }).collect();
    valeurs.push(Value::Text(exact.clone()));
    valeurs.push(Value::Text(format!("{debut}%")));
    valeurs.push(Value::Integer(limite.clamp(1, 50)));
    let sql = format!(
        "SELECT a.id, a.code, a.designation, u.code, a.catalogue_id, c.nom, a.famille_id, a.prix_vente, a.taux_tva_id
           FROM articles a
           JOIN catalogues c ON c.id = a.catalogue_id AND c.type = 'fournisseur' AND c.actif = 1
           JOIN unites u ON u.id = a.unite_id
           LEFT JOIN articles_importes i ON i.article_id = a.id
          WHERE a.statut = 'actif' AND {}
          ORDER BY lower(a.code) = ? DESC, lower(a.code) LIKE ? ESCAPE '\\' DESC, c.nom COLLATE NOCASE, a.code
          LIMIT ?",
        conditions.join(" AND ")
    );
    type Trouve = (i64, String, String, String, i64, String, Option<i64>, Option<i64>, Option<i64>);
    let trouves: Vec<Trouve> = conn
        .prepare(&sql)?
        .query_map(params_from_iter(valeurs.iter()), |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut catalogues: Vec<i64> = trouves.iter().map(|t| t.4).collect();
    catalogues.sort_unstable();
    catalogues.dedup();
    let tarifs = TarifsFournisseurs::charger(conn, &catalogues)?;
    let mut taux = conn.prepare("SELECT taux FROM taux_tva WHERE id = ?1")?;
    trouves
        .into_iter()
        .map(|(id, code, designation, unite, catalogue_id, catalogue, famille_id, prix_vente, taux_tva_id)| {
            let prix = tarifs.evaluer(&ArticleSource { catalogue_id, famille_id, prix_public: prix_vente, taux_tva_id });
            let taux_tva = match prix.taux_tva_id {
                Some(t) => taux.query_row([t], |r| r.get(0)).optional()?,
                None => None,
            };
            Ok(ArticleProposable {
                id,
                code,
                designation,
                unite,
                catalogue_id,
                catalogue,
                prix_vente: prix.prix_vente,
                cout: prix.cout,
                sur_demande: prix.sur_demande,
                taux_tva,
                nature: "fourniture",
            })
        })
        .collect()
}

#[tauri::command]
pub async fn chercher_articles_lignes(db: State<'_, Db>, texte: String, limite: Option<i64>) -> Resultat<Vec<ArticleProposable>> {
    chercher_pour_lignes(&*db.connexion()?, &texte, limite.unwrap_or(8))
}

#[tauri::command]
pub async fn chercher_articles_fournisseur(db: State<'_, Db>, id: i64, recherche: RechercheArticles) -> Resultat<PageArticles> {
    chercher(&*db.connexion()?, id, &recherche)
}

#[tauri::command]
pub async fn lire_article_fournisseur(db: State<'_, Db>, id: i64) -> Resultat<FicheArticleFournisseur> {
    lire(&*db.connexion()?, id)
}
