//! PDF d'une demande de prix, d'une commande fournisseur (7A) ou d'un bon de réception (7B) :
//! le modèle des documents (`modeles/document.typ`) avec l'entreprise en émetteur et le
//! fournisseur en destinataire ; pas de prix sur une demande de prix ni sur une réception.

use rusqlite::Connection;

use super::model::DocumentAchat;
use super::repo;
use crate::commun::calcul::TypeLigne;
use crate::error::{AppError, Resultat};
use crate::commun::format;
use crate::i18n::Langue;
use crate::impression::donnees::{
    emetteur_imprime, ligne_legale, Colonnes, Destinataire, DonneesImpression, LigneImprimee, MentionsImprimees, Reference, Total,
};
use crate::impression::libelles::{langue_typst, libelles};
use crate::impression::{emetteur, modeles};
use crate::tr;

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

/// « Commande fournisseur CF2026-0001 - Scierie du Jura.pdf », le type dans la langue du document.
/// Intitulé du bloc du fournisseur dans un en-tête face à face.
pub fn intitule_fournisseur(langue: Langue) -> String {
    tr!(langue, sens = "intitulé du bloc d'adresse du fournisseur sur un document imprimé"; "Fournisseur")
}

pub fn nom_fichier(d: &DocumentAchat) -> String {
    let nom: String = d.fournisseur_nom.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    format!("{} {} - {}.pdf", d.type_document.libelle(d.langue), d.numero.clone().unwrap_or_default(), nom.trim())
}

fn ligne_imprimee(d: &DocumentAchat, l: &super::model::LigneAchat) -> LigneImprimee {
    let langue = d.langue;
    let euros = |centimes: i64| format::euros_imprime(langue, centimes);
    let designation = lignes(&l.designation);
    let avec_prix = d.type_document.avec_prix();
    match l.type_ligne {
        TypeLigne::Titre => LigneImprimee { type_ligne: "titre", designation, ..Default::default() },
        TypeLigne::Texte => LigneImprimee { type_ligne: "texte", designation, ..Default::default() },
        TypeLigne::SousTotal => LigneImprimee {
            type_ligne: "sous_total",
            designation: vec![tr!(langue; "Sous-total")],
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
                quantite: if montant_seul { String::new() } else { format::quantite(langue, l.quantite) },
                unite: if montant_seul { String::new() } else { crate::impression::libelles::unite_imprimee(langue, l.unite.as_deref().unwrap_or_default()) },
                prix: if avec_prix && !montant_seul { format::prix_imprime(langue, l.prix_unitaire) } else { String::new() },
                remise: if avec_prix && l.remise > 0 { format::pourcent(langue, l.remise) } else { String::new() },
                tva: if avec_prix { format::pourcent(langue, l.taux_tva) } else { String::new() },
                total: if avec_prix { euros(l.total_ht.unwrap_or(0)) } else { String::new() },
                ..Default::default()
            }
        }
    }
}

/// Données d'impression d'un document d'achat, dans la langue du document.
pub fn donnees(conn: &Connection, d: &DocumentAchat) -> Resultat<DonneesImpression> {
    let langue: Langue = d.langue;
    let euros = |centimes: i64| format::euros_imprime(langue, centimes);
    let date = |iso: &str| format::date(langue, iso);
    let e = emetteur::actuel(conn)?;
    let avec_prix = d.type_document.avec_prix();
    let mut references: Vec<Reference> = Vec::new();
    let mut ajouter = |libelle: String, valeur: Option<String>| {
        if let Some(v) = valeur.filter(|v| !v.trim().is_empty()) {
            references.push(Reference { libelle, valeur: v });
        }
    };
    ajouter(tr!(langue; "Notre n° client"), d.notre_numero_client.clone());
    if d.type_document == super::TypeAchat::BonReception {
        // Le bon de livraison du fournisseur et la commande reçue.
        ajouter(tr!(langue; "Bon de livraison n°"), d.reference_fournisseur.clone());
        let commandes: Vec<String> = d.liens.iter().filter(|l| l.sens == "source").filter_map(|l| l.numero.clone()).collect();
        ajouter(tr!(langue; "Commande n°"), Some(commandes.join(", ")));
    } else {
        ajouter(tr!(langue; "Votre référence"), d.reference_fournisseur.clone());
        ajouter(tr!(langue; "Livraison souhaitée le"), d.date_livraison.as_deref().map(date));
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
        totaux.push(Total { libelle: tr!(langue; "Total HT"), montant: euros(d.total_ht), fort: false });
        for t in &d.tva {
            let libelle = tr!(langue; "TVA {taux} sur {base}", taux = format::pourcent(langue, t.taux_tva), base = euros(t.base_ht));
            totaux.push(Total { libelle, montant: euros(t.tva), fort: false });
        }
        totaux.push(Total { libelle: tr!(langue; "Total TTC"), montant: euros(d.total_ttc), fort: true });
    }
    let mut reglement = Vec::new();
    if avec_prix {
        reglement.extend(d.condition_paiement.as_ref().map(|c| tr!(langue; "Conditions de paiement : {condition}", condition = c)));
    }
    let titre = d.type_document.libelle(langue);
    Ok(DonneesImpression {
        modele: "commande",
        rappel: format!("{titre} {}", d.numero.clone().unwrap_or_default()),
        titre,
        numero: d.numero.clone(),
        date: date(&d.date),
        filigrane: None,
        repere: None,
        references,
        emetteur: emetteur_imprime(langue, &e, None),
        destinataire: Destinataire {
            nom: d.fournisseur_nom.clone(),
            lignes: adresse,
            attention: d.contact.as_ref().map(|c| tr!(langue; "À l'attention de {contact}", contact = c)),
            intitule: Some(intitule_fournisseur(langue)),
        },
        chantier: d.adresse_livraison.as_deref().map(lignes),
        libelle_lieu: tr!(langue; "Adresse de livraison"),
        objet: d.objet.clone().filter(|o| !o.trim().is_empty()),
        introduction: lignes_option(d.introduction.as_deref()),
        pied: lignes_option(d.notes.as_deref()),
        colonnes,
        lignes: lignes_doc,
        totaux,
        mentions: MentionsImprimees::default(),
        signature: None,
        reglement,
        paiement: None,
        cgv: None,
        ligne_legale: ligne_legale(langue, &e),
        style: crate::impression::modeles::StyleImprime::default(),
        langue: langue_typst(langue),
        libelles: libelles(langue),
    })
}

