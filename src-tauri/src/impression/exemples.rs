//! Aperçu d'un modèle d'impression en cours d'édition (Paramètres › Modèles d'impression) : sur
//! un vrai document, ou sur un document d'exemple aux données de l'entreprise.

use rusqlite::Connection;
use serde::Deserialize;
use serde_json::Value;

use super::donnees::{
    bloc_paiement, emetteur_imprime, legende_qr, ligne_legale, lignes_reglement, Colonnes, Destinataire, DonneesImpression, LigneImprimee, MentionsImprimees,
    PaiementImprime, Reference, Signature, Total,
};
use super::libelles::{langue_typst, libelles};
use super::modeles::{self, Habillage, ReglagesModele, SaisieCharte};
use super::{emetteur, rendre_document_habille};
use crate::commun::format;
use crate::error::{AppError, Resultat};
use crate::i18n::{langue_interface, Langue};
use crate::parametres::banques::Banque;
use crate::tr;

/// Ce sur quoi l'aperçu s'affiche : un document enregistré, ou l'exemple d'un type de document.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExempleApercu {
    pub type_document: String,
    pub document_id: Option<i64>,
}

const VENTES: [&str; 5] = ["devis", "commande_client", "bon_livraison", "facture", "avoir"];

/// Ligne d'exemple : code, désignation, description, quantité (millièmes), unité, prix unitaire
/// (centimes), remise et TVA (centièmes de %).
struct Exemple(&'static str, &'static str, Option<&'static str>, i64, &'static str, i64, i64, i64);

const LIGNES: [Exemple; 4] = [
    Exemple("POR-83", "Porte intérieure en chêne, 83 cm", Some("Huisserie et quincaillerie comprises"), 3_000, "u", 42_000, 0, 1_000),
    Exemple("PAU-140", "Paumelles inox 140 mm", None, 6_000, "u", 1_250, 500, 1_000),
    Exemple("MO-POSE", "Main-d'œuvre de pose", None, 8_000, "h", 5_500, 0, 1_000),
    Exemple("", "Évacuation des déchets de chantier", None, 1_000, "forfait", 8_000, 0, 2_000),
];

/// Banque de la facture d'exemple quand l'entreprise n'en a pas encore avec un IBAN (IBAN
/// français au format valide).
fn banque_exemple() -> Banque {
    Banque {
        id: None,
        nom: "Banque exemple".into(), // i18n-ignorer : donnée d'exemple
        domiciliation: None,
        iban: Some("FR7630006000011234567890189".into()),
        bic: Some("AGRIFRPP".into()),
        compte: None,
        journal: None,
        par_defaut: true,
        actif: true,
        format_sepa: "pain.001.001.09".into(),
    }
}

/// La banque de l'entreprise si elle a un IBAN, sinon celle de l'exemple.
fn banque_facture_exemple(e: &super::emetteur::EmetteurFige) -> Banque {
    e.banque.clone().filter(|b| b.iban.is_some()).unwrap_or_else(banque_exemple)
}

/// Bloc de paiement de la facture d'exemple, avec ce que le modèle y ajoute : toutes les
/// mentions du pied (celles de l'exemple parlent du paiement) et le QR code d'un virement de
/// `net` centimes.
fn paiement_exemple(
    langue: Langue,
    e: &super::emetteur::EmetteurFige,
    numero: &str,
    net: i64,
    mentions: &mut MentionsImprimees,
    r: &ReglagesModele,
) -> Option<PaiementImprime> {
    let banque = banque_facture_exemple(e);
    // i18n-ignorer : donnée d'exemple
    let mut p = bloc_paiement(langue, Some("virement"), Some("30 jours fin de mois".into()), &e.nom_legal, Some(&banque), Some(numero))?;
    if r.paiement_mentions {
        p.mentions = std::mem::take(&mut mentions.pied);
    }
    if r.paiement_qr {
        p.qr = super::qr_paiement::virement(banque.bic.as_deref(), &e.nom_legal, banque.iban.as_deref().unwrap_or_default(), net, numero);
        p.legende_qr = p.qr.as_ref().map(|_| legende_qr(langue));
    }
    Some(p)
}

fn titre(texte: &str) -> LigneImprimee {
    LigneImprimee { type_ligne: "titre", designation: vec![texte.into()], ..Default::default() }
}

