//! Mentions légales d'un document de vente, calculées à partir de la fiche de l'entreprise,
//! des réglages des documents, du client et du contenu du document.
//!
//! Fonction pure : elle ne lit rien en base. Les mentions sont recalculées à chaque lecture
//! d'un brouillon, puis figées (JSON) à la finalisation d'un devis ou à l'émission d'une facture.
//!
//! Sources (décembre 2026) :
//! - devis de travaux : arrêté du 24 janvier 2017 (dépannage, réparation, entretien), art. L111-1
//!   du Code de la consommation ; gestion des déchets : art. L541-21-2-3 du Code de l'environnement ;
//! - assurance décennale : art. L243-2 du Code des assurances ;
//! - qualifications (RGE…) : à faire figurer sur les devis et les factures pour les aides à la
//!   rénovation énergétique (MaPrimeRénov', CEE) ;
//! - médiateur de la consommation : art. L616-1 du Code de la consommation ;
//! - contrat hors établissement : art. L221-10 et L221-18 du Code de la consommation ;
//! - TVA à taux réduit (10 % et 5,5 %) : la certification du client figure sur le devis ou la
//!   facture depuis le 1er mars 2025 (art. 278-0 bis A et 279-0 bis du CGI, BOI-LETTRE-000280) ;
//! - autoliquidation : art. 283-2 nonies du CGI ; franchise : art. 293 B du CGI.

use serde::{Deserialize, Serialize};

use super::{NatureFacture, TypeDocument};
use crate::clients::model::TypeClient;
use crate::commun::calcul::pourcentage_de;
use crate::commun::format;
use crate::i18n::{langue_interface, Langue};
use crate::parametres::documents::ParametresDocuments;
use crate::parametres::societe::Societe;
use crate::tr;

/// Emplacement d'une mention sur le document imprimé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Zone {
    /// Sous l'en-tête (validité, travaux, lieu).
    Entete,
    /// Sous le récapitulatif de TVA (autoliquidation, franchise).
    Totaux,
    /// Bas de page (assurance, médiateur, acompte…).
    Pied,
    /// Zone de signature du client (bon pour accord, certification de TVA).
    Signature,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mention {
    pub code: String,
    pub zone: Zone,
    pub texte: String,
}

/// Taux de TVA présent sur les lignes du document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TauxUtilise {
    /// Centièmes de %.
    pub taux: i64,
    pub mention: Option<String>,
}

pub struct Contexte<'a> {
    /// Langue du document : celle des mentions calculées (les avertissements sont des messages
    /// d'écran, dans la langue de l'interface).
    pub langue: Langue,
    pub type_document: TypeDocument,
    /// Date du document (ISO) : une qualification échue à cette date n'est pas imprimée.
    pub date: Option<&'a str>,
    pub societe: &'a Societe,
    pub parametres: &'a ParametresDocuments,
    pub client_type: TypeClient,
    /// Mention de la catégorie comptable du client (prioritaire sur celle du taux).
    pub categorie_mention: Option<&'a str>,
    pub taux: &'a [TauxUtilise],
    /// Centimes.
    pub total_ttc: i64,
    pub date_validite: Option<&'a str>,
    pub date_debut_travaux: Option<&'a str>,
    pub duree_travaux: Option<&'a str>,
    pub adresse_chantier: Option<&'a str>,
    pub gestion_dechets: Option<&'a str>,
    pub acompte_pourcent: Option<i64>,
    pub hors_etablissement: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MentionsCalculees {
    pub mentions: Vec<Mention>,
    pub avertissements: Vec<String>,
}

/// Attestation du client pour le taux de TVA de 10 %, à signer sur le devis.
pub fn certification_10_devis(langue: Langue) -> String {
    tr!(langue; "Je soussigné(e) …… certifie que les travaux réalisés concernent des locaux \
à usage d'habitation achevés depuis plus de deux ans et qu'ils n'auront pas pour effet, sur une période de deux ans au \
plus, de concourir à la production d'un immeuble neuf au sens du 2° du 2 du I de l'article 257 du CGI, ni d'entraîner \
une augmentation de la surface de plancher des locaux existants supérieure à 10 %.")
}

/// Attestation du client pour le taux de TVA de 5,5 %, à signer sur le devis.
pub fn certification_55_devis(langue: Langue) -> String {
    tr!(langue; "Je soussigné(e) …… (Nom, prénoms) certifie, en qualité de preneur de la \
prestation, que les travaux réalisés concernent des locaux à usage d'habitation achevés depuis plus de deux ans, qu'ils \
n'auront pas pour effet, sur une période de deux ans au plus, de concourir à la production d'un immeuble neuf au sens du \
2° du 2 du I de l'article 257 du CGI, ni d'entraîner une augmentation de la surface de plancher des locaux existants \
supérieure à 10 % et qu'ils ont la nature de travaux de rénovation énergétique.")
}

/// Certification du taux de TVA de 10 % par le règlement de la facture.
pub fn certification_10_facture(langue: Langue) -> String {
    tr!(langue; "Par le règlement de la présente facture, le client certifie, en qualité de \
preneur de la prestation, que les travaux réalisés concernent des locaux à usage d'habitation achevés depuis plus de deux \
ans, qu'ils n'ont pas eu pour effet, sur une période de deux ans au plus, de concourir à la production d'un immeuble neuf \
au sens du 2° du 2 du I de l'article 257 du CGI, ni d'entraîner une augmentation de la surface de plancher des locaux \
existants supérieure à 10 %.")
}

