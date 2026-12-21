//! Clé de signature du journal scellé : Ed25519, une par poste (dossier des données), créée au
//! premier lancement. La clé privée reste dans le gestionnaire d'identifiants de Windows (jamais
//! dans la base, donc jamais dans les sauvegardes ni les archives) ; la clé publique est écrite
//! dans chaque base qu'elle signe (`cles_scellement`) et dans les archives.

use std::path::Path;
use std::sync::{Arc, RwLock};

use ring::signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519};

use crate::email::coffre;
use crate::error::{AppError, Resultat};
use crate::impression::fichiers::empreinte;
use crate::tr;

/// Clé de signature chargée.
pub struct Cle {
    paire: Ed25519KeyPair,
    /// Clé publique, 64 caractères hexadécimaux.
    pub publique: String,
}

impl Cle {
    pub fn depuis_graine(graine: &[u8; 32]) -> Resultat<Cle> {
        let paire = Ed25519KeyPair::from_seed_unchecked(graine).map_err(|_| AppError::base(tr!("Clé de scellement illisible.")))?;
        let publique = hex(paire.public_key().as_ref());
        Ok(Cle { paire, publique })
    }

    /// Nouvelle clé tirée au hasard ; renvoie aussi sa graine (à ranger dans le coffre).
    pub fn nouvelle() -> Resultat<(Cle, [u8; 32])> {
        let mut graine = [0u8; 32];
        getrandom::fill(&mut graine).map_err(|e| AppError::base(tr!("Tirage d'une clé de scellement : {erreur}", erreur = e)))?;
        Ok((Cle::depuis_graine(&graine)?, graine))
    }

    /// Signature (128 caractères hexadécimaux) d'un message.
    pub fn signer(&self, message: &[u8]) -> String {
        hex(self.paire.sign(message).as_ref())
    }
}

/// La signature `signature` (hexadécimal) de `message` est-elle celle de la clé publique `publique` ?
pub fn signature_valide(publique: &str, message: &[u8], signature: &str) -> bool {
    match (depuis_hex(publique), depuis_hex(signature)) {
        (Some(p), Some(s)) => UnparsedPublicKey::new(&ED25519, p).verify(message, &s).is_ok(),
        _ => false,
    }
}

pub fn hex(octets: &[u8]) -> String {
    octets.iter().map(|o| format!("{o:02x}")).collect()
}

fn depuis_hex(texte: &str) -> Option<Vec<u8>> {
    if !texte.len().is_multiple_of(2) {
        return None;
    }
    (0..texte.len()).step_by(2).map(|i| u8::from_str_radix(texte.get(i..i + 2)?, 16).ok()).collect()
}

/// Clé du poste, ou la raison pour laquelle elle manque.
static CLE: RwLock<Option<Result<Arc<Cle>, String>>> = RwLock::new(None);

/// Nom de l'entrée du coffre : une clé par dossier des données (le poste et ses sociétés).
fn entree(dossier_donnees: &Path) -> String {
    format!("scellement#{}", &empreinte(dossier_donnees.to_string_lossy().as_bytes())[..8])
}

/// Charge la clé du poste depuis le coffre, ou la crée au premier lancement. Une clé qui
/// manque n'arrête pas le démarrage : ventes et encaissements sont alors refusés (`active`).
pub fn charger(dossier_donnees: &Path) {
    let cle = (|| -> Result<Arc<Cle>, String> {
        let nom = entree(dossier_donnees);
        match coffre::lire(&nom).map_err(|e| e.to_string())? {
            Some(texte) => {
                let graine: [u8; 32] = depuis_hex(texte.trim())
                    .and_then(|o| o.try_into().ok())
                    .ok_or_else(|| tr!("clé de scellement du coffre illisible"))?;
                Cle::depuis_graine(&graine).map(Arc::new).map_err(|e| e.to_string())
            }
            None => {
                let (cle, graine) = Cle::nouvelle().map_err(|e| e.to_string())?;
                coffre::ecrire(&nom, &hex(&graine)).map_err(|e| e.to_string())?;
                Ok(Arc::new(cle))
            }
        }
    })();
    if let Err(e) = &cle {
        eprintln!("Clé de scellement indisponible : {e}");
    }
    *CLE.write().unwrap_or_else(|e| e.into_inner()) = Some(cle);
}

/// La clé qui signe. Sans elle, rien ne se scelle : l'opération est refusée.
pub fn active() -> Resultat<Arc<Cle>> {
    selon(CLE.read().unwrap_or_else(|e| e.into_inner()).as_ref())
}

/// La clé, ou le refus, selon l'état du chargement.
fn selon(etat: Option<&Result<Arc<Cle>, String>>) -> Resultat<Arc<Cle>> {
    match etat {
        Some(Ok(cle)) => Ok(cle.clone()),
        Some(Err(e)) => Err(indisponible(e)),
        None => sans_cle(),
    }
}

/// Clé publique courte du poste (affichage), ou la raison de son absence.
pub fn etat() -> Result<String, String> {
    match CLE.read().unwrap_or_else(|e| e.into_inner()).as_ref() {
        Some(Ok(cle)) => Ok(cle.publique.clone()),
        Some(Err(e)) => Err(e.clone()),
        None => sans_cle().map(|c| c.publique.clone()).map_err(|e| e.to_string()),
    }
}

fn indisponible(e: &str) -> AppError {
    AppError::base(tr!(
        "La clé de scellement est indisponible ({erreur}) : les ventes et les encaissements ne peuvent pas être enregistrés. Vérifiez le gestionnaire d'identifiants de Windows, puis redémarrez l'application.",
        erreur = e
    ))
}

/// Tests : une clé fixe, la même pour tout le processus.
#[cfg(test)]
fn sans_cle() -> Resultat<Arc<Cle>> {
    static CLE_DE_TEST: std::sync::OnceLock<Arc<Cle>> = std::sync::OnceLock::new();
    Ok(CLE_DE_TEST.get_or_init(|| Arc::new(Cle::depuis_graine(&[7u8; 32]).expect("clé de test"))).clone())
}

#[cfg(not(test))]
fn sans_cle() -> Resultat<Arc<Cle>> {
    Err(indisponible(&tr!("pas encore chargée")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sans_cle_rien_ne_se_scelle() {
        let refus = selon(Some(&Err("coffre verrouillé".into()))).err().expect("refusé");
        assert!(refus.to_string().contains("coffre verrouillé") && refus.to_string().contains("ne peuvent pas être enregistrés"), "{refus}");
        let cle = Arc::new(Cle::depuis_graine(&[3u8; 32]).unwrap());
        assert_eq!(selon(Some(&Ok(cle.clone()))).unwrap().publique, cle.publique);
    }
}
