//! Facture électronique Factur-X, profil EN 16931 : le XML (UN/CEFACT CII) incorporé au PDF/A-3
//! d'une facture ou d'un avoir à l'émission (`factur-x.xml`, relation « Alternative »).
//!
//! Choix pour la France (voir `docs/facturx.md`) : acomptes déduits en lignes négatives
//! (quantité −1) avec la référence des factures d'acompte, situations en 380, facture
//! d'acompte en 386, retenue de garantie en note (montants inchangés), franchise en base en
//! catégorie E (VATEX-FR-FRANCHISE).

use std::collections::HashMap;

use en16931::invoice::{
    Code, Contact, CreditTransfer, DirectDebit, DocumentAllowanceCharge, DocumentTotals, LineAllowanceCharge, LineVat, Party,
    PaymentInstructions, PaymentMeans, PostalAddress, PrecedingInvoice, PriceDetails, VatBreakdown,
};
use en16931::invoice::Delivery;
use en16931::{profiles, Date, DocumentReference, En16931, Identifier, Invoice, InvoiceAmount, InvoiceLine, InvoiceNote, Percentage, Quantity, UnitPriceAmount, Validated};
use en16931_formats::zugferd::{self, EmbedOptions, Metadata};
use rusqlite::{Connection, OptionalExtension};
use rust_decimal::Decimal;
use serde::Deserialize;

use super::emetteur::EmetteurFige;
use crate::commun::calcul::{RemiseGlobale, TypeLigne};
use crate::commun::pays;
use crate::commun::{format, textes};
use crate::error::{AppError, Resultat};
use crate::i18n::Langue;
use crate::tr;
use crate::ventes::mentions::indemnite_recouvrement;
use crate::ventes::model::{DocumentDetail, Ligne};
use crate::ventes::rattachement::Rattachement;
use crate::ventes::{facturation, NatureFacture, TypeDocument};

/// Catégories de TVA proposées dans les réglages (UNTDID 5305).
pub const CATEGORIES_TVA: &[&str] = &["S", "Z", "E", "AE", "K", "G", "O"];

/// Code d'unité UN/ECE (recommandation 20) reconnu par la facture électronique.
pub fn unite_valide(code: &str) -> bool {
    en16931::codes::contains(en16931::codes::generated::UNIT_CODES, code)
}

/// Motif d'exonération VATEX reconnu.
pub fn motif_valide(code: &str) -> bool {
    en16931::codes::contains(en16931::codes::generated::VATEX_CODES, code)
}

/// Vérifie et normalise la catégorie de TVA et le motif d'exonération saisis.
pub fn verifier_categorie(categorie: Option<&str>, motif: Option<&str>) -> Resultat<(Option<String>, Option<String>)> {
    let categorie = categorie.map(|c| c.trim().to_uppercase()).filter(|c| !c.is_empty());
    let motif = motif.map(|m| m.trim().to_uppercase()).filter(|m| !m.is_empty());
    if let Some(c) = &categorie {
        if !CATEGORIES_TVA.contains(&c.as_str()) {
            return Err(AppError::validation("categorieTva", tr!("Catégorie de TVA inconnue.")));
        }
    }
    if let Some(m) = &motif {
        if !motif_valide(m) {
            return Err(AppError::validation("codeExoneration", tr!("Motif d'exonération inconnu (codes VATEX, ex. VATEX-FR-AE).")));
        }
        if categorie.as_deref() == Some("S") {
            return Err(AppError::validation("codeExoneration", tr!("Un taux normal ou réduit n'a pas de motif d'exonération.")));
        }
    }
    Ok((categorie, motif))
}

/// Notes obligatoires d'une facture à un professionnel quand les préférences sont vides, dans
/// la langue du document.
fn penalites_par_defaut(langue: Langue) -> String {
    tr!(langue; "En cas de retard de paiement, pénalités au taux de trois fois le taux d'intérêt légal (art. L441-10 du Code de commerce).")
}

fn escompte_par_defaut(langue: Langue) -> String {
    tr!(langue; "Pas d'escompte pour paiement anticipé.")
}

/// Catégorie de TVA (UNTDID 5305) et motif d'exonération d'une ligne ou d'un groupe.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CategorieTva {
    code: String,
    taux: Option<i64>,
    motif_code: Option<String>,
    motif_texte: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AdresseDetail {
    ligne1: Option<String>,
    ligne2: Option<String>,
    code_postal: Option<String>,
    ville: Option<String>,
    pays: Option<String>,
}