/// Certification du taux de TVA de 5,5 % par le règlement de la facture.
pub fn certification_55_facture(langue: Langue) -> String {
    tr!(langue; "Par le règlement de la présente facture, le client certifie, en qualité de \
preneur de la prestation, que les travaux réalisés concernent des locaux à usage d'habitation achevés depuis plus de deux \
ans, qu'ils n'ont pas eu pour effet, sur une période de deux ans au plus, de concourir à la production d'un immeuble neuf \
au sens du 2° du 2 du I de l'article 257 du CGI, ni d'entraîner une augmentation de la surface de plancher des locaux \
existants supérieure à 10 % et qu'ils ont la nature de travaux de rénovation énergétique.")
}

/// Ce qu'il faut savoir d'une facture ou d'un avoir pour en écrire les mentions.
#[derive(Debug, Clone, Default)]
pub struct ContexteFacture {
    pub nature: NatureFacture,
    pub avoir: bool,
    pub date: String,
    /// Échéance calculée (aperçu sur un brouillon, figée à l'émission).
    pub date_echeance: Option<String>,
    pub date_livraison: Option<String>,
    pub client_siret: Option<String>,
    /// Numéro de TVA du client (obligatoire pour une autoliquidation ou une livraison
    /// intracommunautaire, art. 242 nonies A de l'annexe II du CGI).
    pub client_tva: Option<String>,
    /// Numéro d'identification d'un client établi hors de France.
    pub client_identifiant: Option<String>,
    pub adresse_facturation: Option<String>,
    pub adresse_livraison: Option<String>,
    /// biens, services ou mixte.
    pub categorie_operation: Option<String>,
    /// Contrat facturé : son type (devis ou commande) et son numéro.
    pub contrat: Option<(TypeDocument, String)>,
    pub acompte_pourcent: Option<i64>,
    /// Acomptes déduits : numéro, date, TTC déduit (centimes).
    pub acomptes_deduits: Vec<(String, String, i64)>,
    /// Situation : numéro, avancement global cumulé (centièmes de %).
    pub situation: Option<(i64, i64)>,
    /// Retenue de garantie : pourcentage, montant TTC retenu, date de libération.
    pub retenue: Option<(i64, i64, Option<String>)>,
    /// Devis où le client a certifié le taux réduit : numéro, date.
    pub devis_certifie: Option<(String, String)>,
    /// Taux réduits certifiés sur ce devis (1000, 550).
    pub taux_certifies: Vec<i64>,
    /// Avoir : facture d'origine (numéro, date).
    pub facture_origine: Option<(String, String)>,
}

fn une_ligne(adresse: &str) -> String {
    adresse.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ")
}

fn non_vide(v: Option<&str>) -> Option<&str> {
    v.map(str::trim).filter(|s| !s.is_empty())
}

/// Qualifications de l'entreprise (étape G3) : « Qualifications : RGE Qualibat n° 12345
/// (isolation, valable jusqu'au 31/12/2027) ; Handibat. » Celles qui sont échues à la date du
/// document sont laissées de côté, avec un avertissement (message d'écran).
fn qualifications(langue: Langue, s: &Societe, date: Option<&str>, avertissements: &mut Vec<String>) -> Option<String> {
    let mut parties = Vec::new();
    for q in &s.qualifications {
        let fin = non_vide(q.valide_jusqu_au.as_deref());
        if let (Some(fin), Some(date)) = (fin, non_vide(date)) {
            if fin < date {
                avertissements.push(tr!(
                    "Qualification « {nom} » échue le {date} : elle n'est pas imprimée.",
                    nom = q.nom,
                    date = format::date(langue_interface(), fin)
                ));
                continue;
            }
        }
        let mut texte = q.nom.trim().to_string();
        if let Some(numero) = non_vide(q.numero.as_deref()) {
            texte = tr!(langue, sens = "qualification de l'entreprise suivie de son numéro"; "{nom} n° {numero}", nom = texte, numero = numero);
        }
        let mut details: Vec<String> = non_vide(q.domaine.as_deref()).map(str::to_string).into_iter().collect();
        if let Some(fin) = fin {
            details.push(tr!(langue, sens = "fin de validité d'une qualification"; "valable jusqu'au {date}", date = format::date(langue, fin)));
        }
        if !details.is_empty() {
            texte.push_str(&format!(" ({})", details.join(", ")));
        }
        parties.push(texte);
    }
    let liste = parties.join(&tr!(langue, sens = "séparateur d'une liste de qualifications"; " ; "));
    match parties.len() {
        0 => None,
        1 => Some(tr!(langue; "Qualification : {liste}.", liste = liste)),
        _ => Some(tr!(langue; "Qualifications : {liste}.", liste = liste)),
    }
}

pub fn calculer(c: &Contexte<'_>) -> MentionsCalculees {
    match c.type_document {
        TypeDocument::Devis => devis(c),
        // Factures et avoirs : `calculer_facture` ; commandes et livraisons : pas de mentions.
        _ => MentionsCalculees::default(),
    }
}

/// Indemnité forfaitaire due par un professionnel en retard de paiement (facture et Factur-X).
pub fn indemnite_recouvrement(langue: Langue) -> String {
    tr!(langue; "Indemnité forfaitaire pour frais de recouvrement en cas de retard de paiement : 40 € (art. L441-10 et D441-5 du Code de commerce).")
}

/// Mention de la franchise en base de TVA.
pub fn tva_non_applicable(langue: Langue) -> String {
    tr!(langue; "TVA non applicable, art. 293 B du CGI.")
}

