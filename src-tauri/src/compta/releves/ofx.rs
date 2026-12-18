//! OFX (Open Financial Exchange) : SGML 1.x, où les éléments simples n'ont pas de balise
//! fermante, et XML 2.x. Une lecture des balises suffit aux deux (OpenConcerto `OFXParser`) :
//! chaque `STMTRS` est un relevé (compte `BANKACCTFROM/ACCTID`, période `DTSTART`/`DTEND`, solde
//! `LEDGERBAL/BALAMT`), chaque `STMTTRN` une opération (`DTPOSTED`, `TRNAMT`, `FITID`, `NAME`,
//! `MEMO`, `CHECKNUM`). OFX ne donne pas le solde initial.

use std::collections::HashMap;

use super::{date_compacte, montant_texte, OperationLue, ReleveLu};
use crate::error::{AppError, Resultat};
use crate::tr;

/// Texte d'un élément, entités XML remplacées.
fn entites(t: &str) -> String {
    t.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&").trim().to_string()
}

/// Les balises et le texte qui suit chacune : (nom en majuscules, fermante, texte).
fn balises(texte: &str) -> Vec<(String, bool, String)> {
    let mut liste = Vec::new();
    let mut reste = texte;
    while let Some(debut) = reste.find('<') {
        let Some(fin) = reste[debut..].find('>') else { break };
        let contenu = &reste[debut + 1..debut + fin];
        reste = &reste[debut + fin + 1..];
        if contenu.starts_with('?') || contenu.starts_with('!') {
            continue;
        }
        let fermante = contenu.starts_with('/');
        let nom = contenu.trim_start_matches('/').split_whitespace().next().unwrap_or_default().trim_end_matches('/').to_uppercase();
        let suite = reste.find('<').map_or(reste, |i| &reste[..i]);
        liste.push((nom, fermante, entites(suite)));
    }
    liste
}

pub fn lire(texte: &str) -> Resultat<Vec<ReleveLu>> {
    let mut releves = Vec::new();
    let mut releve: Option<ReleveLu> = None;
    let mut operation: Option<HashMap<String, String>> = None;
    let mut pile: Vec<String> = Vec::new();
    for (nom, fermante, valeur) in balises(texte) {
        if fermante {
            if let Some(i) = pile.iter().rposition(|p| *p == nom) {
                pile.truncate(i);
            }
            match nom.as_str() {
                "STMTTRN" => {
                    if let (Some(r), Some(o)) = (releve.as_mut(), operation.take()) {
                        r.operations.push(operation_de(&o)?);
                    }
                }
                "STMTRS" | "CCSTMTRS" => releves.extend(releve.take()),
                _ => {}
            }
            continue;
        }
        if !valeur.is_empty() {
            // Élément simple (sa valeur suit la balise, fermante ou non).
            if let Some(o) = operation.as_mut() {
                o.insert(nom, valeur);
                continue;
            }
            let Some(r) = releve.as_mut() else { continue };
            let dans = |agregat: &str| pile.iter().any(|p| p == agregat);
            match nom.as_str() {
                "ACCTID" if dans("BANKACCTFROM") || dans("CCACCTFROM") => r.compte = Some(valeur),
                "DTSTART" => r.date_debut = date_compacte(&valeur),
                "DTEND" => r.date_fin = date_compacte(&valeur),
                "BALAMT" if dans("LEDGERBAL") => r.solde_fin = montant_texte(&valeur),
                _ => {}
            }
            continue;
        }
        match nom.as_str() {
            "STMTRS" | "CCSTMTRS" => releve = Some(ReleveLu::default()),
            "STMTTRN" => operation = Some(HashMap::new()),
            _ => {}
        }
        pile.push(nom);
    }
    releves.extend(releve.take());
    if releves.is_empty() {
        return Err(AppError::validation("fichier", tr!("Fichier OFX sans relevé (STMTRS).")));
    }
    for r in &mut releves {
        // DTEND est souvent le lendemain de la dernière opération : les dates des opérations priment.
        if let (Some(min), Some(max)) = (r.operations.iter().map(|o| o.date.clone()).min(), r.operations.iter().map(|o| o.date.clone()).max()) {
            r.date_debut = Some(r.date_debut.clone().map_or(min.clone(), |d| d.min(min)));
            r.date_fin = Some(max);
        }
    }
    Ok(releves)
}

