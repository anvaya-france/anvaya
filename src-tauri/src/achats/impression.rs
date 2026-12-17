//! PDF d'une demande de prix, d'une commande fournisseur (7A) ou d'un bon de réception (7B) :
//! le modèle des documents (`modeles/document.typ`) avec l'entreprise en émetteur et le
//! fournisseur en destinataire ; pas de prix sur une demande de prix ni sur une réception.

use rusqlite::Connection;

use super::model::DocumentAchat;
use super::repo;
use crate::commun::calcul::TypeLigne;
use crate::error::{AppError, Resultat};
use crate::impression::donnees::{
    emetteur_imprime, euros, ligne_legale, prix_fr, Colonnes, Destinataire, DonneesImpression, LigneImprimee, MentionsImprimees, Reference, Total,
};
use crate::impression::{emetteur, modeles};
use crate::ventes::mentions::{date_fr, pourcent_fr};
use crate::ventes::suivi::quantite_lisible;

/// Le PDF d'un document d'achat.
pub struct PdfAchat {
    pub octets: Vec<u8>,
    pub nom: String,
    pub avertissements: Vec<String>,
}

fn lignes(texte: &str) -> Vec<String> {
    texte.lines().map(str::trim_end).map(String::from).collect()
}

fn lignes_option(texte: Option<&str>) -> Option<Vec<String>> {
    texte.map(str::trim).filter(|t| !t.is_empty()).map(lignes)
}

/// « Commande fournisseur CF2026-0001 - Scierie du Jura.pdf ».
pub fn nom_fichier(d: &DocumentAchat) -> String {
    let nom: String = d.fournisseur_nom.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    format!("{} {} - {}.pdf", d.type_document.libelle(), d.numero.clone().unwrap_or_default(), nom.trim())
}

fn ligne_imprimee(d: &DocumentAchat, l: &super::model::LigneAchat) -> LigneImprimee {
    let designation = lignes(&l.designation);
    let avec_prix = d.type_document.avec_prix();
    match l.type_ligne {
        TypeLigne::Titre => LigneImprimee { type_ligne: "titre", designation, ..Default::default() },
        TypeLigne::Texte => LigneImprimee { type_ligne: "texte", designation, ..Default::default() },
        TypeLigne::SousTotal => LigneImprimee {
            type_ligne: "sous_total",
            designation: vec!["Sous-total".into()],
            total: if avec_prix { euros(l.total_ht.unwrap_or(0)) } else { String::new() },
            ..Default::default()
        },
        _ => {
            let montant_seul = l.montant.is_some();
            LigneImprimee {
                type_ligne: "article",
                code: l.code.clone().unwrap_or_default(),
                designation,
                description: lignes_option(l.description.as_deref()),
                quantite: if montant_seul { String::new() } else { quantite_lisible(l.quantite) },
                unite: if montant_seul { String::new() } else { l.unite.clone().unwrap_or_default() },
                prix: if avec_prix && !montant_seul { prix_fr(l.prix_unitaire) } else { String::new() },
                remise: if avec_prix && l.remise > 0 { pourcent_fr(l.remise) } else { String::new() },
                tva: if avec_prix { pourcent_fr(l.taux_tva) } else { String::new() },
                total: if avec_prix { euros(l.total_ht.unwrap_or(0)) } else { String::new() },
                ..Default::default()
            }
        }
    }
}

