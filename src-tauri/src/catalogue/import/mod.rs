//! Import des tarifs d'un fournisseur dans son catalogue (étape C5a, docs/catalogue.md).
//!
//! 1. `analyser_fichier_catalogue` : premières lignes, format, feuille, encodage, séparateur,
//!    ligne d'en-tête et correspondance proposée (mémorisée, colonnes FAB-DIS ou intitulés).
//! 2. `apercu_import_catalogue` : tout le fichier lu et comparé au catalogue (compteurs,
//!    erreurs avec leur ligne, unités et taux à choisir, exemples), avec une signature.
//! 3. `importer_catalogue` : la même comparaison, puis copie de sécurité et écriture.
//!
//! Le fichier se lit hors du verrou de la base (`hors_verrou`) ; le fichier lu reste en
//! mémoire entre l'aperçu et l'import.

pub mod analyse;
pub mod application;
pub mod correspondance;
pub mod fichier;
pub mod valeurs;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::State;

use self::analyse::{Compteurs, ErreurLigne, Exemple, FichierLu, Inconnue, OuvrageTouche};
use self::application::BilanImport;
use self::correspondance::ReglagesImport;
use self::fichier::{Encodage, Format, Lecture};
use crate::tr;
use crate::commun::hors_verrou;
use crate::db::Db;
use crate::error::{AppError, Resultat};
use crate::sauvegarde::EtatSauvegarde;

/// Erreurs montrées dans l'aperçu (le total est donné à part).
const ERREURS_MONTREES: usize = 500;
/// Lignes lues pour l'analyse d'un fichier.
const LIGNES_ANALYSE: usize = 200;

/// Dernier fichier lu (clé : chemin, taille, date, lecture et colonnes).
#[derive(Default)]
pub struct EtatImport(Mutex<Option<(String, Arc<FichierLu>)>>);

/// Ce que l'analyse dit d'un fichier.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InfosFichier {
    pub nom: String,
    pub format: Format,
    pub fabdis: Option<String>,
    pub feuilles: Vec<String>,
    pub feuille: Option<String>,
    pub encodage: Option<Encodage>,
    pub separateur: Option<String>,
    pub virgule_decimale: bool,
    pub ligne_entete: usize,
    pub intitules: Vec<String>,
    /// Premières lignes après l'en-tête, en texte.
    pub apercu: Vec<Vec<String>>,
    /// Cinq valeurs d'exemple par colonne.
    pub exemples: BTreeMap<String, Vec<String>>,
    /// Correspondance proposée (mémorisée si elle convient encore, sinon reconnue).
    pub reglages: ReglagesImport,
    /// La correspondance vient-elle du dernier import ?
    pub memorisee: bool,
}

/// Aperçu d'un import.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApercuImport {
    pub compteurs: Compteurs,
    pub erreurs: Vec<ErreurLigne>,
    pub erreurs_total: usize,
    pub unites_inconnues: Vec<Inconnue>,
    pub tva_inconnues: Vec<Inconnue>,
    pub exemples: Vec<Exemple>,
    /// Ouvrages de « Mes articles » dont un composant sera archivé.
    pub ouvrages_touches: Vec<OuvrageTouche>,
    /// Ce qui empêche l'import.
    pub blocage: Option<String>,
    pub fabdis: Option<String>,
    /// À renvoyer à l'import : le fichier et les réglages n'ont pas changé depuis.
    pub signature: String,
}

fn nom_de(chemin: &Path) -> String {
    chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| chemin.to_string_lossy().into_owned())
}

/// Signature d'un fichier (chemin, taille, date) et de réglages.
pub fn signature(chemin: &Path, reglages: &ReglagesImport) -> Resultat<String> {
    let meta = std::fs::metadata(chemin).map_err(|_| AppError::validation("fichier", tr!("Fichier introuvable.")))?;
    let date = meta.modified().ok().and_then(|d| d.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis()).unwrap_or(0);
    let texte = format!("{}|{}|{}|{}", chemin.display(), meta.len(), date, serde_json::to_string(reglages).unwrap_or_default());
    Ok(crate::impression::fichiers::empreinte(texte.as_bytes()))
}

/// Analyse d'un fichier (premières lignes seulement).
pub fn analyser(chemin: &Path, lecture: &Lecture, memorises: Option<ReglagesImport>) -> Resultat<InfosFichier> {
    let feuille = fichier::lire(chemin, lecture, Some(LIGNES_ANALYSE))?;
    let (i, intitules) = analyse::entete(&feuille, lecture.ligne_entete)?;
    let donnees = &feuille.lignes[i + 1..];
    let memorisee = memorises.filter(|m| correspondance::positions(&m.colonnes, &intitules).is_ok());
    let mut reglages = memorisee.clone().unwrap_or_else(|| ReglagesImport { colonnes: correspondance::proposer(&intitules), ..Default::default() });
    reglages.lecture = lecture.clone();
    let colonnes_prix: Vec<usize> = correspondance::positions(&reglages.colonnes, &intitules)
        .map(|p| [correspondance::Champ::Prix, correspondance::Champ::QuantitePrix].iter().flat_map(|c| p.get(c).cloned().unwrap_or_default()).collect())
        .unwrap_or_default();
    let virgule = lecture.virgule_decimale.unwrap_or_else(|| analyse::detecter_virgule(donnees, &colonnes_prix));
    let mut exemples: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (j, intitule) in intitules.iter().enumerate() {
        let valeurs: Vec<String> = donnees.iter().filter_map(|(_, c)| c.get(j).map(valeurs::Cellule::texte)).filter(|t| !t.is_empty()).take(5).collect();
        exemples.insert(intitule.clone(), valeurs);
    }
    Ok(InfosFichier {
        nom: nom_de(chemin),
        format: feuille.format,
        fabdis: analyse::version_fabdis(&feuille, &intitules),
        feuilles: feuille.feuilles.clone(),
        feuille: feuille.feuille.clone(),
        encodage: feuille.encodage,
        separateur: feuille.separateur.map(|s| if s == '\t' { "\\t".to_string() } else { s.to_string() }),
        virgule_decimale: virgule,
        ligne_entete: feuille.lignes[i].0,
        intitules: intitules.clone(),
        apercu: donnees.iter().take(8).map(|(_, c)| (0..intitules.len()).map(|j| c.get(j).map(valeurs::Cellule::texte).unwrap_or_default()).collect()).collect(),
        exemples,
        memorisee: memorisee.is_some(),
        reglages,
    })
}

