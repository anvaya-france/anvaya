//! E-reporting et statut « Encaissée » (étape 12C, docs/facture-electronique.md).
//!
//! Ce qui est à déclarer à la plateforme se calcule depuis les factures émises et les
//! encaissements ; rien ne s'écrit avant la transmission, qui garde les données envoyées
//! (`declarations_pdp`, inaltérables). Seuls des montants partent : jamais le nom d'un client.
//! - Statut « Encaissée » (fr:212) d'une facture `b2b`/`b2g` déjà transmise : un par encaissement
//!   affecté, montant encaissé TTC par taux (code MEN, règle G7.45).
//! - Ventes aux particuliers (`b2c`) : une transaction par document et par catégorie (TLB1 biens,
//!   TPS1 services, TNT1 non soumis à la TVA en France), base et TVA par taux ; un avoir en négatif.
//! - Paiements de particuliers et paiements internationaux : montant encaissé TTC par taux.
//! - Factures internationales : les données du Factur-X (modèle EN 16931).
//! - Achats à l'étranger (7E, l'entreprise déclare en tant qu'acheteur) : les factures et avoirs
//!   fournisseurs enregistrés d'un fournisseur établi hors de France, sauf ceux reçus par la
//!   plateforme ; leurs paiements pour des services taxés en France (`role_code` BY).
//!
//! Un paiement ne se déclare que pour des services, hors autoliquidation et hors option pour la
//! TVA sur les débits (spécifications externes DGFiP v3.2, note 119) ; un chèque à sa remise en
//! banque. Un paiement rejeté après sa déclaration se régularise (montants négatifs), sauf un
//! statut « Encaissée », qui ne se retire pas : il est signalé.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::{Datelike, NaiveDate};
use en16931::invoice::Code;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::circuit::Circuit;
use crate::commun::calcul::diviser_arrondi;
use crate::error::{AppError, Resultat};
use crate::impression::{emetteur, facturx};
use crate::achats::model::DocumentAchat;
use crate::achats::TypeAchat;
use crate::commun::saisie::est_france;
use crate::ventes::model::DocumentDetail;
use crate::ventes::{emission, repo, TypeDocument};

/// Régime de TVA déclaré : il fixe le calendrier de l'e-reporting (DGFiP, tableau 13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Regime {
    ReelMensuel,
    ReelTrimestriel,
    Simplifie,
    Franchise,
}

impl Regime {
    /// Valeur `vat_regime` de Super PDP (`PATCH /v1.beta/companies`).
    pub fn superpdp(self) -> &'static str {
        match self {
            Self::ReelMensuel => "monthly",
            Self::ReelTrimestriel => "quarterly",
            Self::Simplifie => "simplified",
            Self::Franchise => "vat_exemption",
        }
    }

    fn colonne(self) -> Option<&'static str> {
        match self {
            Self::ReelMensuel => Some("reel_mensuel"),
            Self::ReelTrimestriel => Some("reel_trimestriel"),
            Self::Simplifie => Some("simplifie"),
            Self::Franchise => None,
        }
    }
}

/// Régime de l'entreprise : la franchise se lit dans `regime_tva`, le reste dans
/// `regime_declaration` (aucun tant qu'il n'est pas choisi).
pub fn regime(conn: &Connection) -> Resultat<Option<Regime>> {
    let (tva, declaration): (String, Option<String>) =
        conn.query_row("SELECT regime_tva, regime_declaration FROM societe LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    if tva == "franchise" {
        return Ok(Some(Regime::Franchise));
    }
    Ok([Regime::ReelMensuel, Regime::ReelTrimestriel, Regime::Simplifie].into_iter().find(|r| r.colonne() == declaration.as_deref()))
}

pub fn enregistrer_regime(conn: &Connection, regime: Regime) -> Resultat<()> {
    let franchise: bool = conn.query_row("SELECT regime_tva = 'franchise' FROM societe LIMIT 1", [], |r| r.get(0))?;
    let colonne = match (regime.colonne(), franchise) {
        (Some(c), false) => c,
        _ => {
            return Err(AppError::validation(
                "regime",
                crate::tr!("La franchise en base de TVA se règle dans Préférences › Société (régime de TVA) ; le calendrier de l'e-reporting en découle."),
            ))
        }
    };
    conn.execute("UPDATE societe SET regime_declaration = ?1", [colonne])?;
    Ok(())
}

/// Option pour la TVA sur les débits (Préférences › Société).
pub fn tva_sur_debits(conn: &Connection) -> Resultat<bool> {
    Ok(conn.query_row("SELECT tva_sur_debits FROM societe LIMIT 1", [], |r| r.get(0))?)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NatureDeclaration {
    /// Statut « Encaissée » (fr:212) d'une facture `b2b`/`b2g`.
    Encaissee,
    B2cTransaction,
    B2cPaiement,
    B2bintFacture,
    B2bintPaiement,
    /// Facture ou avoir d'un fournisseur établi hors de France (7E).
    B2bintFactureAchat,
    /// Paiement d'une facture d'un fournisseur établi hors de France (7E).
    B2bintPaiementAchat,
}

impl NatureDeclaration {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Encaissee => "encaissee",
            Self::B2cTransaction => "b2c_transaction",
            Self::B2cPaiement => "b2c_paiement",
            Self::B2bintFacture => "b2bint_facture",
            Self::B2bintPaiement => "b2bint_paiement",
            Self::B2bintFactureAchat => "b2bint_facture_achat",
            Self::B2bintPaiementAchat => "b2bint_paiement_achat",
        }
    }

    pub fn paiement(self) -> bool {
        matches!(self, Self::Encaissee | Self::B2cPaiement | Self::B2bintPaiement | Self::B2bintPaiementAchat)
    }

    /// Un achat : document d'achat et paiement fournisseur (7E).
    pub fn achat(self) -> bool {
        matches!(self, Self::B2bintFactureAchat | Self::B2bintPaiementAchat)
    }
}

/// Période de transmission d'une opération et date limite de dépôt à la plateforme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Periode {
    pub debut: String,
    pub fin: String,
    pub limite: String,
}

fn jour(a: i32, m: u32, j: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(a, m, j).expect("date valide")
}

fn mois_suivant(a: i32, m: u32) -> (i32, u32) {
    if m == 12 {
        (a + 1, 1)
    } else {
        (a, m + 1)
    }
}

fn fin_de_mois(a: i32, m: u32) -> NaiveDate {
    let (a, m) = mois_suivant(a, m);
    jour(a, m, 1).pred_opt().expect("date valide")
}