impl AdresseDetail {
    /// Rue, code postal et ville, sans casse ni espaces superflus ; le pays par son code.
    fn cle(&self) -> [String; 5] {
        let net = |t: &Option<String>| t.as_deref().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        [net(&self.ligne1), net(&self.ligne2), net(&self.code_postal), net(&self.ville), pays::code_iso(self.pays.as_deref()).unwrap_or_default().to_string()]
    }

    fn vide(&self) -> bool {
        let c = self.cle();
        c[..4].iter().all(String::is_empty)
    }
}

/// Adresse du chantier, quand elle diffère de l'adresse de facturation (mention obligatoire
/// depuis le 1er septembre 2026 : l'adresse de livraison, BG-15).
fn lieu_distinct(cx: &Contexte) -> Option<&AdresseDetail> {
    let chantier = cx.adresse_chantier.as_ref().filter(|a| !a.vide())?;
    match &cx.adresse_facturation {
        Some(f) if f.cle() == chantier.cle() => None,
        _ => Some(chantier),
    }
}

/// Ce que la base sait en plus du document : adresses détaillées, client, unités, taux,
/// catégorie comptable, moyen de paiement, documents référencés.
struct Contexte {
    adresse_facturation: Option<AdresseDetail>,
    adresse_chantier: Option<AdresseDetail>,
    client_email: Option<String>,
    client_code_service: Option<String>,
    client_particulier: bool,
    unites: HashMap<String, String>,
    taux: HashMap<i64, (String, Option<String>, Option<String>)>,
    /// Taux imposé par la catégorie comptable et sa catégorie de TVA (si elle en précise une).
    categorie: Option<(Option<i64>, Option<String>, Option<String>, Option<String>)>,
    moyen: Option<String>,
    references: HashMap<i64, (String, String)>,
}

