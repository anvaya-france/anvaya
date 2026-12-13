//! Règlements clients (phase 6) : échéances des factures émises, encaissements et leurs
//! affectations, avoirs imputés, état du paiement des factures, compte et encours des clients.
//!
//! Les factures émises sont inaltérables : rien n'est écrit sur elles. Ce qui est dû est dans
//! `echeances_clients`, ce qui est reçu dans `reglements_clients`, et `affectations` relie les
//! deux (migration 0024). Chèques remis en banque, rejets et remboursements : migration 0025.
//! Relevés de compte, balance âgée et débiteurs, calculés à une date : `etats`, `releves`.
//! Règles : docs/reglements.md.

pub mod commands;
pub mod echeances;
pub mod etats;
pub mod impression;
pub mod model;
pub mod releves;
pub mod remboursements;
pub mod remises;
pub mod repo;
pub mod statut;

#[cfg(test)]
mod tests;
