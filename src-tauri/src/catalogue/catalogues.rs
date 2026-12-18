//! Catalogues fournisseurs (étape C5a) : création pour un fournisseur, réglages, suppression,
//! familles avec leur remise fournisseur et leur famille liée (docs/catalogue.md).
//!
//! Un catalogue fournisseur est en lecture seule : ses articles et ses familles viennent de
//! l'import de ses tarifs. Seuls se règlent ici son nom, son code, son état, et pour lui-même
//! ou chacune de ses familles une remise fournisseur et une famille liée du catalogue propre.

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::State;

use super::heritage::Familles;
use super::tarif_fournisseur::{FamilleLiee, OrigineRemise, TarifsFournisseurs};
use super::ModePrix;
use crate::tr;
use crate::commun::audit::{self, ActionAudit};
use crate::commun::saisie::texte;
use crate::db::Db;
use crate::error::{AppError, Resultat};

pub const ENTITE: &str = "catalogue";
/// Longueur maximale d'un code construit à partir du nom.
const LONGUEUR_CODE: usize = 30;

fn erreur<T>(champ: impl Into<String>, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

/// Un import d'un catalogue (historique).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCatalogue {
    pub id: i64,
    pub date: String,
    pub fichier: String,
    pub format: String,
    pub fabdis: Option<String>,
    pub partiel: bool,
    pub lignes: i64,
    pub crees: i64,
    pub modifies: i64,
    pub inchanges: i64,
    pub reactives: i64,
    pub archives: i64,
    pub erreurs: i64,
    pub familles_creees: i64,
    pub sauvegarde: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogueFournisseur {
    pub id: i64,
    pub code: String,
    pub nom: String,
    pub fournisseur_id: i64,
    pub fournisseur_nom: String,
    pub actif: bool,
    /// Remise fournisseur du catalogue entier (centièmes de %), si elle est saisie.
    pub remise: Option<i64>,
    /// Famille liée du catalogue entier.
    pub famille_liee: Option<FamilleLiee>,
    /// Articles actifs, archivés ; familles.
    pub articles: i64,
    pub archives: i64,
    pub familles: i64,
    pub dernier_import: Option<ImportCatalogue>,
    pub cree_le: String,
    pub modifie_le: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieCatalogue {
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub nom: String,
    /// À la création seulement : un catalogue reste à son fournisseur.
    #[serde(default)]
    pub fournisseur_id: Option<i64>,
    #[serde(default = "vrai")]
    pub actif: bool,
}

fn vrai() -> bool {
    true
}

/// Famille d'un catalogue fournisseur, avec ses réglages saisis et effectifs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilleCatalogue {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub code: String,
    pub nom: String,
    /// Toujours vrai (l'arbre des familles le lit).
    pub actif: bool,
    /// Articles actifs rangés directement dans la famille.
    pub articles: i64,
    /// Remise saisie sur la famille, et remise retenue (la plus proche) avec son origine.
    pub remise: Option<i64>,
    pub remise_effective: i64,
    pub origine_remise: OrigineRemise,
    /// Famille liée saisie sur la famille, et famille liée retenue.
    pub famille_liee_id: Option<i64>,
    pub famille_liee: Option<FamilleLiee>,
}

/// Réglage d'une famille (ou du catalogue entier si `famille_id` est vide).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReglageFamille {
    #[serde(default)]
    pub famille_id: Option<i64>,
    /// Centièmes de % ; vide : hérite (de la famille parente ou du catalogue).
    #[serde(default)]
    pub remise: Option<i64>,
    /// Famille du catalogue propre ; vide : hérite.
    #[serde(default)]
    pub famille_liee_id: Option<i64>,
}

fn ligne_import(r: &rusqlite::Row<'_>) -> rusqlite::Result<ImportCatalogue> {
    Ok(ImportCatalogue {
        id: r.get(0)?,
        date: r.get(1)?,
        fichier: r.get(2)?,
        format: r.get(3)?,
        fabdis: r.get(4)?,
        partiel: r.get(5)?,
        lignes: r.get(6)?,
        crees: r.get(7)?,
        modifies: r.get(8)?,
        inchanges: r.get(9)?,
        reactives: r.get(10)?,
        archives: r.get(11)?,
        erreurs: r.get(12)?,
        familles_creees: r.get(13)?,
        sauvegarde: r.get(14)?,
    })
}

