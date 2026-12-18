//! Compilation Typst → PDF/A-3b.
//!
//! Le PDF est reproductible : identifiant et date fixés par l'appelant, polices embarquées,
//! pas d'horloge. Les mêmes données donnent les mêmes octets (dédoublonnage par empreinte).

use typst::foundations::{Datetime, Smart};
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards, Timestamp};

use super::monde::Monde;
use crate::error::{AppError, Resultat};
use crate::tr;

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
    // Les données (JSON) n'apportent que des caractères que les polices savent dessiner : un
    // autre (emoji, idéogramme…) est remplacé par « ? » et cité dans les avertissements (audit :
    // il faisait échouer tout le PDF, émission de facture comprise).
    let mut remplaces: Vec<char> = Vec::new();
    let fichiers: Vec<(&str, Vec<u8>)> = fichiers
        .into_iter()
        .map(|(nom, octets)| {
            if !nom.ends_with(".json") {
                return (nom, octets);
            }
            let Ok(mut v) = serde_json::from_slice::<serde_json::Value>(&octets) else { return (nom, octets) };
            if remplacer_hors_police(&mut v, &mut remplaces) {
                (nom, serde_json::to_vec(&v).unwrap_or(octets))
            } else {
                (nom, octets)
            }
        })
        .collect();
    let monde = Monde::nouveau(principal, fichiers);
    let resultat = typst::compile::<PagedDocument>(&monde);
    let mut avertissements: Vec<String> = resultat.warnings.iter().map(|d| d.message.to_string()).collect();
    if !remplaces.is_empty() {
        let liste: String = remplaces.iter().take(10).map(|c| format!("« {c} »")).collect::<Vec<_>>().join(", ");
        avertissements.push(tr!("Caractères que l'impression ne sait pas dessiner, remplacés par « ? » : {liste}.", liste = liste));
    }
    let document = resultat.output.map_err(|erreurs| erreur_modele(&erreurs))?;
    let standards = PdfStandards::new(&[PdfStandard::A_3b]).map_err(|e| AppError::base(tr!("Norme PDF : {erreur}", erreur = e.message())))?;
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
    AppError::base(tr!("Erreur du modèle d'impression : {details}", details = details.join(" ; ")))
}

/// Caractères de mise en forme sans glyphe (Unicode « Cf ») que les textes collés apportent.
fn invisible(c: char) -> bool {
    matches!(c, '\u{00AD}' | '\u{061C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206F}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}')
}

/// Un caractère que les polices embarquées dessinent (les blancs et caractères de contrôle ne
/// demandent pas de glyphe).
fn dessinable(c: char) -> bool {
    c.is_whitespace() || c.is_control() || crate::impression::monde::polices().first().is_some_and(|p| p.info().coverage.contains(c as u32))
}

/// Remplace dans les textes de `v` les caractères non dessinables par « ? » ; vrai si
/// quelque chose a changé.
fn remplacer_hors_police(v: &mut serde_json::Value, remplaces: &mut Vec<char>) -> bool {
    match v {
        serde_json::Value::String(t) if !t.chars().all(dessinable) => {
            *t = t
                .chars()
                .filter_map(|c| {
                    if dessinable(c) {
                        Some(c)
                    } else if invisible(c) {
                        // Trait d'union conditionnel, liaisons, marques de sens… : rien à
                        // dessiner, ils partent sans « ? » ni avertissement (audit).
                        None
                    } else {
                        if !remplaces.contains(&c) {
                            remplaces.push(c);
                        }
                        Some('?')
                    }
                })
                .collect();
            true
        }
        serde_json::Value::Array(l) => l.iter_mut().fold(false, |change, x| remplacer_hors_police(x, remplaces) | change),
        serde_json::Value::Object(m) => m.values_mut().fold(false, |change, x| remplacer_hors_police(x, remplaces) | change),
        _ => false,
    }
}
