//! QR code de paiement SEPA des factures (norme EPC069-12 de l'European Payments Council, dite
//! « GiroCode ») : le client le scanne avec l'application de sa banque, qui prépare le virement
//! (bénéficiaire, IBAN, montant, référence).
//!
//! Le QR code est rendu en SVG, toujours le même pour les mêmes données : le PDF reste
//! reproductible.

use qrcode::render::svg;
use qrcode::{EcLevel, QrCode};

/// Montant le plus élevé qu'accepte la norme : 999 999 999,99 €.
const MONTANT_MAX: i64 = 99_999_999_999;
const NOM_MAX: usize = 70;
const REFERENCE_MAX: usize = 140;

fn tronque(texte: &str, max: usize) -> String {
    texte.trim().chars().take(max).collect()
}

/// Texte du QR code (version 002, UTF-8, virement SEPA) : BIC (facultatif depuis la version
/// 002), bénéficiaire, IBAN, montant en euros, référence libre. `None` si l'IBAN est vide ou le
/// montant hors des bornes de la norme (de 0,01 € à 999 999 999,99 €).
pub fn charge_utile(bic: Option<&str>, beneficiaire: &str, iban: &str, centimes: i64, reference: &str) -> Option<String> {
    let iban: String = iban.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_uppercase();
    let beneficiaire = tronque(beneficiaire, NOM_MAX);
    if iban.is_empty() || iban.len() > 34 || beneficiaire.is_empty() || !(1..=MONTANT_MAX).contains(&centimes) {
        return None;
    }
    let bic: String = bic.unwrap_or_default().chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_uppercase();
    let montant = format!("EUR{}.{:02}", centimes / 100, centimes % 100);
    // Code de service, version, encodage (1 : UTF-8), virement SEPA ; puis le but (vide) et la
    // référence structurée (vide : la référence libre la remplace).
    Some(["BCD", "002", "1", "SCT", &bic, &beneficiaire, &iban, &montant, "", "", &tronque(reference, REFERENCE_MAX)].join("\n"))
}

/// Le QR code de `charge` en SVG (correction d'erreur M, comme le demande la norme), avec sa
/// marge blanche.
pub fn svg(charge: &str) -> Option<String> {
    let code = QrCode::with_error_correction_level(charge.as_bytes(), EcLevel::M).ok()?;
    Some(code.render::<svg::Color<'_>>().module_dimensions(1, 1).build())
}

/// Le QR code d'un virement, en SVG, si les données le permettent.
pub fn virement(bic: Option<&str>, beneficiaire: &str, iban: &str, centimes: i64, reference: &str) -> Option<String> {
    svg(&charge_utile(bic, beneficiaire, iban, centimes, reference)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charge_utile_selon_la_norme() {
        let charge = charge_utile(Some("agri frpp"), "Atelier du Chêne", "FR76 3000 6000 0112 3456 7890 189", 123_456, "F2026-0042").unwrap();
        assert_eq!(charge, "BCD\n002\n1\nSCT\nAGRIFRPP\nAtelier du Chêne\nFR7630006000011234567890189\nEUR1234.56\n\n\nF2026-0042");
        // BIC facultatif, centimes sur deux chiffres.
        let charge = charge_utile(None, "Atelier", "FR7630006000011234567890189", 5, "F1").unwrap();
        assert!(charge.contains("\nSCT\n\nAtelier\n") && charge.contains("\nEUR0.05\n"), "{charge}");
    }

    #[test]
    fn pas_de_qr_code_hors_des_bornes() {
        let iban = "FR7630006000011234567890189";
        assert!(charge_utile(None, "Atelier", iban, 0, "F1").is_none(), "montant nul");
        assert!(charge_utile(None, "Atelier", iban, -100, "F1").is_none(), "montant négatif");
        assert!(charge_utile(None, "Atelier", iban, MONTANT_MAX + 1, "F1").is_none(), "au-delà du plafond");
        assert!(charge_utile(None, "Atelier", iban, MONTANT_MAX, "F1").is_some(), "plafond");
        assert!(charge_utile(None, "Atelier", "  ", 100, "F1").is_none(), "sans IBAN");
        assert!(charge_utile(None, " ", iban, 100, "F1").is_none(), "sans bénéficiaire");
    }

    #[test]
    fn noms_et_references_tronques() {
        let long = "x".repeat(200);
        let charge = charge_utile(None, &long, "FR7630006000011234567890189", 100, &long).unwrap();
        let lignes: Vec<&str> = charge.split('\n').collect();
        assert_eq!((lignes[5].chars().count(), lignes[10].chars().count()), (NOM_MAX, REFERENCE_MAX));
    }

    #[test]
    fn svg_reproductible() {
        let a = virement(None, "Atelier", "FR7630006000011234567890189", 100, "F1").unwrap();
        let b = virement(None, "Atelier", "FR7630006000011234567890189", 100, "F1").unwrap();
        assert_eq!(a, b);
        assert!(a.contains("<svg") && a.is_ascii(), "{a}");
    }
}
