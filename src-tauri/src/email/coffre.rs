//! Mot de passe SMTP : rangé dans le gestionnaire d'identifiants de Windows (jamais dans la
//! base, donc jamais dans les sauvegardes). Les tests et les essais de bout en bout utilisent un
//! coffre en mémoire : ils ne touchent jamais au gestionnaire d'identifiants.

use std::path::Path;

use keyring_core::{Entry, Error};

use crate::error::{AppError, Resultat};
use crate::impression::fichiers::empreinte;

/// Identifiant interne, indépendant du nom affiché (un changement perdrait les mots de passe).
const SERVICE: &str = "anvaya";

fn erreur(e: Error) -> AppError {
    AppError::base(crate::tr!("Gestionnaire d'identifiants de Windows : {e}", e = e))
}

/// Choisit le coffre une fois au démarrage : celui de Windows, ou un coffre en mémoire.
pub fn initialiser(en_memoire: bool) -> Resultat<()> {
    #[cfg(windows)]
    if !en_memoire {
        keyring_core::set_default_store(windows_native_keyring_store::Store::new().map_err(erreur)?);
        return Ok(());
    }
    let _ = en_memoire;
    keyring_core::set_default_store(keyring_core::mock::Store::new().map_err(erreur)?);
    Ok(())
}

/// Coffre en mémoire, partagé par les tests du processus.
#[cfg(test)]
pub fn pour_les_tests() {
    static FAIT: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    FAIT.get_or_init(|| initialiser(true).expect("coffre en mémoire"));
}

/// Clé du mot de passe : serveur, identifiant et base (la base réelle et une base de test ne
/// partagent jamais un mot de passe).
pub fn cle(serveur: &str, utilisateur: &str, chemin_base: &Path) -> String {
    let base = empreinte(chemin_base.to_string_lossy().as_bytes());
    format!("smtp:{utilisateur}@{serveur}#{}", &base[..8])
}

fn entree(cle: &str) -> Resultat<Entry> {
    Entry::new(SERVICE, cle).map_err(erreur)
}

pub fn lire(cle: &str) -> Resultat<Option<String>> {
    match entree(cle)?.get_password() {
        Ok(mot_de_passe) => Ok(Some(mot_de_passe)),
        Err(Error::NoEntry) => Ok(None),
        Err(e) => Err(erreur(e)),
    }
}

pub fn ecrire(cle: &str, mot_de_passe: &str) -> Resultat<()> {
    entree(cle)?.set_password(mot_de_passe).map_err(erreur)
}

pub fn effacer(cle: &str) -> Resultat<()> {
    match entree(cle)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(erreur(e)),
    }
}
