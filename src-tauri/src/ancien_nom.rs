//! Nom d'avant (« Carpentrius », jusqu'au 2026-12-12) : les seules mentions voulues de l'ancien
//! nom. Au premier lancement d'anvaya, les données et les PDF d'une installation existante sont
//! repris sous les nouveaux noms (décision de l'utilisateur, 2026-12-12) ; les modèles du
//! configurateur exportés avant restent lisibles. Rien n'est jamais écrasé.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Dossier des données d'avant, à côté du nouveau (`%APPDATA%\com.carpentrius.app`).
const ANCIEN_IDENTIFIANT: &str = "com.carpentrius.app";
const ANCIENNE_BASE: &str = "carpentrius.db";
/// Dossier des PDF d'avant, dans Documents.
const ANCIEN_DOSSIER_DOCUMENTS: &str = "Carpentrius"; // i18n-ignorer : nom de dossier
/// Format des modèles du configurateur exportés avant le renommage (toujours accepté à l'import).
pub const ANCIEN_FORMAT_CONFIGURATEUR: &str = "carpentrius-configurateur";

/// Reprend les données d'avant dans `nouveau` (dossier des données) : le dossier d'avant est
/// déplacé (ou fusionné si `nouveau` existe déjà), puis la base renommée en `base`, son journal
/// WAL reversé d'abord. Rien n'est fait si `nouveau` a déjà sa base ou s'il n'y a rien d'avant.
pub fn migrer_donnees(nouveau: &Path, base: &str) -> io::Result<()> {
    // Au démarrage, avant la lecture de la langue de l'interface : ces messages sortent en français.
    let contexte =
        |e: io::Error| io::Error::new(e.kind(), crate::tr!("Reprise des données de Carpentrius impossible : {erreur}", erreur = e));
    if nouveau.join(base).exists() {
        return Ok(());
    }
    if let Some(parent) = nouveau.parent() {
        let ancien = parent.join(ANCIEN_IDENTIFIANT);
        if ancien.join(ANCIENNE_BASE).is_file() {
            deplacer(&ancien, nouveau).map_err(contexte)?;
        }
    }
    // Aussi après une reprise interrompue : dossier déjà déplacé, base pas encore renommée.
    let ancienne_base = nouveau.join(ANCIENNE_BASE);
    if ancienne_base.is_file() {
        renommer_base(&ancienne_base, &nouveau.join(base)).map_err(contexte)?;
    }
    Ok(())
}

/// Déplace `ancien` vers `nouveau` : d'un bloc si `nouveau` n'existe pas, sinon entrée par entrée
/// sans rien écraser (les sous-dossiers présents des deux côtés sont fusionnés). `ancien` n'est
/// retiré que s'il est vide.
fn deplacer(ancien: &Path, nouveau: &Path) -> io::Result<()> {
    if !nouveau.exists() {
        return fs::rename(ancien, nouveau);
    }
    for entree in fs::read_dir(ancien)? {
        let entree = entree?;
        let cible = nouveau.join(entree.file_name());
        if !cible.exists() {
            fs::rename(entree.path(), &cible)?;
        } else if entree.file_type()?.is_dir() && cible.is_dir() {
            deplacer(&entree.path(), &cible)?;
        }
    }
    let _ = fs::remove_dir(ancien);
    Ok(())
}

/// Renomme la base après avoir reversé son journal WAL dans le fichier principal (les données
/// récentes peuvent n'être que dans le journal si l'application a été fermée brutalement).
fn renommer_base(ancienne: &Path, nouvelle: &Path) -> io::Result<()> {
    let sqlite = |e: rusqlite::Error| io::Error::other(format!("{} : {e}", ancienne.display()));
    let conn = rusqlite::Connection::open(ancienne).map_err(sqlite)?;
    let occupe: i64 = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0)).map_err(sqlite)?;
    conn.close().map_err(|(_, e)| sqlite(e))?;
    if occupe != 0 {
        return Err(io::Error::other(crate::tr!(
            "la base est utilisée par une autre fenêtre de l'application : fermez-la puis relancez"
        )));
    }
    let journal = ancienne.with_file_name(format!("{ANCIENNE_BASE}-wal"));
    if fs::metadata(&journal).map(|m| m.len() > 0).unwrap_or(false) {
        return Err(io::Error::other(crate::tr!(
            "{fichier} n'a pas pu être reversé dans la base",
            fichier = journal.display()
        )));
    }
    fs::rename(ancienne, nouvelle)?;
    for reste in [journal, ancienne.with_file_name(format!("{ANCIENNE_BASE}-shm"))] {
        if reste.exists() {
            fs::remove_file(reste)?;
        }
    }
    Ok(())
}

