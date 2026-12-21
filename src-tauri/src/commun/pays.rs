//! Pays des clients, des fournisseurs et des adresses (docs/tiers.md).
//!
//! Un pays s'enregistre par son code ISO 3166-1 alpha-2 (« FR », « RO »). Les noms viennent des
//! données Unicode CLDR, en français, en anglais et en espagnol (`pays_noms.rs`, généré par
//! scripts/generer-pays.mjs). Les adresses enregistrées avant les codes, et celles figées sur
//! les documents, portent un nom en toutes lettres : `code_iso` les reconnaît aussi.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::pays_noms::NOMS;
use crate::i18n::Langue;

/// Noms usuels absents des données CLDR (sans accents, minuscules) et leur code.
/// Ce sont des clés de recherche, pas des textes affichés.
const SYNONYMES: &[(&str, &str)] = &[
    ("france metropolitaine", "FR"), ("metropolitan france", "FR"), ("francia metropolitana", "FR"), // i18n-ignorer : clés de recherche
    ("angleterre", "GB"), ("grande bretagne", "GB"), ("england", "GB"), ("scotland", "GB"), ("wales", "GB"), // i18n-ignorer : clés de recherche
    ("great britain", "GB"), ("northern ireland", "GB"), ("the united kingdom", "GB"), ("uk", "GB"), // i18n-ignorer : clés de recherche
    ("gran bretana", "GB"), ("inglaterra", "GB"), ("ecosse", "GB"), ("pays de galles", "GB"), // i18n-ignorer : clés de recherche
    ("holland", "NL"), ("holanda", "NL"), ("hollande", "NL"), ("the netherlands", "NL"), // i18n-ignorer : clés de recherche
    ("the united states", "US"), ("united states of america", "US"), ("usa", "US"), ("etats unis d amerique", "US"), // i18n-ignorer : clés de recherche
    ("estados unidos de america", "US"), ("eeuu", "US"), ("ee uu", "US"), ("ee.uu.", "US"), ("ee. uu.", "US"), // i18n-ignorer : clés de recherche
    ("republique tcheque", "CZ"), ("czech republic", "CZ"), ("republica checa", "CZ"), // i18n-ignorer : clés de recherche
    ("turquie", "TR"), ("turkey", "TR"), ("turquia", "TR"), // i18n-ignorer : clés de recherche
    ("hellas", "GR"), ("deutschland", "DE"), ("espana", "ES"), ("italia", "IT"), ("romania", "RO"), // i18n-ignorer : clés de recherche
    ("schweiz", "CH"), ("suisse", "CH"), ("osterreich", "AT"), ("polska", "PL"), ("nederland", "NL"), // i18n-ignorer : clés de recherche
    ("belgie", "BE"), ("magyarorszag", "HU"), ("hrvatska", "HR"), ("slovensko", "SK"), ("slovenija", "SI"), // i18n-ignorer : clés de recherche
];

/// Codes qui ne sont pas ceux d'ISO 3166 mais s'emploient (préfixe grec des numéros de TVA).
const CODES_SYNONYMES: &[(&str, &str)] = &[("UK", "GB"), ("EL", "GR")];

/// Texte en minuscules, sans accents (é → e, œ → oe, å → a…).
pub(crate) fn sans_accents(texte: &str) -> String {
    texte
        .trim()
        .to_lowercase()
        .replace('œ', "oe")
        .replace('æ', "ae")
        .replace('ß', "ss")
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' | 'ì' => 'i',
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' | 'ø' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            'ý' | 'ÿ' => 'y',
            c => c,
        })
        .collect()
}

