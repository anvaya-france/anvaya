//! Sauvegarde hors site sur Google Drive (OAuth 2.0 PKCE + Drive API v3, scope minimal `drive.file`).

pub mod api;
pub mod coffre;
pub mod commands;
pub mod model;
pub mod oauth;

#[cfg(test)]
mod tests;