/// Données d'un document d'exemple du type donné, au nom de l'entreprise, avec le bloc de
/// paiement que demandent les réglages `r`. C'est un aperçu à l'écran : ses libellés sont dans la
/// langue de l'interface (les données d'exemple restent).
pub fn donnees(conn: &Connection, type_document: &str, r: &ReglagesModele) -> Resultat<DonneesImpression> {
    let langue = langue_interface();
    let euros = |centimes: i64| format::euros_imprime(langue, centimes);
    let pourcent = |centiemes: i64| format::pourcent(langue, centiemes);
    let e = emetteur::actuel(conn)?;
    let achat = !VENTES.contains(&type_document);
    let avec_prix = !matches!(type_document, "bon_livraison" | "demande_prix" | "bon_reception");
    let total_ligne = |l: &Exemple| (l.3 * l.5 / 1000) * (10_000 - l.6) / 10_000;
    let mut lignes = vec![titre(if achat { "Bois et quincaillerie" } else { "Menuiseries intérieures" })];
    let mut sous_total = 0;
    let mut bases: Vec<(i64, i64)> = Vec::new();
    for (i, l) in LIGNES.iter().enumerate() {
        if i == 2 {
            lignes.push(LigneImprimee {
                type_ligne: "sous_total",
                designation: vec![tr!(langue; "Sous-total")],
                total: if avec_prix { euros(sous_total) } else { String::new() },
                ..Default::default()
            });
            lignes.push(titre("Pose et finitions"));
        }
        let total = total_ligne(l);
        sous_total += total;
        match bases.iter_mut().find(|(taux, _)| *taux == l.7) {
            Some((_, base)) => *base += total,
            None => bases.push((l.7, total)),
        }
        lignes.push(LigneImprimee {
            type_ligne: "article",
            code: l.0.into(),
            designation: vec![l.1.into()],
            description: l.2.map(|d| vec![d.into()]),
            quantite: format::quantite(langue, l.3),
            unite: l.4.into(),
            prix: if avec_prix { format::prix_imprime(langue, l.5 * 100) } else { String::new() },
            remise: if avec_prix && l.6 > 0 { pourcent(l.6) } else { String::new() },
            tva: if avec_prix { pourcent(l.7) } else { String::new() },
            total: if avec_prix { euros(total) } else { String::new() },
            ..Default::default()
        });
    }
    let total_ht: i64 = bases.iter().map(|(_, b)| b).sum();
    let mut totaux = Vec::new();
    let mut total_ttc = 0;
    if avec_prix {
        totaux.push(Total { libelle: tr!(langue; "Total HT"), montant: euros(total_ht), fort: false });
        let mut tva_totale = 0;
        for (taux, base) in &bases {
            let tva = (base * taux + 5_000) / 10_000;
            tva_totale += tva;
            totaux.push(Total { libelle: tr!(langue; "TVA {taux} sur {base}", taux = pourcent(*taux), base = euros(*base)), montant: euros(tva), fort: false });
        }
        total_ttc = total_ht + tva_totale;
        totaux.push(Total { libelle: tr!(langue; "Total TTC"), montant: euros(total_ttc), fort: true });
    }
    let (titre_doc, numero) = match type_document {
        "devis" => (tr!(langue, sens = "titre d'un document imprimé"; "Devis"), "D2026-0042"),
        "commande_client" => (tr!(langue, sens = "titre d'un document d'exemple"; "Commande"), "C2026-0042"),
        "bon_livraison" => (tr!(langue, sens = "titre d'un document imprimé"; "Bon de livraison"), "BL2026-0042"),
        "facture" => (tr!(langue, sens = "titre d'un document imprimé"; "Facture"), "F2026-0042"),
        "avoir" => (tr!(langue, sens = "avoir (document)"; "Avoir"), "AV2026-0042"),
        "demande_prix" => (tr!(langue, sens = "titre d'un document d'exemple"; "Demande de prix"), "DP2026-0042"),
        "commande_fournisseur" => (tr!(langue, sens = "titre d'un document d'exemple"; "Commande fournisseur"), "CF2026-0042"),
        "bon_reception" => (tr!(langue, sens = "titre d'un document d'exemple"; "Bon de réception"), "BR2026-0042"),
        _ => return Err(AppError::validation("typeDocument", tr!("Type de document inconnu."))),
    };
    let modele = match type_document {
        "devis" => "devis",
        "bon_livraison" => "livraison",
        "facture" => "facture",
        "avoir" => "avoir",
        _ => "commande",
    };
    let client = if achat { tr!(langue; "Notre n° client") } else { tr!(langue, sens = "référence d'un document imprimé, code du client"; "Client") };
    let mut references = vec![Reference { libelle: client, valeur: "C0007".into() }];
    if type_document == "devis" {
        references.push(Reference { libelle: tr!(langue, sens = "référence d'un devis d'exemple"; "Validité"), valeur: "30 jours".into() });
    }
    let destinataire = if achat {
        Destinataire {
            nom: "Scierie du Jura".into(),
            lignes: vec!["4 route des Sapins".into(), "39300 Champagnole".into()],
            attention: None,
            intitule: Some(crate::achats::impression::intitule_fournisseur(langue)),
        }
    } else {
        Destinataire { nom: "M. et Mme Dupont".into(), lignes: vec!["12 rue des Lilas".into(), "69007 Lyon".into()], attention: None, intitule: None }
    };
    let mut mentions = MentionsImprimees::default();
    if matches!(type_document, "facture" | "avoir") {
        mentions.pied = vec![
            "Pénalités de retard : trois fois le taux d'intérêt légal.".into(),
            "Indemnité forfaitaire pour frais de recouvrement : 40 € (clients professionnels).".into(),
        ];
    }
    let signature = match type_document {
        "devis" => Some(Signature { textes: Vec::new(), cadre: Some(tr!(langue; "Date, signature et mention « Bon pour accord »")) }),
        "bon_livraison" => Some(Signature { textes: Vec::new(), cadre: Some(tr!(langue; "Reçu par le client : date, nom et signature")) }),
        _ => None,
    };
    // Les lignes de règlement d'une facture (coordonnées bancaires), les conditions de paiement
    // d'une commande fournisseur.
    let reglement = match type_document {
        "facture" => lignes_reglement(langue, &banque_facture_exemple(&e), Some(numero)),
        "commande_fournisseur" => vec!["Conditions de paiement : 30 jours fin de mois".into()],
        _ => Vec::new(),
    };
    let paiement = if type_document == "facture" { paiement_exemple(langue, &e, numero, total_ttc, &mut mentions, r) } else { None };
    let colonnes = Colonnes { code: true, prix: avec_prix, pu: true, unite: true, remise: avec_prix, tva: avec_prix, situation: false, livraison: false };
    Ok(DonneesImpression {
        modele,
        numero: Some(numero.into()),
        date: format::date(langue, &crate::ventes::repo::aujourd_hui()),
        filigrane: Some(tr!(langue, sens = "filigrane d'un document d'exemple"; "EXEMPLE")),
        repere: None,
        references,
        emetteur: emetteur_imprime(langue, &e, None),
        destinataire,
        chantier: None,
        libelle_lieu: tr!(langue; "Lieu d'exécution des travaux"),
        objet: Some(if achat { "Approvisionnement du chantier Dupont".into() } else { "Rénovation des portes intérieures".into() }),
        introduction: None,
        pied: None,
        colonnes,
        lignes,
        totaux,
        mentions,
        signature,
        reglement,
        paiement,
        cgv: None,
        ligne_legale: ligne_legale(langue, &e),
        rappel: format!("{titre_doc} {numero}"),
        titre: titre_doc,
        style: Default::default(),
        langue: langue_typst(langue),
        libelles: libelles(langue),
    })
}

