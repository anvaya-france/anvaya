//! Facturation d'un contrat (devis ou commande) : ce qui est déjà facturé, ce qui reste,
//! le mode de facturation, les acomptes à déduire, et les montants des lignes d'une facture
//! (acompte, situation, solde, déductions) calculés par le serveur.
//!
//! Rien n'est enregistré à part : tout se recalcule à partir des lignes de factures qui pointent
//! vers les lignes du contrat (`ligne_pilote_id`). Une facture annulée par un avoir d'annulation
//! émis ne compte plus ; un avoir partiel ne change pas ce qui reste à facturer. Les brouillons
//! réservent (comme les bons de livraison en préparation).

use std::collections::HashMap;

use rusqlite::{params, Connection};
use serde::Serialize;

use super::model::{DocumentDetail, Ligne, SaisieDocument, SaisieLigne, SuiviFacture};
use super::rattachement::{self, Rattachement};
use super::suivi::livrable_sql;
use super::{Etat, NatureAvoir, NatureFacture, TypeDocument};
use crate::commun::calcul::{self, pourcentage_de, repartir_au_prorata, EcoAvoir, LigneCalcul, RemiseGlobale, TypeLigne, CENT_POUR_CENT};
use crate::commun::format;
use crate::error::{AppError, Resultat};
use crate::i18n::{langue_interface, Langue};
use crate::tr;

/// Condition SQL : la facture `d` n'est pas annulée par un avoir d'annulation émis.
pub(crate) fn non_annulee_sql(d: &str) -> String {
    format!(
        "NOT EXISTS (SELECT 1 FROM documents_vente a WHERE a.facture_origine_id = {d}.id
                       AND a.nature_avoir = 'annulation' AND a.etat = 'emis')"
    )
}

/// Comment le contrat est facturé : rien encore, aux quantités, ou à l'avancement (situations).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModeFacturation {
    #[default]
    Libre,
    Quantites,
    Avancement,
}

/// Une ligne chiffrée du contrat et ce qui en est déjà facturé (hors document exclu).
#[derive(Debug, Clone)]
pub struct LigneContrat {
    pub id: i64,
    pub quantite: i64,
    pub total_ht: i64,
    pub livrable: bool,
    pub livre: i64,
    pub qte_emise: i64,
    pub qte_brouillon: i64,
    pub ht_emis: i64,
    pub ht_brouillon: i64,
    pub avancement_emis: Option<i64>,
    /// Éco-contribution : elle suit sa ligne (quantité déduite), ne reste jamais à facturer seule.
    pub derivee: bool,
}

/// Ligne de TVA d'une facture d'acompte émise, à déduire sur la facture finale.
#[derive(Debug, Clone)]
pub struct AcompteADeduire {
    pub facture_id: i64,
    pub numero: String,
    pub date: String,
    pub taux_tva_id: Option<i64>,
    pub libelle: Option<String>,
    pub ht: i64,
    pub tva: i64,
    /// Facture (non annulée) qui la déduit déjà.
    pub deduit_par: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct EtatFacturation {
    pub cloturee: bool,
    pub mode: ModeFacturation,
    pub lignes: Vec<LigneContrat>,
    pub acomptes: Vec<AcompteADeduire>,
    /// Acomptes (émis et brouillons non annulés, hors document exclu), TTC.
    pub acomptes_ttc: i64,
    pub solde_existant: bool,
    /// Plus grand numéro de situation déjà attribué (annulées comprises).
    pub derniere_situation: i64,
}

impl LigneContrat {
    /// Quantité facturable : la commande, ou ce qui a été livré si la commande est clôturée.
    fn quantite_facturable(&self, cloturee: bool) -> i64 {
        if cloturee && self.livrable {
            self.quantite.min(self.livre)
        } else {
            self.quantite
        }
    }
}

impl EtatFacturation {
    pub fn ligne(&self, id: i64) -> Option<&LigneContrat> {
        self.lignes.iter().find(|l| l.id == id)
    }

    /// Quantité encore disponible pour une facture aux quantités.
    pub fn disponible(&self, l: &LigneContrat) -> i64 {
        l.quantite_facturable(self.cloturee) - l.qte_emise - l.qte_brouillon
    }

    /// Reste-t-il quelque chose à facturer (hors acomptes) ? L'éco-contribution suit sa ligne.
    pub fn a_facturer(&self) -> bool {
        let mut lignes = self.lignes.iter().filter(|l| !l.derivee);
        match self.mode {
            ModeFacturation::Avancement => lignes.any(|l| l.ht_emis + l.ht_brouillon < l.total_ht),
            _ => lignes.any(|l| self.disponible(l) > 0),
        }
    }