/// Tout le fichier lu selon les réglages.
pub fn lire_tout(chemin: &Path, reglages: &ReglagesImport) -> Resultat<FichierLu> {
    let feuille = fichier::lire(chemin, &reglages.lecture, None)?;
    analyse::extraire(&feuille, reglages)
}

/// Clé du fichier lu en mémoire : ce qui change la lecture (pas les unités ni les taux).
fn cle_lecture(chemin: &Path, reglages: &ReglagesImport) -> Resultat<String> {
    let lecture = ReglagesImport { lecture: reglages.lecture.clone(), colonnes: reglages.colonnes.clone(), ..Default::default() };
    signature(chemin, &lecture)
}

impl EtatImport {
    /// Le fichier lu (depuis la mémoire si rien n'a changé), lu hors du verrou de la base.
    async fn fichier(&self, chemin: &Path, reglages: &ReglagesImport) -> Resultat<Arc<FichierLu>> {
        let cle = cle_lecture(chemin, reglages)?;
        if let Some((c, lu)) = self.0.lock().map_err(|_| AppError::base(tr!("État de l'import indisponible.")))?.as_ref() {
            if *c == cle {
                return Ok(lu.clone());
            }
        }
        let (chemin_lu, reglages_lus) = (chemin.to_path_buf(), reglages.clone());
        let lu = Arc::new(hors_verrou(move || lire_tout(&chemin_lu, &reglages_lus)).await??);
        *self.0.lock().map_err(|_| AppError::base(tr!("État de l'import indisponible.")))? = Some((cle, lu.clone()));
        Ok(lu)
    }
}

// ---------------------------------------------------------------------------
// Commandes
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn analyser_fichier_catalogue(db: State<'_, Db>, id: i64, chemin: String, lecture: Option<Lecture>) -> Resultat<InfosFichier> {
    let _operation = db.operation();
    let memorises = {
        let conn = db.connexion()?;
        super::catalogues::lire(&conn, id)?;
        application::reglages_memorises(&conn, id)?
    };
    let chemin = PathBuf::from(chemin);
    hors_verrou(move || match (lecture, memorises) {
        (Some(lecture), memorises) => analyser(&chemin, &lecture, memorises),
        // Sans lecture choisie : celle du dernier import si sa correspondance convient encore
        // à ce fichier, sinon tout est détecté.
        (None, Some(m)) => match analyser(&chemin, &m.lecture, Some(m.clone())) {
            Ok(infos) if infos.memorisee => Ok(infos),
            _ => analyser(&chemin, &Lecture::default(), Some(m)),
        },
        (None, None) => analyser(&chemin, &Lecture::default(), None),
    })
    .await?
}

#[tauri::command]
pub async fn apercu_import_catalogue(
    db: State<'_, Db>,
    etat: State<'_, EtatImport>,
    id: i64,
    chemin: String,
    reglages: ReglagesImport,
    partiel: bool,
) -> Resultat<ApercuImport> {
    let _operation = db.operation();
    let chemin = PathBuf::from(chemin);
    let lu = etat.fichier(&chemin, &reglages).await?;
    let etat_catalogue = {
        let conn = db.connexion()?;
        super::catalogues::lire(&conn, id)?;
        analyse::EtatCatalogue::charger(&conn, id)?
    };
    let signature = signature(&chemin, &reglages)?;
    let lu_plan = lu.clone();
    let reglages_plan = reglages.clone();
    let plan = hors_verrou(move || analyse::comparer(&lu_plan, &etat_catalogue, &reglages_plan, partiel)).await?;
    Ok(ApercuImport {
        blocage: plan.blocage(),
        compteurs: plan.compteurs,
        erreurs: lu.erreurs.iter().take(ERREURS_MONTREES).cloned().collect(),
        erreurs_total: lu.erreurs.len(),
        unites_inconnues: plan.unites_inconnues,
        tva_inconnues: plan.tva_inconnues,
        exemples: plan.exemples,
        ouvrages_touches: plan.ouvrages_touches,
        fabdis: lu.fabdis.clone(),
        signature,
    })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn importer_catalogue(
    db: State<'_, Db>,
    etat: State<'_, EtatImport>,
    sauvegarde: State<'_, EtatSauvegarde>,
    id: i64,
    chemin: String,
    reglages: ReglagesImport,
    partiel: bool,
    signature_apercu: String,
) -> Resultat<BilanImport> {
    let _operation = db.operation();
    let chemin = PathBuf::from(chemin);
    if signature(&chemin, &reglages)? != signature_apercu {
        return Err(AppError::validation("fichier", tr!("Le fichier a changé depuis l'aperçu : relancez l'aperçu.")));
    }
    let lu = etat.fichier(&chemin, &reglages).await?;
    let mut conn = db.connexion()?;
    application::importer(&mut conn, id, &lu, &reglages, partiel, &nom_de(&chemin), Some(&sauvegarde.sauvegardes_defaut()))
}
