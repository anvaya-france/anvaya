//! Données d'impression : tout ce que les modèles Typst affichent, déjà mis en forme en
//! français (montants, dates, quantités). Les modèles ne calculent rien : ils mettent en page.

use serde::Serialize;

use super::emetteur::EmetteurFige;
use super::modeles::StyleImprime;
use crate::parametres::documents::ParametresDocuments;
use crate::ventes::facturation::situation_de_ligne;
use crate::ventes::mentions::{date_fr, euros_fr, pourcent_fr, Zone};
use crate::ventes::model::{DocumentDetail, Ligne};
use crate::ventes::rattachement::Rattachement;
use crate::ventes::suivi::quantite_lisible;
use crate::ventes::{Etat, NatureFacture, TypeDocument};
use crate::commun::calcul::TypeLigne;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DonneesImpression {
    /// devis, commande, livraison, facture ou avoir.
    pub modele: &'static str,
    pub titre: String,
    pub numero: Option<String>,
    pub date: String,
    /// « BROUILLON » ou « PROJET » en fond de page.
    pub filigrane: Option<&'static str>,
    pub references: Vec<Reference>,
    pub emetteur: EmetteurImprime,
    pub destinataire: Destinataire,
    /// Lieu des travaux / de livraison, s'il diffère et qu'aucune mention ne l'indique déjà.
    pub chantier: Option<Vec<String>>,
    /// « Lieu d'exécution des travaux », « Lieu de livraison », « Lieu d'intervention ».
    pub libelle_lieu: &'static str,
    pub objet: Option<String>,
    pub introduction: Option<Vec<String>>,
    pub pied: Option<Vec<String>>,
    pub colonnes: Colonnes,
    pub lignes: Vec<LigneImprimee>,
    pub totaux: Vec<Total>,
    pub mentions: MentionsImprimees,
    pub signature: Option<Signature>,
    pub reglement: Vec<String>,
    pub cgv: Option<Vec<String>>,
    pub ligne_legale: String,
    /// Rappel en tête des pages suivantes : « Facture FA2026-0001 ».
    pub rappel: String,
    /// Mise en page : charte et modèle d'impression (`modeles::habillage`).
    pub style: StyleImprime,
}