/// Période et date limite d'après le tableau 13 des spécifications externes DGFiP (v3.2) :
/// - réel normal mensuel : transactions par décade (limites le 20, le dernier jour du mois, le 10
///   du mois suivant), paiements au mois (le 10 du mois suivant) ;
/// - réel normal trimestriel : au mois, le 10 du mois suivant ;
/// - simplifié : au mois, le dernier jour du mois suivant ;
/// - franchise en base : au bimestre civil, le dernier jour du mois suivant.
pub fn periode(regime: Regime, paiement: bool, date: &str) -> Resultat<Periode> {
    let d = NaiveDate::parse_from_str(date.get(..10).unwrap_or(date), "%Y-%m-%d").map_err(|e| AppError::base(format!("Date « {date} » : {e}")))?;
    let (a, m) = (d.year(), d.month());
    let (a1, m1) = mois_suivant(a, m);
    let (debut, fin, limite) = match (regime, paiement) {
        (Regime::ReelMensuel, false) => match d.day() {
            1..=10 => (jour(a, m, 1), jour(a, m, 10), jour(a, m, 20)),
            11..=20 => (jour(a, m, 11), jour(a, m, 20), fin_de_mois(a, m)),
            _ => (jour(a, m, 21), fin_de_mois(a, m), jour(a1, m1, 10)),
        },
        (Regime::ReelMensuel | Regime::ReelTrimestriel, _) => (jour(a, m, 1), fin_de_mois(a, m), jour(a1, m1, 10)),
        (Regime::Simplifie, _) => (jour(a, m, 1), fin_de_mois(a, m), fin_de_mois(a1, m1)),
        (Regime::Franchise, _) => {
            // Bimestres civils : janvier-février, mars-avril… novembre-décembre.
            let premier = if m % 2 == 1 { m } else { m - 1 };
            let (ap, mp) = mois_suivant(a, premier + 1);
            (jour(a, premier, 1), fin_de_mois(a, premier + 1), fin_de_mois(ap, mp))
        }
    };
    Ok(Periode { debut: debut.to_string(), fin: fin.to_string(), limite: limite.to_string() })
}

/// Montants d'un taux (centimes ; taux en centièmes de pourcent).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MontantTaux {
    pub taux: i64,
    pub base_ht: i64,
    pub tva: i64,
    pub ttc: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatDeclaration {
    ATransmettre,
    /// Pas encore transmissible (chèque à remettre, facture à transmettre d'abord).
    EnAttente,
    Transmise,
    /// Dernière tentative refusée : à transmettre de nouveau.
    Erreur,
    /// Paiement rejeté après un statut « Encaissée » : un statut ne se retire pas.
    ARegulariser,
}

/// Un élément à déclarer : une transaction, une facture internationale ou un paiement.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementEreporting {
    pub cle: String,
    pub nature: NatureDeclaration,
    /// Document de vente ; d'achat pour un achat (`achat`).
    pub document_id: i64,
    /// Facture ou avoir (de vente, ou fournisseur pour un achat).
    pub type_document: TypeDocument,
    pub achat: bool,
    pub numero: String,
    pub circuit: Circuit,
    /// Affectation de l'encaissement, ou du paiement fournisseur pour un achat.
    pub affectation_id: Option<i64>,
    /// Numéro du règlement d'un paiement (ou du paiement fournisseur).
    pub reglement: Option<String>,
    /// Date de l'opération (facture) ou de l'encaissement.
    pub date: String,
    /// Sans régime de TVA choisi : pas de période.
    pub periode: Option<Periode>,
    /// Catégorie d'une transaction (TLB1, TPS1, TNT1).
    pub categorie: Option<String>,
    pub montants: Vec<MontantTaux>,
    pub total_ht: i64,
    pub total_tva: i64,
    pub total_ttc: i64,
    pub regularisation: bool,
    pub etat: EtatDeclaration,
    /// Attente, erreur ou régularisation.
    pub motif: Option<String>,
    pub transmis_le: Option<String>,
    /// Données envoyées (ou qui le seront).
    pub donnees: Value,
}

/// Ce qui est regardé : des opérations datées d'une période, ou un document.
#[derive(Debug, Clone, Copy)]
pub enum Portee<'a> {
    Periode(&'a str, &'a str),
    Document(i64),
    /// Une facture ou un avoir fournisseur (7E).
    DocumentAchat(i64),
}

/// Montant en euros, point décimal (`12.30`, `-4.05`).
fn euros(centimes: i64) -> String {
    let signe = if centimes < 0 { "-" } else { "" };
    let a = centimes.unsigned_abs();
    format!("{signe}{}.{:02}", a / 100, a % 100)
}

/// Taux en pourcent (`20.00`, `5.50`).
fn pourcent(centiemes: i64) -> String {
    format!("{}.{:02}", centiemes / 100, centiemes % 100)
}

fn prorata(montant: i64, part: i64, total: i64) -> i64 {
    if total == 0 {
        0
    } else {
        diviser_arrondi(montant as i128 * part as i128, total as i128) as i64
    }
}

/// Retire les valeurs nulles (la plateforme attend des champs absents plutôt que `null`).
fn sans_nuls(v: Value) -> Value {
    match v {
        Value::Object(o) => Value::Object(o.into_iter().filter(|(_, x)| !x.is_null()).map(|(k, x)| (k, sans_nuls(x))).collect::<Map<_, _>>()),
        Value::Array(a) => Value::Array(a.into_iter().map(sans_nuls).collect()),
        x => x,
    }
}

struct Declaree {
    transmise: bool,
    erreur: Option<String>,
    le: String,
}

fn declarations(conn: &Connection, environnement: &str) -> Resultat<HashMap<String, Declaree>> {
    let mut stmt = conn.prepare("SELECT cle, statut = 'transmise', erreur, transmis_le FROM declarations_pdp WHERE environnement = ?1 ORDER BY id")?;
    let mut map: HashMap<String, Declaree> = HashMap::new();
    for ligne in stmt.query_map([environnement], |r| Ok((r.get::<_, String>(0)?, Declaree { transmise: r.get(1)?, erreur: r.get(2)?, le: r.get(3)? })))? {
        let (cle, d) = ligne?;
        if !map.get(&cle).is_some_and(|x| x.transmise) {
            map.insert(cle, d);
        }
    }
    Ok(map)
}

/// Catégorie de TVA d'un taux : celle de la catégorie comptable du client si elle en a une
/// (K Union européenne, G export, AE autoliquidation), sinon celle du taux.
fn categorie_tva(conn: &Connection, d: &DocumentDetail, taux_tva_id: Option<i64>) -> Resultat<String> {
    if let Some(id) = d.categorie_comptable_id {
        let c: Option<String> = conn.query_row("SELECT categorie_tva FROM categories_comptables WHERE id = ?1", [id], |r| r.get(0)).optional()?.flatten();
        if let Some(c) = c.filter(|c| !c.trim().is_empty()) {
            return Ok(c);
        }
    }
    let c: Option<String> = match taux_tva_id {
        Some(id) => conn.query_row("SELECT categorie_tva FROM taux_tva WHERE id = ?1", [id], |r| r.get(0)).optional()?.flatten(),
        None => None,
    };
    Ok(c.filter(|c| !c.trim().is_empty()).unwrap_or_else(|| "S".into()))
}

