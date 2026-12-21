//! Circuit d'une facture ou d'un avoir dans la réforme de la facturation électronique
//! (docs/facture-electronique.md) :
//! - `b2b` : entreprise établie en France ; `b2g` : secteur public (Chorus Pro). La facture
//!   électronique passe par la plateforme agréée.
//! - `b2c` : particulier, ou association / copropriété sans numéro de TVA ; `international` :
//!   entreprise établie hors de France. La vente (et le paiement des services) est déclarée à
//!   l'administration par l'e-reporting.
//!
//! Le circuit se déduit de ce qui est figé sur le document (type de client, numéro de TVA, pays
//! de facturation, catégorie de TVA de la catégorie comptable) : il ne change pas avec la fiche
//! du client, et rien n'est écrit sur une facture émise (elle est verrouillée).

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value;

use super::model::{statut_principal, EvenementPdp};
use crate::clients::model::TypeClient;
use crate::commun::saisie::est_france;
use crate::error::{AppError, Resultat};

/// Date à partir de laquelle une petite entreprise émet ses factures aux entreprises françaises
/// par une plateforme agréée et transmet son e-reporting (réception obligatoire depuis le
/// 1er septembre 2026).
pub const OBLIGATION_EMISSION: &str = "2027-09-01";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Circuit {
    B2b,
    B2g,
    B2c,
    International,
}

impl Circuit {
    /// La facture électronique passe par la plateforme (sinon : e-reporting).
    pub fn par_plateforme(self) -> bool {
        matches!(self, Self::B2b | Self::B2g)
    }
}

/// Circuit d'après le client tel qu'il est figé sur le document.
/// - Un particulier est toujours `b2c`, même à l'étranger.
/// - Hors de France (pays de facturation, ou catégorie comptable « Union européenne » (K) ou
///   « Export » (G)), une entreprise est `international`.
/// - Une association ou une copropriété sans numéro de TVA n'est pas assujettie : `b2c`.
pub fn circuit(type_client: TypeClient, tva: Option<&str>, pays: Option<&str>, categorie_tva: Option<&str>) -> Circuit {
    if type_client == TypeClient::Particulier {
        return Circuit::B2c;
    }
    let pays_reel = pays.map(str::trim).filter(|p| !p.is_empty());
    if matches!(categorie_tva, Some("K") | Some("G")) || !est_france(pays_reel) {
        return Circuit::International;
    }
    let assujetti = tva.map(str::trim).is_some_and(|t| !t.is_empty());
    match type_client {
        TypeClient::Collectivite => Circuit::B2g,
        TypeClient::Association | TypeClient::Copropriete if !assujetti => Circuit::B2c,
        _ => Circuit::B2b,
    }
}

/// Circuit d'un document de vente, d'après les données du client figées sur lui.
pub fn circuit_document(conn: &Connection, document_id: i64) -> Resultat<Circuit> {
    type Ligne = (TypeClient, Option<String>, Option<String>, Option<String>, Option<String>);
    let (type_client, tva, adresse, categorie_tva, client_pays): Ligne = conn
        .query_row(
            "SELECT d.client_type, d.client_tva, d.adresse_facturation_detail, cc.categorie_tva, d.client_pays
               FROM documents_vente d LEFT JOIN categories_comptables cc ON cc.id = d.categorie_comptable_id
              WHERE d.id = ?1",
            [document_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::validation("document", crate::tr!("Document introuvable.")))?;
    let pays = pays_document(adresse.as_deref(), client_pays.as_deref());
    Ok(circuit(type_client, tva.as_deref(), pays.as_deref(), categorie_tva.as_deref()))
}

/// Catégorie de TVA imposée par la catégorie comptable figée sur un document (K : Union
/// européenne, G : export, AE : autoliquidation), s'il y en a une.
pub fn categorie_tva_document(conn: &Connection, document_id: i64) -> Resultat<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT cc.categorie_tva FROM documents_vente d JOIN categories_comptables cc ON cc.id = d.categorie_comptable_id
              WHERE d.id = ?1",
            [document_id],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten())
}