fn contexte(conn: &Connection, d: &DocumentDetail) -> Resultat<Contexte> {
    let (facturation_json, chantier_json): (Option<String>, Option<String>) = conn
        .query_row(
            "SELECT adresse_facturation_detail, adresse_chantier_detail FROM documents_vente WHERE id = ?1",
            [d.id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .unwrap_or((None, None));
    let lire_adresse = |json: Option<String>| json.and_then(|j| serde_json::from_str::<AdresseDetail>(&j).ok());
    let (client_email, client_code_service, type_client): (Option<String>, Option<String>, String) = conn.query_row(
        "SELECT email, code_service, type FROM clients WHERE id = ?1",
        [d.client_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let mut stmt = conn.prepare("SELECT code, code_cefact FROM unites WHERE code_cefact IS NOT NULL")?;
    let unites = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?.to_lowercase(), r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    let mut stmt = conn.prepare("SELECT id, categorie_tva, code_exoneration, mention FROM taux_tva")?;
    // Mentions des taux et de la catégorie (motifs d'exonération) : dans la langue du document.
    let mut taux: HashMap<i64, (String, Option<String>, Option<String>)> = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    for (id, (_, _, mention)) in taux.iter_mut() {
        *mention = textes::traduit_option(conn, "taux_tva", *id, "mention", d.langue, mention.as_deref());
    }
    let categorie = match d.categorie_comptable_id {
        Some(id) => conn
            .query_row(
                "SELECT taux_tva_vente_id, categorie_tva, code_exoneration, mention FROM categories_comptables WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, Option<String>>(3)?)),
            )
            .optional()?
            .map(|(impose, code, motif, mention)| {
                (impose, code, motif, textes::traduit_option(conn, "categories_comptables", id, "mention", d.langue, mention.as_deref()))
            }),
        None => None,
    };
    let moyen: Option<String> = match d.condition_paiement_id {
        Some(id) => conn.query_row("SELECT moyen FROM conditions_paiement WHERE id = ?1", [id], |r| r.get(0)).optional()?.flatten(),
        None => None,
    };
    // Factures référencées : facture d'origine d'un avoir, factures d'acompte déduites.
    let mut ids: Vec<i64> = d.lignes.iter().filter_map(|l| l.document_deduit_id).collect();
    ids.extend(d.facture_origine_id);
    let mut references = HashMap::new();
    for id in ids {
        if let Some((numero, date)) = conn
            .query_row("SELECT numero, date FROM documents_vente WHERE id = ?1", [id], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?)))
            .optional()?
        {
            references.insert(id, (numero.unwrap_or_default(), date));
        }
    }
    Ok(Contexte {
        adresse_facturation: lire_adresse(facturation_json),
        adresse_chantier: lire_adresse(chantier_json),
        client_email,
        client_code_service,
        client_particulier: type_client == "particulier",
        unites,
        taux,
        categorie,
        moyen,
        references,
    })
}

fn date(iso: &str) -> Resultat<Date> {
    Date::parse(iso.get(0..10).unwrap_or(iso)).map_err(|e| AppError::base(tr!("Date « {date} » : {erreur}", date = iso, erreur = e)))
}

fn montant(centimes: i64) -> InvoiceAmount {
    InvoiceAmount::from_minor_units(centimes)
}

fn pourcentage(centiemes: i64) -> Percentage {
    Percentage::new(Decimal::new(centiemes, 2).normalize())
}

fn siren(siret: Option<&str>) -> Option<String> {
    let chiffres: String = siret?.chars().filter(char::is_ascii_digit).collect();
    (chiffres.len() >= 9).then(|| chiffres[..9].to_string())
}

fn texte(t: Option<&String>) -> Option<String> {
    t.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// À qui est l'adresse dont le pays n'est pas reconnu : une phrase entière par cas.
#[derive(Clone, Copy)]
enum Qui {
    Entreprise,
    Client,
    Chantier,
    LieuLivraison,
}

/// Code ISO du pays, ou une erreur explicite.
fn pays_iso(texte_pays: Option<&str>, qui: Qui) -> Resultat<Code> {
    match pays::code_iso(texte_pays) {
        Some(code) => Ok(Code::from(code)),
        None => {
            let pays = texte_pays.unwrap_or_default();
            let message = match qui {
                Qui::Entreprise => tr!(
                    "Pays non reconnu pour l'entreprise : « {pays} ». Indiquez-le en toutes lettres (France, Belgique…) ou par son code (FR, BE…).",
                    pays = pays
                ),
                Qui::Client => tr!(
                    "Pays non reconnu pour le client : « {pays} ». Indiquez-le en toutes lettres (France, Belgique…) ou par son code (FR, BE…).",
                    pays = pays
                ),
                Qui::Chantier => tr!(
                    "Pays non reconnu pour l'adresse du chantier : « {pays} ». Indiquez-le en toutes lettres (France, Belgique…) ou par son code (FR, BE…).",
                    pays = pays
                ),
                Qui::LieuLivraison => tr!(
                    "Pays non reconnu pour le lieu de livraison : « {pays} ». Indiquez-le en toutes lettres (France, Belgique…) ou par son code (FR, BE…).",
                    pays = pays
                ),
            };
            Err(AppError::validation("pays", message))
        }
    }
}

fn adresse(a: Option<&AdresseDetail>, qui: Qui) -> Resultat<PostalAddress> {
    let a = a.unwrap_or(&AdresseDetail { ligne1: None, ligne2: None, code_postal: None, ville: None, pays: None });
    Ok(PostalAddress {
        line1: texte(a.ligne1.as_ref()),
        line2: texte(a.ligne2.as_ref()),
        city: texte(a.ville.as_ref()),
        post_code: texte(a.code_postal.as_ref()),
        country: Some(pays_iso(a.pays.as_deref(), qui)?),
        ..PostalAddress::default()
    })
}

/// Catégorie de TVA d'un taux, précisée par la catégorie comptable quand elle impose ce taux.
/// Les motifs écrits par anvaya sont dans la langue du document, comme les mentions des taux et
/// des catégories (`contexte`).
fn categorie_de(cx: &Contexte, langue: Langue, franchise: bool, taux_tva_id: Option<i64>, taux: i64) -> CategorieTva {
    if franchise {
        return CategorieTva {
            code: "E".into(),
            taux: Some(0),
            motif_code: Some("VATEX-FR-FRANCHISE".into()),
            motif_texte: Some(tr!(langue, sens = "motif d'exonération de la facture électronique"; "TVA non applicable, art. 293 B du CGI")),
        };
    }
    if let Some((impose, Some(code), motif, mention)) = &cx.categorie {
        if impose.is_some() && *impose == taux_tva_id {
            return CategorieTva {
                code: code.clone(),
                taux: Some(taux),
                motif_code: motif.clone(),
                motif_texte: mention.clone().or_else(|| motif_par_defaut(langue, code)),
            };
        }
    }
    let (code, motif, mention) = taux_tva_id.and_then(|id| cx.taux.get(&id).cloned()).unwrap_or_else(|| ("S".into(), None, None));
    let motif_texte = if code == "S" { None } else { mention.or_else(|| motif_par_defaut(langue, &code)) };
    CategorieTva { taux: Some(taux), motif_code: if code == "S" { None } else { motif }, motif_texte, code }
}

fn motif_par_defaut(langue: Langue, code: &str) -> Option<String> {
    Some(match code {
        "AE" => tr!(langue, sens = "motif d'exonération de la facture électronique"; "Autoliquidation"),
        "K" => tr!(langue, sens = "motif d'exonération de la facture électronique"; "Livraison intracommunautaire exonérée"),
        "G" => tr!(langue, sens = "motif d'exonération de la facture électronique"; "Exportation hors de l'Union européenne"),
        "E" => tr!(langue, sens = "motif d'exonération de la facture électronique"; "Exonération de TVA"),
        "O" => tr!(langue, sens = "motif d'exonération de la facture électronique"; "Hors du champ de la TVA"),
        _ => return None,
    })
}

/// Processus métier (BT-23) : B(iens), S(ervices), M(ixte) ; 4 pour la facture définitive
/// après acomptes, 1 sinon.
fn processus(d: &DocumentDetail) -> String {
    let lettre = match d.categorie_operation.as_deref() {
        Some("biens") => "B",
        Some("mixte") => "M",
        _ => "S",
    };
    let definitive = d.lignes.iter().any(|l| l.type_ligne == TypeLigne::Deduction);
    format!("{lettre}{}", if definitive && d.type_document == TypeDocument::Facture { 4 } else { 1 })
}

/// BT-127 d'une sous-ligne : la ligne (BT-126) à laquelle elle se rattache.
fn note_rattachement(langue: Langue, r: Rattachement, parent: usize) -> String {
    match r {
        Rattachement::EcoContribution => tr!(langue; "Éco-contribution de la ligne {ligne}", ligne = parent),
        Rattachement::QuantiteOfferte => tr!(langue; "Unités offertes de la ligne {ligne}", ligne = parent),
        Rattachement::Obligatoire => tr!(langue; "Article obligatoire de la ligne {ligne}", ligne = parent),
        Rattachement::AjoutConfiguration => tr!(langue; "Article ajouté par la configuration de la ligne {ligne}", ligne = parent),
    }
}

fn ligne_facture(cx: &Contexte, franchise: bool, d: &DocumentDetail, l: &Ligne, numero: usize, parent: Option<usize>) -> InvoiceLine {
    let langue = d.langue;
    let categorie = categorie_de(cx, langue, franchise, l.taux_tva_id, l.taux_tva);
    let total = l.total_ht.unwrap_or(0);
    let designation = l.designation.lines().next().unwrap_or("").trim().to_string();
    let designation = if designation.is_empty() { tr!(langue, sens = "désignation d'une ligne sans texte, facture électronique"; "Ligne") } else { designation };
    let taux = categorie.taux.map(pourcentage);
    let mut ligne;
    if l.type_ligne == TypeLigne::Deduction {
        // Acompte déduit : quantité −1 au prix (positif) de l'acompte.
        ligne = InvoiceLine::new(numero.to_string(), designation, Quantity::new(Decimal::NEGATIVE_ONE), "C62", montant(total), categorie.code.as_str(), taux);
        ligne = ligne.with_price(PriceDetails { net_price: UnitPriceAmount::new(Decimal::new(-total, 2)), ..PriceDetails::default() });
        if let Some((numero_acompte, _)) = l.document_deduit_id.and_then(|id| cx.references.get(&id)) {
            ligne = ligne.with_note(tr!(langue; "Déduction de l'acompte {numero}", numero = numero_acompte));
        }
    } else if l.montant.is_some() {
        // Montant imposé (acompte, situation) : 1 × le montant.
        ligne = InvoiceLine::new(numero.to_string(), designation, Quantity::new(Decimal::ONE), "C62", montant(total), categorie.code.as_str(), taux);
        ligne = ligne.with_price(PriceDetails { net_price: UnitPriceAmount::new(Decimal::new(total, 2)), ..PriceDetails::default() });
        if let Some(s) = facturation::situation_de_ligne(l).filter(|_| matches!(d.nature, NatureFacture::Situation | NatureFacture::Solde)) {
            ligne = ligne.with_note(tr!(
                langue;
                "Avancement cumulé {avancement} du marché de {marche}",
                avancement = format::pourcent(langue, s.avancement),
                marche = format::euros(langue, s.marche)
            ));
        }
    } else {
        let unite = l.unite.as_deref().map(str::to_lowercase).and_then(|u| cx.unites.get(&u).cloned()).unwrap_or_else(|| "C62".into());
        ligne = InvoiceLine::new(numero.to_string(), designation, Quantity::new(Decimal::new(l.quantite, 3).normalize()), unite.as_str(), montant(total), categorie.code.as_str(), taux);
        ligne = ligne.with_price(PriceDetails { net_price: UnitPriceAmount::new(Decimal::new(l.prix_unitaire, 4).normalize()), ..PriceDetails::default() });
        if l.remise > 0 {
            // Remise de ligne : brut (quantité × prix) moins net.
            let brut = crate::commun::calcul::diviser_arrondi(l.quantite as i128 * l.prix_unitaire as i128, 100_000) as i64;
            ligne.allowances.push(LineAllowanceCharge {
                amount: montant(brut - total),
                base_amount: Some(montant(brut)),
                percentage: Some(pourcentage(l.remise)),
                reason: Some(tr!(langue, sens = "remise de prix"; "Remise")),
                reason_code: Some(Code::from("95")),
            });
        }
    }
    if let (Some(r), Some(p)) = (l.rattachement, parent) {
        let note = note_rattachement(langue, r, p);
        ligne.note = Some(match ligne.note.take() {
            Some(autre) => format!("{note} - {autre}"),
            None => note,
        });
    }
    // La suite de la désignation (un texte de devis sur plusieurs lignes), puis la description :
    // rien de ce que montre le PDF ne manque (audit).
    let suite: Vec<&str> = l.designation.lines().skip(1).map(str::trim).filter(|x| !x.is_empty()).collect();
    let description = match (suite.is_empty(), texte(l.description.as_ref())) {
        (true, d) => d,
        (false, None) => Some(suite.join("\n")),
        (false, Some(d)) => Some(format!("{}\n{d}", suite.join("\n"))),
    };
    ligne.item.description = description;
    ligne.item.seller_identifier = texte(l.code.as_ref());
    ligne
}

/// Modèle EN 16931 du document (facture ou avoir). `numero` : celui du document, ou
/// « BROUILLON » pour contrôler un brouillon.
pub fn modele(conn: &Connection, d: &DocumentDetail, e: &EmetteurFige) -> Resultat<Invoice> {
    let langue = d.langue;
    let cx = contexte(conn, d)?;
    let s = &e.societe;
    let franchise = s.regime_tva == "franchise";
    let numero = d.numero.clone().unwrap_or_else(|| "BROUILLON".into()); // i18n-ignorer : numéro technique d'un brouillon contrôlé, jamais émis
    let type_code = match (d.type_document, d.nature) {
        (TypeDocument::Avoir, _) => "381",
        (_, NatureFacture::Acompte) => "386",
        _ => "380",
    };
    let mut b = Invoice::builder(&profiles::EN16931, numero.clone(), date(&d.date)?, type_code, "EUR").business_process(processus(d));
    if d.type_document == TypeDocument::Avoir {
        b = b.credit_note();
    }

    // Vendeur.
    let siren_vendeur = siren(s.siret.as_deref());
    let mut vendeur = Party::new(
        e.nom_legal.clone(),
        PostalAddress {
            line1: texte(s.adresse_ligne1.as_ref()),
            line2: texte(s.adresse_ligne2.as_ref()),
            city: texte(s.ville.as_ref()),
            post_code: texte(s.code_postal.as_ref()),
            country: Some(pays_iso(s.pays.as_deref(), Qui::Entreprise)?),
            ..PostalAddress::default()
        },
    );
    vendeur.trading_name = texte(s.nom_commercial.as_ref());
    vendeur.legal_registration = siren_vendeur.clone().map(|v| Identifier::schemed(v, "0002"));
    vendeur.vat_identifier = texte(s.tva_intracom.as_ref());
    if vendeur.vat_identifier.is_none() {
        // Franchise en base : pas de numéro de TVA, le SIREN sert de référence fiscale (BT-32).
        vendeur.tax_registration = siren_vendeur.clone();
    }
    let legal: Vec<String> = [
        texte(s.immatriculation.as_ref()),
        s.capital.filter(|c| *c > 0).map(|c| tr!(langue; "{forme} au capital de {capital}", forme = s.forme_juridique, capital = format::euros(langue, c))),
    ]
        .into_iter()
        .flatten()
        .collect();
    vendeur.additional_legal_information = (!legal.is_empty()).then(|| legal.join(" - "));
    if let Some(v) = &siren_vendeur {
        vendeur.electronic_address = Identifier::eas(v.clone(), "0225").ok();
    }
    if s.email.is_some() || s.telephone.is_some() {
        vendeur.contact = Contact { name: None, phone: texte(s.telephone.as_ref()), email: texte(s.email.as_ref()) };
    }

    // Acheteur.
    let mut acheteur = Party::new(d.client_nom.clone(), adresse(cx.adresse_facturation.as_ref(), Qui::Client)?);
    let siren_client = siren(d.client_siret.as_deref());
    // SIREN (schéma 0002) en France ; ailleurs, le numéro du pays sans schéma (BT-47-1 facultatif).
    acheteur.legal_registration = siren_client
        .clone()
        .map(|v| Identifier::schemed(v, "0002"))
        .or_else(|| texte(d.client_identifiant.as_ref()).map(Identifier::new));
    acheteur.vat_identifier = texte(d.client_tva.as_ref());
    acheteur.electronic_address = match (&siren_client, texte(cx.client_email.as_ref())) {
        (Some(v), _) => Identifier::eas(v.clone(), "0225").ok(),
        (None, Some(email)) => Identifier::eas(email, "EM").ok(),
        _ => None,
    };
    if let Some(c) = texte(d.contact.as_ref()) {
        acheteur.contact = Contact { name: Some(c), phone: None, email: None };
    }
    b = b.seller(vendeur).buyer(acheteur);

    if let Some(reference) = texte(d.reference_client.as_ref()) {
        b = b.purchase_order_reference(reference);
    }
    if let Some(service) = texte(cx.client_code_service.as_ref()) {
        b = b.buyer_reference(service);
    }
    if let Some(echeance) = d.date_echeance.as_deref() {
        b = b.due_date(date(echeance)?);
    }

    // Lignes.
    let lignes: Vec<&Ligne> = d.lignes.iter().filter(|l| l.type_ligne.a_un_montant() || l.type_ligne == TypeLigne::Deduction).collect();
    let mut total_lignes = 0i64;
    for (i, l) in lignes.iter().enumerate() {
        total_lignes += l.total_ht.unwrap_or(0);
        let parent = l.ligne_rattachee_id.and_then(|p| lignes.iter().position(|x| x.id == p)).map(|p| p + 1);
        b = b.line(ligne_facture(&cx, franchise, d, l, i + 1, parent));
    }

    // Remise globale : une remise de document par groupe de TVA.
    let mut groupes: Vec<(CategorieTva, i64, i64)> = Vec::new();
    let mut remises: Vec<(CategorieTva, i64, i64)> = Vec::new();
    for t in &d.tva {
        let c = categorie_de(&cx, langue, franchise, t.taux_tva_id, t.taux_tva);
        if let Some(g) = groupes.iter_mut().find(|(x, _, _)| *x == c) {
            g.1 += t.net_ht;
            g.2 += t.tva;
        } else {
            groupes.push((c.clone(), t.net_ht, t.tva));
        }
        if t.remise != 0 {
            // Base de la remise : le taux sans l'éco-contribution, jamais remisée.
            let eco: i64 = d
                .lignes
                .iter()
                .filter(|l| l.rattachement == Some(Rattachement::EcoContribution) && l.taux_tva_id == t.taux_tva_id && l.taux_tva == t.taux_tva)
                .map(|l| l.total_ht.unwrap_or(0))
                .sum();
            remises.push((c, t.remise, t.base_ht - eco));
        }
    }
    let pourcentage_remise = match d.remise_globale {
        RemiseGlobale::Pourcentage(p) => Some(p),
        _ => None,
    };
    for (c, remise, base) in &remises {
        b = b.allowance(DocumentAllowanceCharge {
            amount: montant(*remise),
            base_amount: pourcentage_remise.map(|_| montant(*base)),
            percentage: pourcentage_remise.map(pourcentage),
            vat: LineVat { category: Code::from(c.code.as_str()), rate: c.taux.map(pourcentage) },
            reason: Some(tr!(langue, sens = "remise de prix"; "Remise")),
            reason_code: Some(Code::from("95")),
        });
    }
    for (c, base, tva) in &groupes {
        b = b.vat_breakdown(VatBreakdown {
            taxable_amount: montant(*base),
            tax_amount: montant(*tva),
            category: Code::from(c.code.as_str()),
            rate: c.taux.map(pourcentage),
            exemption_reason: c.motif_texte.clone(),
            exemption_reason_code: c.motif_code.as_deref().map(Code::from),
        });
    }
    let remise_totale: i64 = remises.iter().map(|(_, r, _)| r).sum();
    let t = &d.totaux;
    b = b.totals(DocumentTotals {
        line_total: montant(total_lignes),
        allowance_total: (remise_totale != 0).then(|| montant(remise_totale)),
        charge_total: None,
        taxable_total: montant(t.total_ht),
        vat_total: Some(montant(t.total_tva)),
        vat_total_accounting: None,
        gross_total: montant(t.total_ttc),
        paid: None,
        rounding: None,
        due: montant(t.total_ttc),
    });

    // Paiement.
    let banque = e.banque.as_ref().filter(|b| b.iban.is_some());
    let mut paiement = match (cx.moyen.as_deref(), banque) {
        (Some("virement") | None, Some(banque)) => PaymentInstructions {
            means_code: Some(Code::from("58")),
            means: Some(PaymentMeans::CreditTransfer(vec![CreditTransfer {
                account_identifier: banque.iban.as_ref().map(|i| i.chars().filter(|c| !c.is_whitespace()).collect()),
                account_name: None,
                provider_identifier: texte(banque.bic.as_ref()),
            }])),
            ..PaymentInstructions::default()
        },
        (Some("cheque"), _) => PaymentInstructions { means_code: Some(Code::from("20")), ..PaymentInstructions::default() },
        (Some("carte"), _) => PaymentInstructions { means_code: Some(Code::from("48")), ..PaymentInstructions::default() },
        (Some("especes"), _) => PaymentInstructions { means_code: Some(Code::from("10")), ..PaymentInstructions::default() },
        (Some("prelevement"), _) => PaymentInstructions {
            means_code: Some(Code::from("59")),
            means: Some(PaymentMeans::DirectDebit(DirectDebit { mandate_reference: None, creditor_identifier: texte(s.ics.as_ref()), debited_account: None })),
            ..PaymentInstructions::default()
        },
        (Some(autre), _) => PaymentInstructions { means_code: Some(Code::from("1")), means_text: Some(autre.into()), ..PaymentInstructions::default() },
        (None, None) => PaymentInstructions { means_code: Some(Code::from("1")), ..PaymentInstructions::default() },
    };
    paiement.remittance_information = Some(numero.clone());
    if d.type_document == TypeDocument::Facture {
        b = b.payment(paiement);
    }
    let mut conditions: Vec<String> = Vec::new();
    conditions.extend(texte(d.condition_paiement.as_ref()));
    if t.retenue_garantie != 0 {
        conditions.push(tr!(
            langue;
            "Retenue de garantie de {pourcent} ({montant} TTC) : net à payer {net}",
            pourcent = format::pourcent(langue, d.retenue_pourcent),
            montant = format::euros(langue, t.retenue_garantie),
            net = format::euros(langue, t.net_a_payer)
        ));
    }
    if conditions.is_empty() && d.type_document == TypeDocument::Facture {
        conditions.push(tr!(langue, sens = "conditions de paiement de la facture électronique"; "Paiement à réception de la facture"));
    }
    if !conditions.is_empty() {
        b = b.payment_terms(conditions.join(". "));
    }

    // Livraison : date (BT-72) ; adresse (BG-15) du chantier quand elle diffère de celle de
    // facturation, et toujours pour une livraison intracommunautaire (pays de livraison).
    let date_livraison = d.date_livraison.as_deref().unwrap_or(&d.date);
    let mut livraison = Delivery { date: Some(date(date_livraison)?), ..Delivery::default() };
    if let Some(lieu) = lieu_distinct(&cx) {
        livraison.address = Some(adresse(Some(lieu), Qui::Chantier)?);
    } else if groupes.iter().any(|(c, _, _)| c.code == "K") {
        let lieu = cx.adresse_chantier.as_ref().filter(|a| !a.vide()).or(cx.adresse_facturation.as_ref());
        livraison.address = Some(adresse(lieu, Qui::LieuLivraison)?);
    }
    b = b.delivery(livraison);

    // Notes : mentions du document (codes PMD, PMT, AAB pour les pénalités, l'indemnité, l'escompte),
    // chaque code une seule fois (BR-FR-06).
    let mut sujets: Vec<&str> = Vec::new();
    for m in &d.mentions {
        let sujet = match m.code.as_str() {
            "penalites" => Some("PMD"),
            "indemnite" if !cx.client_particulier => Some("PMT"),
            "indemnite" => continue,
            "escompte" => Some("AAB"),
            _ => None,
        }
        .filter(|c| !sujets.contains(c));
        let note = InvoiceNote::new(m.texte.clone());
        b = b.note(match sujet {
            Some(code) => {
                sujets.push(code);
                note.with_subject(code)
            }
            None => note,
        });
    }
    // Facture à une entreprise ou à un organisme public (plateforme) : les trois notes sont
    // obligatoires (BR-FR-05), avoirs compris.
    if crate::pdp::circuit::circuit_document(conn, d.id)?.par_plateforme() {
        let p = crate::parametres::documents::lire_dans(conn, langue)?;
        // Pénalités, escompte : textes des Préférences dans la langue du document (leur
        // traduction, sinon le français), sinon les textes par défaut dans cette langue.
        let ou = |t: &str, defaut: String| Some(t.trim()).filter(|t| !t.is_empty()).map(str::to_string).unwrap_or(defaut);
        for (code, texte) in [
            ("PMD", ou(&p.penalites_retard, penalites_par_defaut(langue))),
            ("PMT", indemnite_recouvrement(langue)),
            ("AAB", ou(&p.escompte, escompte_par_defaut(langue))),
        ] {
            if !sujets.contains(&code) {
                b = b.note(InvoiceNote::new(texte).with_subject(code));
            }
        }
    }

    let mut facture = b.build();
    // Option pour la TVA sur les débits (BT-8 « date de la facture ») : prestations de services
    // seulement, la TVA sur les biens est due à la livraison.
    if s.tva_sur_debits && !franchise && d.categorie_operation.as_deref() != Some("biens") {
        facture.vat_point_date_code = Some(Code::from("3"));
    }
    // Factures précédentes : facture d'origine d'un avoir, factures d'acompte déduites.
    let mut precedentes: Vec<i64> = d.facture_origine_id.into_iter().collect();
    precedentes.extend(d.lignes.iter().filter_map(|l| l.document_deduit_id));
    precedentes.dedup();
    for id in precedentes {
        if let Some((numero_ref, date_ref)) = cx.references.get(&id) {
            facture.preceding_invoices.push(PrecedingInvoice { reference: DocumentReference::new(numero_ref.clone()), issue_date: Some(date(date_ref)?) });
        }
    }
    Ok(facture)
}

/// Règles EN 16931 non respectées, en français.
fn messages(rapport: &en16931::ValidationReport) -> Vec<String> {
    rapport
        .fatal()
        .map(|f| {
            let traduit = match f.rule.as_str() {
                // Raisons listées après « Facture électronique incomplète : » (séparées par « ; »).
                "BR-S-02" | "BR-S-2" | "BR-CO-26" => Some(tr!("le numéro de TVA de l'entreprise est obligatoire (Préférences › Société)")),
                "BR-AE-02" | "BR-AE-2" => Some(tr!("l'autoliquidation demande le numéro de TVA de l'entreprise et celui du client")),
                "BR-IC-02" | "BR-IC-2" => {
                    Some(tr!("une livraison intracommunautaire demande le numéro de TVA de l'entreprise et celui du client"))
                }
                "BR-IC-12" => Some(tr!("une livraison intracommunautaire demande le pays de livraison")),
                "BR-08" | "BR-09" => Some(tr!("l'adresse de l'entreprise est incomplète (Préférences › Société)")),
                "BR-10" | "BR-11" => Some(tr!("l'adresse du client est incomplète")),
                "BR-CO-25" => Some(tr!("la facture doit indiquer une échéance ou des conditions de paiement")),
                _ => None,
            };
            match traduit {
                Some(t) => format!("{t} ({})", f.rule),
                None => tr!("règle {regle} : {message}", regle = f.rule, message = f.message),
            }
        })
        .collect()
}

/// Contrôle le modèle ; les règles non respectées, en français, si le contrôle échoue.
pub fn valider(facture: Invoice) -> Result<Validated<En16931>, Vec<String>> {
    Validated::<En16931>::new(facture).map_err(|rejet| messages(rejet.report()))
}

/// Incorpore le XML Factur-X au PDF/A-3b rendu par Typst ; refus en français si une règle
/// EN 16931 n'est pas respectée.
pub fn incorporer(conn: &Connection, d: &DocumentDetail, e: &EmetteurFige, pdf: &[u8], titre: &str) -> Resultat<Vec<u8>> {
    let facture = modele(conn, d, e)?;
    let preuve = valider(facture).map_err(|m| AppError::validation("facturx", tr!("Facture électronique incomplète : {raisons}.", raisons = m.join(" ; "))))?;
    let options = EmbedOptions {
        metadata: Some(Metadata { title: titre.to_string(), subject: format!("{titre} - {}", d.client_nom), author: e.nom_legal.clone() }),
        ..EmbedOptions::default()
    };
    zugferd::embed(pdf, &preuve, &options).map_err(|err| AppError::base(format!("Factur-X : {err}")))
}

/// Points qui empêcheraient la facture électronique, à corriger avant l'émission (brouillons).
pub fn avertissements(conn: &Connection, d: &DocumentDetail, e: &EmetteurFige) -> Vec<String> {
    match modele(conn, d, e) {
        Err(err) => vec![tr!("Facture électronique : {erreur}", erreur = err)],
        Ok(facture) => match valider(facture) {
            Ok(_) => Vec::new(),
            Err(m) => m.into_iter().map(|x| tr!("Facture électronique : {raison}.", raison = x)).collect(),
        },
    }
}