fn operation_de(o: &HashMap<String, String>) -> Resultat<OperationLue> {
    let date = o.get("DTPOSTED").and_then(|d| date_compacte(d)).ok_or_else(|| AppError::validation("fichier", tr!("Opération OFX sans date (DTPOSTED).")))?;
    let montant = o.get("TRNAMT").and_then(|m| montant_texte(m)).ok_or_else(|| AppError::validation("fichier", tr!("Opération OFX sans montant (TRNAMT).")))?;
    let nom = o.get("NAME").cloned().unwrap_or_default();
    let memo = o.get("MEMO").cloned().unwrap_or_default();
    let libelle = if memo.is_empty() || nom.contains(&memo) {
        nom
    } else if nom.is_empty() || memo.contains(&nom) {
        memo
    } else {
        format!("{nom} {memo}")
    };
    Ok(OperationLue {
        date,
        date_valeur: o.get("DTUSER").and_then(|d| date_compacte(d)),
        montant,
        libelle: if libelle.is_empty() { o.get("TRNTYPE").cloned().unwrap_or_else(|| "Opération".into()) } else { libelle }, // i18n-ignorer : donnée
        reference: o.get("CHECKNUM").or_else(|| o.get("REFNUM")).cloned(),
        identifiant: o.get("FITID").cloned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ofx_sgml_sans_balises_fermantes() {
        let texte = "OFXHEADER:100\r\nDATA:OFXSGML\r\nVERSION:102\r\nCHARSET:1252\r\n\r\n<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><CURDEF>EUR\
            <BANKACCTFROM><BANKID>30006<BRANCHID>00001<ACCTID>12345678901<ACCTTYPE>CHECKING</BANKACCTFROM>\
            <BANKTRANLIST><DTSTART>20261201<DTEND>20261231\
            <STMTTRN><TRNTYPE>CREDIT<DTPOSTED>20261205<TRNAMT>1200.00<FITID>F1<NAME>VIR SEPA RECU DUPONT<MEMO>FA2026-00012</STMTTRN>\
            <STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261210120000.000[+1:CET]<TRNAMT>-12,50<FITID>F2<NAME>FRAIS TENUE DE COMPTE</STMTTRN>\
            <STMTTRN><TRNTYPE>CHECK<DTPOSTED>20261215<TRNAMT>-300<FITID>F3<CHECKNUM>0000123<NAME>CHEQUE</STMTTRN>\
            </BANKTRANLIST><LEDGERBAL><BALAMT>887.50<DTASOF>20261231</LEDGERBAL></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>";
        let r = lire(texte).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].compte.as_deref(), Some("12345678901"));
        assert_eq!((r[0].date_debut.as_deref(), r[0].date_fin.as_deref()), (Some("2026-12-01"), Some("2026-12-15")));
        assert_eq!(r[0].solde_fin, Some(88_750));
        assert_eq!(r[0].operations.len(), 3);
        assert_eq!(r[0].operations[0].libelle, "VIR SEPA RECU DUPONT FA2026-00012");
        assert_eq!((r[0].operations[1].date.as_str(), r[0].operations[1].montant), ("2026-12-10", -1_250));
        assert_eq!(r[0].operations[2].reference.as_deref(), Some("0000123"));
        assert_eq!(r[0].operations[2].identifiant.as_deref(), Some("F3"));
    }

    #[test]
    fn ofx_xml() {
        let texte = r#"<?xml version="1.0" encoding="UTF-8"?><?OFX OFXHEADER="200" VERSION="220"?>
            <OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><BANKACCTFROM><ACCTID>FR7630006000011234567890189</ACCTID></BANKACCTFROM>
            <BANKTRANLIST><STMTTRN><DTPOSTED>20261203</DTPOSTED><TRNAMT>-45.90</TRNAMT><FITID>X1</FITID><NAME>PRLV EDF &amp; CO</NAME></STMTTRN></BANKTRANLIST>
            <LEDGERBAL><BALAMT>-45.90</BALAMT></LEDGERBAL></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>"#;
        let r = lire(texte).unwrap();
        assert_eq!(r[0].operations[0].libelle, "PRLV EDF & CO");
        assert_eq!(r[0].operations[0].montant, -4_590);
        assert_eq!(r[0].solde_fin, Some(-4_590));
    }
}
