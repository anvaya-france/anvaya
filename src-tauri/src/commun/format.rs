//! Formats des nombres, montants et dates selon la langue (docs/i18n.md), comme `Intl` côté
//! écran : un document sort dans la langue du client, un message d'écran dans celle de
//! l'interface. Le français reste celui d'avant, à l'octet près (tests en bas).

use crate::i18n::Langue;

/// Conventions d'écriture d'une langue.
struct Conventions {
    decimale: char,
    milliers: char,
    /// Nombre de chiffres de la partie entière à partir duquel on groupe les milliers
    /// (français : 4 pour un montant ; espagnol : 5, « 1234,56 € » mais « 12.345,67 € »).
    groupes_des: usize,
    /// Symbole € avant le montant (« €1,234.56 ») ou après (« 1 234,56 € »).
    euro_avant: bool,
    /// Espace avant « % » (« 5,5 % ») ou rien (« 5.5% »).
    espace_pourcent: bool,
}

fn conventions(langue: Langue) -> Conventions {
    match langue {
        Langue::EnGb => Conventions { decimale: '.', milliers: ',', groupes_des: 4, euro_avant: true, espace_pourcent: false },
        Langue::EsEs => Conventions { decimale: ',', milliers: '.', groupes_des: 5, euro_avant: false, espace_pourcent: true },
        Langue::Fr | Langue::Pseudo => Conventions { decimale: ',', milliers: '\u{202f}', groupes_des: 4, euro_avant: false, espace_pourcent: true },
    }
}

/// Groupe les chiffres d'une partie entière (« 1234567 » → « 1 234 567 »).
fn grouper(entiers: &str, c: &Conventions) -> String {
    if entiers.len() < c.groupes_des {
        return entiers.to_string();
    }
    let mut groupes = String::new();
    for (i, chiffre) in entiers.chars().enumerate() {
        if i > 0 && (entiers.len() - i) % 3 == 0 {
            groupes.push(c.milliers);
        }
        groupes.push(chiffre);
    }
    groupes
}

/// Entier en unités (centimes, millièmes…) → partie entière groupée et décimales (sans le signe).
fn decomposer(valeur: i64, unite: u64, c: &Conventions) -> (String, u64) {
    let absolu = valeur.unsigned_abs();
    (grouper(&(absolu / unite).to_string(), c), absolu % unite)
}

/// Place le symbole € selon la langue ; `espace` sépare le montant du symbole quand il le suit.
fn avec_euro(signe: &str, nombre: &str, c: &Conventions, espace: &str) -> String {
    if c.euro_avant {
        format!("{signe}€{nombre}")
    } else {
        format!("{signe}{nombre}{espace}€")
    }
}

/// Centimes → montant : « 1 234,56 € », « €1,234.56 », « 1234,56 € ». L'espace avant le
/// symbole est ordinaire (messages, e-mails) ; voir `euros_imprime` pour les PDF.
pub fn euros(langue: Langue, centimes: i64) -> String {
    let c = conventions(langue);
    let signe = if centimes < 0 { "-" } else { "" };
    let (entiers, centimes) = decomposer(centimes, 100, &c);
    avec_euro(signe, &format!("{entiers}{}{centimes:02}", c.decimale), &c, " ")
}

/// Centimes → montant sans symbole (colonnes d'un état comptable) : « 1 234,56 », « 1,234.56 ».
pub fn montant_nu(langue: Langue, centimes: i64) -> String {
    let c = conventions(langue);
    let signe = if centimes < 0 { "-" } else { "" };
    let (entiers, centimes) = decomposer(centimes, 100, &c);
    format!("{signe}{entiers}{}{centimes:02}", c.decimale)
}

/// Nombre décimal (réponses et cotes du configurateur) : « 1200 », « 12 500 », « 2,5 » ;
/// « 1,200 », « 12,500 », « 2.5 » ; « 1200 », « 12.500 », « 2,5 ». En français, les milliers
/// se groupent à partir de 10 000 (une cote de 1200 mm reste « 1200 »).
pub fn nombre(langue: Langue, d: rust_decimal::Decimal) -> String {
    let c = conventions(langue);
    let d = d.normalize();
    let texte = d.abs().to_string();
    let (entier, decimales) = texte.split_once('.').unwrap_or((&texte, ""));
    let groupes_des = if matches!(langue, Langue::Fr | Langue::Pseudo) { 5 } else { c.groupes_des };
    let entier = grouper(entier, &Conventions { groupes_des, ..c });
    let signe = if d.is_sign_negative() && !d.is_zero() { "-" } else { "" };
    if decimales.is_empty() {
        format!("{signe}{entier}")
    } else {
        format!("{signe}{entier}{}{decimales}", c.decimale)
    }
}

