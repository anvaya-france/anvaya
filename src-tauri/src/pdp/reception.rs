//! Factures reçues des fournisseurs par la plateforme (étape 7E, docs/facture-electronique.md
//! « Réception » et docs/achats.md).
//!
//! Les factures adressées à l'entreprise arrivent chez Super PDP. anvaya les lit
//! (`GET /v1.beta/invoices?direction=in`, sur son propre curseur `pdp.curseur_factures_recues`)
//! et garde, tels qu'ils sont arrivés, leurs données (`en_invoice`), le fichier d'origine et son
//! rendu PDF. Le fournisseur est reconnu par son SIREN (ou son numéro de TVA) ; sinon « Créer le
//! fournisseur » ouvre sa fiche préremplie. « Enregistrer la facture d'achat » crée une facture
//! fournisseur (7C) en brouillon, préremplie : lignes et TVA, numéro et dates, commande citée,
//! fichiers. Les réponses (approuvée fr:205, en litige fr:207, refusée fr:210, paiement transmis
//! fr:211) ne partent que sur un clic : rien n'est envoyé tout seul.

use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::model::{EvenementPdp, info_statut, traduire_libelles};
use super::superpdp::{self, CacheJeton, FactureRecueBrute, PointsAccesSuperPdp};
use crate::achats::model::{DocumentAchat, SaisieAchat, SaisieLigneAchat};
use crate::achats::{envoi, repo, TypeAchat};
use crate::commun::audit::{self, ActionAudit};
use crate::commun::calcul::{self, LigneCalcul, TypeLigne};
use crate::commun::identifiants::{bic_valide, iban_valide, siret_valide};
use crate::commun::liens::{self, RefDocument};
use crate::commun::{pays, preferences};
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::impression::fichiers::empreinte;
use crate::ventes::repo::aujourd_hui;

/// Préférence : dernière facture reçue lue, pour ce compte et cet environnement.
const CLE_CURSEUR: &str = "pdp.curseur_factures_recues";

/// Entité du journal d'audit.
const ENTITE: &str = "facture_recue";

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

/// Dernière facture reçue lue pour ce compte Super PDP ; aucune pour un autre compte ou un autre
/// environnement (tout est relu, les factures déjà connues sont ignorées).
pub fn curseur(conn: &Connection, client_id: &str, environnement: &str) -> Resultat<Option<i64>> {
    Ok(preferences::lire(conn, CLE_CURSEUR)?
        .filter(|v| v["clientId"] == client_id && v["environnement"] == environnement)
        .and_then(|v| v["dernier"].as_i64()))
}

pub fn memoriser_curseur(conn: &Connection, client_id: &str, environnement: &str, dernier: i64) -> Resultat<()> {
    preferences::ecrire(conn, CLE_CURSEUR, &json!({ "clientId": client_id, "environnement": environnement, "dernier": dernier }))
}

// ---------------------------------------------------------------------------
// État, réponses, motifs
// ---------------------------------------------------------------------------

/// Où en est une facture reçue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatRecue {
    /// Ni enregistrée en facture d'achat, ni répondue.
    ATraiter,
    /// Enregistrée en facture d'achat, sans réponse.
    Enregistree,
    Approuvee,
    EnLitige,
    /// Refusée (définitif : le fournisseur doit émettre un avoir).
    Refusee,
    PaiementTransmis,
}

/// Les statuts de l'acheteur (les nôtres, ou donnés sur le portail de la plateforme).
const STATUTS_ACHETEUR: &[&str] = &["fr:205", "fr:206", "fr:207", "fr:208", "fr:210", "fr:211"];

/// État d'après les événements et l'enregistrement en facture d'achat.
pub fn etat(evenements: &[EvenementPdp], enregistree: bool) -> EtatRecue {
    let a = |code: &str| evenements.iter().any(|e| e.code == code);
    if a("fr:210") {
        return EtatRecue::Refusee;
    }
    if a("fr:211") || a("fr:212") {
        return EtatRecue::PaiementTransmis;
    }
    match evenements.iter().rev().find(|e| matches!(e.code.as_str(), "fr:205" | "fr:206" | "fr:207" | "fr:208")).map(|e| e.code.as_str()) {
        Some("fr:205" | "fr:206") => EtatRecue::Approuvee,
        Some(_) => EtatRecue::EnLitige,
        None if enregistree => EtatRecue::Enregistree,
        None => EtatRecue::ATraiter,
    }
}

/// Une réponse de l'acheteur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reponse {
    Approuvee,
    EnLitige,
    Refusee,
    PaiementTransmis,
}

