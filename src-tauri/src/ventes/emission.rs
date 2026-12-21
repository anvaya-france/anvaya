//! Émission d'une facture ou d'un avoir : numéro définitif sans trou, date contrôlée, échéances,
//! comptes de vente, mentions et identité de l'émetteur figées, puis passage à l'état « émis »
//! - dernière écriture de la transaction : les déclencheurs de la migration 0007 rendent ensuite
//! le document inaltérable (art. 242 nonies A, annexe II du CGI). Une correction passe par un avoir.

use chrono::{Datelike, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde_json::json;

use super::model::{DocumentDetail, SaisieDocument};
use super::repo::{self, aujourd_hui};
use super::suivi::livrable_sql;
use super::{facturation, Action, Etat, NatureFacture, TypeDocument};
use crate::catalogue;
use crate::commun::audit::{self, ActionAudit};
use crate::commun::calcul::TypeLigne;
use crate::commun::numerotation;
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::impression::{self, emetteur, facturx, fichiers, fichiers::Origine};
use crate::parametres::{exercices, reglements, societe};

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

fn date(texte: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(texte, "%Y-%m-%d").ok()
}

/// Échéance d'une facture datée `date` selon ses conditions de paiement (à réception sans condition).
pub fn echeance(conn: &Connection, condition_id: Option<i64>, date_facture: &str) -> Resultat<Option<String>> {
    let Some(d) = date(date_facture) else { return Ok(None) };
    let Some(id) = condition_id else { return Ok(Some(date_facture.to_string())) };
    let condition: Option<(i64, bool, Option<u32>)> = conn
        .query_row("SELECT jours, fin_de_mois, jour_du_mois FROM conditions_paiement WHERE id = ?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?;
    Ok(Some(match condition {
        Some((jours, fin_de_mois, jour)) => reglements::date_echeance(d, jours, fin_de_mois, jour).format("%Y-%m-%d").to_string(),
        None => date_facture.to_string(),
    }))
}

/// Retenue de garantie libérable un an après la date de la facture.
pub fn liberation_retenue(date_facture: &str) -> Option<String> {
    let d = date(date_facture)?;
    let suivante = d.with_year(d.year() + 1).or_else(|| NaiveDate::from_ymd_opt(d.year() + 1, d.month(), 28))?;
    Some(suivante.format("%Y-%m-%d").to_string())
}

/// Catégorie de l'opération déduite des lignes : biens (fournitures, produits, lignes libres
/// de marchandises), services (main-d'œuvre, prestations, sous-traitance, ouvrages), ou mixte.
/// L'éco-contribution suit sa ligne : elle ne compte pas.
pub fn categorie_operation(conn: &Connection, d: &DocumentDetail) -> Resultat<Option<String>> {
    if let Some(c) = &d.categorie_operation {
        return Ok(Some(c.clone()));
    }
    if let (TypeDocument::Avoir, Some(facture)) = (d.type_document, d.facture_origine_id) {
        let c: Option<String> =
            conn.query_row("SELECT categorie_operation FROM documents_vente WHERE id = ?1", [facture], |r| r.get(0)).optional()?.flatten();
        if c.is_some() {
            return Ok(c);
        }
    }
    let document = document_de_reference(d);
    let sql = format!(
        "SELECT coalesce(max(CASE WHEN l.type = 'article' AND l.nature IN ('fourniture', 'produit') THEN 1
                                  WHEN l.type = 'libre' AND {livrable} THEN 1 ELSE 0 END), 0),
                coalesce(max(CASE WHEN l.type = 'article' AND l.nature IN ('fourniture', 'produit') THEN 0
                                  WHEN l.type = 'libre' AND {livrable} THEN 0 ELSE 1 END), 0)
           FROM documents_vente_lignes l
          WHERE l.document_id = ?1 AND l.type IN ('article', 'libre')
            AND coalesce(l.rattachement, '') <> 'eco_contribution'",
        livrable = livrable_sql("l"),
    );
    let (biens, services): (bool, bool) = conn.query_row(&sql, [document], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(match (biens, services) {
        (true, true) => Some("mixte".into()),
        (true, false) => Some("biens".into()),
        (false, true) => Some("services".into()),
        (false, false) => None,
    })
}

/// Document dont les lignes disent la nature de l'opération : la facture d'origine d'un avoir, le
/// contrat d'une facture d'acompte, sinon le document lui-même.
fn document_de_reference(d: &DocumentDetail) -> i64 {
    match (d.type_document, d.nature, d.facture_origine_id, d.contrat_id) {
        (TypeDocument::Avoir, _, Some(facture), _) => facture,
        // Un acompte porte sur les travaux du contrat.
        (_, NatureFacture::Acompte, _, Some(contrat)) => contrat,
        _ => d.id,
    }
}

/// Par taux de TVA (centièmes) : total HT des lignes et part des services, d'après les lignes du
/// document de référence (e-reporting et statut « Encaissée », phase 12C). Biens comme pour la
/// catégorie de l'opération ; l'éco-contribution compte avec les biens.
pub fn parts_services(conn: &Connection, d: &DocumentDetail) -> Resultat<std::collections::HashMap<i64, (i64, i64)>> {
    parts_services_de(conn, document_de_reference(d))
}

/// Comme `parts_services`, pour les lignes du document `reference` (la comptabilité, phase 10, le
/// lit sans charger tout le document).
pub fn parts_services_de(conn: &Connection, reference: i64) -> Resultat<std::collections::HashMap<i64, (i64, i64)>> {
    let sql = format!(
        "SELECT l.taux_tva, coalesce(sum(l.total_ht), 0),
                coalesce(sum(CASE WHEN coalesce(l.rattachement, '') = 'eco_contribution'
                                    OR (l.type = 'article' AND l.nature IN ('fourniture', 'produit'))
                                    OR (l.type = 'libre' AND {livrable}) THEN 0 ELSE l.total_ht END), 0)
           FROM documents_vente_lignes l
          WHERE l.document_id = ?1 AND l.type IN ('article', 'libre') AND l.total_ht IS NOT NULL
          GROUP BY l.taux_tva",
        livrable = livrable_sql("l"),
    );
    let mut stmt = conn.prepare(&sql)?;
    let parts = stmt
        .query_map([reference], |r| Ok((r.get::<_, i64>(0)?, (r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(parts)
}

/// Contrôles de l'émission (date, entreprise, client, documents liés), dans la transaction.
fn verifier(tx: &Transaction<'_>, d: &DocumentDetail, date_emission: &str) -> Resultat<()> {
    if !d.actions.contains(&Action::Emettre) {
        return erreur("action", tr!("Ce document ne peut pas être émis."));
    }
    if date(date_emission).is_none() {
        return erreur("date", tr!("Date d'émission invalide."));
    }
    if date_emission > aujourd_hui().as_str() {
        return erreur("date", tr!("Une facture ne peut pas être datée d'un jour à venir."));
    }
    let derniere: Option<String> = tx.query_row(
        "SELECT max(date) FROM documents_vente WHERE type = ?1 AND etat = 'emis'",
        [d.type_document],
        |r| r.get(0),
    )?;
    if let Some(derniere) = derniere.filter(|x| x.as_str() > date_emission) {
        return erreur(
            "date",
            tr!(
                "La numérotation doit rester chronologique : le dernier document émis est daté du {date}.",
                date = crate::commun::format::date(crate::i18n::langue_interface(), &derniere)
            ),
        );
    }
    exercices::verifier_ouvert(tx, "date", date_emission)?;
    if let Some(facture) = d.facture_origine_id {
        let (date_facture, annulee): (String, bool) = tx.query_row(
            &format!("SELECT d.date, NOT {} FROM documents_vente d WHERE d.id = ?1", facturation::non_annulee_sql("d")),
            [facture],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if date_emission < date_facture.as_str() {
            return erreur("date", tr!("Un avoir ne peut pas précéder sa facture."));
        }
        if annulee {
            return erreur("action", tr!("Cette facture est déjà annulée par un avoir."));
        }
    }
    let s = societe::lire(tx)?;
    let manquantes: Vec<String> = societe::mentions_manquantes(&s)
        .into_iter()
        // Le numéro de TVA est exigé par la facture électronique (hors franchise en base).
        .filter(|m| matches!(m.champ, "raisonSociale" | "adresseLigne1" | "siret" | "tvaIntracom"))
        .map(|m| m.libelle)
        .collect();
    if !manquantes.is_empty() {
        return erreur(
            "societe",
            tr!(
                "Complétez la fiche de l'entreprise avant d'émettre (Préférences › Société) : {champs}.",
                champs = manquantes.join(", ")
            ),
        );
    }
    if d.type_document == TypeDocument::Facture {
        let (bloque, motif): (bool, Option<String>) =
            tx.query_row("SELECT bloque, motif_blocage FROM clients WHERE id = ?1", [d.client_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        if bloque {
            let message = match motif {
                Some(motif) => tr!("Ce client est bloqué ({motif}) : la facture ne peut pas être émise.", motif = motif),
                None => tr!("Ce client est bloqué : la facture ne peut pas être émise."),
            };
            return erreur("clientId", message);
        }
        if let (Some(contrat), Some(n)) = (d.contrat_id, d.situation_numero) {
            let anterieure: Option<i64> = tx
                .query_row(
                    "SELECT situation_numero FROM documents_vente
                      WHERE contrat_id = ?1 AND type = 'facture' AND etat = 'brouillon' AND situation_numero < ?2
                      ORDER BY situation_numero LIMIT 1",
                    params![contrat, n],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(k) = anterieure {
                return erreur("action", tr!("Émettez d'abord la situation n° {numero}.", numero = k));
            }
        }
        // Un bon de livraison ne se facture qu'une fois.
        for bon in d.liens.iter().filter(|l| l.sens == "source" && l.type_document == TypeDocument::BonLivraison) {
            let autre: Option<String> = tx
                .query_row(
                    &format!(
                        "SELECT f.numero FROM liens_documents l JOIN documents_vente f ON f.id = l.cible_id
                          WHERE l.source_type = 'bon_livraison' AND l.source_id = ?1 AND l.cible_type = 'facture'
                            AND f.id <> ?2 AND f.etat = 'emis' AND {}",
                        facturation::non_annulee_sql("f")
                    ),
                    params![bon.id, d.id],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(numero) = autre {
                return erreur(
                    "action",
                    tr!(
                        "Le bon de livraison {bon} est déjà facturé ({numero}).",
                        bon = bon.numero.clone().unwrap_or_default(),
                        numero = numero
                    ),
                );
            }
        }
    }
    Ok(())
}

/// Émet une facture ou un avoir en brouillon.
pub fn emettre(conn: &mut Connection, id: i64, date_choisie: Option<String>) -> Resultat<DocumentDetail> {
    let tx = conn.transaction()?;
    let d = repo::lire(&tx, id)?;
    let date_emission = date_choisie.filter(|x| !x.trim().is_empty()).unwrap_or_else(aujourd_hui);
    verifier(&tx, &d, &date_emission)?;

    // Réenregistrer à la date d'émission : instantané du client, montants, TVA à jour.
    let mut saisie = SaisieDocument::depuis(&d);
    saisie.date = date_emission.clone();
    repo::reenregistrer_avec(&tx, id, saisie)?;
    let d = repo::lire(&tx, id)?;
    // Vérifiée après le réenregistrement : une adresse ajoutée à la fiche depuis le brouillon compte.
    if d.adresse_facturation.is_none() {
        return erreur("adresseFacturationId", tr!("Le client n'a pas d'adresse de facturation : complétez sa fiche avant d'émettre."));
    }
    // Mention obligatoire depuis le 1er septembre 2026 ; sans elle, la plateforme refuse la
    // facture (adresse électronique 0225:SIREN de l'acheteur).
    if crate::pdp::circuit::circuit_document(&tx, id)?.par_plateforme() && crate::pdp::model::extraire_siren(d.client_siret.as_deref()).is_none() {
        return erreur(
            "clientId",
            tr!("Le SIREN du client est obligatoire sur une facture à une entreprise ou à un organisme public : renseignez son SIRET dans sa fiche."),
        );
    }
    if d.totaux.total_ttc < 0 {
        return erreur(
            "lignes",
            tr!("Le total est négatif : les acomptes dépassent la facture. Établissez plutôt un avoir sur la facture d'acompte."),
        );
    }

    let numero = numerotation::prochain_numero(&tx, d.type_document.as_str(), &date_emission)?;
    let echeance = if d.type_document == TypeDocument::Facture { echeance(&tx, d.condition_paiement_id, &date_emission)? } else { None };
    let liberation = if d.totaux.retenue_garantie != 0 {
        d.date_echeance_retenue.clone().or_else(|| liberation_retenue(&date_emission))
    } else {
        None
    };
    let categorie = categorie_operation(&tx, &d)?;

    // Compte de vente de chaque ligne ; l'éco-contribution prend celui de sa ligne (qui passe
    // avant elle), la catégorie comptable du client gardant la priorité.
    let mut comptes: std::collections::HashMap<i64, Option<String>> = std::collections::HashMap::new();
    for l in &d.lignes {
        if !(l.type_ligne.a_un_montant() || l.type_ligne == TypeLigne::Deduction) {
            continue;
        }
        let avance = l.type_ligne == TypeLigne::Deduction || d.nature == NatureFacture::Acompte;
        let du_parent = match (l.rattachement, l.ligne_rattachee_id) {
            (Some(super::rattachement::Rattachement::EcoContribution), Some(p)) if !avance => comptes.get(&p).cloned(),
            _ => None,
        };
        let compte = match du_parent {
            Some(c) => c,
            None => catalogue::repo::compte_vente_ligne(&tx, d.categorie_comptable_id, l, avance)?,
        };
        tx.execute("UPDATE documents_vente_lignes SET compte_vente = ?1 WHERE id = ?2", params![compte, l.id])?;
        comptes.insert(l.id, compte);
    }

    // Mentions et émetteur figés, calculés sur le document tel qu'il sera émis.
    let mut figee = d.clone();
    figee.numero = Some(numero.clone());
    figee.date_echeance = echeance.clone();
    figee.date_echeance_retenue = liberation.clone();
    figee.categorie_operation = categorie.clone();
    let mentions = repo::mentions_du_document(&tx, &figee)?.mentions;
    let emetteur = emetteur::actuel(&tx)?;
    let emis_le = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();

    // Le PDF de la facture, tel qu'elle est émise : archivé avant la dernière écriture (un
    // déclencheur refuse l'émission sans lui) ; un échec annule tout, sans consommer de numéro.
    figee.mentions = mentions.clone();
    figee.mentions_figees = true;
    figee.etat = Etat::Emis;
    figee.etat_affiche = Etat::Emis.as_str().to_string();
    figee.emis_le = Some(emis_le.clone());
    let rendu = impression::rendre_document(&tx, &figee, &emetteur)?;
    // Facture électronique : le XML Factur-X (EN 16931) incorporé au PDF/A-3.
    let titre = format!("{} {numero}", impression::donnees::titre(figee.langue, &figee, &emetteur.societe));
    let pdf = facturx::incorporer(&tx, &figee, &emetteur, &rendu.pdf, &titre)?;
    fichiers::stocker(&tx, id, Origine::Emission, &fichiers::nom_fichier(&figee), &pdf, true)?;

    // Dernière écriture : à partir d'ici, le document ne change plus.
    tx.execute(
        "UPDATE documents_vente SET numero = ?1, date_echeance = ?2, date_echeance_retenue = ?3, categorie_operation = ?4,
                mentions = ?5, emetteur = ?6, emis_le = ?8, modifie_le = ?8, etat = 'emis'
          WHERE id = ?7 AND etat = 'brouillon'",
        params![
            numero,
            echeance,
            liberation,
            categorie,
            serde_json::to_string(&mentions).map_err(|e| AppError::base(e.to_string()))?,
            emetteur::en_json(&emetteur)?,
            id,
            emis_le
        ],
    )?;
    audit::tracer(
        &tx,
        d.type_document.as_str(),
        id,
        ActionAudit::Validation,
        Some(&json!({ "action": "emettre", "de": Etat::Brouillon, "vers": Etat::Emis, "numero": numero })),
    )?;
    // Journal scellé (conformité anti-fraude) : sans scellement, pas d'émission.
    crate::conformite::sceller_vente(&tx, id)?;
    // Ce qui est dû (échéances), ou ce qu'un avoir solde : dans la même transaction (phase 6).
    match d.type_document {
        TypeDocument::Facture => crate::reglements::echeances::creer_pour_facture(&tx, id)?,
        TypeDocument::Avoir => crate::reglements::echeances::imputer_avoir_emis(&tx, id)?,
        _ => {}
    }
    if let Some(contrat) = d.contrat_id {
        facturation::actualiser_brouillons(&tx, contrat)?;
    }
    tx.commit()?;
    repo::lire(conn, id)
}
