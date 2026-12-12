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
    Err(crate::error::AppError::base("Aucun code libre : saisissez-en un."))
}