/// Document lu une fois, avec la part des services par taux.
struct Document {
    d: DocumentDetail,
    parts: HashMap<i64, (i64, i64)>,
}

impl Document {
    /// (total, services) d'un taux ; un taux absent prend la proportion de tout le document.
    fn part(&self, taux: i64) -> (i64, i64) {
        if let Some(p) = self.parts.get(&taux).filter(|p| p.0 != 0) {
            return *p;
        }
        let (total, services) = self.parts.values().fold((0, 0), |a, p| (a.0 + p.0, a.1 + p.1));
        match (total, self.d.categorie_operation.as_deref()) {
            (0, Some("biens")) => (1, 0),
            (0, _) => (1, 1),
            _ => (total, services),
        }
    }
}

struct Calcul<'a> {
    conn: &'a Connection,
    environnement: &'a str,
    regime: Option<Regime>,
    debits: bool,
    declarees: HashMap<String, Declaree>,
    documents: HashMap<i64, Document>,
    achats: HashMap<i64, Achat>,
}

/// Facture ou avoir fournisseur lu une fois, avec la part des services par taux (7E).
struct Achat {
    d: DocumentAchat,
    /// Code ISO du pays du fournisseur.
    pays: Option<String>,
    /// Catégorie de TVA de la catégorie comptable du fournisseur (K, G, AE…).
    categorie: Option<String>,
    parts: HashMap<i64, (i64, i64)>,
}

impl Achat {
    fn part(&self, taux: i64) -> (i64, i64) {
        if let Some(p) = self.parts.get(&taux).filter(|p| p.0 != 0) {
            return *p;
        }
        let (total, services) = self.parts.values().fold((0, 0), |a, p| (a.0 + p.0, a.1 + p.1));
        if total == 0 {
            (1, 0)
        } else {
            (total, services)
        }
    }

    fn categorie_tva(&self, conn: &Connection, taux_tva_id: Option<i64>) -> Resultat<String> {
        if let Some(c) = &self.categorie {
            return Ok(c.clone());
        }
        let c: Option<String> = match taux_tva_id {
            Some(id) => conn.query_row("SELECT categorie_tva FROM taux_tva WHERE id = ?1", [id], |r| r.get(0)).optional()?.flatten(),
            None => None,
        };
        Ok(c.filter(|c| !c.trim().is_empty()).unwrap_or_else(|| "S".into()))
    }
}

/// Fournisseur établi hors de France : pays de son adresse, catégorie comptable Union européenne
/// ou import (K, G), ou numéro de TVA étranger.
fn etranger(pays: Option<&str>, tva: Option<&str>, categorie: Option<&str>) -> bool {
    let prefixe = tva.map(|t| t.trim().to_uppercase()).filter(|t| t.len() > 2 && t.as_bytes()[..2].iter().all(u8::is_ascii_alphabetic)).map(|t| t[..2].to_string());
    matches!(categorie, Some("K" | "G")) || !est_france(pays.map(str::trim).filter(|p| !p.is_empty())) || prefixe.is_some_and(|p| p != "FR")
}

/// Code pays d'un fournisseur : son adresse, sinon le préfixe de son numéro de TVA (EL : la Grèce).
fn pays_fournisseur(pays: Option<&str>, tva: Option<&str>) -> Option<String> {
    let adresse = crate::commun::pays::code_iso(pays.map(str::trim).filter(|p| !p.is_empty())).filter(|c| *c != "FR");
    if let Some(c) = adresse {
        return Some(c.to_string());
    }
    let tva = tva.map(|t| t.trim().to_uppercase())?;
    let p = tva.get(..2).filter(|p| p.bytes().all(|b| b.is_ascii_alphabetic()))?;
    Some(if p == "EL" { "GR".into() } else { p.to_string() })
}

/// Un paiement fournisseur affecté à l'échéance d'une facture d'achat.
struct PaiementAchat {
    affectation_id: i64,
    document_id: i64,
    numero: String,
    date: String,
    montant: i64,
}

impl<'a> Calcul<'a> {
    fn document(&mut self, id: i64) -> Resultat<&Document> {
        if !self.documents.contains_key(&id) {
            let d = repo::lire(self.conn, id)?;
            let parts = emission::parts_services(self.conn, &d)?;
            self.documents.insert(id, Document { d, parts });
        }
        Ok(&self.documents[&id])
    }

    fn periode(&self, nature: NatureDeclaration, date: &str) -> Resultat<Option<Periode>> {
        self.regime.map(|r| periode(r, nature.paiement(), date)).transpose()
    }