const COLONNES_IMPORT: &str =
    "id, date, fichier, format, fabdis, partiel, lignes, crees, modifies, inchanges, reactives, archives, erreurs, familles_creees, sauvegarde";

/// Imports d'un catalogue, le plus récent d'abord.
pub fn imports(conn: &Connection, catalogue_id: i64) -> Resultat<Vec<ImportCatalogue>> {
    let mut stmt = conn.prepare(&format!("SELECT {COLONNES_IMPORT} FROM catalogues_imports WHERE catalogue_id = ?1 ORDER BY id DESC"))?;
    let imports = stmt.query_map([catalogue_id], ligne_import)?.collect::<rusqlite::Result<_>>()?;
    Ok(imports)
}

/// Catalogues fournisseurs, par nom.
pub fn lister(conn: &Connection) -> Resultat<Vec<CatalogueFournisseur>> {
    let ids: Vec<i64> = conn
        .prepare("SELECT id FROM catalogues WHERE type = 'fournisseur' ORDER BY nom COLLATE NOCASE, id")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    ids.into_iter().map(|id| lire(conn, id)).collect()
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<CatalogueFournisseur> {
    type Ligne = (i64, String, String, Option<i64>, String, bool, String, String);
    let (id, code, nom, fournisseur, fournisseur_nom, actif, cree_le, modifie_le): Ligne = conn
        .query_row(
            "SELECT c.id, c.code, c.nom, c.fournisseur_id, f.raison_sociale, c.actif, c.cree_le, c.modifie_le
               FROM catalogues c JOIN fournisseurs f ON f.id = c.fournisseur_id
              WHERE c.id = ?1 AND c.type = 'fournisseur'",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Ce catalogue fournisseur n'existe pas.")))?;
    let compte = |sql: &str| -> Resultat<i64> { Ok(conn.query_row(sql, [id], |r| r.get(0))?) };
    let tarifs = TarifsFournisseurs::charger(conn, &[id])?;
    Ok(CatalogueFournisseur {
        id,
        code,
        nom,
        fournisseur_id: fournisseur.unwrap_or_default(),
        fournisseur_nom,
        actif,
        remise: conn
            .query_row("SELECT remise FROM remises_fournisseurs WHERE catalogue_id = ?1 AND famille_id IS NULL", [id], |r| r.get(0))
            .optional()?,
        famille_liee: tarifs.famille_liee(id, None),
        articles: compte("SELECT count(*) FROM articles WHERE catalogue_id = ?1 AND statut <> 'archive'")?,
        archives: compte("SELECT count(*) FROM articles WHERE catalogue_id = ?1 AND statut = 'archive'")?,
        familles: compte("SELECT count(*) FROM familles_articles WHERE catalogue_id = ?1")?,
        dernier_import: conn
            .query_row(
                &format!("SELECT {COLONNES_IMPORT} FROM catalogues_imports WHERE catalogue_id = ?1 ORDER BY id DESC LIMIT 1"),
                [id],
                ligne_import,
            )
            .optional()?,
        cree_le,
        modifie_le,
    })
}

fn code_pris(conn: &Connection, code: &str, id: Option<i64>) -> Resultat<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM catalogues WHERE code = ?1 COLLATE NOCASE AND id IS NOT ?2)",
        params![code, id],
        |r| r.get(0),
    )?)
}

