//! Contrôle des identifiants français et bancaires : SIRET, n° de TVA, RNA, code APE,
//! IBAN, BIC, identifiant créancier SEPA, email.
//!
//! Les fonctions reçoivent des valeurs déjà « compactées » (sans espaces, en majuscules).
//! Miroir TypeScript : src/app/core/validation/identifiants.ts.

/// SIRET : 14 chiffres et clé de Luhn. Les établissements de La Poste
/// (SIREN 356000000) suivent une règle propre : somme des chiffres multiple de 5.
pub fn siret_valide(siret: &str) -> bool {
    if siret.len() != 14 || !siret.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let chiffres: Vec<u32> = siret.bytes().map(|b| u32::from(b - b'0')).collect();
    let luhn: u32 = chiffres
        .iter()
        .enumerate()
        .map(|(i, &d)| {
            if i % 2 == 0 {
                let x = d * 2;
                if x > 9 { x - 9 } else { x }
            } else {
                d
            }
        })
        .sum();
    luhn % 10 == 0 || (siret.starts_with("356000000") && chiffres.iter().sum::<u32>() % 5 == 0)
}

/// Numéro de TVA intracommunautaire français déduit d'un SIREN (9 chiffres).
pub fn tva_fr(siren: &str) -> Option<String> {
    if siren.len() != 9 {
        return None;
    }
    let n: u64 = siren.parse().ok()?;
    Some(format!("FR{:02}{siren}", (12 + 3 * (n % 97)) % 97))
}

/// Vérifie un numéro de TVA intracommunautaire, et sa cohérence avec le SIRET s'il est connu.
/// Renvoie le message d'erreur à afficher.
pub fn verifier_tva(tva: &str, siret: Option<&str>) -> Result<(), String> {
    let format_ok = tva.is_ascii()
        && (4..=15).contains(&tva.len())
        && tva[..2].bytes().all(|b| b.is_ascii_uppercase())
        && tva[2..].bytes().all(|b| b.is_ascii_alphanumeric());
    if !format_ok {
        return Err(crate::tr!("Numéro de TVA invalide : code pays (2 lettres) suivi de 2 à 13 caractères."));
    }
    let Some(reste) = tva.strip_prefix("FR") else {
        return Ok(()); // Autre pays de l'UE : format vérifié uniquement.
    };
    if reste.len() != 11 || !reste[2..].bytes().all(|b| b.is_ascii_digit()) {
        return Err(crate::tr!("Un numéro de TVA français comporte FR, une clé de 2 caractères et les 9 chiffres du SIREN."));
    }
    let (cle, siren) = reste.split_at(2);
    if cle.bytes().all(|b| b.is_ascii_digit()) && tva_fr(siren).as_deref() != Some(tva) {
        return Err(crate::tr!("La clé de ce numéro de TVA est incorrecte."));
    }
    if let Some(siret) = siret {
        if !siret.starts_with(siren) {
            return Err(crate::tr!("Ce numéro de TVA ne correspond pas au SIREN du SIRET saisi."));
        }
    }
    Ok(())
}

/// RNA : « W » suivi de 9 caractères (chiffres, ou 2A/2B pour la Corse).
pub fn rna_valide(rna: &str) -> bool {
    rna.len() == 10 && rna.starts_with('W') && rna[1..].bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Code APE (NAF rév. 2) : 4 chiffres et une lettre, avec ou sans point (« 16.23Z » ou « 1623Z »).
pub fn ape_valide(ape: &str) -> bool {
    // Que de l'ASCII : les tranches par octets ci-dessous ne coupent jamais un caractère
    // (audit : « 123É » faisait planter l'application).
    if !ape.is_ascii() {
        return false;
    }
    let sans_point: String = ape.chars().filter(|c| *c != '.').collect();
    sans_point.len() == 5
        && sans_point[..4].bytes().all(|b| b.is_ascii_digit())
        && sans_point.as_bytes()[4].is_ascii_uppercase()
        && (ape.len() == 5 || (ape.len() == 6 && ape.as_bytes()[2] == b'.'))
}

/// IBAN : 15 à 34 caractères, clé de contrôle modulo 97 (ISO 13616).
pub fn iban_valide(iban: &str) -> bool {
    if !(15..=34).contains(&iban.len())
        || !iban.is_ascii()
        || !iban[..2].bytes().all(|b| b.is_ascii_uppercase())
        || !iban[2..4].bytes().all(|b| b.is_ascii_digit())
        || !iban.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return false;
    }
    let reordonne = format!("{}{}", &iban[4..], &iban[..4]);
    let mut reste: u32 = 0;
    for c in reordonne.chars() {
        let valeur = c.to_digit(36).unwrap_or(0);
        for chiffre in valeur.to_string().chars() {
            reste = (reste * 10 + chiffre.to_digit(10).unwrap_or(0)) % 97;
        }
    }
    reste == 1
}

