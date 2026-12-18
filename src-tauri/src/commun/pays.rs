//! Pays des adresses (saisis en texte) → code ISO 3166-1 alpha-2, pour la facture électronique.

/// Noms usuels en français, en anglais et en espagnol (sans accents, minuscules) et leur code.
/// Ce sont des clés de recherche, pas des textes affichés.
const PAYS: &[(&str, &str)] = &[
    // Français
    ("france", "FR"), ("france metropolitaine", "FR"), ("belgique", "BE"), ("suisse", "CH"), // i18n-ignorer : clés de recherche
    ("luxembourg", "LU"), ("monaco", "MC"), ("allemagne", "DE"), ("espagne", "ES"), ("italie", "IT"), // i18n-ignorer : clés de recherche
    ("pays-bas", "NL"), ("pays bas", "NL"), ("portugal", "PT"), ("autriche", "AT"), ("irlande", "IE"), // i18n-ignorer : clés de recherche
    ("royaume-uni", "GB"), ("royaume uni", "GB"), ("angleterre", "GB"), ("andorre", "AD"), // i18n-ignorer : clés de recherche
    ("etats-unis", "US"), ("etats unis", "US"), ("canada", "CA"), ("danemark", "DK"), ("suede", "SE"), // i18n-ignorer : clés de recherche
    ("norvege", "NO"), ("finlande", "FI"), ("pologne", "PL"), ("grece", "GR"), ("republique tcheque", "CZ"), // i18n-ignorer : clés de recherche
    ("tchequie", "CZ"), ("hongrie", "HU"), ("roumanie", "RO"), ("bulgarie", "BG"), ("croatie", "HR"), // i18n-ignorer : clés de recherche
    ("slovenie", "SI"), ("slovaquie", "SK"), ("estonie", "EE"), ("lettonie", "LV"), ("lituanie", "LT"), // i18n-ignorer : clés de recherche
    ("malte", "MT"), ("chypre", "CY"), ("maroc", "MA"), ("algerie", "DZ"), ("tunisie", "TN"), // i18n-ignorer : clés de recherche
    // Anglais
    ("metropolitan france", "FR"), ("belgium", "BE"), ("switzerland", "CH"), ("germany", "DE"), ("spain", "ES"), // i18n-ignorer : clés de recherche
    ("italy", "IT"), ("netherlands", "NL"), ("the netherlands", "NL"), ("holland", "NL"), ("austria", "AT"), // i18n-ignorer : clés de recherche
    ("ireland", "IE"), ("united kingdom", "GB"), ("the united kingdom", "GB"), ("great britain", "GB"), ("uk", "GB"), // i18n-ignorer : clés de recherche
    ("england", "GB"), ("scotland", "GB"), ("wales", "GB"), ("northern ireland", "GB"), ("andorra", "AD"), // i18n-ignorer : clés de recherche
    ("united states", "US"), ("the united states", "US"), ("united states of america", "US"), ("usa", "US"), // i18n-ignorer : clés de recherche
    ("denmark", "DK"), ("sweden", "SE"), ("norway", "NO"), ("finland", "FI"), ("poland", "PL"), ("greece", "GR"), // i18n-ignorer : clés de recherche
    ("czech republic", "CZ"), ("czechia", "CZ"), ("hungary", "HU"), ("romania", "RO"), ("bulgaria", "BG"), // i18n-ignorer : clés de recherche
    ("croatia", "HR"), ("slovenia", "SI"), ("slovakia", "SK"), ("estonia", "EE"), ("latvia", "LV"), // i18n-ignorer : clés de recherche
    ("lithuania", "LT"), ("malta", "MT"), ("cyprus", "CY"), ("morocco", "MA"), ("algeria", "DZ"), ("tunisia", "TN"), // i18n-ignorer : clés de recherche
    // Espagnol (les accents et la ñ sont retirés par `sans_accents`)
    ("francia", "FR"), ("francia metropolitana", "FR"), ("belgica", "BE"), ("suiza", "CH"), ("luxemburgo", "LU"), // i18n-ignorer : clés de recherche
    ("alemania", "DE"), ("espana", "ES"), ("italia", "IT"), ("paises bajos", "NL"), ("holanda", "NL"), // i18n-ignorer : clés de recherche
    ("austria", "AT"), ("irlanda", "IE"), ("reino unido", "GB"), ("gran bretana", "GB"), ("inglaterra", "GB"), // i18n-ignorer : clés de recherche
    ("estados unidos", "US"), ("estados unidos de america", "US"), ("eeuu", "US"), ("ee. uu.", "US"), ("ee.uu.", "US"), // i18n-ignorer : clés de recherche
    ("dinamarca", "DK"), ("suecia", "SE"), ("noruega", "NO"), ("finlandia", "FI"), ("polonia", "PL"), // i18n-ignorer : clés de recherche
    ("grecia", "GR"), ("republica checa", "CZ"), ("chequia", "CZ"), ("hungria", "HU"), ("rumania", "RO"), // i18n-ignorer : clés de recherche
    ("croacia", "HR"), ("eslovenia", "SI"), ("eslovaquia", "SK"), ("letonia", "LV"), ("lituania", "LT"), // i18n-ignorer : clés de recherche
    ("chipre", "CY"), ("marruecos", "MA"), ("argelia", "DZ"), ("tunez", "TN"), // i18n-ignorer : clés de recherche
];

