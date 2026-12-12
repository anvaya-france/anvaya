//! Assistant guidé Clippy : chat connecté à l'API Google Gemini (clé rangée dans le coffre
//! d'identifiants de Windows, jamais dans la base ni dans les sauvegardes) et génération de
//! simulations guidées non destructives sur les écrans d'anvaya.

pub mod commands;
pub mod contexte;
pub mod gemini;
pub mod model;
pub mod parametres;

#[cfg(test)]
mod tests;
