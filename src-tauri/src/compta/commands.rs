//! Commandes Tauri de la comptabilité (étapes 10A à 10D).

use tauri::State;

use std::path::Path;

use super::model::{
    Actualisation, ApercuValidation, Balance, BilanValidation, Centralisateur, CompteMouvemente, Concordance, DetailJournal, Ecriture,
    ExerciceCompta, FiltreEtat, FiltreLettrage, GrandLivre, ParametresCompta, Referentiel, ResultatLettrage, SaisieEcriture, TableauEcritures,
    TableauLettrage,
};
use super::rapprochement::{self, EtatRapprochement, ReleveResume, SaisieDepuisReleve, SuggestionReleve, TableauRapprochement};
use super::releves::{self, tableur::CorrespondanceCsv, AnalyseReleve, BilanImport};
use super::echanges::export::{ApercuExport, BilanExport, DemandeExportCompta};
use super::echanges::import::{AnalyseImport, BilanImportCompta, ModeImport};
use super::echanges::{self, Echange};
use super::{etats, impression, lettrage, parametres, repo, saisie, validation};
use crate::db::Db;
use crate::error::Resultat;
use crate::impression::commands::{Apercu, EtatImpression};
use crate::impression::pieces::PdfPiece;
use crate::sauvegarde::EtatSauvegarde;

/// Comptabilité › États › Écritures : les écritures à jour et les anomalies.
#[tauri::command]
pub async fn tableau_ecritures(db: State<'_, Db>) -> Resultat<TableauEcritures> {
    repo::tableau(&mut *db.connexion()?)
}

#[tauri::command]
pub async fn lire_ecriture(db: State<'_, Db>, id: i64) -> Resultat<Ecriture> {
    let mut conn = db.connexion()?;
    repo::actualiser(&mut conn)?;
    repo::lire(&conn, id)
}

/// Carte « Écriture » d'une fiche : les écritures de ces sources (`vente:12`, `ouv_vente:12`…).
#[tauri::command]
pub async fn ecritures_source(db: State<'_, Db>, sources: Vec<String>) -> Resultat<Vec<Ecriture>> {
    repo::des_sources(&mut *db.connexion()?, &sources)
}

/// « Tout recalculer » : les écritures pas encore validées sont refaites.
#[tauri::command]
pub async fn recalculer_compta(db: State<'_, Db>) -> Resultat<Actualisation> {
    repo::recalculer(&mut *db.connexion()?)
}

