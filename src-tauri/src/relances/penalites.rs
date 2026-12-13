//! Pénalités de retard (art. L441-10 du Code de commerce) : intérêts au taux annuel choisi sur
//! le reste dû, jour par jour, du lendemain de l'échéance au jour de la relance. Le reste baisse
//! à la date de chaque paiement. Cas partagés : fixtures/relances/penalites.json.

use chrono::NaiveDate;

/// Indemnité forfaitaire pour frais de recouvrement, par facture (art. D441-5), en centimes.
pub const INDEMNITE_FORFAITAIRE: i64 = 4_000;

fn date(texte: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(texte, "%Y-%m-%d").ok()
}

/// Intérêts de retard en centimes : Σ (reste dû × jours) × taux / (10 000 × 365), arrondi au
/// centime le plus proche (un demi-centime au supérieur). `debut` : date d'échéance retenue ;
/// `fin` : jour de la relance ; `paiements` : (date, montant) des sommes reçues ou imputées ;
/// `taux` : taux annuel en centièmes de pourcent.
pub fn interets(montant: i64, debut: &str, fin: &str, paiements: &[(String, i64)], taux: i64) -> i64 {
    let (Some(debut), Some(fin)) = (date(debut), date(fin)) else { return 0 };
    if fin <= debut || taux <= 0 {
        return 0;
    }
    let mut datees: Vec<(NaiveDate, i64)> = paiements.iter().filter_map(|(d, m)| date(d).map(|d| (d, *m))).collect();
    datees.sort();
    let mut reste = montant - datees.iter().filter(|(d, _)| *d <= debut).map(|(_, m)| m).sum::<i64>();
    let mut curseur = debut;
    let mut cumul: i128 = 0;
    for (d, m) in datees.into_iter().filter(|(d, _)| *d > debut && *d < fin) {
        cumul += reste.max(0) as i128 * (d - curseur).num_days() as i128;
        reste -= m;
        curseur = d;
    }
    cumul += reste.max(0) as i128 * (fin - curseur).num_days() as i128;
    let numerateur = cumul * taux as i128;
    let diviseur: i128 = 10_000 * 365;
    ((numerateur + diviseur / 2) / diviseur) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cas_partages() {
        let chemin = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/relances/penalites.json");
        let cas: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(chemin).unwrap()).unwrap();
        assert!(!cas.is_empty());
        for c in &cas {
            let paiements: Vec<(String, i64)> = c["paiements"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (p["date"].as_str().unwrap().to_string(), p["montant"].as_i64().unwrap()))
                .collect();
            let obtenu = interets(
                c["montant"].as_i64().unwrap(),
                c["debut"].as_str().unwrap(),
                c["fin"].as_str().unwrap(),
                &paiements,
                c["taux"].as_i64().unwrap(),
            );
            assert_eq!(obtenu, c["attendu"].as_i64().unwrap(), "{}", c["description"]);
        }
    }
}