    /// État d'un élément d'après les transmissions ; `attente` : pourquoi il ne part pas encore.
    fn etat(&self, cle: &str, attente: Option<String>) -> (EtatDeclaration, Option<String>, Option<String>) {
        match self.declarees.get(cle) {
            Some(d) if d.transmise => (EtatDeclaration::Transmise, None, Some(d.le.clone())),
            _ if attente.is_some() => (EtatDeclaration::EnAttente, attente, None),
            Some(d) => (EtatDeclaration::Erreur, d.erreur.clone(), Some(d.le.clone())),
            None => (EtatDeclaration::ATransmettre, None, None),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn element(
        &self,
        cle: String,
        nature: NatureDeclaration,
        doc: &DocumentDetail,
        circuit: Circuit,
        date: &str,
        montants: Vec<MontantTaux>,
        donnees: Value,
    ) -> Resultat<ElementEreporting> {
        let (etat, motif, transmis_le) = self.etat(&cle, None);
        Ok(ElementEreporting {
            periode: self.periode(nature, date)?,
            total_ht: montants.iter().map(|m| m.base_ht).sum(),
            total_tva: montants.iter().map(|m| m.tva).sum(),
            total_ttc: montants.iter().map(|m| m.ttc).sum(),
            cle,
            nature,
            document_id: doc.id,
            type_document: doc.type_document,
            achat: false,
            numero: doc.numero.clone().unwrap_or_default(),
            circuit,
            affectation_id: None,
            reglement: None,
            date: date.to_string(),
            categorie: None,
            montants,
            regularisation: false,
            etat,
            motif,
            transmis_le,
            donnees: sans_nuls(donnees),
        })
    }

    /// Ventes à un particulier : une transaction par catégorie ; un avoir en négatif.
    fn transactions_b2c(&mut self, id: i64) -> Resultat<Vec<ElementEreporting>> {
        let debits = self.debits;
        let mut par_categorie: BTreeMap<&'static str, Vec<MontantTaux>> = BTreeMap::new();
        self.document(id)?;
        let doc = &self.documents[&id];
        let signe = if doc.d.type_document == TypeDocument::Avoir { -1 } else { 1 };
        let mut lignes = Vec::new();
        for t in &doc.d.tva {
            lignes.push((categorie_tva(self.conn, &doc.d, t.taux_tva_id)?, t.taux_tva, t.net_ht * signe, t.tva * signe, doc.part(t.taux_tva)));
        }
        for (categorie, taux, ht, tva, (total, services)) in lignes {
            let mut ajouter = |cat: &'static str, ht: i64, tva: i64| {
                if ht != 0 || tva != 0 {
                    par_categorie.entry(cat).or_default().push(MontantTaux { taux, base_ht: ht, tva, ttc: ht + tva });
                }
            };
            if matches!(categorie.as_str(), "G" | "K" | "O") {
                ajouter("TNT1", ht, tva);
            } else {
                let (ht_s, tva_s) = (prorata(ht, services, total), prorata(tva, services, total));
                ajouter("TPS1", ht_s, tva_s);
                ajouter("TLB1", ht - ht_s, tva - tva_s);
            }
        }
        let doc = &doc.d;
        let mut elements = Vec::new();
        for (categorie, montants) in par_categorie {
            let (ht, tva): (i64, i64) = montants.iter().fold((0, 0), |a, m| (a.0 + m.base_ht, a.1 + m.tva));
            let mut donnees = json!({
                "date": doc.date,
                "currency": "EUR",
                "category_code": categorie,
                "tax_exclusive_amount": euros(ht),
                "tax_total": euros(tva),
                "tax_subtotals": montants.iter().map(|m| json!({ "tax_percent": pourcent(m.taux), "taxable_amount": euros(m.base_ht), "tax_total": euros(m.tva) })).collect::<Vec<_>>(),
                "role_code": "SE",
            });
            if debits && categorie == "TPS1" {
                // Option pour la TVA sur les débits : exigible à la date de la facture (UNTDID 2005).
                donnees["tax_due_date_type_code"] = json!("3");
            }
            let cle = format!("{}:{id}:{categorie}", NatureDeclaration::B2cTransaction.as_str());
            let mut e = self.element(cle, NatureDeclaration::B2cTransaction, doc, Circuit::B2c, &doc.date, montants, donnees)?;
            e.categorie = Some(categorie.into());
            elements.push(e);
        }
        Ok(elements)
    }

    /// Facture ou avoir à une entreprise étrangère : les données du Factur-X.
    fn facture_b2bint(&mut self, id: i64) -> Resultat<ElementEreporting> {
        let debits = self.debits;
        let conn = self.conn;
        self.document(id)?;
        let doc = &self.documents[&id].d;
        let f = facturx::modele(conn, doc, &emetteur::du_document(conn, id)?)?;
        let code = |c: &Option<Code>| c.as_ref().map(|c| c.as_str().to_string());
        let partie = |p: &en16931::invoice::Party| {
            json!({
                "country": code(&p.address.country),
                "company_id": p.legal_registration.as_ref().map(|i| i.content().to_string()),
                "company_id_scheme_id": p.legal_registration.as_ref().and_then(|i| i.scheme().map(str::to_string)),
                "tax_registration_id": p.vat_identifier,
                "tax_registration_id_qualifying_id": p.vat_identifier.as_ref().map(|_| "VA"),
            })
        };
        // Exigibilité de la TVA (UNTDID 2005) : 3 date de la facture (option sur les débits),
        // 35 livraison (biens), 432 encaissement (services).
        let exigibilite = code(&f.vat_point_date_code).unwrap_or_else(|| {
            match doc.categorie_operation.as_deref() {
                Some("biens") => "35",
                _ if debits => "3",
                _ => "432",
            }
            .into()
        });
        let donnees = json!({
            "direction": "out",
            "number": f.number,
            "issue_date": f.issue_date.map(|d| d.to_string()),
            "type_code": code(&f.type_code),
            "currency_code": "EUR",
            "tax_due_date_type_code": exigibilite,
            "due_date": f.due_date.map(|d| d.to_string()),
            "notes": f.notes.iter().map(|n| json!({ "subject": code(&n.subject_code), "content": n.note })).collect::<Vec<_>>(),
            "business_process": { "id": f.business_process, "type_id": "urn.cpro.gouv.fr:1p0:ereporting" },
            "seller": partie(&f.seller),
            "buyer": partie(&f.buyer),
            "total": {
                "currency_code": "EUR",
                "tax_exclusive_amount": f.totals.taxable_total.to_string(),
                "tax_amount": f.totals.vat_total.map(|v| v.to_string()).unwrap_or_else(|| "0.00".into()),
            },
            "tax_subtotals": f.vat_breakdown.iter().map(|v| json!({
                "taxable_amount": v.taxable_amount.to_string(),
                "tax_amount": v.tax_amount.to_string(),
                "tax_category": {
                    "code": v.category.as_str(),
                    "percent": v.rate.as_ref().map(ToString::to_string),
                    "exemption_reason": v.exemption_reason,
                    "exemption_reason_code": code(&v.exemption_reason_code),
                },
            })).collect::<Vec<_>>(),
            "references": f.preceding_invoices.iter().map(|p| json!({ "ref_id": p.reference.as_str(), "issue_date": p.issue_date.map(|d| d.to_string()) })).collect::<Vec<_>>(),
            "deliveries": f.delivery.as_ref().and_then(|l| l.date).map(|d| vec![json!({ "date": d.to_string() })]).unwrap_or_default(),
        });
        let signe = if doc.type_document == TypeDocument::Avoir { -1 } else { 1 };
        let montants = doc.tva.iter().map(|t| MontantTaux { taux: t.taux_tva, base_ht: t.net_ht * signe, tva: t.tva * signe, ttc: (t.net_ht + t.tva) * signe }).collect();
        let cle = format!("{}:{id}", NatureDeclaration::B2bintFacture.as_str());
        self.element(cle, NatureDeclaration::B2bintFacture, doc, Circuit::International, &doc.date, montants, donnees)
    }

    /// Facture ou avoir fournisseur, lu une fois (7E).
    fn achat(&mut self, id: i64) -> Resultat<&Achat> {
        if !self.achats.contains_key(&id) {
            let d = crate::achats::repo::lire(self.conn, id)?;
            let (pays, categorie): (Option<String>, Option<String>) = self.conn.query_row(
                "SELECT d.fournisseur_pays, cc.categorie_tva FROM documents_achat d
                   LEFT JOIN categories_comptables cc ON cc.id = d.categorie_comptable_id WHERE d.id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            // Biens : fournitures et marchandises, comptes 60 (sauf 604, prestations) ; le reste : services.
            let mut stmt = self.conn.prepare(
                "SELECT taux_tva, coalesce(sum(total_ht), 0),
                        coalesce(sum(CASE WHEN coalesce(nature, '') IN ('fourniture', 'produit')
                                            OR (coalesce(nature, '') NOT IN ('sous_traitance', 'service', 'main_oeuvre')
                                                AND coalesce(compte_achat, '601') LIKE '60%' AND coalesce(compte_achat, '601') NOT LIKE '604%')
                                          THEN 0 ELSE total_ht END), 0)
                   FROM documents_achat_lignes WHERE document_id = ?1 AND type IN ('article', 'libre') AND total_ht IS NOT NULL
                  GROUP BY taux_tva",
            )?;
            let parts = stmt.query_map([id], |r| Ok((r.get::<_, i64>(0)?, (r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))))?.collect::<rusqlite::Result<_>>()?;
            let pays_iso = pays_fournisseur(pays.as_deref(), d.fournisseur_tva.as_deref());
            let categorie = categorie.filter(|c| !c.trim().is_empty() && c != "S");
            self.achats.insert(id, Achat { d, pays: pays_iso, categorie, parts });
        }
        Ok(&self.achats[&id])
    }

    fn element_achat(&self, cle: String, nature: NatureDeclaration, a: &Achat, date: &str, montants: Vec<MontantTaux>, donnees: Value) -> Resultat<ElementEreporting> {
        let (etat, motif, transmis_le) = self.etat(&cle, None);
        Ok(ElementEreporting {
            periode: self.periode(nature, date)?,
            total_ht: montants.iter().map(|m| m.base_ht).sum(),
            total_tva: montants.iter().map(|m| m.tva).sum(),
            total_ttc: montants.iter().map(|m| m.ttc).sum(),
            cle,
            nature,
            document_id: a.d.id,
            type_document: if a.d.type_document == TypeAchat::AvoirFournisseur { TypeDocument::Avoir } else { TypeDocument::Facture },
            achat: true,
            numero: a.d.numero.clone().unwrap_or_default(),
            circuit: Circuit::International,
            affectation_id: None,
            reglement: None,
            date: date.to_string(),
            categorie: None,
            montants,
            regularisation: false,
            etat,
            motif,
            transmis_le,
            donnees: sans_nuls(donnees),
        })
    }

    /// Facture ou avoir d'un fournisseur établi hors de France : l'entreprise déclare en tant
    /// qu'acheteur (`direction` « in »).
    fn facture_achat(&mut self, id: i64) -> Resultat<ElementEreporting> {
        let debits = self.debits;
        let conn = self.conn;
        let societe = crate::parametres::societe::lire(conn)?;
        self.achat(id)?;
        let a = &self.achats[&id];
        let d = &a.d;
        let avoir = d.type_document == TypeAchat::AvoirFournisseur;
        let (total, services) = a.parts.values().fold((0, 0), |x, p| (x.0 + p.0, x.1 + p.1));
        // Cadre de facturation : B1 biens, S1 services, M1 les deux ; exigibilité de la TVA
        // (UNTDID 2005) : 35 livraison, 3 date de facture (débits), 432 encaissement.
        let (processus, exigibilite) = match (services, debits) {
            (0, _) => ("B1", "35"),
            (s, true) if s == total => ("S1", "3"),
            (s, false) if s == total => ("S1", "432"),
            (_, true) => ("M1", "3"),
            (_, false) => ("M1", "432"),
        };
        let mut sous_totaux = Vec::new();
        for t in &d.tva {
            sous_totaux.push(json!({
                "taxable_amount": euros(t.base_ht),
                "tax_amount": euros(t.tva),
                "tax_category": { "code": a.categorie_tva(conn, t.taux_tva_id)?, "percent": pourcent(t.taux_tva) },
            }));
        }
        let siren = crate::pdp::model::extraire_siren(societe.siret.as_deref());
        let donnees = json!({
            "direction": "in",
            "number": d.numero_fournisseur,
            "issue_date": d.date,
            "type_code": if avoir { "381" } else { "380" },
            "currency_code": "EUR",
            "tax_due_date_type_code": exigibilite,
            "due_date": d.date_echeance,
            "business_process": { "id": processus, "type_id": "urn.cpro.gouv.fr:1p0:ereporting" },
            "seller": {
                "country": a.pays,
                "tax_registration_id": d.fournisseur_tva,
                "tax_registration_id_qualifying_id": d.fournisseur_tva.as_ref().map(|_| "VA"),
            },
            "buyer": {
                "country": "FR",
                "company_id": siren,
                "company_id_scheme_id": siren.as_ref().map(|_| "0002"),
                "tax_registration_id": societe.tva_intracom,
                "tax_registration_id_qualifying_id": societe.tva_intracom.as_ref().map(|_| "VA"),
            },
            "total": { "currency_code": "EUR", "tax_exclusive_amount": euros(d.total_ht), "tax_amount": euros(d.total_tva) },
            "tax_subtotals": sous_totaux,
        });
        let signe = if avoir { -1 } else { 1 };
        let montants = d.tva.iter().map(|t| MontantTaux { taux: t.taux_tva, base_ht: t.base_ht * signe, tva: t.tva * signe, ttc: (t.base_ht + t.tva) * signe }).collect();
        let cle = format!("{}:{id}", NatureDeclaration::B2bintFactureAchat.as_str());
        let date = d.date.clone();
        self.element_achat(cle, NatureDeclaration::B2bintFactureAchat, a, &date, montants, donnees)
    }

    /// Paiement d'une facture d'un fournisseur établi hors de France : la part des services
    /// taxés en France (rien pour des biens, l'autoliquidation ou une opération exonérée), sauf
    /// option pour la TVA sur les débits.
    fn paiement_achat(&mut self, p: &PaiementAchat) -> Resultat<Option<ElementEreporting>> {
        if self.debits {
            return Ok(None);
        }
        let conn = self.conn;
        self.achat(p.document_id)?;
        let a = &self.achats[&p.document_id];
        let poids: Vec<i64> = a.d.tva.iter().map(|t| t.base_ht + t.tva).collect();
        let parts = crate::commun::calcul::repartir_au_prorata(p.montant, &poids);
        let mut montants = Vec::new();
        for (t, ttc) in a.d.tva.iter().zip(parts) {
            if a.categorie_tva(conn, t.taux_tva_id)? != "S" {
                continue;
            }
            let (total, services) = a.part(t.taux_tva);
            let ttc_services = prorata(ttc, services, total);
            let base = prorata(ttc_services, t.base_ht, t.base_ht + t.tva);
            if ttc_services != 0 {
                montants.push(MontantTaux { taux: t.taux_tva, base_ht: base, tva: ttc_services - base, ttc: ttc_services });
            }
        }
        if montants.is_empty() {
            return Ok(None);
        }
        let donnees = json!({
            "invoice_number": a.d.numero_fournisseur,
            "issue_date": a.d.date,
            "payment_date": p.date,
            "role_code": "BY",
            "subtotals": montants.iter().map(|m| json!({ "tax_percent": pourcent(m.taux), "amount": euros(m.ttc), "currency_code": "EUR" })).collect::<Vec<_>>(),
        });
        let cle = format!("{}:{}", NatureDeclaration::B2bintPaiementAchat.as_str(), p.affectation_id);
        let mut e = self.element_achat(cle, NatureDeclaration::B2bintPaiementAchat, a, &p.date, montants, donnees)?;
        e.affectation_id = Some(p.affectation_id);
        e.reglement = Some(p.numero.clone());
        Ok(Some(e))
    }

    /// Un encaissement affecté à une facture : statut « Encaissée » ou paiement à déclarer, et sa
    /// régularisation s'il a été rejeté après sa déclaration.
    fn paiement(&mut self, p: &Encaissement) -> Resultat<Vec<ElementEreporting>> {
        if self.debits {
            return Ok(Vec::new());
        }
        let conn = self.conn;
        let environnement = self.environnement;
        self.document(p.document_id)?;
        let doc = &self.documents[&p.document_id];
        let Some(circuit) = doc.d.circuit else { return Ok(Vec::new()) };
        let nature = match circuit {
            Circuit::B2b | Circuit::B2g => NatureDeclaration::Encaissee,
            Circuit::B2c => NatureDeclaration::B2cPaiement,
            Circuit::International => NatureDeclaration::B2bintPaiement,
        };
        // Part des services de chaque taux encaissé ; rien pour des biens ou l'autoliquidation.
        let mut stmt = conn.prepare("SELECT taux_tva_id, taux, montant_ttc, base_ht, tva FROM affectations_tva WHERE affectation_id = ?1 ORDER BY taux")?;
        let ventilation = stmt
            .query_map([p.affectation_id], |r| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?, r.get::<_, i64>(4)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut montants = Vec::new();
        for (taux_tva_id, taux, ttc, base, tva) in ventilation {
            if categorie_tva(conn, &doc.d, taux_tva_id)? == "AE" {
                continue;
            }
            let (total, services) = doc.part(taux);
            let m = MontantTaux { taux, base_ht: prorata(base, services, total), tva: prorata(tva, services, total), ttc: prorata(ttc, services, total) };
            if m.ttc != 0 {
                montants.push(m);
            }
        }
        if montants.is_empty() {
            return Ok(Vec::new());
        }
        let cle = format!("{}:{}", nature.as_str(), p.affectation_id);
        let transmise = self.declarees.get(&cle).is_some_and(|d| d.transmise);
        if p.annulee_le.is_some() && !transmise {
            // Rejeté ou annulé avant d'être déclaré : rien à déclarer.
            return Ok(Vec::new());
        }
        // Le statut « Encaissée » suit la transmission de la facture.
        let facture_pdp = if nature == NatureDeclaration::Encaissee { identifiant_facture(conn, p.document_id, environnement)? } else { None };
        let etat_facture = super::circuit::etat_plateforme(conn, p.document_id)?;
        let doc = &doc.d;
        let date_paiement = p.date_paiement.clone().unwrap_or_else(|| p.date_reglement.clone());
        let attente = if p.date_paiement.is_none() {
            Some(crate::tr!("Chèque pas encore remis en banque : il se déclare à sa remise."))
        } else if nature == NatureDeclaration::Encaissee && (facture_pdp.is_none() || etat_facture.refusee_ou_rejetee()) {
            Some(if etat_facture.refusee_ou_rejetee() {
                crate::tr!("Facture refusée par le client ou rejetée par la plateforme : pas de statut « Encaissée ».")
            } else {
                crate::tr!("Transmettez d'abord la facture par la plateforme.")
            })
        } else {
            None
        };
        let donnees = |montants: &[MontantTaux], date: &str| -> Value {
            let parts = |m: &MontantTaux| json!({ "tax_percent": pourcent(m.taux), "amount": euros(m.ttc), "currency_code": "EUR" });
            match nature {
                NatureDeclaration::Encaissee => json!({
                    "invoice_id": facture_pdp,
                    "status_code": "fr:212",
                    "details": [{ "reported_data": montants.iter().map(|m| json!({
                        "type_code": "MEN",
                        "amount": euros(m.ttc),
                        "value_percent": pourcent(m.taux),
                        "currency_code": "EUR",
                        "date": date,
                    })).collect::<Vec<_>>() }],
                }),
                NatureDeclaration::B2cPaiement => json!({ "date": date, "subtotals": montants.iter().map(parts).collect::<Vec<_>>() }),
                _ => json!({
                    "invoice_number": doc.numero,
                    "issue_date": doc.date,
                    "payment_date": date,
                    "role_code": "SE",
                    "subtotals": montants.iter().map(parts).collect::<Vec<_>>(),
                }),
            }
        };
        let mut elements = Vec::new();
        let d = donnees(&montants, &date_paiement);
        let mut e = self.element(cle.clone(), nature, doc, circuit, &date_paiement, montants.clone(), d)?;
        if e.etat != EtatDeclaration::Transmise {
            (e.etat, e.motif, e.transmis_le) = self.etat(&cle, attente);
        }
        e.affectation_id = Some(p.affectation_id);
        e.reglement = Some(p.reglement.clone());
        elements.push(e);
        if let Some(annule_le) = &p.annulee_le {
            // Annulée à sa propre date (règlement annulé, répartition corrigée) : la régularisation
            // se déclare le jour de la correction.
            let annule_le = if annule_le.as_str() <= p.date_affectation.as_str() { p.annulation_saisie.as_ref().unwrap_or(annule_le) } else { annule_le };
            let negatifs: Vec<MontantTaux> = montants.iter().map(|m| MontantTaux { taux: m.taux, base_ht: -m.base_ht, tva: -m.tva, ttc: -m.ttc }).collect();
            let cle_annulation = format!("{cle}:annulation");
            let d = donnees(&negatifs, annule_le);
            let mut r = self.element(cle_annulation, nature, doc, circuit, annule_le, negatifs, d)?;
            r.regularisation = true;
            r.affectation_id = Some(p.affectation_id);
            r.reglement = Some(p.reglement.clone());
            if nature == NatureDeclaration::Encaissee {
                r.etat = EtatDeclaration::ARegulariser;
                r.motif = Some(crate::tr!(
                    "Règlement {reglement} rejeté ou annulé après le statut « Encaissée » : un statut ne se retire pas. Prévenez votre client et votre comptable.",
                    reglement = p.reglement
                ));
            }
            elements.push(r);
        }
        Ok(elements)
    }
}

/// Un encaissement affecté à une échéance de facture.
struct Encaissement {
    affectation_id: i64,
    document_id: i64,
    reglement: String,
    date_reglement: String,
    /// Date de l'encaissement ; un chèque : la date de sa remise en banque validée.
    date_paiement: Option<String>,
    annulee_le: Option<String>,
    /// Date de l'affectation, et jour où son annulation a été saisie.
    date_affectation: String,
    annulation_saisie: Option<String>,
}

/// Identifiant Super PDP de la facture transmise dans cet environnement.
fn identifiant_facture(conn: &Connection, document_id: i64, environnement: &str) -> Resultat<Option<i64>> {
    let id: Option<String> = conn
        .query_row(
            "SELECT identifiant_pdp FROM transmissions_pdp
              WHERE document_id = ?1 AND environnement = ?2 AND identifiant_pdp IS NOT NULL ORDER BY id DESC LIMIT 1",
            params![document_id, environnement],
            |r| r.get(0),
        )
        .optional()?;
    Ok(id.and_then(|i| i.parse().ok()))
}

/// Éléments à déclarer de la portée, dans cet environnement (bac à sable ou production).
pub fn elements(conn: &Connection, environnement: &str, portee: Portee<'_>) -> Resultat<Vec<ElementEreporting>> {
    let mut calcul = Calcul {
        conn,
        environnement,
        regime: regime(conn)?,
        debits: tva_sur_debits(conn)?,
        declarees: declarations(conn, environnement)?,
        documents: HashMap::new(),
        achats: HashMap::new(),
    };
    let mut elements = Vec::new();

    let valeurs: Vec<rusqlite::types::Value> = match portee {
        Portee::Periode(du, au) => vec![du.to_string().into(), au.to_string().into()],
        Portee::Document(id) | Portee::DocumentAchat(id) => vec![id.into()],
    };
    if !matches!(portee, Portee::Document(_)) {
        elements.extend(achats(&mut calcul, portee, &valeurs)?);
    }
    let (filtre_documents, filtre_paiements) = match portee {
        // i18n-ignorer : SQL
        Portee::Periode(..) => (
            "d.date BETWEEN ?1 AND ?2",
            "(coalesce(CASE WHEN r.moyen = 'cheque' THEN rc.date END, r.date) BETWEEN ?1 AND ?2 OR a.annulee_le BETWEEN ?1 AND ?2
              OR date(a.annulation_enregistree_le, 'localtime') BETWEEN ?1 AND ?2)",
        ),
        Portee::Document(_) => ("d.id = ?1", "e.document_id = ?1"),
        Portee::DocumentAchat(_) => return Ok(elements),
    };

    let mut stmt = conn.prepare(&format!(
        "SELECT d.id FROM documents_vente d WHERE d.type IN ('facture', 'avoir') AND d.etat = 'emis' AND {filtre_documents} ORDER BY d.date, d.id"
    ))?;
    let documents = stmt.query_map(rusqlite::params_from_iter(&valeurs), |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    for id in documents {
        match calcul.document(id)?.d.circuit {
            Some(Circuit::B2c) => elements.extend(calcul.transactions_b2c(id)?),
            Some(Circuit::International) => elements.push(calcul.facture_b2bint(id)?),
            _ => {}
        }
    }

    let mut stmt = conn.prepare(&format!(
        "SELECT a.id, e.document_id, r.numero, r.date,
                CASE WHEN r.moyen <> 'cheque' THEN r.date WHEN rc.etat = 'validee' THEN rc.date END,
                a.annulee_le, a.date, date(a.annulation_enregistree_le, 'localtime')
           FROM affectations a
           JOIN echeances_clients e ON e.id = a.echeance_id
           JOIN reglements_clients r ON r.id = a.reglement_id
           JOIN documents_vente d ON d.id = e.document_id AND d.type = 'facture' AND d.etat = 'emis'
           LEFT JOIN remises_cheques rc ON rc.id = r.remise_id
          WHERE a.credit_type = 'reglement' AND a.debit_type = 'echeance' AND r.sens = 'encaissement' AND {filtre_paiements}
          ORDER BY a.id"
    ))?;
    let encaissements = stmt
        .query_map(rusqlite::params_from_iter(&valeurs), |r| {
            Ok(Encaissement {
                affectation_id: r.get(0)?,
                document_id: r.get(1)?,
                reglement: r.get(2)?,
                date_reglement: r.get(3)?,
                date_paiement: r.get(4)?,
                annulee_le: r.get(5)?,
                date_affectation: r.get(6)?,
                annulation_saisie: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for p in &encaissements {
        elements.extend(calcul.paiement(p)?);
    }
    if let Portee::Periode(du, au) = portee {
        elements.retain(|e| e.date.as_str() >= du && e.date.as_str() <= au);
    }
    elements.sort_by(|a, b| (a.date.as_str(), a.document_id, a.cle.as_str()).cmp(&(b.date.as_str(), b.document_id, b.cle.as_str())));
    Ok(elements)
}

/// Achats à l'étranger de la portée (7E) : factures et avoirs fournisseurs enregistrés d'un
/// fournisseur établi hors de France et pas reçus par la plateforme, et leurs paiements.
fn achats(calcul: &mut Calcul<'_>, portee: Portee<'_>, valeurs: &[rusqlite::types::Value]) -> Resultat<Vec<ElementEreporting>> {
    let conn = calcul.conn;
    let (filtre_documents, filtre_paiements) = match portee {
        // i18n-ignorer : SQL
        Portee::Periode(..) => ("d.date BETWEEN ?1 AND ?2", "p.date BETWEEN ?1 AND ?2"),
        _ => ("d.id = ?1", "e.document_id = ?1"),
    };
    let declarable = |id: i64| -> Resultat<bool> {
        let ligne: Option<(Option<String>, Option<String>, Option<String>)> = conn
            .query_row(
                "SELECT d.fournisseur_pays, d.fournisseur_tva, cc.categorie_tva FROM documents_achat d
                   LEFT JOIN categories_comptables cc ON cc.id = d.categorie_comptable_id
                  WHERE d.id = ?1 AND d.type IN ('facture_fournisseur', 'avoir_fournisseur') AND d.etat = 'enregistree'
                    AND NOT EXISTS (SELECT 1 FROM factures_recues_pdp r WHERE r.document_achat_id = d.id)",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        Ok(ligne.is_some_and(|(pays, tva, categorie)| etranger(pays.as_deref(), tva.as_deref(), categorie.as_deref())))
    };
    let mut elements = Vec::new();
    let mut stmt = conn.prepare(&format!(
        "SELECT d.id FROM documents_achat d
          WHERE d.type IN ('facture_fournisseur', 'avoir_fournisseur') AND d.etat = 'enregistree' AND {filtre_documents}
          ORDER BY d.date, d.id"
    ))?;
    let documents = stmt.query_map(rusqlite::params_from_iter(valeurs), |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    for id in documents {
        if declarable(id)? {
            elements.push(calcul.facture_achat(id)?);
        }
    }
    let mut stmt = conn.prepare(&format!(
        "SELECT a.id, e.document_id, p.numero, p.date, a.montant
           FROM affectations_fournisseurs a
           JOIN echeances_fournisseurs e ON e.id = a.echeance_id
           JOIN paiements_fournisseurs p ON p.id = a.paiement_id
          WHERE a.credit_type = 'paiement' AND a.debit_type = 'echeance' AND p.sens = 'paiement' AND {filtre_paiements}
          ORDER BY a.id"
    ))?;
    let paiements = stmt
        .query_map(rusqlite::params_from_iter(valeurs), |r| {
            Ok(PaiementAchat { affectation_id: r.get(0)?, document_id: r.get(1)?, numero: r.get(2)?, date: r.get(3)?, montant: r.get(4)? })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for p in &paiements {
        if declarable(p.document_id)? {
            elements.extend(calcul.paiement_achat(p)?);
        }
    }
    Ok(elements)
}

/// Une facture d'achat déjà déclarée (ou dont un paiement l'est) : elle ne se rouvre plus.
pub fn achat_declare(conn: &Connection, document_achat_id: i64) -> Resultat<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM declarations_pdp WHERE document_achat_id = ?1 AND statut = 'transmise')",
        [document_achat_id],
        |r| r.get(0),
    )?)
}

/// Un paiement fournisseur dont une affectation est déclarée : il ne se supprime plus.
pub fn paiement_fournisseur_declare(conn: &Connection, paiement_id: i64) -> Resultat<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM declarations_pdp dp JOIN affectations_fournisseurs a ON a.id = dp.affectation_fournisseur_id
                         WHERE a.paiement_id = ?1 AND dp.statut = 'transmise' AND dp.nature = 'b2bint_paiement_achat')",
        [paiement_id],
        |r| r.get(0),
    )?)
}

/// Un élément prêt à partir.
#[derive(Debug, Clone)]
pub struct Envoi {
    pub cle: String,
    pub nature: NatureDeclaration,
    pub document_id: i64,
    pub affectation_id: Option<i64>,
    pub date: String,
    pub donnees: Value,
}

/// Les éléments de ces clés qui peuvent partir (à transmettre, ou après une erreur), recalculés.
pub fn a_envoyer(conn: &Connection, environnement: &str, cles: &[String]) -> Resultat<Vec<Envoi>> {
    let mut documents = BTreeSet::new();
    let mut achats = BTreeSet::new();
    for cle in cles {
        let mut parties = cle.split(':');
        let (nature, id) = (parties.next().unwrap_or_default(), parties.next().and_then(|x| x.parse::<i64>().ok()));
        let Some(id) = id else { return Err(AppError::validation("cles", crate::tr!("Élément inconnu : « {cle} ».", cle = cle))) };
        match nature {
            "b2c_transaction" | "b2bint_facture" => {
                documents.insert(id);
            }
            "b2bint_facture_achat" => {
                achats.insert(id);
            }
            "b2bint_paiement_achat" => {
                let doc: Option<i64> = conn
                    .query_row(
                        "SELECT e.document_id FROM affectations_fournisseurs a JOIN echeances_fournisseurs e ON e.id = a.echeance_id WHERE a.id = ?1",
                        [id],
                        |r| r.get(0),
                    )
                    .optional()?;
                achats.extend(doc);
            }
            "encaissee" | "b2c_paiement" | "b2bint_paiement" => {
                let doc: Option<i64> = conn
                    .query_row("SELECT e.document_id FROM affectations a JOIN echeances_clients e ON e.id = a.echeance_id WHERE a.id = ?1", [id], |r| r.get(0))
                    .optional()?;
                documents.extend(doc);
            }
            _ => return Err(AppError::validation("cles", crate::tr!("Élément inconnu : « {cle} ».", cle = cle))),
        }
    }
    let mut envois = Vec::new();
    let portees = documents.into_iter().map(Portee::Document).chain(achats.into_iter().map(Portee::DocumentAchat));
    for portee in portees {
        for e in elements(conn, environnement, portee)? {
            if cles.contains(&e.cle) && matches!(e.etat, EtatDeclaration::ATransmettre | EtatDeclaration::Erreur) {
                envois.push(Envoi { cle: e.cle, nature: e.nature, document_id: e.document_id, affectation_id: e.affectation_id, date: e.date, donnees: e.donnees });
            }
        }
    }
    Ok(envois)
}

/// Résultat de la transmission d'un élément.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatDeclaration {
    pub cle: String,
    pub ok: bool,
    pub message: String,
}

/// Garde la tentative et les données envoyées (`resultat` : l'identifiant Super PDP, ou l'erreur).
pub fn enregistrer(conn: &Connection, environnement: &str, envoi: &Envoi, resultat: &Result<String, String>) -> Resultat<ResultatDeclaration> {
    let (statut, identifiant, erreur) = match resultat {
        Ok(id) => ("transmise", Some(id.as_str()).filter(|i| !i.is_empty()), None),
        Err(e) => ("erreur", None, Some(e.as_str())),
    };
    // Un achat garde son document d'achat et son affectation de paiement fournisseur (7E).
    let achat = envoi.nature.achat();
    conn.execute(
        "INSERT INTO declarations_pdp (nature, cle, document_id, affectation_id, document_achat_id, affectation_fournisseur_id,
                                       date_operation, donnees, environnement, statut, identifiant_pdp, erreur)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            envoi.nature.as_str(),
            envoi.cle,
            (!achat).then_some(envoi.document_id),
            envoi.affectation_id.filter(|_| !achat),
            achat.then_some(envoi.document_id),
            envoi.affectation_id.filter(|_| achat),
            envoi.date,
            envoi.donnees.to_string(),
            environnement,
            statut,
            identifiant,
            erreur
        ],
    )?;
    Ok(ResultatDeclaration {
        cle: envoi.cle.clone(),
        ok: resultat.is_ok(),
        message: match resultat {
            Ok(_) => "transmis".into(),
            Err(e) => e.clone(),
        },
    })
}

/// Pour le tableau de bord : l'état de la page E-reporting.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableauEreporting {
    pub regime: Option<Regime>,
    pub tva_sur_debits: bool,
    pub environnement: String,
    pub elements: Vec<ElementEreporting>,
}

pub fn tableau(conn: &Connection, environnement: &str, du: &str, au: &str) -> Resultat<TableauEreporting> {
    Ok(TableauEreporting {
        regime: regime(conn)?,
        tva_sur_debits: tva_sur_debits(conn)?,
        environnement: environnement.to_string(),
        elements: elements(conn, environnement, Portee::Periode(du, au))?,
    })
}