/// Mentions du régime de TVA (sous les totaux) : franchise, catégorie, taux, TVA sur les débits.
/// Les mentions de la catégorie et des taux sont des textes saisis, déjà dans la langue du document.
fn regime_tva(c: &Contexte<'_>, m: &mut MentionsCalculees) {
    let langue = c.langue;
    let mut ajouter = |code: &str, texte: String| m.mentions.push(Mention { code: code.into(), zone: Zone::Totaux, texte });
    if c.societe.regime_tva == "franchise" {
        ajouter("franchise", tva_non_applicable(langue));
        return;
    }
    if let Some(mention) = non_vide(c.categorie_mention) {
        ajouter("tva", mention.to_string());
    } else {
        let mut vues: Vec<&str> = Vec::new();
        for t in c.taux {
            if let Some(texte) = non_vide(t.mention.as_deref()) {
                if !vues.contains(&texte) {
                    vues.push(texte);
                    ajouter("tva", texte.to_string());
                }
            }
        }
    }
    if c.societe.tva_sur_debits {
        ajouter("tva_debits", tr!(langue; "Option pour le paiement de la taxe d'après les débits."));
    }
}

/// « Situation de travaux » (bâtiment), « Facture d'avancement » sinon (étape G2).
pub fn titre_situation(langue: Langue, s: &Societe) -> String {
    if s.travaux() {
        tr!(langue; "Situation de travaux")
    } else {
        tr!(langue; "Facture d'avancement")
    }
}

/// Lieu imprimé d'un devis ou d'une commande, selon l'activité (étape G2).
pub fn libelle_lieu(langue: Langue, s: &Societe) -> String {
    match s.activite.as_str() {
        "travaux" => tr!(langue; "Lieu d'exécution des travaux"),
        "services" => tr!(langue; "Lieu d'intervention"),
        _ => tr!(langue; "Lieu de livraison"),
    }
}

/// Mention du lieu d'un devis : « Lieu d'exécution des travaux : 12 rue des Lilas, 69007 Lyon. »
fn mention_lieu(langue: Langue, s: &Societe, adresse: &str) -> String {
    match s.activite.as_str() {
        "travaux" => tr!(langue; "Lieu d'exécution des travaux : {adresse}.", adresse = adresse),
        "services" => tr!(langue; "Lieu d'intervention : {adresse}.", adresse = adresse),
        _ => tr!(langue; "Lieu de livraison : {adresse}.", adresse = adresse),
    }
}

fn mention_operation(langue: Langue, categorie: &str) -> String {
    match categorie {
        "biens" => tr!(langue; "Catégorie de l'opération : Livraison de biens."),
        "services" => tr!(langue; "Catégorie de l'opération : Prestation de services."),
        _ => tr!(langue; "Catégorie de l'opération : Livraison de biens et prestation de services."),
    }
}

/// Mention d'une facture d'acompte : pourcentage et contrat facultatifs.
fn mention_acompte(langue: Langue, pourcent: Option<String>, contrat: Option<&(TypeDocument, String)>) -> String {
    match (pourcent, contrat) {
        (None, None) => tr!(langue; "Facture d'acompte."),
        (Some(p), None) => tr!(langue; "Facture d'acompte de {pourcent}.", pourcent = p),
        (None, Some((TypeDocument::Devis, n))) => tr!(langue; "Facture d'acompte sur devis {contrat}.", contrat = n),
        (Some(p), Some((TypeDocument::Devis, n))) => tr!(langue; "Facture d'acompte de {pourcent} sur devis {contrat}.", pourcent = p, contrat = n),
        (None, Some((_, n))) => tr!(langue; "Facture d'acompte sur commande {contrat}.", contrat = n),
        (Some(p), Some((_, n))) => tr!(langue; "Facture d'acompte de {pourcent} sur commande {contrat}.", pourcent = p, contrat = n),
    }
}

fn mention_situation(langue: Langue, titre: String, numero: i64, avancement: String, contrat: Option<&(TypeDocument, String)>) -> String {
    match contrat {
        None => tr!(langue; "{titre} n° {numero} - avancement cumulé {avancement}.", titre = titre, numero = numero, avancement = avancement),
        Some((TypeDocument::Devis, n)) => tr!(
            langue;
            "{titre} n° {numero} (devis {contrat}) - avancement cumulé {avancement}.",
            titre = titre,
            numero = numero,
            contrat = n,
            avancement = avancement
        ),
        Some((_, n)) => tr!(
            langue;
            "{titre} n° {numero} (commande {contrat}) - avancement cumulé {avancement}.",
            titre = titre,
            numero = numero,
            contrat = n,
            avancement = avancement
        ),
    }
}

fn mention_solde(langue: Langue, contrat: Option<&(TypeDocument, String)>) -> String {
    match contrat {
        None => tr!(langue; "Facture de solde."),
        Some((TypeDocument::Devis, n)) => tr!(langue; "Facture de solde sur devis {contrat}.", contrat = n),
        Some((_, n)) => tr!(langue; "Facture de solde sur commande {contrat}.", contrat = n),
    }
}

