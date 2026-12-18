//! Commandes Tauri des documents d'achat (étapes 7A, 7B, 7C).

use tauri::State;

use super::model::{
    AvoirDisponible, CompteFournisseur, DemandeCommandes, DocumentAchat, DocumentAchatResume, EcheanceFournisseur, ElementARecevoir,
    LigneAchatPreparee, PaiementDetail, PaiementResume, PropositionCommandes, ResultatPaiement, SaisieAchat, SaisiePaiement,
    SaisieRemboursement, SaisieVirement, SuiviAchatVente, VirementSepa,
};
use super::{envoi, factures, impression, paiements, repo, sepa, suivi, transferts, ActionAchat, TypeAchat};
use crate::commun::hors_verrou;
use crate::db::Db;
use crate::email::commands::EtatEmail;
use crate::email::envoi::{self as courriel, EnvoiEmail, PreparationEnvoi, SaisieEnvoi};
use crate::tr;
use crate::error::{AppError, Resultat};
use crate::impression::commands::{Apercu, EtatImpression};

#[tauri::command]
pub async fn lister_documents_achat(db: State<'_, Db>, type_document: TypeAchat) -> Resultat<Vec<DocumentAchatResume>> {
    repo::lister(&*db.connexion()?, type_document)
}

#[tauri::command]
pub async fn lire_document_achat(db: State<'_, Db>, id: i64) -> Resultat<DocumentAchat> {
    repo::lire(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn creer_document_achat(db: State<'_, Db>, saisie: SaisieAchat) -> Resultat<DocumentAchat> {
    repo::creer(&mut *db.connexion()?, saisie)
}

#[tauri::command]
pub async fn modifier_document_achat(db: State<'_, Db>, id: i64, saisie: SaisieAchat) -> Resultat<DocumentAchat> {
    repo::modifier(&mut *db.connexion()?, id, saisie)
}

#[tauri::command]
pub async fn supprimer_document_achat(db: State<'_, Db>, id: i64) -> Resultat<()> {
    repo::supprimer(&mut *db.connexion()?, id)
}

/// Marquer envoyé, rouvrir, refuser, clôturer, annuler.
#[tauri::command]
pub async fn changer_etat_document_achat(db: State<'_, Db>, id: i64, action: ActionAchat, motif: Option<String>) -> Resultat<DocumentAchat> {
    repo::changer_etat(&mut *db.connexion()?, id, action, motif)
}

/// Demande de prix acceptée : la commande créée.
#[tauri::command]
pub async fn accepter_demande_prix(db: State<'_, Db>, id: i64) -> Resultat<DocumentAchat> {
    transferts::accepter_demande(&mut *db.connexion()?, id)
}

#[tauri::command]
pub async fn dupliquer_document_achat(db: State<'_, Db>, id: i64) -> Resultat<DocumentAchat> {
    transferts::dupliquer(&mut *db.connexion()?, id)
}

/// Article choisi sur une ligne d'achat : référence, prix et conditionnement du fournisseur.
#[tauri::command]
pub async fn preparer_ligne_achat(db: State<'_, Db>, fournisseur_id: Option<i64>, article_id: i64) -> Resultat<LigneAchatPreparee> {
    repo::preparer_ligne(&*db.connexion()?, fournisseur_id, article_id)
}

#[tauri::command]
pub async fn proposer_commandes_fournisseurs(db: State<'_, Db>, document_vente_id: i64) -> Resultat<PropositionCommandes> {
    transferts::proposer_commandes(&*db.connexion()?, document_vente_id)
}

#[tauri::command]
pub async fn creer_commandes_fournisseurs(db: State<'_, Db>, demande: DemandeCommandes) -> Resultat<Vec<DocumentAchatResume>> {
    transferts::creer_commandes(&mut *db.connexion()?, demande)
}

/// Commandes fournisseurs passées pour un devis ou une commande client.
#[tauri::command]
pub async fn commandes_du_document_vente(db: State<'_, Db>, document_vente_id: i64) -> Resultat<Vec<DocumentAchatResume>> {
    transferts::commandes_du_document_vente(&*db.connexion()?, document_vente_id)
}

/// « Réceptionner » : la réception en brouillon de ce qui reste à recevoir.
#[tauri::command]
pub async fn receptionner_commande(db: State<'_, Db>, id: i64) -> Resultat<DocumentAchat> {
    transferts::receptionner(&mut *db.connexion()?, id)
}

/// Valide une réception ; `confirmer` : recevoir plus que commandé est voulu.
#[tauri::command]
pub async fn valider_reception(db: State<'_, Db>, id: i64, confirmer: bool) -> Resultat<DocumentAchat> {
    transferts::valider_reception(&mut *db.connexion()?, id, confirmer)
}

/// Lignes des commandes envoyées qui restent à recevoir.
#[tauri::command]
pub async fn elements_a_recevoir(db: State<'_, Db>) -> Resultat<Vec<ElementARecevoir>> {
    suivi::elements_a_recevoir(&*db.connexion()?, &crate::ventes::repo::aujourd_hui())
}

/// Commandé et reçu pour les lignes d'un devis ou d'une commande client.
#[tauri::command]
pub async fn suivi_achats_vente(db: State<'_, Db>, document_vente_id: i64) -> Resultat<Vec<SuiviAchatVente>> {
    suivi::de_la_vente(&*db.connexion()?, document_vente_id)
}

#[tauri::command]
pub async fn apercu_document_achat(db: State<'_, Db>, etat: State<'_, EtatImpression>, id: i64) -> Resultat<Apercu> {
    let pdf = impression::pdf(&*db.connexion()?, id)?;
    Ok(Apercu { jeton: etat.garder(id, pdf.octets), nom: pdf.nom, fige: false, avertissements: pdf.avertissements })
}

/// Un fichier archivé (PDF envoyé, facture du fournisseur en PDF ou en image), pour l'afficher.
#[tauri::command]
pub async fn apercu_fichier_achat(db: State<'_, Db>, etat: State<'_, EtatImpression>, fichier_id: i64) -> Resultat<Apercu> {
    let (nom, mime, octets) = envoi::fichier(&*db.connexion()?, fichier_id)?;
    let extension = match mime.as_str() {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "application/xml" => "xml",
        _ => "pdf",
    };
    Ok(Apercu { jeton: etat.garder_fichier(fichier_id, octets, extension), nom, fige: true, avertissements: Vec::new() })
}

/// « Facturer » des réceptions validées d'un même fournisseur : la facture en brouillon.
#[tauri::command]
pub async fn facturer_receptions(db: State<'_, Db>, ids: Vec<i64>) -> Resultat<DocumentAchat> {
    factures::facturer_receptions(&mut *db.connexion()?, &ids)
}

/// « Facturer » une commande : ses réceptions et prestations pas encore facturées.
#[tauri::command]
pub async fn facturer_commande_fournisseur(db: State<'_, Db>, id: i64) -> Resultat<DocumentAchat> {
    factures::facturer_commande(&mut *db.connexion()?, id)
}

/// Enregistre une facture ou un avoir fournisseur (numéro, comptes figés, verrouillé).
#[tauri::command]
pub async fn enregistrer_facture_achat(db: State<'_, Db>, id: i64) -> Resultat<DocumentAchat> {
    factures::enregistrer(&mut *db.connexion()?, id)
}

/// Avoir en brouillon sur une facture fournisseur enregistrée.
#[tauri::command]
pub async fn crediter_facture_achat(db: State<'_, Db>, id: i64) -> Resultat<DocumentAchat> {
    factures::crediter(&mut *db.connexion()?, id)
}

/// « Mettre à jour le prix d'achat » des lignes cochées d'une facture enregistrée.
#[tauri::command]
pub async fn mettre_a_jour_prix_achat(db: State<'_, Db>, id: i64, lignes: Vec<i64>) -> Resultat<DocumentAchat> {
    factures::mettre_a_jour_prix(&mut *db.connexion()?, id, &lignes)
}

/// Joint la facture du fournisseur (PDF ou image), lue avant de prendre la base.
#[tauri::command]
pub async fn joindre_piece_achat(db: State<'_, Db>, id: i64, chemin: String) -> Resultat<DocumentAchat> {
    let chemin = std::path::PathBuf::from(chemin);
    let nom = chemin.file_name().and_then(|n| n.to_str()).unwrap_or("facture").to_string();
    let octets = std::fs::metadata(&chemin)
        .map_err(|e| AppError::validation("piece", tr!("Fichier illisible : {erreur}.", erreur = e)))
        .and_then(|m| {
            if m.len() as usize > factures::TAILLE_MAX_PIECE {
                Err(AppError::validation("piece", tr!("Fichier trop lourd : 20 Mo au plus.")))
            } else {
                std::fs::read(&chemin).map_err(|e| AppError::validation("piece", tr!("Fichier illisible : {erreur}.", erreur = e)))
            }
        })?;
    factures::joindre_piece(&mut *db.connexion()?, id, &nom, &octets)
}

/// Échéance proposée pour une facture de ce fournisseur datée `date`.
#[tauri::command]
pub async fn echeance_facture_achat(db: State<'_, Db>, fournisseur_id: i64, date: String) -> Resultat<Option<String>> {
    factures::echeance(&*db.connexion()?, fournisseur_id, &date)
}

#[tauri::command]
pub async fn preparer_envoi_achat(db: State<'_, Db>, email: State<'_, EtatEmail>, id: i64, modele_id: Option<i64>) -> Resultat<PreparationEnvoi> {
    envoi::preparer(&*db.connexion()?, &email.chemin_base(), id, modele_id)
}

/// Envoie le document au fournisseur (hors du verrou de la base), l'inscrit au journal, archive
/// le PDF envoyé ; un brouillon passe à « envoyée ».
#[tauri::command]
pub async fn envoyer_document_achat(db: State<'_, Db>, email: State<'_, EtatEmail>, id: i64, envoi: SaisieEnvoi) -> Resultat<DocumentAchat> {
    let _operation = db.operation();
    let pret = envoi::preparer_message(&*db.connexion()?, &email.chemin_base(), id, &envoi)?;
    let canal = pret.canal.clone();
    let resultat = hors_verrou(move || courriel::envoyer(&canal)).await?;
    let mut conn = db.connexion()?;
    envoi::journaliser(&mut conn, &pret, resultat.as_ref().err().map(String::as_str))?;
    match resultat {
        Ok(()) => repo::lire(&conn, id),
        Err(message) => Err(AppError::validation("envoi", message)),
    }
}

#[tauri::command]
pub async fn lister_envois_achat(db: State<'_, Db>, id: i64) -> Resultat<Vec<EnvoiEmail>> {
    courriel::lister_types(&*db.connexion()?, id, &["demande_prix", "commande_fournisseur", "bon_reception", "facture_fournisseur", "avoir_fournisseur"])
}

// ---------------------------------------------------------------------------
// Paiements fournisseurs et virements SEPA (étape 7D)
// ---------------------------------------------------------------------------

/// Échéances qui restent à payer (« Factures fournisseurs à payer », formulaire de paiement).
#[tauri::command]
pub async fn echeances_fournisseurs_ouvertes(db: State<'_, Db>, fournisseur_id: Option<i64>) -> Resultat<Vec<EcheanceFournisseur>> {
    paiements::echeances_ouvertes(&*db.connexion()?, fournisseur_id, &crate::ventes::repo::aujourd_hui())
}

#[tauri::command]
pub async fn avoirs_fournisseur_disponibles(db: State<'_, Db>, fournisseur_id: i64) -> Resultat<Vec<AvoirDisponible>> {
    paiements::avoirs_disponibles(&*db.connexion()?, fournisseur_id)
}

/// « Payer » : avoirs imputés d'abord, puis le paiement.
#[tauri::command]
pub async fn payer_fournisseur(db: State<'_, Db>, saisie: SaisiePaiement) -> Resultat<ResultatPaiement> {
    paiements::payer(&mut *db.connexion()?, saisie)
}

#[tauri::command]
pub async fn lister_paiements_fournisseurs(db: State<'_, Db>, fournisseur_id: Option<i64>) -> Resultat<Vec<PaiementResume>> {
    paiements::lister(&*db.connexion()?, fournisseur_id, None)
}

#[tauri::command]
pub async fn lire_paiement_fournisseur(db: State<'_, Db>, id: i64) -> Resultat<PaiementDetail> {
    paiements::lire(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn supprimer_paiement_fournisseur(db: State<'_, Db>, id: i64) -> Resultat<()> {
    paiements::supprimer(&mut *db.connexion()?, id)
}

/// « Débité le » d'un chèque émis (vide : pas encore débité).
#[tauri::command]
pub async fn debiter_paiement_fournisseur(db: State<'_, Db>, id: i64, date: Option<String>) -> Resultat<PaiementDetail> {
    paiements::debiter(&mut *db.connexion()?, id, date)
}

/// Remboursement reçu du fournisseur sur un avoir.
#[tauri::command]
pub async fn rembourser_avoir_fournisseur(db: State<'_, Db>, saisie: SaisieRemboursement) -> Resultat<PaiementDetail> {
    paiements::rembourser(&mut *db.connexion()?, saisie)
}

/// Compte du fournisseur à une date (vide : aujourd'hui).
#[tauri::command]
pub async fn compte_fournisseur(db: State<'_, Db>, fournisseur_id: i64, au: Option<String>) -> Resultat<CompteFournisseur> {
    let au = au.filter(|a| !a.trim().is_empty()).unwrap_or_else(crate::ventes::repo::aujourd_hui);
    paiements::compte(&*db.connexion()?, fournisseur_id, &au)
}

#[tauri::command]
pub async fn preparer_virement_sepa(db: State<'_, Db>, saisie: SaisieVirement) -> Resultat<VirementSepa> {
    sepa::preparer(&mut *db.connexion()?, saisie)
}

#[tauri::command]
pub async fn lister_virements_sepa(db: State<'_, Db>) -> Resultat<Vec<VirementSepa>> {
    sepa::lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn lire_virement_sepa(db: State<'_, Db>, id: i64) -> Resultat<VirementSepa> {
    sepa::lire(&*db.connexion()?, id)
}

/// Écrit le fichier XML du virement là où l'utilisateur l'a choisi (à déposer à la banque).
#[tauri::command]
pub async fn enregistrer_fichier_virement(db: State<'_, Db>, id: i64, chemin: String) -> Resultat<()> {
    let (_, contenu) = sepa::fichier(&*db.connexion()?, id)?;
    std::fs::write(&chemin, contenu).map_err(|e| AppError::validation("chemin", tr!("Enregistrement impossible : {erreur}.", erreur = e)))
}

#[tauri::command]
pub async fn marquer_virement_exporte(db: State<'_, Db>, id: i64) -> Resultat<VirementSepa> {
    sepa::marquer_exporte(&mut *db.connexion()?, id)
}

#[tauri::command]
pub async fn supprimer_virement_sepa(db: State<'_, Db>, id: i64) -> Resultat<()> {
    sepa::supprimer(&mut *db.connexion()?, id)
}