/// Montant pour un PDF : espace insécable avant le symbole € (pour qu'il ne passe pas seul à la ligne).
pub fn euros_imprime(langue: Langue, centimes: i64) -> String {
    let c = conventions(langue);
    let signe = if centimes < 0 { "-" } else { "" };
    let (entiers, centimes) = decomposer(centimes, 100, &c);
    avec_euro(signe, &format!("{entiers}{}{centimes:02}", c.decimale), &c, "\u{a0}")
}

/// Prix unitaire (1/10 000 €) pour un PDF : deux décimales au moins, quatre au plus.
pub fn prix_imprime(langue: Langue, prix: i64) -> String {
    let c = conventions(langue);
    let signe = if prix < 0 { "-" } else { "" };
    let (entiers, reste) = decomposer(prix, 10_000, &c);
    let decimales = format!("{reste:04}");
    let decimales = decimales.trim_end_matches('0');
    let decimales = if decimales.len() < 2 { format!("{decimales:0<2}") } else { decimales.to_string() };
    avec_euro(signe, &format!("{entiers}{}{decimales}", c.decimale), &c, "\u{a0}")
}

/// Pourcentage en centièmes → « 5,5 % », « 5.5% » ; « 20 % » sans décimale nulle.
pub fn pourcent(langue: Langue, centiemes: i64) -> String {
    let c = conventions(langue);
    let signe = if centiemes < 0 { "-" } else { "" };
    let absolu = centiemes.unsigned_abs();
    let (entier, reste) = (absolu / 100, absolu % 100);
    let nombre = if reste == 0 {
        entier.to_string()
    } else {
        format!("{entier}{}{}", c.decimale, format!("{reste:02}").trim_end_matches('0'))
    };
    format!("{signe}{nombre}{}%", if c.espace_pourcent { " " } else { "" })
}

/// Quantité en millièmes → « 2,5 », « 2.5 » (sans séparateur de milliers, comme à la saisie).
pub fn quantite(langue: Langue, q: i64) -> String {
    let c = conventions(langue);
    let signe = if q < 0 { "-" } else { "" };
    let (entier, reste) = (q.unsigned_abs() / 1000, q.unsigned_abs() % 1000);
    if reste == 0 {
        format!("{signe}{entier}")
    } else {
        format!("{signe}{entier}{}{}", c.decimale, format!("{reste:03}").trim_end_matches('0'))
    }
}

/// « 2026-12-31 » → « 31/12/2026 » dans les trois langues (texte inchangé s'il n'est pas une date ISO).
pub fn date(_langue: Langue, iso: &str) -> String {
    match (iso.get(0..4), iso.get(5..7), iso.get(8..10)) {
        (Some(a), Some(m), Some(j)) if iso.len() == 10 => format!("{j}/{m}/{a}"),
        _ => iso.to_string(),
    }
}

// i18n-ignorer : noms des mois, données de format (comme Intl), pas des textes à traduire
const MOIS_FR: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
// i18n-ignorer
const MOIS_EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
// i18n-ignorer
const MOIS_ES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];

fn nom_mois(langue: Langue, mois: usize) -> &'static str {
    match langue {
        Langue::EnGb => MOIS_EN[mois - 1],
        Langue::EsEs => MOIS_ES[mois - 1],
        Langue::Fr | Langue::Pseudo => MOIS_FR[mois - 1],
    }
}

/// « 2026-12-18 » → « 18 décembre 2026 », « 18 December 2026 », « 18 de diciembre de 2026 ».
pub fn date_longue(langue: Langue, iso: &str) -> String {
    let (Some(a), Some(m), Some(j)) = (iso.get(0..4), iso.get(5..7).and_then(|m| m.parse::<usize>().ok()), iso.get(8..10).and_then(|j| j.parse::<u32>().ok())) else {
        return iso.to_string();
    };
    if iso.len() != 10 || !(1..=12).contains(&m) {
        return iso.to_string();
    }
    match langue {
        Langue::EsEs => format!("{j} de {} de {a}", nom_mois(langue, m)),
        _ => format!("{j} {} {a}", nom_mois(langue, m)),
    }
}

