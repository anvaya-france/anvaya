//! Brouillon, versions publiées et retour arrière des modèles de configuration (étape U2).
//!
//! Ce qui s'enregistre dans l'éditeur (modèle, questions, réglages, grille) est le brouillon.
//! Une publication fige, pour chaque article qui utilise le modèle, le modèle chargé avec ses
//! réglages, les barèmes de ses réponses et ceux de l'article (grille de l'onglet « Prix »,
//! coût) : un devis prend la version en vigueur à sa date. Le reste du catalogue (prix des
//! articles, composants, éco-contribution, conditions client) reste lu en direct. Un couple
//! (modèle, article) jamais publié reste en direct. Règles : docs/configurateur.md.

use std::collections::{BTreeSet, HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

use super::modele::{self, ModeleCharge};
use super::{cas_test, prix};
use crate::catalogue::tarification::{self, Bareme};
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::ventes::repo::aujourd_hui;

/// Format du contenu d'une version.
pub const FORMAT: u32 = 1;

/// Ce qu'une version fige pour un article.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instantane {
    pub format: u32,
    /// Le modèle chargé pour l'article (réglages compris), sous-produits compris.
    pub modele: ModeleCharge,
    /// Barèmes des réponses, par valeur : leurs identifiants changent à chaque enregistrement.
    pub baremes_reponses: Vec<Bareme>,
    /// Barèmes de l'article configuré (grille selon les dimensions, coût…).
    pub baremes_article: Vec<Bareme>,
}

/// Le brouillon d'un modèle pour un article, tel qu'une publication le figerait.
pub fn instantane(conn: &Connection, modele_id: i64, article_id: i64) -> Resultat<Instantane> {
    let modele = modele::charger(conn, modele_id, Some(article_id), true)?;
    let mut ids = Vec::new();
    prix::ids_baremes(&modele, &mut ids);
    let mut baremes_reponses: Vec<Bareme> = tarification::charger_ids(conn, &ids)?.into_values().collect();
    baremes_reponses.sort_by_key(|b| b.id);
    let baremes_article = tarification::charger(conn, Some(article_id))?.remove(&article_id).unwrap_or_default();
    Ok(Instantane { format: FORMAT, modele, baremes_reponses, baremes_article })
}

fn retirer_ids(v: &mut Json) {
    match v {
        Json::Object(o) => {
            o.remove("id");
            o.values_mut().for_each(retirer_ids);
        }
        Json::Array(l) => l.iter_mut().for_each(retirer_ids),
        _ => {}
    }
}

fn sans_ids(b: &Bareme) -> Json {
    let mut v = serde_json::to_value(b).unwrap_or(Json::Null);
    retirer_ids(&mut v);
    v
}

fn baremes_par_contenu(v: &mut Json, baremes: &HashMap<i64, Json>) {
    match v {
        Json::Object(o) => {
            for (cle, x) in o.iter_mut() {
                match (cle.as_str(), x.as_i64()) {
                    ("bareme_id", Some(id)) => *x = baremes.get(&id).cloned().unwrap_or(Json::Null),
                    _ => baremes_par_contenu(x, baremes),
                }
            }
        }
        Json::Array(l) => l.iter_mut().for_each(|x| baremes_par_contenu(x, baremes)),
        _ => {}
    }
}

