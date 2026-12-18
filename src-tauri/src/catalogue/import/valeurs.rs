//! Valeurs lues dans un fichier de tarifs : nombres à la française (virgule, espaces
//! insécables, €), codes et EAN qu'Excel a pu enregistrer en nombres, dates, taux de TVA,
//! état FAB-DIS (STA). Toutes les fonctions sont pures.

use rust_decimal::prelude::*;
use rust_decimal::Decimal;

/// Une cellule lue (CSV : toujours du texte).
#[derive(Debug, Clone, PartialEq)]
pub enum Cellule {
    Vide,
    Texte(String),
    Nombre(f64),
    Booleen(bool),
}

impl Cellule {
    pub fn est_vide(&self) -> bool {
        match self {
            Cellule::Vide => true,
            Cellule::Texte(t) => t.trim().is_empty(),
            _ => false,
        }
    }

    /// Texte affiché (aperçu, codes, désignations).
    pub fn texte(&self) -> String {
        match self {
            Cellule::Vide => String::new(),
            Cellule::Texte(t) => t.trim().to_string(),
            Cellule::Nombre(n) => nombre_en_texte(*n),
            Cellule::Booleen(b) => if *b { "VRAI" } else { "FAUX" }.into(),
        }
    }
}

/// Un nombre Excel en texte : entier sans exposant ni « .0 », sinon sa plus courte écriture.
pub fn nombre_en_texte(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{n:.0}")
    } else {
        Decimal::from_f64_retain(n).map(|d| d.normalize().to_string()).unwrap_or_else(|| n.to_string())
    }
}

/// Nombre écrit à la française ou non : « 1 299,50 € », « 1.299,50 », « 1,299.50 », « 12,5 % ».
/// Avec la virgule et le point, le dernier est le séparateur décimal ; une virgule seule est
/// décimale si `virgule_decimale`, sinon un séparateur de milliers.
pub fn decimal(texte: &str, virgule_decimale: bool) -> Option<Decimal> {
    let nettoye: String = texte
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{202f}' | '€' | '%'))
        .collect();
    if nettoye.is_empty() {
        return None;
    }
    let normal = match (nettoye.rfind(','), nettoye.rfind('.')) {
        (Some(v), Some(p)) if v > p => nettoye.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => nettoye.replace(',', ""),
        (Some(_), None) if virgule_decimale => nettoye.replace(',', "."),
        (Some(_), None) => nettoye.replace(',', ""),
        _ => nettoye,
    };
    if normal.to_ascii_lowercase().contains('e') {
        return None;
    }
    Decimal::from_str(&normal).ok()
}

/// Nombre d'une cellule (texte ou nombre Excel).
pub fn decimal_cellule(c: &Cellule, virgule_decimale: bool) -> Option<Decimal> {
    match c {
        Cellule::Nombre(n) => Decimal::from_f64_retain(*n).map(|d| d.round_dp(6)),
        Cellule::Texte(t) => decimal(t, virgule_decimale),
        _ => None,
    }
}

/// Entier aux `decimales` décimales (prix ×10⁴, quantité ×10³…), arrondi au plus proche
/// (demi loin de zéro) ; vide si trop grand.
pub fn en_unites(d: Decimal, decimales: u32) -> Option<i64> {
    // Multiplication protégée : une cellule de 28 chiffres plantait l'import (audit).
    d.checked_mul(Decimal::from(10_i64.pow(decimales)))?.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero).to_i64()
}

/// L'écriture scientifique d'Excel (« 3,16514E+12 ») : un code ou un EAN perdu.
pub fn ecriture_scientifique(texte: &str) -> bool {
    let t = texte.trim().to_ascii_uppercase();
    let Some(e) = t.find('E') else { return false };
    let (mantisse, exposant) = (&t[..e], &t[e + 1..]);
    !mantisse.is_empty()
        && mantisse.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.')
        && mantisse.chars().any(|c| c.is_ascii_digit())
        && exposant.trim_start_matches(['+', '-']).chars().all(|c| c.is_ascii_digit())
        && !exposant.trim_start_matches(['+', '-']).is_empty()
}

/// Code (référence) d'une cellule : texte tel quel (zéros de tête gardés), nombre Excel sans
/// exposant ; vide si la cellule est vide ; erreur pour une écriture scientifique.
pub fn code(c: &Cellule) -> Result<Option<String>, String> {
    let t = c.texte();
    if t.is_empty() {
        return Ok(None);
    }
    if matches!(c, Cellule::Texte(_)) && ecriture_scientifique(&t) {
        return Err(crate::tr!("« {valeur} » : la référence a été enregistrée par Excel sans format Texte (écriture scientifique).", valeur = t));
    }
    Ok(Some(t))
}

