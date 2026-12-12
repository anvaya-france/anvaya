//! Intégration PDP / Plateforme Agréée (Super PDP) : configuration OAuth 2.1, vérification
//! annuaire, pré-validation Factur-X, transmission électronique des factures/avoirs émis et
//! suivi asynchrone du cycle de vie (`invoice_events`).

pub mod commands;
pub mod envois;
pub mod model;
pub mod parametres;
pub mod superpdp;

#[cfg(test)]
mod tests;