    pub fn acomptes_a_deduire(&self) -> impl Iterator<Item = &AcompteADeduire> {
        self.acomptes.iter().filter(|a| a.deduit_par.is_none())
    }
}

/// État de facturation d'un contrat ; `exclure` : la facture en cours d'enregistrement.
pub fn du_contrat(conn: &Connection, contrat_id: i64, exclure: Option<i64>) -> Resultat<EtatFacturation> {
    let etat: Etat = conn.query_row("SELECT etat FROM documents_vente WHERE id = ?1", [contrat_id], |r| r.get(0))?;
    let sql = format!(
        "SELECT c.id, c.quantite, coalesce(c.total_ht, 0), {livrable},
                coalesce(sum(CASE WHEN d.type = 'bon_livraison' AND d.etat = 'valide' THEN x.quantite END), 0),
                coalesce(sum(CASE WHEN d.type = 'facture' AND d.etat = 'emis' AND x.avancement IS NULL THEN x.quantite END), 0),
                coalesce(sum(CASE WHEN d.type = 'facture' AND d.etat = 'brouillon' AND x.avancement IS NULL THEN x.quantite END), 0),
                coalesce(sum(CASE WHEN d.type = 'facture' AND d.etat = 'emis' THEN x.total_ht END), 0),
                coalesce(sum(CASE WHEN d.type = 'facture' AND d.etat = 'brouillon' THEN x.total_ht END), 0),
                max(CASE WHEN d.type = 'facture' AND d.etat = 'emis' THEN x.avancement END),
                coalesce(sum(CASE WHEN d.type = 'facture' AND x.avancement IS NOT NULL THEN 1 ELSE 0 END), 0),
                coalesce(sum(CASE WHEN d.type = 'facture' AND x.avancement IS NULL THEN 1 ELSE 0 END), 0),
                coalesce(c.rattachement, '') = 'eco_contribution'
           FROM documents_vente_lignes c
           LEFT JOIN documents_vente_lignes x ON x.ligne_pilote_id = c.id AND x.document_id IS NOT ?2
           LEFT JOIN documents_vente d ON d.id = x.document_id AND d.type IN ('facture', 'bon_livraison')
                                       AND {non_annulee}
          WHERE c.document_id = ?1 AND c.type IN ('article', 'libre')
          GROUP BY c.id
          ORDER BY c.ordre",
        livrable = livrable_sql("c"),
        non_annulee = non_annulee_sql("d"),
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut avancements = 0;
    let mut quantites = 0;
    let lignes = stmt
        .query_map(params![contrat_id, exclure], |r| {
            Ok((
                LigneContrat {
                    id: r.get(0)?,
                    quantite: r.get(1)?,
                    total_ht: r.get(2)?,
                    livrable: r.get(3)?,
                    livre: r.get(4)?,
                    qte_emise: r.get(5)?,
                    qte_brouillon: r.get(6)?,
                    ht_emis: r.get(7)?,
                    ht_brouillon: r.get(8)?,
                    avancement_emis: r.get(9)?,
                    derivee: r.get(12)?,
                },
                r.get::<_, i64>(10)?,
                r.get::<_, i64>(11)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .map(|(l, a, q)| {
            avancements += a;
            quantites += q;
            l
        })
        .collect();
    let mode = if avancements > 0 {
        ModeFacturation::Avancement
    } else if quantites > 0 {
        ModeFacturation::Quantites
    } else {
        ModeFacturation::Libre
    };

    let sql = format!(
        "SELECT f.id, f.numero, f.date, t.taux_tva_id, t.libelle, t.net_ht, t.tva,
                (SELECT x.document_id FROM documents_vente_lignes x JOIN documents_vente g ON g.id = x.document_id
                  WHERE x.document_deduit_id = f.id AND x.taux_tva_id IS t.taux_tva_id AND g.type = 'facture'
                    AND g.id IS NOT ?2 AND {non_annulee_g}
                  LIMIT 1)
           FROM documents_vente f JOIN documents_vente_tva t ON t.document_id = f.id
          WHERE f.contrat_id = ?1 AND f.type = 'facture' AND f.nature = 'acompte' AND f.etat = 'emis' AND {non_annulee_f}
          ORDER BY f.date, f.id, t.ordre",
        non_annulee_g = non_annulee_sql("g"),
        non_annulee_f = non_annulee_sql("f"),
    );
    let mut stmt = conn.prepare(&sql)?;
    let acomptes = stmt
        .query_map(params![contrat_id, exclure], |r| {
            Ok(AcompteADeduire {
                facture_id: r.get(0)?,
                numero: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                date: r.get(2)?,
                taux_tva_id: r.get(3)?,
                libelle: r.get(4)?,
                ht: r.get(5)?,
                tva: r.get(6)?,
                deduit_par: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let (acomptes_ttc, solde_existant, derniere_situation): (i64, bool, i64) = conn.query_row(
        &format!(
            "SELECT coalesce(sum(CASE WHEN f.nature = 'acompte' THEN f.total_ttc END), 0),
                    coalesce(max(f.nature = 'solde'), 0),
                    (SELECT coalesce(max(s.situation_numero), 0) FROM documents_vente s WHERE s.contrat_id = ?1 AND s.type = 'facture')
               FROM documents_vente f
              WHERE f.contrat_id = ?1 AND f.type = 'facture' AND f.id IS NOT ?2 AND {}",
            non_annulee_sql("f")
        ),
        params![contrat_id, exclure],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    Ok(EtatFacturation {
        cloturee: etat == Etat::Cloturee,
        mode,
        lignes,
        acomptes,
        acomptes_ttc,
        solde_existant,
        derniere_situation,
    })
}

fn erreur<T>(champ: impl Into<String>, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

/// Quantité citée dans un message d'écran.
fn qte(q: i64) -> String {
    format::quantite(langue_interface(), q)
}

/// Montant HT de la situation `situation_numero` déjà porté par les brouillons antérieurs, par ligne pilotée.
fn brouillons_anterieurs(conn: &Connection, contrat_id: i64, situation: i64) -> Resultat<HashMap<i64, (i64, i64)>> {
    let mut stmt = conn.prepare(
        "SELECT x.ligne_pilote_id, coalesce(sum(x.montant), 0), max(x.avancement)
           FROM documents_vente_lignes x JOIN documents_vente d ON d.id = x.document_id
          WHERE d.contrat_id = ?1 AND d.type = 'facture' AND d.etat = 'brouillon'
            AND d.situation_numero < ?2 AND x.avancement IS NOT NULL
          GROUP BY x.ligne_pilote_id",
    )?;
    let carte = stmt
        .query_map(params![contrat_id, situation], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    Ok(carte)
}

/// Désignation d'une ligne d'acompte, dans la langue de la facture : « Acompte de 30 % sur
/// devis D2026-0001 (TVA 20 %) ». `taux` : libellé du taux (texte du référentiel des taux).
fn designation_acompte(langue: Langue, contrat: &DocumentDetail, pourcent: Option<i64>, taux: &str) -> String {
    let numero = contrat.numero.clone().unwrap_or_default();
    let devis = contrat.type_document == TypeDocument::Devis;
    match (pourcent.map(|p| format::pourcent(langue, p)), devis) {
        (Some(p), true) => tr!(langue; "Acompte de {pourcent} sur devis {numero} ({taux})", pourcent = p, numero = numero, taux = taux),
        (Some(p), false) => tr!(langue; "Acompte de {pourcent} sur commande {numero} ({taux})", pourcent = p, numero = numero, taux = taux),
        (None, true) => tr!(langue; "Acompte sur devis {numero} ({taux})", numero = numero, taux = taux),
        (None, false) => tr!(langue; "Acompte sur commande {numero} ({taux})", numero = numero, taux = taux),
    }
}

/// Lignes d'une facture d'acompte : une ligne par taux de TVA du contrat, désignées dans la
/// langue de la facture (`langue`).
/// Pourcentage : HT = pourcentage du net HT du taux. Montant TTC fixe : réparti au prorata
/// du TTC de chaque taux, puis HT recherché pour retomber exactement sur ce TTC (±1 centime).
pub fn lignes_acompte(langue: Langue, contrat: &DocumentDetail, pourcent: Option<i64>, montant_ttc: Option<i64>) -> Resultat<Vec<SaisieLigne>> {
    let taux: Vec<_> = contrat.tva.iter().filter(|t| t.net_ht != 0).collect();
    if taux.is_empty() {
        return erreur("lignes", tr!("Le contrat n'a aucun montant : pas d'acompte possible."));
    }
    let hts: Vec<i64> = match (pourcent, montant_ttc) {
        (Some(p), _) => {
            if !(1..=CENT_POUR_CENT).contains(&p) {
                return erreur("acomptePourcent", tr!("L'acompte va de 0,01 à 100 %."));
            }
            taux.iter().map(|t| pourcentage_de(t.net_ht, p)).collect()
        }
        (None, Some(m)) => {
            if m > contrat.totaux.total_ttc {
                return erreur("acompteMontantTtc", tr!("L'acompte dépasse le total TTC du contrat."));
            }
            hts_acompte(m, &taux.iter().map(|t| (t.net_ht + t.tva, t.taux_tva)).collect::<Vec<_>>())
        }
        (None, None) => return erreur("acomptePourcent", tr!("Indiquez le pourcentage ou le montant de l'acompte.")),
    };
    Ok(taux
        .iter()
        .zip(hts)
        .map(|(t, ht)| SaisieLigne {
            type_ligne: TypeLigne::Libre,
            designation: designation_acompte(langue, contrat, pourcent, t.libelle.as_deref().unwrap_or_default()),
            quantite: 1000,
            prix_unitaire: ht * 100,
            taux_tva_id: t.taux_tva_id,
            montant: Some(ht),
            taux_tva_fige: true,
            ..Default::default()
        })
        .collect())
}

/// Acompte d'un montant TTC fixe (règle 11 de docs/calculs.md) : réparti au prorata du TTC de
/// chaque taux (`(ttc, taux)`), puis HT de chaque part retrouvé par `ht_pour_ttc`.
pub fn hts_acompte(montant_ttc: i64, taux: &[(i64, i64)]) -> Vec<i64> {
    let ttcs = repartir_au_prorata(montant_ttc, &taux.iter().map(|t| t.0).collect::<Vec<_>>());
    ttcs.iter().zip(taux).map(|(&ttc, t)| ht_pour_ttc(ttc, t.1)).collect()
}

/// HT dont le TTC (HT + TVA arrondie) vaut `ttc`, au centime près si aucun ne tombe juste.
pub fn ht_pour_ttc(ttc: i64, taux: i64) -> i64 {
    let approche = calcul::diviser_arrondi(ttc as i128 * CENT_POUR_CENT as i128, (CENT_POUR_CENT + taux) as i128) as i64;
    [approche, approche - 1, approche + 1]
        .into_iter()
        .find(|ht| ht + pourcentage_de(*ht, taux) == ttc)
        .unwrap_or(approche)
}

/// Lignes de déduction des acomptes (montants négatifs repris de chaque facture d'acompte),
/// désignées dans la langue de la facture (`langue`).
pub fn lignes_deduction(langue: Langue, acomptes: &[&AcompteADeduire]) -> Vec<SaisieLigne> {
    acomptes
        .iter()
        .map(|a| SaisieLigne {
            type_ligne: TypeLigne::Deduction,
            designation: match a.libelle.as_deref() {
                Some(taux) => tr!(
                    langue;
                    "Déduction de l'acompte {numero} du {date} ({taux})",
                    numero = a.numero,
                    date = format::date(langue, &a.date),
                    taux = taux
                ),
                None => tr!(langue; "Déduction de l'acompte {numero} du {date}", numero = a.numero, date = format::date(langue, &a.date)),
            },
            taux_tva_id: a.taux_tva_id,
            montant: Some(-a.ht),
            tva: Some(-a.tva),
            document_deduit_id: Some(a.facture_id),
            taux_tva_fige: true,
            ..Default::default()
        })
        .collect()
}

/// Calcule ce qui revient au serveur sur une facture issue d'un contrat (`s.contrat_id`) :
/// lignes d'acompte, montants de situation, contrôle des quantités, remise en montant,
/// déductions des acomptes sur la facture qui termine le contrat. `id` : la facture enregistrée.
pub fn completer(conn: &Connection, s: &mut SaisieDocument, id: Option<i64>) -> Resultat<()> {
    let Some(contrat_id) = s.contrat_id else { return Ok(()) };
    let e = du_contrat(conn, contrat_id, id)?;
    let contrat = super::repo::lire(conn, contrat_id)?;

    if s.nature == NatureFacture::Acompte {
        let anciennes: Vec<(Option<i64>, Option<i64>)> = s.lignes.iter().map(|l| (l.taux_tva_id, l.id)).collect();
        let mut lignes = lignes_acompte(s.langue, &contrat, s.acompte_pourcent.filter(|_| s.acompte_montant_ttc.is_none()), s.acompte_montant_ttc)?;
        for l in &mut lignes {
            // Garder l'identifiant de la ligne du même taux : un enregistrement sans changement n'écrit rien.
            l.id = anciennes.iter().find(|(t, _)| *t == l.taux_tva_id).and_then(|(_, id)| *id);
        }
        let ttc: i64 = lignes
            .iter()
            .map(|l| {
                let taux = contrat.tva.iter().find(|t| t.taux_tva_id == l.taux_tva_id).map_or(0, |t| t.taux_tva);
                l.montant.unwrap_or(0) + pourcentage_de(l.montant.unwrap_or(0), taux)
            })
            .sum();
        if e.acomptes_ttc + ttc > contrat.totaux.total_ttc {
            return erreur("acomptePourcent", tr!("Les acomptes dépasseraient le total TTC du contrat."));
        }
        s.lignes = lignes;
        s.remise_globale = RemiseGlobale::Aucune;
        s.retenue_pourcent = 0;
        return Ok(());
    }

    let situation = s.nature == NatureFacture::Situation || (s.nature == NatureFacture::Solde && e.mode == ModeFacturation::Avancement);
    let anterieurs = match s.situation_numero {
        Some(n) if situation => brouillons_anterieurs(conn, contrat_id, n)?,
        _ => HashMap::new(),
    };
    let mut termine = s.nature == NatureFacture::Solde;
    let mut reste_total = 0i64;
    let mut quantites_facture: HashMap<i64, i64> = HashMap::new();
    for (i, l) in s.lignes.iter_mut().enumerate() {
        let Some(pilote) = l.ligne_pilote_id else { continue };
        let Some(c) = e.ligne(pilote) else { continue };
        let numero = i + 1;
        if situation {
            let (deja_brouillons, avancement_brouillons) = anterieurs.get(&pilote).copied().unwrap_or((0, 0));
            let precedent = c.avancement_emis.unwrap_or(0).max(avancement_brouillons);
            let avancement = if s.nature == NatureFacture::Solde { CENT_POUR_CENT } else { l.avancement.unwrap_or(precedent) };
            if avancement < precedent {
                return erreur(
                    format!("lignes.{i}.avancement"),
                    tr!(
                        "Ligne {numero} : l'avancement cumulé ne peut pas baisser ({avancement} déjà facturés).",
                        numero = numero,
                        avancement = format::pourcent(langue_interface(), precedent)
                    ),
                );
            }
            l.avancement = Some(avancement);
            l.montant = Some(calcul::montant_situation(c.total_ht, avancement, c.ht_emis + deja_brouillons));
            // La ligne garde les quantité, prix et remise du marché : son propre total est le marché,
            // ce qui permet de relire les colonnes de la situation sur la facture émise.
            if let Some(m) = contrat.lignes.iter().find(|x| x.id == pilote) {
                l.quantite = m.quantite;
                l.prix_unitaire = m.prix_unitaire;
                l.remise = m.remise;
            }
        } else {
            l.avancement = None;
            l.montant = None;
            if c.derivee {
                // Éco-contribution : sa quantité suit sa ligne (rattachement::aligner).
                continue;
            }
            let disponible = e.disponible(c);
            let deja = *quantites_facture.get(&pilote).unwrap_or(&0);
            if l.quantite + deja > disponible {
                return erreur(
                    format!("lignes.{i}.quantite"),
                    tr!(
                        "Ligne {numero} : {quantite} au plus restent à facturer.",
                        numero = numero,
                        quantite = qte((disponible - deja).max(0))
                    ),
                );
            }
            *quantites_facture.entry(pilote).or_default() += l.quantite;
        }
    }
    if situation {
        termine = termine || s.lignes.iter().filter(|l| l.ligne_pilote_id.is_some()).all(|l| l.avancement == Some(CENT_POUR_CENT));
    } else {
        // Ce qui reste et compte : les lignes chiffrées (ni éco-contribution, ni lignes à 0 € comme
        // des unités offertes, qui ne retiennent pas la déduction des acomptes).
        for c in e.lignes.iter().filter(|c| !c.derivee && c.total_ht != 0) {
            reste_total += (e.disponible(c) - quantites_facture.get(&c.id).copied().unwrap_or(0)).max(0);
        }
        termine = termine || reste_total == 0;
    }

    // Remise globale en montant du contrat : au prorata du brut remisable facturé (hors
    // éco-contribution, jamais remisée), le reste sur la dernière facture.
    let remisable_contrat = contrat.totaux.total_brut_ht - contrat.totaux.eco_contribution_ht;
    s.remise_globale = match contrat.remise_globale {
        RemiseGlobale::Montant(m) if remisable_contrat > 0 => {
            let brut: i64 = s
                .lignes
                .iter()
                .filter(|l| l.type_ligne.a_un_montant() && l.rattachement != Some(Rattachement::EcoContribution))
                .map(|l| calcul::total_ligne(&LigneCalcul { quantite: l.quantite, prix_unitaire: l.prix_unitaire, remise: l.remise, montant: l.montant, ..Default::default() }))
                .sum();
            let deja: i64 = conn.query_row(
                &format!(
                    "SELECT coalesce(sum(f.remise_ht), 0) FROM documents_vente f
                      WHERE f.contrat_id = ?1 AND f.type = 'facture' AND f.nature <> 'acompte' AND f.id IS NOT ?2 AND {}",
                    non_annulee_sql("f")
                ),
                params![contrat_id, id],
                |r| r.get(0),
            )?;
            let part = if termine { m - deja } else { calcul::diviser_arrondi(m as i128 * brut as i128, remisable_contrat as i128) as i64 };
            RemiseGlobale::Montant(part.clamp(0, brut.max(0)))
        }
        RemiseGlobale::Montant(_) => RemiseGlobale::Aucune,
        autre => autre,
    };

    // Déductions : la facture qui termine le contrat déduit tous les acomptes non encore déduits.
    let gardees: Vec<SaisieLigne> = s.lignes.iter().filter(|l| l.type_ligne == TypeLigne::Deduction).cloned().collect();
    s.lignes = rattachement::retenir(std::mem::take(&mut s.lignes), |l| l.type_ligne != TypeLigne::Deduction);
    if termine {
        let a_deduire: Vec<&AcompteADeduire> = e.acomptes_a_deduire().collect();
        for mut d in lignes_deduction(s.langue, &a_deduire) {
            d.id = gardees
                .iter()
                .find(|g| g.document_deduit_id == d.document_deduit_id && g.taux_tva_id == d.taux_tva_id)
                .and_then(|g| g.id);
            s.lignes.push(d);
        }
    }
    Ok(())
}

/// Avoir : l'éco-contribution d'un avoir partiel suit ce qui est crédité (règle 14 de
/// docs/calculs.md) ; chaque ligne reprise d'une facture ne crédite pas plus que ce qui reste à
/// créditer sur cette ligne (avoirs émis et autres brouillons), en montant, ou en quantité pour
/// une ligne à 0 € (unités offertes) ; un avoir ne reprend que des lignes de la facture.
pub fn completer_avoir(conn: &Connection, s: &mut SaisieDocument, id: Option<i64>) -> Resultat<()> {
    let Some(facture) = s.facture_origine_id else { return erreur("factureOrigineId", tr!("Un avoir se crée depuis une facture émise.")) };
    let credite = credite_par_ligne(conn, facture, id)?;
    let lignes_facture = lignes_par_id(conn, facture)?;
    if s.nature_avoir == Some(NatureAvoir::Partiel) {
        for i in 0..s.lignes.len() {
            let l = &s.lignes[i];
            let (Some(Rattachement::EcoContribution), Some(a)) = (l.rattachement, l.rattachee_a) else { continue };
            let (Some(src_e), Some(ancre)) = (l.ligne_source_id, s.lignes.get(a)) else { continue };
            let (Some(se), Some(sa)) = (lignes_facture.get(&src_e), ancre.ligne_source_id.and_then(|x| lignes_facture.get(&x))) else { continue };
            let offertes: i64 = s
                .lignes
                .iter()
                .filter(|x| x.rattachee_a == Some(a) && x.rattachement == Some(Rattachement::QuantiteOfferte))
                .map(|x| x.quantite)
                .sum();
            let (quantite, prix) = calcul::eco_creditee(&EcoAvoir {
                quantite: ancre.quantite,
                prix_unitaire: ancre.prix_unitaire,
                remise: ancre.remise,
                source_quantite: sa.quantite,
                source_prix: sa.prix_unitaire,
                source_remise: sa.remise,
                source_total: sa.total,
                offertes,
                eco_prix: se.prix_unitaire,
                eco_total: se.total,
                eco_forfait: se.montant.is_some(),
                eco_restant: se.total - credite.get(&src_e).map_or(0, |c| c.ht),
            });
            let l = &mut s.lignes[i];
            l.quantite = quantite;
            l.prix_unitaire = prix;
            l.remise = 0;
            l.cout_unitaire = Some(prix);
        }
    }
    let mut quantites: HashMap<i64, i64> = HashMap::new();
    for (i, l) in s.lignes.iter().enumerate() {
        if !(l.type_ligne.a_un_montant() || l.type_ligne == TypeLigne::Deduction) {
            continue;
        }
        let Some(source) = l.ligne_source_id.and_then(|src| lignes_facture.get(&src)) else {
            return erreur(
                format!("lignes.{i}"),
                tr!("Ligne {numero} : un avoir ne reprend que des lignes de la facture.", numero = i + 1),
            );
        };
        if l.type_ligne == TypeLigne::Deduction {
            continue;
        }
        let deja = credite.get(&l.ligne_source_id.unwrap_or_default()).copied().unwrap_or_default();
        let montant = calcul::total_ligne(&LigneCalcul { quantite: l.quantite, prix_unitaire: l.prix_unitaire, remise: l.remise, montant: l.montant, ..Default::default() });
        let maximum = source.total - deja.ht;
        if montant < 0 || montant > maximum {
            return erreur(
                format!("lignes.{i}.quantite"),
                tr!(
                    "Ligne {numero} : {montant} HT au plus restent à créditer.",
                    numero = i + 1,
                    montant = format::euros(langue_interface(), maximum.max(0))
                ),
            );
        }
        if source.total == 0 && source.quantite > 0 && s.nature_avoir == Some(NatureAvoir::Partiel) {
            // Ligne à 0 € (unités offertes) : plafonnée en quantité.
            let cumul = quantites.entry(l.ligne_source_id.unwrap_or_default()).or_default();
            *cumul += l.quantite;
            let reste = source.quantite - deja.quantite;
            if l.quantite < 0 || *cumul > reste {
                return erreur(
                    format!("lignes.{i}.quantite"),
                    tr!(
                        "Ligne {numero} : {quantite} au plus restent à créditer.",
                        numero = i + 1,
                        quantite = qte((reste - (*cumul - l.quantite)).max(0))
                    ),
                );
            }
        }
    }
    Ok(())
}

/// Ce qu'une ligne de facture a déjà reçu en avoirs : montant HT et quantité.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Credite {
    pub ht: i64,
    pub quantite: i64,
}

/// Déjà crédité par ligne de facture (avoirs émis et brouillons, hors `exclure`).
pub fn credite_par_ligne(conn: &Connection, facture: i64, exclure: Option<i64>) -> Resultat<HashMap<i64, Credite>> {
    let mut stmt = conn.prepare(
        "SELECT x.ligne_source_id, coalesce(sum(x.total_ht), 0), coalesce(sum(x.quantite), 0)
           FROM documents_vente_lignes x JOIN documents_vente a ON a.id = x.document_id
          WHERE a.type = 'avoir' AND a.facture_origine_id = ?1 AND a.id IS NOT ?2 AND x.ligne_source_id IS NOT NULL
          GROUP BY x.ligne_source_id",
    )?;
    let carte = stmt
        .query_map(params![facture, exclure], |r| Ok((r.get(0)?, Credite { ht: r.get(1)?, quantite: r.get(2)? })))?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    Ok(carte)
}

/// Ligne d'une facture, vue d'un avoir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LigneFacturee {
    pub total: i64,
    pub quantite: i64,
    pub prix_unitaire: i64,
    pub remise: i64,
    pub montant: Option<i64>,
}

/// Lignes d'une facture, par identifiant.
fn lignes_par_id(conn: &Connection, facture: i64) -> Resultat<HashMap<i64, LigneFacturee>> {
    let mut stmt = conn.prepare(
        "SELECT id, coalesce(total_ht, 0), quantite, prix_unitaire, remise, montant FROM documents_vente_lignes WHERE document_id = ?1",
    )?;
    let carte = stmt
        .query_map([facture], |r| {
            Ok((
                r.get(0)?,
                LigneFacturee { total: r.get(1)?, quantite: r.get(2)?, prix_unitaire: r.get(3)?, remise: r.get(4)?, montant: r.get(5)? },
            ))
        })?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    Ok(carte)
}

/// Colonnes d'une ligne de situation, relues sur la ligne elle-même (marché = quantité × prix
/// × remise du contrat, recopiés sur la ligne) : une situation émise se réimprime à l'identique,
/// quelles que soient les situations émises après elle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SituationLigne {
    pub marche: i64,
    pub avancement: i64,
    pub cumul: i64,
    pub deja: i64,
    pub montant: i64,
}

pub fn situation_de_ligne(l: &Ligne) -> Option<SituationLigne> {
    let (avancement, montant) = (l.avancement?, l.montant?);
    let marche = calcul::total_ligne(&calcul::LigneCalcul {
        type_ligne: l.type_ligne,
        quantite: l.quantite,
        prix_unitaire: l.prix_unitaire,
        remise: l.remise,
        ..Default::default()
    });
    let cumul = pourcentage_de(marche, avancement);
    Some(SituationLigne { marche, avancement, cumul, deja: cumul - montant, montant })
}

/// Suivi des lignes d'une facture (par rapport au contrat) ou d'un avoir (par rapport à la facture).
pub fn suivi_document(conn: &Connection, d: &DocumentDetail) -> Resultat<Vec<SuiviFacture>> {
    match d.type_document {
        TypeDocument::Facture if d.etat == Etat::Emis => {
            // Facture émise : ce qu'elle a facturé, figé sur ses lignes (pas l'état actuel du contrat).
            Ok(d.lignes
                .iter()
                .filter_map(|l| {
                    let s = situation_de_ligne(l)?;
                    Some(SuiviFacture {
                        ligne_id: l.id,
                        reference: s.marche,
                        quantite_reference: l.quantite,
                        montant_deja: s.deja,
                        quantite_deja: 0,
                        avancement_precedent: None,
                        quantite_max: 0,
                        montant_max: s.marche - s.cumul,
                        ..SuiviFacture::default()
                    })
                })
                .collect())
        }
        TypeDocument::Facture => {
            let Some(contrat) = d.contrat_id else { return Ok(Vec::new()) };
            let e = du_contrat(conn, contrat, Some(d.id))?;
            let anterieurs = match d.situation_numero {
                Some(n) if d.etat == Etat::Brouillon => brouillons_anterieurs(conn, contrat, n)?,
                _ => HashMap::new(),
            };
            Ok(d.lignes
                .iter()
                .filter_map(|l| {
                    let c = e.ligne(l.ligne_pilote_id?)?;
                    let (montant_brouillons, avancement_brouillons) = anterieurs.get(&c.id).copied().unwrap_or((0, 0));
                    let deja_qte = c.qte_emise + c.qte_brouillon;
                    Some(SuiviFacture {
                        ligne_id: l.id,
                        reference: c.total_ht,
                        quantite_reference: c.quantite,
                        montant_deja: c.ht_emis + montant_brouillons,
                        quantite_deja: deja_qte,
                        avancement_precedent: Some(c.avancement_emis.unwrap_or(0).max(avancement_brouillons)),
                        quantite_max: c.quantite_facturable(e.cloturee) - deja_qte,
                        montant_max: c.total_ht - c.ht_emis - montant_brouillons,
                        ..SuiviFacture::default()
                    })
                })
                .collect())
        }
        TypeDocument::Avoir => {
            let Some(facture) = d.facture_origine_id else { return Ok(Vec::new()) };
            let credite = credite_par_ligne(conn, facture, Some(d.id))?;
            let lignes = lignes_par_id(conn, facture)?;
            Ok(d.lignes
                .iter()
                .filter_map(|l| {
                    let source = l.ligne_source_id?;
                    let f = *lignes.get(&source)?;
                    let deja = credite.get(&source).copied().unwrap_or_default();
                    // Ligne à 0 € (unités offertes) : suivie en quantité.
                    let en_quantite = f.total == 0 && f.quantite > 0;
                    Some(SuiviFacture {
                        ligne_id: l.id,
                        reference: f.total,
                        quantite_reference: f.quantite,
                        montant_deja: deja.ht,
                        quantite_deja: if en_quantite { deja.quantite } else { 0 },
                        avancement_precedent: None,
                        quantite_max: if en_quantite { f.quantite - deja.quantite } else { f.quantite },
                        montant_max: f.total - deja.ht,
                        prix_reference: Some(f.prix_unitaire),
                        remise_reference: Some(f.remise),
                        forfait: f.montant.is_some(),
                    })
                })
                .collect())
        }
        _ => Ok(Vec::new()),
    }
}

/// Après tout changement sur les factures d'un contrat : les brouillons sont réenregistrés dans
/// l'ordre (situations cumulées, déductions, quantités), les situations en brouillon renumérotées.
pub fn actualiser_brouillons(tx: &rusqlite::Transaction<'_>, contrat_id: i64) -> Resultat<()> {
    // Renumérotation : les brouillons suivent la dernière situation émise, sans trou.
    let emise: i64 = tx.query_row(
        "SELECT coalesce(max(situation_numero), 0) FROM documents_vente
          WHERE contrat_id = ?1 AND type = 'facture' AND etat = 'emis'",
        [contrat_id],
        |r| r.get(0),
    )?;
    let mut stmt = tx.prepare(
        "SELECT id, situation_numero FROM documents_vente
          WHERE contrat_id = ?1 AND type = 'facture' AND etat = 'brouillon' AND situation_numero IS NOT NULL
          ORDER BY situation_numero",
    )?;
    let brouillons: Vec<(i64, i64)> = stmt.query_map([contrat_id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    drop(stmt);
    for (rang, (id, numero)) in brouillons.iter().enumerate() {
        let attendu = emise + rang as i64 + 1;
        if *numero != attendu {
            tx.execute("UPDATE documents_vente SET situation_numero = ?1 WHERE id = ?2", params![attendu, id])?;
        }
    }
    let mut stmt = tx.prepare(
        "SELECT id FROM documents_vente WHERE contrat_id = ?1 AND type = 'facture' AND etat = 'brouillon'
          ORDER BY coalesce(situation_numero, 1000000), id",
    )?;
    let ids: Vec<i64> = stmt.query_map([contrat_id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    drop(stmt);
    for id in ids {
        super::repo::reenregistrer(tx, id)?;
    }
    Ok(())
}

/// Ce qui attend une facture (« + Nouveau › Facture ») : bons de livraison validés non facturés
/// (sauf si leur commande est déjà facturée par ailleurs) et devis ou commandes à facturer.
pub fn a_facturer(conn: &Connection) -> Resultat<super::model::AFacturer> {
    use super::model::{AFacturer, BonAFacturer, ContratAFacturer};
    use super::Action;
    let sql = format!(
        "SELECT d.id, d.numero, d.date, d.client_id, d.client_nom, d.total_ht,
                (SELECT c.numero FROM liens_documents l JOIN documents_vente c ON c.id = l.source_id
                  WHERE l.cible_type = 'bon_livraison' AND l.cible_id = d.id AND l.source_type = 'commande_client' LIMIT 1),
                (SELECT l.source_id FROM liens_documents l
                  WHERE l.cible_type = 'bon_livraison' AND l.cible_id = d.id AND l.source_type = 'commande_client' LIMIT 1)
           FROM documents_vente d
          WHERE d.type = 'bon_livraison' AND d.etat = 'valide'
            AND NOT EXISTS (SELECT 1 FROM liens_documents l JOIN documents_vente f ON f.id = l.cible_id
                             WHERE l.source_type = 'bon_livraison' AND l.source_id = d.id AND l.cible_type = 'facture'
                               AND {})
          ORDER BY d.client_nom, d.date, d.id",
        non_annulee_sql("f")
    );
    let mut stmt = conn.prepare(&sql)?;
    let candidats = stmt
        .query_map([], |r| {
            Ok((
                BonAFacturer {
                    id: r.get(0)?,
                    numero: r.get(1)?,
                    date: r.get(2)?,
                    client_id: r.get(3)?,
                    client_nom: r.get(4)?,
                    commande: r.get(6)?,
                    total_ht: r.get(5)?,
                },
                r.get::<_, Option<i64>>(7)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut bons = Vec::new();
    let mut etats: HashMap<i64, EtatFacturation> = HashMap::new();
    for (bon, commande) in candidats {
        if let Some(c) = commande {
            if !etats.contains_key(&c) {
                etats.insert(c, du_contrat(conn, c, None)?);
            }
            let e = &etats[&c];
            // Commande à l'avancement, ou ses lignes déjà toutes facturées par ailleurs : rien à facturer.
            let pilotes: Vec<i64> = conn
                .prepare("SELECT ligne_pilote_id FROM documents_vente_lignes WHERE document_id = ?1 AND ligne_pilote_id IS NOT NULL")?
                .query_map([bon.id], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            if e.mode == ModeFacturation::Avancement || (!pilotes.is_empty() && pilotes.iter().all(|p| e.ligne(*p).is_none_or(|l| l.derivee || e.disponible(l) <= 0))) {
                continue;
            }
        }
        bons.push(bon);
    }

    let mut stmt = conn.prepare(
        "SELECT id FROM documents_vente
          WHERE (type = 'commande_client' AND etat IN ('en_cours', 'cloturee'))
             OR (type = 'devis' AND etat IN ('en_attente', 'accepte'))
          ORDER BY date DESC, id DESC",
    )?;
    let ids: Vec<i64> = stmt.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let mut contrats = Vec::new();
    for id in ids {
        let d = super::repo::lire(conn, id)?;
        let actions: Vec<Action> = d
            .actions
            .iter()
            .copied()
            .filter(|a| matches!(a, Action::Facturer | Action::FacturerAcompte | Action::FacturerSituation | Action::FacturerSolde))
            .collect();
        // Un devis encore en attente ne se propose pas : il s'accepte d'abord (ou depuis sa fiche).
        if actions.is_empty() || (d.type_document == TypeDocument::Devis && d.etat == Etat::EnAttente) {
            continue;
        }
        contrats.push(ContratAFacturer {
            id,
            type_document: d.type_document,
            numero: d.numero,
            date: d.date,
            client_nom: d.client_nom,
            objet: d.objet,
            total_ttc: d.totaux.total_ttc,
            actions,
        });
    }
    Ok(AFacturer { bons, contrats })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acompte_en_montant_retombe_sur_le_ttc() {
        // 390,60 € TTC à 20 % : HT 325,50 exactement.
        assert_eq!(ht_pour_ttc(39_060, 2000), 32_550);
        // 100,01 € à 5,5 % : 94,80 € HT donne 100,01 TTC (5,214 → 5,21).
        let ht = ht_pour_ttc(10_001, 550);
        assert_eq!(ht + pourcentage_de(ht, 550), 10_001);
    }

    /// Mêmes cas que le test TypeScript (fixtures/calcul/acomptes.json).
    #[test]
    fn acomptes_partages() {
        use crate::commun::calcul::vers_unites;
        let chemin = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/calcul/acomptes.json");
        let cas: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(chemin).unwrap()).unwrap();
        let montant = |v: &serde_json::Value| vers_unites(v.as_str().unwrap(), 2).unwrap();
        for c in &cas {
            let taux: Vec<(i64, i64)> = c["taux"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| (montant(&t["netHt"]) + montant(&t["tva"]), vers_unites(t["tauxTva"].as_str().unwrap(), 2).unwrap()))
                .collect();
            let attendu: Vec<i64> = c["attendu"].as_array().unwrap().iter().map(montant).collect();
            assert_eq!(hts_acompte(montant(&c["montantTtc"]), &taux), attendu, "{}", c["description"]);
        }
    }
}