/// Crée ou modifie un catalogue fournisseur (nom, code, état).
pub fn enregistrer(tx: &Transaction<'_>, saisie: SaisieCatalogue) -> Resultat<i64> {
    let Some(nom) = texte(Some(saisie.nom.clone())) else {
        return erreur("nom", tr!("Le nom du catalogue est obligatoire."));
    };
    let code = match texte(saisie.code.clone()).map(|c| c.to_uppercase()) {
        Some(c) if code_pris(tx, &c, saisie.id)? => {
            return Err(AppError::Doublon { champ: "code".into(), message: tr!("Ce code est déjà utilisé par un autre catalogue.") })
        }
        Some(c) => c,
        None => crate::commun::saisie::code_depuis_nom(&nom, LONGUEUR_CODE, "CATALOGUE", |c| code_pris(tx, c, saisie.id))?,
    };
    match saisie.id {
        None => {
            let Some(fournisseur) = saisie.fournisseur_id else {
                return erreur("fournisseurId", tr!("Choisissez le fournisseur du catalogue."));
            };
            let archive: Option<bool> =
                tx.query_row("SELECT archive FROM fournisseurs WHERE id = ?1", [fournisseur], |r| r.get(0)).optional()?;
            match archive {
                None => return erreur("fournisseurId", tr!("Ce fournisseur n'existe pas.")),
                Some(true) => return erreur("fournisseurId", tr!("Ce fournisseur est archivé.")),
                Some(false) => {}
            }
            tx.execute(
                "INSERT INTO catalogues (code, nom, type, fournisseur_id, actif) VALUES (?1, ?2, 'fournisseur', ?3, ?4)",
                params![code, nom, fournisseur, saisie.actif],
            )?;
            let id = tx.last_insert_rowid();
            audit::tracer(tx, ENTITE, id, ActionAudit::Creation, Some(&json!({ "code": code, "nom": nom })))?;
            Ok(id)
        }
        Some(id) => {
            let avant = lire(tx, id)?;
            if avant.code == code && avant.nom == nom && avant.actif == saisie.actif {
                return Ok(id);
            }
            tx.execute(
                "UPDATE catalogues SET code = ?1, nom = ?2, actif = ?3, modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?4",
                params![code, nom, saisie.actif, id],
            )?;
            let champs: Vec<&str> = [("code", avant.code != code), ("nom", avant.nom != nom), ("actif", avant.actif != saisie.actif)]
                .into_iter()
                .filter_map(|(c, change)| change.then_some(c))
                .collect();
            audit::tracer(tx, ENTITE, id, ActionAudit::Modification, Some(&json!({ "champs": champs })))?;
            Ok(id)
        }
    }
}

/// Supprime un catalogue, ses familles et ses articles, sauf si des documents ou des ouvrages
/// utilisent ses articles (il se désactive alors).
pub fn supprimer(tx: &Transaction<'_>, id: i64) -> Resultat<()> {
    let catalogue = lire(tx, id)?;
    let utilise: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM documents_vente_lignes l JOIN articles a ON a.id = l.article_id WHERE a.catalogue_id = ?1)
             OR EXISTS (SELECT 1 FROM articles_composants c JOIN articles a ON a.id = c.article_id WHERE a.catalogue_id = ?1)",
        [id],
        |r| r.get(0),
    )?;
    if utilise {
        return erreur("id", tr!("Des documents ou des ouvrages utilisent des articles de ce catalogue : désactivez-le plutôt."));
    }
    tx.execute("DELETE FROM articles WHERE catalogue_id = ?1", [id])?;
    tx.execute("DELETE FROM familles_articles WHERE catalogue_id = ?1", [id])?;
    tx.execute("DELETE FROM catalogues WHERE id = ?1", [id])?;
    audit::tracer(tx, ENTITE, id, ActionAudit::Suppression, Some(&json!({ "code": catalogue.code, "nom": catalogue.nom })))?;
    Ok(())
}