/// Codes acceptés tels quels (saisis directement : « FR », « be »…).
const CODES: &[&str] = &[
    "FR", "BE", "CH", "LU", "MC", "DE", "ES", "IT", "NL", "PT", "AT", "IE", "GB", "AD", "US", "CA", "DK", "SE", "NO",
    "FI", "PL", "GR", "CZ", "HU", "RO", "BG", "HR", "SI", "SK", "EE", "LV", "LT", "MT", "CY", "MA", "DZ", "TN",
];

/// Nom d'un code ISO dans la langue de l'interface (adresse d'un fournisseur reçue par la
/// plateforme) ; le code lui-même s'il n'est pas connu. `code_iso` reconnaît ce nom en retour.
pub fn nom(code: &str) -> String {
    use crate::tr;
    let code = code.trim().to_uppercase();
    match code.as_str() {
        "FR" => tr!(sens = "pays"; "France"),
        "BE" => tr!(sens = "pays"; "Belgique"),
        "CH" => tr!(sens = "pays"; "Suisse"),
        "LU" => tr!(sens = "pays"; "Luxembourg"),
        "MC" => tr!(sens = "pays"; "Monaco"),
        "DE" => tr!(sens = "pays"; "Allemagne"),
        "ES" => tr!(sens = "pays"; "Espagne"),
        "IT" => tr!(sens = "pays"; "Italie"),
        "NL" => tr!(sens = "pays"; "Pays-Bas"),
        "PT" => tr!(sens = "pays"; "Portugal"),
        "AT" => tr!(sens = "pays"; "Autriche"),
        "IE" => tr!(sens = "pays"; "Irlande"),
        "GB" => tr!(sens = "pays"; "Royaume-Uni"),
        "AD" => tr!(sens = "pays"; "Andorre"),
        "US" => tr!(sens = "pays"; "États-Unis"),
        "CA" => tr!(sens = "pays"; "Canada"),
        "DK" => tr!(sens = "pays"; "Danemark"),
        "SE" => tr!(sens = "pays"; "Suède"),
        "NO" => tr!(sens = "pays"; "Norvège"),
        "FI" => tr!(sens = "pays"; "Finlande"),
        "PL" => tr!(sens = "pays"; "Pologne"),
        "GR" => tr!(sens = "pays"; "Grèce"),
        "CZ" => tr!(sens = "pays"; "Tchéquie"),
        "HU" => tr!(sens = "pays"; "Hongrie"),
        "RO" => tr!(sens = "pays"; "Roumanie"),
        "BG" => tr!(sens = "pays"; "Bulgarie"),
        "HR" => tr!(sens = "pays"; "Croatie"),
        "SI" => tr!(sens = "pays"; "Slovénie"),
        "SK" => tr!(sens = "pays"; "Slovaquie"),
        "EE" => tr!(sens = "pays"; "Estonie"),
        "LV" => tr!(sens = "pays"; "Lettonie"),
        "LT" => tr!(sens = "pays"; "Lituanie"),
        "MT" => tr!(sens = "pays"; "Malte"),
        "CY" => tr!(sens = "pays"; "Chypre"),
        "MA" => tr!(sens = "pays"; "Maroc"),
        "DZ" => tr!(sens = "pays"; "Algérie"),
        "TN" => tr!(sens = "pays"; "Tunisie"),
        _ => code,
    }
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
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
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

    #[test]
    fn pays_en_anglais_et_en_espagnol() {
        assert_eq!(code_iso(Some("Spain")), Some("ES"));
        assert_eq!(code_iso(Some("España")), Some("ES"));
        assert_eq!(code_iso(Some("Germany")), Some("DE"));
        assert_eq!(code_iso(Some("Alemania")), Some("DE"));
        assert_eq!(code_iso(Some("United Kingdom")), Some("GB"));
        assert_eq!(code_iso(Some("Reino Unido")), Some("GB"));
        assert_eq!(code_iso(Some("The Netherlands")), Some("NL"));
        assert_eq!(code_iso(Some("Países Bajos")), Some("NL"));
        assert_eq!(code_iso(Some("United States")), Some("US"));
        assert_eq!(code_iso(Some("EE. UU.")), Some("US"));
        assert_eq!(code_iso(Some("Bélgica")), Some("BE"));
        assert_eq!(code_iso(Some("Túnez")), Some("TN"));
        assert_eq!(code_iso(Some("Czech Republic")), Some("CZ"));
    }
}
