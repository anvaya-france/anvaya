use serde::Serialize;

/// Erreur renvoyée au frontend, sérialisée en
/// `{ "type": "validation" | "doublon" | "base", "champ"?: string, "message": string }`.
#[derive(Debug, thiserror::Error, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AppError {
    /// Donnée saisie invalide. `champ` désigne le champ du formulaire concerné.
    #[error("{message}")]
    Validation { champ: String, message: String },

    /// Donnée déjà présente (ex. SIRET utilisé par un autre client).
    #[error("{message}")]
    Doublon { champ: String, message: String },

    /// Problème technique côté base de données.
    #[error("{message}")]
    Base { message: String },
}

impl AppError {
    pub fn validation(champ: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Validation {
            champ: champ.into(),
            message: message.into(),
        }
    }

    pub fn base(message: impl Into<String>) -> Self {
        Self::Base {
            message: message.into(),
        }
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        // Le message d'un déclencheur (`RAISE(ABORT, '…')`) est traduit d'après son texte français ;
        // les autres messages de SQLite restent tels quels.
        let detail = match &e {
            rusqlite::Error::SqliteFailure(_, Some(message)) => crate::i18n::traduire_texte(crate::i18n::langue_interface(), message),
            _ => e.to_string(),
        };
        Self::base(crate::tr!("Erreur de base de données : {detail}", detail = detail))
    }
}

pub type Resultat<T> = Result<T, AppError>;
