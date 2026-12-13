//! Envoi des documents par email (SMTP) : réglages du serveur, mot de passe dans le
//! gestionnaire d'identifiants de Windows, modèles de message, envoi avec le PDF, journal.

pub mod coffre;
pub mod commands;
pub mod envoi;
pub mod graph;
pub mod modeles;
pub mod parametres;
pub mod smtp;

#[cfg(test)]
pub(crate) mod tests;
