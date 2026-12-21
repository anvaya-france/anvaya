//! Données d'impression : tout ce que les modèles Typst affichent, déjà mis en forme dans la
//! langue du document (textes, montants, dates, quantités). Les modèles ne calculent rien : ils
//! mettent en page.

use serde::Serialize;

use super::emetteur::EmetteurFige;
use super::libelles::{langue_typst, libelles, LangueTypst, Libelles};
use super::modeles::{ReglagesModele, StyleImprime};
use crate::commun::calcul::TypeLigne;
use crate::commun::format;
use crate::i18n::Langue;
use crate::parametres::banques::Banque;
use crate::parametres::documents::ParametresDocuments;
use crate::tr;
use crate::ventes::facturation::situation_de_ligne;
use crate::ventes::mentions::Zone;
use crate::ventes::model::{DocumentDetail, Ligne};
use crate::ventes::rattachement::Rattachement;
use crate::ventes::{Etat, NatureFacture, TypeDocument};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DonneesImpression {
    /// devis, commande, livraison, facture ou avoir.
    pub modele: &'static str,
    pub titre: String,
    pub numero: Option<String>,
    pub date: String,
    /// « BROUILLON » ou « PROJET » en fond de page ; « FACTICE » pour une société d'essai.
    pub filigrane: Option<String>,
    /// Facture ou avoir émis : repère du journal scellé, en pied de page (conformité anti-fraude).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repere: Option<String>,
    pub references: Vec<Reference>,
    pub emetteur: EmetteurImprime,
    pub destinataire: Destinataire,
    /// Lieu des travaux / de livraison, s'il diffère et qu'aucune mention ne l'indique déjà.
    pub chantier: Option<Vec<String>>,
    /// « Lieu d'exécution des travaux », « Lieu de livraison », « Lieu d'intervention ».
    pub libelle_lieu: String,
    pub objet: Option<String>,
    pub introduction: Option<Vec<String>>,
    pub pied: Option<Vec<String>>,
    pub colonnes: Colonnes,
    pub lignes: Vec<LigneImprimee>,
    pub totaux: Vec<Total>,
    pub mentions: MentionsImprimees,
    pub signature: Option<Signature>,
    /// Règlement en quelques lignes (le bloc de paiement d'origine, à filet de couleur).
    pub reglement: Vec<String>,
    /// Facture : bloc de paiement détaillé (encadré du modèle d'impression, QR code, mentions).
    pub paiement: Option<PaiementImprime>,
    pub cgv: Option<Vec<String>>,
    pub ligne_legale: String,
    /// Rappel en tête des pages suivantes : « Facture FA2026-0001 ».
    pub rappel: String,
    /// Mise en page : charte et modèle d'impression (`modeles::habillage`).
    pub style: StyleImprime,
    /// Langue du document pour Typst (`set text(lang:, region:)`).
    pub langue: LangueTypst,
    /// Textes fixes des gabarits, dans la langue du document.
    pub libelles: Libelles,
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
    /// Intitulé du bloc dans un en-tête face à face (« Fournisseur ») ; absent : « Client ».
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intitule: Option<String>,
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

/// Bloc de paiement d'une facture, dans la langue du document : comment payer (moyen,
/// conditions, coordonnées bancaires, référence), la consigne, et ce que le modèle d'impression
/// y ajoute (QR code SEPA, mentions de paiement : `appliquer_paiement`).
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaiementImprime {
    /// « Paiement ».
    pub titre: String,
    pub lignes: Vec<Reference>,
    /// « Merci d'indiquer le numéro … dans le libellé du virement. »
    pub consigne: Option<String>,
    /// QR code de paiement SEPA, en SVG (Typst le lit avec `image(bytes(…))`).
    pub qr: Option<String>,
    pub legende_qr: Option<String>,
    /// Échéance, pénalités, indemnité et escompte, sortis des mentions du pied.
    pub mentions: Vec<String>,
}

/// Capital social (centimes) sans les centimes s'ils sont nuls : « 10 000 € », « €10,000 ».
fn capital(langue: Langue, centimes: i64) -> String {
    let texte = format::euros_imprime(langue, centimes);
    if centimes % 100 != 0 {
        return texte;
    }
    match texte.strip_suffix(".00") {
        Some(sans) => sans.to_string(),
        None => texte.replace(",00\u{a0}€", "\u{a0}€"),
    }
}

fn lignes(texte: &str) -> Vec<String> {
    texte.lines().map(str::trim_end).map(String::from).collect()
}

fn lignes_option(texte: Option<&str>) -> Option<Vec<String>> {
    texte.map(str::trim).filter(|t| !t.is_empty()).map(lignes)
}

/// Libellé du document imprimé, dans `langue` ; une situation suit l'activité de l'émetteur
/// (étape G2).
pub fn titre(langue: Langue, d: &DocumentDetail, s: &crate::parametres::societe::Societe) -> String {
    match d.type_document {
        TypeDocument::Devis => tr!(langue, sens = "titre d'un document imprimé"; "Devis"),
        TypeDocument::CommandeClient => tr!(langue, sens = "titre d'un document imprimé"; "Accusé de réception de commande"),
        TypeDocument::BonLivraison => tr!(langue, sens = "titre d'un document imprimé"; "Bon de livraison"),
        TypeDocument::Facture => match d.nature {
            NatureFacture::Standard => tr!(langue, sens = "titre d'un document imprimé"; "Facture"),
            NatureFacture::Acompte => tr!(langue, sens = "titre d'un document imprimé"; "Facture d'acompte"),
            NatureFacture::Situation => {
                let numero = d.situation_numero.unwrap_or(1);
                if s.travaux() {
                    tr!(langue; "Situation de travaux n° {numero}", numero = numero)
                } else {
                    tr!(langue; "Facture d'avancement n° {numero}", numero = numero)
                }
            }
            NatureFacture::Solde => tr!(langue, sens = "titre d'un document imprimé"; "Facture de solde"),
        },
        TypeDocument::Avoir => tr!(langue, sens = "avoir (document)"; "Avoir"),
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

fn filigrane(langue: Langue, d: &DocumentDetail) -> Option<String> {
    match (d.type_document, d.etat) {
        (TypeDocument::Devis, Etat::EnCours) => Some(tr!(langue, sens = "filigrane d'un devis pas encore accepté"; "PROJET")),
        (TypeDocument::Facture | TypeDocument::Avoir | TypeDocument::BonLivraison, Etat::Brouillon) => {
            Some(tr!(langue, sens = "filigrane d'un document en brouillon"; "BROUILLON"))
        }
        _ => None,
    }
}

/// En-tête de l'émetteur, dans `langue` (le document, ou l'interface pour un état interne).
pub(crate) fn emetteur_imprime(langue: Langue, e: &EmetteurFige, logo: Option<String>) -> EmetteurImprime {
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
    let contacts: Vec<String> = [
        s.telephone.as_ref().map(|t| tr!(langue, sens = "téléphone abrégé, suivi du numéro"; "Tél. {telephone}", telephone = t)),
        s.email.clone(),
        s.site_web.clone(),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !contacts.is_empty() {
        l.push(contacts.join(" · "));
    }
    EmetteurImprime { nom: s.nom_commercial.clone().unwrap_or_else(|| e.nom_legal.clone()), lignes: l, logo }
}

/// Ligne légale du pied de page, dans `langue` : raison sociale, forme et capital, SIRET, RCS/RM,
/// APE, TVA. Les sigles et la forme juridique restent tels quels (docs/i18n.md).
pub fn ligne_legale(langue: Langue, e: &EmetteurFige) -> String {
    let s = &e.societe;
    let mut parties = vec![e.nom_legal.clone()];
    let forme = s.forme_juridique.trim();
    if !forme.is_empty() && !matches!(forme, "EI" | "micro") {
        match s.capital {
            Some(c) if c > 0 => parties.push(tr!(langue; "{forme} au capital de {capital}", forme = forme, capital = capital(langue, c))),
            _ => parties.push(forme.to_string()),
        }
    }
    parties.extend(s.siret.as_ref().map(|v| format!("SIRET {v}"))); // i18n-ignorer : sigle conservé
    parties.extend(s.immatriculation.clone());
    parties.extend(s.code_ape.as_ref().map(|v| format!("APE {v}"))); // i18n-ignorer : sigle conservé
    parties.extend(s.tva_intracom.as_ref().map(|v| tr!(langue, sens = "numéro de TVA intracommunautaire de l'émetteur"; "TVA {numero}", numero = v)));
    parties.into_iter().filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join(" · ")
}

fn destinataire(langue: Langue, d: &DocumentDetail) -> Destinataire {
    // Le bon de livraison part avec la marchandise : adresse de livraison d'abord.
    let adresse = match d.type_document {
        TypeDocument::BonLivraison => d.adresse_chantier.as_deref().or(d.adresse_facturation.as_deref()),
        _ => d.adresse_facturation.as_deref(),
    };
    let mut l: Vec<String> = adresse.map(lignes).unwrap_or_default();
    if l.first().is_some_and(|premiere| premiere.trim() == d.client_nom.trim()) {
        l.remove(0);
    }
    Destinataire {
        nom: d.client_nom.clone(),
        lignes: l,
        attention: d.contact.as_ref().map(|c| tr!(langue; "À l'attention de {contact}", contact = c)),
        intitule: None,
    }
}

fn references(langue: Langue, d: &DocumentDetail) -> Vec<Reference> {
    let date = |iso: &str| format::date(langue, iso);
    let mut r: Vec<Reference> = Vec::new();
    let mut ajouter = |libelle: String, valeur: Option<String>| {
        if let Some(v) = valeur.filter(|v| !v.trim().is_empty()) {
            r.push(Reference { libelle, valeur: v });
        }
    };
    ajouter(tr!(langue, sens = "référence d'un document imprimé, code du client"; "Client"), Some(d.client_code.clone()));
    ajouter(tr!(langue; "Votre référence"), d.reference_client.clone());
    ajouter(tr!(langue, sens = "référence d'un document imprimé, commercial chargé du client"; "Interlocuteur"), d.libelles.commercial.clone());
    match d.type_document {
        TypeDocument::Devis => ajouter(tr!(langue, sens = "référence d'un devis imprimé"; "Valable jusqu'au"), d.date_validite.as_deref().map(date)),
        TypeDocument::CommandeClient => {
            ajouter(tr!(langue, sens = "référence d'une commande imprimée"; "Livraison prévue"), d.date_livraison.as_deref().map(date));
            ajouter(tr!(langue, sens = "référence d'une commande imprimée"; "Conditions de paiement"), d.condition_paiement.clone());
        }
        TypeDocument::Facture => ajouter(tr!(langue, sens = "échéance (date)"; "Échéance"), d.date_echeance.as_deref().map(date)),
        _ => {}
    }
    // Documents d'origine : devis, commande, bons de livraison, facture (avoir).
    for type_document in [TypeDocument::Devis, TypeDocument::CommandeClient, TypeDocument::BonLivraison, TypeDocument::Facture] {
        let numeros: Vec<String> = d
            .liens
            .iter()
            .filter(|l| l.sens == "source" && l.type_document == type_document)
            .filter_map(|l| l.numero.clone())
            .collect();
        if numeros.is_empty() {
            continue;
        }
        let plusieurs = numeros.len() > 1;
        let libelle = match (type_document, plusieurs) {
            (TypeDocument::Devis, false) => tr!(langue, sens = "document d'origine cité sur un document imprimé, forme au singulier"; "Devis"),
            (TypeDocument::Devis, true) => tr!(langue, sens = "document d'origine cité sur un document imprimé, forme au pluriel"; "Devis"),
            (TypeDocument::CommandeClient, false) => tr!(langue, sens = "document d'origine cité sur un document imprimé"; "Commande"),
            (TypeDocument::CommandeClient, true) => tr!(langue, sens = "document d'origine cité sur un document imprimé"; "Commandes"),
            (TypeDocument::BonLivraison, false) => tr!(langue, sens = "document d'origine cité sur un document imprimé"; "Bon de livraison"),
            (TypeDocument::BonLivraison, true) => tr!(langue, sens = "document d'origine cité sur un document imprimé"; "Bons de livraison"),
            (_, false) => tr!(langue, sens = "document d'origine cité sur un document imprimé"; "Facture"),
            (_, true) => tr!(langue, sens = "document d'origine cité sur un document imprimé"; "Factures"),
        };
        ajouter(libelle, Some(numeros.join(", ")));
    }
    r
}

/// Variantes possibles d'un produit configuré (étape U4), sur les devis et les commandes : leur
/// écart de prix net pour la quantité de la ligne, jamais compté dans le total. Rien sur les
/// bons de livraison, factures et avoirs.
fn variantes_imprimees(langue: Langue, d: &DocumentDetail, l: &Ligne) -> Vec<String> {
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
                0 => tr!(langue, sens = "écart de prix d'une variante"; "même prix"),
                1 => tr!(langue, sens = "écart de prix d'une variante, en plus"; "+ {montant} HT", montant = format::euros_imprime(langue, centimes)),
                _ => tr!(langue, sens = "écart de prix d'une variante, en moins"; "− {montant} HT", montant = format::euros_imprime(langue, -centimes)),
            };
            Some(if changements.is_empty() {
                tr!(langue; "Variante « {nom} », {ecart} (non comprise dans le total)", nom = nom, ecart = montant)
            } else {
                tr!(
                    langue;
                    "Variante « {nom} » : {changements}, {ecart} (non comprise dans le total)",
                    nom = nom,
                    changements = changements.join(", "),
                    ecart = montant
                )
            })
        })
        .collect()
}

/// Code de configuration à imprimer (étape U5) : devis et commandes, quand la copie le demande.
fn code_imprime(langue: Langue, d: &DocumentDetail, l: &Ligne) -> Option<String> {
    if !matches!(d.type_document, TypeDocument::Devis | TypeDocument::CommandeClient) {
        return None;
    }
    let c = l.configuration.as_ref()?;
    if c.get("codeImprime").and_then(serde_json::Value::as_bool) != Some(true) {
        return None;
    }
    c.get("code")
        .and_then(serde_json::Value::as_str)
        .filter(|x| !x.is_empty())
        .map(|x| tr!(langue, sens = "code de configuration imprimé sous une ligne"; "Code : {code}", code = x))
}

fn ligne_imprimee(langue: Langue, d: &DocumentDetail, l: &Ligne) -> LigneImprimee {
    let euros = |centimes: i64| format::euros_imprime(langue, centimes);
    let pourcent = |centiemes: i64| format::pourcent(langue, centiemes);
    let quantite = |q: i64| format::quantite(langue, q);
    let designation = lignes(&l.designation);
    match l.type_ligne {
        TypeLigne::Titre => LigneImprimee { type_ligne: "titre", designation, ..Default::default() },
        TypeLigne::Texte => LigneImprimee { type_ligne: "texte", designation, ..Default::default() },
        TypeLigne::SousTotal => LigneImprimee {
            type_ligne: "sous_total",
            designation: vec![tr!(langue; "Sous-total")],
            total: euros(l.total_ht.unwrap_or(0)),
            ..Default::default()
        },
        TypeLigne::Deduction => LigneImprimee {
            type_ligne: "deduction",
            designation,
            tva: pourcent(l.taux_tva),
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
                quantite: if montant_seul { String::new() } else { quantite(l.quantite) },
                unite: if montant_seul { String::new() } else { crate::impression::libelles::unite_imprimee(langue, l.unite.as_deref().unwrap_or_default()) },
                prix: if montant_seul { String::new() } else { format::prix_imprime(langue, l.prix_unitaire) },
                remise: if l.remise > 0 { pourcent(l.remise) } else { String::new() },
                tva: pourcent(l.taux_tva),
                total: euros(l.total_ht.unwrap_or(0)),
                situation: situation.map(|s| SituationImprimee {
                    marche: euros(s.marche),
                    avancement: pourcent(s.avancement),
                    cumul: euros(s.cumul),
                    deja: euros(s.deja),
                }),
                livraison: livraison.map(|s| LivraisonImprimee { commande: quantite(s.commande), reste: quantite(s.reste) }),
                rattachee: l.rattachement.is_some(),
                dessin: None,
                dessin_largeur: None,
                variantes: variantes_imprimees(langue, d, l),
                code_configuration: code_imprime(langue, d, l),
            }
        }
    }
}

