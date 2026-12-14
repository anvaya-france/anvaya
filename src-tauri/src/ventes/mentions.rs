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
use crate::parametres::documents::ParametresDocuments;
use crate::parametres::societe::Societe;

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

pub const CERTIFICATION_10_DEVIS: &str = "Je soussigné(e) …… certifie, que les travaux réalisés concernent des locaux \
à usage d'habitation achevés depuis plus de deux ans et qu'ils n'auront pas pour effet, sur une période de deux ans au \
plus, de concourir à la production d'un immeuble neuf au sens du 2° du 2 du I de l'article 257 du CGI, ni d'entraîner \
une augmentation de la surface de plancher des locaux existants supérieure à 10 %.";

pub const CERTIFICATION_55_DEVIS: &str = "Je soussigné(e) …… (Nom, prénoms) certifie, en qualité de preneur de la \
prestation, que les travaux réalisés concernent des locaux à usage d'habitation achevés depuis plus de deux ans, qu'ils \
n'auront pas pour effet, sur une période de deux ans au plus, de concourir à la production d'un immeuble neuf au sens du \
2° du 2 du I de l'article 257 du CGI, ni d'entraîner une augmentation de la surface de plancher des locaux existants \
supérieure à 10 % et qu'ils ont la nature de travaux de rénovation énergétique.";

pub const CERTIFICATION_10_FACTURE: &str = "Par le règlement de la présente facture, le client certifie, en qualité de \
preneur de la prestation, que les travaux réalisés concernent des locaux à usage d'habitation achevés depuis plus de deux \
ans, qu'ils n'ont pas eu pour effet, sur une période de deux ans au plus, de concourir à la production d'un immeuble neuf \
au sens du 2° du 2 du I de l'article 257 du CGI, ni d'entraîner une augmentation de la surface de plancher des locaux \
existants supérieure à 10 %.";

pub const CERTIFICATION_55_FACTURE: &str = "Par le règlement de la présente facture, le client certifie, en qualité de \
preneur de la prestation, que les travaux réalisés concernent des locaux à usage d'habitation achevés depuis plus de deux \
ans, qu'ils n'ont pas eu pour effet, sur une période de deux ans au plus, de concourir à la production d'un immeuble neuf \
au sens du 2° du 2 du I de l'article 257 du CGI, ni d'entraîner une augmentation de la surface de plancher des locaux \
existants supérieure à 10 % et qu'ils ont la nature de travaux de rénovation énergétique.";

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
    pub adresse_facturation: Option<String>,
    pub adresse_livraison: Option<String>,
    /// biens, services ou mixte.
    pub categorie_operation: Option<String>,
    /// Contrat facturé : « devis D2026-0001 », « commande C2026-0002 ».
    pub contrat: Option<String>,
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

/// « 2026-12-31 » → « 31/12/2026 » (texte inchangé s'il n'est pas une date ISO).
pub fn date_fr(iso: &str) -> String {
    match (iso.get(0..4), iso.get(5..7), iso.get(8..10)) {
        (Some(a), Some(m), Some(j)) if iso.len() == 10 => format!("{j}/{m}/{a}"),
        _ => iso.to_string(),
    }
}

/// Centimes → « 1 234,56 € ».
pub fn euros_fr(centimes: i64) -> String {
    let signe = if centimes < 0 { "-" } else { "" };
    let absolu = centimes.unsigned_abs();
    let entiers = (absolu / 100).to_string();
    let mut groupes = String::new();
    for (i, c) in entiers.chars().enumerate() {
        if i > 0 && (entiers.len() - i) % 3 == 0 {
            groupes.push('\u{202f}');
        }
        groupes.push(c);
    }
    format!("{signe}{groupes},{:02} €", absolu % 100)
}

/// Pourcentage en centièmes → « 5,5 % ».
pub fn pourcent_fr(centiemes: i64) -> String {
    let entier = centiemes / 100;
    let reste = centiemes % 100;
    if reste == 0 {
        format!("{entier} %")
    } else {
        format!("{entier},{} %", format!("{reste:02}").trim_end_matches('0'))
    }
}

fn une_ligne(adresse: &str) -> String {
    adresse.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ")
}

fn non_vide(v: Option<&str>) -> Option<&str> {
    v.map(str::trim).filter(|s| !s.is_empty())
}

