//! Relevé de compte CFONB 120 caractères : enregistrements 01 (ancien solde), 04 (opération),
//! 05 (complément de l'opération qui précède) et 07 (nouveau solde). Positions (à partir de 1) :
//! 3–7 banque, 12–16 guichet, 20 nombre de décimales, 22–32 compte, 35–40 date (JJMMAA),
//! 43–48 date de valeur, 49–79 libellé, 91–104 montant (dernier caractère signé : `{` et `A`–`I`
//! pour 0 à 9 au crédit, `}` et `J`–`R` au débit), 105–120 référence ; pour un 05, 46–48 le
//! qualifiant et 49–118 le texte.

use super::{date_iso, OperationLue, ReleveLu};
use crate::error::{AppError, Resultat};
use crate::tr;

/// Les enregistrements de 120 caractères (lignes, ou un bloc sans retour à la ligne).
fn enregistrements(texte: &str) -> Vec<String> {
    let lignes: Vec<&str> = texte.lines().map(|l| l.trim_end_matches(['\r', '\u{1a}'])).filter(|l| !l.trim().is_empty()).collect();
    if lignes.len() == 1 && lignes[0].chars().count() > 120 && lignes[0].chars().count().is_multiple_of(120) {
        let c: Vec<char> = lignes[0].chars().collect();
        return c.chunks(120).map(|x| x.iter().collect()).collect();
    }
    lignes.into_iter().map(String::from).collect()
}

/// Le fichier a-t-il l'allure d'un CFONB 120 ?
pub fn ressemble(texte: &str) -> bool {
    let e = enregistrements(texte);
    !e.is_empty()
        && e.iter().take(20).all(|l| {
            let n = l.chars().count();
            (100..=122).contains(&n) && ["01", "04", "05", "07"].iter().any(|c| l.starts_with(c))
        })
        && e[0].starts_with("01")
}

/// Zone de `debut` à `fin` (positions à partir de 1, incluses).
fn zone(l: &[char], debut: usize, fin: usize) -> String {
    l.iter().skip(debut - 1).take(fin + 1 - debut).collect::<String>()
}

fn date_jjmmaa(t: &str) -> Option<String> {
    let t = t.trim();
    if t.len() != 6 || !t.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    date_iso(t[..2].parse().ok()?, t[2..4].parse().ok()?, t[4..6].parse().ok()?)
}

/// Montant signé (14 caractères, le dernier porte le signe) avec `decimales` décimales, en centimes.
fn montant(t: &str, decimales: u32) -> Option<i64> {
    let t = t.trim();
    let mut chiffres: String = t.chars().take(t.chars().count().saturating_sub(1)).collect();
    let dernier = t.chars().last()?;
    let (chiffre, negatif) = match dernier {
        '{' => ('0', false),
        '}' => ('0', true),
        'A'..='I' => ((b'1' + (dernier as u8 - b'A')) as char, false),
        'J'..='R' => ((b'1' + (dernier as u8 - b'J')) as char, true),
        '0'..='9' => (dernier, false),
        _ => return None,
    };
    chiffres.push(chiffre);
    if !chiffres.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let brut: i64 = chiffres.parse().ok()?;
    let centimes = match decimales {
        0 => brut * 100,
        1 => brut * 10,
        2 => brut,
        n => brut / 10_i64.pow(n - 2),
    };
    Some(if negatif { -centimes } else { centimes })
}

