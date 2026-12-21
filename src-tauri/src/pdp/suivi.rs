//! Suivi des factures auprès de la plateforme (étape 12B, docs/facture-electronique.md) : ce qui
//! reste à transmettre ou à corriger, et l'actualisation des statuts de toutes les factures en un
//! appel (les événements du compte depuis le dernier lu).

use std::collections::{BTreeMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::json;

use super::circuit::{self, Circuit, EtatPlateforme, OBLIGATION_EMISSION};
use super::envois;
use super::model::{EvenementPdp, info_statut};
use crate::commun::preferences;
use crate::error::Resultat;
use crate::ventes::repo::aujourd_hui;
use crate::ventes::{facturation, TypeDocument};

/// Une facture ou un avoir émis à transmettre, en cours, refusé ou rejeté.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FactureATransmettre {
    pub document_id: i64,
    #[serde(rename = "type")]
    pub type_document: TypeDocument,
    pub numero: String,
    pub date: String,
    pub client_id: i64,
    pub client_nom: String,
    pub total_ttc: i64,
    pub circuit: Circuit,
    pub etat: EtatPlateforme,
    /// La transmission est obligatoire pour ce document (sinon : possible, pas encore due).
    pub obligatoire: bool,
    /// Jours depuis la date du document.
    pub jours: i64,
    /// Dernier statut reçu de la plateforme.
    pub statut: Option<String>,
    /// Motif du dernier échec, refus ou rejet.
    pub erreur: Option<String>,
    /// Facture annulée par un avoir.
    pub annulee: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuiviPlateforme {
    /// Date à partir de laquelle l'émission par la plateforme est obligatoire.
    pub obligation: String,
    /// Cette date est passée.
    pub obligatoire: bool,
    pub factures: Vec<FactureATransmettre>,
}

/// La transmission est obligatoire : facture datée du 1er septembre 2027 ou après, ou facture au
/// secteur public (électronique pour toutes les entreprises depuis 2020).
pub fn obligatoire(circuit: Circuit, date: &str) -> bool {
    circuit == Circuit::B2g || date >= OBLIGATION_EMISSION
}

/// Factures et avoirs émis à une entreprise ou à un organisme public qui ne sont pas encore
/// acceptés : jamais transmis, en cours, refusés ou rejetés. Une facture refusée ou rejetée déjà
/// annulée par un avoir (interne) en sort ; l'avoir interne n'y entre pas.
pub fn a_transmettre(conn: &Connection) -> Resultat<SuiviPlateforme> {
    let aujourd_hui = aujourd_hui();
    let etats = circuit::etats_plateforme(conn)?;
    let sql = format!(
        "SELECT d.id, d.type, d.numero, d.date, d.client_id, d.client_nom, d.total_ttc,
                d.client_type, d.client_tva, d.adresse_facturation_detail, cc.categorie_tva,
                d.type = 'facture' AND NOT {non_annulee},
                CAST(julianday(?1) - julianday(d.date) AS INTEGER),
                t.statut_code, t.erreur, d.client_pays
           FROM documents_vente d
           LEFT JOIN categories_comptables cc ON cc.id = d.categorie_comptable_id
           LEFT JOIN transmissions_pdp t ON t.id = (
                SELECT x.id FROM transmissions_pdp x WHERE x.document_id = d.id
                 ORDER BY x.identifiant_pdp IS NULL, x.id DESC LIMIT 1)
          WHERE d.type IN ('facture', 'avoir') AND d.etat = 'emis'
          ORDER BY d.date, d.id",
        non_annulee = facturation::non_annulee_sql("d"),
    );
    let mut stmt = conn.prepare(&sql)?;
    let lignes = stmt
        .query_map([&aujourd_hui], |r| {
            let (tva, adresse, categorie): (Option<String>, Option<String>, Option<String>) = (r.get(8)?, r.get(9)?, r.get(10)?);
            let client_pays: Option<String> = r.get(15)?;
            let pays = circuit::pays_document(adresse.as_deref(), client_pays.as_deref());
            let id: i64 = r.get(0)?;
            let date: String = r.get(3)?;
            let c = circuit::circuit(r.get(7)?, tva.as_deref(), pays.as_deref(), categorie.as_deref());
            Ok(FactureATransmettre {
                document_id: id,
                type_document: r.get(1)?,
                numero: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                obligatoire: obligatoire(c, &date),
                date,
                client_id: r.get(4)?,
                client_nom: r.get(5)?,
                total_ttc: r.get(6)?,
                circuit: c,
                etat: etats.get(&id).copied().unwrap_or(EtatPlateforme::NonTransmise),
                annulee: r.get(11)?,
                jours: r.get::<_, Option<i64>>(12)?.unwrap_or(0).max(0),
                // Libellé recalculé depuis le code, dans la langue de l'interface.
                statut: r.get::<_, Option<String>>(13)?.map(|code| info_statut(&code).0),
                erreur: r.get(14)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let factures = lignes
        .into_iter()
        .filter(|f| f.circuit.par_plateforme())
        .filter(|f| f.etat.a_traiter() || f.etat == EtatPlateforme::EnCours)
        .filter(|f| !(f.annulee && f.etat.refusee_ou_rejetee()))
        .collect();
    Ok(SuiviPlateforme { obligatoire: aujourd_hui.as_str() >= OBLIGATION_EMISSION, obligation: OBLIGATION_EMISSION.into(), factures })
}

/// Un document dont l'état a changé à l'actualisation.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangementPdp {
    pub document_id: i64,
    #[serde(rename = "type")]
    pub type_document: TypeDocument,
    pub numero: Option<String>,
    pub avant: EtatPlateforme,
    pub apres: EtatPlateforme,
    /// Motif d'un refus ou d'un rejet.
    pub motif: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActualisationPdp {
    /// Événements reçus.
    pub evenements: usize,
    pub changements: Vec<ChangementPdp>,
    /// Factures reçues des fournisseurs nouvelles ou mises à jour, quand un événement en signalait
    /// une inconnue (7E).
    pub recues: Option<super::reception::ReceptionPdp>,
}

/// Ce que les événements du compte ont changé.
#[derive(Debug, Clone, Default)]
pub struct EvenementsAppliques {
    /// Nos factures et avoirs émis dont l'état a changé.
    pub changements: Vec<ChangementPdp>,
    /// Identifiants Super PDP ni transmis ni reçus connus : sans doute une facture reçue pas encore lue.
    pub inconnues: Vec<String>,
}

/// Préférence : dernier événement lu, pour ce compte et cet environnement.
const CLE_CURSEUR: &str = "pdp.curseur_evenements";

/// Dernier événement lu pour ce compte Super PDP ; aucun pour un autre compte ou environnement
/// (tout est relu, les événements déjà connus sont ignorés).
pub fn curseur(conn: &Connection, client_id: &str, environnement: &str) -> Resultat<Option<i64>> {
    Ok(preferences::lire(conn, CLE_CURSEUR)?
        .filter(|v| v["clientId"] == client_id && v["environnement"] == environnement)
        .and_then(|v| v["dernier"].as_i64()))
}

pub fn memoriser_curseur(conn: &Connection, client_id: &str, environnement: &str, dernier: i64) -> Resultat<()> {
    preferences::ecrire(conn, CLE_CURSEUR, &json!({ "clientId": client_id, "environnement": environnement, "dernier": dernier }))
}

/// Ajoute les nouveaux événements (identifiant Super PDP de la facture, événement) aux
/// transmissions de cet environnement, ou aux factures reçues des fournisseurs (7E : avant, ces
/// événements se perdaient) ; rend les documents dont l'état a changé et les factures inconnues.
pub fn appliquer_evenements(conn: &mut Connection, environnement: &str, evenements: Vec<(i64, EvenementPdp)>) -> Resultat<EvenementsAppliques> {
    let mut par_facture: BTreeMap<String, Vec<EvenementPdp>> = BTreeMap::new();
    for (facture, e) in evenements {
        par_facture.entry(facture.to_string()).or_default().push(e);
    }
    if par_facture.is_empty() {
        return Ok(EvenementsAppliques::default());
    }
    let avant = circuit::etats_plateforme(conn)?;
    let mut touches: Vec<i64> = Vec::new();
    let mut autres: Vec<(String, Vec<EvenementPdp>)> = Vec::new();
    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare("SELECT id, document_id, evenements_json FROM transmissions_pdp WHERE identifiant_pdp = ?1 AND environnement = ?2")?;
        for (identifiant, nouveaux) in &par_facture {
            let lignes = stmt
                .query_map(params![identifiant, environnement], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            if lignes.is_empty() {
                autres.push((identifiant.clone(), nouveaux.clone()));
            }
            for (transmission, document, json) in lignes {
                let mut tous: Vec<EvenementPdp> = serde_json::from_str(&json).unwrap_or_default();
                let connus: HashSet<i64> = tous.iter().map(|e| e.id).collect();
                let avant_ajout = tous.len();
                tous.extend(nouveaux.iter().filter(|e| !connus.contains(&e.id)).cloned());
                if tous.len() == avant_ajout {
                    continue;
                }
                tous.sort_by_key(|e| e.id);
                tous.dedup_by_key(|e| e.id);
                envois::mettre_a_jour_evenements(&tx, transmission, &tous)?;
                touches.push(document);
            }
        }
    }
    let inconnues = super::reception::appliquer_evenements(&tx, environnement, &autres)?;
    tx.commit()?;
    let apres = circuit::etats_plateforme(conn)?;
    touches.sort_unstable();
    touches.dedup();
    let mut changements = Vec::new();
    for document in touches {
        let (a, b) = (
            avant.get(&document).copied().unwrap_or(EtatPlateforme::NonTransmise),
            apres.get(&document).copied().unwrap_or(EtatPlateforme::NonTransmise),
        );
        if a == b {
            continue;
        }
        let ligne: Option<(TypeDocument, Option<String>, Option<String>)> = conn
            .query_row(
                "SELECT d.type, d.numero,
                        (SELECT t.erreur FROM transmissions_pdp t WHERE t.document_id = d.id ORDER BY t.identifiant_pdp IS NULL, t.id DESC LIMIT 1)
                   FROM documents_vente d WHERE d.id = ?1",
                [document],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        if let Some((type_document, numero, motif)) = ligne {
            changements.push(ChangementPdp { document_id: document, type_document, numero, avant: a, apres: b, motif: motif.filter(|_| b.refusee_ou_rejetee()) });
        }
    }
    Ok(EvenementsAppliques { changements, inconnues })
}