fn totaux(langue: Langue, d: &DocumentDetail) -> Vec<Total> {
    if d.type_document == TypeDocument::BonLivraison {
        return Vec::new();
    }
    let euros = |centimes: i64| format::euros_imprime(langue, centimes);
    let t = &d.totaux;
    let mut lignes: Vec<Total> = Vec::new();
    let mut ajouter = |libelle: String, montant: String, fort: bool| lignes.push(Total { libelle, montant, fort });
    if t.remise_ht != 0 {
        ajouter(tr!(langue; "Total HT avant remise"), euros(t.total_brut_ht), false);
        let remise = if t.eco_contribution_ht != 0 {
            tr!(langue, sens = "remise de prix"; "Remise (hors éco-contribution)")
        } else {
            tr!(langue, sens = "remise de prix"; "Remise")
        };
        ajouter(remise, euros(-t.remise_ht), false);
    }
    if t.total_deductions_ht != 0 {
        ajouter(tr!(langue; "Acomptes déduits (HT)"), euros(t.total_deductions_ht), false);
    }
    ajouter(tr!(langue; "Total HT"), euros(t.total_ht), false);
    if t.eco_contribution_ht != 0 {
        ajouter(
            tr!(langue; "dont éco-contribution {ht} HT ({ttc} TTC)", ht = euros(t.eco_contribution_ht), ttc = euros(t.eco_contribution_ttc)),
            String::new(),
            false,
        );
    }
    for taux in &d.tva {
        // Libellé du taux : copié à l'enregistrement dans la langue du document (traduction du
        // référentiel des taux, ou « TVA non applicable »).
        let libelle = match &taux.libelle {
            Some(libelle) => tr!(langue; "{libelle} sur {base}", libelle = libelle, base = euros(taux.net_ht)),
            None => tr!(langue; "TVA {taux} sur {base}", taux = format::pourcent(langue, taux.taux_tva), base = euros(taux.net_ht)),
        };
        ajouter(libelle, euros(taux.tva), false);
    }
    let ttc = if d.type_document == TypeDocument::Avoir { tr!(langue; "Total TTC de l'avoir") } else { tr!(langue; "Total TTC") };
    ajouter(ttc, euros(t.total_ttc), true);
    if t.retenue_garantie != 0 {
        ajouter(
            tr!(langue; "Retenue de garantie ({pourcent})", pourcent = format::pourcent(langue, d.retenue_pourcent)),
            euros(-t.retenue_garantie),
            false,
        );
        ajouter(tr!(langue; "Net à payer"), euros(t.net_a_payer), true);
    }
    lignes
}

