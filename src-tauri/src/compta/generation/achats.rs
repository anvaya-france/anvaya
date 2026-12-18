//! Écritures des factures et avoirs fournisseurs enregistrés (journal des achats).
//!
//! - charges (ou immobilisations) au débit sur le compte figé de chaque ligne ;
//! - TVA déductible au débit : 44566 pour les biens, 44562 pour les immobilisations (classe 2),
//!   44564 (en attente) pour les services, sauf si le fournisseur a opté pour les débits ;
//! - fournisseur au crédit (401, avec le fournisseur en compte auxiliaire) ;
//! - autoliquidation (catégorie du fournisseur ou taux AE, K) : la TVA due au taux de la
//!   catégorie, au débit (déductible) et au crédit (4452 pour l'Union européenne, 44571 pour
//!   l'autoliquidation en France) de la même écriture.
//!
//! Un avoir est l'inverse d'une facture.

use rusqlite::{Connection, OptionalExtension};
use crate::tr;

use super::{prorata, Contexte, Sortie};
use crate::commun::calcul::pourcentage_de;
use crate::compta::model::{EcritureCalculee, Mouvements, Tiers};
use crate::error::Resultat;

/// Ce que l'écriture lit d'une facture ou d'un avoir fournisseur enregistré.
#[derive(Debug, Clone)]
pub struct DocAchat {
    pub id: i64,
    pub avoir: bool,
    pub numero: String,
    pub numero_fournisseur: Option<String>,
    pub date: String,
    pub fournisseur_id: i64,
    pub fournisseur_nom: String,
    pub total_ttc: i64,
    pub categorie_comptable_id: Option<i64>,
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<Option<DocAchat>> {
    Ok(conn
        .query_row(
            "SELECT id, type = 'avoir_fournisseur', coalesce(numero, ''), numero_fournisseur, date, fournisseur_id, fournisseur_nom,
                    total_ttc, categorie_comptable_id
               FROM documents_achat
              WHERE id = ?1 AND type IN ('facture_fournisseur', 'avoir_fournisseur') AND etat = 'enregistree'",
            [id],
            |r| {
                Ok(DocAchat {
                    id: r.get(0)?,
                    avoir: r.get(1)?,
                    numero: r.get(2)?,
                    numero_fournisseur: r.get(3)?,
                    date: r.get(4)?,
                    fournisseur_id: r.get(5)?,
                    fournisseur_nom: r.get(6)?,
                    total_ttc: r.get(7)?,
                    categorie_comptable_id: r.get(8)?,
                })
            },
        )
        .optional()?)
}

/// Une ligne d'achat : taux, HT, compte figé, nature.
struct LigneAchat {
    taux_tva_id: Option<i64>,
    taux: i64,
    total_ht: i64,
    compte: Option<String>,
    nature: Option<String>,
}

fn lignes(conn: &Connection, id: i64) -> Resultat<Vec<LigneAchat>> {
    Ok(conn
        .prepare(
            "SELECT taux_tva_id, taux_tva, total_ht, compte_achat, nature FROM documents_achat_lignes
              WHERE document_id = ?1 AND type IN ('article', 'libre') AND total_ht IS NOT NULL ORDER BY ordre",
        )?
        .query_map([id], |r| Ok(LigneAchat { taux_tva_id: r.get(0)?, taux: r.get(1)?, total_ht: r.get(2)?, compte: r.get(3)?, nature: r.get(4)? }))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Une ligne de biens (règle de l'e-reporting des achats, 7E) : fournitures et marchandises,
/// comptes 60 sauf 604 (prestations) ; une immobilisation (classe 2) compte à part.
fn est_bien(l: &LigneAchat) -> bool {
    let nature = l.nature.as_deref().unwrap_or("");
    let compte = l.compte.as_deref().unwrap_or("601");
    matches!(nature, "fourniture" | "produit") || (!matches!(nature, "sous_traitance" | "service" | "main_oeuvre") && compte.starts_with("60") && !compte.starts_with("604"))
}

fn est_immobilisation(l: &LigneAchat) -> bool {
    l.compte.as_deref().is_some_and(|c| c.starts_with('2'))
}

/// Un taux de TVA du document : sa TVA, ce qui va en 44562 (immobilisations) et ce qui attend
/// le paiement (services) ; son HT, pour l'autoliquidation.
#[derive(Debug, Clone)]
pub struct GroupeTvaAchat {
    pub taux_tva_id: Option<i64>,
    pub tva: i64,
    pub immobilisations: i64,
    pub attente: i64,
    pub base: i64,
    /// Part des immobilisations dans le HT du taux (pour la TVA autoliquidée).
    pub base_immobilisations: i64,
}

pub fn groupes_tva(conn: &Connection, d: &DocAchat) -> Resultat<Vec<GroupeTvaAchat>> {
    let debits: bool = conn.query_row("SELECT tva_sur_debits FROM fournisseurs WHERE id = ?1", [d.fournisseur_id], |r| r.get(0)).optional()?.unwrap_or(false);
    let lignes = lignes(conn, d.id)?;
    let groupes: Vec<(Option<i64>, i64, i64)> = conn
        .prepare("SELECT taux_tva_id, taux_tva, tva FROM documents_achat_tva WHERE document_id = ?1 ORDER BY ordre")?
        .query_map([d.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(groupes
        .into_iter()
        .map(|(taux_tva_id, taux, tva)| {
            let du_groupe: Vec<&LigneAchat> = lignes.iter().filter(|l| l.taux_tva_id == taux_tva_id && l.taux == taux).collect();
            let base: i64 = du_groupe.iter().map(|l| l.total_ht).sum();
            let base_immobilisations: i64 = du_groupe.iter().filter(|l| est_immobilisation(l)).map(|l| l.total_ht).sum();
            let services: i64 = du_groupe.iter().filter(|l| !est_immobilisation(l) && !est_bien(l)).map(|l| l.total_ht).sum();
            let immobilisations = prorata(tva, base_immobilisations, base);
            let tva_services = prorata(tva, services, base);
            GroupeTvaAchat { taux_tva_id, tva, immobilisations, attente: if debits { 0 } else { tva_services }, base, base_immobilisations }
        })
        .collect())
}

macro_rules! ou_message {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(message) => return Ok(Err(message)),
        }
    };
}

/// Écriture d'une facture ou d'un avoir fournisseur enregistré.
pub fn achat(conn: &Connection, ctx: &Contexte, id: i64, avertissements: &mut Vec<String>) -> Sortie {
    let Some(d) = lire(conn, id)? else { return Ok(Ok(Vec::new())) };
    if d.date < ctx.debut {
        return Ok(Ok(Vec::new()));
    }
    let quoi = if d.avoir { "Avoir fournisseur" } else { "Facture fournisseur" }; // i18n-ignorer : FEC
    let piece_fournisseur = d.numero_fournisseur.as_deref().map(|n| format!(" (n° {n})")).unwrap_or_default();
    let libelle = format!("{quoi} {}{piece_fournisseur} - {}", d.numero, d.fournisseur_nom);
    let (compte_fournisseur, compte_charge): (Option<String>, Option<String>) = conn
        .query_row("SELECT compte_collectif, compte_charge FROM fournisseurs WHERE id = ?1", [d.fournisseur_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .unwrap_or((None, None));
    let compte_fournisseur = match compte_fournisseur {
        Some(c) => c,
        None => ou_message!(ctx.defaut("fournisseurs", || tr!("Fournisseurs"))),
    };
    // Montants au débit d'une facture ; un avoir les inverse.
    let signe = if d.avoir { -1 } else { 1 };
    let mut m = Mouvements::default();
    for l in lignes(conn, id)? {
        let compte = match (&l.compte, &compte_charge) {
            (Some(c), _) => c.clone(),
            (None, Some(c)) => c.clone(),
            (None, None) => {
                let c = ou_message!(ctx.defaut("achats_matieres", || tr!("Achats de matières premières")));
                avertissements.push(if d.avoir {
                    tr!("Avoir fournisseur {numero} : une ligne sans compte d'achat, passée en {compte}.", numero = d.numero, compte = c)
                } else {
                    tr!("Facture fournisseur {numero} : une ligne sans compte d'achat, passée en {compte}.", numero = d.numero, compte = c)
                });
                c
            }
        };
        m.debit(&compte, Tiers::AUCUN, None, &libelle, l.total_ht * signe);
    }
    // Autoliquidation : la catégorie du fournisseur (ou le taux) le dit, avec son taux.
    let categorie: Option<(Option<String>, i64)> = match d.categorie_comptable_id {
        Some(c) => conn.query_row("SELECT categorie_tva, taux_autoliquidation FROM categories_comptables WHERE id = ?1", [c], |r| Ok((r.get(0)?, r.get(1)?))).optional()?,
        None => None,
    };
    let (categorie_tva, taux_autoliquidation) = categorie.unwrap_or((None, 2000));
    for g in groupes_tva(conn, &d)? {
        let deductible = ou_message!(ctx.tva_deductible(g.taux_tva_id));
        if g.immobilisations != 0 {
            let immo = ou_message!(ctx.defaut("tva_immobilisations", || tr!("TVA déductible sur immobilisations")));
            m.debit(&immo, Tiers::AUCUN, None, &libelle, g.immobilisations * signe);
        }
        m.debit(&deductible, Tiers::AUCUN, None, &libelle, (g.tva - g.immobilisations - g.attente) * signe);
        if g.attente != 0 {
            let attente = ou_message!(ctx.defaut("tva_deductible_attente", || tr!("TVA déductible en attente")));
            m.debit(&attente, Tiers::AUCUN, None, &libelle, g.attente * signe);
        }
        let autoliquidation = match (categorie_tva.as_deref(), ctx.categorie_taux(g.taux_tva_id).as_str()) {
            (Some(c @ ("AE" | "K")), _) => Some(c.to_string()),
            (_, c @ ("AE" | "K")) => Some(c.to_string()),
            _ => None,
        };
        if let Some(nature) = autoliquidation.filter(|_| g.tva == 0 && g.base != 0) {
            let due = pourcentage_de(g.base, taux_autoliquidation);
            let compte_due = if nature == "K" {
                ou_message!(ctx.defaut("tva_intracom", || tr!("TVA due intracommunautaire")))
            } else {
                ou_message!(ctx.defaut("tva_autoliquidee", || tr!("TVA autoliquidée")))
            };
            let libelle_auto = format!("{libelle} - TVA autoliquidée"); // i18n-ignorer : FEC
            let sur_immobilisations = prorata(due, g.base_immobilisations, g.base);
            if sur_immobilisations != 0 {
                let immo = ou_message!(ctx.defaut("tva_immobilisations", || tr!("TVA déductible sur immobilisations")));
                m.debit(&immo, Tiers::AUCUN, None, &libelle_auto, sur_immobilisations * signe);
            }
            let deductible_auto = ou_message!(ctx.defaut("tva_deductible", || tr!("TVA déductible")));
            m.debit(&deductible_auto, Tiers::AUCUN, None, &libelle_auto, (due - sur_immobilisations) * signe);
            m.credit(&compte_due, Tiers::AUCUN, None, &libelle_auto, due * signe);
        }
    }
    let echeance: Option<String> = conn.query_row("SELECT date_echeance FROM echeances_fournisseurs WHERE document_id = ?1", [id], |r| r.get(0)).optional()?;
    m.credit(&compte_fournisseur, Tiers::fournisseur(d.fournisseur_id), echeance.as_deref(), &libelle, d.total_ttc * signe);
    if m.solde() != 0 {
        let ecart = format!("{:.2}", m.solde() as f64 / 100.0);
        return Ok(Err(if d.avoir {
            tr!("Avoir fournisseur {numero} : écriture déséquilibrée de {ecart} € ; vérifiez les totaux du document.", numero = d.numero, ecart = ecart)
        } else {
            tr!("Facture fournisseur {numero} : écriture déséquilibrée de {ecart} € ; vérifiez les totaux du document.", numero = d.numero, ecart = ecart)
        }));
    }
    Ok(Ok(vec![EcritureCalculee {
        cle: format!("achat:{id}"),
        journal: ctx.journal_achats.clone(),
        date: d.date.clone(),
        piece_ref: d.numero.clone(),
        libelle,
        lignes: m.en_lignes(),
    }]))
}
