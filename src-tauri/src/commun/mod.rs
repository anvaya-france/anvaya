//! Briques communes à toutes les entités : numérotation, liens entre documents,
//! journal d'audit, archivage et préférences.

pub mod adresses;
pub mod archive;
pub mod audit;
// Calcul des documents : utilisé par les commandes de devis et factures (phase 4).
#[allow(dead_code)]
pub mod calcul;
pub mod commands;
pub mod fichiers;
pub mod format;
pub mod identifiants;
// Les liens servent aux documents commerciaux (phase 4) ; testés dès maintenant.
#[allow(dead_code)]
pub mod liens;
pub mod numerotation;
pub mod oauth;
pub mod pays;
mod pays_noms;
pub mod preferences;
pub mod saisie;
pub mod textes;
pub mod textes_standard;

use crate::error::{AppError, Resultat};

/// Travail long (réseau, lecture d'un gros fichier) hors du fil des commandes et sans tenir la
/// base : la connexion (un seul verrou) reste libre pendant ce temps.
pub async fn hors_verrou<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Resultat<R> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| AppError::base(e.to_string()))
}
