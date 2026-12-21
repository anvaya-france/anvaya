//! Conformité anti-fraude (art. 286-I-3° bis du CGI, BOI-TVA-DECLA-30-10-30) : journal scellé
//! des ventes et des encaissements, clé de signature du poste, opérateur, vérification.
//! Tout le code qui porte la conformité est ici ou appelé d'ici : c'est le périmètre dont un
//! changement fait une version majeure (docs/conformite.md).

pub mod archives;
pub mod cles;
pub mod impression;
pub mod commands;
pub mod contenus;
pub mod horodatage;
pub mod operateur;
pub mod periodes;
pub mod restauration;
pub mod scellement;
pub mod temoin;
pub mod verification;

#[cfg(test)]
mod tests;

pub use scellement::{a_l_ouverture, sceller_annulation, sceller_reglage, sceller_reglement, sceller_repartition, sceller_vente};

/// Empreinte du périmètre de la conformité (test `perimetre_de_la_conformite_reconnu`). Quand ce
/// code change, le test échoue tant que le changement n'a pas été reconnu comme majeur
/// (nouvelle attestation de l'éditeur) ou mineur, puis cette valeur reportée.
#[cfg_attr(not(test), allow(dead_code))]
pub const EMPREINTE_PERIMETRE: &str = "5b4a5c617947f0095176f8996fdaa5b2093ac328a840a21911aa13b9f2ceb3a4";
