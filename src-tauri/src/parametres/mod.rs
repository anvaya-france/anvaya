//! Paramètres de l'entreprise (Fichier › Préférences) et référentiels
//! (Structure › plan comptable, journaux, banques, catégories comptables, commerciaux, tarifs).

pub mod assistant;
pub mod banques;
pub mod categories;
pub mod commerciaux;
pub mod comptes;
pub mod documents;
pub mod exercices;
pub mod metiers;
pub mod reglements;
pub mod societe;
pub mod tarifs;
pub mod tva;

pub(crate) use crate::commun::saisie::texte;
use crate::error::{AppError, Resultat};

pub(crate) fn erreur<T>(champ: impl Into<String>, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}