/// « 2026-11 » → « novembre 2026 », « November 2026 », « noviembre de 2026 ».
pub fn mois(langue: Langue, aaaa_mm: &str) -> String {
    match (aaaa_mm.get(..4), aaaa_mm.get(5..7).and_then(|m| m.parse::<usize>().ok())) {
        (Some(a), Some(m)) if (1..=12).contains(&m) => match langue {
            Langue::EsEs => format!("{} de {a}", nom_mois(langue, m)),
            _ => format!("{} {a}", nom_mois(langue, m)),
        },
        _ => aaaa_mm.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn francais_identique_aux_anciennes_fonctions() {
        let fr = Langue::Fr;
        assert_eq!(euros(fr, 123_456), "1\u{202f}234,56 €");
        assert_eq!(euros(fr, -5), "-0,05 €");
        assert_eq!(euros(fr, 99_900), "999,00 €");
        assert_eq!(euros_imprime(fr, 364_000), "3\u{202f}640,00\u{a0}€");
        assert_eq!(prix_imprime(fr, 125_000), "12,50\u{a0}€");
        assert_eq!(prix_imprime(fr, 12_345_678), "1\u{202f}234,5678\u{a0}€");
        assert_eq!(pourcent(fr, 550), "5,5 %");
        assert_eq!(pourcent(fr, 2000), "20 %");
        assert_eq!(pourcent(fr, 825), "8,25 %");
        assert_eq!(quantite(fr, 2500), "2,5");
        assert_eq!(quantite(fr, 3000), "3");
        assert_eq!(date(fr, "2026-12-31"), "31/12/2026");
        assert_eq!(date(fr, "pas une date"), "pas une date");
        assert_eq!(date_longue(fr, "2026-12-01"), "1 décembre 2026");
        assert_eq!(mois(fr, "2026-08"), "août 2026");
        assert_eq!(montant_nu(fr, 123_456), "1\u{202f}234,56");
        assert_eq!(montant_nu(fr, -5), "-0,05");
        assert_eq!(montant_nu(fr, 0), "0,00");
        let n = |t: &str| nombre(fr, t.parse().unwrap());
        assert_eq!((n("1200"), n("12500"), n("2.50"), n("-1234567.5"), n("0")), ("1200".into(), "12\u{202f}500".into(), "2,5".into(), "-1\u{202f}234\u{202f}567,5".into(), "0".into()));
    }

    #[test]
    fn nombres_et_montants_nus() {
        let n = |l: Langue, t: &str| nombre(l, t.parse().unwrap());
        assert_eq!(n(Langue::EnGb, "1200"), "1,200");
        assert_eq!(n(Langue::EnGb, "-12500.25"), "-12,500.25");
        assert_eq!(n(Langue::EsEs, "1200"), "1200");
        assert_eq!(n(Langue::EsEs, "12500.5"), "12.500,5");
        assert_eq!(montant_nu(Langue::EnGb, 123_456), "1,234.56");
        assert_eq!(montant_nu(Langue::EsEs, 1_234_567), "12.345,67");
    }

    #[test]
    fn anglais() {
        let en = Langue::EnGb;
        assert_eq!(euros(en, 123_456), "€1,234.56");
        assert_eq!(euros(en, -5), "-€0.05");
        assert_eq!(euros_imprime(en, 99_900), "€999.00");
        assert_eq!(prix_imprime(en, 125_000), "€12.50");
        assert_eq!(pourcent(en, 550), "5.5%");
        assert_eq!(quantite(en, 2500), "2.5");
        assert_eq!(date(en, "2026-12-31"), "31/12/2026");
        assert_eq!(date_longue(en, "2026-12-18"), "18 December 2026");
        assert_eq!(mois(en, "2026-11"), "November 2026");
    }

    #[test]
    fn espagnol() {
        let es = Langue::EsEs;
        assert_eq!(euros(es, 123_456), "1234,56 €");
        assert_eq!(euros(es, 1_234_567), "12.345,67 €");
        assert_eq!(euros_imprime(es, 1_234_567), "12.345,67\u{a0}€");
        assert_eq!(pourcent(es, 2100), "21 %");
        assert_eq!(quantite(es, 2500), "2,5");
        assert_eq!(date_longue(es, "2026-12-18"), "18 de diciembre de 2026");
        assert_eq!(mois(es, "2026-11"), "noviembre de 2026");
    }
}
