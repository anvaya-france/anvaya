//! Pays d'établissement d'un client ou d'un fournisseur, et l'identifiant qui va avec
//! (docs/tiers.md).
//!
//! En France, l'entreprise s'identifie par son SIRET (et, selon le type, son RNA, son numéro
//! d'immatriculation de copropriété, son code service Chorus Pro). Ailleurs, ces registres
//! n'existent pas : on saisit le numéro d'identification du pays (CUI roumain, numéro BCE
//! belge, Handelsregisternummer allemand…), en texte libre, et la forme juridique en toutes
//! lettres.

use crate::commun::pays;
use crate::commun::saisie::texte;
use crate::error::{AppError, Resultat};
use crate::tr;

use super::TypeTiers;

/// Longueur maximale d'un numéro d'identification étranger.
const LONGUEUR_IDENTIFIANT: usize = 40;

/// Pays saisi : son code ISO s'il est reconnu, sinon le texte tel quel (refusé par `valider`).
/// Absent : la France, comme pour les adresses.
pub fn nettoyer_pays(saisi: Option<String>) -> String {
    match texte(saisi) {
        None => "FR".to_string(),
        Some(t) => pays::code_iso(Some(&t)).map(str::to_string).unwrap_or(t),
    }
}

/// Numéro d'identification hors de France : espaces superflus retirés, vide = absent.
pub fn nettoyer_identifiant(saisi: Option<String>) -> Option<String> {
    texte(saisi).map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Pays connu, et identifiant étranger au bon format. Champs en erreur : `pays`,
/// `identifiantEntreprise`.
pub fn valider(tiers: TypeTiers, code_pays: &str, identifiant: Option<&str>) -> Resultat<()> {
    if !pays::connu(code_pays) {
        let message = match tiers {
            TypeTiers::Client => tr!("Pays du client non reconnu : « {pays} ». Choisissez-le dans la liste.", pays = code_pays),
            TypeTiers::Fournisseur => tr!("Pays du fournisseur non reconnu : « {pays} ». Choisissez-le dans la liste.", pays = code_pays),
        };
        return Err(AppError::validation("pays", message));
    }
    if let Some(id) = identifiant {
        let permis = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '/' | '-' | '.' | '_');
        if id.chars().count() > LONGUEUR_IDENTIFIANT || !id.chars().all(permis) {
            return Err(AppError::validation(
                "identifiantEntreprise",
                tr!("Le numéro d'identification comporte au plus 40 caractères : lettres, chiffres, espaces et / - . _"),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pays_et_identifiant() {
        assert_eq!(nettoyer_pays(None), "FR");
        assert_eq!(nettoyer_pays(Some(" roumanie ".into())), "RO");
        assert_eq!(nettoyer_pays(Some("ro".into())), "RO");
        assert_eq!(nettoyer_pays(Some("Atlantide".into())), "Atlantide");
        assert_eq!(nettoyer_identifiant(Some("  J40 / 1234   / 2020 ".into())).as_deref(), Some("J40 / 1234 / 2020"));
        assert_eq!(nettoyer_identifiant(Some("   ".into())), None);

        assert!(valider(TypeTiers::Client, "RO", Some("RO 12345678")).is_ok());
        assert!(valider(TypeTiers::Fournisseur, "DE", Some("HRB 12345")).is_ok());
        let champ = |r: Resultat<()>| match r {
            Err(AppError::Validation { champ, .. }) => champ,
            autre => panic!("erreur de validation attendue, obtenu {autre:?}"),
        };
        assert_eq!(champ(valider(TypeTiers::Client, "Atlantide", None)), "pays");
        assert_eq!(champ(valider(TypeTiers::Client, "RO", Some("RO#123"))), "identifiantEntreprise");
        assert_eq!(champ(valider(TypeTiers::Client, "RO", Some(&"1".repeat(41)))), "identifiantEntreprise");
    }
}