/// BIC : 8 ou 11 caractères (banque, pays, localisation, agence facultative).
pub fn bic_valide(bic: &str) -> bool {
    (bic.len() == 8 || bic.len() == 11)
        && bic.is_ascii()
        && bic[..6].bytes().all(|b| b.is_ascii_uppercase())
        && bic[6..].bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Identifiant créancier SEPA français : FR + 2 chiffres de clé + 3 caractères + 6 chiffres.
pub fn ics_valide(ics: &str) -> bool {
    ics.is_ascii()
        && ics.len() == 13
        && ics.starts_with("FR")
        && ics[2..4].bytes().all(|b| b.is_ascii_digit())
        && ics[4..7].bytes().all(|b| b.is_ascii_alphanumeric())
        && ics[7..].bytes().all(|b| b.is_ascii_digit())
}

pub fn email_valide(email: &str) -> bool {
    let Some((local, domaine)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domaine.contains('@')
        && domaine.contains('.')
        && !domaine.starts_with('.')
        && !domaine.ends_with('.')
        && !email.contains(char::is_whitespace)
}

/// Retire tous les espaces et met en majuscules.
pub fn compacter(valeur: &str) -> String {
    valeur.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn siret_et_tva() {
        assert!(siret_valide("73282932000074"));
        assert!(!siret_valide("73282932000075"));
        assert!(siret_valide("35600000000001")); // exception La Poste
        assert_eq!(tva_fr("732829320").as_deref(), Some("FR44732829320"));
        assert!(verifier_tva("FR44732829320", Some("73282932000074")).is_ok());
        assert!(verifier_tva("FR44732829320", Some("44306184100047")).is_err());
        assert!(verifier_tva("FR45732829320", None).is_err());
        assert!(verifier_tva("BE0123456789", None).is_ok());
    }

    #[test]
    fn ape() {
        assert!(ape_valide("16.23Z"));
        assert!(ape_valide("4332A"));
        assert!(!ape_valide("4332"));
        assert!(!ape_valide("43.32a"));
        assert!(!ape_valide("4.332A"));
    }

    #[test]
    fn iban_bic_ics() {
        assert!(iban_valide("FR7630006000011234567890189"));
        assert!(iban_valide("DE89370400440532013000"));
        assert!(!iban_valide("FR7630006000011234567890188"), "clé fausse");
        assert!(!iban_valide("FR76"), "trop court");
        assert!(bic_valide("AGRIFRPP"));
        assert!(bic_valide("AGRIFRPP882"));
        assert!(!bic_valide("AGRI1RPP"));
        assert!(ics_valide("FR12ZZZ123456"));
        assert!(!ics_valide("FR12ZZZ12345"));
    }

    #[test]
    fn rna_email() {
        assert!(rna_valide("W751234567"));
        assert!(rna_valide("W2A1234567"));
        assert!(!rna_valide("751234567"));
        assert!(email_valide("contact@exemple.fr"));
        assert!(!email_valide("contact@exemple"));
        assert_eq!(compacter(" fr 44 732 "), "FR44732");
    }
}