/// Familles d'un catalogue fournisseur (ordre de l'arbre : parent, nom), avec leurs réglages.
pub fn familles(conn: &Connection, catalogue_id: i64) -> Resultat<Vec<FamilleCatalogue>> {
    lire(conn, catalogue_id)?;
    let tarifs = TarifsFournisseurs::charger(conn, &[catalogue_id])?;
    let mut nombres: HashMap<i64, i64> = HashMap::new();
    let mut stmt =
        conn.prepare("SELECT famille_id, count(*) FROM articles WHERE catalogue_id = ?1 AND statut <> 'archive' AND famille_id IS NOT NULL GROUP BY famille_id")?;
    for n in stmt.query_map([catalogue_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (f, n) = n?;
        nombres.insert(f, n);
    }
    let mut stmt = conn.prepare(
        "SELECT f.id, f.parent_id, f.code, f.nom, f.famille_liee_id, r.remise
           FROM familles_articles f
           LEFT JOIN remises_fournisseurs r ON r.catalogue_id = f.catalogue_id AND r.famille_id = f.id
          WHERE f.catalogue_id = ?1
          ORDER BY f.ordre, f.nom COLLATE NOCASE, f.id",
    )?;
    let familles = stmt
        .query_map([catalogue_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, Option<i64>>(4)?, r.get::<_, Option<i64>>(5)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(familles
        .into_iter()
        .map(|(id, parent_id, code, nom, famille_liee_id, remise)| {
            let (remise_effective, origine_remise) = tarifs.remise(catalogue_id, Some(id));
            FamilleCatalogue {
                id,
                parent_id,
                code,
                nom,
                actif: true,
                articles: nombres.get(&id).copied().unwrap_or(0),
                remise,
                remise_effective,
                origine_remise,
                famille_liee_id,
                famille_liee: tarifs.famille_liee(catalogue_id, Some(id)),
            }
        })
        .collect())
}

/// Règle la remise fournisseur et la famille liée d'une famille, ou du catalogue entier.
pub fn regler(tx: &Transaction<'_>, catalogue_id: i64, r: &ReglageFamille) -> Resultat<()> {
    let catalogue = lire(tx, catalogue_id)?;
    if let Some(f) = r.famille_id {
        let du_catalogue: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM familles_articles WHERE id = ?1 AND catalogue_id = ?2)",
            params![f, catalogue_id],
            |r| r.get(0),
        )?;
        if !du_catalogue {
            return erreur("familleId", tr!("Cette famille n'appartient pas à ce catalogue."));
        }
    }
    if let Some(remise) = r.remise {
        if !(0..=10_000).contains(&remise) {
            return erreur("remise", tr!("La remise fournisseur est comprise entre 0 et 100 %."));
        }
    }
    if let Some(lien) = r.famille_liee_id {
        let nom: Option<(String, bool)> = tx
            .query_row(
                "SELECT nom, actif FROM familles_articles WHERE id = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
                [lien],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((nom, _actif)) = nom else {
            return erreur("familleLieeId", tr!("Choisissez une famille de « Mes articles »."));
        };
        let reglages = Familles::charger(tx)?.reglages(Some(lien), None, None, None);
        if reglages.mode == ModePrix::Coefficient && reglages.coefficient.is_none() {
            return erreur(
                "familleLieeId",
                tr!("La famille « {nom} » est au coefficient sans en indiquer : indiquez-le sur la famille ou une famille parente.", nom = nom),
            );
        }
    }
    // Remise : remplacée, ou retirée (la famille hérite alors).
    tx.execute(
        "DELETE FROM remises_fournisseurs WHERE catalogue_id = ?1 AND famille_id IS ?2",
        params![catalogue_id, r.famille_id],
    )?;
    if let Some(remise) = r.remise {
        tx.execute(
            "INSERT INTO remises_fournisseurs (catalogue_id, famille_id, remise) VALUES (?1, ?2, ?3)",
            params![catalogue_id, r.famille_id, remise],
        )?;
    }
    match r.famille_id {
        Some(f) => tx.execute("UPDATE familles_articles SET famille_liee_id = ?1 WHERE id = ?2", params![r.famille_liee_id, f])?,
        None => tx.execute("UPDATE catalogues SET famille_liee_id = ?1 WHERE id = ?2", params![r.famille_liee_id, catalogue_id])?,
    };
    tx.execute("UPDATE catalogues SET modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1", [catalogue_id])?;
    let famille: Option<String> = match r.famille_id {
        Some(f) => Some(tx.query_row("SELECT code FROM familles_articles WHERE id = ?1", [f], |r| r.get(0))?),
        None => None,
    };
    audit::tracer(
        tx,
        ENTITE,
        catalogue.id,
        ActionAudit::Modification,
        Some(&json!({ "champs": ["remise", "familleLiee"], "famille": famille, "remise": r.remise, "familleLieeId": r.famille_liee_id })),
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Commandes
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn lister_catalogues_fournisseurs(db: State<'_, Db>) -> Resultat<Vec<CatalogueFournisseur>> {
    lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn lire_catalogue_fournisseur(db: State<'_, Db>, id: i64) -> Resultat<CatalogueFournisseur> {
    lire(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn enregistrer_catalogue_fournisseur(db: State<'_, Db>, catalogue: SaisieCatalogue) -> Resultat<CatalogueFournisseur> {
    let mut conn = db.connexion()?;
    let tx = conn.transaction()?;
    let id = enregistrer(&tx, catalogue)?;
    tx.commit()?;
    lire(&conn, id)
}

#[tauri::command]
pub async fn supprimer_catalogue_fournisseur(db: State<'_, Db>, id: i64) -> Resultat<()> {
    let mut conn = db.connexion()?;
    let tx = conn.transaction()?;
    supprimer(&tx, id)?;
    tx.commit()?;
    Ok(())
}

#[tauri::command]
pub async fn lister_imports_catalogue(db: State<'_, Db>, id: i64) -> Resultat<Vec<ImportCatalogue>> {
    imports(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn lister_familles_catalogue(db: State<'_, Db>, id: i64) -> Resultat<Vec<FamilleCatalogue>> {
    familles(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn regler_famille_fournisseur(db: State<'_, Db>, id: i64, reglage: ReglageFamille) -> Resultat<Vec<FamilleCatalogue>> {
    let mut conn = db.connexion()?;
    let tx = conn.transaction()?;
    regler(&tx, id, &reglage)?;
    tx.commit()?;
    familles(&conn, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    fn fournisseur(conn: &Connection, nom: &str, archive: bool) -> i64 {
        conn.execute(
            "INSERT INTO fournisseurs (code, raison_sociale, compte_collectif, archive) VALUES (?1, ?2, '401', ?3)",
            params![format!("FRS{nom}"), nom, archive],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn creer(conn: &mut Connection, saisie: SaisieCatalogue) -> Resultat<i64> {
        let tx = conn.transaction()?;
        let id = enregistrer(&tx, saisie)?;
        tx.commit()?;
        Ok(id)
    }

    #[test]
    fn creation_modification_suppression() {
        let mut conn = ouvrir_en_memoire();
        let scierie = fournisseur(&conn, "Scierie du Jura", false);
        let ancien = fournisseur(&conn, "Ancien", true);
        let saisie = |nom: &str, f: i64| SaisieCatalogue { nom: nom.into(), fournisseur_id: Some(f), actif: true, ..Default::default() };
        assert!(creer(&mut conn, saisie("", scierie)).is_err(), "nom obligatoire");
        assert!(creer(&mut conn, saisie("Ancien tarif", ancien)).is_err(), "fournisseur archivé");
        let id = creer(&mut conn, saisie("Scierie du Jura 2026", scierie)).unwrap();
        let c = lire(&conn, id).unwrap();
        assert_eq!((c.code.as_str(), c.fournisseur_nom.as_str(), c.articles, c.remise), ("SCIERIE_DU_JURA_2026", "Scierie du Jura", 0, None));
        // Un deuxième catalogue du même nom : code suivant ; code saisi en double refusé.
        let deux = creer(&mut conn, saisie("Scierie du Jura 2026", scierie)).unwrap();
        assert_eq!(lire(&conn, deux).unwrap().code, "SCIERIE_DU_JURA_2026_2");
        assert!(matches!(creer(&mut conn, SaisieCatalogue { code: Some("mes_articles".into()), ..saisie("X", scierie) }), Err(AppError::Doublon { .. })));
        // Modification : nom et état ; le fournisseur ne change pas.
        creer(&mut conn, SaisieCatalogue { id: Some(deux), nom: "Scierie 2025".into(), actif: false, code: Some("SCIERIE_2025".into()), fournisseur_id: Some(ancien) }).unwrap();
        let c = lire(&conn, deux).unwrap();
        assert_eq!((c.nom.as_str(), c.actif, c.fournisseur_id), ("Scierie 2025", false, scierie));
        assert_eq!(lister(&conn).unwrap().len(), 2);
        // Suppression : refusée quand une ligne de document utilise un article du catalogue.
        let unite: i64 = conn.query_row("SELECT id FROM unites ORDER BY id LIMIT 1", [], |r| r.get(0)).unwrap();
        conn.execute("INSERT INTO familles_articles (id, catalogue_id, code, nom) VALUES (70, ?1, 'BOIS', 'Bois')", [id]).unwrap();
        conn.execute(&format!("INSERT INTO articles (id, catalogue_id, code, designation, nature, unite_id, famille_id) VALUES (700, {id}, 'CHE', 'Chêne', 'fourniture', {unite}, 70)"), []).unwrap();
        let tx = conn.transaction().unwrap();
        supprimer(&tx, id).unwrap();
        tx.commit().unwrap();
        assert!(lire(&conn, id).is_err());
        assert_eq!(conn.query_row("SELECT count(*) FROM articles WHERE id = 700", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        conn.execute("INSERT INTO familles_articles (id, catalogue_id, code, nom) VALUES (71, ?1, 'BOIS', 'Bois')", [deux]).unwrap();
        conn.execute(&format!("INSERT INTO articles (id, catalogue_id, code, designation, nature, unite_id, famille_id) VALUES (701, {deux}, 'CHE', 'Chêne', 'fourniture', {unite}, 71)"), []).unwrap();
        conn.execute("INSERT INTO clients (id, code, type, nom, compte_collectif) VALUES (1, 'CLI1', 'particulier', 'Essai', '411')", []).unwrap();
        conn.execute(
            "INSERT INTO documents_vente (id, type, numero, client_id, client_code, client_type, client_nom, date, etat)
             VALUES (1, 'devis', 'D-1', 1, 'CLI1', 'particulier', 'Essai', '2026-12-12', 'en_cours')",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO documents_vente_lignes (document_id, ordre, type, article_id, designation) VALUES (1, 1, 'article', 701, 'Chêne')", []).unwrap();
        let tx = conn.transaction().unwrap();
        assert!(supprimer(&tx, deux).unwrap_err().to_string().contains("désactivez-le"));
    }

    #[test]
    fn remises_et_familles_liees() {
        let mut conn = ouvrir_en_memoire();
        let f = fournisseur(&conn, "Scierie", false);
        let id = creer(&mut conn, SaisieCatalogue { nom: "Scierie".into(), fournisseur_id: Some(f), actif: true, ..Default::default() }).unwrap();
        conn.execute("INSERT INTO familles_articles (id, catalogue_id, code, nom) VALUES (80, ?1, 'BOIS', 'Bois')", [id]).unwrap();
        conn.execute("INSERT INTO familles_articles (id, catalogue_id, code, nom, parent_id) VALUES (81, ?1, 'BOIS/FEUIL', 'Feuillus', 80)", [id]).unwrap();
        conn.execute("INSERT INTO familles_articles (id, catalogue_id, code, nom, mode_prix, coefficient) VALUES (90, 1, 'BOIS_MASSIF', 'Bois massif', 'coefficient', 1350)", []).unwrap();
        conn.execute("INSERT INTO familles_articles (id, catalogue_id, code, nom, mode_prix) VALUES (91, 1, 'SANS_COEF', 'Sans coefficient', 'coefficient')", []).unwrap();
        let regler_avec = |conn: &mut Connection, r: ReglageFamille| -> Resultat<()> {
            let tx = conn.transaction()?;
            regler(&tx, id, &r)?;
            tx.commit()?;
            Ok(())
        };
        regler_avec(&mut conn, ReglageFamille { famille_id: None, remise: Some(1000), famille_liee_id: None }).unwrap();
        regler_avec(&mut conn, ReglageFamille { famille_id: Some(81), remise: Some(3000), famille_liee_id: Some(90) }).unwrap();
        let liste = familles(&conn, id).unwrap();
        let bois = liste.iter().find(|x| x.id == 80).unwrap();
        let feuillus = liste.iter().find(|x| x.id == 81).unwrap();
        assert_eq!((bois.remise, bois.remise_effective, &bois.origine_remise), (None, 1000, &OrigineRemise::Catalogue));
        assert_eq!((feuillus.remise, feuillus.remise_effective, feuillus.famille_liee.as_ref().map(|l| l.id)), (Some(3000), 3000, Some(90)));
        assert_eq!(lire(&conn, id).unwrap().remise, Some(1000));
        // Refus : remise hors bornes, famille d'un autre catalogue ou propre au coefficient sans coefficient.
        assert!(regler_avec(&mut conn, ReglageFamille { famille_id: Some(81), remise: Some(12_000), famille_liee_id: None }).is_err());
        assert!(regler_avec(&mut conn, ReglageFamille { famille_id: Some(90), remise: Some(100), famille_liee_id: None }).is_err());
        let e = regler_avec(&mut conn, ReglageFamille { famille_id: Some(81), remise: None, famille_liee_id: Some(91) }).unwrap_err();
        assert!(e.to_string().contains("Sans coefficient"), "{e}");
        assert!(regler_avec(&mut conn, ReglageFamille { famille_id: Some(81), remise: None, famille_liee_id: Some(80) }).is_err(), "famille fournisseur");
        // Retirer la remise : la famille hérite du catalogue ; le lien du catalogue entier.
        regler_avec(&mut conn, ReglageFamille { famille_id: Some(81), remise: None, famille_liee_id: None }).unwrap();
        regler_avec(&mut conn, ReglageFamille { famille_id: None, remise: Some(1000), famille_liee_id: Some(90) }).unwrap();
        let feuillus = familles(&conn, id).unwrap().into_iter().find(|x| x.id == 81).unwrap();
        assert_eq!((feuillus.remise_effective, feuillus.famille_liee.map(|l| (l.id, l.depuis))), (1000, Some((90, None))));
        // Une famille propre liée ne se supprime pas.
        assert!(super::super::familles::supprimer(&conn, 90).unwrap_err().to_string().contains("liées"));
    }
}