impl Reponse {
    pub fn code(self) -> &'static str {
        match self {
            Self::Approuvee => "fr:205",
            Self::EnLitige => "fr:207",
            Self::Refusee => "fr:210",
            Self::PaiementTransmis => "fr:211",
        }
    }

    fn action(self) -> ActionRecue {
        match self {
            Self::Approuvee => ActionRecue::Approuver,
            Self::EnLitige => ActionRecue::MettreEnLitige,
            Self::Refusee => ActionRecue::Refuser,
            Self::PaiementTransmis => ActionRecue::PaiementTransmis,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieReponse {
    pub reponse: Reponse,
    /// Code du motif (litige, refus).
    #[serde(default)]
    pub motif: Option<String>,
    #[serde(default)]
    pub commentaire: Option<String>,
}

/// Motifs de refus et de litige (norme XP Z12-012, annexe 7 des spécifications externes DGFiP) :
/// ceux qui servent entre entreprises.
/// Seuls les codes servent ici : le front affiche leurs libellés (`MOTIFS_REPONSE`).
pub const MOTIFS: &[&str] = &[
    "MONTANT_ERR", // Montant erroné
    "MONTANTTOTAL_ERR", // Montant total erroné
    "CALCUL_ERR", // Erreur de calcul
    "TX_TVA_ERR", // Taux de TVA erroné
    "PU_ERR", // Prix unitaire erroné
    "REM_ERR", // Remise erronée
    "QTE_ERR", // Quantité erronée
    "ART_ERR", // Article erroné
    "LIVR_INCOMP", // Livraison incomplète
    "QUALITE_ERR", // Qualité non conforme
    "REF_ERR", // Référence erronée
    "REF_CT_ABSENT", // Référence de contrat absente
    "CONTRAT_TERM", // Contrat terminé
    "JUSTIF_ABS", // Justificatif absent
    "MODPAI_ERR", // Mode de paiement erroné
    "COORD_BANC_ERR", // Coordonnées bancaires erronées
    "ADR_ERR", // Adresse erronée
    "SIRET_ERR", // SIRET erroné
    "DEST_ERR", // Destinataire erroné
    "DEST_INC", // Destinataire inconnu
    "EMMET_INC", // Émetteur inconnu
    "TRANSAC_INC", // Transaction inconnue
    "DOUBLON", // Facture en double
    "NON_CONFORME", // Facture non conforme
    "AUTRE", // Autre motif
];

/// Ce qui se fait sur une facture reçue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionRecue {
    CreerFournisseur,
    Enregistrer,
    Approuver,
    MettreEnLitige,
    Refuser,
    PaiementTransmis,
}

// ---------------------------------------------------------------------------
// Lecture des données EN 16931
// ---------------------------------------------------------------------------

/// Un nombre décimal (texte ou nombre JSON) en unités entières, arrondi au plus proche.
fn unites(v: &Value, decimales: u32) -> Option<i64> {
    let texte = match v {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    let (negatif, chiffres) = match texte.strip_prefix('-') {
        Some(r) => (true, r.to_string()),
        None => (false, texte.trim_start_matches('+').to_string()),
    };
    let (entiere, fraction) = chiffres.split_once('.').unwrap_or((&chiffres, ""));
    if !entiere.bytes().all(|b| b.is_ascii_digit()) || !fraction.bytes().all(|b| b.is_ascii_digit()) || (entiere.is_empty() && fraction.is_empty()) {
        return None;
    }
    let d = decimales as usize;
    let (gardee, suite) = if fraction.len() > d { fraction.split_at(d) } else { (fraction, "") };
    let mut valeur = calcul::vers_unites(&format!("{}.{gardee}", if entiere.is_empty() { "0" } else { entiere }), decimales)?;
    if suite.as_bytes().first().is_some_and(|c| *c >= b'5') {
        valeur += 1;
    }
    Some(if negatif { -valeur } else { valeur })
}

fn texte(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn centimes(v: &Value) -> Option<i64> {
    // Un montant peut être un objet `{ value, currency_code }`.
    unites(v.get("value").unwrap_or(v), 2)
}

fn chiffres(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

/// SIREN du vendeur : identifiant légal (SIREN 0002 ou SIRET 0009), autres identifiants, ou
/// numéro de TVA français.
fn siren_vendeur(seller: &Value) -> Option<String> {
    let mut candidats: Vec<&Value> = vec![&seller["legal_registration_identifier"]];
    if let Some(ids) = seller["identifiers"].as_array() {
        candidats.extend(ids);
    }
    for c in candidats {
        let schema = texte(&c["scheme"]).unwrap_or_default();
        let Some(valeur) = texte(&c["value"]).or_else(|| texte(c)) else { continue };
        let n = chiffres(&valeur);
        if (schema.is_empty() || schema == "0002" || schema == "0009") && (n.len() == 9 || n.len() == 14) && n.len() == valeur.replace(' ', "").len() {
            return Some(n[..9].to_string());
        }
    }
    let tva = texte(&seller["vat_identifier"])?.replace(' ', "").to_uppercase();
    let n = tva.strip_prefix("FR")?.get(2..)?;
    (n.len() == 9 && n.bytes().all(|b| b.is_ascii_digit())).then(|| n.to_string())
}

/// SIRET du vendeur, s'il est donné (14 chiffres valides).
fn siret_vendeur(seller: &Value) -> Option<String> {
    let mut candidats: Vec<&Value> = vec![&seller["legal_registration_identifier"]];
    if let Some(ids) = seller["identifiers"].as_array() {
        candidats.extend(ids);
    }
    candidats.into_iter().filter_map(|c| texte(&c["value"])).map(|v| v.replace(' ', "")).find(|v| v.len() == 14 && siret_valide(v))
}

/// Ce qui se lit dans l'en-tête d'une facture reçue.
#[derive(Debug, Clone, Default)]
struct EnTete {
    type_code: Option<String>,
    numero: String,
    date_emission: String,
    date_echeance: Option<String>,
    nom: String,
    siren: Option<String>,
    tva: Option<String>,
    pays: Option<String>,
    devise: String,
    total_ht: i64,
    total_tva: i64,
    total_ttc: i64,
    a_payer: i64,
    reference_commande: Option<String>,
}

fn date(v: &Value) -> Option<String> {
    texte(v).and_then(|d| d.get(..10).map(str::to_string)).filter(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok())
}

fn en_tete(f: &Value) -> EnTete {
    let seller = &f["seller"];
    let totaux = &f["totals"];
    let total_ht = centimes(&totaux["total_without_vat"]).unwrap_or(0);
    let total_tva = centimes(&totaux["total_vat_amount"]).unwrap_or(0);
    let total_ttc = centimes(&totaux["total_with_vat"]).unwrap_or(total_ht + total_tva);
    EnTete {
        type_code: texte(&f["type_code"]),
        numero: texte(&f["number"]).unwrap_or_else(|| "(sans numéro)".into()),
        date_emission: date(&f["issue_date"]).unwrap_or_else(aujourd_hui),
        date_echeance: date(&f["payment_due_date"]),
        nom: texte(&seller["name"]).or_else(|| texte(&seller["trading_name"])).unwrap_or_else(|| "(fournisseur sans nom)".into()),
        siren: siren_vendeur(seller),
        tva: texte(&seller["vat_identifier"]).map(|t| t.replace(' ', "").to_uppercase()),
        pays: texte(&seller["postal_address"]["country_code"]).map(|p| p.to_uppercase()),
        devise: texte(&f["currency_code"]).unwrap_or_else(|| "EUR".into()),
        total_ht,
        total_tva,
        total_ttc,
        a_payer: centimes(&totaux["amount_due_for_payment"]).unwrap_or(total_ttc),
        reference_commande: texte(&f["purchase_order_reference"]),
    }
}

/// Type de document UNTDID 1001 : avoir (381 et ses variantes) ou facture.
fn est_avoir(type_code: Option<&str>) -> bool {
    matches!(type_code, Some("381" | "261" | "262" | "296" | "308" | "396" | "502" | "503"))
}

/// Ligne lue (montants en centimes, quantité en millièmes, prix en 1/10 000, taux en centièmes).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneRecue {
    pub reference: Option<String>,
    pub designation: String,
    pub description: Option<String>,
    pub quantite: i64,
    pub unite: Option<String>,
    pub prix_unitaire: Option<i64>,
    pub total_ht: i64,
    pub taux_tva: i64,
    pub categorie_tva: Option<String>,
}

/// Une ligne du récapitulatif de TVA de la facture.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TvaRecue {
    pub categorie: Option<String>,
    pub taux: i64,
    pub base_ht: i64,
    pub tva: i64,
    pub motif_exoneration: Option<String>,
}

fn lignes(f: &Value) -> Vec<LigneRecue> {
    let Some(lignes) = f["lines"].as_array() else { return Vec::new() };
    lignes
        .iter()
        .map(|l| {
            let item = &l["item_information"];
            let prix = &l["price_details"];
            let base = unites(&prix["item_price_base_quantity"], 3).filter(|b| *b > 0).unwrap_or(1000);
            let prix_unitaire = unites(&prix["item_net_price"], 4).map(|p| calcul::diviser_arrondi(p as i128 * 1000, base as i128) as i64);
            let tva = &l["vat_information"];
            LigneRecue {
                reference: texte(&item["seller_identifier"]),
                designation: texte(&item["name"]).or_else(|| texte(&item["description"])).unwrap_or_else(|| "(sans désignation)".into()),
                description: texte(&item["description"]).filter(|d| Some(d) != texte(&item["name"]).as_ref()),
                quantite: unites(&l["invoiced_quantity"], 3).unwrap_or(1000),
                unite: texte(&l["invoiced_quantity_code"]),
                prix_unitaire,
                total_ht: centimes(&l["net_amount"]).unwrap_or(0),
                taux_tva: unites(&tva["invoiced_item_vat_rate"], 2).unwrap_or(0),
                categorie_tva: texte(&tva["invoiced_item_vat_category_code"]),
            }
        })
        .collect()
}

fn tva(f: &Value) -> Vec<TvaRecue> {
    let Some(lignes) = f["vat_break_down"].as_array() else { return Vec::new() };
    lignes
        .iter()
        .map(|t| TvaRecue {
            categorie: texte(&t["vat_category_code"]),
            taux: unites(&t["vat_category_rate"], 2).unwrap_or(0),
            base_ht: centimes(&t["vat_category_taxable_amount"]).unwrap_or(0),
            tva: centimes(&t["vat_category_tax_amount"]).unwrap_or(0),
            motif_exoneration: texte(&t["vat_exemption_reason"]),
        })
        .collect()
}

/// Remises (négatives) et frais du pied de facture : (libellé, montant HT, taux, catégorie).
fn remises_et_frais(f: &Value) -> Vec<(String, i64, i64, Option<String>)> {
    let mut v = Vec::new();
    for (cle, signe, defaut) in [("document_level_allowances", -1, "Remise"), ("charges", 1, "Frais")] {
        for x in f[cle].as_array().into_iter().flatten() {
            let montant = centimes(&x["amount"]).unwrap_or(0);
            if montant == 0 {
                continue;
            }
            let libelle = texte(&x["reason"]).unwrap_or_else(|| defaut.into());
            v.push((libelle, montant * signe, unites(&x["vat_category_rate"], 2).unwrap_or(0), texte(&x["vat_category_code"])));
        }
    }
    v
}

/// Adresse du vendeur en une ligne.
fn adresse_lisible(seller: &Value) -> Option<String> {
    let a = &seller["postal_address"];
    let ville = [texte(&a["post_code"]), texte(&a["city"])].into_iter().flatten().collect::<Vec<_>>().join(" ");
    let morceaux: Vec<String> = [texte(&a["address_line1"]), texte(&a["address_line2"]), Some(ville).filter(|v| !v.is_empty()), texte(&a["country_code"]).map(|c| pays::nom(&c))]
        .into_iter()
        .flatten()
        .collect();
    (!morceaux.is_empty()).then(|| morceaux.join(", "))
}

/// IBAN et BIC donnés pour le virement.
fn coordonnees_bancaires(f: &Value) -> (Option<String>, Option<String>) {
    let Some(virement) = f["payment_instructions"]["credit_transfers"].as_array().and_then(|l| l.first()) else { return (None, None) };
    let compte = &virement["payment_account_identifier"];
    let iban = texte(compte.get("value").unwrap_or(compte)).map(|i| i.replace(' ', "").to_uppercase());
    let bic = texte(&virement["payment_service_provider_identifier"]).map(|b| b.replace(' ', "").to_uppercase());
    (iban, bic)
}

// ---------------------------------------------------------------------------
// Import
// ---------------------------------------------------------------------------

/// Un fichier téléchargé : octets et type annoncé.
pub type Telecharge = (Vec<u8>, Option<String>);

/// Une facture reçue lue sur la plateforme, avec ses fichiers (téléchargés hors du verrou).
#[derive(Debug, Clone)]
pub struct FactureAImporter {
    pub brute: FactureRecueBrute,
    pub original: Option<Telecharge>,
    pub lisible: Option<Telecharge>,
}

/// Télécharge (hors du verrou de la base) le fichier d'origine des nouvelles factures et, s'il
/// n'est pas déjà un PDF, son rendu lisible ; le rendu est un plus : la facture est gardée sans
/// lui s'il ne vient pas. Les factures déjà connues ne rapportent que leurs événements.
pub fn telecharger_fichiers(
    points: &PointsAccesSuperPdp,
    cache: &CacheJeton,
    client_id: &str,
    client_secret: &str,
    factures: Vec<FactureRecueBrute>,
    connues: &HashSet<i64>,
) -> Resultat<Vec<FactureAImporter>> {
    factures
        .into_iter()
        .map(|brute| {
            if connues.contains(&brute.id) {
                return Ok(FactureAImporter { brute, original: None, lisible: None });
            }
            let original = superpdp::telecharger_facture(points, cache, client_id, client_secret, brute.id, "original")?;
            let lisible = if original.0.starts_with(b"%PDF-") {
                None
            } else {
                superpdp::telecharger_facture(points, cache, client_id, client_secret, brute.id, "factur-x").ok()
            };
            Ok(FactureAImporter { brute, original: Some(original), lisible })
        })
        .collect()
}

/// Type d'un fichier d'après son contenu.
fn mime(octets: &[u8], annonce: Option<&str>) -> (&'static str, &'static str) {
    let debut = String::from_utf8_lossy(&octets[..octets.len().min(64)]).trim_start_matches('\u{feff}').trim_start().to_string();
    if octets.starts_with(b"%PDF-") {
        ("application/pdf", "pdf")
    } else if debut.starts_with('<') || annonce.is_some_and(|a| a.contains("xml")) {
        ("application/xml", "xml")
    } else {
        ("application/octet-stream", "bin")
    }
}

fn nom_de_fichier(numero: &str, suffixe: &str, extension: &str) -> String {
    let propre: String = numero.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    format!("{propre}{suffixe}.{extension}")
}

/// Les factures déjà connues parmi ces identifiants Super PDP (pour ne pas retélécharger leurs fichiers).
pub fn connues(conn: &Connection, environnement: &str, ids: &[i64]) -> Resultat<HashSet<i64>> {
    let mut stmt = conn.prepare("SELECT 1 FROM factures_recues_pdp WHERE identifiant_pdp = ?1 AND environnement = ?2")?;
    let mut connues = HashSet::new();
    for id in ids {
        if stmt.exists(params![id.to_string(), environnement])? {
            connues.insert(*id);
        }
    }
    Ok(connues)
}

/// Fusionne des événements dans ceux d'une facture reçue ; `true` si quelque chose a changé.
fn fusionner(tx: &Connection, recue_id: i64, nouveaux: &[EvenementPdp]) -> Resultat<bool> {
    let json: String = tx.query_row("SELECT evenements_json FROM factures_recues_pdp WHERE id = ?1", [recue_id], |r| r.get(0))?;
    let mut tous: Vec<EvenementPdp> = serde_json::from_str(&json).unwrap_or_default();
    let connus: HashSet<i64> = tous.iter().map(|e| e.id).collect();
    let avant = tous.len();
    tous.extend(nouveaux.iter().filter(|e| !connus.contains(&e.id)).cloned());
    if tous.len() == avant {
        return Ok(false);
    }
    tous.sort_by_key(|e| e.id);
    tx.execute("UPDATE factures_recues_pdp SET evenements_json = ?2 WHERE id = ?1", params![recue_id, serde_json::to_string(&tous).unwrap_or_else(|_| "[]".into())])?;
    Ok(true)
}

/// Fournisseur reconnu : déjà rattaché à ce SIREN par une facture reçue, ou dont le SIRET ou le
/// numéro de TVA porte ce SIREN, ou qui a ce numéro de TVA (étranger).
fn reconnaitre(conn: &Connection, siren: Option<&str>, tva: Option<&str>) -> Resultat<Option<i64>> {
    if let Some(siren) = siren {
        let deja: Option<i64> = conn
            .query_row(
                "SELECT r.fournisseur_id FROM factures_recues_pdp r JOIN fournisseurs f ON f.id = r.fournisseur_id
                  WHERE r.fournisseur_siren = ?1 AND f.archive = 0 ORDER BY r.id DESC LIMIT 1",
                [siren],
                |r| r.get(0),
            )
            .optional()?;
        if deja.is_some() {
            return Ok(deja);
        }
        let par_siret: Option<i64> = conn
            .query_row(
                "SELECT id FROM fournisseurs
                  WHERE archive = 0 AND (substr(replace(coalesce(siret, ''), ' ', ''), 1, 9) = ?1
                                         OR (upper(replace(coalesce(tva_intracom, ''), ' ', '')) LIKE 'FR__' || ?1))
                  ORDER BY siret IS NULL, id LIMIT 1",
                [siren],
                |r| r.get(0),
            )
            .optional()?;
        if par_siret.is_some() {
            return Ok(par_siret);
        }
    }
    if let Some(tva) = tva.filter(|t| t.len() > 4) {
        return Ok(conn
            .query_row(
                "SELECT id FROM fournisseurs WHERE archive = 0 AND upper(replace(coalesce(tva_intracom, ''), ' ', '')) = ?1 ORDER BY id LIMIT 1",
                [tva],
                |r| r.get(0),
            )
            .optional()?);
    }
    Ok(None)
}

/// Rattache les factures reçues sans fournisseur à un fournisseur créé ou complété depuis.
pub fn rapprocher(conn: &Connection) -> Resultat<usize> {
    let a_rapprocher: Vec<(i64, Option<String>, Option<String>)> = {
        let mut stmt = conn.prepare("SELECT id, fournisseur_siren, fournisseur_tva FROM factures_recues_pdp WHERE fournisseur_id IS NULL")?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?
    };
    let mut n = 0;
    for (id, siren, tva) in a_rapprocher {
        if let Some(f) = reconnaitre(conn, siren.as_deref(), tva.as_deref())? {
            n += conn.execute("UPDATE factures_recues_pdp SET fournisseur_id = ?2 WHERE id = ?1", params![id, f])?;
        }
    }
    Ok(n)
}

/// Résultat d'une synchronisation des factures reçues.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceptionPdp {
    /// Nouvelles factures reçues.
    pub nouvelles: usize,
    /// Factures déjà connues dont les statuts ont changé.
    pub mises_a_jour: usize,
}

/// Garde les factures lues : les nouvelles avec leurs données et leurs fichiers, les événements des
/// autres. Le fournisseur est reconnu à l'arrivée.
pub fn importer(conn: &mut Connection, environnement: &str, factures: Vec<FactureAImporter>) -> Resultat<ReceptionPdp> {
    let mut resultat = ReceptionPdp::default();
    let tx = conn.transaction()?;
    for f in factures {
        let identifiant = f.brute.id.to_string();
        let existante: Option<i64> = tx
            .query_row("SELECT id FROM factures_recues_pdp WHERE identifiant_pdp = ?1 AND environnement = ?2", params![identifiant, environnement], |r| r.get(0))
            .optional()?;
        if let Some(id) = existante {
            if fusionner(&tx, id, &f.brute.evenements)? {
                resultat.mises_a_jour += 1;
            }
            continue;
        }
        let e = en_tete(&f.brute.en_invoice);
        let fournisseur = reconnaitre(&tx, e.siren.as_deref(), e.tva.as_deref())?;
        let mut evenements = f.brute.evenements.clone();
        evenements.sort_by_key(|e| e.id);
        evenements.dedup_by_key(|e| e.id);
        tx.execute(
            "INSERT INTO factures_recues_pdp (identifiant_pdp, environnement, type_code, numero, date_emission, date_echeance, fournisseur_nom,
                                              fournisseur_siren, fournisseur_tva, fournisseur_pays, devise, total_ht, total_tva, total_ttc, a_payer,
                                              reference_commande, processing_rule, en_invoice, evenements_json, fournisseur_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
            params![
                identifiant,
                environnement,
                e.type_code,
                e.numero,
                e.date_emission,
                e.date_echeance,
                e.nom,
                e.siren,
                e.tva,
                e.pays,
                e.devise,
                e.total_ht,
                e.total_tva,
                e.total_ttc,
                e.a_payer,
                e.reference_commande,
                f.brute.processing_rule,
                f.brute.en_invoice.to_string(),
                serde_json::to_string(&evenements).unwrap_or_else(|_| "[]".into()),
                fournisseur,
            ],
        )?;
        let id = tx.last_insert_rowid();
        let original_pdf = f.original.as_ref().is_some_and(|(o, _)| o.starts_with(b"%PDF-"));
        for (format, fichier) in [("original", f.original.as_ref()), ("lisible", f.lisible.as_ref().filter(|_| !original_pdf))] {
            let Some((octets, annonce)) = fichier.filter(|(o, _)| !o.is_empty()) else { continue };
            let (type_mime, extension) = mime(octets, annonce.as_deref());
            let nom = nom_de_fichier(&e.numero, if format == "lisible" { "-lisible" } else { "" }, extension);
            tx.execute(
                "INSERT INTO factures_recues_fichiers (facture_recue_id, format, nom_fichier, mime, sha256, taille, contenu)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, format, nom, type_mime, empreinte(octets), octets.len() as i64, octets],
            )?;
        }
        audit::tracer(&tx, ENTITE, id, ActionAudit::Creation, Some(&json!({ "numero": e.numero, "fournisseur": e.nom, "identifiantPdp": identifiant })))?;
        resultat.nouvelles += 1;
    }
    tx.commit()?;
    Ok(resultat)
}

/// Ajoute des événements (actualisation des statuts du compte, ou notre réponse) aux factures
/// reçues de cet environnement ; rend les identifiants Super PDP qui ne sont pas des factures
/// reçues connues.
pub fn appliquer_evenements(conn: &Connection, environnement: &str, par_facture: &[(String, Vec<EvenementPdp>)]) -> Resultat<Vec<String>> {
    let mut inconnues = Vec::new();
    for (identifiant, evenements) in par_facture {
        let id: Option<i64> = conn
            .query_row("SELECT id FROM factures_recues_pdp WHERE identifiant_pdp = ?1 AND environnement = ?2", params![identifiant, environnement], |r| r.get(0))
            .optional()?;
        match id {
            Some(id) => {
                fusionner(conn, id, evenements)?;
            }
            None => inconnues.push(identifiant.clone()),
        }
    }
    Ok(inconnues)
}

// ---------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------

/// Ligne de la liste « Factures reçues ».
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FactureRecueResume {
    pub id: i64,
    pub identifiant_pdp: String,
    pub environnement: String,
    pub avoir: bool,
    pub type_code: Option<String>,
    pub numero: String,
    pub date_emission: String,
    pub date_echeance: Option<String>,
    pub fournisseur_nom: String,
    pub fournisseur_siren: Option<String>,
    pub fournisseur_id: Option<i64>,
    pub devise: String,
    pub total_ht: i64,
    pub total_tva: i64,
    pub total_ttc: i64,
    pub a_payer: i64,
    pub reference_commande: Option<String>,
    /// La facture d'achat qui l'enregistre (brouillon ou enregistrée).
    pub document_achat_id: Option<i64>,
    pub document_numero: Option<String>,
    pub document_enregistre: bool,
    pub etat: EtatRecue,
    /// Libellé du dernier statut.
    pub statut: Option<String>,
    pub recue_le: String,
}

const SELECT_RESUME: &str = "
    SELECT r.id, r.identifiant_pdp, r.environnement, r.type_code, r.numero, r.date_emission, r.date_echeance, r.fournisseur_nom,
           r.fournisseur_siren, r.fournisseur_id, r.devise, r.total_ht, r.total_tva, r.total_ttc, r.a_payer, r.reference_commande,
           r.document_achat_id, d.numero, coalesce(d.etat = 'enregistree', 0), r.evenements_json, r.recue_le
      FROM factures_recues_pdp r
      LEFT JOIN documents_achat d ON d.id = r.document_achat_id";

fn resume(r: &rusqlite::Row<'_>) -> rusqlite::Result<FactureRecueResume> {
    let type_code: Option<String> = r.get(3)?;
    let evenements: Vec<EvenementPdp> = serde_json::from_str(&r.get::<_, String>(19)?).unwrap_or_default();
    let document_enregistre: bool = r.get(18)?;
    Ok(FactureRecueResume {
        id: r.get(0)?,
        identifiant_pdp: r.get(1)?,
        environnement: r.get(2)?,
        avoir: est_avoir(type_code.as_deref()),
        type_code,
        numero: r.get(4)?,
        date_emission: r.get(5)?,
        date_echeance: r.get(6)?,
        fournisseur_nom: r.get(7)?,
        fournisseur_siren: r.get(8)?,
        fournisseur_id: r.get(9)?,
        devise: r.get(10)?,
        total_ht: r.get(11)?,
        total_tva: r.get(12)?,
        total_ttc: r.get(13)?,
        a_payer: r.get(14)?,
        reference_commande: r.get(15)?,
        document_achat_id: r.get(16)?,
        document_numero: r.get(17)?,
        document_enregistre,
        etat: etat(&evenements, document_enregistre),
        statut: evenements.last().map(|e| info_statut(&e.code).0),
        recue_le: r.get(20)?,
    })
}

/// Les factures reçues dans cet environnement, les plus récentes d'abord.
pub fn lister(conn: &Connection, environnement: &str) -> Resultat<Vec<FactureRecueResume>> {
    rapprocher(conn)?;
    let mut stmt = conn.prepare(&format!("{SELECT_RESUME} WHERE r.environnement = ?1 ORDER BY r.date_emission DESC, r.id DESC"))?;
    let liste = stmt.query_map([environnement], resume)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Nombre de factures reçues à traiter (pour Clippy et le menu).
pub fn a_traiter(conn: &Connection, environnement: &str) -> Resultat<i64> {
    let mut stmt = conn.prepare(&format!("{SELECT_RESUME} WHERE r.environnement = ?1"))?;
    let liste = stmt.query_map([environnement], resume)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste.iter().filter(|f| f.etat == EtatRecue::ATraiter).count() as i64)
}

/// Un fichier reçu.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FichierRecu {
    pub id: i64,
    pub format: String,
    pub nom_fichier: String,
    pub mime: String,
    pub taille: i64,
}