pub(crate) fn iban_lisible(iban: &str) -> String {
    let compact: String = iban.chars().filter(|c| !c.is_whitespace()).collect();
    compact.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(" ")
}

/// Nom d'un moyen de paiement (code de `moyens_paiement`) dans `langue`.
pub(crate) fn libelle_moyen(langue: Langue, code: &str) -> Option<String> {
    Some(match code {
        "virement" => tr!(langue, sens = "nom d'un moyen de paiement"; "Virement"),
        "cheque" => tr!(langue, sens = "nom d'un moyen de paiement"; "Chèque"),
        "carte" => tr!(langue, sens = "nom d'un moyen de paiement"; "Carte bancaire"),
        "especes" => tr!(langue, sens = "nom d'un moyen de paiement"; "Espèces"),
        "prelevement" => tr!(langue, sens = "nom d'un moyen de paiement"; "Prélèvement SEPA"),
        "traite" => tr!(langue, sens = "nom d'un moyen de paiement"; "Traite / LCR"),
        _ => return None,
    })
}

/// La banque dont les coordonnées s'impriment sur une facture : la banque de l'émetteur, si les
/// Préférences le demandent et qu'elle a un IBAN.
fn banque_imprimee<'a>(d: &DocumentDetail, e: &'a EmetteurFige, p: &ParametresDocuments) -> Option<&'a Banque> {
    if d.type_document != TypeDocument::Facture || !p.rib_sur_factures {
        return None;
    }
    e.banque.as_ref().filter(|b| b.iban.is_some())
}