pub fn lire(texte: &str) -> Resultat<Vec<ReleveLu>> {
    let illisible = |message: String| AppError::validation("fichier", message);
    let mut releves: Vec<ReleveLu> = Vec::new();
    for (i, brut) in enregistrements(texte).iter().enumerate() {
        let mut l: Vec<char> = brut.chars().collect();
        l.resize(120, ' ');
        let n = i + 1;
        let code = zone(&l, 1, 2);
        let decimales: u32 = zone(&l, 20, 20).trim().parse().unwrap_or(2);
        let compte = format!("{}{}{}", zone(&l, 3, 7), zone(&l, 12, 16), zone(&l, 22, 32)).replace(' ', "");
        match code.as_str() {
            "01" => releves.push(ReleveLu {
                compte: Some(compte),
                date_debut: date_jjmmaa(&zone(&l, 35, 40)),
                solde_debut: Some(montant(&zone(&l, 91, 104), decimales).ok_or_else(|| illisible(tr!("CFONB 120, enregistrement {n} : le solde illisible.", n = n)))?),
                ..Default::default()
            }),
            "04" => {
                let r = releves.last_mut().ok_or_else(|| illisible(tr!("CFONB 120, enregistrement {n} : opération placée avant le premier solde (enregistrement 01).", n = n)))?;
                let reference = zone(&l, 105, 120).trim().to_string();
                r.operations.push(OperationLue {
                    date: date_jjmmaa(&zone(&l, 35, 40)).ok_or_else(|| illisible(tr!("CFONB 120, enregistrement {n} : la date illisible.", n = n)))?,
                    date_valeur: date_jjmmaa(&zone(&l, 43, 48)),
                    montant: montant(&zone(&l, 91, 104), decimales).ok_or_else(|| illisible(tr!("CFONB 120, enregistrement {n} : le montant illisible.", n = n)))?,
                    libelle: zone(&l, 49, 79).split_whitespace().collect::<Vec<_>>().join(" "),
                    reference: (!reference.is_empty()).then_some(reference),
                    identifiant: None,
                });
            }
            "05" => {
                if let Some(o) = releves.last_mut().and_then(|r| r.operations.last_mut()) {
                    let complement = zone(&l, 49, 118).split_whitespace().collect::<Vec<_>>().join(" ");
                    if !complement.is_empty() && !o.libelle.contains(&complement) {
                        o.libelle = format!("{} {complement}", o.libelle).trim().to_string();
                    }
                }
            }
            "07" => {
                let r = releves.last_mut().ok_or_else(|| illisible(tr!("CFONB 120, enregistrement {n} : le nouveau solde illisible.", n = n)))?;
                r.date_fin = date_jjmmaa(&zone(&l, 35, 40));
                r.solde_fin = Some(montant(&zone(&l, 91, 104), decimales).ok_or_else(|| illisible(tr!("CFONB 120, enregistrement {n} : le nouveau solde illisible.", n = n)))?);
            }
            _ => return Err(illisible(tr!("CFONB 120, enregistrement {n} : le code d'enregistrement illisible.", n = n))),
        }
    }
    if releves.is_empty() {
        return Err(AppError::validation("fichier", tr!("Fichier CFONB sans relevé (enregistrement 01).")));
    }
    Ok(releves)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Un enregistrement CFONB 120 : les zones données à leur place, des espaces ailleurs.
    pub(crate) fn enregistrement(code: &str, date: &str, libelle: &str, montant: &str, reference: &str) -> String {
        let mut l = vec![' '; 120];
        let mut poser = |debut: usize, texte: &str| {
            for (i, c) in texte.chars().enumerate() {
                l[debut - 1 + i] = c;
            }
        };
        poser(1, code);
        poser(3, "30006");
        poser(12, "00001");
        poser(17, "EUR");
        poser(20, "2");
        poser(22, "12345678901");
        poser(35, date);
        if code == "04" {
            poser(43, date);
        }
        if code == "05" {
            poser(46, "LIB");
        }
        poser(49, libelle);
        poser(91, montant);
        poser(105, reference);
        l.into_iter().collect()
    }

    #[test]
    fn cfonb_soldes_operations_et_complements() {
        let texte = [
            enregistrement("01", "011226", "", "0000000010000{", ""),
            enregistrement("04", "051226", "VIR SEPA DUPONT", "0000000012000{", "FA2026-00012"),
            enregistrement("05", "051226", "FACTURE FA2026-00012", "", ""),
            enregistrement("04", "101226", "FRAIS TENUE DE COMPTE", "0000000000125}", ""),
            enregistrement("04", "151226", "CHEQUE 0000123", "0000000003000}", ""),
            enregistrement("07", "311226", "", "0000000018875{", ""),
        ]
        .join("\r\n");
        assert!(ressemble(&texte));
        let r = lire(&texte).unwrap();
        assert_eq!(r.len(), 1);
        let s = &r[0];
        assert_eq!(s.compte.as_deref(), Some("300060000112345678901"));
        assert_eq!((s.solde_debut, s.solde_fin), (Some(100_000), Some(188_750)));
        assert_eq!((s.date_debut.as_deref(), s.date_fin.as_deref()), (Some("2026-12-01"), Some("2026-12-31")));
        assert_eq!(s.operations.iter().map(|o| o.montant).collect::<Vec<_>>(), [120_000, -1_250, -30_000]);
        assert_eq!(s.operations[0].libelle, "VIR SEPA DUPONT FACTURE FA2026-00012");
        assert_eq!(s.operations[0].reference.as_deref(), Some("FA2026-00012"));
        assert_eq!(montant("0000000000012J", 2), Some(-121));
        assert_eq!(montant("0000000000012A", 2), Some(121));
    }
}