/// Fiche d'une facture reçue.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FactureRecue {
    #[serde(flatten)]
    pub resume: FactureRecueResume,
    pub fournisseur_tva: Option<String>,
    pub fournisseur_pays: Option<String>,
    pub fournisseur_adresse: Option<String>,
    /// Notre fournisseur reconnu (code et nom dans anvaya).
    pub fournisseur_code: Option<String>,
    pub fournisseur_raison_sociale: Option<String>,
    pub iban: Option<String>,
    pub conditions_paiement: Option<String>,
    /// Commande citée (BT-13) retrouvée.
    pub commande_id: Option<i64>,
    pub commande_numero: Option<String>,
    pub notes: Vec<String>,
    pub lignes: Vec<LigneRecue>,
    pub tva: Vec<TvaRecue>,
    pub evenements: Vec<EvenementPdp>,
    pub fichiers: Vec<FichierRecu>,
    /// Fichier à afficher : le rendu PDF, ou l'original s'il est en PDF.
    pub pdf_id: Option<i64>,
    /// Facture d'achat enregistrée entièrement payée (« Paiement transmis » possible).
    pub payee: bool,
    pub actions: Vec<ActionRecue>,
}

/// Commande fournisseur citée par la facture (notre numéro CF…), de ce fournisseur s'il est connu.
fn commande_citee(conn: &Connection, reference: Option<&str>, fournisseur_id: Option<i64>) -> Resultat<Option<(i64, String)>> {
    let Some(reference) = reference.map(str::trim).filter(|r| !r.is_empty()) else { return Ok(None) };
    Ok(conn
        .query_row(
            "SELECT id, numero FROM documents_achat
              WHERE type = 'commande_fournisseur' AND upper(trim(numero)) = upper(?1) AND (?2 IS NULL OR fournisseur_id = ?2)
              ORDER BY id DESC LIMIT 1",
            params![reference, fournisseur_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

fn actions(r: &FactureRecueResume, payee: bool, environnement: &str) -> Vec<ActionRecue> {
    use ActionRecue::*;
    let mut a = Vec::new();
    if r.etat == EtatRecue::Refusee {
        return a;
    }
    if r.fournisseur_id.is_none() {
        a.push(CreerFournisseur);
    } else if r.document_achat_id.is_none() {
        a.push(Enregistrer);
    }
    // On ne répond qu'aux factures de l'environnement où l'on travaille.
    if r.environnement != environnement || r.etat == EtatRecue::PaiementTransmis {
        return a;
    }
    if r.etat != EtatRecue::Approuvee {
        a.push(Approuver);
    }
    if r.etat != EtatRecue::EnLitige {
        a.push(MettreEnLitige);
    }
    if r.etat != EtatRecue::Approuvee && !r.document_enregistre {
        a.push(Refuser);
    }
    if !r.avoir && r.document_enregistre && payee {
        a.push(PaiementTransmis);
    }
    a
}

pub fn lire(conn: &Connection, id: i64, environnement: &str) -> Resultat<FactureRecue> {
    rapprocher(conn)?;
    let resume = conn
        .query_row(&format!("{SELECT_RESUME} WHERE r.id = ?1"), [id], resume)
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Facture reçue introuvable.")))?;
    let (en_invoice, tva_fournisseur, pays_fournisseur, evenements): (String, Option<String>, Option<String>, String) = conn.query_row(
        "SELECT en_invoice, fournisseur_tva, fournisseur_pays, evenements_json FROM factures_recues_pdp WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let f: Value = serde_json::from_str(&en_invoice).unwrap_or(Value::Null);
    let (fournisseur_code, fournisseur_raison_sociale): (Option<String>, Option<String>) = match resume.fournisseur_id {
        Some(fid) => conn.query_row("SELECT code, raison_sociale FROM fournisseurs WHERE id = ?1", [fid], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.unwrap_or_default(),
        None => (None, None),
    };
    let commande = commande_citee(conn, resume.reference_commande.as_deref(), resume.fournisseur_id)?;
    let fichiers: Vec<FichierRecu> = {
        let mut stmt = conn.prepare("SELECT id, format, nom_fichier, mime, taille FROM factures_recues_fichiers WHERE facture_recue_id = ?1 ORDER BY format DESC, id")?;
        stmt.query_map([id], |r| Ok(FichierRecu { id: r.get(0)?, format: r.get(1)?, nom_fichier: r.get(2)?, mime: r.get(3)?, taille: r.get(4)? }))?
            .collect::<rusqlite::Result<_>>()?
    };
    let pdf_id = fichiers.iter().find(|x| x.format == "lisible" && x.mime == "application/pdf").or_else(|| fichiers.iter().find(|x| x.mime == "application/pdf")).map(|x| x.id);
    let payee = match resume.document_achat_id.filter(|_| resume.document_enregistre) {
        Some(doc) => conn
            .query_row(
                "SELECT e.montant - coalesce((SELECT sum(a.montant) FROM affectations_fournisseurs a WHERE a.echeance_id = e.id), 0)
                   FROM echeances_fournisseurs e WHERE e.document_id = ?1",
                [doc],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .is_some_and(|reste| reste <= 0),
        None => false,
    };
    let (iban, _) = coordonnees_bancaires(&f);
    let notes = f["notes"].as_array().into_iter().flatten().filter_map(|n| texte(&n["note"]).or_else(|| texte(&n["content"]))).collect();
    let actions = actions(&resume, payee, environnement);
    Ok(FactureRecue {
        fournisseur_tva: tva_fournisseur,
        fournisseur_pays: pays_fournisseur.map(|p| pays::nom(&p)),
        fournisseur_adresse: adresse_lisible(&f["seller"]),
        fournisseur_code,
        fournisseur_raison_sociale,
        iban,
        conditions_paiement: texte(&f["payment_terms"]),
        commande_id: commande.as_ref().map(|c| c.0),
        commande_numero: commande.map(|c| c.1),
        notes,
        lignes: lignes(&f),
        tva: tva(&f),
        evenements: {
            let mut evenements: Vec<EvenementPdp> = serde_json::from_str(&evenements).unwrap_or_default();
            traduire_libelles(&mut evenements);
            evenements
        },
        fichiers,
        pdf_id,
        payee,
        actions,
        resume,
    })
}

/// Contenu d'un fichier reçu : (nom, type, octets).
pub fn fichier(conn: &Connection, fichier_id: i64) -> Resultat<(String, String, Vec<u8>)> {
    conn.query_row("SELECT nom_fichier, mime, contenu FROM factures_recues_fichiers WHERE id = ?1", [fichier_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?
        .ok_or_else(|| AppError::validation("fichier", tr!("Fichier introuvable.")))
}

// ---------------------------------------------------------------------------
// Fournisseur
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdresseProposee {
    pub ligne1: Option<String>,
    pub ligne2: Option<String>,
    pub code_postal: Option<String>,
    pub ville: Option<String>,
    pub pays: String,
}

/// Fiche fournisseur préremplie d'après une facture reçue (« Créer le fournisseur »).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FournisseurPropose {
    pub raison_sociale: String,
    pub siret: Option<String>,
    pub tva_intracom: Option<String>,
    pub email: Option<String>,
    pub telephone: Option<String>,
    pub adresse: AdresseProposee,
    pub iban: Option<String>,
    pub bic: Option<String>,
}

pub fn fournisseur_propose(conn: &Connection, id: i64) -> Resultat<FournisseurPropose> {
    let en_invoice: String = conn
        .query_row("SELECT en_invoice FROM factures_recues_pdp WHERE id = ?1", [id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Facture reçue introuvable.")))?;
    let f: Value = serde_json::from_str(&en_invoice).unwrap_or(Value::Null);
    let s = &f["seller"];
    let a = &s["postal_address"];
    let (iban, bic) = coordonnees_bancaires(&f);
    Ok(FournisseurPropose {
        raison_sociale: texte(&s["name"]).or_else(|| texte(&s["trading_name"])).unwrap_or_default(),
        siret: siret_vendeur(s),
        tva_intracom: texte(&s["vat_identifier"]).map(|t| t.replace(' ', "").to_uppercase()),
        email: texte(&s["contact"]["email"]),
        telephone: texte(&s["contact"]["phone"]),
        adresse: AdresseProposee {
            ligne1: texte(&a["address_line1"]),
            ligne2: texte(&a["address_line2"]),
            code_postal: texte(&a["post_code"]),
            ville: texte(&a["city"]),
            // Code ISO, comme les pays des fiches (docs/tiers.md).
            pays: texte(&a["country_code"]).map(|c| c.to_uppercase()).unwrap_or_else(|| "FR".into()),
        },
        iban: iban.filter(|i| iban_valide(i)),
        bic: bic.filter(|b| bic_valide(b)),
    })
}

/// Rattache la facture reçue (et les autres de ce SIREN encore sans fournisseur) à ce fournisseur.
pub fn lier_fournisseur(conn: &mut Connection, id: i64, fournisseur_id: i64) -> Resultat<()> {
    let existe: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM fournisseurs WHERE id = ?1)", [fournisseur_id], |r| r.get(0))?;
    if !existe {
        return erreur("fournisseurId", tr!("Fournisseur introuvable."));
    }
    let siren: Option<String> = conn
        .query_row("SELECT fournisseur_siren FROM factures_recues_pdp WHERE id = ?1", [id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Facture reçue introuvable.")))?;
    let tx = conn.transaction()?;
    tx.execute("UPDATE factures_recues_pdp SET fournisseur_id = ?2 WHERE id = ?1", params![id, fournisseur_id])?;
    if let Some(siren) = siren {
        tx.execute("UPDATE factures_recues_pdp SET fournisseur_id = ?2 WHERE fournisseur_siren = ?1 AND fournisseur_id IS NULL", params![siren, fournisseur_id])?;
    }
    audit::tracer(&tx, ENTITE, id, ActionAudit::Modification, Some(&json!({ "fournisseurId": fournisseur_id })))?;
    tx.commit()?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Enregistrement en facture d'achat
// ---------------------------------------------------------------------------

/// Taux de TVA d'anvaya pour ce taux et cette catégorie : la même catégorie d'abord.
fn taux_tva_id(conn: &Connection, taux: i64, categorie: Option<&str>) -> Resultat<i64> {
    let id: Option<i64> = conn
        .query_row(
            "SELECT id FROM taux_tva WHERE taux = ?1 ORDER BY categorie_tva = coalesce(?2, 'S') DESC, actif DESC, par_defaut DESC, ordre, id LIMIT 1",
            params![taux, categorie],
            |r| r.get(0),
        )
        .optional()?;
    id.ok_or_else(|| {
        AppError::validation(
            "tva",
            tr!("Taux de TVA de {taux} % inconnu : ajoutez-le dans Préférences › TVA, puis recommencez.", taux = calcul_pourcent(taux)),
        )
    })
}

fn calcul_pourcent(centiemes: i64) -> String {
    let t = format!("{},{:02}", centiemes / 100, centiemes % 100);
    t.trim_end_matches('0').trim_end_matches(',').to_string()
}

/// Lignes de la commande citée : (id, code, article, nature, désignation).
type LigneCommande = (i64, Option<String>, Option<i64>, Option<String>, String);

fn lignes_de_commande(conn: &Connection, commande_id: i64) -> Resultat<Vec<LigneCommande>> {
    let mut stmt = conn.prepare(
        "SELECT id, code, article_id, nature, designation FROM documents_achat_lignes
          WHERE document_id = ?1 AND type IN ('article', 'libre') ORDER BY ordre, id",
    )?;
    let lignes = stmt.query_map([commande_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<rusqlite::Result<_>>()?;
    Ok(lignes)
}

/// Les lignes de la facture reçue, rapprochées de la commande citée par la référence du
/// fournisseur (ou la désignation) ; une ligne dont quantité × prix ne donne pas le montant
/// garde son montant (saisie rapide).
fn lignes_detaillees(conn: &Connection, f: &Value, commande: &[LigneCommande]) -> Resultat<Vec<SaisieLigneAchat>> {
    let mut utilisees: HashSet<i64> = HashSet::new();
    let mut saisie = Vec::new();
    for l in lignes(f) {
        let taux = taux_tva_id(conn, l.taux_tva, l.categorie_tva.as_deref())?;
        let pilote = commande
            .iter()
            .filter(|c| !utilisees.contains(&c.0))
            .find(|c| match (&l.reference, &c.1) {
                (Some(a), Some(b)) => a.trim().eq_ignore_ascii_case(b.trim()),
                _ => l.designation.trim().eq_ignore_ascii_case(c.4.trim()),
            });
        if let Some(p) = pilote {
            utilisees.insert(p.0);
        }
        let exacte = l.quantite > 0
            && l.prix_unitaire.is_some_and(|p| p >= 0)
            && calcul::total_ligne(&LigneCalcul { quantite: l.quantite, prix_unitaire: l.prix_unitaire.unwrap_or(0), ..LigneCalcul::default() }) == l.total_ht;
        let article = pilote.and_then(|p| p.2);
        saisie.push(SaisieLigneAchat {
            type_ligne: if article.is_some() { TypeLigne::Article } else { TypeLigne::Libre },
            article_id: article,
            code: l.reference.clone(),
            designation: l.designation.clone(),
            description: l.description.clone(),
            nature: pilote.and_then(|p| p.3.clone()),
            quantite: if l.quantite > 0 { l.quantite } else { 1000 },
            prix_unitaire: if exacte { l.prix_unitaire.unwrap_or(0) } else { 0 },
            taux_tva_id: Some(taux),
            montant: (!exacte).then_some(l.total_ht),
            ligne_pilote_id: pilote.map(|p| p.0),
            ..Default::default()
        });
    }
    for (libelle, montant, taux, categorie) in remises_et_frais(f) {
        saisie.push(SaisieLigneAchat {
            designation: libelle,
            quantite: 1000,
            taux_tva_id: Some(taux_tva_id(conn, taux, categorie.as_deref())?),
            montant: Some(montant),
            ..Default::default()
        });
    }
    Ok(saisie)
}

/// Saisie rapide d'après le récapitulatif de TVA : un montant HT par taux.
fn lignes_rapides(conn: &Connection, f: &Value, numero: &str) -> Resultat<Vec<SaisieLigneAchat>> {
    let mut saisie = Vec::new();
    for t in tva(f) {
        saisie.push(SaisieLigneAchat {
            designation: format!("Facture {numero} : base à {} %", calcul_pourcent(t.taux)),
            quantite: 1000,
            taux_tva_id: Some(taux_tva_id(conn, t.taux, t.categorie.as_deref())?),
            montant: Some(t.base_ht),
            ..Default::default()
        });
    }
    Ok(saisie)
}

/// Crée la facture (ou l'avoir) en brouillon dans la transaction ; rend son id et ses totaux.
fn inserer_brouillon(tx: &Transaction<'_>, s: SaisieAchat) -> Resultat<(i64, i64, i64)> {
    let id = repo::inserer(tx, s, None)?;
    let (ht, tva): (i64, i64) = tx.query_row("SELECT total_ht, total_tva FROM documents_achat WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok((id, ht, tva))
}

/// Ce que la facture d'achat reprend d'une facture reçue.
struct ARecopier {
    fournisseur_id: Option<i64>,
    document_id: Option<i64>,
    numero: String,
    date_emission: String,
    date_echeance: Option<String>,
    recue_le: String,
    type_code: Option<String>,
    identifiant: String,
    en_invoice: String,
    evenements: String,
    total_ht: i64,
    total_tva: i64,
    reference: Option<String>,
}

/// « Enregistrer la facture d'achat » : une facture (ou un avoir) fournisseur en brouillon,
/// préremplie d'après la facture reçue, reliée à la commande citée et à ses réceptions pas
/// encore facturées, avec le fichier reçu et son rendu PDF. À vérifier puis enregistrer (7C).
pub fn enregistrer_facture_achat(conn: &mut Connection, id: i64) -> Resultat<DocumentAchat> {
    rapprocher(conn)?;
    let r = conn
        .query_row(
            "SELECT fournisseur_id, document_achat_id, numero, date_emission, date_echeance, recue_le, type_code, identifiant_pdp, en_invoice,
                    evenements_json, total_ht, total_tva, reference_commande
               FROM factures_recues_pdp WHERE id = ?1",
            [id],
            |r| {
                Ok(ARecopier {
                    fournisseur_id: r.get(0)?,
                    document_id: r.get(1)?,
                    numero: r.get(2)?,
                    date_emission: r.get(3)?,
                    date_echeance: r.get(4)?,
                    recue_le: r.get(5)?,
                    type_code: r.get(6)?,
                    identifiant: r.get(7)?,
                    en_invoice: r.get(8)?,
                    evenements: r.get(9)?,
                    total_ht: r.get(10)?,
                    total_tva: r.get(11)?,
                    reference: r.get(12)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Facture reçue introuvable.")))?;
    let ARecopier { fournisseur_id, document_id, numero, date_emission, date_echeance, recue_le, type_code, identifiant, en_invoice, evenements, total_ht, total_tva, reference } = r;
    let Some(fournisseur_id) = fournisseur_id else {
        return erreur("fournisseurId", tr!("Fournisseur inconnu : créez-le d'abord (« Créer le fournisseur »)."));
    };
    if let Some(doc) = document_id {
        let numero: Option<String> = conn.query_row("SELECT numero FROM documents_achat WHERE id = ?1", [doc], |r| r.get(0)).optional()?.flatten();
        return erreur(
            "id",
            match numero {
                Some(numero) => tr!("Cette facture est déjà reprise en facture d'achat ({numero}).", numero = numero),
                None => tr!("Cette facture est déjà reprise en facture d'achat."),
            },
        );
    }
    let evenements: Vec<EvenementPdp> = serde_json::from_str(&evenements).unwrap_or_default();
    if etat(&evenements, false) == EtatRecue::Refusee {
        return erreur("id", tr!("Facture refusée : elle ne s'enregistre pas. Le fournisseur doit émettre un avoir."));
    }
    let f: Value = serde_json::from_str(&en_invoice).unwrap_or(Value::Null);
    let avoir = est_avoir(type_code.as_deref());
    let type_document = if avoir { TypeAchat::AvoirFournisseur } else { TypeAchat::FactureFournisseur };
    let commande = if avoir { None } else { commande_citee(conn, reference.as_deref(), Some(fournisseur_id))? };
    let lignes_commande = match &commande {
        Some((c, _)) => lignes_de_commande(conn, *c)?,
        None => Vec::new(),
    };
    let receptions = match &commande {
        Some((c, _)) => crate::achats::factures::receptions_a_facturer(conn, *c)?,
        None => Vec::new(),
    };
    // Avoir : la facture d'origine (BG-3), si elle est enregistrée chez nous.
    let facture_origine: Option<i64> = match f["preceding_invoice_references"].as_array().and_then(|l| l.first()).and_then(|p| texte(&p["reference"]).or_else(|| texte(&p["number"]))) {
        Some(n) if avoir => conn
            .query_row(
                "SELECT id FROM documents_achat WHERE type = 'facture_fournisseur' AND fournisseur_id = ?1 AND numero_fournisseur = ?2 ORDER BY id DESC LIMIT 1",
                params![fournisseur_id, n],
                |r| r.get(0),
            )
            .optional()?,
        _ => None,
    };
    let entete = |lignes: Vec<SaisieLigneAchat>| SaisieAchat {
        type_document,
        fournisseur_id: Some(fournisseur_id),
        date: date_emission.clone(),
        numero_fournisseur: Some(numero.clone()),
        date_reception: recue_le.get(..10).map(str::to_string),
        date_echeance: if avoir { None } else { date_echeance.clone() },
        notes_internes: Some(format!("Reçue par la plateforme (Super PDP n° {identifiant}).")),
        lignes,
        ..Default::default()
    };
    let detaillees = lignes_detaillees(conn, &f, &lignes_commande)?;
    let mut rapide = false;
    let mut tx = conn.transaction()?;
    let mut cree = None;
    if !detaillees.is_empty() {
        let (doc, ht, tva) = inserer_brouillon(&tx, entete(detaillees))?;
        if ht == total_ht && tva == total_tva {
            cree = Some(doc);
        } else {
            // Les totaux ne concordent pas (arrondis, remises) : on reprend le récapitulatif de TVA.
            drop(tx);
            tx = conn.transaction()?;
        }
    }
    let doc = match cree {
        Some(doc) => doc,
        None => {
            rapide = true;
            let lignes = lignes_rapides(&tx, &f, &numero)?;
            if lignes.is_empty() {
                return erreur("lignes", tr!("La facture reçue ne donne ni lignes ni récapitulatif de TVA : saisissez-la à la main."));
            }
            inserer_brouillon(&tx, entete(lignes))?.0
        }
    };
    let cible = RefDocument::new(type_document.as_str(), doc);
    if let Some((c, _)) = &commande {
        liens::lier(&tx, &RefDocument::new(TypeAchat::CommandeFournisseur.as_str(), *c), &cible)?;
        for r in &receptions {
            liens::lier(&tx, &RefDocument::new(TypeAchat::BonReception.as_str(), *r), &cible)?;
        }
    }
    if let Some(origine) = facture_origine {
        liens::lier(&tx, &RefDocument::new(TypeAchat::FactureFournisseur.as_str(), origine), &cible)?;
    }
    {
        let mut stmt = tx.prepare("SELECT format, nom_fichier, mime, contenu FROM factures_recues_fichiers WHERE facture_recue_id = ?1 ORDER BY format DESC")?;
        let fichiers = stmt.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Vec<u8>>(3)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        for (format, nom, type_mime, octets) in fichiers {
            let origine = if format == "original" { "original_pdp" } else { "lisible_pdp" };
            envoi::archiver(&tx, doc, origine, &nom, &type_mime, &octets)?;
        }
    }
    tx.execute("UPDATE factures_recues_pdp SET document_achat_id = ?2 WHERE id = ?1", params![id, doc])?;
    // Code de date d'exigibilité de la TVA (BT-8) « 3 » : le fournisseur a opté pour les débits ;
    // la TVA de ses services se déduit à la facture (comptabilité, phase 10).
    if texte(&f["vat_point_date_code"]).as_deref() == Some("3") {
        tx.execute("UPDATE fournisseurs SET tva_sur_debits = 1 WHERE id = ?1 AND tva_sur_debits = 0", [fournisseur_id])?;
    }
    audit::tracer(&tx, ENTITE, id, ActionAudit::Modification, Some(&json!({ "documentAchatId": doc, "saisieRapide": rapide })))?;
    tx.commit()?;
    repo::lire(conn, doc)
}

/// Une facture d'achat reprise d'une facture reçue à laquelle on a déjà répondu : elle ne se
/// rouvre plus (ce qui a été dit au fournisseur reste).
pub fn repondue(conn: &Connection, document_achat_id: i64) -> Resultat<bool> {
    let json: Option<String> = conn
        .query_row("SELECT evenements_json FROM factures_recues_pdp WHERE document_achat_id = ?1 LIMIT 1", [document_achat_id], |r| r.get(0))
        .optional()?;
    let evenements: Vec<EvenementPdp> = json.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
    Ok(evenements.iter().any(|e| STATUTS_ACHETEUR.contains(&e.code.as_str())))
}

// ---------------------------------------------------------------------------
// Réponses
// ---------------------------------------------------------------------------

fn euros(centimes: i64) -> String {
    let signe = if centimes < 0 { "-" } else { "" };
    let a = centimes.unsigned_abs();
    format!("{signe}{}.{:02}", a / 100, a % 100)
}

/// Contrôle une réponse et prépare son envoi : l'identifiant Super PDP de la facture et le corps
/// de `POST /v1.beta/invoice_events`.
pub fn preparer_reponse(conn: &Connection, id: i64, environnement: &str, s: &SaisieReponse) -> Resultat<(String, Value)> {
    let f = lire(conn, id, environnement)?;
    if !f.actions.contains(&s.reponse.action()) {
        let message = match s.reponse {
            Reponse::PaiementTransmis => tr!("« Paiement transmis » se signale une fois la facture d'achat enregistrée et entièrement payée."),
            Reponse::Refusee => tr!("Cette facture ne peut plus être refusée (déjà approuvée, enregistrée ou refusée)."),
            _ => tr!("Cette réponse n'est pas possible pour cette facture."),
        };
        return erreur("reponse", message);
    }
    let commentaire = s.commentaire.as_deref().map(str::trim).filter(|c| !c.is_empty());
    let motif = s.motif.as_deref().map(str::trim).filter(|m| !m.is_empty());
    let mut detail = serde_json::Map::new();
    match s.reponse {
        Reponse::Refusee | Reponse::EnLitige => {
            // Refus : motif de la liste et commentaire obligatoires (règles G7.08 et G7.25).
            let Some(motif) = motif else { return erreur("motif", tr!("Choisissez le motif.")) };
            if !MOTIFS.contains(&motif) {
                return erreur("motif", tr!("Motif inconnu : « {motif} ».", motif = motif));
            }
            let Some(_) = commentaire else { return erreur("commentaire", tr!("Expliquez en quelques mots au fournisseur ce qui ne va pas.")) };
            detail.insert("reason".into(), json!(motif));
        }
        Reponse::PaiementTransmis => {
            // Montant payé TTC par taux (code MEN), comme le statut « Encaissée ».
            let montants: Vec<Value> = if f.tva.is_empty() {
                vec![json!({ "type_code": "MEN", "amount": euros(f.resume.total_ttc), "currency_code": f.resume.devise })]
            } else {
                f.tva
                    .iter()
                    .map(|t| {
                        json!({
                            "type_code": "MEN",
                            "amount": euros(t.base_ht + t.tva),
                            "value_percent": format!("{}.{:02}", t.taux / 100, t.taux % 100),
                            "currency_code": f.resume.devise,
                        })
                    })
                    .collect()
            };
            detail.insert("reported_data".into(), Value::Array(montants));
        }
        Reponse::Approuvee => {}
    }
    if let Some(c) = commentaire {
        detail.insert("notes".into(), json!([{ "contents": [{ "content": c }] }]));
    }
    let mut corps = json!({ "invoice_id": f.resume.identifiant_pdp.parse::<i64>().unwrap_or_default(), "status_code": s.reponse.code() });
    if !detail.is_empty() {
        corps["details"] = json!([Value::Object(detail)]);
    }
    Ok((f.resume.identifiant_pdp, corps))
}

/// Garde la réponse envoyée (l'événement créé par la plateforme) avec les événements de la facture.
pub fn memoriser_reponse(conn: &mut Connection, id: i64, s: &SaisieReponse, evenement: EvenementPdp) -> Resultat<()> {
    let tx = conn.transaction()?;
    fusionner(&tx, id, std::slice::from_ref(&evenement))?;
    audit::tracer(
        &tx,
        ENTITE,
        id,
        ActionAudit::Modification,
        Some(&json!({ "reponse": s.reponse, "statut": evenement.code, "motif": s.motif, "commentaire": s.commentaire })),
    )?;
    tx.commit()?;
    Ok(())
}