/// Moyen de paiement d'une facture : celui de sa condition de paiement ; sans lui, des
/// coordonnées bancaires imprimées valent virement (comme le texte d'origine).
fn moyen_retenu<'a>(moyen: Option<&'a str>, banque: Option<&Banque>) -> Option<&'a str> {
    moyen.or(banque.map(|_| "virement"))
}

/// Consigne de règlement : le numéro à reporter sur le virement, ou au dos du chèque.
fn consigne(langue: Langue, numero: Option<&str>, moyen: Option<&str>, banque: bool) -> Option<String> {
    match (moyen, numero) {
        (Some("cheque"), Some(n)) => Some(tr!(langue; "Merci d'indiquer le numéro {numero} au dos du chèque.", numero = n)),
        (Some("cheque"), None) => Some(tr!(langue; "Merci d'indiquer le numéro de la facture au dos du chèque.")),
        (Some("virement"), Some(n)) if banque => Some(tr!(langue; "Merci d'indiquer le numéro {numero} dans le libellé du virement.", numero = n)),
        (Some("virement"), None) if banque => Some(tr!(langue; "Merci d'indiquer le numéro de la facture dans le libellé du virement.")),
        _ => None,
    }
}

/// Lignes de règlement d'origine (bloc à filet de couleur) : virement à la banque `b`.
pub(crate) fn lignes_reglement(langue: Langue, b: &Banque, numero: Option<&str>) -> Vec<String> {
    let mut lignes = vec![
        tr!(langue; "Règlement par virement : {banque}", banque = b.nom),
        format!("IBAN {}", iban_lisible(b.iban.as_deref().unwrap_or_default())), // i18n-ignorer : sigle conservé
    ];
    lignes.extend(b.bic.as_ref().map(|bic| format!("BIC {bic}"))); // i18n-ignorer : sigle conservé
    lignes.extend(consigne(langue, numero, Some("virement"), true));
    lignes
}