/// Qualifications de l'entreprise (étape G3) : « Qualifications : RGE Qualibat n° 12345
/// (isolation, valable jusqu'au 31/12/2027) ; Handibat. » Celles qui sont échues à la date du
/// document sont laissées de côté, avec un avertissement.
fn qualifications(s: &Societe, date: Option<&str>, avertissements: &mut Vec<String>) -> Option<String> {
    let mut parties = Vec::new();
    for q in &s.qualifications {
        let fin = non_vide(q.valide_jusqu_au.as_deref());
        if let (Some(fin), Some(date)) = (fin, non_vide(date)) {
            if fin < date {
                avertissements.push(format!("Qualification « {} » échue le {} : elle n'est pas imprimée.", q.nom, date_fr(fin)));
                continue;
            }
        }
        let mut texte = q.nom.trim().to_string();
        if let Some(numero) = non_vide(q.numero.as_deref()) {
            texte.push_str(&format!(" n° {numero}"));
        }
        let mut details: Vec<String> = non_vide(q.domaine.as_deref()).map(str::to_string).into_iter().collect();
        if let Some(fin) = fin {
            details.push(format!("valable jusqu'au {}", date_fr(fin)));
        }
        if !details.is_empty() {
            texte.push_str(&format!(" ({})", details.join(", ")));
        }
        parties.push(texte);
    }
    let titre = if parties.len() > 1 { "Qualifications" } else { "Qualification" };
    (!parties.is_empty()).then(|| format!("{titre} : {}.", parties.join(" ; ")))
}

pub fn calculer(c: &Contexte<'_>) -> MentionsCalculees {
    match c.type_document {
        TypeDocument::Devis => devis(c),
        // Factures et avoirs : `calculer_facture` ; commandes et livraisons : pas de mentions.
        _ => MentionsCalculees::default(),
    }
}

/// Indemnité forfaitaire due par un professionnel en retard de paiement (facture et Factur-X).
pub const INDEMNITE_RECOUVREMENT: &str =
    "Indemnité forfaitaire pour frais de recouvrement en cas de retard de paiement : 40 € (art. L441-10 et D441-5 du Code de commerce).";

/// Mentions du régime de TVA (sous les totaux) : franchise, catégorie, taux, TVA sur les débits.
fn regime_tva(c: &Contexte<'_>, m: &mut MentionsCalculees) {
    let mut ajouter = |code: &str, texte: String| m.mentions.push(Mention { code: code.into(), zone: Zone::Totaux, texte });
    if c.societe.regime_tva == "franchise" {
        ajouter("franchise", "TVA non applicable, art. 293 B du CGI.".into());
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
        ajouter("tva_debits", "Option pour le paiement de la taxe d'après les débits.".into());
    }
}

/// « Situation de travaux » (bâtiment), « Facture d'avancement » sinon (étape G2).
pub fn titre_situation(s: &Societe) -> &'static str {
    if s.travaux() {
        "Situation de travaux"
    } else {
        "Facture d'avancement"
    }
}

/// Lieu imprimé d'un devis ou d'une commande, selon l'activité (étape G2).
pub fn libelle_lieu(s: &Societe) -> &'static str {
    match s.activite.as_str() {
        "travaux" => "Lieu d'exécution des travaux",
        "services" => "Lieu d'intervention",
        _ => "Lieu de livraison",
    }
}

fn libelle_operation(categorie: &str) -> &'static str {
    match categorie {
        "biens" => "Livraison de biens",
        "services" => "Prestation de services",
        _ => "Livraison de biens et prestation de services",
    }
}

