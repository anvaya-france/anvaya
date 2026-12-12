//! Compilation Typst → PDF/A-3b.
//!
//! Le PDF est reproductible : identifiant et date fixés par l'appelant, polices embarquées,
//! pas d'horloge. Les mêmes données donnent les mêmes octets (dédoublonnage par empreinte).

use typst::foundations::{Datetime, Smart};
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards, Timestamp};

use super::monde::Monde;
use crate::error::{AppError, Resultat};

/// Un PDF produit, avec son nombre de pages et les avertissements de Typst.
pub struct Rendu {
    pub pdf: Vec<u8>,
    #[allow(dead_code)]
    pub pages: usize,
    pub avertissements: Vec<String>,
    #[cfg(test)]
    pub document: PagedDocument,
}

/// Horodatage du PDF : `AAAA-MM-JJ` ou `AAAA-MM-JJTHH:MM:SSZ` (UTC).
fn horodatage(texte: &str) -> Option<Timestamp> {
    let nombre = |de: usize, a: usize| texte.get(de..a).and_then(|t| t.parse::<i64>().ok());
    let (an, mois, jour) = (nombre(0, 4)?, nombre(5, 7)?, nombre(8, 10)?);
    let (h, m, s) = (nombre(11, 13).unwrap_or(0), nombre(14, 16).unwrap_or(0), nombre(17, 19).unwrap_or(0));
    let date = Datetime::from_ymd_hms(an as i32, mois as u8, jour as u8, h as u8, m as u8, s as u8)?;
    Some(Timestamp::new_utc(date))
}

/// Compile `principal` (source Typst) avec ses fichiers virtuels.
/// `ident` : identifiant stable du document ; `date` : date du PDF (voir [`horodatage`]).
pub fn rendre(principal: &str, fichiers: Vec<(&str, Vec<u8>)>, ident: &str, date: &str) -> Resultat<Rendu> {
    let monde = Monde::nouveau(principal, fichiers);
    let resultat = typst::compile::<PagedDocument>(&monde);
    let avertissements: Vec<String> = resultat.warnings.iter().map(|d| d.message.to_string()).collect();
    let document = resultat.output.map_err(|erreurs| erreur_modele(&erreurs))?;
    let standards = PdfStandards::new(&[PdfStandard::A_3b]).map_err(|e| AppError::base(format!("Norme PDF : {}", e.message())))?;
    let options = PdfOptions {
        ident: Smart::Custom(ident.to_string()),
        creator: Smart::Custom(Some(crate::application::NOM.into())),
        timestamp: horodatage(date),
        standards,
        tagged: true,
        ..Default::default()
    };
    let pdf = typst_pdf::pdf(&document, &options).map_err(|erreurs| erreur_modele(&erreurs))?;
    let pages = document.pages().len();
    // Le cache de Typst grandit à chaque rendu : on garde les entrées récentes seulement.
    comemo::evict(10);
    Ok(Rendu {
        pdf,
        pages,
        avertissements,
        #[cfg(test)]
        document,
    })
}

fn erreur_modele(erreurs: &[typst::diag::SourceDiagnostic]) -> AppError {
    let details: Vec<String> = erreurs
        .iter()
        .take(3)
        .map(|e| {
            let mut texte = e.message.to_string();
            for indice in &e.hints {
                texte.push_str(&format!(" ({})", indice.v));
            }
            texte
        })
        .collect();
    AppError::base(format!("Erreur du modèle d'impression : {}", details.join(" ; ")))
}
