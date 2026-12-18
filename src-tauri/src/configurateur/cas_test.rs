//! Cas de test des modèles de configuration (étape U2) : une configuration de référence et son
//! prix attendu (prix catalogue HT unitaire). Ils sont rejoués sur le brouillon avant chaque
//! publication : un écart la bloque, tant que le modèle n'est pas corrigé ou que le nouveau
//! prix n'est pas accepté. Règles : docs/configurateur.md.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

use super::etat::SaisieConfiguration;
use super::{evaluer, DemandeConfiguration, EtatConfiguration};
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::tr;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CasTest {
    pub id: i64,
    pub article_id: i64,
    pub article_code: String,
    pub article_designation: String,
    pub nom: String,
    /// Réponses saisies, comme l'assistant les envoie.
    pub saisie: Json,
    /// Millièmes.
    pub quantite: i64,
    /// Prix catalogue HT unitaire attendu (1/10 000 €).
    pub prix_attendu: i64,
    pub modifie_le: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieCasTest {
    pub article_id: i64,
    pub nom: String,
    #[serde(default)]
    pub saisie: SaisieConfiguration,
    /// Millièmes ; 1 par défaut.
    pub quantite: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StatutCas {
    /// Le prix attendu.
    Ok,
    /// Un autre prix.
    Ecart,
    /// La configuration n'est plus complète (réponse retirée, règle qui bloque…).
    Incomplet,
    /// Elle ne s'évalue plus (modèle désactivé, article absent de la version…).
    Erreur,
    /// Son article n'utilise plus ce modèle, ou il est archivé (audit) : à supprimer ; il ne
    /// bloque pas la publication.
    HorsModele,
}

impl StatutCas {
    /// Ce cas bloque la publication du modèle.
    pub fn bloque(self) -> bool {
        !matches!(self, Self::Ok | Self::HorsModele)
    }
}

/// Pourquoi l'article d'un cas ne compte plus pour ce modèle (relié à un autre, archivé).
fn hors_modele(conn: &Connection, article_id: i64, modele_id: i64) -> Resultat<Option<String>> {
    let lu: Option<(Option<i64>, String)> =
        conn.query_row("SELECT modele_configuration_id, statut FROM articles WHERE id = ?1", [article_id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    Ok(match lu {
        None => Some(tr!("Son article n'existe plus : supprimez ce cas.")),
        Some((_, statut)) if statut == "archive" => Some(tr!("Son article est archivé : supprimez ce cas.")),
        Some((m, _)) if m != Some(modele_id) => Some(tr!("Son article n'utilise plus ce modèle : supprimez ce cas.")),
        _ => None,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatCas {
    pub cas_id: i64,
    pub nom: String,
    pub article_designation: String,
    pub prix_attendu: i64,
    pub prix_obtenu: Option<i64>,
    pub statut: StatutCas,
    pub message: Option<String>,
}

const COLONNES: &str = "c.id, c.article_id, a.code, a.designation, c.nom, c.saisie, c.quantite, c.prix_attendu, c.modifie_le, c.modele_id";

fn cas_de(r: &rusqlite::Row) -> rusqlite::Result<(CasTest, i64)> {
    let saisie: String = r.get(5)?;
    Ok((
        CasTest {
            id: r.get(0)?,
            article_id: r.get(1)?,
            article_code: r.get(2)?,
            article_designation: r.get(3)?,
            nom: r.get(4)?,
            saisie: serde_json::from_str(&saisie).unwrap_or(Json::Null),
            quantite: r.get(6)?,
            prix_attendu: r.get(7)?,
            modifie_le: r.get(8)?,
        },
        r.get(9)?,
    ))
}

/// Cas de test d'un modèle, par article puis par nom.
pub fn lister(conn: &Connection, modele_id: i64) -> Resultat<Vec<CasTest>> {
    Ok(conn
        .prepare(&format!(
            "SELECT {COLONNES} FROM modeles_cas_test c JOIN articles a ON a.id = c.article_id
              WHERE c.modele_id = ?1 ORDER BY a.designation COLLATE NOCASE, c.nom COLLATE NOCASE, c.id"
        ))?
        .query_map([modele_id], cas_de)?
        .map(|l| l.map(|(c, _)| c))
        .collect::<rusqlite::Result<_>>()?)
}

fn lire(conn: &Connection, id: i64) -> Resultat<(CasTest, i64)> {
    conn.query_row(&format!("SELECT {COLONNES} FROM modeles_cas_test c JOIN articles a ON a.id = c.article_id WHERE c.id = ?1"), [id], cas_de)
        .optional()?
        .ok_or_else(|| AppError::validation("cas", tr!("Ce cas de test n'existe pas.")))
}

fn demande(article_id: i64, saisie: SaisieConfiguration, quantite: i64, version_id: Option<i64>, date: Option<String>) -> DemandeConfiguration {
    DemandeConfiguration { article_id, saisie, quantite: Some(quantite), brouillon: version_id.is_none(), version_id, date, ..Default::default() }
}

/// Première raison pour laquelle une configuration n'est pas complète.
fn premier_probleme(e: &EtatConfiguration) -> String {
    e.erreurs
        .first()
        .map(|x| tr!("{chemin} : {message}", chemin = x.chemin, message = x.message))
        .or_else(|| e.blocages.first().cloned())
        .unwrap_or_else(|| tr!("configuration incomplète"))
}

/// Prix du brouillon pour cette configuration ; refus si elle n'est pas complète.
fn prix_du_brouillon(conn: &Connection, article_id: i64, saisie: SaisieConfiguration, quantite: i64) -> Resultat<i64> {
    let e = evaluer(conn, &demande(article_id, saisie, quantite, None, None))?;
    if !e.complet {
        return Err(AppError::validation("saisie", tr!("La configuration doit être complète pour servir de cas de test ({probleme}).", probleme = premier_probleme(&e))));
    }
    if e.prix.sur_demande {
        return Err(AppError::validation("saisie", tr!("Cette configuration est « sur demande » : elle n'a pas de prix à attendre.")));
    }
    Ok(e.prix.prix_unitaire)
}

/// Enregistre une configuration complète comme cas de test : son prix actuel (brouillon) devient
/// le prix attendu.
pub fn enregistrer(conn: &mut Connection, modele_id: i64, s: SaisieCasTest) -> Resultat<CasTest> {
    let nom = s.nom.trim().to_string();
    if nom.is_empty() {
        return Err(AppError::validation("nom", tr!("Donnez un nom au cas de test.")));
    }
    let modele_article: Option<Option<i64>> =
        conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [s.article_id], |r| r.get(0)).optional()?;
    if modele_article.flatten() != Some(modele_id) {
        return Err(AppError::validation("articleId", tr!("Cet article n'utilise pas ce modèle.")));
    }
    let quantite = s.quantite.filter(|q| *q > 0).unwrap_or(1000);
    let saisie = serde_json::to_string(&s.saisie).map_err(|e| AppError::base(e.to_string()))?;
    let prix = prix_du_brouillon(conn, s.article_id, s.saisie, quantite)?;
    let tx = conn.transaction()?;
    let pris: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM modeles_cas_test WHERE modele_id = ?1 AND nom = ?2 COLLATE NOCASE)", rusqlite::params![modele_id, nom], |r| r.get(0))?;
    if pris {
        return Err(AppError::Doublon { champ: "nom".into(), message: tr!("Un autre cas de test de ce modèle porte ce nom.") });
    }
    tx.execute(
        "INSERT INTO modeles_cas_test (modele_id, article_id, nom, saisie, quantite, prix_attendu) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![modele_id, s.article_id, nom, saisie, quantite, prix],
    )?;
    let id = tx.last_insert_rowid();
    audit::tracer(&tx, "modele_configuration", modele_id, ActionAudit::Modification, Some(&json!({ "casDeTest": nom, "prixAttendu": prix })))?;
    tx.commit()?;
    Ok(lire(conn, id)?.0)
}

pub fn supprimer(conn: &mut Connection, id: i64) -> Resultat<()> {
    let (cas, modele_id) = lire(conn, id)?;
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM modeles_cas_test WHERE id = ?1", [id])?;
    audit::tracer(&tx, "modele_configuration", modele_id, ActionAudit::Modification, Some(&json!({ "casDeTestSupprime": cas.nom })))?;
    tx.commit()?;
    Ok(())
}

/// Le prix que donne maintenant le brouillon devient le prix attendu.
pub fn accepter_prix(conn: &mut Connection, id: i64) -> Resultat<CasTest> {
    let (cas, modele_id) = lire(conn, id)?;
    if let Some(m) = hors_modele(conn, cas.article_id, modele_id)? {
        return Err(AppError::validation("cas", m));
    }
    let saisie: SaisieConfiguration = serde_json::from_value(cas.saisie.clone()).unwrap_or_default();
    let prix = prix_du_brouillon(conn, cas.article_id, saisie, cas.quantite)?;
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE modeles_cas_test SET prix_attendu = ?2, modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
        rusqlite::params![id, prix],
    )?;
    audit::tracer(
        &tx,
        "modele_configuration",
        modele_id,
        ActionAudit::Modification,
        Some(&json!({ "casDeTest": cas.nom, "prixAttendu": prix, "ancienPrix": cas.prix_attendu })),
    )?;
    tx.commit()?;
    Ok(lire(conn, id)?.0)
}

/// Rejoue les cas de test sur le brouillon (`version_id` vide) ou sur une version publiée.
pub fn lancer(conn: &Connection, modele_id: i64, version_id: Option<i64>) -> Resultat<Vec<ResultatCas>> {
    let mut resultats = Vec::new();
    for cas in lister(conn, modele_id)? {
        let saisie: SaisieConfiguration = serde_json::from_value(cas.saisie.clone()).unwrap_or_default();
        let hors = hors_modele(conn, cas.article_id, modele_id)?;
        // Rejoué à la date où son prix a été retenu : un barème daté qui commence ou finit
        // depuis ne le fait pas échouer, seul un changement du modèle le fait (audit).
        let date: Option<String> = conn.query_row("SELECT date(?1, 'localtime')", [&cas.modifie_le], |r| r.get(0))?;
        let (statut, prix_obtenu, message) = match hors {
            Some(m) => (StatutCas::HorsModele, None, Some(m)),
            None => match evaluer(conn, &demande(cas.article_id, saisie, cas.quantite, version_id, date)) {
            Err(e) => (StatutCas::Erreur, None, Some(e.to_string())),
            Ok(e) if !e.complet => (StatutCas::Incomplet, None, Some(premier_probleme(&e))),
            Ok(e) if e.prix.prix_unitaire != cas.prix_attendu => (StatutCas::Ecart, Some(e.prix.prix_unitaire), None),
            Ok(e) => (StatutCas::Ok, Some(e.prix.prix_unitaire), None),
            },
        };
        resultats.push(ResultatCas {
            cas_id: cas.id,
            nom: cas.nom,
            article_designation: cas.article_designation,
            prix_attendu: cas.prix_attendu,
            prix_obtenu,
            statut,
            message,
        });
    }
    Ok(resultats)
}
