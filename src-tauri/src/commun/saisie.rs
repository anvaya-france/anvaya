//! Nettoyage des saisies, commun à tous les formulaires.

use super::identifiants::compacter;

/// Retire les espaces autour ; une chaîne vide devient `None`.
pub fn texte(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Retire tous les espaces et met en majuscules (SIRET, n° de TVA, IBAN…) ; vide → `None`.
pub fn compact(v: Option<String>) -> Option<String> {
    v.map(|s| compacter(&s)).filter(|s| !s.is_empty())
}

/// Email nettoyé et mis en minuscules.
pub fn email(v: Option<String>) -> Option<String> {
    texte(v).map(|e| e.to_lowercase())
}

/// Un nombre tapé, ramené au point décimal pour `parse()` ; les espaces restent à la charge de
/// l'appelant. Mêmes règles que `versPointDecimal()` (src/app/core/i18n/nombres.ts) :
/// - avec « , » et « . » à la fois, le dernier des deux est la marque décimale et l'autre sépare
///   des milliers en groupes de trois chiffres (« 1.234,5 », « 1,234.5 ») ;
/// - en anglais, « 1,234 » ou « 12,345,678 » sont des milliers ;
/// - sinon la première virgule est la marque décimale (« 12,5 »).
pub fn point_decimal(texte: &str) -> String {
    point_decimal_dans(texte, crate::i18n::langue_interface())
}

/// `point_decimal` pour une langue donnée (les tests ne touchent pas à la langue de l'interface).
fn point_decimal_dans(texte: &str, langue: crate::i18n::Langue) -> String {
    let virgule = texte.rfind(',');
    let point = texte.rfind('.');
    match (virgule, point) {
        (Some(v), Some(p)) => {
            let (milliers, marque, position) = if v > p { ('.', ',', v) } else { (',', '.', p) };
            if !groupes_de_milliers(texte[..position].trim(), milliers) || texte.find(marque) != Some(position) {
                return texte.replacen(',', ".", 1);
            }
            texte.replace(milliers, "").replacen(',', ".", 1)
        }
        (Some(_), None) if langue == crate::i18n::Langue::EnGb && groupes_de_milliers(texte.trim(), ',') => {
            texte.replace(',', "")
        }
        _ => texte.replacen(',', ".", 1),
    }
}

/// « 1.234 », « 12,345,678 » : un premier groupe de 1 à 3 chiffres (pas de 0 en tête), puis des
/// groupes de 3, séparés par `separateur`.
fn groupes_de_milliers(texte: &str, separateur: char) -> bool {
    let t = texte.strip_prefix(['-', '+', '−']).unwrap_or(texte);
    let mut groupes = t.split(separateur);
    let premier = groupes.next().unwrap_or_default();
    let reste: Vec<&str> = groupes.collect();
    let chiffres = |g: &str| g.bytes().all(|b| b.is_ascii_digit());
    !reste.is_empty()
        && (1..=3).contains(&premier.len())
        && chiffres(premier)
        && !premier.starts_with('0')
        && reste.iter().all(|g| g.len() == 3 && chiffres(g))
}

/// Oui ou non écrit en toutes lettres, dans les trois langues de l'interface, sans accent ni
/// casse : oui / vrai / true / yes / sí / si / verdadero, et non / faux / false / no / falso.
/// Les chiffres 1 et 0 ne sont pas lus ici (voir `oui_non`) : une valeur d'essai « 1 » reste un
/// nombre.
pub fn mot_oui_non(texte: &str) -> Option<bool> {
    match super::pays::sans_accents(texte).as_str() {
        "oui" | "vrai" | "true" | "yes" | "si" | "verdadero" => Some(true), // i18n-ignorer : code
        "non" | "faux" | "false" | "no" | "falso" => Some(false),            // i18n-ignorer : code
        _ => None,
    }
}

/// Oui ou non saisi : un mot de `mot_oui_non`, ou 1 / 0. Seule lecture des booléens tapés
/// (propriétés d'articles, réponses et valeurs par défaut du configurateur, conditions de prix).
pub fn oui_non(texte: &str) -> Option<bool> {
    match texte.trim() {
        "1" => Some(true),
        "0" => Some(false),
        t => mot_oui_non(t),
    }
}

/// Le pays désigne-t-il la France (vide = France) ?
pub fn est_france(pays: Option<&str>) -> bool {
    pays.is_none_or(|p| p.trim().eq_ignore_ascii_case("france"))
}

/// Code postal français : 5 chiffres.
pub fn code_postal_valide(cp: &str) -> bool {
    cp.len() == 5 && cp.bytes().all(|b| b.is_ascii_digit())
}

/// Implémente `ToSql` / `FromSql` pour une énumération stockée en texte
/// (le type doit fournir `as_str()` et `parse(&str) -> Option<Self>`).
macro_rules! texte_sql {
    ($t:ty) => {
        impl rusqlite::types::ToSql for $t {
            fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
                Ok(rusqlite::types::ToSqlOutput::from(self.as_str()))
            }
        }
        impl rusqlite::types::FromSql for $t {
            fn column_result(v: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
                Self::parse(v.as_str()?).ok_or(rusqlite::types::FromSqlError::InvalidType)
            }
        }
    };
}
pub(crate) use texte_sql;