/// Bloc de paiement d'une facture (rien sur les autres documents, ni sans rien à y dire).
/// `moyen` : code du moyen de paiement de sa condition de paiement.
fn paiement(langue: Langue, d: &DocumentDetail, e: &EmetteurFige, p: &ParametresDocuments, moyen: Option<&str>) -> Option<PaiementImprime> {
    if d.type_document != TypeDocument::Facture {
        return None;
    }
    let banque = banque_imprimee(d, e, p);
    bloc_paiement(langue, moyen_retenu(moyen, banque), d.condition_paiement.clone(), &e.nom_legal, banque, d.numero.as_deref())
}

/// Bloc de paiement, ses valeurs choisies : moyen de paiement (code), conditions, bénéficiaire
/// (raison sociale), banque dont les coordonnées s'impriment, numéro de la facture.
pub(crate) fn bloc_paiement(
    langue: Langue,
    moyen: Option<&str>,
    conditions: Option<String>,
    beneficiaire: &str,
    banque: Option<&Banque>,
    numero: Option<&str>,
) -> Option<PaiementImprime> {
    let mut lignes: Vec<Reference> = Vec::new();
    let mut ajouter = |libelle: String, valeur: Option<String>| {
        if let Some(v) = valeur.filter(|v| !v.trim().is_empty()) {
            lignes.push(Reference { libelle, valeur: v });
        }
    };
    ajouter(tr!(langue, sens = "bloc de paiement d'une facture imprimée"; "Moyen de paiement"), moyen.and_then(|m| libelle_moyen(langue, m)));
    ajouter(tr!(langue, sens = "bloc de paiement d'une facture imprimée"; "Conditions"), conditions);
    if moyen == Some("cheque") {
        ajouter(tr!(langue, sens = "bloc de paiement d'une facture imprimée, bénéficiaire d'un chèque"; "À l'ordre de"), Some(beneficiaire.to_string()));
    }
    if let Some(b) = banque {
        ajouter(tr!(langue, sens = "bloc de paiement d'une facture imprimée"; "Titulaire du compte"), Some(beneficiaire.to_string()));
        ajouter(tr!(langue, sens = "bloc de paiement d'une facture imprimée, nom de la banque"; "Banque"), Some(b.nom.clone()));
        ajouter("IBAN".into(), b.iban.as_deref().map(iban_lisible)); // i18n-ignorer : sigle conservé
        ajouter("BIC".into(), b.bic.clone()); // i18n-ignorer : sigle conservé
    }
    ajouter(tr!(langue, sens = "bloc de paiement d'une facture imprimée, numéro à rappeler en payant"; "Référence"), numero.map(String::from));
    if lignes.is_empty() {
        return None;
    }
    Some(PaiementImprime {
        titre: tr!(langue, sens = "titre du bloc de paiement d'une facture imprimée"; "Paiement"),
        lignes,
        consigne: consigne(langue, numero, moyen, banque.is_some()),
        ..Default::default()
    })
}

