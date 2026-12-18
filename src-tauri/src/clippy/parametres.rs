use std::path::Path;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::model::{modele_valide, MODELE_DEFAUT, ParametresClippy, ParametresClippySaisie, VITESSES_AUTORISEES};
use crate::commun::preferences;
use crate::email::coffre;
use crate::error::{AppError, Resultat};
use crate::impression::fichiers::empreinte;

const CLE_PREFERENCE: &str = "clippy.parametres";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PrefStockee {
    modele: String,
    vitesse: String,
}

impl Default for PrefStockee {
    fn default() -> Self {
        Self {
            modele: MODELE_DEFAUT.to_string(),
            vitesse: "normale".to_string(),
        }
    }
}

/// Clé Gemini dans le coffre de Windows : une pour toutes les sociétés d'un dossier de données (c'est
/// la clé de la personne, pas de la société) ; un dossier de test ne partage jamais la clé réelle.
pub fn cle_coffre(dossier_donnees: &Path) -> String {
    let dossier = empreinte(dossier_donnees.to_string_lossy().as_bytes());
    format!("gemini:partagee#{}", &dossier[..8])
}

/// Avant la phase 14, la clé était rangée par base : celle de la base principale devient la clé
/// partagée (une fois, si la clé partagée n'existe pas encore).
pub fn reprendre_ancienne_cle(dossier_donnees: &Path, chemin_base_principale: &Path) {
    let ancienne = format!("gemini#{}", &empreinte(chemin_base_principale.to_string_lossy().as_bytes())[..8]);
    if lire_cle_api(dossier_donnees).ok().flatten().is_some() {
        return;
    }
    if let Ok(Some(cle)) = coffre::lire(&ancienne)
        && coffre::ecrire(&cle_coffre(dossier_donnees), &cle).is_ok()
    {
        let _ = coffre::effacer(&ancienne);
    }
}

pub fn lire_cle_api(dossier_donnees: &Path) -> Resultat<Option<String>> {
    coffre::lire(&cle_coffre(dossier_donnees))
}

pub fn lire(conn: &Connection, dossier_donnees: &Path) -> Resultat<ParametresClippy> {
    let stockee = match preferences::lire(conn, CLE_PREFERENCE)? {
        Some(v) => serde_json::from_value::<PrefStockee>(v).unwrap_or_default(),
        None => PrefStockee::default(),
    };
    let modele = if modele_valide(&stockee.modele) {
        stockee.modele
    } else {
        MODELE_DEFAUT.to_string()
    };
    let vitesse = if VITESSES_AUTORISEES.contains(&stockee.vitesse.as_str()) {
        stockee.vitesse
    } else {
        "normale".to_string()
    };
    let cle_enregistree = lire_cle_api(dossier_donnees)?
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);

    Ok(ParametresClippy {
        modele,
        cle_enregistree,
        vitesse,
    })
}

pub fn enregistrer(
    conn: &Connection,
    dossier_donnees: &Path,
    saisie: &ParametresClippySaisie,
) -> Resultat<ParametresClippy> {
    let modele = saisie.modele.trim();
    if !modele_valide(modele) {
        return Err(AppError::validation(
            "modele",
            crate::tr!("Modèle Gemini non pris en charge : « {modele} ».", modele = modele),
        ));
    }

    let vitesse = saisie.vitesse.trim();
    if !VITESSES_AUTORISEES.contains(&vitesse) {
        return Err(AppError::validation(
            "vitesse",
            crate::tr!("Vitesse de simulation inconnue : « {vitesse} ».", vitesse = vitesse),
        ));
    }

    let cle = cle_coffre(dossier_donnees);
    if saisie.effacer_cle {
        coffre::effacer(&cle)?;
    } else if let Some(nouvelle) = saisie.cle_api.as_deref().map(str::trim)
        && !nouvelle.is_empty()
    {
        if nouvelle.len() < 12 {
            return Err(AppError::validation("cleApi", crate::tr!("Cette clé API Gemini semble trop courte.")));
        }
        coffre::ecrire(&cle, nouvelle)?;
    }

    let valeur = serde_json::to_value(PrefStockee {
        modele: modele.to_string(),
        vitesse: vitesse.to_string(),
    })
    .map_err(|e| AppError::base(crate::tr!("Sérialisation des réglages Clippy : {erreur}", erreur = e)))?;
    preferences::ecrire(conn, CLE_PREFERENCE, &valeur)?;

    lire(conn, dossier_donnees)
}