/// Mentions d'une facture ou d'un avoir (art. 242 nonies A, annexe II du CGI ; art. L441-9 et
/// L441-10 du Code de commerce ; certification de TVA réduite depuis le 1er mars 2025), dans la
/// langue du document (`c.langue`).
pub fn calculer_facture(c: &Contexte<'_>, f: &ContexteFacture) -> MentionsCalculees {
    let langue = c.langue;
    let date = |iso: &str| format::date(langue, iso);
    let euros = |centimes: i64| format::euros(langue, centimes);
    let pourcent = |centiemes: i64| format::pourcent(langue, centiemes);
    let mut m = MentionsCalculees::default();
    let mut entete: Vec<(&str, String)> = Vec::new();
    if f.avoir {
        if let Some((numero, jour)) = &f.facture_origine {
            entete.push(("facture_origine", tr!(langue; "Avoir sur facture n° {numero} du {date}.", numero = numero, date = date(jour))));
        }
    } else {
        match f.nature {
            NatureFacture::Acompte => {
                entete.push(("acompte", mention_acompte(langue, f.acompte_pourcent.map(pourcent), f.contrat.as_ref())));
            }
            NatureFacture::Situation => {
                if let Some((n, avancement)) = f.situation {
                    entete.push(("situation", mention_situation(langue, titre_situation(langue, c.societe), n, pourcent(avancement), f.contrat.as_ref())));
                }
            }
            NatureFacture::Solde => entete.push(("solde", mention_solde(langue, f.contrat.as_ref()))),
            NatureFacture::Standard => {}
        }
        if let Some(livraison) = non_vide(f.date_livraison.as_deref()).filter(|l| *l != f.date) {
            entete.push(("date_livraison", tr!(langue; "Date de la livraison ou de l'exécution : {date}.", date = date(livraison))));
        }
        if let (Some(livraison), facturation) = (non_vide(f.adresse_livraison.as_deref()), non_vide(f.adresse_facturation.as_deref())) {
            if Some(livraison) != facturation {
                entete.push(("adresse_livraison", tr!(langue; "Adresse de livraison : {adresse}.", adresse = une_ligne(livraison))));
            }
        }
    }
    if let Some(categorie) = non_vide(f.categorie_operation.as_deref()) {
        entete.push(("operation", mention_operation(langue, categorie)));
    }
    if let Some(siret) = non_vide(f.client_siret.as_deref()) {
        entete.push(("siren_client", tr!(langue; "SIREN du client : {siren}.", siren = &siret[..siret.len().min(9)])));
    }
    if let Some(identifiant) = non_vide(f.client_identifiant.as_deref()) {
        entete.push(("identifiant_client", tr!(langue; "N° d'identification du client : {numero}.", numero = identifiant)));
    }
    if let Some(tva) = non_vide(f.client_tva.as_deref()) {
        entete.push(("tva_client", tr!(langue; "N° de TVA du client : {numero}.", numero = tva)));
    }
    m.mentions.extend(entete.into_iter().map(|(code, texte)| Mention { code: code.into(), zone: Zone::Entete, texte }));

    regime_tva(c, &mut m);
    let mut ajouter = |code: &str, zone: Zone, texte: String| m.mentions.push(Mention { code: code.into(), zone, texte });
    if !f.avoir {
        if let Some(texte) = qualifications(langue, c.societe, Some(f.date.as_str()), &mut m.avertissements) {
            ajouter("qualifications", Zone::Pied, texte);
        }
    }
    for (numero, jour, ttc) in &f.acomptes_deduits {
        ajouter(
            "acompte_deduit",
            Zone::Totaux,
            tr!(langue; "Acompte {numero} du {date} déduit : {montant} TTC.", numero = numero, date = date(jour), montant = euros(*ttc)),
        );
    }
    if let Some((taux, montant, liberation)) = &f.retenue {
        let texte = match liberation.as_deref() {
            Some(jour) => tr!(
                langue;
                "Retenue de garantie de {pourcent} (loi n° 71-584 du 16 juillet 1971), soit {montant} TTC, libérable le {date}.",
                pourcent = pourcent(*taux),
                montant = euros(*montant),
                date = date(jour)
            ),
            None => tr!(
                langue;
                "Retenue de garantie de {pourcent} (loi n° 71-584 du 16 juillet 1971), soit {montant} TTC, libérable un an après la réception des travaux.",
                pourcent = pourcent(*taux),
                montant = euros(*montant)
            ),
        };
        ajouter("retenue", Zone::Totaux, texte);
    }

    if !f.avoir {
        match non_vide(f.date_echeance.as_deref()) {
            Some(e) if e != f.date => ajouter("echeance", Zone::Pied, tr!(langue; "Date d'échéance : {date}.", date = date(e))),
            _ => ajouter("echeance", Zone::Pied, tr!(langue; "Paiement à réception de la facture.")),
        }
        // Pénalités, escompte, mentions de facture : textes des Préférences, dans la langue du document.
        if let Some(p) = non_vide(Some(c.parametres.penalites_retard.as_str())) {
            ajouter("penalites", Zone::Pied, p.to_string());
        }
        if c.parametres.indemnite_recouvrement && c.client_type != TypeClient::Particulier {
            ajouter("indemnite", Zone::Pied, indemnite_recouvrement(langue));
        }
        if let Some(e) = non_vide(Some(c.parametres.escompte.as_str())) {
            ajouter("escompte", Zone::Pied, e.to_string());
        }
    }
    if let Some(t) = non_vide(Some(c.parametres.mentions_facture.as_str())) {
        ajouter("mentions_facture", Zone::Pied, t.to_string());
    }

    // Attestation de TVA réduite : travaux sur des locaux d'habitation (bâtiment seulement).
    if c.societe.regime_tva != "franchise" && !f.avoir && c.societe.travaux() {
        for (taux, code) in [(1000, "certification_tva_10"), (550, "certification_tva_5_5")] {
            if !c.taux.iter().any(|t| t.taux == taux) {
                continue;
            }
            match (&f.devis_certifie, f.taux_certifies.contains(&taux)) {
                (Some((numero, jour)), true) => ajouter(
                    code,
                    Zone::Signature,
                    tr!(
                        langue;
                        "Taux réduit de TVA à {taux} : certification du client sur le devis {numero} du {date}.",
                        taux = pourcent(taux),
                        numero = numero,
                        date = date(jour)
                    ),
                ),
                _ => ajouter(code, Zone::Signature, if taux == 1000 { certification_10_facture(langue) } else { certification_55_facture(langue) }),
            }
        }
    }
    m
}