/// Codes des mentions qu'un modèle d'impression peut regrouper sous le bloc de paiement.
const MENTIONS_PAIEMENT: [&str; 4] = ["echeance", "penalites", "indemnite", "escompte"];

/// Légende du QR code de paiement, dans `langue`.
pub(crate) fn legende_qr(langue: Langue) -> String {
    tr!(langue; "Scannez avec l'application de votre banque pour payer.")
}

/// Ce que le modèle d'impression ajoute au bloc de paiement d'une facture : ses mentions de
/// paiement (sorties du pied, mêmes textes, même ordre) et le QR code SEPA d'un virement
/// (facture numérotée, IBAN imprimé, net à payer positif). Sans bloc, rien ne change.
pub fn appliquer_paiement(donnees: &mut DonneesImpression, d: &DocumentDetail, e: &EmetteurFige, p: &ParametresDocuments, moyen: Option<&str>, r: &ReglagesModele) {
    let Some(bloc) = donnees.paiement.as_mut() else { return };
    if r.paiement_mentions {
        for m in d.mentions.iter().filter(|m| m.zone == Zone::Pied && MENTIONS_PAIEMENT.contains(&m.code.as_str())) {
            if let Some(i) = donnees.mentions.pied.iter().position(|t| *t == m.texte) {
                bloc.mentions.push(donnees.mentions.pied.remove(i));
            }
        }
    }
    if r.paiement_qr {
        let banque = banque_imprimee(d, e, p);
        let qr = match (banque, d.numero.as_deref(), moyen_retenu(moyen, banque)) {
            (Some(b), Some(numero), Some("virement")) => {
                super::qr_paiement::virement(b.bic.as_deref(), &e.nom_legal, b.iban.as_deref().unwrap_or_default(), d.totaux.net_a_payer, numero)
            }
            _ => None,
        };
        if qr.is_some() {
            bloc.qr = qr;
            bloc.legende_qr = Some(legende_qr(d.langue));
        }
    }
}