/// EAN (GTIN) : chiffres ; un nombre Excel est complété à 13 chiffres. Vide et un
/// avertissement si illisible.
pub fn ean(c: &Cellule) -> Result<Option<String>, String> {
    let t = c.texte();
    if t.is_empty() {
        return Ok(None);
    }
    if matches!(c, Cellule::Texte(_)) && ecriture_scientifique(&t) {
        return Err(crate::tr!("EAN « {valeur} » ignoré : enregistré par Excel sans format Texte (écriture scientifique).", valeur = t));
    }
    let chiffres: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    if !chiffres.chars().all(|c| c.is_ascii_digit()) || !(8..=14).contains(&chiffres.len()) {
        return Err(crate::tr!("EAN « {valeur} » ignoré : 8 à 14 chiffres attendus.", valeur = t));
    }
    Ok(Some(if matches!(c, Cellule::Nombre(_)) && chiffres.len() < 13 { format!("{chiffres:0>13}") } else { chiffres }))
}

/// Date AAAA-MM-JJ depuis un numéro de série Excel.
pub fn date_serie(n: f64, base_1904: bool) -> Option<String> {
    if !(1.0..=2_958_465.0).contains(&n) {
        return None;
    }
    let jours = n.floor() as i64;
    let origine = if base_1904 {
        chrono::NaiveDate::from_ymd_opt(1904, 1, 1)?
    } else {
        // Excel compte un 29 février 1900 qui n'a pas existé.
        chrono::NaiveDate::from_ymd_opt(1899, 12, if jours >= 60 { 30 } else { 31 })?
    };
    origine.checked_add_signed(chrono::Duration::days(jours)).map(|d| d.format("%Y-%m-%d").to_string())
}

/// Date d'une cellule : AAAA-MM-JJ, JJ/MM/AAAA, JJ/MM/AA, AAAAMMJJ ou numéro de série Excel
/// (une cellule date d'Excel arrive déjà en AAAA-MM-JJ).
pub fn date(c: &Cellule) -> Option<String> {
    let t = match c {
        Cellule::Nombre(n) if *n >= 10_000_000.0 => nombre_en_texte(*n),
        Cellule::Nombre(n) => return date_serie(*n, false),
        _ => c.texte(),
    };
    let t = t.trim();
    let formats = ["%Y-%m-%d", "%d/%m/%Y", "%d/%m/%y", "%Y%m%d", "%d.%m.%Y", "%d-%m-%Y"];
    let partie = t.split(['T', ' ']).next().unwrap_or(t);
    formats
        .iter()
        .find_map(|f| chrono::NaiveDate::parse_from_str(partie, f).ok().filter(|d| (1990..=2100).contains(&chrono::Datelike::year(d))))
        .map(|d| d.format("%Y-%m-%d").to_string())
}

/// Taux de TVA en centièmes de % : « 20 », « 20,0 », « 0,2 » (fraction), « 5,5 % ».
pub fn taux_tva(c: &Cellule, virgule_decimale: bool) -> Option<i64> {
    let d = decimal_cellule(c, virgule_decimale)?;
    let d = if d > Decimal::ZERO && d < Decimal::ONE { d * Decimal::from(100) } else { d };
    (d >= Decimal::ZERO && d <= Decimal::from(100)).then(|| en_unites(d, 2)).flatten()
}

/// État d'un article dans le fichier (STA de FAB-DIS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatArticle {
    #[default]
    Actif,
    FinDeVie,
    Arrete,
}

impl EtatArticle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Actif => "actif",
            Self::FinDeVie => "fin_de_vie",
            Self::Arrete => "arrete",
        }
    }
}

/// A (ou vide) : actif ; F : fin de vie ; S : arrêté (supprimé). Autre : actif.
pub fn etat(c: &Cellule) -> EtatArticle {
    match c.texte().trim().to_ascii_uppercase().as_str() {
        "F" | "FIN DE VIE" => EtatArticle::FinDeVie, // i18n-ignorer : donnée
        "S" | "ARRETE" | "ARRÊTÉ" | "SUPPRIME" | "SUPPRIMÉ" => EtatArticle::Arrete, // i18n-ignorer : donnée
        _ => EtatArticle::Actif,
    }
}

