//! Pays des adresses (saisis en texte) → code ISO 3166-1 alpha-2, pour la facture électronique.

/// Noms usuels en français (sans accents, minuscules) et leur code.
const PAYS: &[(&str, &str)] = &[
    ("france", "FR"), ("france metropolitaine", "FR"), ("belgique", "BE"), ("suisse", "CH"),
    ("luxembourg", "LU"), ("monaco", "MC"), ("allemagne", "DE"), ("espagne", "ES"), ("italie", "IT"),
    ("pays-bas", "NL"), ("pays bas", "NL"), ("portugal", "PT"), ("autriche", "AT"), ("irlande", "IE"),
    ("royaume-uni", "GB"), ("royaume uni", "GB"), ("angleterre", "GB"), ("andorre", "AD"),
    ("etats-unis", "US"), ("etats unis", "US"), ("canada", "CA"), ("danemark", "DK"), ("suede", "SE"),
    ("norvege", "NO"), ("finlande", "FI"), ("pologne", "PL"), ("grece", "GR"), ("republique tcheque", "CZ"),
    ("tchequie", "CZ"), ("hongrie", "HU"), ("roumanie", "RO"), ("bulgarie", "BG"), ("croatie", "HR"),
    ("slovenie", "SI"), ("slovaquie", "SK"), ("estonie", "EE"), ("lettonie", "LV"), ("lituanie", "LT"),
    ("malte", "MT"), ("chypre", "CY"), ("maroc", "MA"), ("algerie", "DZ"), ("tunisie", "TN"),
];

/// Codes acceptés tels quels (saisis directement : « FR », « be »…).
const CODES: &[&str] = &[
    "FR", "BE", "CH", "LU", "MC", "DE", "ES", "IT", "NL", "PT", "AT", "IE", "GB", "AD", "US", "CA", "DK", "SE", "NO",
    "FI", "PL", "GR", "CZ", "HU", "RO", "BG", "HR", "SI", "SK", "EE", "LV", "LT", "MT", "CY", "MA", "DZ", "TN",
];

/// Nom en français d'un code ISO (adresse d'un fournisseur reçue par la plateforme) ; le code
/// lui-même s'il n'est pas connu.
pub fn nom(code: &str) -> String {
    const NOMS: &[(&str, &str)] = &[
        ("FR", "France"), ("BE", "Belgique"), ("CH", "Suisse"), ("LU", "Luxembourg"), ("MC", "Monaco"), ("DE", "Allemagne"),
        ("ES", "Espagne"), ("IT", "Italie"), ("NL", "Pays-Bas"), ("PT", "Portugal"), ("AT", "Autriche"), ("IE", "Irlande"),
        ("GB", "Royaume-Uni"), ("AD", "Andorre"), ("US", "États-Unis"), ("CA", "Canada"), ("DK", "Danemark"), ("SE", "Suède"),
        ("NO", "Norvège"), ("FI", "Finlande"), ("PL", "Pologne"), ("GR", "Grèce"), ("CZ", "Tchéquie"), ("HU", "Hongrie"),
        ("RO", "Roumanie"), ("BG", "Bulgarie"), ("HR", "Croatie"), ("SI", "Slovénie"), ("SK", "Slovaquie"), ("EE", "Estonie"),
        ("LV", "Lettonie"), ("LT", "Lituanie"), ("MT", "Malte"), ("CY", "Chypre"), ("MA", "Maroc"), ("DZ", "Algérie"), ("TN", "Tunisie"),
    ];
    let code = code.trim().to_uppercase();
    NOMS.iter().find(|(c, _)| *c == code).map(|(_, n)| (*n).to_string()).unwrap_or(code)
}

/// Texte en minuscules, sans accents (é → e, œ → oe…).
pub(crate) fn sans_accents(texte: &str) -> String {
    texte
        .trim()
        .to_lowercase()
        .replace('œ', "oe")
        .replace('æ', "ae")
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Code ISO d'un pays saisi ; vide : la France. `None` si le pays n'est pas reconnu.
pub fn code_iso(pays: Option<&str>) -> Option<&'static str> {
    let texte = pays.map(str::trim).unwrap_or_default();
    if texte.is_empty() {
        return Some("FR");
    }
    let majuscules = texte.to_uppercase();
    if let Some(code) = CODES.iter().find(|c| **c == majuscules) {
        return Some(code);
    }
    let nom = sans_accents(texte);
    PAYS.iter().find(|(n, _)| *n == nom).map(|(_, code)| *code)
}

#[cfg(test)]
mod tests {
    use super::code_iso;

    #[test]
    fn pays_reconnus() {
        assert_eq!(code_iso(None), Some("FR"));
        assert_eq!(code_iso(Some("  ")), Some("FR"));
        assert_eq!(code_iso(Some("FRANCE")), Some("FR"));
        assert_eq!(code_iso(Some("États-Unis")), Some("US"));
        assert_eq!(code_iso(Some("be")), Some("BE"));
        assert_eq!(code_iso(Some("Pays-Bas")), Some("NL"));
        assert_eq!(code_iso(Some("Atlantide")), None);
        assert_eq!(super::nom("de"), "Allemagne");
        assert_eq!(code_iso(Some(&super::nom("US"))), Some("US"));
        assert_eq!(super::nom("JP"), "JP");
    }
}
