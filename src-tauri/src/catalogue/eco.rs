//! Barème d'éco-contribution (Bibliothèque › Référentiel › Barème éco-contribution ; étape C4a, règles :
//! docs/catalogue.md). Extension du schéma fusionné, décidée par l'utilisateur : les montants
//! HT par unité publiés chaque année par les éco-organismes (Ecomaison, Valobat, ecosystem…)
//! sont saisis une fois ; un article choisit une ligne par filière, ou indique son propre
//! montant ou une formule. Changer le barème change tous les articles qui l'utilisent ; les
//! documents déjà faits gardent leurs montants (étape C4b).

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::catalogue_propre;
use crate::tr;
use crate::commun::audit::{self, ActionAudit};
use crate::commun::saisie::texte;
use crate::error::{AppError, Resultat};

pub const ENTITE: &str = "eco_contribution";

/// Filières proposées : ameublement (REP éléments d'ameublement), PMCB (produits et matériaux
/// de construction du bâtiment), DEEE (équipements électriques), autre. La base n'impose que
/// la forme du code : une filière de plus ne demande pas de migration.
pub const FILIERES: [&str; 4] = ["ameublement", "pmcb", "deee", "autre"];

/// Ligne du barème.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EcoContribution {
    #[serde(default)]
    pub id: Option<i64>,
    pub filiere: String,
    /// Code de l'éco-organisme (ex. 2-01-03-1).
    pub code: String,
    pub libelle: String,
    /// 1/10 000 € HT par unité.
    #[serde(default)]
    pub montant: i64,
    #[serde(default = "vrai")]
    pub actif: bool,
    #[serde(default)]
    pub ordre: i64,
    /// Articles qui utilisent la ligne (lecture seule).
    #[serde(default)]
    pub articles: i64,
}

fn vrai() -> bool {
    true
}

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

pub fn lister(conn: &Connection) -> Resultat<Vec<EcoContribution>> {
    let mut stmt = conn.prepare(
        "SELECT e.id, e.filiere, e.code, e.libelle, e.montant, e.actif, e.ordre,
                (SELECT count(*) FROM articles_eco_contributions a WHERE a.eco_contribution_id = e.id)
           FROM eco_contributions e
          WHERE e.catalogue_id = ?1
          ORDER BY e.filiere, e.ordre, e.code COLLATE NOCASE",
    )?;
    let liste = stmt
        .query_map([catalogue_propre(conn)?], |r| {
            Ok(EcoContribution {
                id: r.get(0)?,
                filiere: r.get(1)?,
                code: r.get(2)?,
                libelle: r.get(3)?,
                montant: r.get(4)?,
                actif: r.get(5)?,
                ordre: r.get(6)?,
                articles: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Enregistre une ligne du barème (création ou modification), tracée dans l'historique.
pub fn enregistrer(conn: &Connection, saisie: EcoContribution) -> Resultat<i64> {
    let filiere = saisie.filiere.trim().to_string();
    if !FILIERES.contains(&filiere.as_str()) {
        return erreur("filiere", tr!("Choisissez la filière."));
    }
    let Some(code) = texte(Some(saisie.code.clone())) else {
        return erreur("code", tr!("Indiquez le code de l'éco-organisme."));
    };
    let Some(libelle) = texte(Some(saisie.libelle.clone())) else {
        return erreur("libelle", tr!("Le libellé est obligatoire."));
    };
    if saisie.montant < 0 {
        return erreur("montant", tr!("Le montant ne peut pas être négatif."));
    }
    let catalogue = catalogue_propre(conn)?;
    let ancienne = match saisie.id {
        Some(id) => Some(
            conn.query_row("SELECT filiere FROM eco_contributions WHERE id = ?1", [id], |r| r.get::<_, String>(0))
                .optional()?
                .ok_or_else(|| AppError::validation("id", tr!("Ligne du barème introuvable.")))?,
        ),
        None => None,
    };
    let pris: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM eco_contributions WHERE catalogue_id = ?1 AND filiere = ?2 AND code = ?3 AND id IS NOT ?4)",
        rusqlite::params![catalogue, filiere, code, saisie.id],
        |r| r.get(0),
    )?;
    if pris {
        return Err(AppError::Doublon { champ: "code".into(), message: tr!("Ce code figure déjà dans le barème de cette filière.") });
    }
    let id = match (saisie.id, ancienne) {
        (Some(id), Some(avant)) => {
            if avant != filiere && utilisee(conn, id)? > 0 {
                return erreur("filiere", tr!("Des articles utilisent cette ligne : sa filière ne peut plus changer."));
            }
            conn.execute(
                "UPDATE eco_contributions SET filiere = ?1, code = ?2, libelle = ?3, montant = ?4, actif = ?5 WHERE id = ?6",
                rusqlite::params![filiere, code, libelle, saisie.montant, saisie.actif, id],
            )?;
            id
        }
        _ => {
            conn.execute(
                "INSERT INTO eco_contributions (catalogue_id, filiere, code, libelle, montant, actif, ordre)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6,
                         (SELECT coalesce(max(ordre), 0) + 1 FROM eco_contributions WHERE catalogue_id = ?1))",
                rusqlite::params![catalogue, filiere, code, libelle, saisie.montant, saisie.actif],
            )?;
            conn.last_insert_rowid()
        }
    };
    Ok(id)
}

fn utilisee(conn: &Connection, id: i64) -> Resultat<i64> {
    Ok(conn.query_row("SELECT count(*) FROM articles_eco_contributions WHERE eco_contribution_id = ?1", [id], |r| r.get(0))?)
}

/// Supprime une ligne qu'aucun article n'utilise (sinon : la désactiver).
pub fn supprimer(conn: &mut Connection, id: i64) -> Resultat<()> {
    let tx = conn.transaction()?;
    let ligne: Option<(String, String)> =
        tx.query_row("SELECT code, libelle FROM eco_contributions WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    let Some((code, libelle)) = ligne else { return erreur("id", tr!("Ligne du barème introuvable.")) };
    let n = utilisee(&tx, id)?;
    if n > 0 {
        return erreur("id", tr!("Cette ligne sert à {n} article(s) : désactivez-la plutôt.", n = n));
    }
    tx.execute("DELETE FROM eco_contributions WHERE id = ?1", [id])?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Suppression, Some(&json!({ "code": code, "libelle": libelle })))?;
    tx.commit()?;
    Ok(())
}

/// Enregistre et trace une ligne (commande et catalogue d'exemple).
pub fn enregistrer_trace(tx: &rusqlite::Transaction<'_>, saisie: EcoContribution) -> Resultat<i64> {
    let creation = saisie.id.is_none();
    let id = enregistrer(tx, saisie.clone())?;
    let action = if creation { ActionAudit::Creation } else { ActionAudit::Modification };
    audit::tracer(tx, ENTITE, id, action, Some(&json!({ "code": saisie.code.trim(), "montant": saisie.montant })))?;
    Ok(id)
}
