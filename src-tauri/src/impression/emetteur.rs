//! L'émetteur imprimé sur un document : l'entreprise et sa banque, telles qu'elles étaient
//! quand le document a été figé (devis finalisé, facture émise), sinon telles qu'aujourd'hui.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, Resultat};
use crate::tr;
use crate::parametres::banques::{self, Banque};
use crate::parametres::societe::{self, Societe};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmetteurFige {
    pub nom_legal: String,
    pub societe: Societe,
    /// Banque dont le RIB est imprimé (absente des documents figés avant l'impression).
    #[serde(default)]
    pub banque: Option<Banque>,
}

/// L'entreprise et sa banque par défaut, aujourd'hui.
pub fn actuel(conn: &Connection) -> Resultat<EmetteurFige> {
    let societe = societe::lire(conn)?;
    Ok(EmetteurFige { nom_legal: societe::nom_legal(&societe), societe, banque: banques::par_defaut(conn)? })
}

/// L'émetteur figé sur le document, ou l'émetteur actuel s'il n'a pas encore été figé.
pub fn du_document(conn: &Connection, document_id: i64) -> Resultat<EmetteurFige> {
    let fige: Option<String> = conn
        .query_row("SELECT emetteur FROM documents_vente WHERE id = ?1", [document_id], |r| r.get(0))
        .optional()?
        .flatten();
    match fige {
        Some(json) => serde_json::from_str(&json).map_err(|e| AppError::base(tr!("Émetteur figé illisible : {erreur}", erreur = e))),
        None => actuel(conn),
    }
}

/// JSON écrit dans la colonne `emetteur` au moment de figer le document.
pub fn en_json(e: &EmetteurFige) -> Resultat<String> {
    serde_json::to_string(e).map_err(|err| AppError::base(err.to_string()))
}