/// Pays de l'adresse figée sur un document (`adresse_facturation_detail`, JSON).
pub fn pays_de(adresse_json: Option<&str>) -> Option<String> {
    adresse_json
        .and_then(|j| serde_json::from_str::<Value>(j).ok())
        .and_then(|v| v.get("pays").and_then(Value::as_str).map(str::to_string))
        .filter(|p| !p.trim().is_empty())
}

/// Pays du client d'un document : celui de son adresse de facturation figée, sinon son pays
/// d'établissement figé (`client_pays`, 0053). Sans l'un ni l'autre (document plus ancien, sans
/// adresse) : la France, comme avant.
pub fn pays_document(adresse_json: Option<&str>, client_pays: Option<&str>) -> Option<String> {
    pays_de(adresse_json).or_else(|| client_pays.map(str::to_string))
}

/// Où en est une facture ou un avoir auprès de la plateforme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatPlateforme {
    /// Jamais transmise, ou seulement des échecs d'envoi.
    NonTransmise,
    /// Déposée, en cours d'acheminement ou reçue, sans réponse définitive.
    EnCours,
    /// Rejetée par la plateforme (fr:213, fr:501, rejet technique) : à refaire.
    Rejetee,
    /// Refusée par le client (fr:210).
    Refusee,
    /// Acceptée ou approuvée par le client, mise à disposition.
    Acceptee,
    /// Encaissée (fr:212).
    Encaissee,
    /// Avoir d'annulation d'une facture refusée ou rejetée : une annulation comptable interne,
    /// qui ne se transmet pas (spécifications externes DGFiP v3.2, § 3.6.4).
    AvoirInterne,
}

impl EtatPlateforme {
    /// Il reste à transmettre, ou à corriger un refus ou un rejet.
    pub fn a_traiter(self) -> bool {
        matches!(self, Self::NonTransmise | Self::Rejetee | Self::Refusee)
    }

    /// Refusée ou rejetée : la facture s'annule par un avoir interne, puis une nouvelle facture.
    pub fn refusee_ou_rejetee(self) -> bool {
        matches!(self, Self::Rejetee | Self::Refusee)
    }
}

/// État d'après les événements de la dernière transmission (la plus récente qui a abouti, sinon
/// la plus récente) : un échec d'envoi local ne compte pas comme une transmission.
pub fn etat_depuis_evenements(transmise: bool, evenements: &[EvenementPdp]) -> EtatPlateforme {
    if !transmise {
        return EtatPlateforme::NonTransmise;
    }
    let codes: Vec<&str> = evenements.iter().map(|e| e.code.as_str()).collect();
    let a = |c: &str| codes.contains(&c);
    if a("fr:212") {
        return EtatPlateforme::Encaissee;
    }
    if a("fr:210") {
        return EtatPlateforme::Refusee;
    }
    if a("fr:213") || a("fr:501") || evenements.iter().any(|e| e.categorie == "erreur") {
        return EtatPlateforme::Rejetee;
    }
    let (code, _) = statut_principal(evenements);
    match code.as_str() {
        "fr:203" | "fr:204" | "fr:205" | "fr:206" | "fr:209" | "fr:211" | "api:accepted" => EtatPlateforme::Acceptee,
        _ => EtatPlateforme::EnCours,
    }
}

/// État de chaque document qui a une transmission (la plus récente qui a abouti, sinon la plus
/// récente), et de chaque avoir interne. Un document absent n'a jamais été transmis.
pub fn etats_plateforme(conn: &Connection) -> Resultat<HashMap<i64, EtatPlateforme>> {
    let mut stmt = conn.prepare(
        "SELECT document_id, identifiant_pdp IS NOT NULL, evenements_json FROM (
             SELECT document_id, identifiant_pdp, evenements_json,
                    row_number() OVER (PARTITION BY document_id ORDER BY identifiant_pdp IS NULL, id DESC) AS rang
               FROM transmissions_pdp)
          WHERE rang = 1",
    )?;
    let mut etats = stmt
        .query_map([], |r| {
            let json: String = r.get(2)?;
            let evenements: Vec<EvenementPdp> = serde_json::from_str(&json).unwrap_or_default();
            Ok((r.get::<_, i64>(0)?, etat_depuis_evenements(r.get(1)?, &evenements)))
        })?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    // Avoir d'annulation, jamais transmis, d'une facture refusée ou rejetée : avoir interne.
    let mut stmt = conn.prepare(
        "SELECT id, facture_origine_id FROM documents_vente
          WHERE type = 'avoir' AND etat = 'emis' AND nature_avoir = 'annulation' AND facture_origine_id IS NOT NULL",
    )?;
    let avoirs = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    for (avoir, facture) in avoirs {
        let transmis = etats.get(&avoir).is_some_and(|e| *e != EtatPlateforme::NonTransmise);
        if !transmis && etats.get(&facture).is_some_and(|e| e.refusee_ou_rejetee()) {
            etats.insert(avoir, EtatPlateforme::AvoirInterne);
        }
    }
    Ok(etats)
}

