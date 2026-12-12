use std::path::Path;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::model::{
    MODELES_AUTORISES, MODELE_DEFAUT, ParametresClippy, ParametresClippySaisie, VITESSES_AUTORISEES,
};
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

/// Clé du coffre Windows isolée par chemin de base (comme pour SMTP).
pub fn cle_coffre(chemin_base: &Path) -> String {
    let base = empreinte(chemin_base.to_string_lossy().as_bytes());
    format!("gemini#{}", &base[..8])
}

pub fn lire_cle_api(chemin_base: &Path) -> Resultat<Option<String>> {
    coffre::lire(&cle_coffre(chemin_base))
}

pub fn lire(conn: &Connection, chemin_base: &Path) -> Resultat<ParametresClippy> {
    let stockee = match preferences::lire(conn, CLE_PREFERENCE)? {
        Some(v) => serde_json::from_value::<PrefStockee>(v).unwrap_or_default(),
        None => PrefStockee::default(),
    };
    let modele = if MODELES_AUTORISES.contains(&stockee.modele.as_str()) {
        stockee.modele
    } else {
        MODELE_DEFAUT.to_string()
    };
    let vitesse = if VITESSES_AUTORISEES.contains(&stockee.vitesse.as_str()) {
        stockee.vitesse
    } else {
        "normale".to_string()
    };
    let cle_enregistree = lire_cle_api(chemin_base)?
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
    chemin_base: &Path,
    saisie: &ParametresClippySaisie,
) -> Resultat<ParametresClippy> {
    let modele = saisie.modele.trim();
    if !MODELES_AUTORISES.contains(&modele) {
        return Err(AppError::validation(
            "modele",
            format!("Modèle Gemini non pris en charge : « {modele} »."),
        ));
    }

    let vitesse = saisie.vitesse.trim();
    if !VITESSES_AUTORISEES.contains(&vitesse) {
        return Err(AppError::validation(
            "vitesse",
            format!("Vitesse de simulation inconnue : « {vitesse} »."),
        ));
    }

    let cle = cle_coffre(chemin_base);
    if saisie.effacer_cle {
        coffre::effacer(&cle)?;
    } else if let Some(nouvelle) = saisie.cle_api.as_deref().map(str::trim) {
        if !nouvelle.is_empty() {
            if nouvelle.len() < 12 {
                return Err(AppError::validation(
                    "cleApi",
                    "Cette clé API Gemini semble trop courte.",
                ));
            }
            coffre::ecrire(&cle, nouvelle)?;
        }
    }

    let valeur = serde_json::to_value(PrefStockee {
        modele: modele.to_string(),
        vitesse: vitesse.to_string(),
    })
    .map_err(|e| AppError::base(format!("Sérialisation des réglages Clippy : {e}")))?;
    preferences::ecrire(conn, CLE_PREFERENCE, &valeur)?;

    lire(conn, chemin_base)
}
