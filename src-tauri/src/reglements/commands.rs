//! Commandes Tauri des règlements clients.

use tauri::State;

use super::model::{
    BalanceAgee, CreditLibre, Debiteur, EcheanceOuverte, ModeReleve, ParametresReglements, ReglementDetail, ReglementResume, ReleveClient,
    RemboursementResume, RemiseDetail, RemiseResume, SaisieAffectation, SaisieReglement, SaisieRemboursement, SaisieRemise, SituationClient,
    SituationCompte,
};
use super::{etats, releves, remboursements, remises, repo, statut};
use crate::commun::hors_verrou;
use crate::db::Db;
use crate::email::commands::EtatEmail;
use crate::email::envoi::{self, PreparationEnvoi, SaisieEnvoi};
use crate::error::{AppError, Resultat};
use crate::impression::commands::{copier_piece_si_demande, Apercu, EtatImpression};
use crate::impression::pieces::{PdfPiece, TypePiece};
use crate::tr;

#[tauri::command]
pub async fn lister_reglements(db: State<'_, Db>, client_id: Option<i64>, moyen: Option<String>) -> Resultat<Vec<ReglementResume>> {
    repo::lister(&*db.connexion()?, client_id, moyen.as_deref())
}

#[tauri::command]
pub async fn lire_reglement(db: State<'_, Db>, id: i64) -> Resultat<ReglementDetail> {
    repo::lire(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn creer_reglement(db: State<'_, Db>, saisie: SaisieReglement) -> Resultat<ReglementDetail> {
    repo::creer(&mut *db.connexion()?, saisie)
}

/// Nouvelle répartition sur les factures (et remarque, acompte rattaché) : ce qui a été reçu ne
/// change pas.
#[tauri::command]
pub async fn repartir_reglement(db: State<'_, Db>, id: i64, saisie: SaisieReglement) -> Resultat<ReglementDetail> {
    repo::repartir(&mut *db.connexion()?, id, saisie)
}

/// Annule le règlement (erreur de saisie, avec le motif) et le remplace par la saisie ; renvoie
/// le nouveau règlement.
#[tauri::command]
pub async fn corriger_reglement(db: State<'_, Db>, id: i64, saisie: SaisieReglement, motif: Option<String>) -> Resultat<ReglementDetail> {
    repo::corriger(&mut *db.connexion()?, id, saisie, motif)
}

/// Annule un règlement saisi par erreur, avec un motif : il reste, ne compte plus.
#[tauri::command]
pub async fn annuler_reglement(db: State<'_, Db>, id: i64, motif: Option<String>) -> Resultat<ReglementDetail> {
    repo::annuler(&mut *db.connexion()?, id, motif)
}

/// Échéances restant à payer : de tous les clients (factures non payées) ou d'un seul (saisie
/// d'un règlement ; `sauf_reglement` rend ce que ce règlement affecte déjà).
#[tauri::command]
pub async fn lister_echeances_ouvertes(
    db: State<'_, Db>,
    client_id: Option<i64>,
    sauf_reglement: Option<i64>,
) -> Resultat<Vec<EcheanceOuverte>> {
    statut::echeances_ouvertes(&*db.connexion()?, client_id, sauf_reglement)
}

#[tauri::command]
pub async fn situation_client(db: State<'_, Db>, client_id: i64) -> Resultat<SituationClient> {
    statut::situation_client(&*db.connexion()?, client_id)
}

#[tauri::command]
pub async fn imputer_avoir(db: State<'_, Db>, avoir_id: i64, imputations: Vec<SaisieAffectation>) -> Resultat<()> {
    repo::imputer_avoir(&mut *db.connexion()?, avoir_id, imputations)
}

#[tauri::command]
pub async fn lire_parametres_reglements(db: State<'_, Db>) -> Resultat<ParametresReglements> {
    repo::lire_parametres(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_parametres_reglements(db: State<'_, Db>, parametres: ParametresReglements) -> Resultat<ParametresReglements> {
    repo::enregistrer_parametres(&*db.connexion()?, parametres)
}

/// Règlement rejeté (chèque impayé…) : les factures qu'il réglait redeviennent dues.
#[tauri::command]
pub async fn rejeter_reglement(db: State<'_, Db>, id: i64, date: String, motif: Option<String>) -> Resultat<ReglementDetail> {
    repo::rejeter(&mut *db.connexion()?, id, &date, motif)
}

// --- Remises de chèques ------------------------------------------------------------------------

/// Chèques qui attendent leur remise en banque (`remise` : y compris ceux de ce bordereau).
#[tauri::command]
pub async fn lister_cheques_a_remettre(db: State<'_, Db>, remise: Option<i64>) -> Resultat<Vec<ReglementResume>> {
    remises::cheques_a_remettre(&*db.connexion()?, remise)
}

#[tauri::command]
pub async fn lister_remises_cheques(db: State<'_, Db>) -> Resultat<Vec<RemiseResume>> {
    remises::lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn lire_remise_cheques(db: State<'_, Db>, id: i64) -> Resultat<RemiseDetail> {
    remises::lire(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn creer_remise_cheques(db: State<'_, Db>, saisie: SaisieRemise) -> Resultat<RemiseDetail> {
    remises::creer(&mut *db.connexion()?, saisie)
}

#[tauri::command]
pub async fn modifier_remise_cheques(db: State<'_, Db>, id: i64, saisie: SaisieRemise) -> Resultat<RemiseDetail> {
    remises::modifier(&mut *db.connexion()?, id, saisie)
}

#[tauri::command]
pub async fn supprimer_remise_cheques(db: State<'_, Db>, id: i64) -> Resultat<()> {
    remises::supprimer(&mut *db.connexion()?, id)
}

/// Valide le bordereau ; son PDF est copié dans le dossier des documents si la copie est active.
#[tauri::command]
pub async fn valider_remise_cheques(db: State<'_, Db>, etat: State<'_, EtatImpression>, id: i64) -> Resultat<RemiseDetail> {
    let mut conn = db.connexion()?;
    let mut d = remises::valider(&mut conn, id)?;
    if let Some(a) = copier_piece_si_demande(&conn, &etat, TypePiece::RemiseCheques, id) {
        d.avertissements.push(a);
    }
    Ok(d)
}

// --- Remboursements --------------------------------------------------------------------------

/// Crédits libres des clients (avoirs non imputés, règlements non affectés), à rembourser.
#[tauri::command]
pub async fn lister_credits_clients(db: State<'_, Db>, client_id: Option<i64>) -> Resultat<Vec<CreditLibre>> {
    statut::credits_libres(&*db.connexion()?, client_id)
}

#[tauri::command]
pub async fn lister_remboursements(db: State<'_, Db>) -> Resultat<Vec<RemboursementResume>> {
    remboursements::lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn creer_remboursement(db: State<'_, Db>, saisie: SaisieRemboursement) -> Resultat<RemboursementResume> {
    remboursements::creer(&mut *db.connexion()?, saisie)
}

/// Annule un remboursement saisi par erreur, avec un motif : le crédit redevient libre.
#[tauri::command]
pub async fn annuler_remboursement(db: State<'_, Db>, id: i64, motif: Option<String>) -> Resultat<RemboursementResume> {
    remboursements::annuler(&mut *db.connexion()?, id, motif)
}

// --- Relevés et états (étape 6D) ---------------------------------------------------------------

fn apercu(etat: &EtatImpression, id: i64, pdf: PdfPiece) -> Apercu {
    Apercu { jeton: etat.garder(id, pdf.octets), nom: pdf.nom, fige: pdf.fige, avertissements: pdf.avertissements }
}

/// Début de la période d'un relevé : `du`, ou le `au` lui-même pour une situation.
fn debut(mode: ModeReleve, du: Option<String>, au: &str) -> Resultat<String> {
    match (mode, du) {
        (ModeReleve::Releve, Some(d)) => Ok(d),
        (ModeReleve::Releve, None) => Err(AppError::validation("du", tr!("Indiquez le début de la période."))),
        (ModeReleve::Situation, _) => Ok(au.to_string()),
    }
}

/// Relevé de compte d'un client du `du` au `au`.
#[tauri::command]
pub async fn releve_client(db: State<'_, Db>, client_id: i64, du: String, au: String) -> Resultat<ReleveClient> {
    etats::releve(&*db.connexion()?, client_id, &du, &au)
}

/// Situation du compte d'un client au `au` : ce qui reste dû, ses crédits.
#[tauri::command]
pub async fn situation_compte(db: State<'_, Db>, client_id: i64, au: String) -> Resultat<SituationCompte> {
    etats::situation(&*db.connexion()?, client_id, &au)
}

#[tauri::command]
pub async fn apercu_releve(
    db: State<'_, Db>,
    etat: State<'_, EtatImpression>,
    client_id: i64,
    mode: ModeReleve,
    du: Option<String>,
    au: String,
) -> Resultat<Apercu> {
    let du = debut(mode, du, &au)?;
    Ok(apercu(&etat, client_id, releves::pdf_releve(&*db.connexion()?, client_id, mode, &du, &au)?))
}

#[tauri::command]
pub async fn preparer_envoi_releve(
    db: State<'_, Db>,
    email: State<'_, EtatEmail>,
    client_id: i64,
    mode: ModeReleve,
    au: String,
) -> Resultat<PreparationEnvoi> {
    releves::preparer_envoi(&*db.connexion()?, &email.chemin_base(), client_id, mode, &au)
}

/// Envoie le relevé par email (hors du verrou de la base), l'inscrit au journal et l'archive.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn envoyer_releve(
    db: State<'_, Db>,
    email: State<'_, EtatEmail>,
    impression: State<'_, EtatImpression>,
    client_id: i64,
    mode: ModeReleve,
    du: Option<String>,
    au: String,
    envoi: SaisieEnvoi,
) -> Resultat<()> {
    let _operation = db.operation();
    let du = debut(mode, du, &au)?;
    let pret = releves::preparer_message(&*db.connexion()?, &email.chemin_base(), client_id, mode, &du, &au, &envoi)?;
    let canal = pret.canal.clone();
    let resultat = hors_verrou(move || envoi::envoyer(&canal)).await?;
    let mut conn = db.connexion()?;
    releves::journaliser(&mut conn, &pret, resultat.as_ref().err().map(String::as_str))?;
    match resultat {
        Ok(()) => {
            // Une copie manquée dans le dossier des documents ne fait pas échouer l'envoi.
            let _ = copier_piece_si_demande(&conn, &impression, TypePiece::Releve, client_id);
            Ok(())
        }
        Err(message) => Err(AppError::validation("envoi", message)),
    }
}

/// Balance âgée des clients au `au`.
#[tauri::command]
pub async fn balance_agee(db: State<'_, Db>, au: String) -> Resultat<BalanceAgee> {
    etats::balance_agee(&*db.connexion()?, &au)
}

#[tauri::command]
pub async fn apercu_balance_agee(db: State<'_, Db>, etat: State<'_, EtatImpression>, au: String) -> Resultat<Apercu> {
    Ok(apercu(&etat, 0, releves::pdf_balance_agee(&*db.connexion()?, &au)?))
}

/// Clients qui doivent quelque chose au `au`, le plus échu d'abord.
#[tauri::command]
pub async fn lister_debiteurs(db: State<'_, Db>, au: String) -> Resultat<Vec<Debiteur>> {
    etats::debiteurs(&*db.connexion()?, &au)
}

#[tauri::command]
pub async fn apercu_debiteurs(db: State<'_, Db>, etat: State<'_, EtatImpression>, au: String) -> Resultat<Apercu> {
    Ok(apercu(&etat, 0, releves::pdf_debiteurs(&*db.connexion()?, &au)?))
}
