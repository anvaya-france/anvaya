//! Langue de l'interface : lue par le frontend avant son démarrage (`src/main.ts`), changée dans
//! Paramètres ou dans l'assistant de démarrage ; elle est rangée dans le registre des sociétés,
//! commun à toutes les sociétés.

use tauri::State;

use super::{definir_langue_interface, langue_interface, Langue};
use crate::db::Db;
use crate::error::{AppError, Resultat};
use crate::societes::commands::EtatSocietes;
use crate::tr;

/// Code de la langue de l'interface (`fr`, `en-GB`, `es-ES`).
#[tauri::command]
pub fn lire_langue_interface() -> &'static str {
    langue_interface().code()
}

/// Enregistre la langue de l'interface ; le frontend recharge ensuite la fenêtre. Une société
/// encore vierge (assistant de démarrage en cours, aucune donnée) reprend ses libellés par défaut
/// dans cette langue (`societes::relocaliser_si_vierge`).
#[tauri::command]
pub async fn changer_langue_interface(langue: String, etat: State<'_, EtatSocietes>, db: State<'_, Db>) -> Resultat<&'static str> {
    let choisie = Langue::depuis_code(&langue)
        .ok_or_else(|| AppError::validation("langue", tr!("Langue inconnue : « {code} ».", code = langue)))?;
    etat.modifier_registre(|registre| registre.langue = Some(choisie.code().to_string()))?;
    definir_langue_interface(choisie);
    if let Err(e) = crate::societes::relocaliser_si_vierge(&*db.connexion()?, choisie) {
        eprintln!("Libellés par défaut non traduits : {e}");
    }
    Ok(choisie.code())
}