/// Rend le PDF du document, tel qu'il est maintenant, dans son modèle d'impression (celui du
/// document, de son fournisseur, du type de document, ou « Standard »).
pub fn pdf(conn: &Connection, id: i64) -> Resultat<PdfAchat> {
    let d = repo::lire(conn, id)?;
    let modele = modeles::pour_document(conn, modeles::Cible::Achat, id)?;
    let habillage = modeles::habillage(conn, &modele.reglages, None, d.langue)?;
    pdf_habille(conn, &d, &habillage)
}

/// Rend le PDF du document avec un habillage donné (aperçu d'un modèle en cours d'édition).
pub fn pdf_habille(conn: &Connection, d: &DocumentAchat, habillage: &modeles::Habillage) -> Resultat<PdfAchat> {
    let mut donnees = donnees(conn, d)?;
    modeles::appliquer_colonnes(&mut donnees.colonnes, &habillage.reglages, d.type_document.as_str());
    donnees.style = habillage.style.clone();
    let json = serde_json::to_value(&donnees).map_err(|e| AppError::base(e.to_string()))?;
    let ident = format!("anvaya/{}/{}", d.type_document.as_str(), d.id);
    let (octets, avertissements) = crate::reglements::impression::rendre(conn, "document", json, &ident, &d.modifie_le, d.langue)?;
    Ok(PdfAchat { nom: nom_fichier(d), octets, avertissements })
}

#[cfg(test)]
mod tests {
    //! Preuve de la langue du document (docs/i18n.md) : une demande de prix et une commande
    //! fournisseur en pseudo-langue. Chaque texte du PDF et de l'e-mail préparé sort encadré de
    //! `⟦…⟧` ; hors des crochets ne restent que les données du test.

    use rusqlite::Connection;
    use typst::layout::{Frame, FrameItem, Point};
    use typst_layout::PagedDocument;

    use super::super::model::{DocumentAchat, SaisieAchat, SaisieLigneAchat};
    use super::super::{envoi, repo, LieuLivraison, TypeAchat};
    use super::*;
    use crate::db::ouvrir_en_memoire;
    use crate::fournisseurs::model::SaisieFournisseur;
    use crate::tiers::adresses::Adresse;
    use crate::tiers::contacts::Contact;
    use crate::tiers::Civilite;
    use crate::ventes::repo::aujourd_hui;
    use crate::ventes::tests::{societe_complete, taux};

    fn parcourir(frame: &Frame, origine: Point, sortie: &mut Vec<String>) {
        for (position, item) in frame.items() {
            let p = origine + *position;
            match item {
                FrameItem::Group(g) => parcourir(&g.frame, p + Point::new(g.transform.tx, g.transform.ty), sortie),
                FrameItem::Text(t) => sortie.push(t.text.to_string()),
                _ => {}
            }
        }
    }