/// Mentions d'un devis, dans la langue du document (`c.langue`) ; les avertissements sont des
/// messages d'écran.
fn devis(c: &Contexte<'_>) -> MentionsCalculees {
    let langue = c.langue;
    let date = |iso: &str| format::date(langue, iso);
    let mut m = MentionsCalculees::default();
    let mut ajouter = |code: &str, zone: Zone, texte: String| m.mentions.push(Mention { code: code.into(), zone, texte });
    let franchise = c.societe.regime_tva == "franchise";
    let particulier = c.client_type == TypeClient::Particulier;

    // En-tête : validité, travaux, lieu.
    match non_vide(c.date_validite) {
        Some(d) => ajouter("validite", Zone::Entete, tr!(langue; "Devis valable jusqu'au {date}.", date = date(d))),
        None => m.avertissements.push(tr!("Date de validité du devis non précisée.")),
    }
    // Travaux du bâtiment : début, durée, lieu et déchets (devis de travaux) ; ailleurs, le lieu
    // de livraison ou d'intervention s'il est indiqué (étape G2).
    let travaux = c.societe.travaux();
    let debut = non_vide(c.date_debut_travaux).filter(|_| travaux);
    let duree = non_vide(c.duree_travaux).filter(|_| travaux);
    if debut.is_some() || duree.is_some() {
        let mut parties = Vec::new();
        if let Some(d) = debut {
            parties.push(tr!(langue; "Date de début des travaux : {date}.", date = date(d)));
        }
        if let Some(d) = duree {
            parties.push(tr!(langue; "Durée estimée : {duree}.", duree = d));
        }
        ajouter("travaux", Zone::Entete, parties.join(" "));
    }
    if travaux && debut.is_none() {
        m.avertissements.push(tr!("Date de début des travaux non précisée."));
    }
    match non_vide(c.adresse_chantier) {
        Some(a) => ajouter("chantier", Zone::Entete, mention_lieu(langue, c.societe, &une_ligne(a))),
        None if travaux => m.avertissements.push(tr!("Adresse du chantier non précisée.")),
        None => {}
    }

    // Totaux : régime de TVA (mentions de catégorie et de taux : textes saisis, traduits par l'appelant).
    if franchise {
        ajouter("franchise", Zone::Totaux, tva_non_applicable(langue));
    } else if let Some(mention) = non_vide(c.categorie_mention) {
        ajouter("tva", Zone::Totaux, mention.to_string());
    } else {
        let mut vues: Vec<&str> = Vec::new();
        for t in c.taux {
            if let Some(texte) = non_vide(t.mention.as_deref()) {
                if !vues.contains(&texte) {
                    vues.push(texte);
                    ajouter("tva", Zone::Totaux, texte.to_string());
                }
            }
        }
    }

    // Pied de page.
    let s = c.societe;
    if let Some(nom) = non_vide(s.assurance_nom.as_deref()) {
        let mut tete = if travaux {
            tr!(langue; "Assurance professionnelle (garantie décennale) : {nom}", nom = nom)
        } else {
            tr!(langue; "Assurance professionnelle : {nom}", nom = nom)
        };
        if let Some(adresse) = non_vide(s.assurance_adresse.as_deref()) {
            tete.push_str(&format!(", {}", une_ligne(adresse)));
        }
        let mut parties = vec![tete];
        if let Some(police) = non_vide(s.assurance_police.as_deref()) {
            parties.push(tr!(langue; "contrat n° {police}", police = police));
        }
        if let Some(zone) = non_vide(s.assurance_zone.as_deref()) {
            parties.push(tr!(langue; "couverture géographique : {zone}", zone = zone));
        }
        ajouter("assurance", Zone::Pied, format!("{}.", parties.join(" - ")));
    }
    if let Some(texte) = qualifications(langue, s, c.date, &mut m.avertissements) {
        ajouter("qualifications", Zone::Pied, texte);
    }
    if particulier {
        if let Some(nom) = non_vide(s.mediateur_nom.as_deref()) {
            let texte = match non_vide(s.mediateur_site.as_deref()) {
                Some(site) => tr!(
                    langue;
                    "En cas de litige, vous pouvez recourir gratuitement au médiateur de la consommation : {nom} ({site}).",
                    nom = nom,
                    site = site
                ),
                None => tr!(langue; "En cas de litige, vous pouvez recourir gratuitement au médiateur de la consommation : {nom}.", nom = nom),
            };
            ajouter("mediateur", Zone::Pied, texte);
        }
    }
    match non_vide(c.gestion_dechets).filter(|_| travaux) {
        Some(texte) => ajouter("dechets", Zone::Pied, tr!(langue; "Gestion des déchets : {texte}", texte = texte)),
        None if travaux => m.avertissements.push(tr!("Gestion des déchets non précisée (modalités d'enlèvement, de tri et point de collecte).")),
        None => {}
    }
    if let Some(p) = c.acompte_pourcent.filter(|p| *p > 0) {
        ajouter(
            "acompte",
            Zone::Pied,
            tr!(
                langue;
                "Acompte de {pourcent} à la commande, soit {montant} TTC.",
                pourcent = format::pourcent(langue, p),
                montant = format::euros(langue, pourcentage_de(c.total_ttc, p))
            ),
        );
    }
    if particulier && c.hors_etablissement {
        ajouter(
            "hors_etablissement",
            Zone::Pied,
            tr!(
                langue;
                "Contrat conclu hors établissement : vous disposez d'un délai de rétractation de 14 jours à compter de \
                 la signature (art. L221-18 du Code de la consommation), et aucun paiement ne peut être exigé avant \
                 l'expiration d'un délai de 7 jours (art. L221-10)."
            ),
        );
    }

    // Signature : bon pour accord (texte des Préférences, traduit par l'appelant) et certification de TVA à
    // taux réduit.
    if let Some(texte) = non_vide(Some(c.parametres.mentions_devis.as_str())) {
        ajouter("bon_pour_accord", Zone::Signature, texte.to_string());
    }
    if !franchise && travaux {
        if c.taux.iter().any(|t| t.taux == 1000) {
            ajouter("certification_tva_10", Zone::Signature, certification_10_devis(langue));
        }
        if c.taux.iter().any(|t| t.taux == 550) {
            ajouter("certification_tva_5_5", Zone::Signature, certification_55_devis(langue));
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parametres() -> ParametresDocuments {
        ParametresDocuments {
            validite_devis_jours: 30,
            acompte_pourcent: 3000,
            retenue_garantie_active: false,
            retenue_garantie_pourcent: 500,
            penalites_retard: "Pénalités".into(),
            indemnite_recouvrement: true,
            escompte: "Pas d'escompte.".into(),
            mentions_devis: "Devis gratuit. Bon pour accord.".into(),
            mentions_facture: String::new(),
            conditions_generales: String::new(),
            mention_dechets: String::new(),
            condition_clients: None,
            condition_fournisseurs: None,
            cgv_devis: true,
            cgv_commande: false,
            cgv_facture: false,
            rib_sur_factures: true,
            dessin_configures: true,
            tolerance_prix_achat: 0,
        }
    }

    fn societe() -> Societe {
        Societe {
            raison_sociale: "Atelier du Chêne".into(),
            assurance_nom: Some("MAAF Pro".into()),
            assurance_police: Some("DEC-42".into()),
            assurance_zone: Some("France métropolitaine".into()),
            mediateur_nom: Some("Médiateur du bâtiment".into()),
            mediateur_site: Some("www.mediateur.fr".into()),
            ..Default::default()
        }
    }

    fn contexte<'a>(s: &'a Societe, p: &'a ParametresDocuments, taux: &'a [TauxUtilise]) -> Contexte<'a> {
        Contexte {
            langue: Langue::Fr,
            type_document: TypeDocument::Devis,
            date: Some("2026-12-01"),
            societe: s,
            parametres: p,
            client_type: TypeClient::Particulier,
            categorie_mention: None,
            taux,
            total_ttc: 132_000,
            date_validite: Some("2026-12-31"),
            date_debut_travaux: Some("2027-01-15"),
            duree_travaux: Some("3 jours"),
            adresse_chantier: Some("12 rue des Lilas\n69007 Lyon"),
            gestion_dechets: Some("évacuation en déchèterie professionnelle."),
            acompte_pourcent: Some(3000),
            hors_etablissement: false,
        }
    }

    fn codes(m: &MentionsCalculees) -> Vec<&str> {
        m.mentions.iter().map(|x| x.code.as_str()).collect()
    }

    #[test]
    fn devis_complet_pour_un_particulier_a_10_pour_cent() {
        let (s, p) = (societe(), parametres());
        let taux = [TauxUtilise { taux: 1000, mention: None }];
        let m = calculer(&contexte(&s, &p, &taux));
        assert!(m.avertissements.is_empty(), "{:?}", m.avertissements);
        assert_eq!(
            codes(&m),
            ["validite", "travaux", "chantier", "assurance", "mediateur", "dechets", "acompte", "bon_pour_accord", "certification_tva_10"]
        );
        let texte = |code: &str| m.mentions.iter().find(|x| x.code == code).unwrap().texte.clone();
        assert_eq!(texte("validite"), "Devis valable jusqu'au 31/12/2026.");
        assert_eq!(texte("chantier"), "Lieu d'exécution des travaux : 12 rue des Lilas, 69007 Lyon.");
        assert_eq!(texte("acompte"), "Acompte de 30 % à la commande, soit 396,00 € TTC.");
        assert!(texte("assurance").contains("MAAF Pro - contrat n° DEC-42 - couverture géographique : France métropolitaine"));
        assert!(texte("certification_tva_10").starts_with("Je soussigné(e)"));
        assert_eq!(m.mentions.iter().find(|x| x.code == "certification_tva_10").unwrap().zone, Zone::Signature);
    }

    /// Hors travaux du bâtiment (étape G2) : ni début, ni déchets, ni décennale, ni attestation de
    /// TVA réduite ; le lieu de livraison ou d'intervention s'il est indiqué.
    #[test]
    fn devis_hors_travaux_du_batiment() {
        let p = parametres();
        let taux = [TauxUtilise { taux: 1000, mention: None }];
        let s = Societe { activite: "fabrication_vente".into(), ..societe() };
        let m = calculer(&contexte(&s, &p, &taux));
        assert_eq!(codes(&m), ["validite", "chantier", "assurance", "mediateur", "acompte", "bon_pour_accord"]);
        let texte = |m: &MentionsCalculees, code: &str| m.mentions.iter().find(|x| x.code == code).unwrap().texte.clone();
        assert_eq!(texte(&m, "chantier"), "Lieu de livraison : 12 rue des Lilas, 69007 Lyon.");
        assert!(texte(&m, "assurance").starts_with("Assurance professionnelle : MAAF Pro"), "{}", texte(&m, "assurance"));
        // Sans adresse, sans début ni déchets : aucun avertissement.
        let mut c = contexte(&s, &p, &taux);
        (c.adresse_chantier, c.date_debut_travaux, c.duree_travaux, c.gestion_dechets) = (None, None, None, None);
        let m = calculer(&c);
        assert!(m.avertissements.is_empty(), "{:?}", m.avertissements);
        let s = Societe { activite: "services".into(), ..societe() };
        let m = calculer(&contexte(&s, &p, &taux));
        assert_eq!(texte(&m, "chantier"), "Lieu d'intervention : 12 rue des Lilas, 69007 Lyon.");
        assert_eq!(titre_situation(Langue::Fr, &s), "Facture d'avancement");
        assert_eq!(titre_situation(Langue::Fr, &societe()), "Situation de travaux");
    }

    #[test]
    fn professionnel_autoliquidation_et_avertissements() {
        let (s, p) = (societe(), parametres());
        let taux = [TauxUtilise { taux: 0, mention: Some("Autoliquidation (taux).".into()) }];
        let mut c = contexte(&s, &p, &taux);
        c.client_type = TypeClient::Entreprise;
        c.categorie_mention = Some("Autoliquidation : TVA due par le preneur (art. 283-2 nonies du CGI).");
        c.hors_etablissement = true;
        c.date_validite = None;
        c.gestion_dechets = Some("  ");
        let m = calculer(&c);
        let liste = codes(&m);
        assert!(!liste.contains(&"mediateur"), "médiateur : particuliers seulement");
        assert!(!liste.contains(&"hors_etablissement"), "rétractation : particuliers seulement");
        assert!(!liste.iter().any(|c| c.starts_with("certification")));
        let tva: Vec<_> = m.mentions.iter().filter(|x| x.code == "tva").map(|x| x.texte.as_str()).collect();
        assert_eq!(tva, ["Autoliquidation : TVA due par le preneur (art. 283-2 nonies du CGI)."], "la catégorie l'emporte");
        assert_eq!(m.avertissements.len(), 2, "{:?}", m.avertissements);
    }

    #[test]
    fn mentions_d_une_facture() {
        let (s, p) = (societe(), parametres());
        let taux = [TauxUtilise { taux: 1000, mention: None }];
        let mut c = contexte(&s, &p, &taux);
        c.type_document = TypeDocument::Facture;
        c.client_type = TypeClient::Entreprise;
        let f = ContexteFacture {
            nature: NatureFacture::Situation,
            date: "2026-12-11".into(),
            date_echeance: Some("2027-01-10".into()),
            date_livraison: Some("2026-12-05".into()),
            client_siret: Some("73282932000074".into()),
            adresse_facturation: Some("1 rue A\n69001 Lyon".into()),
            adresse_livraison: Some("2 rue B\n69002 Lyon".into()),
            categorie_operation: Some("services".into()),
            contrat: Some((TypeDocument::CommandeClient, "C2026-0001".into())),
            situation: Some((2, 5000)),
            retenue: Some((500, 3255, Some("2027-12-11".into()))),
            devis_certifie: Some(("D2026-0001".into(), "2026-11-02".into())),
            taux_certifies: vec![1000],
            ..Default::default()
        };
        let m = calculer_facture(&c, &f);
        let texte = |code: &str| m.mentions.iter().find(|x| x.code == code).map(|x| x.texte.clone()).unwrap_or_default();
        assert_eq!(texte("situation"), "Situation de travaux n° 2 (commande C2026-0001) - avancement cumulé 50 %.");
        assert_eq!(texte("siren_client"), "SIREN du client : 732829320.");
        assert_eq!(texte("echeance"), "Date d'échéance : 10/01/2027.");
        assert!(texte("indemnite").contains("40 €"));
        assert!(texte("retenue").contains("soit 32,55 € TTC, libérable le 11/12/2027"));
        assert!(texte("adresse_livraison").contains("2 rue B"));
        assert_eq!(texte("certification_tva_10"), "Taux réduit de TVA à 10 % : certification du client sur le devis D2026-0001 du 02/11/2026.");
        // Sans certification sur le devis : la mention officielle de la facture.
        let sans = calculer_facture(&c, &ContexteFacture { devis_certifie: None, ..f.clone() });
        assert!(sans.mentions.iter().any(|x| x.texte.starts_with("Par le règlement de la présente facture")));
        // Particulier : pas d'indemnité de 40 €. Avoir : référence de la facture, pas d'échéance.
        c.client_type = TypeClient::Particulier;
        let avoir = calculer_facture(&c, &ContexteFacture { avoir: true, facture_origine: Some(("F2026-00001".into(), "2026-12-01".into())), ..f });
        assert!(avoir.mentions.iter().any(|x| x.texte == "Avoir sur facture n° F2026-00001 du 01/12/2026."));
        assert!(!avoir.mentions.iter().any(|x| x.code == "echeance" || x.code == "indemnite"));
    }

    /// Étape G3 : qualifications au pied des devis et des factures, sans celles qui sont échues.
    #[test]
    fn qualifications_au_pied_des_devis_et_factures() {
        use crate::parametres::societe::Qualification;
        let p = parametres();
        let taux = [TauxUtilise { taux: 2000, mention: None }];
        let s = Societe {
            qualifications: vec![
                Qualification {
                    nom: "RGE Qualibat".into(),
                    numero: Some("12345".into()),
                    domaine: Some("isolation".into()),
                    valide_jusqu_au: Some("2027-12-31".into()),
                },
                Qualification { nom: "Qualifelec".into(), valide_jusqu_au: Some("2026-11-30".into()), ..Default::default() },
                Qualification { nom: "Handibat".into(), ..Default::default() },
            ],
            ..societe()
        };
        let texte = |m: &MentionsCalculees| m.mentions.iter().find(|x| x.code == "qualifications").map(|x| (x.zone, x.texte.clone()));
        let m = calculer(&contexte(&s, &p, &taux));
        assert_eq!(codes(&m)[3..5], ["assurance", "qualifications"]);
        assert_eq!(
            texte(&m),
            Some((Zone::Pied, "Qualifications : RGE Qualibat n° 12345 (isolation, valable jusqu'au 31/12/2027) ; Handibat.".into()))
        );
        assert_eq!(m.avertissements, ["Qualification « Qualifelec » échue le 30/11/2026 : elle n'est pas imprimée."]);

        let mut c = contexte(&s, &p, &taux);
        c.type_document = TypeDocument::Facture;
        let f = ContexteFacture { date: "2028-01-15".into(), ..Default::default() };
        let facture = calculer_facture(&c, &f);
        assert_eq!(texte(&facture), Some((Zone::Pied, "Qualification : Handibat.".into())));
        assert_eq!(facture.avertissements.len(), 2);
        assert!(texte(&calculer_facture(&c, &ContexteFacture { avoir: true, ..f })).is_none(), "pas sur un avoir");
        // Sans qualification : rien.
        assert!(texte(&calculer(&contexte(&societe(), &p, &taux))).is_none());
    }

    /// Dans la langue du document : chaque mention écrite par anvaya passe par `tr!` (pseudo-langue :
    /// `⟦…⟧`) ; les textes des Préférences, traduits par l'appelant, restent tels quels ici ; les avertissements sont
    /// des messages d'écran ; les codes ne changent pas.
    #[test]
    fn mentions_dans_la_langue_du_document() {
        let p = parametres();
        let taux = [TauxUtilise { taux: 1000, mention: None }, TauxUtilise { taux: 550, mention: None }];
        let s = Societe { tva_sur_debits: true, ..societe() };
        let mut c = contexte(&s, &p, &taux);
        c.hors_etablissement = true;
        let en_francais: Vec<String> = codes(&calculer(&c)).into_iter().map(String::from).collect();
        c.langue = Langue::Pseudo;
        let configurables = ["bon_pour_accord", "penalites", "escompte", "mentions_facture", "tva"];
        let verifier = |m: &MentionsCalculees| {
            for x in m.mentions.iter().filter(|x| !configurables.contains(&x.code.as_str())) {
                assert!(x.texte.starts_with('⟦'), "{} : {}", x.code, x.texte);
            }
            assert!(m.avertissements.iter().all(|a| !a.contains('⟦')), "{:?}", m.avertissements);
        };
        let devis = calculer(&c);
        assert_eq!(codes(&devis), en_francais, "mêmes codes qu'en français");
        verifier(&devis);
        c.type_document = TypeDocument::Facture;
        c.client_type = TypeClient::Entreprise;
        for f in [
            ContexteFacture {
                nature: NatureFacture::Situation,
                date: "2026-12-11".into(),
                date_echeance: Some("2027-01-10".into()),
                date_livraison: Some("2026-12-05".into()),
                client_siret: Some("73282932000074".into()),
                adresse_facturation: Some("1 rue A".into()),
                adresse_livraison: Some("2 rue B".into()),
                categorie_operation: Some("mixte".into()),
                contrat: Some((TypeDocument::Devis, "D2026-0001".into())),
                situation: Some((2, 5000)),
                acomptes_deduits: vec![("F2026-0001".into(), "2026-11-01".into(), 12_000)],
                retenue: Some((500, 3255, None)),
                devis_certifie: Some(("D2026-0001".into(), "2026-11-02".into())),
                taux_certifies: vec![1000],
                ..Default::default()
            },
            ContexteFacture { nature: NatureFacture::Acompte, acompte_pourcent: Some(3000), date: "2026-12-11".into(), ..Default::default() },
            ContexteFacture { nature: NatureFacture::Solde, contrat: Some((TypeDocument::CommandeClient, "C2026-0002".into())), date: "2026-12-11".into(), ..Default::default() },
            ContexteFacture { avoir: true, facture_origine: Some(("F2026-0001".into(), "2026-12-01".into())), ..Default::default() },
        ] {
            verifier(&calculer_facture(&c, &f));
        }
        // Le français reste celui d'avant.
        c.langue = Langue::Fr;
        let f = ContexteFacture { nature: NatureFacture::Acompte, acompte_pourcent: Some(3000), contrat: Some((TypeDocument::Devis, "D2026-0001".into())), date: "2026-12-11".into(), ..Default::default() };
        assert_eq!(calculer_facture(&c, &f).mentions[0].texte, "Facture d'acompte de 30 % sur devis D2026-0001.");
        let f = ContexteFacture { nature: NatureFacture::Solde, contrat: Some((TypeDocument::CommandeClient, "C2026-0002".into())), date: "2026-12-11".into(), ..Default::default() };
        assert_eq!(calculer_facture(&c, &f).mentions[0].texte, "Facture de solde sur commande C2026-0002.");
    }

    #[test]
    fn taux_reduits_franchise_et_formats() {
        let (mut s, p) = (societe(), parametres());
        let taux = [TauxUtilise { taux: 1000, mention: None }, TauxUtilise { taux: 550, mention: None }];
        let m = calculer(&contexte(&s, &p, &taux));
        assert!(codes(&m).contains(&"certification_tva_10") && codes(&m).contains(&"certification_tva_5_5"));

        s.regime_tva = "franchise".into();
        let franchise = calculer(&contexte(&s, &p, &taux));
        assert!(codes(&franchise).contains(&"franchise"));
        assert!(!codes(&franchise).iter().any(|c| c.starts_with("certification")));

        assert_eq!(crate::commun::format::euros(Langue::Fr, 123_456_789), "1\u{202f}234\u{202f}567,89 €");
        assert_eq!(crate::commun::format::euros(Langue::Fr, -5), "-0,05 €");
        assert_eq!(crate::commun::format::pourcent(Langue::Fr, 550), "5,5 %");
        assert_eq!(crate::commun::format::date(Langue::Fr, "2027-01-15"), "15/01/2027");
    }
}