#[tauri::command]
pub async fn lire_parametres_compta(db: State<'_, Db>) -> Resultat<ParametresCompta> {
    parametres::lire(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_parametres_compta(db: State<'_, Db>, parametres: ParametresCompta) -> Resultat<ParametresCompta> {
    parametres::enregistrer(&*db.connexion()?, parametres)
}

// ---------------------------------------------------------------------------
// Écritures manuelles (étape 10C)
// ---------------------------------------------------------------------------

/// Comptes, clients, fournisseurs et journaux proposés à la saisie et dans les états.
#[tauri::command]
pub async fn referentiel_compta(db: State<'_, Db>) -> Resultat<Referentiel> {
    saisie::referentiel(&*db.connexion()?)
}

/// Enregistre une écriture (formulaire) ou plusieurs (saisie au kilomètre), toutes ou aucune.
#[tauri::command]
pub async fn creer_ecritures(db: State<'_, Db>, ecritures: Vec<SaisieEcriture>) -> Resultat<Vec<i64>> {
    saisie::creer(&mut *db.connexion()?, &ecritures)
}

#[tauri::command]
pub async fn modifier_ecriture(db: State<'_, Db>, id: i64, ecriture: SaisieEcriture) -> Resultat<Ecriture> {
    let mut conn = db.connexion()?;
    saisie::modifier(&mut conn, id, &ecriture)?;
    repo::lire(&conn, id)
}

#[tauri::command]
pub async fn supprimer_ecriture(db: State<'_, Db>, id: i64) -> Resultat<()> {
    saisie::supprimer(&mut *db.connexion()?, id)
}

// ---------------------------------------------------------------------------
// États (étape 10C)
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn consultation_compte(db: State<'_, Db>, filtre: FiltreEtat) -> Resultat<CompteMouvemente> {
    etats::consultation(&mut *db.connexion()?, &filtre)
}

#[tauri::command]
pub async fn grand_livre(db: State<'_, Db>, filtre: FiltreEtat) -> Resultat<GrandLivre> {
    etats::grand_livre(&mut *db.connexion()?, &filtre)
}

#[tauri::command]
pub async fn balance_comptable(db: State<'_, Db>, filtre: FiltreEtat) -> Resultat<Balance> {
    etats::balance(&mut *db.connexion()?, &filtre)
}

#[tauri::command]
pub async fn journal_centralisateur(db: State<'_, Db>, filtre: FiltreEtat) -> Resultat<Centralisateur> {
    etats::centralisateur(&mut *db.connexion()?, &filtre)
}

#[tauri::command]
pub async fn detail_journal(db: State<'_, Db>, filtre: FiltreEtat) -> Resultat<DetailJournal> {
    etats::journal(&mut *db.connexion()?, &filtre)
}

fn apercu(etat: &EtatImpression, pdf: PdfPiece) -> Apercu {
    Apercu { jeton: etat.garder(0, pdf.octets), nom: pdf.nom, fige: false, avertissements: pdf.avertissements }
}

/// Aperçu d'un état comptable : `consultation`, `grand-livre`, `balance` ou `journaux` (le
/// détail d'un journal quand le filtre en nomme un).
#[tauri::command]
pub async fn apercu_etat_comptable(db: State<'_, Db>, etat: State<'_, EtatImpression>, nom: String, filtre: FiltreEtat) -> Resultat<Apercu> {
    let mut conn = db.connexion()?;
    let pdf = match nom.as_str() {
        "consultation" => impression::pdf_consultation(&mut conn, &filtre)?,
        "grand-livre" => impression::pdf_grand_livre(&mut conn, &filtre)?,
        "balance" => impression::pdf_balance(&mut conn, &filtre)?,
        "journaux" => impression::pdf_journaux(&mut conn, &filtre)?,
        _ => return Err(crate::error::AppError::validation("nom", crate::tr!("État inconnu."))),
    };
    Ok(apercu(&etat, pdf))
}

// ---------------------------------------------------------------------------
// Lettrage (étape 10D)
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn lettrage_compte(db: State<'_, Db>, filtre: FiltreLettrage) -> Resultat<TableauLettrage> {
    lettrage::tableau(&mut *db.connexion()?, &filtre)
}

#[tauri::command]
pub async fn lettrer_lignes(db: State<'_, Db>, lignes: Vec<i64>) -> Resultat<ResultatLettrage> {
    lettrage::lettrer(&mut *db.connexion()?, &lignes)
}

#[tauri::command]
pub async fn delettrer_lignes(db: State<'_, Db>, lignes: Vec<i64>) -> Resultat<usize> {
    lettrage::delettrer(&mut *db.connexion()?, &lignes)
}

/// Lettrage par montant et référence des lignes non lettrées d'un compte (et d'un tiers).
#[tauri::command]
pub async fn lettrer_par_montant(db: State<'_, Db>, compte: String, client_id: Option<i64>, fournisseur_id: Option<i64>) -> Resultat<usize> {
    lettrage::par_montant(&mut *db.connexion()?, &compte, client_id, fournisseur_id)
}

// ---------------------------------------------------------------------------
// Validation (étape 10D)
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn apercu_validation(db: State<'_, Db>, jusqu_au: String) -> Resultat<ApercuValidation> {
    validation::apercu(&mut *db.connexion()?, &jusqu_au)
}

/// « Valider les écritures jusqu'au… » : sauvegarde, numéros définitifs, verrouillage.
#[tauri::command]
pub async fn valider_ecritures(db: State<'_, Db>, etat: State<'_, EtatSauvegarde>, jusqu_au: String, verrouiller: bool) -> Resultat<BilanValidation> {
    validation::valider(&mut *db.connexion()?, Some(&etat.sauvegardes_defaut()), &jusqu_au, verrouiller)
}

#[tauri::command]
pub async fn concordance_compta(db: State<'_, Db>) -> Resultat<Concordance> {
    let mut conn = db.connexion()?;
    repo::actualiser(&mut conn)?;
    validation::concordance(&conn)
}

#[tauri::command]
pub async fn exercices_compta(db: State<'_, Db>) -> Resultat<Vec<ExerciceCompta>> {
    validation::exercices(&*db.connexion()?)
}

#[tauri::command]
pub async fn creer_exercice_suivant(db: State<'_, Db>) -> Resultat<Vec<ExerciceCompta>> {
    validation::creer_exercice_suivant(&*db.connexion()?)
}

/// Avant de restaurer une sauvegarde : un avertissement si des écritures ont été validées depuis.
#[tauri::command]
pub async fn avertissement_restauration(db: State<'_, Db>, chemin: String) -> Resultat<Option<String>> {
    validation::avertissement_restauration(&*db.connexion()?, Path::new(&chemin))
}

/// Date de la dernière validation comptable (sauvegardes Google Drive : comparée à leur date).
#[tauri::command]
pub async fn derniere_validation_compta(db: State<'_, Db>) -> Resultat<Option<String>> {
    validation::derniere_validation(&*db.connexion()?)
}

// ---------------------------------------------------------------------------
// Relevés bancaires et rapprochement (étape 10E)
// ---------------------------------------------------------------------------

/// Format d'un fichier de relevé ; pour un CSV, ses colonnes et la correspondance proposée.
#[tauri::command]
pub async fn analyser_releve(db: State<'_, Db>, banque_id: i64, chemin: String) -> Resultat<AnalyseReleve> {
    releves::analyser(&*db.connexion()?, banque_id, Path::new(&chemin))
}

#[tauri::command]
pub async fn importer_releve(db: State<'_, Db>, banque_id: i64, chemin: String, correspondance: Option<CorrespondanceCsv>) -> Resultat<BilanImport> {
    releves::importer(&mut *db.connexion()?, banque_id, Path::new(&chemin), correspondance)
}

#[tauri::command]
pub async fn releves_banque(db: State<'_, Db>, banque_id: i64) -> Resultat<Vec<ReleveResume>> {
    rapprochement::releves(&*db.connexion()?, banque_id)
}

#[tauri::command]
pub async fn supprimer_releve(db: State<'_, Db>, id: i64) -> Resultat<()> {
    rapprochement::supprimer_releve(&mut *db.connexion()?, id)
}

#[tauri::command]
pub async fn tableau_rapprochement(db: State<'_, Db>, banque_id: i64, avec_pointages: bool) -> Resultat<TableauRapprochement> {
    rapprochement::tableau(&mut *db.connexion()?, banque_id, avec_pointages)
}

#[tauri::command]
pub async fn pointer_rapprochement(db: State<'_, Db>, banque_id: i64, releve: Vec<i64>, ecritures: Vec<i64>) -> Resultat<i64> {
    rapprochement::pointer(&mut *db.connexion()?, banque_id, &releve, &ecritures)
}

#[tauri::command]
pub async fn depointer_rapprochement(db: State<'_, Db>, pointage_id: i64) -> Resultat<()> {
    rapprochement::depointer(&*db.connexion()?, pointage_id)
}

#[tauri::command]
pub async fn pointer_automatiquement(db: State<'_, Db>, banque_id: i64) -> Resultat<usize> {
    rapprochement::automatique(&mut *db.connexion()?, banque_id)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatAnterieures {
    pub pointees: usize,
    pub avertissement: Option<String>,
}

/// Les écritures d'avant le premier relevé, rapprochées dans l'ancien logiciel.
#[tauri::command]
pub async fn pointer_anterieures(db: State<'_, Db>, banque_id: i64) -> Resultat<ResultatAnterieures> {
    let (pointees, avertissement) = rapprochement::pointer_anterieures(&mut *db.connexion()?, banque_id)?;
    Ok(ResultatAnterieures { pointees, avertissement })
}

/// Pointe une opération seule (au retour d'un encaissement ou d'un paiement préremplis).
#[tauri::command]
pub async fn pointer_operation(db: State<'_, Db>, ligne_id: i64) -> Resultat<bool> {
    rapprochement::pointer_operation(&mut *db.connexion()?, ligne_id)
}

#[tauri::command]
pub async fn suggestion_releve(db: State<'_, Db>, ligne_id: i64) -> Resultat<SuggestionReleve> {
    rapprochement::suggestion(&*db.connexion()?, ligne_id)
}

#[tauri::command]
pub async fn creer_ecriture_releve(db: State<'_, Db>, saisie: SaisieDepuisReleve) -> Resultat<i64> {
    rapprochement::creer_ecriture(&mut *db.connexion()?, &saisie)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatConnues {
    pub creees: usize,
    pub erreurs: Vec<String>,
}

#[tauri::command]
pub async fn creer_ecritures_connues(db: State<'_, Db>, banque_id: i64) -> Resultat<ResultatConnues> {
    let (creees, erreurs) = rapprochement::creer_ecritures_connues(&mut *db.connexion()?, banque_id)?;
    Ok(ResultatConnues { creees, erreurs })
}

#[tauri::command]
pub async fn etat_rapprochement(db: State<'_, Db>, banque_id: i64, au: Option<String>) -> Resultat<EtatRapprochement> {
    rapprochement::etat(&mut *db.connexion()?, banque_id, au.as_deref())
}

#[tauri::command]
pub async fn apercu_etat_rapprochement(db: State<'_, Db>, etat: State<'_, EtatImpression>, banque_id: i64, au: Option<String>) -> Resultat<Apercu> {
    let pdf = impression::pdf_etat_rapprochement(&mut *db.connexion()?, banque_id, au.as_deref())?;
    Ok(apercu(&etat, pdf))
}

// ---------------------------------------------------------------------------
// Exports et imports (étape 10F)
// ---------------------------------------------------------------------------

/// Ce qu'un export contiendrait, le nom de son fichier, ce qui l'empêche.
#[tauri::command]
pub async fn apercu_export_compta(db: State<'_, Db>, demande: DemandeExportCompta) -> Resultat<ApercuExport> {
    echanges::export::apercu(&mut *db.connexion()?, &demande)
}

#[tauri::command]
pub async fn exporter_compta(db: State<'_, Db>, demande: DemandeExportCompta, chemin: String) -> Resultat<BilanExport> {
    echanges::export::exporter(&mut *db.connexion()?, &demande, Path::new(&chemin))
}

#[tauri::command]
pub async fn analyser_import_compta(db: State<'_, Db>, chemin: String) -> Resultat<AnalyseImport> {
    echanges::import::analyser(&*db.connexion()?, Path::new(&chemin))
}

#[tauri::command]
pub async fn importer_compta(
    db: State<'_, Db>,
    chemin: String,
    mode: ModeImport,
    journaux: std::collections::HashMap<String, String>,
) -> Resultat<BilanImportCompta> {
    echanges::import::importer(&mut *db.connexion()?, Path::new(&chemin), mode, &journaux)
}

#[tauri::command]
pub async fn echanges_comptables(db: State<'_, Db>) -> Resultat<Vec<Echange>> {
    echanges::historique(&*db.connexion()?)
}

#[tauri::command]
pub async fn annuler_import_compta(db: State<'_, Db>, id: i64) -> Resultat<usize> {
    echanges::annuler_import(&mut *db.connexion()?, id)
}
