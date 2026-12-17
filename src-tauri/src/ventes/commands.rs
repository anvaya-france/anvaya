//! Commandes Tauri des documents de vente.

use tauri::State;

use super::model::{
    AFacturer, ContexteLignes, DemandeFacture, DemandeLigne, DetailsTransition, DocumentDetail, DocumentResume, Echeance,
    EcheanceListe, ElementALivrer, InfosClientDocument, LignePreparee, SaisieDocument,
};
use super::{echeancier, emission, facturation, prix, repo, suivi, tableau, transferts, Action, NatureAvoir, TypeDocument};
use crate::impression::commands::{copier_si_demande, EtatImpression};
use crate::db::Db;
use crate::error::Resultat;

#[tauri::command]
pub async fn lister_documents_vente(db: State<'_, Db>, type_document: TypeDocument) -> Resultat<Vec<DocumentResume>> {
    repo::lister(&*db.connexion()?, type_document)
}

/// « Mon Tableau » : indicateurs des devis, derniers devis et activité récente.
#[tauri::command]
pub async fn lire_tableau_de_bord(db: State<'_, Db>) -> Resultat<tableau::TableauDeBord> {
    tableau::lire(&*db.connexion()?)
}

#[tauri::command]
pub async fn lire_document_vente(db: State<'_, Db>, id: i64) -> Resultat<DocumentDetail> {
    repo::lire(&*db.connexion()?, id)
}

/// Formulaire d'un nouveau document : vide, pour un client, ou copié d'un autre document.
#[tauri::command]
pub async fn preparer_document_vente(
    db: State<'_, Db>,
    type_document: TypeDocument,
    client_id: Option<i64>,
    depuis: Option<i64>,
) -> Resultat<SaisieDocument> {
    repo::nouveau(&*db.connexion()?, type_document, client_id, depuis)
}

#[tauri::command]
pub async fn infos_client_document(db: State<'_, Db>, client_id: i64) -> Resultat<InfosClientDocument> {
    repo::infos_client(&*db.connexion()?, client_id)
}

/// Lignes d'articles avec le meilleur prix et la TVA du client (une seule requête pour plusieurs articles).
#[tauri::command]
pub async fn preparer_lignes_vente(
    db: State<'_, Db>,
    contexte: ContexteLignes,
    demandes: Vec<DemandeLigne>,
) -> Resultat<Vec<LignePreparee>> {
    prix::preparer_lignes(&*db.connexion()?, &contexte, &demandes)
}

#[tauri::command]
pub async fn creer_document_vente(db: State<'_, Db>, saisie: SaisieDocument) -> Resultat<DocumentDetail> {
    repo::creer(&mut *db.connexion()?, saisie)
}

#[tauri::command]
pub async fn modifier_document_vente(db: State<'_, Db>, id: i64, saisie: SaisieDocument) -> Resultat<DocumentDetail> {
    repo::modifier(&mut *db.connexion()?, id, saisie)
}

#[tauri::command]
pub async fn supprimer_document_vente(db: State<'_, Db>, id: i64) -> Resultat<()> {
    repo::supprimer(&mut *db.connexion()?, id)
}

#[tauri::command]
pub async fn changer_etat_document_vente(
    db: State<'_, Db>,
    etat: State<'_, EtatImpression>,
    id: i64,
    action: Action,
    details: Option<DetailsTransition>,
) -> Resultat<DocumentDetail> {
    let mut conn = db.connexion()?;
    let mut d = repo::changer_etat(&mut conn, id, action, details.unwrap_or_default())?;
    // Le devis finalisé est copié dans le dossier des documents (sans rien bloquer).
    if action == Action::Finaliser {
        d.avertissements.extend(copier_si_demande(&conn, &etat, &d));
    }
    Ok(d)
}

#[tauri::command]
pub async fn dupliquer_document_vente(db: State<'_, Db>, id: i64) -> Resultat<DocumentDetail> {
    repo::dupliquer(&mut *db.connexion()?, id)
}

/// Devis → commande, commande → bon de livraison : le nouveau document est enregistré aussitôt.
#[tauri::command]
pub async fn transformer_document_vente(db: State<'_, Db>, id: i64, vers: TypeDocument) -> Resultat<DocumentDetail> {
    transferts::transformer(&mut *db.connexion()?, id, vers)
}

/// Ventes › Suivi › Éléments à livrer.
#[tauri::command]
pub async fn lister_elements_a_livrer(db: State<'_, Db>) -> Resultat<Vec<ElementALivrer>> {
    suivi::elements_a_livrer(&*db.connexion()?)
}

/// Facture (brouillon) d'un devis ou d'une commande : quantités, acompte, situation, solde.
#[tauri::command]
pub async fn facturer_document_vente(db: State<'_, Db>, id: i64, demande: DemandeFacture) -> Resultat<DocumentDetail> {
    transferts::facturer(&mut *db.connexion()?, id, demande)
}

/// Une facture (brouillon) pour des bons de livraison validés du même client.
#[tauri::command]
pub async fn facturer_bons_livraison(db: State<'_, Db>, bons: Vec<i64>) -> Resultat<DocumentDetail> {
    transferts::facturer_livraisons(&mut *db.connexion()?, &bons)
}

/// Avoir (brouillon) d'une facture émise : annulation ou partiel.
#[tauri::command]
pub async fn crediter_facture(db: State<'_, Db>, id: i64, nature: NatureAvoir) -> Resultat<DocumentDetail> {
    transferts::crediter(&mut *db.connexion()?, id, nature)
}

/// Émet une facture ou un avoir : numéro, mentions figées, document inaltérable.
#[tauri::command]
pub async fn emettre_document_vente(db: State<'_, Db>, etat: State<'_, EtatImpression>, id: i64, date: Option<String>) -> Resultat<DocumentDetail> {
    let mut conn = db.connexion()?;
    let mut d = emission::emettre(&mut conn, id, date)?;
    // Copie du PDF émis dans le dossier des documents, après l'émission : un échec n'annule rien.
    d.avertissements.extend(copier_si_demande(&conn, &etat, &d));
    Ok(d)
}

/// « + Nouveau › Facture » : bons de livraison et contrats à facturer.
#[tauri::command]
pub async fn lister_a_facturer(db: State<'_, Db>) -> Resultat<AFacturer> {
    facturation::a_facturer(&*db.connexion()?)
}

#[tauri::command]
pub async fn lire_echeancier(db: State<'_, Db>, document_id: i64) -> Resultat<Vec<Echeance>> {
    echeancier::lire(&*db.connexion()?, document_id)
}

#[tauri::command]
pub async fn enregistrer_echeancier(db: State<'_, Db>, document_id: i64, echeances: Vec<Echeance>) -> Resultat<Vec<Echeance>> {
    echeancier::enregistrer(&mut *db.connexion()?, document_id, echeances)
}

/// Une facture en brouillon (prévisionnelle) par échéance encore à facturer.
#[tauri::command]
pub async fn generer_factures_previsionnelles(db: State<'_, Db>, document_id: i64) -> Resultat<Vec<Echeance>> {
    echeancier::generer(&mut *db.connexion()?, document_id)
}

/// Ventes › Suivi › Échéancier de facturation.
#[tauri::command]
pub async fn lister_echeances_facturation(db: State<'_, Db>) -> Resultat<Vec<EcheanceListe>> {
    echeancier::lister(&*db.connexion()?)
}