/// Code lisible construit à partir d'un nom : « Main d'œuvre » → MAIN_D_OEUVRE (majuscules
/// sans accents, autres caractères remplacés par _, `max` caractères au plus), suivi de _2,
/// _3… tant que `pris` le dit déjà utilisé ; `defaut` quand le nom ne donne rien.
pub fn code_depuis_nom(nom: &str, max: usize, defaut: &str, mut pris: impl FnMut(&str) -> crate::error::Resultat<bool>) -> crate::error::Resultat<String> {
    let mut base = String::new();
    for c in crate::commun::pays::sans_accents(nom).chars() {
        if c.is_ascii_alphanumeric() {
            base.push(c.to_ascii_uppercase());
        } else if !base.is_empty() && !base.ends_with('_') {
            base.push('_');
        }
    }
    let mut base = base.trim_end_matches('_').chars().take(max).collect::<String>().trim_end_matches('_').to_string();
    if base.is_empty() {
        base = defaut.into();
    }
    for n in 1..10_000 {
        let code = if n == 1 {
            base.clone()
        } else {
            let suffixe = format!("_{n}");
            let debut: String = base.chars().take(max.saturating_sub(suffixe.len())).collect();
            format!("{}{suffixe}", debut.trim_end_matches('_'))
        };
        if !pris(&code)? {
            return Ok(code);
        }
    }
    Err(crate::error::AppError::base(crate::tr!("Aucun code libre : saisissez-en un.")))
}

#[cfg(test)]
mod tests_point_decimal {
    use super::point_decimal_dans;
    use crate::i18n::Langue;

    #[test]
    fn francais_et_espagnol_comme_avant() {
        for langue in [Langue::Fr, Langue::EsEs] {
            assert_eq!(point_decimal_dans("12,5", langue), "12.5");
            assert_eq!(point_decimal_dans("12.5", langue), "12.5");
            assert_eq!(point_decimal_dans("1.234,56", langue), "1234.56");
            assert_eq!(point_decimal_dans("1,234", langue), "1.234");
            assert_eq!(point_decimal_dans("1.5,3", langue), "1.5.3"); // pas un nombre : reste invalide
        }
    }

    #[test]
    fn anglais_avec_milliers() {
        let en = Langue::EnGb;
        assert_eq!(point_decimal_dans("1,234", en), "1234");
        assert_eq!(point_decimal_dans("-12,345,678", en), "-12345678");
        assert_eq!(point_decimal_dans("1,234.56", en), "1234.56");
        assert_eq!(point_decimal_dans("12,5", en), "12.5");
        assert_eq!(point_decimal_dans("0,500", en), "0.500");
    }
}

#[cfg(test)]
mod tests_oui_non {
    use super::{mot_oui_non, oui_non};

    #[test]
    fn francais() {
        for oui in ["oui", "OUI", " Oui ", "vrai", "Vrai", "1"] {
            assert_eq!(oui_non(oui), Some(true), "{oui}");
        }
        for non in ["non", "NON", "faux", "Faux", "0"] {
            assert_eq!(oui_non(non), Some(false), "{non}");
        }
    }

    #[test]
    fn anglais() {
        for oui in ["yes", "Yes", "YES", "true", "TRUE"] {
            assert_eq!(oui_non(oui), Some(true), "{oui}");
        }
        for non in ["no", "No", "false", "False"] {
            assert_eq!(oui_non(non), Some(false), "{non}");
        }
    }

    #[test]
    fn espagnol() {
        for oui in ["sí", "Sí", "SÍ", "si", "SI", "verdadero", "Verdadero"] {
            assert_eq!(oui_non(oui), Some(true), "{oui}");
        }
        for non in ["no", "NO", "falso", "Falso"] {
            assert_eq!(oui_non(non), Some(false), "{non}");
        }
    }

    #[test]
    fn le_reste_n_est_ni_oui_ni_non() {
        for autre in ["", "  ", "2", "-1", "1,0", "peut-être", "maybe", "quizás", "ouii", "o", "n"] {
            assert_eq!(oui_non(autre), None, "{autre}");
        }
        // Les chiffres ne sont lus que par `oui_non`.
        assert_eq!(mot_oui_non("1"), None);
        assert_eq!(mot_oui_non("0"), None);
        assert_eq!(mot_oui_non("Sí"), Some(true));
    }
}