/// Clé de recherche d'un nom : sans accents ni casse, apostrophes et tirets lus comme des espaces.
fn cle(texte: &str) -> String {
    sans_accents(texte)
        .chars()
        .map(|c| if matches!(c, '-' | '\'' | '’' | ',') { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn index() -> &'static HashMap<String, &'static str> {
    static INDEX: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut index = HashMap::new();
        for (cle_synonyme, code) in SYNONYMES {
            index.insert(cle(cle_synonyme), *code);
        }
        for (code, fr, en, es) in NOMS {
            for nom in [fr, en, es] {
                index.entry(cle(nom)).or_insert(*code);
            }
        }
        index
    })
}

/// Le code est-il l'un des pays proposés ?
pub fn connu(code: &str) -> bool {
    NOMS.iter().any(|(c, ..)| *c == code)
}

/// Code ISO d'un pays saisi (code ou nom en français, anglais ou espagnol) ; vide : la France.
/// `None` si le pays n'est pas reconnu.
pub fn code_iso(pays: Option<&str>) -> Option<&'static str> {
    let texte = pays.map(str::trim).unwrap_or_default();
    if texte.is_empty() {
        return Some("FR");
    }
    let majuscules = texte.to_uppercase();
    if let Some((code, ..)) = NOMS.iter().find(|(c, ..)| *c == majuscules) {
        return Some(code);
    }
    if let Some((_, code)) = CODES_SYNONYMES.iter().find(|(c, _)| *c == majuscules) {
        return Some(code);
    }
    index().get(&cle(texte)).copied()
}

/// Nom d'un pays dans `langue`. Un texte qui n'est pas un code connu est rendu tel quel
/// (adresse enregistrée avant les codes) ; `code_iso` reconnaît ce nom en retour.
pub fn nom_dans(langue: Langue, code: &str) -> String {
    let code = code.trim();
    match NOMS.iter().find(|(c, ..)| c.eq_ignore_ascii_case(code)) {
        Some((_, fr, en, es)) => match langue {
            Langue::EnGb => en,
            Langue::EsEs => es,
            Langue::Fr | Langue::Pseudo => fr,
        }
        .to_string(),
        None => code.to_string(),
    }
}

/// Nom d'un pays dans la langue de l'interface.
pub fn nom(code: &str) -> String {
    nom_dans(crate::i18n::langue_interface(), code)
}

/// Le pays désigne-t-il la France (vide = France ; code ou nom) ?
pub fn est_france(pays: Option<&str>) -> bool {
    code_iso(pays) == Some("FR")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pays_reconnus() {
        assert_eq!(code_iso(None), Some("FR"));
        assert_eq!(code_iso(Some("  ")), Some("FR"));
        assert_eq!(code_iso(Some("FRANCE")), Some("FR"));
        assert_eq!(code_iso(Some("France métropolitaine")), Some("FR"));
        assert_eq!(code_iso(Some("États-Unis")), Some("US"));
        assert_eq!(code_iso(Some("be")), Some("BE"));
        assert_eq!(code_iso(Some("Pays-Bas")), Some("NL"));
        assert_eq!(code_iso(Some("pays bas")), Some("NL"));
        assert_eq!(code_iso(Some("Roumanie")), Some("RO"));
        assert_eq!(code_iso(Some("Japon")), Some("JP"));
        assert_eq!(code_iso(Some("Cote d'Ivoire")), Some("CI"));
        assert_eq!(code_iso(Some("EL")), Some("GR"));
        assert_eq!(code_iso(Some("Atlantide")), None);
        assert_eq!(nom("de"), "Allemagne");
        assert_eq!(code_iso(Some(&nom("US"))), Some("US"));
        assert_eq!(nom("Atlantide"), "Atlantide", "texte inconnu rendu tel quel");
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
        assert_eq!(code_iso(Some("Rumanía")), Some("RO"));
    }

    #[test]
    fn noms_dans_les_trois_langues() {
        assert_eq!(nom_dans(Langue::Fr, "RO"), "Roumanie");
        assert_eq!(nom_dans(Langue::EnGb, "ro"), "Romania");
        assert_eq!(nom_dans(Langue::EsEs, "RO"), "Rumanía");
        assert!(connu("RO") && !connu("GP") && !connu("AQ"), "outre-mer français et terres inhabitées absents");
    }

    #[test]
    fn france() {
        assert!(est_france(None) && est_france(Some("FR")) && est_france(Some("france")));
        assert!(!est_france(Some("RO")) && !est_france(Some("Atlantide")));
    }
}
