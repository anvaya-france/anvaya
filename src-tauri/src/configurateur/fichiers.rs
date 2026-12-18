//! Fichiers joints aux réponses « Fichier » d'un produit configuré (étape C7b) : un plan, une
//! photo… La réponse vaut `{"fichier": id, "nom": "plan.pdf"}` dans la saisie ; la copie de
//! configuration de la ligne la garde, à travers toute la chaîne des ventes.
//!
//! Rangés dans la base (table `fichiers_configuration`, donc dans les sauvegardes), 10 Mo au
//! plus, un seul exemplaire par contenu. Un fichier qu'aucune ligne de document ne désigne est
//! retiré au démarrage, deux jours après son ajout (un assistant ouvert, un devis pas encore
//! enregistré le gardent d'ici là). Jamais envoyés par email ; le PDF n'imprime que leur nom.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::catalogue::medias::lire_fichier;
use crate::commun::fichiers::nom_sur;
use crate::db::Db;
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::impression::fichiers::empreinte;

/// Fichier joint, tel que la réponse et l'écran le montrent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FichierJoint {
    pub fichier: i64,
    pub nom: String,
    pub type_mime: String,
    pub taille: i64,
}

/// Range le fichier du chemin donné (un contenu déjà rangé est repris, et rajeuni : le
/// nettoyage ne le retire pas avant qu'une ligne puisse le désigner).
pub fn ajouter(conn: &Connection, chemin: &Path) -> Resultat<FichierJoint> {
    let f = lire_fichier(chemin)?;
    let sha = empreinte(&f.octets);
    let taille = f.octets.len() as i64;
    let existant: Option<i64> = conn.query_row("SELECT id FROM fichiers_configuration WHERE sha256 = ?1", [&sha], |r| r.get(0)).optional()?;
    let id = match existant {
        Some(id) => {
            conn.execute("UPDATE fichiers_configuration SET cree_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1", [id])?;
            id
        }
        None => {
            conn.execute(
                "INSERT INTO fichiers_configuration (sha256, nom, type_mime, taille, contenu) VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![sha, f.nom, f.mime, taille, f.octets],
            )?;
            conn.last_insert_rowid()
        }
    };
    Ok(FichierJoint { fichier: id, nom: f.nom, type_mime: f.mime, taille })
}

/// Le fichier rangé sous cet identifiant (nom de son premier ajout) ; `None` s'il n'existe pas.
pub fn infos(conn: &Connection, id: i64) -> Resultat<Option<FichierJoint>> {
    Ok(conn
        .query_row("SELECT id, nom, type_mime, taille FROM fichiers_configuration WHERE id = ?1", [id], |r| {
            Ok(FichierJoint { fichier: r.get(0)?, nom: r.get(1)?, type_mime: r.get(2)?, taille: r.get(3)? })
        })
        .optional()?)
}

