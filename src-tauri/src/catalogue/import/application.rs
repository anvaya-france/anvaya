//! Écriture d'un import : copie de sécurité de la base, puis une seule transaction (familles,
//! articles, données importées, archivages, historique, réglages mémorisés, journal). Seules
//! les lignes qui ont changé sont écrites.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, Connection, Transaction};
use serde::Serialize;
use serde_json::json;

use super::analyse::{self, Action, Compteurs, EtatCatalogue, FichierLu, Plan};
use super::correspondance::ReglagesImport;
use super::valeurs;
use crate::catalogue::catalogues::{self, ImportCatalogue};
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};

/// Résultat d'un import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanImport {
    pub compteurs: Compteurs,
    pub import: ImportCatalogue,
    /// Ouvrages dont un composant a été archivé.
    pub ouvrages_touches: Vec<analyse::OuvrageTouche>,
}

/// Importe `lu` dans le catalogue : compare de nouveau (l'état a pu changer depuis l'aperçu),
/// refuse ce qui bloque avant toute copie, sauvegarde (`dossier_sauvegardes`), puis écrit.
pub fn importer(
    conn: &mut Connection,
    catalogue_id: i64,
    lu: &FichierLu,
    reglages: &ReglagesImport,
    partiel: bool,
    nom_fichier: &str,
    dossier_sauvegardes: Option<&Path>,
) -> Resultat<BilanImport> {
    catalogues::lire(conn, catalogue_id)?;
    let etat = EtatCatalogue::charger(conn, catalogue_id)?;
    let plan = analyse::comparer(lu, &etat, reglages, partiel);
    if let Some(message) = plan.blocage() {
        return Err(AppError::validation("fichier", message));
    }
    let sauvegarde = match dossier_sauvegardes {
        Some(dossier) => Some(crate::sauvegarde::sauvegarde_avant_import(conn, dossier)?),
        None => None,
    };
    let tx = conn.transaction()?;
    let id_import = ecrire(&tx, catalogue_id, lu, reglages, &etat, &plan, partiel, nom_fichier, sauvegarde.as_deref())?;
    tx.commit()?;
    let import = catalogues::imports(conn, catalogue_id)?
        .into_iter()
        .find(|i| i.id == id_import)
        .ok_or_else(|| AppError::base(crate::tr!("Import introuvable après écriture.")))?;
    Ok(BilanImport { compteurs: plan.compteurs, import, ouvrages_touches: plan.ouvrages_touches })
}

