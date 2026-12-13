//! Relances des factures impayées (phase 6C) : trois niveaux (rappel, relance, mise en demeure)
//! proposés d'après le retard, lettres et emails, pénalités de retard et indemnité forfaitaire
//! des clients professionnels, suivi des échéances (litige, date convenue), historique figé.
//! Règles : docs/relances.md.

pub mod commands;
pub mod lettres;
pub mod model;
pub mod parametres;
pub mod penalites;
pub mod propositions;
pub mod repo;

#[cfg(test)]
mod tests;