/// Données d'impression d'un document d'achat.
pub fn donnees(conn: &Connection, d: &DocumentAchat) -> Resultat<DonneesImpression> {
    let e = emetteur::actuel(conn)?;
    let avec_prix = d.type_document.avec_prix();
    let mut references: Vec<Reference> = Vec::new();
    let mut ajouter = |libelle: &str, valeur: Option<String>| {
        if let Some(v) = valeur.filter(|v| !v.trim().is_empty()) {
            references.push(Reference { libelle: libelle.into(), valeur: v });
        }
    };
    ajouter("Notre n° client", d.notre_numero_client.clone());
    if d.type_document == super::TypeAchat::BonReception {
        // Le bon de livraison du fournisseur et la commande reçue.
        ajouter("Bon de livraison n°", d.reference_fournisseur.clone());
        let commandes: Vec<String> = d.liens.iter().filter(|l| l.sens == "source").filter_map(|l| l.numero.clone()).collect();
        ajouter("Commande n°", Some(commandes.join(", ")));
    } else {
        ajouter("Votre référence", d.reference_fournisseur.clone());
        ajouter("Livraison souhaitée le", d.date_livraison.as_deref().map(date_fr));
    }
    let mut adresse: Vec<String> = d.fournisseur_adresse.as_deref().map(lignes).unwrap_or_default();
    if adresse.first().is_some_and(|premiere| premiere.trim() == d.fournisseur_nom.trim()) {
        adresse.remove(0);
    }
    let lignes_doc: Vec<LigneImprimee> = d.lignes.iter().map(|l| ligne_imprimee(d, l)).collect();
    let colonnes = Colonnes {
        code: lignes_doc.iter().any(|l| !l.code.is_empty()),
        prix: avec_prix,
        pu: true,
        unite: true,
        remise: lignes_doc.iter().any(|l| !l.remise.is_empty()),
        tva: avec_prix,
        situation: false,
        livraison: false,
    };
    let mut totaux: Vec<Total> = Vec::new();
    if avec_prix {
        totaux.push(Total { libelle: "Total HT".into(), montant: euros(d.total_ht), fort: false });
        for t in &d.tva {
            totaux.push(Total { libelle: format!("TVA {} sur {}", pourcent_fr(t.taux_tva), euros(t.base_ht)), montant: euros(t.tva), fort: false });
        }
        totaux.push(Total { libelle: "Total TTC".into(), montant: euros(d.total_ttc), fort: true });
    }
    let mut reglement = Vec::new();
    if avec_prix {
        reglement.extend(d.condition_paiement.as_ref().map(|c| format!("Conditions de paiement : {c}")));
    }
    let titre = d.type_document.libelle().to_string();
    Ok(DonneesImpression {
        modele: "commande",
        rappel: format!("{titre} {}", d.numero.clone().unwrap_or_default()),
        titre,
        numero: d.numero.clone(),
        date: date_fr(&d.date),
        filigrane: None,
        references,
        emetteur: emetteur_imprime(&e, None),
        destinataire: Destinataire {
            nom: d.fournisseur_nom.clone(),
            lignes: adresse,
            attention: d.contact.as_ref().map(|c| format!("À l'attention de {c}")),
        },
        chantier: d.adresse_livraison.as_deref().map(lignes),
        libelle_lieu: "Adresse de livraison",
        objet: d.objet.clone().filter(|o| !o.trim().is_empty()),
        introduction: lignes_option(d.introduction.as_deref()),
        pied: lignes_option(d.notes.as_deref()),
        colonnes,
        lignes: lignes_doc,
        totaux,
        mentions: MentionsImprimees::default(),
        signature: None,
        reglement,
        cgv: None,
        ligne_legale: ligne_legale(&e),
        style: crate::impression::modeles::StyleImprime::default(),
    })
}

/// Rend le PDF du document, tel qu'il est maintenant, dans son modèle d'impression (celui du
/// document, de son fournisseur, du type de document, ou « Standard »).
pub fn pdf(conn: &Connection, id: i64) -> Resultat<PdfAchat> {
    let d = repo::lire(conn, id)?;
    let modele = modeles::pour_document(conn, modeles::Cible::Achat, id)?;
    let habillage = modeles::habillage(conn, &modele.reglages, None)?;
    pdf_habille(conn, &d, &habillage)
}

/// Rend le PDF du document avec un habillage donné (aperçu d'un modèle en cours d'édition).
pub fn pdf_habille(conn: &Connection, d: &DocumentAchat, habillage: &modeles::Habillage) -> Resultat<PdfAchat> {
    let mut donnees = donnees(conn, d)?;
    modeles::appliquer_colonnes(&mut donnees.colonnes, &habillage.reglages, d.type_document.as_str());
    donnees.style = habillage.style.clone();
    let json = serde_json::to_value(&donnees).map_err(|e| AppError::base(e.to_string()))?;
    let ident = format!("anvaya/{}/{}", d.type_document.as_str(), d.id);
    let (octets, avertissements) = crate::reglements::impression::rendre(conn, "document", json, &ident, &d.modifie_le)?;
    Ok(PdfAchat { nom: nom_fichier(d), octets, avertissements })
}