/// Construit les données d'impression d'un document, dans sa langue (`d.langue`).
/// `moyen` : code du moyen de paiement de sa condition de paiement ; `logo` : chemin virtuel du
/// logo s'il est fourni au rendu ; `dessins` : SVG fournis au rendu.
pub fn construire(d: &DocumentDetail, e: &EmetteurFige, p: &ParametresDocuments, moyen: Option<&str>, logo: Option<String>, dessins: &Dessins) -> DonneesImpression {
    let langue = d.langue;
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
        TypeDocument::Devis => Some(Signature { textes: signature_textes, cadre: Some(tr!(langue; "Date, signature et mention « Bon pour accord »")) }),
        TypeDocument::BonLivraison => Some(Signature { textes: Vec::new(), cadre: Some(tr!(langue; "Reçu par le client : date, nom et signature")) }),
        _ if !signature_textes.is_empty() => Some(Signature { textes: signature_textes, cadre: None }),
        _ => None,
    };
    let reglement = banque_imprimee(d, e, p).map(|b| lignes_reglement(langue, b, d.numero.as_deref())).unwrap_or_default();
    // Conditions générales : texte des Préférences, déjà dans la langue du document (`lire_dans`).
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
            let mut li = ligne_imprimee(langue, d, l);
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
    let titre = titre(langue, d, &e.societe);
    let rappel = match &d.numero {
        Some(n) => format!("{titre} {n}"),
        None => titre.clone(),
    };
    DonneesImpression {
        modele: modele(d.type_document),
        numero: d.numero.clone(),
        date: format::date(langue, &d.date),
        filigrane: filigrane(langue, d),
        repere: None,
        references: references(langue, d),
        emetteur: emetteur_imprime(langue, e, logo),
        destinataire: destinataire(langue, d),
        chantier,
        libelle_lieu: crate::ventes::mentions::libelle_lieu(langue, &e.societe),
        objet: d.objet.clone().filter(|o| !o.trim().is_empty()),
        introduction: lignes_option(d.introduction.as_deref()),
        pied: lignes_option(d.pied.as_deref()),
        colonnes,
        lignes: lignes_doc,
        totaux: totaux(langue, d),
        mentions,
        signature,
        reglement,
        paiement: paiement(langue, d, e, p, moyen),
        cgv,
        ligne_legale: ligne_legale(langue, e),
        rappel,
        titre,
        style: StyleImprime::default(),
        langue: langue_typst(langue),
        libelles: libelles(langue),
    }
}
