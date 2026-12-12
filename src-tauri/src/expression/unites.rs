//! Passage entre les échelles de stockage (entiers) et les unités courantes des formules.
//!
//! | Valeur | Stockage | Formule |
//! |---|---|---|
//! | quantité, coefficient | millièmes (2500) | 2.5 |
//! | prix unitaire | 1/10 000 € (125000) | 12.5 (€) |
//! | pourcentage | centièmes de % (1000) | 10 (%) |
//! | mesure (dimension, propriété) | real | telle quelle |
//!
//! Le retour au stockage arrondit au plus proche, la moitié en s'éloignant de zéro ;
//! `None` si le nombre dépasse ce qu'un entier peut contenir.

use std::str::FromStr;

use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};

fn depuis(valeur: i64, decimales: u32) -> Decimal {
    Decimal::new(valeur, decimales)
}

fn vers(d: Decimal, decimales: u32) -> Option<i64> {
    let arrondi = d.round_dp_with_strategy(decimales, RoundingStrategy::MidpointAwayFromZero);
    arrondi.checked_mul(Decimal::from(10_i64.pow(decimales)))?.to_i64()
}

pub fn quantite(milliemes: i64) -> Decimal {
    depuis(milliemes, 3)
}
pub fn vers_quantite(d: Decimal) -> Option<i64> {
    vers(d, 3)
}

pub fn coefficient(milliemes: i64) -> Decimal {
    depuis(milliemes, 3)
}
pub fn vers_coefficient(d: Decimal) -> Option<i64> {
    vers(d, 3)
}

pub fn prix(dix_milliemes: i64) -> Decimal {
    depuis(dix_milliemes, 4)
}
pub fn vers_prix(d: Decimal) -> Option<i64> {
    vers(d, 4)
}

pub fn pourcentage(centiemes: i64) -> Decimal {
    depuis(centiemes, 2)
}
pub fn vers_pourcentage(d: Decimal) -> Option<i64> {
    vers(d, 2)
}

/// Mesure stockée en real (dimension d'une question, propriété) : sa plus courte écriture
/// décimale (0.1 reste 0.1).
pub fn mesure(valeur: f64) -> Decimal {
    Decimal::from_str(&valeur.to_string()).unwrap_or_default()
}