/// Codes lus par les formules restées vivantes hors de la version (composition et
/// éco-contribution de l'article et de ses composants, barèmes des articles de réponses au
/// « prix de l'article ») : elles lisent les variables figées dans la version (sixième audit :
/// changer une telle variable ne marquait pas le modèle « modifié »).
fn lus_hors_version(conn: &Connection, modele_id: i64, article_id: i64) -> Resultat<HashSet<String>> {
    let textes: Vec<String> = conn
        .prepare(
            "WITH RECURSIVE mo(id) AS (SELECT ?1 UNION SELECT s.modele_enfant_id FROM modeles_sous_produits s JOIN mo ON s.modele_id = mo.id),
             a(id) AS (SELECT ?2 UNION SELECT article_id FROM articles_composants WHERE ouvrage_id = ?2
                 UNION SELECT r.article_id FROM questions_reponses r JOIN modeles_etapes_questions m ON m.question_id = r.question_id
                  WHERE m.modele_id IN (SELECT id FROM mo) AND r.prix_article = 1 AND r.article_id IS NOT NULL
                 UNION SELECT s.article_id FROM modeles_sous_produits s WHERE s.modele_id IN (SELECT id FROM mo) AND s.article_id IS NOT NULL)
             SELECT t FROM (
               SELECT expression_quantite AS t FROM articles_composants WHERE ouvrage_id IN (SELECT id FROM a)
               UNION ALL SELECT inclure_si FROM articles_composants WHERE ouvrage_id IN (SELECT id FROM a)
               UNION ALL SELECT expression_montant FROM articles_eco_contributions WHERE article_id IN (SELECT id FROM a)
               UNION ALL SELECT g.formule FROM articles_baremes ab JOIN baremes b ON b.id = ab.bareme_id
                 JOIN grilles_prix_lignes g ON g.grille_id = b.grille_id WHERE ab.article_id IN (SELECT id FROM a)
               UNION ALL SELECT c.operande FROM articles_baremes ab JOIN baremes b ON b.id = ab.bareme_id
                 JOIN grilles_prix_lignes g ON g.grille_id = b.grille_id JOIN grilles_prix_conditions c ON c.ligne_id = g.id
                WHERE ab.article_id IN (SELECT id FROM a))
             WHERE t IS NOT NULL",
        )?
        .query_map([modele_id, article_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut lus = HashSet::new();
    for t in textes {
        mots(&Json::String(t), &mut lus);
    }
    Ok(lus)
}

/// Ce qui compte pour comparer un brouillon et une version : les barèmes par leur contenu.
fn empreinte(i: &Instantane, lus_ailleurs: &HashSet<String>) -> Json {
    let baremes: HashMap<i64, Json> = i.baremes_reponses.iter().map(|b| (b.id, sans_ids(b))).collect();
    let mut modele = serde_json::to_value(&i.modele).unwrap_or(Json::Null);
    baremes_par_contenu(&mut modele, &baremes);
    // Les variables lues par le modèle ou par les barèmes de l'article (tableau de prix…).
    let mut tout = json!({ "modele": modele, "article": i.baremes_article.iter().map(sans_ids).collect::<Vec<_>>() });
    variables_utiles(&mut tout, lus_ailleurs);
    tout
}

/// Une liste de variables d'un modèle chargé (objets avec `code` et `type_donnee`).
fn est_liste_de_variables(v: &Json) -> bool {
    matches!(v, Json::Array(l) if !l.is_empty() && l.iter().all(|x| x.get("code").is_some() && x.get("type_donnee").is_some()))
}

/// Mots (codes) d'un JSON, hors listes de variables.
fn mots(v: &Json, sortie: &mut HashSet<String>) {
    match v {
        Json::String(t) => sortie.extend(t.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|m| !m.is_empty()).map(str::to_lowercase)),
        Json::Array(l) if !est_liste_de_variables(v) => l.iter().for_each(|x| mots(x, sortie)),
        Json::Object(m) => {
            for (k, x) in m {
                sortie.insert(k.to_lowercase());
                mots(x, sortie);
            }
        }
        _ => {}
    }
}

/// Ne garde, pour comparer brouillon et version, que les variables que le modèle lit (ses
/// formules, ses réponses, ou une variable gardée) : une variable sans rapport, ajoutée ou
/// changée, ne marque plus tous les modèles « modifiés » (audit).
fn variables_utiles(modele: &mut Json, lus_ailleurs: &HashSet<String>) {
    let mut lus = lus_ailleurs.clone();
    mots(modele, &mut lus);
    // Formules des variables : une variable gardée garde celles qu'elle lit.
    let mut toutes: HashMap<String, String> = HashMap::new();
    fn collecter(v: &Json, toutes: &mut HashMap<String, String>) {
        match v {
            Json::Array(l) if est_liste_de_variables(v) => {
                for x in l {
                    let code = x.get("code").and_then(Json::as_str).unwrap_or_default().to_lowercase();
                    toutes.insert(code, x.get("expression").and_then(Json::as_str).unwrap_or_default().to_string());
                }
            }
            Json::Array(l) => l.iter().for_each(|x| collecter(x, toutes)),
            Json::Object(m) => m.values().for_each(|x| collecter(x, toutes)),
            _ => {}
        }
    }
    collecter(modele, &mut toutes);
    // Les variables du dessin sont lues par le dessin lui-même (par leur nom) : toujours gardées
    // (audit : changer leur formule ne marquait pas le modèle « modifié »).
    lus.extend(toutes.keys().filter(|c| c.starts_with("dessin_")).cloned());
    loop {
        let avant = lus.len();
        for (code, expression) in &toutes {
            if lus.contains(code) {
                let mut m = HashSet::new();
                mots(&Json::String(expression.clone()), &mut m);
                lus.extend(m);
            }
        }
        if lus.len() == avant {
            break;
        }
    }
    fn filtrer(v: &mut Json, lus: &HashSet<String>) {
        if est_liste_de_variables(v) {
            if let Json::Array(l) = v {
                l.retain(|x| x.get("code").and_then(Json::as_str).is_some_and(|c| lus.contains(&c.to_lowercase())));
            }
            return;
        }
        match v {
            Json::Array(l) => l.iter_mut().for_each(|x| filtrer(x, lus)),
            Json::Object(m) => m.values_mut().for_each(|x| filtrer(x, lus)),
            _ => {}
        }
    }
    filtrer(modele, &lus);
}

/// Images des vignettes d'un modèle chargé, sous-produits compris.
fn medias(m: &ModeleCharge, ids: &mut BTreeSet<i64>) {
    for q in &m.questions {
        ids.extend(q.reponses.iter().filter_map(|r| r.media_id));
    }
    for sp in &m.sous_produits {
        medias(&sp.modele, ids);
    }
}

/// Une version lue pour une évaluation.
pub struct VersionChargee {
    pub numero: i64,
    pub date_effet: String,
    pub instantane: Instantane,
}

fn lire_contenu(numero: i64, contenu: &str) -> Resultat<Instantane> {
    let illisible = || AppError::validation("modele", tr!("La version {numero} de ce modèle est illisible : publiez-le de nouveau.", numero = numero));
    let i: Instantane = serde_json::from_str(contenu).map_err(|_| illisible())?;
    if i.format != FORMAT {
        return Err(illisible());
    }
    Ok(i)
}

/// Version en vigueur à cette date pour un article : la version du modèle la plus récente dont
/// la date d'effet est atteinte (à date égale, la dernière publiée). Aucune, ou l'article n'y
/// est pas (relié depuis) : le brouillon s'applique (audit : un article absent de la dernière
/// version prenait une version plus ancienne du modèle).
pub fn version_en_vigueur(conn: &Connection, modele_id: i64, article_id: i64, date: &str) -> Resultat<Option<VersionChargee>> {
    let ligne: Option<(i64, String, String)> = conn
        .query_row(
            "SELECT v.numero, v.date_effet, a.contenu FROM (
                 SELECT id, numero, date_effet FROM modeles_versions
                  WHERE modele_id = ?1 AND date_effet <= ?3 ORDER BY date_effet DESC, numero DESC LIMIT 1) v
               JOIN modeles_versions_articles a ON a.version_id = v.id AND a.article_id = ?2",
            rusqlite::params![modele_id, article_id, date],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    ligne.map(|(numero, date_effet, contenu)| Ok(VersionChargee { numero, instantane: lire_contenu(numero, &contenu)?, date_effet })).transpose()
}

/// Une version précise pour un article (cas de test rejoués sur une version).
pub fn version_pour(conn: &Connection, version_id: i64, article_id: i64) -> Resultat<Option<VersionChargee>> {
    let ligne: Option<(i64, String, String)> = conn
        .query_row(
            "SELECT v.numero, v.date_effet, a.contenu FROM modeles_versions v
               JOIN modeles_versions_articles a ON a.version_id = v.id AND a.article_id = ?2
              WHERE v.id = ?1",
            [version_id, article_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    ligne.map(|(numero, date_effet, contenu)| Ok(VersionChargee { numero, instantane: lire_contenu(numero, &contenu)?, date_effet })).transpose()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatVersion {
    /// En vigueur aujourd'hui.
    EnVigueur,
    /// Date d'effet pas encore atteinte : elle peut être annulée.
    Programmee,
    Ancienne,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionModele {
    pub id: i64,
    pub numero: i64,
    pub date_effet: String,
    pub publie_le: String,
    pub note: Option<String>,
    /// Republication : la version reprise.
    pub source_numero: Option<i64>,
    pub articles: i64,
    pub etat: EtatVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicationArticle {
    pub article_id: i64,
    pub code: String,
    pub designation: String,
    /// Version en vigueur aujourd'hui ; vide : jamais publié pour cet article (en direct).
    pub version: Option<i64>,
    /// Le brouillon diffère de la version en vigueur.
    pub modifie: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatPublication {
    pub aujourdhui: String,
    pub versions: Vec<VersionModele>,
    pub articles: Vec<PublicationArticle>,
}

/// Articles qui utilisent le modèle (archivés exclus).
fn articles_du_modele(conn: &Connection, modele_id: i64) -> Resultat<Vec<(i64, String, String)>> {
    Ok(conn
        .prepare("SELECT id, code, designation FROM articles WHERE modele_configuration_id = ?1 AND statut <> 'archive' ORDER BY designation COLLATE NOCASE, id")?
        .query_map([modele_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

fn lister_versions(conn: &Connection, modele_id: i64, aujourdhui: &str) -> Resultat<Vec<VersionModele>> {
    let lignes: Vec<(i64, i64, String, String, Option<String>, Option<i64>, i64)> = conn
        .prepare(
            "SELECT v.id, v.numero, v.date_effet, v.publie_le, v.note, v.source_numero,
                    (SELECT count(*) FROM modeles_versions_articles a WHERE a.version_id = v.id)
               FROM modeles_versions v WHERE v.modele_id = ?1 ORDER BY v.numero DESC",
        )?
        .query_map([modele_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
        .collect::<rusqlite::Result<_>>()?;
    // En vigueur : la plus récente dont la date d'effet est atteinte.
    let en_vigueur = lignes.iter().filter(|l| l.2.as_str() <= aujourdhui).max_by(|a, b| a.2.cmp(&b.2).then(a.1.cmp(&b.1))).map(|l| l.0);
    Ok(lignes
        .into_iter()
        .map(|(id, numero, date_effet, publie_le, note, source_numero, articles)| VersionModele {
            etat: if Some(id) == en_vigueur {
                EtatVersion::EnVigueur
            } else if date_effet.as_str() > aujourdhui {
                EtatVersion::Programmee
            } else {
                EtatVersion::Ancienne
            },
            id,
            numero,
            date_effet,
            publie_le,
            note,
            source_numero,
            articles,
        })
        .collect())
}

/// Versions du modèle, et pour chaque article la version en vigueur et si le brouillon en diffère.
pub fn etat(conn: &Connection, modele_id: i64) -> Resultat<EtatPublication> {
    let aujourdhui = aujourd_hui();
    let versions = lister_versions(conn, modele_id, &aujourdhui)?;
    let mut articles = Vec::new();
    for (article_id, code, designation) in articles_du_modele(conn, modele_id)? {
        let en_vigueur = version_en_vigueur(conn, modele_id, article_id, &aujourdhui)?;
        // Comparé à la dernière version publiée, même programmée plus tard (sixième audit : une
        // version programmée faisait dire « modifications non publiées » jusqu'à sa date).
        // Une dernière version sans cet article : comparé à celle en vigueur (relecture).
        let derniere = match &en_vigueur {
            Some(_) => version_en_vigueur(conn, modele_id, article_id, "9999-12-31")?,
            None => None,
        };
        let modifie = match derniere.as_ref().or(en_vigueur.as_ref()) {
            None => false,
            // Un brouillon qui ne se charge plus (modèle désactivé…) compte comme modifié.
            Some(v) => {
                let ailleurs = lus_hors_version(conn, modele_id, article_id)?;
                instantane(conn, modele_id, article_id).map_or(true, |b| empreinte(&b, &ailleurs) != empreinte(&v.instantane, &ailleurs))
            }
        };
        articles.push(PublicationArticle { article_id, code, designation, version: en_vigueur.map(|v| v.numero), modifie });
    }
    Ok(EtatPublication { aujourdhui, versions, articles })
}

/// Date d'effet : aujourd'hui par défaut, jamais passée.
fn date_effet(saisie: Option<&str>, aujourdhui: &str) -> Resultat<String> {
    let date = saisie.map(str::trim).filter(|d| !d.is_empty()).unwrap_or(aujourdhui).to_string();
    // AAAA-MM-JJ exactement : la date se compare ensuite comme un texte.
    if date.len() != 10 || chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d").is_err() {
        return Err(AppError::validation("dateEffet", tr!("Date attendue (AAAA-MM-JJ).")));
    }
    if date.as_str() < aujourdhui {
        return Err(AppError::validation("dateEffet", tr!("La date d'effet ne peut pas être passée : les devis déjà faits gardent leur version.")));
    }
    Ok(date)
}

fn note_de(note: Option<&str>) -> Option<String> {
    note.map(str::trim).filter(|n| !n.is_empty()).map(String::from)
}

/// Numéro de la prochaine version : jamais un numéro déjà donné, même à une version annulée.
fn prochain_numero(conn: &Connection, modele_id: i64) -> Resultat<i64> {
    Ok(conn.query_row(
        "UPDATE modeles_configuration
            SET derniere_version = max(derniere_version, (SELECT coalesce(max(numero), 0) FROM modeles_versions WHERE modele_id = ?1)) + 1
          WHERE id = ?1 RETURNING derniere_version",
        [modele_id],
        |r| r.get(0),
    )?)
}

/// Publie le brouillon : une version par article qui utilise le modèle, si tous les cas de
/// test donnent leur prix attendu.
pub fn publier(conn: &mut Connection, modele_id: i64, date: Option<&str>, note: Option<&str>) -> Resultat<VersionModele> {
    let aujourdhui = aujourd_hui();
    let date = date_effet(date, &aujourdhui)?;
    let articles = articles_du_modele(conn, modele_id)?;
    if articles.is_empty() {
        return Err(AppError::validation(
            "modele",
            tr!("Aucun article n'utilise ce modèle : rien à publier (un sous-produit se publie avec le modèle qui l'utilise)."),
        ));
    }
    // Sans version en vigueur, les devis lisent le brouillon d'ici la date : il porte déjà les
    // nouveaux prix (audit ; décision du 2026-12-15 : une première publication prend effet
    // aujourd'hui, la suivante se programme). Un article relié depuis ne bloque pas une
    // publication programmée (relecture).
    if date > aujourdhui {
        let mut publie = false;
        for (article, _, _) in &articles {
            publie |= version_en_vigueur(conn, modele_id, *article, &aujourdhui)?.is_some();
        }
        if !publie {
            return Err(AppError::validation(
                "dateEffet",
                tr!("Ce modèle n'a pas encore de version en vigueur : publiez-le d'abord pour aujourd'hui, puis programmez les nouveaux prix."),
            ));
        }
    }
    // Le gabarit du code s'écrit toujours (audit : un gabarit cassé se figeait dans la version).
    super::code::verifier_en_base(conn, modele_id).map_err(|e| match e {
        AppError::Validation { message, .. } => AppError::validation("modele", tr!("Code de configuration : {message}", message = message)),
        autre => autre,
    })?;
    let resultats = cas_test::lancer(conn, modele_id, None)?;
    let ecarts = resultats.iter().filter(|r| r.statut.bloque()).count();
    if ecarts > 0 {
        return Err(AppError::validation(
            "tests",
            if ecarts > 1 {
                tr!(
                    "{ecarts} cas de test sur {total} ne donnent pas le prix attendu : corrigez le modèle, ou acceptez les nouveaux prix dans l'onglet « Tests ».",
                    ecarts = ecarts,
                    total = resultats.len()
                )
            } else {
                tr!(
                    "{ecarts} cas de test sur {total} ne donne pas le prix attendu : corrigez le modèle, ou acceptez les nouveaux prix dans l'onglet « Tests ».",
                    ecarts = ecarts,
                    total = resultats.len()
                )
            },
        ));
    }
    let tx = conn.transaction()?;
    let numero = prochain_numero(&tx, modele_id)?;
    tx.execute(
        "INSERT INTO modeles_versions (modele_id, numero, date_effet, note) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![modele_id, numero, date, note_de(note)],
    )?;
    let version_id = tx.last_insert_rowid();
    let mut images = BTreeSet::new();
    for (article_id, ..) in &articles {
        let i = instantane(&tx, modele_id, *article_id)?;
        medias(&i.modele, &mut images);
        tx.execute(
            "INSERT INTO modeles_versions_articles (version_id, article_id, contenu) VALUES (?1, ?2, ?3)",
            rusqlite::params![version_id, article_id, serde_json::to_string(&i).map_err(|e| AppError::base(e.to_string()))?],
        )?;
    }
    for m in images {
        tx.execute("INSERT INTO modeles_versions_medias (version_id, media_id) VALUES (?1, ?2)", [version_id, m])?;
    }
    audit::tracer(
        &tx,
        "modele_configuration",
        modele_id,
        ActionAudit::Validation,
        Some(&json!({ "publication": numero, "dateEffet": date, "articles": articles.len(), "casDeTest": resultats.len() })),
    )?;
    tx.commit()?;
    version(conn, modele_id, version_id)
}

fn version(conn: &Connection, modele_id: i64, version_id: i64) -> Resultat<VersionModele> {
    lister_versions(conn, modele_id, &aujourd_hui())?
        .into_iter()
        .find(|v| v.id == version_id)
        .ok_or_else(|| AppError::validation("version", tr!("Cette version n'existe pas.")))
}

fn modele_de_version(conn: &Connection, version_id: i64) -> Resultat<(i64, i64, String)> {
    conn.query_row("SELECT modele_id, numero, date_effet FROM modeles_versions WHERE id = ?1", [version_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?
        .ok_or_else(|| AppError::validation("version", tr!("Cette version n'existe pas.")))
}

/// Retour arrière : une nouvelle version qui reprend le contenu d'une ancienne. Les cas de test
/// ne la bloquent pas (ils décrivent le brouillon).
pub fn republier(conn: &mut Connection, version_id: i64, date: Option<&str>, note: Option<&str>) -> Resultat<VersionModele> {
    let (modele_id, source, _) = modele_de_version(conn, version_id)?;
    let date = date_effet(date, &aujourd_hui())?;
    let tx = conn.transaction()?;
    let numero = prochain_numero(&tx, modele_id)?;
    let note = note_de(note).unwrap_or_else(|| format!("Reprise de la version {source}"));
    tx.execute(
        "INSERT INTO modeles_versions (modele_id, numero, date_effet, note, source_numero) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![modele_id, numero, date, note, source],
    )?;
    let nouvelle = tx.last_insert_rowid();
    tx.execute("INSERT INTO modeles_versions_articles (version_id, article_id, contenu) SELECT ?1, article_id, contenu FROM modeles_versions_articles WHERE version_id = ?2", [nouvelle, version_id])?;
    tx.execute("INSERT INTO modeles_versions_medias (version_id, media_id) SELECT ?1, media_id FROM modeles_versions_medias WHERE version_id = ?2", [nouvelle, version_id])?;
    // Les articles du modèle absents de la version reprise (liés depuis) gardent ce qui
    // s'applique à eux aujourd'hui : la version en vigueur s'ils y sont, sinon leur brouillon
    // (même règle que `version_en_vigueur`, audit).
    let aujourdhui = aujourd_hui();
    let en_vigueur: Option<i64> = tx
        .query_row(
            "SELECT id FROM modeles_versions WHERE modele_id = ?1 AND date_effet <= ?2 AND id <> ?3 ORDER BY date_effet DESC, numero DESC LIMIT 1",
            rusqlite::params![modele_id, aujourdhui, nouvelle],
            |r| r.get(0),
        )
        .optional()?;
    let mut images = BTreeSet::new();
    for (article, ..) in articles_du_modele(&tx, modele_id)? {
        let present: bool =
            tx.query_row("SELECT EXISTS (SELECT 1 FROM modeles_versions_articles WHERE version_id = ?1 AND article_id = ?2)", [nouvelle, article], |r| r.get(0))?;
        if present {
            continue;
        }
        let dans_vigueur = match en_vigueur {
            Some(v) => tx.query_row("SELECT EXISTS (SELECT 1 FROM modeles_versions_articles WHERE version_id = ?1 AND article_id = ?2)", [v, article], |r| r.get::<_, bool>(0))?.then_some(v),
            None => None,
        };
        match dans_vigueur {
            Some(v) => {
                tx.execute(
                    "INSERT INTO modeles_versions_articles (version_id, article_id, contenu) SELECT ?1, article_id, contenu FROM modeles_versions_articles WHERE version_id = ?2 AND article_id = ?3",
                    rusqlite::params![nouvelle, v, article],
                )?;
                tx.execute("INSERT OR IGNORE INTO modeles_versions_medias (version_id, media_id) SELECT ?1, media_id FROM modeles_versions_medias WHERE version_id = ?2", [nouvelle, v])?;
            }
            None => {
                let i = instantane(&tx, modele_id, article)?;
                medias(&i.modele, &mut images);
                tx.execute(
                    "INSERT INTO modeles_versions_articles (version_id, article_id, contenu) VALUES (?1, ?2, ?3)",
                    rusqlite::params![nouvelle, article, serde_json::to_string(&i).map_err(|e| AppError::base(e.to_string()))?],
                )?;
            }
        }
    }
    for m in images {
        tx.execute("INSERT OR IGNORE INTO modeles_versions_medias (version_id, media_id) VALUES (?1, ?2)", [nouvelle, m])?;
    }
    audit::tracer(&tx, "modele_configuration", modele_id, ActionAudit::Validation, Some(&json!({ "publication": numero, "dateEffet": date, "reprise": source })))?;
    tx.commit()?;
    version(conn, modele_id, nouvelle)
}

/// Annule une version programmée (date d'effet pas encore atteinte).
pub fn annuler_programmee(conn: &mut Connection, version_id: i64) -> Resultat<()> {
    let (modele_id, numero, date) = modele_de_version(conn, version_id)?;
    if date <= aujourd_hui() {
        return Err(AppError::validation("version", tr!("Cette version est déjà en vigueur : republiez une autre version pour revenir en arrière.")));
    }
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM modeles_versions WHERE id = ?1", [version_id])?;
    audit::tracer(&tx, "modele_configuration", modele_id, ActionAudit::Suppression, Some(&json!({ "publicationAnnulee": numero, "dateEffet": date })))?;
    tx.commit()?;
    Ok(())
}

/// Version en vigueur aujourd'hui pour chaque article configurable (liste des produits).
pub fn versions_du_jour(conn: &Connection) -> Resultat<HashMap<i64, i64>> {
    let aujourdhui = aujourd_hui();
    // La version en vigueur du modèle de chaque article, si l'article y est (sinon le brouillon
    // s'applique : même règle que `version_en_vigueur`, audit).
    let mut stmt = conn.prepare(
        "SELECT x.id, v.numero FROM articles x
           JOIN modeles_versions v ON v.id = (SELECT w.id FROM modeles_versions w WHERE w.modele_id = x.modele_configuration_id AND w.date_effet <= ?1
                                               ORDER BY w.date_effet DESC, w.numero DESC LIMIT 1)
           JOIN modeles_versions_articles a ON a.version_id = v.id AND a.article_id = x.id",
    )?;
    let mut versions = HashMap::new();
    for l in stmt.query_map([&aujourdhui], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (article, numero) = l?;
        versions.insert(article, numero);
    }
    Ok(versions)
}
