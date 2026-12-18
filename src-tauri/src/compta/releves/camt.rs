//! CAMT.053 (ISO 20022, `BkToCstmrStmt`), toutes versions : les éléments sont lus par leur nom
//! local. Chaque `Stmt` est un relevé (compte `Acct/Id/IBAN`, soldes `Bal` d'ouverture OPBD ou
//! PRCD et de clôture CLBD), chaque `Ntry` comptabilisée une opération (montant et sens
//! `CdtDbtInd`, `BookgDt`, `ValDt`, `AcctSvcrRef`, libellé `AddtlNtryInf` ou `RmtInf/Ustrd` et le
//! nom de la contrepartie, référence `EndToEndId` ou n° de chèque).

use roxmltree::{Document, Node};

use super::{date_compacte, montant_texte, OperationLue, ReleveLu};
use crate::error::{AppError, Resultat};
use crate::tr;

fn enfant<'a, 'i>(n: Node<'a, 'i>, nom: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.is_element() && c.tag_name().name() == nom)
}

fn chemin<'a, 'i>(n: Node<'a, 'i>, noms: &[&str]) -> Option<Node<'a, 'i>> {
    noms.iter().try_fold(n, |courant, nom| enfant(courant, nom))
}

fn texte(n: Option<Node<'_, '_>>) -> Option<String> {
    n.and_then(|x| x.text()).map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

fn descendants<'a, 'i>(n: Node<'a, 'i>, nom: &'a str) -> impl Iterator<Item = Node<'a, 'i>> + 'a {
    n.descendants().filter(move |c| c.is_element() && c.tag_name().name() == nom)
}

/// Date d'un élément `…/Dt` ou `…/DtTm`.
fn date(n: Option<Node<'_, '_>>) -> Option<String> {
    let n = n?;
    texte(enfant(n, "Dt")).or_else(|| texte(enfant(n, "DtTm"))).and_then(|d| date_compacte(&d))
}

/// Montant signé : `Amt`, négatif si `CdtDbtInd` vaut DBIT.
fn montant(n: Node<'_, '_>) -> Option<i64> {
    let m = montant_texte(&texte(enfant(n, "Amt"))?)?; // i18n-ignorer : balise CAMT
    Some(if texte(enfant(n, "CdtDbtInd")).as_deref() == Some("DBIT") { -m.abs() } else { m.abs() })
}

pub fn lire(contenu: &str) -> Resultat<Vec<ReleveLu>> {
    let doc = Document::parse(contenu).map_err(|e| AppError::validation("fichier", tr!("Fichier CAMT.053 illisible : {erreur}", erreur = e)))?;
    let mut releves = Vec::new();
    for stmt in descendants(doc.root(), "Stmt") { // i18n-ignorer : balise CAMT
        let mut r = ReleveLu {
            identifiant: texte(enfant(stmt, "Id")),
            compte: texte(chemin(stmt, &["Acct", "Id", "IBAN"])).or_else(|| texte(chemin(stmt, &["Acct", "Id", "Othr", "Id"]))), // i18n-ignorer : balise CAMT
            ..Default::default()
        };
        if let Some(periode) = enfant(stmt, "FrToDt") {
            r.date_debut = texte(enfant(periode, "FrDtTm")).or_else(|| texte(enfant(periode, "FrDt"))).and_then(|d| date_compacte(&d));
            r.date_fin = texte(enfant(periode, "ToDtTm")).or_else(|| texte(enfant(periode, "ToDt"))).and_then(|d| date_compacte(&d));
        }
        for bal in stmt.children().filter(|c| c.is_element() && c.tag_name().name() == "Bal") { // i18n-ignorer : balise CAMT
            let code = texte(chemin(bal, &["Tp", "CdOrPrtry", "Cd"])).unwrap_or_default();
            match code.as_str() {
                "OPBD" | "PRCD" => {
                    r.solde_debut = montant(bal);
                    if r.date_debut.is_none() {
                        r.date_debut = date(enfant(bal, "Dt"));
                    }
                }
                "CLBD" => {
                    r.solde_fin = montant(bal);
                    if r.date_fin.is_none() {
                        r.date_fin = date(enfant(bal, "Dt"));
                    }
                }
                _ => {}
            }
        }
        for ntry in stmt.children().filter(|c| c.is_element() && c.tag_name().name() == "Ntry") { // i18n-ignorer : balise CAMT
            // Les opérations en attente (PDNG) ne sont pas encore au compte.
            let statut = texte(enfant(ntry, "Sts")).or_else(|| texte(chemin(ntry, &["Sts", "Cd"]))).unwrap_or_default(); // i18n-ignorer : balise CAMT
            if statut == "PDNG" || statut == "INFO" {
                continue;
            }
            let Some(m) = montant(ntry) else {
                return Err(AppError::validation("fichier", tr!("Opération CAMT sans montant.")));
            };
            let Some(d) = date(enfant(ntry, "BookgDt")).or_else(|| date(enfant(ntry, "ValDt"))) else {
                return Err(AppError::validation("fichier", tr!("Opération CAMT sans date.")));
            };
            let details = descendants(ntry, "TxDtls").next();
            let partie = details.and_then(|t| {
                let parties = enfant(t, "RltdPties")?;
                let qui = if m >= 0 { "Dbtr" } else { "Cdtr" }; // i18n-ignorer : balise CAMT
                let p = enfant(parties, qui)?;
                texte(enfant(p, "Nm")).or_else(|| texte(chemin(p, &["Pty", "Nm"]))) // i18n-ignorer : balise CAMT
            });
            let motif: Vec<String> = details.map(|t| descendants(t, "Ustrd").filter_map(|u| texte(Some(u))).collect()).unwrap_or_default(); // i18n-ignorer : balise CAMT
            let info = texte(enfant(ntry, "AddtlNtryInf"));
            let mut morceaux: Vec<String> = Vec::new();
            for m in info.into_iter().chain(partie).chain(motif) {
                if !morceaux.iter().any(|x| x.contains(&m)) {
                    morceaux.push(m);
                }
            }
            let reference = details
                .and_then(|t| texte(chemin(t, &["Refs", "EndToEndId"])).filter(|r| r != "NOTPROVIDED").or_else(|| texte(chemin(t, &["Refs", "ChqNb"])))); // i18n-ignorer : balise CAMT
            r.operations.push(OperationLue {
                date: d,
                date_valeur: date(enfant(ntry, "ValDt")),
                montant: m,
                libelle: if morceaux.is_empty() { "Opération".into() } else { morceaux.join(" ") }, // i18n-ignorer : donnée
                reference,
                identifiant: texte(enfant(ntry, "AcctSvcrRef")).or_else(|| texte(enfant(ntry, "NtryRef"))),
            });
        }
        releves.push(r);
    }
    if releves.is_empty() {
        return Err(AppError::validation("fichier", tr!("Fichier CAMT.053 sans relevé (Stmt).")));
    }
    Ok(releves)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camt053_soldes_et_operations() {
        let texte = r#"<?xml version="1.0" encoding="UTF-8"?>
<Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.02"><BkToCstmrStmt><GrpHdr><MsgId>M1</MsgId></GrpHdr>
<Stmt><Id>REL-2026-12</Id><Acct><Id><IBAN>FR7630006000011234567890189</IBAN></Id></Acct>
<Bal><Tp><CdOrPrtry><Cd>OPBD</Cd></CdOrPrtry></Tp><Amt Ccy="EUR">1000.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>2026-12-01</Dt></Dt></Bal>
<Bal><Tp><CdOrPrtry><Cd>CLBD</Cd></CdOrPrtry></Tp><Amt Ccy="EUR">2187.50</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>2026-12-31</Dt></Dt></Bal>
<Ntry><NtryRef>1</NtryRef><Amt Ccy="EUR">1200.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Sts>BOOK</Sts><BookgDt><Dt>2026-12-05</Dt></BookgDt><ValDt><Dt>2026-12-06</Dt></ValDt>
<AcctSvcrRef>B1</AcctSvcrRef><NtryDtls><TxDtls><Refs><EndToEndId>FA2026-00012</EndToEndId></Refs>
<RltdPties><Dbtr><Nm>DUPONT JEAN</Nm></Dbtr></RltdPties><RmtInf><Ustrd>Facture FA2026-00012</Ustrd></RmtInf></TxDtls></NtryDtls></Ntry>
<Ntry><Amt Ccy="EUR">12.50</Amt><CdtDbtInd>DBIT</CdtDbtInd><Sts><Cd>BOOK</Cd></Sts><BookgDt><DtTm>2026-12-10T08:00:00</DtTm></BookgDt>
<AcctSvcrRef>B2</AcctSvcrRef><AddtlNtryInf>FRAIS TENUE DE COMPTE</AddtlNtryInf></Ntry>
<Ntry><Amt Ccy="EUR">99.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Sts>PDNG</Sts><BookgDt><Dt>2026-12-31</Dt></BookgDt></Ntry>
</Stmt></BkToCstmrStmt></Document>"#;
        let r = lire(texte).unwrap();
        assert_eq!(r.len(), 1);
        let s = &r[0];
        assert_eq!((s.identifiant.as_deref(), s.compte.as_deref()), (Some("REL-2026-12"), Some("FR7630006000011234567890189")));
        assert_eq!((s.solde_debut, s.solde_fin), (Some(100_000), Some(218_750)));
        assert_eq!((s.date_debut.as_deref(), s.date_fin.as_deref()), (Some("2026-12-01"), Some("2026-12-31")));
        assert_eq!(s.operations.len(), 2, "l'opération en attente est écartée");
        let o = &s.operations[0];
        assert_eq!((o.date.as_str(), o.date_valeur.as_deref(), o.montant), ("2026-12-05", Some("2026-12-06"), 120_000));
        assert_eq!(o.libelle, "DUPONT JEAN Facture FA2026-00012");
        assert_eq!((o.reference.as_deref(), o.identifiant.as_deref()), (Some("FA2026-00012"), Some("B1")));
        assert_eq!((s.operations[1].montant, s.operations[1].libelle.as_str(), s.operations[1].date.as_str()), (-1_250, "FRAIS TENUE DE COMPTE", "2026-12-10"));
    }
}