#[derive(Debug, Serialize)]
pub struct Reference {
    pub libelle: String,
    pub valeur: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmetteurImprime {
    pub nom: String,
    pub lignes: Vec<String>,
    /// Chemin virtuel du logo (`/logo.png`…), absent s'il n'y en a pas.
    pub logo: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Destinataire {
    pub nom: String,
    pub lignes: Vec<String>,
    pub attention: Option<String>,
}

#[derive(Debug, Default, Serialize)]
pub struct Colonnes {
    pub code: bool,
    /// Document avec des prix (colonne Total HT, et PU HT si `pu`).
    pub prix: bool,
    /// Prix unitaire HT (selon le modèle d'impression).
    pub pu: bool,
    pub unite: bool,
    pub remise: bool,
    pub tva: bool,
    pub situation: bool,
    pub livraison: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct LigneImprimee {
    #[serde(rename = "type")]
    pub type_ligne: &'static str,
    pub code: String,
    pub designation: Vec<String>,
    pub description: Option<Vec<String>>,
    pub quantite: String,
    pub unite: String,
    pub prix: String,
    pub remise: String,
    pub tva: String,
    pub total: String,
    pub situation: Option<SituationImprimee>,
    pub livraison: Option<LivraisonImprimee>,
    /// Sous-ligne (éco-contribution, unités offertes, article obligatoire) : en retrait, « ↳ ».
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rattachee: bool,
    /// Dessin d'un produit configuré (étape C7b) : chemin virtuel du SVG et largeur imprimée (mm).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dessin: Option<String>,
    #[serde(rename = "dessinLargeur", skip_serializing_if = "Option::is_none")]
    pub dessin_largeur: Option<f64>,
    /// Variantes d'un produit configuré (étape U4), devis et commandes : hors du total.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub variantes: Vec<String>,
    /// Code de configuration (étape U5), devis et commandes, si le modèle le demande.
    #[serde(rename = "codeConfiguration", skip_serializing_if = "Option::is_none")]
    pub code_configuration: Option<String>,
}

/// Dessins des produits configurés à imprimer : par identifiant de ligne, chemin virtuel du SVG
/// et largeur imprimée (mm).
pub type Dessins = std::collections::HashMap<i64, (String, f64)>;

#[derive(Debug, Serialize)]
pub struct SituationImprimee {
    pub marche: String,
    pub avancement: String,
    pub cumul: String,
    pub deja: String,
}

#[derive(Debug, Serialize)]
pub struct LivraisonImprimee {
    pub commande: String,
    pub reste: String,
}

#[derive(Debug, Serialize)]
pub struct Total {
    pub libelle: String,
    pub montant: String,
    /// Ligne mise en valeur (Total TTC, Net à payer).
    pub fort: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct MentionsImprimees {
    pub entete: Vec<String>,
    pub totaux: Vec<String>,
    pub pied: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Signature {
    pub textes: Vec<String>,
    /// Cadre à signer : « Bon pour accord » (devis), « Reçu par le client » (bon de livraison).
    pub cadre: Option<String>,
}

/// Montant pour l'impression : espace insécable avant le symbole €.
pub fn euros(centimes: i64) -> String {
    euros_fr(centimes).replace(" €", "\u{a0}€")
}

/// Prix unitaire (1/10 000 €) : deux décimales au moins, quatre au plus.
pub fn prix_fr(prix: i64) -> String {
    let signe = if prix < 0 { "-" } else { "" };
    let absolu = prix.unsigned_abs();
    let entiers = (absolu / 10_000).to_string();
    let mut groupes = String::new();
    for (i, c) in entiers.chars().enumerate() {
        if i > 0 && (entiers.len() - i) % 3 == 0 {
            groupes.push('\u{202f}');
        }
        groupes.push(c);
    }
    let decimales = format!("{:04}", absolu % 10_000);
    let decimales = decimales.trim_end_matches('0');
    let decimales = if decimales.len() < 2 { &format!("{decimales:0<2}") } else { decimales };
    format!("{signe}{groupes},{decimales}\u{a0}€")
}

/// Capital social (centimes) sans les centimes s'ils sont nuls : « 10 000 € ».
fn capital_fr(centimes: i64) -> String {
    let texte = euros(centimes);
    texte.replace(",00\u{a0}€", "\u{a0}€")
}

fn lignes(texte: &str) -> Vec<String> {
    texte.lines().map(str::trim_end).map(String::from).collect()
}

fn lignes_option(texte: Option<&str>) -> Option<Vec<String>> {
    texte.map(str::trim).filter(|t| !t.is_empty()).map(lignes)
}

/// Libellé du document imprimé ; une situation suit l'activité de l'émetteur (étape G2).
pub fn titre(d: &DocumentDetail, s: &crate::parametres::societe::Societe) -> String {
    match d.type_document {
        TypeDocument::Devis => "Devis".into(),
        TypeDocument::CommandeClient => "Accusé de réception de commande".into(),
        TypeDocument::BonLivraison => "Bon de livraison".into(),
        TypeDocument::Facture => match d.nature {
            NatureFacture::Standard => "Facture".into(),
            NatureFacture::Acompte => "Facture d'acompte".into(),
            NatureFacture::Situation => format!("{} n° {}", crate::ventes::mentions::titre_situation(s), d.situation_numero.unwrap_or(1)),
            NatureFacture::Solde => "Facture de solde".into(),
        },
        TypeDocument::Avoir => "Avoir".into(),
    }
}

/// Nom de modèle Typst (`document.typ` choisit la mise en page).
fn modele(t: TypeDocument) -> &'static str {
    match t {
        TypeDocument::Devis => "devis",
        TypeDocument::CommandeClient => "commande",
        TypeDocument::BonLivraison => "livraison",
        TypeDocument::Facture => "facture",
        TypeDocument::Avoir => "avoir",
    }
}

fn filigrane(d: &DocumentDetail) -> Option<&'static str> {
    match (d.type_document, d.etat) {
        (TypeDocument::Devis, Etat::EnCours) => Some("PROJET"),
        (TypeDocument::Facture | TypeDocument::Avoir | TypeDocument::BonLivraison, Etat::Brouillon) => Some("BROUILLON"),
        _ => None,
    }
}

pub(crate) fn emetteur_imprime(e: &EmetteurFige, logo: Option<String>) -> EmetteurImprime {
    let s = &e.societe;
    let mut l: Vec<String> = Vec::new();
    // Le nom commercial est affiché en titre : la raison sociale reste lisible dessous.
    if s.nom_commercial.as_ref().is_some_and(|n| n.trim() != e.nom_legal.trim()) {
        l.push(e.nom_legal.clone());
    }
    l.extend(s.adresse_ligne1.clone());
    l.extend(s.adresse_ligne2.clone());
    let ville = [s.code_postal.as_deref(), s.ville.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ");
    if !ville.is_empty() {
        l.push(ville);
    }
    if let Some(pays) = s.pays.as_ref().filter(|p| !p.trim().eq_ignore_ascii_case("france")) {
        l.push(pays.clone());
    }
    let contacts: Vec<String> =
        [s.telephone.as_ref().map(|t| format!("Tél. {t}")), s.email.clone(), s.site_web.clone()].into_iter().flatten().collect();
    if !contacts.is_empty() {
        l.push(contacts.join(" · "));
    }
    EmetteurImprime { nom: s.nom_commercial.clone().unwrap_or_else(|| e.nom_legal.clone()), lignes: l, logo }
}

/// Ligne légale du pied de page : raison sociale, forme et capital, SIRET, RCS/RM, APE, TVA.
pub fn ligne_legale(e: &EmetteurFige) -> String {
    let s = &e.societe;
    let mut parties = vec![e.nom_legal.clone()];
    let forme = s.forme_juridique.trim();
    if !forme.is_empty() && !matches!(forme, "EI" | "micro") {
        match s.capital {
            Some(c) if c > 0 => parties.push(format!("{forme} au capital de {}", capital_fr(c))),
            _ => parties.push(forme.to_string()),
        }
    }
    parties.extend(s.siret.as_ref().map(|v| format!("SIRET {v}")));
    parties.extend(s.immatriculation.clone());
    parties.extend(s.code_ape.as_ref().map(|v| format!("APE {v}")));
    parties.extend(s.tva_intracom.as_ref().map(|v| format!("TVA {v}")));
    parties.into_iter().filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join(" · ")
}

fn destinataire(d: &DocumentDetail) -> Destinataire {
    // Le bon de livraison part avec la marchandise : adresse de livraison d'abord.
    let adresse = match d.type_document {
        TypeDocument::BonLivraison => d.adresse_chantier.as_deref().or(d.adresse_facturation.as_deref()),
        _ => d.adresse_facturation.as_deref(),
    };
    let mut l: Vec<String> = adresse.map(lignes).unwrap_or_default();
    if l.first().is_some_and(|premiere| premiere.trim() == d.client_nom.trim()) {
        l.remove(0);
    }
    Destinataire { nom: d.client_nom.clone(), lignes: l, attention: d.contact.as_ref().map(|c| format!("À l'attention de {c}")) }
}

fn references(d: &DocumentDetail) -> Vec<Reference> {
    let mut r: Vec<Reference> = Vec::new();
    let mut ajouter = |libelle: &str, valeur: Option<String>| {
        if let Some(v) = valeur.filter(|v| !v.trim().is_empty()) {
            r.push(Reference { libelle: libelle.into(), valeur: v });
        }
    };
    ajouter("Client", Some(d.client_code.clone()));
    ajouter("Votre référence", d.reference_client.clone());
    ajouter("Interlocuteur", d.libelles.commercial.clone());
    match d.type_document {
        TypeDocument::Devis => ajouter("Valable jusqu'au", d.date_validite.as_deref().map(date_fr)),
        TypeDocument::CommandeClient => {
            ajouter("Livraison prévue", d.date_livraison.as_deref().map(date_fr));
            ajouter("Conditions de paiement", d.condition_paiement.clone());
        }
        TypeDocument::Facture => ajouter("Échéance", d.date_echeance.as_deref().map(date_fr)),
        _ => {}
    }
    // Documents d'origine : devis, commande, bons de livraison, facture (avoir).
    for (type_document, libelle, pluriel) in [
        (TypeDocument::Devis, "Devis", "Devis"),
        (TypeDocument::CommandeClient, "Commande", "Commandes"),
        (TypeDocument::BonLivraison, "Bon de livraison", "Bons de livraison"),
        (TypeDocument::Facture, "Facture", "Factures"),
    ] {
        let numeros: Vec<String> = d
            .liens
            .iter()
            .filter(|l| l.sens == "source" && l.type_document == type_document)
            .filter_map(|l| l.numero.clone())
            .collect();
        if !numeros.is_empty() {
            ajouter(if numeros.len() > 1 { pluriel } else { libelle }, Some(numeros.join(", ")));
        }
    }
    r
}

/// Variantes possibles d'un produit configuré (étape U4), sur les devis et les commandes : leur
/// écart de prix net pour la quantité de la ligne, jamais compté dans le total. Rien sur les
/// bons de livraison, factures et avoirs.
fn variantes_imprimees(d: &DocumentDetail, l: &Ligne) -> Vec<String> {
    use serde_json::Value as Json;
    if !matches!(d.type_document, TypeDocument::Devis | TypeDocument::CommandeClient) {
        return Vec::new();
    }
    let Some(liste) = l.configuration.as_ref().and_then(|c| c.get("variantes")).and_then(Json::as_array) else {
        return Vec::new();
    };
    liste
        .iter()
        .filter(|v| v.get("possible").and_then(Json::as_bool) == Some(true))
        .filter_map(|v| {
            let nom = v.get("nom")?.as_str()?.trim();
            let ecart = v.get("ecartClient").and_then(Json::as_i64)?;
            let changements: Vec<&str> = v.get("changements").and_then(Json::as_array).map(|c| c.iter().filter_map(Json::as_str).collect()).unwrap_or_default();
            // 1/10 000 € × millièmes → centimes, arrondi au plus proche.
            let dix_milliemes = i128::from(ecart) * i128::from(l.quantite) / 1_000;
            // La remise globale en % du document s'applique aussi à l'écart (sixième audit :
            // « + 300 € » imprimé pour 270 € réellement ajoutés avec 10 % de remise).
            let dix_milliemes = match d.remise_globale {
                crate::commun::calcul::RemiseGlobale::Pourcentage(p) => dix_milliemes * i128::from(10_000 - p.clamp(0, 10_000)) / 10_000,
                _ => dix_milliemes,
            };
            let centimes = i64::try_from((dix_milliemes + dix_milliemes.signum() * 50) / 100).ok()?;
            let montant = match centimes.signum() {
                0 => "même prix".to_string(),
                1 => format!("+ {} HT", euros(centimes)),
                _ => format!("− {} HT", euros(-centimes)),
            };
            let detail = if changements.is_empty() { String::new() } else { format!(" : {}", changements.join(", ")) };
            Some(format!("Variante « {nom} »{detail}, {montant} (non comprise dans le total)"))
        })
        .collect()
}

/// Code de configuration à imprimer (étape U5) : devis et commandes, quand la copie le demande.
fn code_imprime(d: &DocumentDetail, l: &Ligne) -> Option<String> {
    if !matches!(d.type_document, TypeDocument::Devis | TypeDocument::CommandeClient) {
        return None;
    }
    let c = l.configuration.as_ref()?;
    if c.get("codeImprime").and_then(serde_json::Value::as_bool) != Some(true) {
        return None;
    }
    c.get("code").and_then(serde_json::Value::as_str).filter(|x| !x.is_empty()).map(|x| format!("Code : {x}"))
}

fn ligne_imprimee(d: &DocumentDetail, l: &Ligne) -> LigneImprimee {
    let designation = lignes(&l.designation);
    match l.type_ligne {
        TypeLigne::Titre => LigneImprimee { type_ligne: "titre", designation, ..Default::default() },
        TypeLigne::Texte => LigneImprimee { type_ligne: "texte", designation, ..Default::default() },
        TypeLigne::SousTotal => LigneImprimee {
            type_ligne: "sous_total",
            designation: vec!["Sous-total".into()],
            total: euros(l.total_ht.unwrap_or(0)),
            ..Default::default()
        },
        TypeLigne::Deduction => LigneImprimee {
            type_ligne: "deduction",
            designation,
            tva: pourcent_fr(l.taux_tva),
            total: euros(l.total_ht.unwrap_or(0)),
            ..Default::default()
        },
        _ => {
            let situation = situation_de_ligne(l).filter(|_| matches!(d.nature, NatureFacture::Situation | NatureFacture::Solde));
            // Montant imposé sans avancement (acompte) : ni quantité ni prix unitaire.
            let montant_seul = l.montant.is_some() && situation.is_none();
            let livraison = d.suivi.iter().find(|s| s.ligne_id == l.id).filter(|_| d.type_document == TypeDocument::BonLivraison);
            LigneImprimee {
                type_ligne: "article",
                code: l.code.clone().unwrap_or_default(),
                designation,
                description: lignes_option(l.description.as_deref()),
                quantite: if montant_seul { String::new() } else { quantite_lisible(l.quantite) },
                unite: if montant_seul { String::new() } else { l.unite.clone().unwrap_or_default() },
                prix: if montant_seul { String::new() } else { prix_fr(l.prix_unitaire) },
                remise: if l.remise > 0 { pourcent_fr(l.remise) } else { String::new() },
                tva: pourcent_fr(l.taux_tva),
                total: euros(l.total_ht.unwrap_or(0)),
                situation: situation.map(|s| SituationImprimee {
                    marche: euros(s.marche),
                    avancement: pourcent_fr(s.avancement),
                    cumul: euros(s.cumul),
                    deja: euros(s.deja),
                }),
                livraison: livraison.map(|s| LivraisonImprimee {
                    commande: quantite_lisible(s.commande),
                    reste: quantite_lisible(s.reste),
                }),
                rattachee: l.rattachement.is_some(),
                dessin: None,
                dessin_largeur: None,
                variantes: variantes_imprimees(d, l),
                code_configuration: code_imprime(d, l),
            }
        }
    }
}

fn totaux(d: &DocumentDetail) -> Vec<Total> {
    if d.type_document == TypeDocument::BonLivraison {
        return Vec::new();
    }
    let t = &d.totaux;
    let mut lignes: Vec<Total> = Vec::new();
    let mut ajouter = |libelle: String, montant: String, fort: bool| lignes.push(Total { libelle, montant, fort });
    if t.remise_ht != 0 {
        ajouter("Total HT avant remise".into(), euros(t.total_brut_ht), false);
        let remise = if t.eco_contribution_ht != 0 { "Remise (hors éco-contribution)" } else { "Remise" };
        ajouter(remise.into(), euros(-t.remise_ht), false);
    }
    if t.total_deductions_ht != 0 {
        ajouter("Acomptes déduits (HT)".into(), euros(t.total_deductions_ht), false);
    }
    ajouter("Total HT".into(), euros(t.total_ht), false);
    if t.eco_contribution_ht != 0 {
        ajouter(
            format!("dont éco-contribution {} HT ({} TTC)", euros(t.eco_contribution_ht), euros(t.eco_contribution_ttc)),
            String::new(),
            false,
        );
    }
    for taux in &d.tva {
        let libelle = taux.libelle.clone().unwrap_or_else(|| format!("TVA {}", pourcent_fr(taux.taux_tva)));
        ajouter(format!("{libelle} sur {}", euros(taux.net_ht)), euros(taux.tva), false);
    }
    let ttc = if d.type_document == TypeDocument::Avoir { "Total TTC de l'avoir" } else { "Total TTC" };
    ajouter(ttc.into(), euros(t.total_ttc), true);
    if t.retenue_garantie != 0 {
        ajouter(format!("Retenue de garantie ({})", pourcent_fr(d.retenue_pourcent)), euros(-t.retenue_garantie), false);
        ajouter("Net à payer".into(), euros(t.net_a_payer), true);
    }
    lignes
}

pub(crate) fn iban_lisible(iban: &str) -> String {
    let compact: String = iban.chars().filter(|c| !c.is_whitespace()).collect();
    compact.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(" ")
}

/// Construit les données d'impression d'un document.
/// `logo` : chemin virtuel du logo s'il est fourni au rendu ; `dessins` : SVG fournis au rendu.
pub fn construire(d: &DocumentDetail, e: &EmetteurFige, p: &ParametresDocuments, logo: Option<String>, dessins: &Dessins) -> DonneesImpression {
    let mut mentions = MentionsImprimees::default();
    let mut signature_textes: Vec<String> = Vec::new();
    for m in &d.mentions {
        match m.zone {
            Zone::Entete => mentions.entete.push(m.texte.clone()),
            Zone::Totaux => mentions.totaux.push(m.texte.clone()),
            Zone::Pied => mentions.pied.push(m.texte.clone()),
            Zone::Signature => signature_textes.push(m.texte.clone()),
        }
    }
    let signature = match d.type_document {
        TypeDocument::Devis => Some(Signature { textes: signature_textes, cadre: Some("Date, signature et mention « Bon pour accord »".into()) }),
        TypeDocument::BonLivraison => Some(Signature { textes: Vec::new(), cadre: Some("Reçu par le client : date, nom et signature".into()) }),
        _ if !signature_textes.is_empty() => Some(Signature { textes: signature_textes, cadre: None }),
        _ => None,
    };
    let mut reglement: Vec<String> = Vec::new();
    if d.type_document == TypeDocument::Facture && p.rib_sur_factures {
        if let Some(b) = e.banque.as_ref().filter(|b| b.iban.is_some()) {
            reglement.push(format!("Règlement par virement : {}", b.nom));
            reglement.push(format!("IBAN {}", iban_lisible(b.iban.as_deref().unwrap_or_default())));
            reglement.extend(b.bic.as_ref().map(|bic| format!("BIC {bic}")));
            reglement.push(match &d.numero {
                Some(n) => format!("Merci d'indiquer le numéro {n} dans le libellé du virement."),
                None => "Merci d'indiquer le numéro de la facture dans le libellé du virement.".into(),
            });
        }
    }
    let cgv = match d.type_document {
        TypeDocument::Devis if p.cgv_devis => Some(&p.conditions_generales),
        TypeDocument::CommandeClient if p.cgv_commande => Some(&p.conditions_generales),
        TypeDocument::Facture if p.cgv_facture => Some(&p.conditions_generales),
        _ => None,
    }
    .and_then(|t| lignes_option(Some(t)));
    // Le lieu des travaux est déjà dans les mentions des devis et factures.
    let chantier = match d.type_document {
        TypeDocument::CommandeClient => d.adresse_chantier.as_deref().filter(|c| Some(*c) != d.adresse_facturation.as_deref()).map(lignes),
        _ => None,
    };
    // Le bon de livraison ne montre que des marchandises : l'éco-contribution (un montant) n'y
    // paraît pas ; les unités offertes, si.
    let lignes_doc: Vec<LigneImprimee> = d
        .lignes
        .iter()
        .filter(|l| !(d.type_document == TypeDocument::BonLivraison && l.rattachement == Some(Rattachement::EcoContribution)))
        .map(|l| {
            let mut li = ligne_imprimee(d, l);
            if let Some((chemin, largeur)) = dessins.get(&l.id) {
                li.dessin = Some(chemin.clone());
                li.dessin_largeur = Some(*largeur);
            }
            li
        })
        .collect();
    let colonnes = Colonnes {
        code: lignes_doc.iter().any(|l| !l.code.is_empty()),
        prix: d.type_document != TypeDocument::BonLivraison,
        pu: true,
        unite: true,
        remise: lignes_doc.iter().any(|l| !l.remise.is_empty()),
        tva: d.type_document != TypeDocument::BonLivraison,
        situation: lignes_doc.iter().any(|l| l.situation.is_some()),
        livraison: lignes_doc.iter().any(|l| l.livraison.is_some()),
    };
    let titre = titre(d, &e.societe);
    let rappel = match &d.numero {
        Some(n) => format!("{titre} {n}"),
        None => titre.clone(),
    };
    DonneesImpression {
        modele: modele(d.type_document),
        numero: d.numero.clone(),
        date: date_fr(&d.date),
        filigrane: filigrane(d),
        references: references(d),
        emetteur: emetteur_imprime(e, logo),
        destinataire: destinataire(d),
        chantier,
        libelle_lieu: crate::ventes::mentions::libelle_lieu(&e.societe),
        objet: d.objet.clone().filter(|o| !o.trim().is_empty()),
        introduction: lignes_option(d.introduction.as_deref()),
        pied: lignes_option(d.pied.as_deref()),
        colonnes,
        lignes: lignes_doc,
        totaux: totaux(d),
        mentions,
        signature,
        reglement,
        cgv,
        ligne_legale: ligne_legale(e),
        rappel,
        titre,
        style: StyleImprime::default(),
    }
}