/// État d'un document auprès de la plateforme.
pub fn etat_plateforme(conn: &Connection, document_id: i64) -> Resultat<EtatPlateforme> {
    Ok(etats_plateforme(conn)?.get(&document_id).copied().unwrap_or(EtatPlateforme::NonTransmise))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdp::model::info_statut;

    #[test]
    fn circuit_selon_le_client() {
        use TypeClient::*;
        let c = |t, tva, pays, cat| circuit(t, tva, pays, cat);
        assert_eq!(c(Particulier, None, None, None), Circuit::B2c);
        assert_eq!(c(Particulier, None, Some("Belgique"), None), Circuit::B2c, "un particulier, même à l'étranger");
        assert_eq!(c(Entreprise, None, None, None), Circuit::B2b);
        assert_eq!(c(Entreprise, Some("FR44732829320"), Some("France"), None), Circuit::B2b);
        assert_eq!(c(Entreprise, None, Some(" france "), Some("AE")), Circuit::B2b, "autoliquidation : entreprise française");
        assert_eq!(c(Entreprise, Some("BE0123456749"), Some("Belgique"), Some("K")), Circuit::International);
        assert_eq!(c(Entreprise, None, Some("Suisse"), Some("G")), Circuit::International);
        assert_eq!(c(Entreprise, None, None, Some("K")), Circuit::International, "catégorie Union européenne");
        assert_eq!(c(Collectivite, None, None, None), Circuit::B2g);
        assert_eq!(c(Association, None, None, None), Circuit::B2c);
        assert_eq!(c(Association, Some("FR12345678901"), None, None), Circuit::B2b, "association assujettie");
        assert_eq!(c(Copropriete, Some(""), None, None), Circuit::B2c);
        assert!(Circuit::B2b.par_plateforme() && Circuit::B2g.par_plateforme());
        assert!(!Circuit::B2c.par_plateforme() && !Circuit::International.par_plateforme());
    }

    fn ev(code: &str) -> EvenementPdp {
        let (libelle, categorie) = info_statut(code);
        EvenementPdp {
            id: 0,
            code: code.into(),
            libelle: libelle.into(),
            categorie: categorie.into(),
            texte_brut: String::new(),
            date: String::new(),
            motif: None,
            notes: vec![],
        }
    }

    #[test]
    fn etat_aupres_de_la_plateforme() {
        use EtatPlateforme::*;
        let e = |codes: &[&str]| etat_depuis_evenements(true, &codes.iter().map(|c| ev(c)).collect::<Vec<_>>());
        assert_eq!(etat_depuis_evenements(false, &[]), NonTransmise);
        assert_eq!(e(&["api:uploaded", "fr:200"]), EnCours);
        assert_eq!(e(&["fr:200", "fr:202", "fr:203"]), Acceptee);
        assert_eq!(e(&["fr:200", "fr:205"]), Acceptee);
        assert_eq!(e(&["fr:200", "fr:213"]), Rejetee);
        assert_eq!(e(&["fr:200", "fr:203", "fr:210"]), Refusee);
        assert_eq!(e(&["fr:200", "fr:203", "fr:212"]), Encaissee);
        assert_eq!(e(&["api:uploaded", "api:invalid"]), Rejetee);
    }
}