/// Rend un document d'exemple avec l'habillage donné ; sans les labels, puis sans le logo, s'ils
/// sont illisibles.
fn rendre_exemple(conn: &Connection, type_document: &str, habillage: &Habillage) -> Resultat<(Vec<u8>, Vec<String>)> {
    let mut d = donnees(conn, type_document, &habillage.reglages)?;
    modeles::appliquer_colonnes(&mut d.colonnes, &habillage.reglages, type_document);
    d.style = habillage.style.clone();
    let json: Value = serde_json::to_value(&d).map_err(|e| AppError::base(e.to_string()))?;
    let ident = format!("anvaya/exemple/{type_document}");
    crate::reglements::impression::rendre(conn, "document", json, &ident, &crate::ventes::repo::aujourd_hui(), langue_interface())
}

/// Aperçu d'un modèle en cours d'édition : (PDF, nom, avertissements). Rien n'est enregistré ;
/// une facture émise est rendue à neuf, son original archivé ne change pas.
pub fn apercu(conn: &Connection, reglages: ReglagesModele, charte: &SaisieCharte, exemple: &ExempleApercu) -> Resultat<(Vec<u8>, String, Vec<String>)> {
    let reglages = modeles::valider_reglages(reglages)?;
    let charte = modeles::valider_charte(charte.clone())?;
    let habillage = modeles::habillage(conn, &reglages, Some(&charte), langue_interface())?;
    let type_document = exemple.type_document.as_str();
    match exemple.document_id {
        Some(id) if VENTES.contains(&type_document) => {
            let d = crate::ventes::repo::lire(conn, id)?;
            let e = emetteur::du_document(conn, id)?;
            let r = rendre_document_habille(conn, &d, &e, &habillage)?;
            Ok((r.pdf, super::fichiers::nom_fichier(&d), r.avertissements))
        }
        Some(id) => {
            let d = crate::achats::repo::lire(conn, id)?;
            let pdf = crate::achats::impression::pdf_habille(conn, &d, &habillage)?;
            Ok((pdf.octets, pdf.nom, pdf.avertissements))
        }
        None => {
            let (pdf, avertissements) = rendre_exemple(conn, type_document, &habillage)?;
            Ok((pdf, tr!("Exemple - {type_document}.pdf", type_document = type_document), avertissements))
        }
    }
}

/// Documents proposés pour l'aperçu : les 10 derniers du type donné (identifiant, libellé).
pub fn documents(conn: &Connection, type_document: &str) -> Resultat<Vec<(i64, String)>> {
    let sql = if VENTES.contains(&type_document) {
        "SELECT id, coalesce(numero, ?2) || ' - ' || client_nom FROM documents_vente WHERE type = ?1 ORDER BY date DESC, id DESC LIMIT 10"
    } else {
        "SELECT id, coalesce(numero, ?2) || ' - ' || fournisseur_nom FROM documents_achat WHERE type = ?1 ORDER BY date DESC, id DESC LIMIT 10"
    };
    let sans_numero = tr!("Sans numéro");
    let mut stmt = conn.prepare(sql)?;
    let liste = stmt.query_map([type_document, sans_numero.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}