fn contenu(conn: &Connection, id: i64) -> Resultat<Vec<u8>> {
    conn.query_row("SELECT contenu FROM fichiers_configuration WHERE id = ?1", [id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| AppError::validation("fichier", tr!("Ce fichier joint n'existe plus.")))
}

/// Retire les fichiers qu'aucune ligne de document ne désigne, ajoutés il y a plus de deux
/// jours ; le nombre retiré.
pub fn nettoyer(conn: &Connection) -> Resultat<usize> {
    Ok(conn.execute(
        "DELETE FROM fichiers_configuration
          WHERE cree_le < strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-2 days')
            AND id NOT IN (
                SELECT j.value FROM documents_vente_lignes l, json_tree(l.configuration) j
                 WHERE l.configuration IS NOT NULL AND j.key = 'fichier' AND j.type = 'integer')
            -- Les cas de test gardent aussi leurs fichiers (audit de l'assistant).
            AND id NOT IN (
                SELECT j.value FROM modeles_cas_test c, json_tree(c.saisie) j WHERE j.key = 'fichier' AND j.type = 'integer')",
        [],
    )?)
}

#[tauri::command]
pub async fn ajouter_fichier_configuration(db: State<'_, Db>, chemin: String) -> Resultat<FichierJoint> {
    ajouter(&*db.connexion()?, Path::new(&chemin))
}

/// Ouvre un fichier joint avec l'application de Windows (copie dans le dossier temporaire).
#[tauri::command]
pub async fn ouvrir_fichier_configuration(app: AppHandle, db: State<'_, Db>, fichier: i64) -> Resultat<()> {
    // Le nom (et son extension) est celui gardé avec le fichier, jamais celui de l'écran.
    let (octets, nom) = {
        let conn = db.connexion()?;
        let Some(f) = infos(&conn, fichier)? else { return Err(AppError::validation("fichier", tr!("Ce fichier joint n'existe plus."))) };
        (contenu(&conn, fichier)?, f.nom)
    };
    // Liste blanche (audit) : un programme, un script ou un document à macros ne s'ouvre pas.
    if !crate::commun::fichiers::ouvrable(&nom) {
        return Err(AppError::validation("fichier", crate::commun::fichiers::refus_ouverture(&nom)));
    }
    // i18n-ignorer : nom de dossier (la phase 4 décidera)
    let chemin = crate::commun::fichiers::copie_temporaire("Fichiers", &format!("{fichier}-{}", nom_sur(&nom)), &octets)
        .map_err(|e| AppError::validation("fichier", tr!("Copie impossible (le fichier est peut-être encore ouvert) : {erreur}", erreur = e)))?;
    app.opener()
        .open_path(chemin.display().to_string(), None::<&str>)
        .map_err(|e| AppError::validation("fichier", tr!("Le fichier n'a pas pu être ouvert : {erreur}", erreur = e)))
}

/// Enregistre un fichier joint sous le chemin choisi.
#[tauri::command]
pub async fn enregistrer_fichier_configuration(db: State<'_, Db>, fichier: i64, chemin: String) -> Resultat<()> {
    let conn = db.connexion()?;
    let Some(f) = infos(&conn, fichier)? else { return Err(AppError::validation("fichier", tr!("Ce fichier joint n'existe plus."))) };
    crate::commun::fichiers::meme_extension(&f.nom, &chemin).map_err(|m| AppError::validation("chemin", m))?;
    let octets = contenu(&conn, fichier)?;
    drop(conn);
    std::fs::write(&chemin, octets).map_err(|e| AppError::validation("chemin", tr!("Enregistrement impossible : {erreur}", erreur = e)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    fn dossier(nom: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("anvaya-fichiers-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn ajout_dedoublonne_limite_et_nettoyage() {
        let mut conn = ouvrir_en_memoire();
        let d = dossier("ajout");
        std::fs::write(d.join("plan.pdf"), b"%PDF-1.7 plan").unwrap();
        std::fs::write(d.join("copie.pdf"), b"%PDF-1.7 plan").unwrap();
        let a = ajouter(&conn, &d.join("plan.pdf")).unwrap();
        assert_eq!((a.nom.as_str(), a.type_mime.as_str(), a.taille), ("plan.pdf", "application/pdf", 13));
        let b = ajouter(&conn, &d.join("copie.pdf")).unwrap();
        assert_eq!((b.fichier, b.nom.as_str()), (a.fichier, "copie.pdf"), "même contenu : même fichier, nom de cet ajout");
        assert_eq!(infos(&conn, a.fichier).unwrap().unwrap().nom, "plan.pdf");
        // Vide, trop gros : refusés.
        std::fs::write(d.join("vide.txt"), b"").unwrap();
        assert!(ajouter(&conn, &d.join("vide.txt")).unwrap_err().to_string().contains("vide"));
        std::fs::write(d.join("gros.bin"), vec![0u8; 10 * 1024 * 1024 + 1]).unwrap();
        assert!(ajouter(&conn, &d.join("gros.bin")).unwrap_err().to_string().contains("10 Mo"));

        // Nettoyage : récent, gardé ; ancien et désigné par une ligne, gardé ; ancien et seul, retiré.
        std::fs::write(d.join("photo.jpg"), b"\xFF\xD8\xFF photo").unwrap();
        let photo = ajouter(&conn, &d.join("photo.jpg")).unwrap();
        assert_eq!(nettoyer(&conn).unwrap(), 0, "ajoutés à l'instant");
        conn.execute("UPDATE fichiers_configuration SET cree_le = '2000-01-01T00:00:00Z'", []).unwrap();
        // Une ligne de devis dont la copie désigne le plan.
        crate::catalogue::exemple::installer(&mut conn).unwrap();
        let article: i64 = conn.query_row("SELECT id FROM articles WHERE code = 'MO-POSE'", [], |r| r.get(0)).unwrap();
        let client = crate::ventes::tests::particulier(&mut conn, "Fichier", None);
        let ligne = crate::ventes::model::SaisieLigne {
            type_ligne: crate::commun::calcul::TypeLigne::Article,
            article_id: Some(article),
            designation: "Fenêtre".into(),
            quantite: 1000,
            prix_unitaire: 10_000,
            taux_tva_id: Some(crate::ventes::tests::taux(&conn, 2000)),
            configuration: Some(serde_json::json!({
                "version": 1, "article": { "id": article },
                "saisie": { "reponses": { "plan": { "fichier": a.fichier, "nom": "plan.pdf" } }, "sousProduits": {} }
            })),
            ..Default::default()
        };
        crate::ventes::repo::creer(&mut conn, crate::ventes::tests::devis(client, vec![ligne])).unwrap();
        assert_eq!(nettoyer(&conn).unwrap(), 1);
        assert!(infos(&conn, a.fichier).unwrap().is_some() && infos(&conn, photo.fichier).unwrap().is_none());
        // Un contenu repris est rajeuni : pas retiré avant qu'une ligne puisse le désigner.
        conn.execute("UPDATE fichiers_configuration SET cree_le = '2000-01-01T00:00:00Z'", []).unwrap();
        conn.execute("DELETE FROM documents_vente_lignes", []).unwrap();
        ajouter(&conn, &d.join("plan.pdf")).unwrap();
        assert_eq!(nettoyer(&conn).unwrap(), 0);
        let _ = std::fs::remove_dir_all(&d);
    }
}
