//! Écritures des factures et avoirs émis (journal des ventes).
//!
//! - 411 du client au débit (net à payer, à son échéance) et 4117 pour la retenue de garantie ;
//! - produits au crédit sur le compte figé de chaque ligne, la remise globale de chaque taux
//!   répartie au prorata de ses lignes remisables (pas l'éco-contribution) ; déductions d'acompte
//!   au débit de leur compte (4191) ;
//! - TVA au crédit : 44571 pour les biens, 44574 (en attente) pour les services sans option pour
//!   les débits ; toute la TVA d'une facture d'acompte attend l'encaissement (sauf la part des
//!   services sous l'option pour les débits).
//!
//! Un avoir est l'inverse d'une facture.

use rusqlite::{Connection, OptionalExtension};
use crate::tr;

use super::{prorata, Contexte, Sortie};
use crate::commun::calcul::repartir_au_prorata;
use crate::compta::model::{EcritureCalculee, Mouvements, Tiers};
use crate::error::Resultat;
use crate::i18n::Langue;

/// Ce que l'écriture lit d'un document de vente émis.
#[derive(Debug, Clone)]
pub struct DocVente {
    pub id: i64,
    pub avoir: bool,
    pub acompte: bool,
    pub numero: String,
    pub date: String,
    pub client_id: i64,
    pub client_nom: String,
    pub total_ttc: i64,
    pub net_a_payer: i64,
    pub retenue: i64,
    /// Document dont les lignes disent la part des services (la facture d'un avoir, le contrat
    /// d'un acompte).
    pub reference: i64,
    pub categorie_operation: Option<String>,
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<Option<DocVente>> {
    Ok(conn
        .query_row(
            "SELECT id, type, nature, coalesce(numero, ''), date, client_id, client_nom, total_ttc, net_a_payer, retenue_garantie,
                    facture_origine_id, contrat_id, categorie_operation
               FROM documents_vente WHERE id = ?1 AND type IN ('facture', 'avoir') AND etat = 'emis'",
            [id],
            |r| {
                let type_document: String = r.get(1)?;
                let nature: String = r.get(2)?;
                let avoir = type_document == "avoir";
                let acompte = nature == "acompte";
                let origine: Option<i64> = r.get(10)?;
                let contrat: Option<i64> = r.get(11)?;
                let id: i64 = r.get(0)?;
                Ok(DocVente {
                    id,
                    avoir,
                    acompte,
                    numero: r.get(3)?,
                    date: r.get(4)?,
                    client_id: r.get(5)?,
                    client_nom: r.get(6)?,
                    total_ttc: r.get(7)?,
                    net_a_payer: r.get(8)?,
                    retenue: r.get(9)?,
                    reference: match (avoir, origine, acompte, contrat) {
                        (true, Some(f), _, _) => f,
                        (_, _, true, Some(c)) => c,
                        _ => id,
                    },
                    categorie_operation: r.get(12)?,
                })
            },
        )
        .optional()?)
}

/// Un taux de TVA du document : sa TVA nette et la part qui attend l'encaissement.
#[derive(Debug, Clone)]
pub struct GroupeTva {
    pub taux_tva_id: Option<i64>,
    pub taux: i64,
    pub remise: i64,
    pub tva: i64,
    pub attente: i64,
}

/// TVA du document par taux, avec la part en attente (TVA sur les encaissements).
pub fn groupes_tva(conn: &Connection, ctx: &Contexte, d: &DocVente) -> Resultat<Vec<GroupeTva>> {
    let parts = crate::ventes::emission::parts_services_de(conn, d.reference)?;
    let (total_doc, services_doc) = parts.values().fold((0, 0), |a, p| (a.0 + p.0, a.1 + p.1));
    let mut stmt = conn.prepare("SELECT taux_tva_id, taux_tva, remise, tva FROM documents_vente_tva WHERE document_id = ?1 ORDER BY ordre")?;
    let groupes = stmt
        .query_map([d.id], |r| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(groupes
        .into_iter()
        .map(|(taux_tva_id, taux, remise, tva)| {
            // Part des services de ce taux ; un taux absent des lignes de référence prend celle du document.
            let (total, services) = match parts.get(&taux).filter(|p| p.0 != 0) {
                Some(p) => *p,
                None if total_doc != 0 => (total_doc, services_doc),
                None if d.categorie_operation.as_deref() == Some("biens") => (1, 0),
                None => (1, 1),
            };
            let tva_services = prorata(tva, services, total);
            let tva_biens = tva - tva_services;
            let services_en_attente = if ctx.debits { 0 } else { tva_services };
            let attente = if d.acompte { tva_biens + services_en_attente } else { services_en_attente };
            GroupeTva { taux_tva_id, taux, remise, tva, attente }
        })
        .collect())
}

/// Écriture d'une facture ou d'un avoir émis.
pub fn vente(conn: &Connection, ctx: &Contexte, id: i64, avertissements: &mut Vec<String>) -> Sortie {
    let Some(d) = lire(conn, id)? else { return Ok(Ok(Vec::new())) };
    if d.date < ctx.debut {
        return Ok(Ok(Vec::new()));
    }
    let (quoi, nature) = match (d.avoir, d.acompte) {
        (true, _) => ("Avoir", NatureVente::Avoir), // i18n-ignorer : FEC
        (_, true) => ("Facture d'acompte", NatureVente::Acompte), // i18n-ignorer : FEC
        _ => ("Facture", NatureVente::Facture), // i18n-ignorer : FEC
    };
    let libelle = format!("{quoi} {} - {}", d.numero, d.client_nom);
    let compte_client: Option<String> = conn.query_row("SELECT compte_collectif FROM clients WHERE id = ?1", [d.client_id], |r| r.get(0)).optional()?;
    let compte_client = match compte_client {
        Some(c) => c,
        None => match ctx.defaut("clients") {
            Ok(c) => c,
            Err(e) => return Ok(Err(e)),
        },
    };
    let groupes = groupes_tva(conn, ctx, &d)?;
    let mut stmt = conn.prepare(
        "SELECT type, taux_tva_id, taux_tva, total_ht, compte_vente, coalesce(rattachement, '') = 'eco_contribution'
           FROM documents_vente_lignes
          WHERE document_id = ?1 AND type IN ('article', 'libre', 'deduction') AND total_ht IS NOT NULL
          ORDER BY ordre",
    )?;
    let lignes = stmt
        .query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, bool>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    // Montants « au crédit » d'une facture ; un avoir les inverse.
    let signe = if d.avoir { -1 } else { 1 };
    let mut m = Mouvements::default();
    let tiers = Tiers::AUCUN;
    let mut couvertes = 0;
    for g in &groupes {
        let du_groupe: Vec<_> = lignes.iter().filter(|l| l.1 == g.taux_tva_id && l.2 == g.taux).collect();
        couvertes += du_groupe.len();
        let produits: Vec<_> = du_groupe.iter().filter(|l| l.0 != "deduction").collect();
        let poids: Vec<i64> = produits.iter().map(|l| if l.5 { 0 } else { l.3.max(0) }).collect();
        let remises = repartir_au_prorata(g.remise, &poids);
        for (l, remise) in produits.iter().zip(remises) {
            let compte = match &l.4 {
                Some(c) => c.clone(),
                None => {
                    let defaut = if d.acompte {
                        ctx.defaut("avances_clients")
                    } else {
                        ctx.defaut("travaux")
                    };
                    match defaut {
                        Ok(c) => {
                            avertissements.push(ligne_sans_compte(ctx.langue, nature, &d.numero, &c));
                            c
                        }
                        Err(e) => return Ok(Err(e)),
                    }
                }
            };
            m.credit(&compte, tiers, None, &libelle, (l.3 - remise) * signe);
        }
        for l in du_groupe.iter().filter(|l| l.0 == "deduction") {
            let compte = match &l.4 {
                Some(c) => c.clone(),
                None => match ctx.defaut("avances_clients") {
                    Ok(c) => c,
                    Err(e) => return Ok(Err(e)),
                },
            };
            // Déduction (montant négatif) : au débit de 4191.
            m.credit(&compte, tiers, None, &libelle, l.3 * signe);
        }
        let collectee = match ctx.tva_collectee(g.taux_tva_id) {
            Ok(c) => c,
            Err(e) => return Ok(Err(e)),
        };
        m.credit(&collectee, tiers, None, &libelle, (g.tva - g.attente) * signe);
        if g.attente != 0 {
            let attente = match ctx.defaut("tva_collectee_attente") {
                Ok(c) => c,
                Err(e) => return Ok(Err(e)),
            };
            m.credit(&attente, tiers, None, &libelle, g.attente * signe);
        }
    }
    if couvertes != lignes.len() {
        return Ok(Err(lignes_sans_taux(ctx.langue, nature, &d.numero)));
    }

    // Le client : le net à son échéance, la retenue de garantie à la sienne.
    let echeances: Vec<(String, String)> = conn
        .prepare("SELECT nature, date_echeance FROM echeances_clients WHERE document_id = ?1")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let echeance = |nature: &str| echeances.iter().find(|e| e.0 == nature).map(|e| e.1.clone());
    let client = Tiers::client(d.client_id);
    m.debit(&compte_client, client, echeance("net").as_deref(), &libelle, d.net_a_payer * signe);
    if d.retenue != 0 {
        let retenues = match ctx.defaut("retenues_garantie") {
            Ok(c) => c,
            Err(e) => return Ok(Err(e)),
        };
        m.debit(&retenues, client, echeance("retenue").as_deref(), &libelle, d.retenue * signe);
    }
    if m.solde() != 0 {
        return Ok(Err(desequilibree(ctx.langue, nature, &d.numero, &crate::commun::format::euros(ctx.langue, m.solde()))));
    }
    Ok(Ok(vec![EcritureCalculee {
        cle: format!("vente:{id}"),
        journal: ctx.journal_ventes.clone(),
        date: d.date.clone(),
        piece_ref: d.numero.clone(),
        libelle,
        lignes: m.en_lignes(),
    }]))
}

/// Nature d'un document de vente, pour des messages en phrases entières (le libellé d'écriture,
/// lui, reste en français : il part dans le FEC).
#[derive(Clone, Copy)]
enum NatureVente {
    Facture,
    Acompte,
    Avoir,
}

fn ligne_sans_compte(langue: Langue, nature: NatureVente, numero: &str, compte: &str) -> String {
    match nature {
        NatureVente::Facture => tr!(langue; "Facture {numero} : une ligne sans compte de vente, passée en {compte}.", numero = numero, compte = compte),
        NatureVente::Acompte => tr!(langue; "Facture d'acompte {numero} : une ligne sans compte de vente, passée en {compte}.", numero = numero, compte = compte),
        NatureVente::Avoir => tr!(langue; "Avoir {numero} : une ligne sans compte de vente, passée en {compte}.", numero = numero, compte = compte),
    }
}

fn lignes_sans_taux(langue: Langue, nature: NatureVente, numero: &str) -> String {
    match nature {
        NatureVente::Facture => tr!(langue; "Facture {numero} : des lignes n'ont pas de taux de TVA du récapitulatif.", numero = numero),
        NatureVente::Acompte => tr!(langue; "Facture d'acompte {numero} : des lignes n'ont pas de taux de TVA du récapitulatif.", numero = numero),
        NatureVente::Avoir => tr!(langue; "Avoir {numero} : des lignes n'ont pas de taux de TVA du récapitulatif.", numero = numero),
    }
}

/// `ecart` : le montant en euros, formaté dans la langue du document.
fn desequilibree(langue: Langue, nature: NatureVente, numero: &str, ecart: &str) -> String {
    match nature {
        NatureVente::Facture => {
            tr!(langue; "Facture {numero} : écriture déséquilibrée de {ecart} ; vérifiez les totaux du document.", numero = numero, ecart = ecart)
        }
        NatureVente::Acompte => tr!(langue;
            "Facture d'acompte {numero} : écriture déséquilibrée de {ecart} ; vérifiez les totaux du document.",
            numero = numero,
            ecart = ecart
        ),
        NatureVente::Avoir => {
            tr!(langue; "Avoir {numero} : écriture déséquilibrée de {ecart} ; vérifiez les totaux du document.", numero = numero, ecart = ecart)
        }
    }
}
