//! Comptabilité générale (phase 10, docs/comptabilite.md) : écritures automatiques déduites des
//! documents tant qu'elles ne sont pas validées, écritures manuelles, journaux, lettrage,
//! rapprochement bancaire, exports.

pub mod commands;
pub mod echanges;
pub mod etats;
pub mod generation;
pub mod impression;
pub mod lettrage;
pub mod model;
pub mod parametres;
pub mod rapprochement;
pub mod releves;
pub mod repo;
pub mod saisie;
pub mod validation;

#[cfg(test)]
mod tests;