/// Dossier des PDF : `documents\<nom>`. Celui d'avant (`Documents\Carpentrius`) y est renommé
/// s'il existe seul ; si c'est impossible (un PDF ouvert…), il sert encore pour cette fois.
pub fn dossier_documents(documents: &Path, nom: &str) -> PathBuf {
    let nouveau = documents.join(nom);
    let ancien = documents.join(ANCIEN_DOSSIER_DOCUMENTS);
    if nouveau.exists() || !ancien.is_dir() {
        return nouveau;
    }
    match fs::rename(&ancien, &nouveau) {
        Ok(()) => nouveau,
        Err(e) => {
            eprintln!("Dossier {} non renommé en {} : {e}", ancien.display(), nouveau.display());
            ancien
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    fn dossier_de_test(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("anvaya-ancien-nom-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// Dossier de données d'avant, comme après une fermeture brutale : la base en WAL, avec sa
    /// dernière ligne encore dans le journal ; plus une sauvegarde.
    fn donnees_d_avant(racine: &Path) -> PathBuf {
        let source = racine.join("source");
        fs::create_dir_all(&source).unwrap();
        let conn = Connection::open(source.join("b.db")).unwrap();
        conn.execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA wal_autocheckpoint = 0;
             CREATE TABLE clients (nom TEXT); INSERT INTO clients VALUES ('Dupont');",
        )
        .unwrap();
        let ancien = racine.join(ANCIEN_IDENTIFIANT);
        fs::create_dir_all(ancien.join("Sauvegardes")).unwrap();
        fs::copy(source.join("b.db"), ancien.join(ANCIENNE_BASE)).unwrap();
        fs::copy(source.join("b.db-wal"), ancien.join(format!("{ANCIENNE_BASE}-wal"))).unwrap();
        fs::write(ancien.join("Sauvegardes").join("auto-1.sqlite"), b"s").unwrap();
        drop(conn);
        assert!(fs::metadata(ancien.join(format!("{ANCIENNE_BASE}-wal"))).unwrap().len() > 0, "la ligne est dans le journal");
        ancien
    }

    fn clients(base: &Path) -> Vec<String> {
        let conn = Connection::open(base).unwrap();
        let mut stmt = conn.prepare("SELECT nom FROM clients").unwrap();
        stmt.query_map([], |r| r.get(0)).unwrap().collect::<Result<_, _>>().unwrap()
    }

    #[test]
    fn reprend_les_donnees_d_avant() {
        let racine = dossier_de_test("reprise");
        let ancien = donnees_d_avant(&racine);
        let nouveau = racine.join("com.anvaya.app");
        migrer_donnees(&nouveau, "anvaya.db").unwrap();
        assert!(!ancien.exists(), "le dossier d'avant est déplacé");
        assert_eq!(clients(&nouveau.join("anvaya.db")), ["Dupont"], "les données du journal sont reprises");
        assert!(nouveau.join("Sauvegardes").join("auto-1.sqlite").is_file());
        for nom in [ANCIENNE_BASE, "carpentrius.db-wal", "carpentrius.db-shm"] {
            assert!(!nouveau.join(nom).exists(), "{nom}");
        }
        // Deuxième lancement : rien à faire.
        migrer_donnees(&nouveau, "anvaya.db").unwrap();
        assert_eq!(clients(&nouveau.join("anvaya.db")), ["Dupont"]);
        fs::remove_dir_all(&racine).unwrap();
    }

    #[test]
    fn fusionne_dans_un_dossier_deja_cree() {
        let racine = dossier_de_test("fusion");
        let ancien = donnees_d_avant(&racine);
        let nouveau = racine.join("com.anvaya.app");
        fs::create_dir_all(nouveau.join("Sauvegardes")).unwrap();
        fs::write(nouveau.join("Sauvegardes").join("auto-2.sqlite"), b"n").unwrap();
        migrer_donnees(&nouveau, "anvaya.db").unwrap();
        assert!(!ancien.exists());
        assert_eq!(clients(&nouveau.join("anvaya.db")), ["Dupont"]);
        assert!(nouveau.join("Sauvegardes").join("auto-1.sqlite").is_file());
        assert!(nouveau.join("Sauvegardes").join("auto-2.sqlite").is_file());
        fs::remove_dir_all(&racine).unwrap();
    }

    #[test]
    fn ne_touche_pas_une_base_deja_reprise() {
        let racine = dossier_de_test("deja");
        let ancien = donnees_d_avant(&racine);
        let nouveau = racine.join("com.anvaya.app");
        fs::create_dir_all(&nouveau).unwrap();
        fs::write(nouveau.join("anvaya.db"), b"").unwrap();
        migrer_donnees(&nouveau, "anvaya.db").unwrap();
        assert!(ancien.join(ANCIENNE_BASE).is_file(), "l'ancien dossier reste tel quel");
        assert_eq!(fs::read(nouveau.join("anvaya.db")).unwrap(), b"");
        fs::remove_dir_all(&racine).unwrap();
    }

    #[test]
    fn sans_donnees_d_avant_rien_ne_change() {
        let racine = dossier_de_test("rien");
        let nouveau = racine.join("com.anvaya.app");
        migrer_donnees(&nouveau, "anvaya.db").unwrap();
        assert!(!nouveau.exists());
        fs::remove_dir_all(&racine).unwrap();
    }

    #[test]
    fn dossier_des_documents_renomme() {
        let documents = dossier_de_test("documents");
        assert_eq!(dossier_documents(&documents, "anvaya"), documents.join("anvaya"), "rien d'avant");
        assert!(!documents.join("anvaya").exists());

        let devis = documents.join(ANCIEN_DOSSIER_DOCUMENTS).join("Devis");
        fs::create_dir_all(&devis).unwrap();
        fs::write(devis.join("D1.pdf"), b"%PDF").unwrap();
        assert_eq!(dossier_documents(&documents, "anvaya"), documents.join("anvaya"));
        assert!(documents.join("anvaya").join("Devis").join("D1.pdf").is_file());
        assert!(!documents.join(ANCIEN_DOSSIER_DOCUMENTS).exists());

        // Les deux existent : le nouveau sert, l'ancien n'est pas touché.
        fs::create_dir_all(documents.join(ANCIEN_DOSSIER_DOCUMENTS)).unwrap();
        assert_eq!(dossier_documents(&documents, "anvaya"), documents.join("anvaya"));
        assert!(documents.join(ANCIEN_DOSSIER_DOCUMENTS).is_dir());
        fs::remove_dir_all(&documents).unwrap();
    }
}