/// Mentions d'une facture ou d'un avoir (art. 242 nonies A, annexe II du CGI ; art. L441-9 et
/// L441-10 du Code de commerce ; certification de TVA réduite depuis le 1er mars 2025).
pub fn calculer_facture(c: &Contexte<'_>, f: &ContexteFacture) -> MentionsCalculees {
    let mut m = MentionsCalculees::default();
    let mut entete: Vec<(&str, String)> = Vec::new();
    if f.avoir {
        if let Some((numero, date)) = &f.facture_origine {
            entete.push(("facture_origine", format!("Avoir sur facture n° {numero} du {}.", date_fr(date))));
        }
    } else {
        match f.nature {
            NatureFacture::Acompte => {
                let part = f.acompte_pourcent.map(|p| format!(" de {}", pourcent_fr(p))).unwrap_or_default();
                let contrat = f.contrat.as_deref().map(|x| format!(" sur {x}")).unwrap_or_default();
                entete.push(("acompte", format!("Facture d'acompte{part}{contrat}.")));
            }
            NatureFacture::Situation => {
                if let Some((n, avancement)) = f.situation {
                    let contrat = f.contrat.as_deref().map(|x| format!(" ({x})")).unwrap_or_default();
                    entete.push(("situation", format!("{} n° {n}{contrat} - avancement cumulé {}.", titre_situation(c.societe), pourcent_fr(avancement))));
                }
            }
            NatureFacture::Solde => {
                let contrat = f.contrat.as_deref().map(|x| format!(" sur {x}")).unwrap_or_default();
                entete.push(("solde", format!("Facture de solde{contrat}.")));
            }
            NatureFacture::Standard => {}
        }
        if let Some(livraison) = non_vide(f.date_livraison.as_deref()).filter(|l| *l != f.date) {
            entete.push(("date_livraison", format!("Date de la livraison ou de l'exécution : {}.", date_fr(livraison))));
        }
        if let (Some(livraison), facturation) = (non_vide(f.adresse_livraison.as_deref()), non_vide(f.adresse_facturation.as_deref())) {
            if Some(livraison) != facturation {
                entete.push(("adresse_livraison", format!("Adresse de livraison : {}.", une_ligne(livraison))));
            }
        }
    }
    if let Some(categorie) = non_vide(f.categorie_operation.as_deref()) {
        entete.push(("operation", format!("Catégorie de l'opération : {}.", libelle_operation(categorie))));
    }
    if let Some(siret) = non_vide(f.client_siret.as_deref()) {
        entete.push(("siren_client", format!("SIREN du client : {}.", &siret[..siret.len().min(9)])));
    }
    m.mentions.extend(entete.into_iter().map(|(code, texte)| Mention { code: code.into(), zone: Zone::Entete, texte }));

    regime_tva(c, &mut m);
    let mut ajouter = |code: &str, zone: Zone, texte: String| m.mentions.push(Mention { code: code.into(), zone, texte });
    if !f.avoir {
        if let Some(texte) = qualifications(c.societe, Some(f.date.as_str()), &mut m.avertissements) {
            ajouter("qualifications", Zone::Pied, texte);
        }
    }
    for (numero, date, ttc) in &f.acomptes_deduits {
        ajouter("acompte_deduit", Zone::Totaux, format!("Acompte {numero} du {} déduit : {} TTC.", date_fr(date), euros_fr(*ttc)));
    }
    if let Some((pourcent, montant, liberation)) = &f.retenue {
        let date = liberation.as_deref().map(|d| format!(", libérable le {}", date_fr(d))).unwrap_or_else(|| ", libérable un an après la réception des travaux".into());
        ajouter(
            "retenue",
            Zone::Totaux,
            format!("Retenue de garantie de {} (loi n° 71-584 du 16 juillet 1971), soit {} TTC{date}.", pourcent_fr(*pourcent), euros_fr(*montant)),
        );
    }

    if !f.avoir {
        match non_vide(f.date_echeance.as_deref()) {
            Some(e) if e != f.date => ajouter("echeance", Zone::Pied, format!("Date d'échéance : {}.", date_fr(e))),
            _ => ajouter("echeance", Zone::Pied, "Paiement à réception de la facture.".into()),
        }
        if let Some(p) = non_vide(Some(c.parametres.penalites_retard.as_str())) {
            ajouter("penalites", Zone::Pied, p.to_string());
        }
        if c.parametres.indemnite_recouvrement && c.client_type != TypeClient::Particulier {
            ajouter("indemnite", Zone::Pied, INDEMNITE_RECOUVREMENT.into());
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
        for (taux, officiel, code) in [(1000, CERTIFICATION_10_FACTURE, "certification_tva_10"), (550, CERTIFICATION_55_FACTURE, "certification_tva_5_5")] {
            if !c.taux.iter().any(|t| t.taux == taux) {
                continue;
            }
            match (&f.devis_certifie, f.taux_certifies.contains(&taux)) {
                (Some((numero, date)), true) => ajouter(
                    code,
                    Zone::Signature,
                    format!("Taux réduit de TVA à {} : certification du client sur le devis {numero} du {}.", pourcent_fr(taux), date_fr(date)),
                ),
                _ => ajouter(code, Zone::Signature, officiel.into()),
            }
        }
    }
    m
}

fn devis(c: &Contexte<'_>) -> MentionsCalculees {
    let mut m = MentionsCalculees::default();
    let mut ajouter = |code: &str, zone: Zone, texte: String| m.mentions.push(Mention { code: code.into(), zone, texte });
    let franchise = c.societe.regime_tva == "franchise";
    let particulier = c.client_type == TypeClient::Particulier;

    // En-tête : validité, travaux, lieu.
    match non_vide(c.date_validite) {
        Some(d) => ajouter("validite", Zone::Entete, format!("Devis valable jusqu'au {}.", date_fr(d))),
        None => m.avertissements.push("Date de validité du devis non précisée.".into()),
    }
    // Travaux du bâtiment : début, durée, lieu et déchets (devis de travaux) ; ailleurs, le lieu
    // de livraison ou d'intervention s'il est indiqué (étape G2).
    let travaux = c.societe.travaux();
    let debut = non_vide(c.date_debut_travaux).filter(|_| travaux);
    let duree = non_vide(c.duree_travaux).filter(|_| travaux);
    if debut.is_some() || duree.is_some() {
        let mut parties = Vec::new();
        if let Some(d) = debut {
            parties.push(format!("Date de début des travaux : {}.", date_fr(d)));
        }
        if let Some(d) = duree {
            parties.push(format!("Durée estimée : {d}."));
        }
        ajouter("travaux", Zone::Entete, parties.join(" "));
    }
    if travaux && debut.is_none() {
        m.avertissements.push("Date de début des travaux non précisée.".into());
    }
    match non_vide(c.adresse_chantier) {
        Some(a) => ajouter("chantier", Zone::Entete, format!("{} : {}.", libelle_lieu(c.societe), une_ligne(a))),
        None if travaux => m.avertissements.push("Adresse du chantier non précisée.".into()),
        None => {}
    }

    // Totaux : régime de TVA.
    if franchise {
        ajouter("franchise", Zone::Totaux, "TVA non applicable, art. 293 B du CGI.".into());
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
        let garantie = if travaux { " (garantie décennale)" } else { "" };
        let mut texte = format!("Assurance professionnelle{garantie} : {nom}");
        if let Some(adresse) = non_vide(s.assurance_adresse.as_deref()) {
            texte.push_str(&format!(", {}", une_ligne(adresse)));
        }
        if let Some(police) = non_vide(s.assurance_police.as_deref()) {
            texte.push_str(&format!(" - contrat n° {police}"));
        }
        if let Some(zone) = non_vide(s.assurance_zone.as_deref()) {
            texte.push_str(&format!(" - couverture géographique : {zone}"));
        }
        texte.push('.');
        ajouter("assurance", Zone::Pied, texte);
    }
    if let Some(texte) = qualifications(s, c.date, &mut m.avertissements) {
        ajouter("qualifications", Zone::Pied, texte);
    }
    if particulier {
        if let Some(nom) = non_vide(s.mediateur_nom.as_deref()) {
            let site = non_vide(s.mediateur_site.as_deref()).map(|x| format!(" ({x})")).unwrap_or_default();
            ajouter(
                "mediateur",
                Zone::Pied,
                format!("En cas de litige, vous pouvez recourir gratuitement au médiateur de la consommation : {nom}{site}."),
            );
        }
    }
    match non_vide(c.gestion_dechets).filter(|_| travaux) {
        Some(texte) => ajouter("dechets", Zone::Pied, format!("Gestion des déchets : {texte}")),
        None if travaux => m.avertissements.push(
            "Gestion des déchets non précisée (modalités d'enlèvement, de tri et point de collecte).".into(),
        ),
        None => {}
    }
    if let Some(p) = c.acompte_pourcent.filter(|p| *p > 0) {
        ajouter(
            "acompte",
            Zone::Pied,
            format!("Acompte de {} à la commande, soit {} TTC.", pourcent_fr(p), euros_fr(pourcentage_de(c.total_ttc, p))),
        );
    }
    if particulier && c.hors_etablissement {
        ajouter(
            "hors_etablissement",
            Zone::Pied,
            "Contrat conclu hors établissement : vous disposez d'un délai de rétractation de 14 jours à compter de \
             la signature (art. L221-18 du Code de la consommation), et aucun paiement ne peut être exigé avant \
             l'expiration d'un délai de 7 jours (art. L221-10)."
                .into(),
        );
    }

    // Signature : bon pour accord et certification de TVA à taux réduit.
    if let Some(texte) = non_vide(Some(c.parametres.mentions_devis.as_str())) {
        ajouter("bon_pour_accord", Zone::Signature, texte.to_string());
    }
    if !franchise && travaux {
        if c.taux.iter().any(|t| t.taux == 1000) {
            ajouter("certification_tva_10", Zone::Signature, CERTIFICATION_10_DEVIS.into());
        }
        if c.taux.iter().any(|t| t.taux == 550) {
            ajouter("certification_tva_5_5", Zone::Signature, CERTIFICATION_55_DEVIS.into());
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
        assert_eq!(titre_situation(&s), "Facture d'avancement");
        assert_eq!(titre_situation(&societe()), "Situation de travaux");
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
            contrat: Some("commande C2026-0001".into()),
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

        assert_eq!(euros_fr(123_456_789), "1\u{202f}234\u{202f}567,89 €");
        assert_eq!(euros_fr(-5), "-0,05 €");
        assert_eq!(pourcent_fr(550), "5,5 %");
        assert_eq!(date_fr("2027-01-15"), "15/01/2027");
    }
}