#[allow(clippy::too_many_arguments)]
fn ecrire(
    tx: &Transaction<'_>,
    catalogue_id: i64,
    lu: &FichierLu,
    reglages: &ReglagesImport,
    etat: &EtatCatalogue,
    plan: &Plan,
    partiel: bool,
    nom_fichier: &str,
    sauvegarde: Option<&Path>,
) -> Resultat<i64> {
    // Familles : les existantes, puis les nouvelles (parentes d'abord).
    let mut familles: HashMap<String, i64> = etat.familles.iter().map(|(code, f)| (code.clone(), f.id)).collect();
    let mut ordre: i64 = tx.query_row("SELECT coalesce(max(ordre), 0) FROM familles_articles WHERE catalogue_id = ?1", [catalogue_id], |r| r.get(0))?;
    {
        let mut inserer = tx.prepare_cached("INSERT INTO familles_articles (catalogue_id, parent_id, code, nom, ordre) VALUES (?1, ?2, ?3, ?4, ?5)")?;
        for f in &plan.familles {
            ordre += 1;
            let parent = f.parent.as_ref().and_then(|p| familles.get(p)).copied();
            inserer.execute(params![catalogue_id, parent, f.code, f.nom, ordre])?;
            familles.insert(f.code.to_ascii_lowercase(), tx.last_insert_rowid());
        }
    }
    {
        let mut creer = tx.prepare_cached(
            "INSERT INTO articles (catalogue_id, code, designation, description, nature, type, famille_id, unite_id, taux_tva_id,
                                   prix_vente, code_barre, statut)
             VALUES (?1, ?2, ?3, ?4, 'fourniture', 'simple', ?5, ?6, ?7, ?8, ?9, ?10)",
        )?;
        let mut modifier = tx.prepare_cached(
            "UPDATE articles SET code = ?2, designation = ?3, description = ?4, famille_id = ?5, unite_id = ?6, taux_tva_id = ?7,
                                 prix_vente = ?8, code_barre = ?9, statut = ?10, modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
              WHERE id = ?1",
        )?;
        let mut importes = tx.prepare_cached(
            "INSERT OR REPLACE INTO articles_importes
                 (article_id, marque, reference_fabricant, prix_fichier, quantite_prix, date_prix, etat, recherche, empreinte)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        for lp in &plan.lignes {
            if matches!(lp.action, Action::Inchange | Action::Ignore) {
                continue;
            }
            let l = &lu.lignes[lp.index];
            let famille = lp.famille.as_ref().and_then(|f| familles.get(&f.to_ascii_lowercase())).copied();
            let statut = if lp.archive { "archive" } else { "actif" };
            let id = match lp.article_id {
                Some(id) => {
                    modifier.execute(params![
                        id, l.reference, l.designation, l.description, famille, lp.unite_id, lp.taux_tva_id, l.prix_public, l.ean, statut
                    ])?;
                    id
                }
                None => {
                    creer.execute(params![
                        catalogue_id, l.reference, l.designation, l.description, famille, lp.unite_id, lp.taux_tva_id, l.prix_public, l.ean, statut
                    ])?;
                    tx.last_insert_rowid()
                }
            };
            let recherche = valeurs::recherche(&[
                &l.reference,
                &l.designation,
                l.marque.as_deref().unwrap_or(""),
                l.ean.as_deref().unwrap_or(""),
                l.reference_fabricant.as_deref().unwrap_or(""),
            ]);
            importes.execute(params![
                id,
                l.marque,
                l.reference_fabricant,
                l.prix_fichier,
                l.quantite_prix,
                l.date_prix,
                l.etat.as_str(),
                recherche,
                lp.empreinte
            ])?;
        }
        let mut archiver = tx.prepare_cached(
            "UPDATE articles SET statut = 'archive', modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
        )?;
        for id in &plan.archiver {
            archiver.execute([id])?;
        }
    }
    let c = &plan.compteurs;
    tx.execute(
        "INSERT INTO catalogues_imports
             (catalogue_id, fichier, format, fabdis, partiel, lignes, crees, modifies, inchanges, reactives, archives, erreurs,
              familles_creees, sauvegarde)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            catalogue_id,
            nom_fichier,
            lu.format.as_str(),
            lu.fabdis,
            partiel,
            c.lignes as i64,
            c.crees as i64,
            c.modifies as i64,
            c.inchanges as i64,
            c.reactives as i64,
            c.archives as i64,
            c.erreurs as i64,
            c.familles_creees as i64,
            sauvegarde.map(|s| s.to_string_lossy().into_owned()),
        ],
    )?;
    let id_import = tx.last_insert_rowid();
    // Réglages mémorisés : la lecture effectivement retenue (détectée ou choisie).
    let mut memorises = reglages.clone();
    memorises.lecture.feuille = lu.feuille.clone();
    memorises.lecture.ligne_entete = Some(lu.ligne_entete);
    memorises.lecture.encodage = lu.encodage;
    memorises.lecture.separateur = lu.separateur.map(|s| if s == '\t' { "\\t".to_string() } else { s.to_string() });
    memorises.lecture.virgule_decimale = Some(lu.virgule_decimale);
    tx.execute(
        "UPDATE catalogues SET reglages_import = ?1, modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?2",
        params![serde_json::to_string(&memorises).map_err(|e| AppError::base(e.to_string()))?, catalogue_id],
    )?;
    audit::tracer(
        tx,
        catalogues::ENTITE,
        catalogue_id,
        ActionAudit::Modification,
        Some(&json!({ "champs": ["import"], "fichier": nom_fichier, "compteurs": c, "partiel": partiel })),
    )?;
    Ok(id_import)
}

/// Réglages mémorisés d'un catalogue (dernier import réussi).
pub fn reglages_memorises(conn: &Connection, catalogue_id: i64) -> Resultat<Option<ReglagesImport>> {
    let texte: Option<String> = conn.query_row("SELECT reglages_import FROM catalogues WHERE id = ?1", [catalogue_id], |r| r.get(0))?;
    Ok(texte.and_then(|t| serde_json::from_str(&t).ok()))
}