/// Texte de recherche : minuscules, sans accents, espaces simples.
pub fn recherche(morceaux: &[&str]) -> String {
    let joint = morceaux.iter().filter(|m| !m.trim().is_empty()).copied().collect::<Vec<_>>().join(" ");
    crate::commun::pays::sans_accents(&joint).to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    #[test]
    fn nombres_a_la_francaise() {
        assert_eq!(decimal("1 299,50 €", true), Some(d("1299.50")));
        assert_eq!(decimal("1\u{a0}299,50", true), Some(d("1299.50")));
        assert_eq!(decimal("1\u{202f}299,5", true), Some(d("1299.5")));
        assert_eq!(decimal("1.299,50", true), Some(d("1299.50")));
        assert_eq!(decimal("1,299.50", false), Some(d("1299.50")));
        assert_eq!(decimal("12,5 %", true), Some(d("12.5")));
        assert_eq!(decimal("12,5", false), Some(d("125")), "virgule de milliers");
        assert_eq!(decimal("-3,2", true), Some(d("-3.2")));
        assert_eq!(decimal("12.5", true), Some(d("12.5")));
        assert_eq!((decimal("", true), decimal("12,3x", true), decimal("3,1E+12", true)), (None, None, None));
        assert_eq!(decimal_cellule(&Cellule::Nombre(0.1 + 0.2), true), Some(d("0.3")));
        assert_eq!(en_unites(d("185.00005"), 4), Some(1_850_001));
        assert_eq!(en_unites(d("1.5"), 3), Some(1500));
    }

    #[test]
    fn codes_ean_et_ecriture_scientifique() {
        assert_eq!(code(&Cellule::Texte(" 00123 ".into())), Ok(Some("00123".into())));
        assert_eq!(code(&Cellule::Nombre(3165140123456.0)), Ok(Some("3165140123456".into())));
        assert_eq!(code(&Cellule::Nombre(12.5)), Ok(Some("12.5".into())));
        assert!(code(&Cellule::Texte("3,16514E+12".into())).is_err());
        assert_eq!(code(&Cellule::Texte("E12".into())), Ok(Some("E12".into())), "pas une écriture scientifique");
        assert_eq!(code(&Cellule::Vide), Ok(None));
        assert_eq!(ean(&Cellule::Nombre(316514012345.0)), Ok(Some("0316514012345".into())));
        assert_eq!(ean(&Cellule::Texte("03165140123456".into())), Ok(Some("03165140123456".into())));
        assert!(ean(&Cellule::Texte("3,16514E+12".into())).is_err());
        assert!(ean(&Cellule::Texte("ABC".into())).is_err());
    }

    #[test]
    fn dates_taux_et_etats() {
        assert_eq!(date(&Cellule::Texte("2026-01-15".into())).as_deref(), Some("2026-01-15"));
        assert_eq!(date(&Cellule::Texte("15/01/2026".into())).as_deref(), Some("2026-01-15"));
        assert_eq!(date(&Cellule::Texte("15/01/26".into())).as_deref(), Some("2026-01-15"));
        assert_eq!(date(&Cellule::Texte("20260115".into())).as_deref(), Some("2026-01-15"));
        assert_eq!(date(&Cellule::Nombre(46037.0)).as_deref(), Some("2026-01-15"));
        assert_eq!(date_serie(44575.0, true).as_deref(), Some("2026-01-15"), "base 1904");
        assert_eq!(date(&Cellule::Texte("demain".into())), None);
        assert_eq!(taux_tva(&Cellule::Texte("20".into()), true), Some(2000));
        assert_eq!(taux_tva(&Cellule::Texte("20,0".into()), true), Some(2000));
        assert_eq!(taux_tva(&Cellule::Nombre(0.2), true), Some(2000));
        assert_eq!(taux_tva(&Cellule::Texte("5,5 %".into()), true), Some(550));
        assert_eq!(taux_tva(&Cellule::Texte("120".into()), true), None);
        assert_eq!(etat(&Cellule::Texte("S".into())), EtatArticle::Arrete);
        assert_eq!(etat(&Cellule::Texte("f".into())), EtatArticle::FinDeVie);
        assert_eq!(etat(&Cellule::Vide), EtatArticle::Actif);
        assert_eq!(recherche(&["CHE-27", "Chêne  sec", "", "Œuvre"]), "che-27 chene sec oeuvre");
    }
}