    /// Tout le texte du PDF, espaces normalisés.
    fn texte(doc: &PagedDocument) -> String {
        let mut morceaux = Vec::new();
        for page in doc.pages() {
            parcourir(&page.frame, Point::zero(), &mut morceaux);
        }
        morceaux.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Le texte hors des `⟦…⟧` de la pseudo-langue.
    fn hors_crochets(texte: &str) -> String {
        let mut sortie = String::new();
        let mut profondeur = 0;
        for c in texte.chars() {
            match c {
                '⟦' => profondeur += 1,
                '⟧' => profondeur = (profondeur - 1).max(0),
                _ if profondeur == 0 => sortie.push(c),
                _ => {}
            }
        }
        sortie
    }

    /// Vérifie que chaque libellé attendu est traduit et qu'aucun libellé français fixe ne reste
    /// hors des crochets.
    fn verifier(texte: &str, traduits: &[&str], interdits: &[&str]) {
        for t in traduits {
            assert!(texte.contains(&format!("⟦{t}")), "« ⟦{t}… » absent de :\n{texte}");
        }
        let reste = hors_crochets(texte);
        for f in interdits {
            assert!(!reste.contains(f), "« {f} » hors des crochets dans :\n{reste}\n\n(texte complet :\n{texte})");
        }
    }

    fn base() -> (Connection, i64, i64) {
        let mut conn = ouvrir_en_memoire();
        societe_complete(&conn);
        let t20 = taux(&conn, 2000);
        let fournisseur = crate::fournisseurs::repo::creer(
            &mut conn,
            SaisieFournisseur {
                raison_sociale: Some("Scierie Jurassienne".into()),
                email: Some("commandes@exemple.fr".into()),
                adresse: Some(Adresse { ligne1: Some("Zone artisanale".into()), code_postal: Some("39300".into()), ville: Some("Champagnole".into()), ..Default::default() }),
                contacts: vec![Contact {
                    civilite: Some(Civilite::Madame),
                    nom: Some("Roux".into()),
                    prenom: Some("Anne".into()),
                    email: Some("anne.roux@exemple.fr".into()),
                    principal: true,
                    ..Default::default()
                }],
                notre_numero_client: Some("CL-4521".into()),
                ..Default::default()
            },
        )
        .unwrap()
        .id;
        (conn, fournisseur, t20)
    }

    /// Un document créé en français, puis passé en pseudo-langue (refusée à l'enregistrement).
    fn en_pseudo(conn: &mut Connection, s: SaisieAchat) -> DocumentAchat {
        let mut d = repo::creer(conn, s).unwrap();
        d.langue = Langue::Pseudo;
        d
    }

    fn texte_pdf(conn: &Connection, d: &DocumentAchat) -> String {
        let modele = modeles::pour_document(conn, modeles::Cible::Achat, d.id).unwrap();
        let habillage = modeles::habillage(conn, &modele.reglages, None, d.langue).unwrap();
        let mut donnees = donnees(conn, d).unwrap();
        modeles::appliquer_colonnes(&mut donnees.colonnes, &habillage.reglages, d.type_document.as_str());
        donnees.style = habillage.style.clone();
        let json = serde_json::to_vec(&donnees).unwrap();
        let principal = "#import \"/modeles/document.typ\": document\n#document(json(\"/donnees.json\"))\n";
        let r = crate::impression::rendu::rendre(principal, vec![("/donnees.json", json)], "anvaya/test", "2026-12-18").unwrap();
        // Les polices n'ont pas `⟦` ni `⟧` : l'impression les remplace par « ? » (les données du
        // test n'en ont pas). On les remet, un « ? » sur deux ouvrant.
        let mut ouvert = false;
        texte(&r.document)
            .chars()
            .map(|c| match c {
                '?' => {
                    ouvert = !ouvert;
                    if ouvert { '⟦' } else { '⟧' }
                }
                c => c,
            })
            .collect()
    }

    /// Libellés français fixes des documents d'achat (titres, références, totaux, colonnes, pied).
    const FRANCAIS: &[&str] = &[
        "DEMANDE",
        "COMMANDE",
        "Demande de prix",
        "Commande fournisseur",
        "Notre n°",
        "Votre référence",
        "Livraison souhaitée",
        "Adresse de livraison",
        "attention",
        "Désignation",
        "Qté",
        "Unité",
        "PU HT",
        "Total",
        "TTC",
        "Sous-total",
        "Conditions de paiement",
        "Page",
        "Date :",
        "N°",
        " sur ",
        "au capital",
        "Tél.",
    ];

    #[test]
    fn demande_de_prix_en_pseudo_langue() {
        let (mut conn, fournisseur, t20) = base();
        let s = SaisieAchat {
            type_document: TypeAchat::DemandePrix,
            fournisseur_id: Some(fournisseur),
            date: aujourd_hui(),
            reference_fournisseur: Some("Offre 88".into()),
            date_livraison: Some("2026-12-31".into()),
            lignes: vec![SaisieLigneAchat::libre("Parquet chêne 14 mm", 20_000, 0, t20)],
            ..Default::default()
        };
        let d = en_pseudo(&mut conn, s);
        let t = texte_pdf(&conn, &d);
        verifier(&t, &["DEMANDE DE PRIX", "Notre n° client", "Votre référence", "Livraison souhaitée le", "À l'attention de", "Adresse de livraison", "Désignation"], FRANCAIS);
        assert!(t.contains("31/12/2026") && t.contains("Parquet chêne 14 mm") && t.contains("Anne Roux"), "{t}");
        assert!(nom_fichier(&d).starts_with("⟦Demande de prix"), "{}", nom_fichier(&d));
    }

    #[test]
    fn commande_fournisseur_en_pseudo_langue_pdf_et_email() {
        crate::email::coffre::pour_les_tests();
        let (mut conn, fournisseur, t20) = base();
        let contact: i64 = conn.query_row("SELECT id FROM contacts WHERE fournisseur_id = ?1", [fournisseur], |r| r.get(0)).unwrap();
        let s = SaisieAchat {
            type_document: TypeAchat::CommandeFournisseur,
            fournisseur_id: Some(fournisseur),
            contact_id: Some(contact),
            date: aujourd_hui(),
            reference_fournisseur: Some("Offre 88".into()),
            date_livraison: Some("2026-12-31".into()),
            lieu_livraison: LieuLivraison::Autre,
            adresse_livraison: Some("Chantier Dupont\n12 rue des Lilas\n69007 Lyon".into()),
            lignes: vec![
                SaisieLigneAchat { code: Some("QB-VIS550".into()), remise: 1000, ..SaisieLigneAchat::libre("Vis inox 5×50", 4_000, 125_000, t20) },
                SaisieLigneAchat { type_ligne: TypeLigne::SousTotal, ..Default::default() },
            ],
            ..Default::default()
        };
        let mut d = en_pseudo(&mut conn, s);
        d.condition_paiement = Some("30 jours fin de mois".into());

        // PDF : titre, références, colonnes, totaux, sous-total, conditions, pied de page.
        let t = texte_pdf(&conn, &d);
        verifier(
            &t,
            &["COMMANDE FOURNISSEUR", "Notre n° client", "Votre référence", "Adresse de livraison", "Sous-total", "Total HT", "TVA ", "Total TTC", "Conditions de paiement", "Désignation", "Qté", "PU HT", "Page"],
            FRANCAIS,
        );
        // Formats de la langue du document (la pseudo-langue écrit comme le français).
        assert!(t.contains("12,50") && t.contains("10 %") && t.contains("30 jours fin de mois") && t.contains("Chantier Dupont"), "{t}");

        // E-mail avec le modèle en base : le modèle (sans traduction, son français encadré en
        // pseudo-langue) et ses variables dans la langue du document.
        let chemin = std::path::Path::new("C:/test/achats.db");
        let numero = d.numero.clone().unwrap();
        conn.execute(
            "UPDATE modeles_email SET objet = '{type_document} {numero}', corps = '{formule}\n{date} {total_ttc}' WHERE type_document = 'commande_fournisseur'",
            [],
        )
        .unwrap();
        let prep = envoi::preparer_document(&conn, chemin, &d, None).unwrap();
        assert!(prep.objet.starts_with("⟦⟦commande fournisseur") && prep.objet.contains(&format!(" {numero}·")) && prep.objet.ends_with('⟧'), "{}", prep.objet);
        assert!(prep.corps.starts_with("⟦⟦Bonjour Madame Roux,"), "{}", prep.corps);
        assert!(prep.corps.contains("31/12/2026") || prep.corps.contains(&format::date(Langue::Pseudo, &d.date)), "{}", prep.corps);
        assert!(prep.piece_jointe.contains("Commande fournisseur") && prep.piece_jointe.contains(&numero), "{}", prep.piece_jointe);

        // Sans modèle : objet et corps par défaut dans la langue du document.
        conn.execute("DELETE FROM modeles_email WHERE type_document = 'commande_fournisseur'", []).unwrap();
        let prep = envoi::preparer_document(&conn, chemin, &d, None).unwrap();
        verifier(&prep.objet, &["Commande fournisseur"], &["Commande"]);
        assert!(prep.corps.starts_with("⟦Bonjour Madame Roux,"), "{}", prep.corps);
        verifier(&prep.corps, &["Bonjour Madame"], &["Bonjour", "Madame", "Monsieur"]);
        assert_eq!(nom_fichier(&d), format!("{} {numero} - Scierie Jurassienne.pdf", crate::i18n::pseudo("Commande fournisseur")));
    }

    #[test]
    fn libelle_du_virement_dans_la_langue_du_fournisseur() {
        assert_eq!(super::super::sepa::libelle_virement(Langue::Fr, &[]), "Facture ");
        assert!(super::super::sepa::libelle_virement(Langue::Pseudo, &[]).starts_with("⟦Facture "));
    }
}
