use rusqlite::Connection;
use typst::layout::{Frame, FrameItem, Point};
use typst_layout::PagedDocument;

use en16931_formats::zugferd;

use super::fichiers::{self, Origine};
use crate::clients::model::{SaisieClient, TypeClient};
use crate::tiers::adresses::Adresse;
use super::rendu::rendre;
use super::{emetteur, monde, pdf_du_document, rendre_document};
use crate::db::ouvrir_en_memoire;
use crate::ventes::model::{DemandeFacture, DocumentDetail, SaisieLigne};
use crate::ventes::tests::{
    commande_de_menuiseries, demande, devis, devis_tilleuls, emettre, etat, facture, particulier, societe_complete, taux,
};
use crate::ventes::{facturation, repo, transferts, Action, NatureFacture, TypeDocument};

/// Textes posés sur une page, avec leur position (mm depuis le coin haut gauche).
fn parcourir(frame: &Frame, origine: Point, sortie: &mut Vec<(f64, f64, String)>) {
    for (position, item) in frame.items() {
        let p = origine + *position;
        match item {
            FrameItem::Group(g) => parcourir(&g.frame, p + Point::new(g.transform.tx, g.transform.ty), sortie),
            FrameItem::Text(t) => sortie.push((p.x.to_mm(), p.y.to_mm(), t.text.to_string())),
            _ => {}
        }
    }
}

pub(super) fn textes_page(doc: &PagedDocument, page: usize) -> Vec<(f64, f64, String)> {
    let mut sortie = Vec::new();
    parcourir(&doc.pages()[page].frame, Point::zero(), &mut sortie);
    sortie
}

/// Tout le texte du document, espaces normalisés.
pub(super) fn texte(doc: &PagedDocument) -> String {
    let morceaux: Vec<String> = (0..doc.pages().len()).flat_map(|i| textes_page(doc, i)).map(|(_, _, t)| t).collect();
    morceaux.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn rendu(conn: &Connection, d: &DocumentDetail) -> super::rendu::Rendu {
    let e = emetteur::du_document(conn, d.id).unwrap();
    rendre_document(conn, d, &e).unwrap()
}

fn contient(t: &str, attendus: &[&str]) {
    for a in attendus {
        assert!(t.contains(a), "« {a} » absent de :\n{t}");
    }
}

#[test]
fn polices_couvrent_le_francais() {
    let polices = monde::polices();
    assert_eq!(polices.len(), 4);
    // Apostrophe typographique (U+2019) et tiret cadratin (U+2014) écrits en échappement.
    for c in ['\u{202f}', '\u{a0}', '€', '\u{2019}', '«', '»', 'œ', 'É', '²', '³', '…', '×', '\u{2014}', '↳'] {
        assert!(polices.iter().all(|p| p.info().coverage.contains(c as u32)), "caractère {c:?} absent");
    }
}

#[test]
fn devis_pdf_a3b_reproductible_et_fenetre_d_enveloppe() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let t10 = taux(&conn, 1000);
    let client = particulier(&mut conn, "Dupont", Some(t10));
    let d = repo::creer(
        &mut conn,
        devis(client, vec![SaisieLigne::libre("Escalier en chêne massif", 1_000, 32_000_000, t10), SaisieLigne::libre("Pose", 8_000, 550_000, t10)]),
    )
    .unwrap();

    // Devis en cours : filigrane « PROJET », cadre « Bon pour accord ».
    let r = rendu(&conn, &d);
    assert!(r.pdf.starts_with(b"%PDF-"));
    let brut = String::from_utf8_lossy(&r.pdf).into_owned();
    assert!(brut.contains("<pdfaid:part>3</pdfaid:part>") && brut.contains("<pdfaid:conformance>B</pdfaid:conformance>"), "PDF/A-3b");
    let t = texte(&r.document);
    contient(&t, &["DEVIS", "PROJET", "Dupont", "Escalier en chêne massif", "Bon pour accord", "Atelier du Chêne", "SIRET 73282932000074"]);
    contient(&t, &["3 640,00 €", "Page 1 / 1"]);
    // Mêmes données, mêmes octets.
    assert_eq!(rendu(&conn, &d).pdf, r.pdf);

    // Le nom du client tombe dans la fenêtre d'une enveloppe (110 mm du bord, 45 mm du haut).
    let (x, y, _) = textes_page(&r.document, 0).into_iter().find(|(_, _, t)| t.contains("Jean Dupont") || t.contains("Dupont Jean")).expect("nom du client");
    assert!((110.0..125.0).contains(&x) && (45.0..60.0).contains(&y), "adresse en ({x:.1} ; {y:.1}) mm");

    // Finalisé : plus de filigrane, version archivée.
    let d = etat(&mut conn, d.id, Action::Finaliser).unwrap();
    assert!(!texte(&rendu(&conn, &d).document).contains("PROJET"));
    let versions = fichiers::lister(&conn, d.id).unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].origine, "finalisation");
}

#[test]
fn bon_de_livraison_sans_prix_et_facture_emise_figee() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let c = commande_de_menuiseries(&mut conn);
    let t = texte(&rendu(&conn, &c).document);
    contient(&t, &["ACCUSÉ DE RÉCEPTION DE COMMANDE", "Club de voile du Lac", "Menuiseries", "Plinthe"]);

    let b = transferts::transformer(&mut conn, c.id, TypeDocument::BonLivraison).unwrap();
    let b = etat(&mut conn, b.id, Action::Valider).unwrap();
    let t = texte(&rendu(&conn, &b).document);
    contient(&t, &["BON DE LIVRAISON", "Commandé", "Livré", "Reste", "Reçu par le client"]);
    assert!(!t.contains('€'), "pas de prix sur un bon de livraison : {t}");

    // Facture des livraisons : brouillon filigrané, puis émise avec son PDF archivé.
    let f = transferts::facturer_livraisons(&mut conn, &[b.id]).unwrap();
    let t = texte(&rendu(&conn, &f).document);
    contient(&t, &["FACTURE", "BROUILLON", "Numéro attribué à l'émission"]);
    let f = emettre(&mut conn, f.id).unwrap();
    // Le contenu émis : numéro, mentions légales, sans filigrane (rendu des mêmes données figées).
    let t = texte(&rendu(&conn, &f).document);
    contient(&t, &[f.numero.as_deref().unwrap(), "Atelier du Chêne", "pénalités", "40 €", "Échéance"]);
    assert!(!t.contains("BROUILLON"));
    let archive = fichiers::fige(&conn, f.id).unwrap().expect("PDF d'émission");
    assert_eq!(archive.0.origine, "emission");
    let pdf = pdf_du_document(&conn, f.id).unwrap();
    assert!(pdf.fige);
    assert_eq!(fichiers::empreinte(&pdf.octets), archive.0.sha256, "l'original est servi");
    // L'entreprise change ensuite : la facture émise reste identique.
    conn.execute("UPDATE societe SET raison_sociale = 'Autre nom'", []).unwrap();
    assert_eq!(fichiers::empreinte(&pdf_du_document(&conn, f.id).unwrap().octets), archive.0.sha256);
    assert!(fichiers::stocker(&conn, f.id, Origine::Export, "x.pdf", b"%PDF-autre", false).is_err(), "plus aucun fichier après l'émission");
}

#[test]
fn repere_du_journal_scelle_et_filigrane_factice() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    crate::conformite::scellement::a_l_ouverture(&mut conn).unwrap();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Martin", None);
    let f = repo::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Table", 1_000, 2_000_000, t20)])).unwrap();
    // Brouillon : ni repère ni « FACTICE ».
    let t = texte(&rendu(&conn, &f).document);
    assert!(!t.contains("Journal scellé") && !t.contains("FACTICE"), "{t}");
    // Émise : le repère est l'empreinte du dernier enregistrement avant l'émission, le même si
    // le PDF est rendu de nouveau après le scellement de la facture.
    let tete: String = conn.query_row("SELECT empreinte FROM journal_scelle ORDER BY numero DESC LIMIT 1", [], |r| r.get(0)).unwrap();
    let f = emettre(&mut conn, f.id).unwrap();
    let precedente: String = conn
        .query_row("SELECT precedente FROM journal_scelle WHERE type = 'facture' AND entite_id = ?1", [f.id], |r| r.get(0))
        .unwrap();
    assert_eq!(precedente, tete);
    let t = texte(&rendu(&conn, &f).document);
    contient(&t, &[&format!("Journal scellé {}", &tete[..12])]);
    assert!(!t.contains("FACTICE"), "une vraie société n'a pas de filigrane « FACTICE »");

    // Société d'essai : « FACTICE » sur la facture émise ; un brouillon garde « BROUILLON ».
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    conn.execute("UPDATE societe SET essai = 1 WHERE id = 1", []).unwrap();
    crate::conformite::scellement::a_l_ouverture(&mut conn).unwrap();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Martin", None);
    let f = repo::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Table", 1_000, 2_000_000, t20)])).unwrap();
    let t = texte(&rendu(&conn, &f).document);
    assert!(t.contains("BROUILLON") && !t.contains("FACTICE"), "{t}");
    let f = emettre(&mut conn, f.id).unwrap();
    contient(&texte(&rendu(&conn, &f).document), &["FACTICE", "Journal scellé"]);
}

#[test]
fn echec_du_pdf_annule_l_emission_sans_trou() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Martin", None);
    let f = repo::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Table", 1_000, 2_000_000, t20)])).unwrap();
    // L'archivage du PDF échoue : l'émission est annulée, sans consommer de numéro.
    conn.execute_batch(
        "CREATE TRIGGER test_refus BEFORE INSERT ON documents_fichiers BEGIN SELECT RAISE(ABORT, 'refus de test'); END;",
    )
    .unwrap();
    assert!(emettre(&mut conn, f.id).is_err());
    assert_eq!(repo::lire(&conn, f.id).unwrap().numero, None, "aucun numéro consommé");
    conn.execute_batch("DROP TRIGGER test_refus;").unwrap();
    let f = emettre(&mut conn, f.id).unwrap();
    assert!(f.numero.as_deref().is_some_and(|n| n.ends_with("00001")), "{:?}", f.numero);
}

#[test]
fn situation_reimprimee_a_l_identique() {
    let mut conn = ouvrir_en_memoire();
    let d = devis_tilleuls(&mut conn);
    let s1 = transferts::facturer(&mut conn, d.id, DemandeFacture { avancement: Some(5000), ..demande(NatureFacture::Situation) }).unwrap();
    let s1 = emettre(&mut conn, s1.id).unwrap();
    let s2 = transferts::facturer(&mut conn, d.id, DemandeFacture { avancement: Some(8000), ..demande(NatureFacture::Situation) }).unwrap();
    let s2 = emettre(&mut conn, s2.id).unwrap();

    // Après la situation n° 2, la n° 1 garde ses colonnes : déjà facturé 0, cumul 50 %.
    let s1 = repo::lire(&conn, s1.id).unwrap();
    let agencement = s1.lignes.iter().find(|l| l.designation == "Agencement").unwrap();
    let c1 = facturation::situation_de_ligne(agencement).unwrap();
    assert_eq!((c1.marche, c1.cumul, c1.deja, c1.montant), (80_000, 40_000, 0, 40_000));
    let suivi = s1.facturation.iter().find(|s| s.ligne_id == agencement.id).unwrap();
    assert_eq!((suivi.reference, suivi.montant_deja), (80_000, 0));
    let s2 = repo::lire(&conn, s2.id).unwrap();
    let c2 = facturation::situation_de_ligne(s2.lignes.iter().find(|l| l.designation == "Agencement").unwrap()).unwrap();
    assert_eq!((c2.cumul, c2.deja, c2.montant), (64_000, 40_000, 24_000));

    let t = texte(&rendu(&conn, &s2).document);
    contient(&t, &["SITUATION DE TRAVAUX N° 2", "Marché HT", "Déjà facturé", "800,00 €", "640,00 €", "400,00 €", "Retenue de garantie (5 %)"]);
}

#[test]
fn lettre_rendue() {
    let donnees = serde_json::json!({
        "rappel": "Lettre", "filigrane": null, "ligneLegale": "Atelier du Chêne · SIRET 73282932000074",
        "emetteur": { "nom": "Atelier du Chêne", "lignes": ["1 rue du Bois", "69001 Lyon"], "logo": null },
        "destinataire": { "nom": "M. Jean Dupont", "lignes": ["12 rue des Lilas", "69007 Lyon"] },
        "lieuDate": "Lyon, le 11/12/2026", "objet": "Rappel d'échéance",
        "corps": ["Madame, Monsieur,", "Sauf erreur de notre part…"], "signature": ["La direction"],
    });
    let r = rendre(
        "#import \"/modeles/lettre.typ\": lettre\n#lettre(json(\"/donnees.json\"))\n",
        vec![("/donnees.json", serde_json::to_vec(&donnees).unwrap())],
        "test/lettre",
        "2026-12-11",
    )
    .unwrap();
    contient(&texte(&r.document), &["Rappel d'échéance", "Sauf erreur de notre part", "M. Jean Dupont"]);
}

// --- Facture électronique (Factur-X EN 16931) --------------------------------------------------

fn client_pro(conn: &mut Connection, nom: &str, tva: Option<&str>, pays: Option<&str>, categorie: Option<&str>) -> i64 {
    let categorie_comptable_id: Option<i64> =
        categorie.map(|n| conn.query_row("SELECT id FROM categories_comptables WHERE nom LIKE ?1", [format!("{n}%")], |r| r.get(0)).unwrap());
    crate::clients::repo::creer(
        conn,
        SaisieClient {
            type_client: TypeClient::Entreprise,
            raison_sociale: Some(nom.into()),
            // Une entreprise française a un SIREN (obligatoire en facture électronique).
            siret: pays.is_none().then(|| if tva.is_some() { "44306184100047".into() } else { crate::ventes::tests::siret_de_test(nom) }),
            tva_intracom: tva.map(Into::into),
            adresse: Some(Adresse {
                ligne1: Some("1 rue du Commerce".into()),
                code_postal: Some(if pays.is_none() { "69002".into() } else { "1000".into() }),
                ville: Some("Lyon".into()),
                pays: pays.map(Into::into),
                ..Default::default()
            }),
            categorie_comptable_id,
            ..Default::default()
        },
    )
    .unwrap()
    .id
}

/// Taux imposé par la catégorie comptable du client (sinon `defaut`).
fn taux_du_client(conn: &Connection, client: i64, defaut: i64) -> i64 {
    conn.query_row(
        "SELECT c.taux_tva_vente_id FROM clients cl JOIN categories_comptables c ON c.id = cl.categorie_comptable_id WHERE cl.id = ?1",
        [client],
        |r| r.get::<_, Option<i64>>(0),
    )
    .ok()
    .flatten()
    .unwrap_or(defaut)
}

/// Émet une facture et renvoie le XML Factur-X lu dans son PDF.
fn emise_et_xml(conn: &mut Connection, saisie: crate::ventes::model::SaisieDocument) -> (DocumentDetail, String) {
    let f = repo::creer(conn, saisie).unwrap();
    let f = emettre(conn, f.id).unwrap();
    xml_de(conn, f)
}

fn xml_de(conn: &Connection, f: DocumentDetail) -> (DocumentDetail, String) {
    let (fichier, pdf) = fichiers::fige(conn, f.id).unwrap().expect("PDF d'émission");
    assert!(fichier.facturx, "Factur-X");
    let x = zugferd::extract(&pdf, &zugferd::Limits::default()).unwrap();
    assert_eq!(x.filename, "factur-x.xml");
    assert_eq!(x.relationship.as_deref(), Some("Alternative"));
    assert!(x.divergence.is_empty(), "{:?}", x.divergence);
    (f, String::from_utf8(x.xml).unwrap())
}

#[test]
fn facturx_des_factures_et_avoirs() {
    let mut conn = ouvrir_en_memoire();
    let d = devis_tilleuls(&mut conn);
    // Acompte : 386 ; situation : 380 ; solde avec acompte déduit en ligne négative : S4/B4, BG-3.
    let a = transferts::facturer(&mut conn, d.id, DemandeFacture { acompte_pourcent: Some(3000), ..demande(NatureFacture::Acompte) }).unwrap();
    let (a, xml) = { let e = emettre(&mut conn, a.id).unwrap(); xml_de(&conn, e) };
    contient(&xml, &["<ram:TypeCode>386</ram:TypeCode>", "<ram:GrandTotalAmount>390.60</ram:GrandTotalAmount>", "urn:cen.eu:en16931:2017"]);
    let s1 = transferts::facturer(&mut conn, d.id, DemandeFacture { avancement: Some(5000), ..demande(NatureFacture::Situation) }).unwrap();
    let (_, xml) = { let e = emettre(&mut conn, s1.id).unwrap(); xml_de(&conn, e) };
    contient(&xml, &["<ram:TypeCode>380</ram:TypeCode>", "Avancement cumulé 50 %", "<ram:DuePayableAmount>651.00</ram:DuePayableAmount>"]);
    let solde = transferts::facturer(&mut conn, d.id, demande(NatureFacture::Solde)).unwrap();
    let (_, xml) = { let e = emettre(&mut conn, solde.id).unwrap(); xml_de(&conn, e) };
    contient(&xml, &[
        "4</ram:ID>",
        "<ram:BilledQuantity unitCode=\"C62\">-1</ram:BilledQuantity>",
        &format!("<ram:IssuerAssignedID>{}</ram:IssuerAssignedID>", a.numero.as_deref().unwrap()),
        "<ram:GrandTotalAmount>260.40</ram:GrandTotalAmount>",
        "Retenue de garantie",
    ]);
    // Avoir d'annulation : 381, facture d'origine.
    let av = transferts::crediter(&mut conn, a.id, crate::ventes::NatureAvoir::Annulation).unwrap();
    let (_, xml) = { let e = emettre(&mut conn, av.id).unwrap(); xml_de(&conn, e) };
    contient(&xml, &["<ram:TypeCode>381</ram:TypeCode>", &format!("<ram:IssuerAssignedID>{}</ram:IssuerAssignedID>", a.numero.as_deref().unwrap())]);
}

#[test]
fn facturx_autoliquidation_intracommunautaire_export_et_remise() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let t20 = taux(&conn, 2000);
    let ligne = |taux: i64| vec![SaisieLigne { unite: Some("h".into()), ..SaisieLigne::libre("Pose de menuiseries", 10_000, 550_000, taux) }];
    let cas = [
        (client_pro(&mut conn, "Bâtisseurs du Rhône", Some("FR64443061841"), None, Some("Sous-traitance BTP")), "AE", "VATEX-FR-AE"),
        (client_pro(&mut conn, "Menuiserie de Bruxelles", Some("BE0123456749"), Some("Belgique"), Some("Union européenne")), "K", "VATEX-EU-IC"),
        (client_pro(&mut conn, "Chalets de Genève", None, Some("Suisse"), Some("Export hors UE")), "G", "VATEX-EU-G"),
    ];
    for (client, categorie, motif) in cas {
        let taux = taux_du_client(&conn, client, t20);
        let (_, xml) = emise_et_xml(&mut conn, facture(client, ligne(taux)));
        contient(&xml, &[&format!("<ram:CategoryCode>{categorie}</ram:CategoryCode>"), motif, "unitCode=\"HUR\"", "<ram:TaxTotalAmount currencyID=\"EUR\">0.00</ram:TaxTotalAmount>"]);
    }
    // Remise globale de 10 % : remise de document, total HT réduit.
    let client = particulier(&mut conn, "Durand", None);
    let (_, xml) = emise_et_xml(
        &mut conn,
        crate::ventes::model::SaisieDocument { remise_globale: crate::commun::calcul::RemiseGlobale::Pourcentage(1000), ..facture(client, ligne(t20)) },
    );
    contient(&xml, &["<ram:AllowanceTotalAmount>55.00</ram:AllowanceTotalAmount>", "<ram:TaxBasisTotalAmount>495.00</ram:TaxBasisTotalAmount>"]);
}

#[test]
fn facturx_franchise_en_base() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    conn.execute("UPDATE societe SET regime_tva = 'franchise', tva_intracom = NULL", []).unwrap();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Petit", None);
    let (f, xml) = emise_et_xml(&mut conn, facture(client, vec![SaisieLigne::libre("Étagère", 1_000, 1_500_000, t20)]));
    assert_eq!(f.totaux.total_tva, 0);
    contient(&xml, &["<ram:CategoryCode>E</ram:CategoryCode>", "VATEX-FR-FRANCHISE", "293 B"]);
}

#[test]
fn facturx_refus_en_francais_sans_numero_consomme() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Martin", None);
    let f = repo::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Table", 1_000, 2_000_000, t20)])).unwrap();
    // Sans numéro de TVA de l'entreprise (régime normal) : refus, et avertissement sur le brouillon.
    conn.execute("UPDATE societe SET tva_intracom = NULL", []).unwrap();
    let e = emettre(&mut conn, f.id).unwrap_err();
    assert!(e.to_string().contains("TVA"), "{e}");
    assert!(repo::lire(&conn, f.id).unwrap().avertissements.iter().any(|a| a.contains("TVA")));
    conn.execute("UPDATE societe SET tva_intracom = 'FR44732829320'", []).unwrap();
    // Entreprise française sans SIRET : le SIREN du client est obligatoire (avertissement, puis refus).
    let sans_siret = client_pro(&mut conn, "Sous-traitant sans SIRET", None, None, Some("Sous-traitance BTP"));
    conn.execute("UPDATE clients SET siret = NULL WHERE id = ?1", [sans_siret]).unwrap();
    let impose = taux_du_client(&conn, sans_siret, t20);
    let g = repo::creer(&mut conn, facture(sans_siret, vec![SaisieLigne::libre("Pose", 1_000, 2_000_000, impose)])).unwrap();
    let brouillon = repo::lire(&conn, g.id).unwrap();
    assert!(brouillon.avertissements.iter().any(|a| a.contains("SIREN du client est obligatoire")), "{:?}", brouillon.avertissements);
    let e = emettre(&mut conn, g.id).unwrap_err();
    assert!(e.to_string().contains("SIREN du client est obligatoire"), "{e}");
    // Livraison intracommunautaire sans numéro de TVA du client : refusée par la facture électronique (BR-IC-02).
    let sans_tva = client_pro(&mut conn, "Menuisier belge sans TVA", None, Some("Belgique"), Some("Union européenne"));
    let exonere = taux_du_client(&conn, sans_tva, t20);
    let g = repo::creer(&mut conn, facture(sans_tva, vec![SaisieLigne::libre("Pose", 1_000, 2_000_000, exonere)])).unwrap();
    let brouillon = repo::lire(&conn, g.id).unwrap();
    assert!(brouillon.avertissements.iter().any(|a| a.starts_with("Facture électronique")), "{:?}", brouillon.avertissements);
    assert!(brouillon.avertissements.iter().any(|a| a.starts_with("N° de TVA du client non renseigné")), "{:?}", brouillon.avertissements);
    assert!(!brouillon.avertissements.iter().any(|a| a.starts_with("SIRET du client")), "client belge : pas de SIRET attendu");
    let e = emettre(&mut conn, g.id).unwrap_err();
    assert!(e.to_string().contains("Facture électronique incomplète"), "{e}");
    // Pays inconnu (adresse saisie avant les codes, qu'une fiche n'accepte plus) : refus explicite.
    let loin = client_pro(&mut conn, "Client lointain", None, Some("Belgique"), None);
    conn.execute("UPDATE adresses SET pays = 'Atlantide' WHERE client_id = ?1", [loin]).unwrap();
    conn.execute("UPDATE clients SET pays = 'Atlantide' WHERE id = ?1", [loin]).unwrap();
    let h = repo::creer(&mut conn, facture(loin, vec![SaisieLigne::libre("Table", 1_000, 2_000_000, t20)])).unwrap();
    let e = emettre(&mut conn, h.id).unwrap_err();
    assert!(e.to_string().contains("Pays non reconnu"), "{e}");
    // Aucun numéro consommé par les refus.
    let f = emettre(&mut conn, f.id).unwrap();
    assert!(f.numero.as_deref().is_some_and(|n| n.ends_with("00001")), "{:?}", f.numero);
}

/// Client établi hors de France (docs/tiers.md) : ni SIRET ni avertissement SIRET, circuit
/// international même sans adresse, son numéro d'identification et son numéro de TVA en mentions,
/// BT-47 sans schéma, pays et identifiant dans la pièce scellée.
#[test]
fn client_etranger_identifie_par_le_numero_de_son_pays() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let ue: i64 = conn.query_row("SELECT id FROM categories_comptables WHERE nom LIKE 'Union européenne%'", [], |r| r.get(0)).unwrap();
    let srl = |conn: &mut Connection, adresse: Option<Adresse>| {
        crate::clients::repo::creer(
            conn,
            SaisieClient {
                type_client: TypeClient::Entreprise,
                pays: Some("Roumanie".into()),
                raison_sociale: Some("Exemple Tehnic SRL".into()),
                forme_juridique: Some("SRL".into()),
                identifiant_entreprise: Some("J40/1234/2020".into()),
                tva_intracom: Some("RO12345678".into()),
                adresse,
                categorie_comptable_id: Some(ue),
                ..Default::default()
            },
        )
        .unwrap()
        .id
    };
    // Sans adresse : le pays d'établissement figé décide du circuit.
    let sans_adresse = srl(&mut conn, None);
    let t = taux_du_client(&conn, sans_adresse, taux(&conn, 2000));
    let brouillon = repo::creer(&mut conn, facture(sans_adresse, vec![SaisieLigne::libre("Escalier", 1_000, 1_000_000, t)])).unwrap();
    assert_eq!(brouillon.client_pays.as_deref(), Some("RO"));
    assert_eq!(crate::pdp::circuit::circuit_document(&conn, brouillon.id).unwrap(), crate::pdp::circuit::Circuit::International);

    let client = srl(
        &mut conn,
        Some(Adresse { ligne1: Some("Strada Exemplu 1".into()), code_postal: Some("010011".into()), ville: Some("București".into()), ..Default::default() }),
    );
    let f = repo::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Escalier", 1_000, 1_000_000, t)])).unwrap();
    let avertissements = repo::lire(&conn, f.id).unwrap().avertissements;
    assert!(!avertissements.iter().any(|a| a.contains("SIRET")), "{avertissements:?}");
    let (f, xml) = emise_et_xml(&mut conn, facture(client, vec![SaisieLigne::libre("Escalier", 1_000, 1_000_000, t)]));
    assert!(f.adresse_facturation.as_deref().is_some_and(|a| a.ends_with("Roumanie")), "{:?}", f.adresse_facturation);
    let texte = |code: &str| f.mentions.iter().find(|m| m.code == code).map(|m| m.texte.clone());
    assert_eq!(texte("identifiant_client").as_deref(), Some("N° d'identification du client : J40/1234/2020."));
    assert_eq!(texte("tva_client").as_deref(), Some("N° de TVA du client : RO12345678."));
    assert!(texte("siren_client").is_none());
    contient(&xml, &["<ram:ID>J40/1234/2020</ram:ID>", "<ram:ID schemeID=\"VA\">RO12345678</ram:ID>", "<ram:CountryID>RO</ram:CountryID>"]);
    assert!(!xml.contains("schemeID=\"0002\">J40"), "pas de schéma SIREN pour un acheteur étranger");

    // L'identifiant est scellé avec la pièce : réécrit en SQL, protections retirées, il est révélé.
    let avant = crate::conformite::contenus::vente(&conn, f.id).unwrap().unwrap().1["piece"].clone();
    conn.execute_batch("DROP TRIGGER documents_vente_emis_maj").unwrap();
    conn.execute("UPDATE documents_vente SET client_identifiant = 'J40/9999/2020' WHERE id = ?1", [f.id]).unwrap();
    assert_ne!(crate::conformite::contenus::vente(&conn, f.id).unwrap().unwrap().1["piece"], avant);
    conn.execute("UPDATE documents_vente SET client_identifiant = 'J40/1234/2020', client_pays = 'BG' WHERE id = ?1", [f.id]).unwrap();
    assert_ne!(crate::conformite::contenus::vente(&conn, f.id).unwrap().unwrap().1["piece"], avant, "le pays aussi");
}

/// Échantillons pour relecture et validation externe (veraPDF, Mustang) :
/// `ANVAYA_ECHANTILLONS_DIR=… cargo test echantillons -- --ignored`.
#[test]
#[ignore]
fn echantillons() {
    let dossier = std::path::PathBuf::from(std::env::var("ANVAYA_ECHANTILLONS_DIR").expect("ANVAYA_ECHANTILLONS_DIR"));
    std::fs::create_dir_all(&dossier).unwrap();
    // Circuit de chaque facture ou avoir (circuits.json), pour `npm run verifier:facturx:pdp` :
    // les règles françaises du flux 2 ne visent que `b2b` et `b2g`.
    let circuits = std::cell::RefCell::new(std::collections::BTreeMap::<String, crate::pdp::circuit::Circuit>::new());
    let ecrire = |conn: &Connection, nom: &str, id: i64| {
        std::fs::write(dossier.join(format!("{nom}.pdf")), pdf_du_document(conn, id).unwrap().octets).unwrap();
        if let Some(c) = repo::lire(conn, id).unwrap().circuit {
            circuits.borrow_mut().insert(format!("{nom}.pdf"), c);
        }
    };
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    conn.execute_batch(
        "UPDATE societe SET forme_juridique = 'SARL', capital = 1000000, code_ape = '16.23Z', immatriculation = 'RCS Lyon 732 829 320',
                tva_intracom = 'FR44732829320', telephone = '04 78 00 00 00', email = 'contact@atelierduchene.fr',
                assurance_nom = 'Assurances du Bâtiment', assurance_police = 'DEC-2026-123456', assurance_zone = 'France métropolitaine';
         UPDATE parametres_documents SET conditions_generales = 'Article 1 – Objet. Les présentes conditions s''appliquent à toutes nos prestations.
Article 2 – Prix. Nos prix sont établis hors taxes.
Article 3 – Paiement. Sauf accord contraire, nos factures sont payables à réception.';
         INSERT INTO banques (nom, iban, bic, par_defaut, actif) VALUES ('Crédit Agricole', 'FR7630006000011234567890189', 'AGRIFRPP', 1, 1);",
    )
    .unwrap();
    let t10 = taux(&conn, 1000);
    let client = particulier(&mut conn, "Dupont", Some(t10));
    let d = repo::creer(
        &mut conn,
        devis(
            client,
            vec![
                crate::ventes::tests::titre("Escalier"),
                SaisieLigne { description: Some("Limon à la française, marches de 40 mm".into()), ..SaisieLigne::libre("Escalier en chêne massif", 1_000, 32_000_000, t10) },
                SaisieLigne { unite: Some("h".into()), ..SaisieLigne::libre("Pose", 8_000, 550_000, t10) },
            ],
        ),
    )
    .unwrap();
    let d = etat(&mut conn, d.id, Action::Finaliser).unwrap();
    ecrire(&conn, "1-devis", d.id);
    let c = commande_de_menuiseries(&mut conn);
    ecrire(&conn, "2-commande", c.id);
    let b = transferts::transformer(&mut conn, c.id, TypeDocument::BonLivraison).unwrap();
    let b = etat(&mut conn, b.id, Action::Valider).unwrap();
    ecrire(&conn, "3-bon-livraison", b.id);
    let f = transferts::facturer_livraisons(&mut conn, &[b.id]).unwrap();
    let f = emettre(&mut conn, f.id).unwrap();
    ecrire(&conn, "4-facture", f.id);
    let t = devis_tilleuls(&mut conn);
    let a = transferts::facturer(&mut conn, t.id, DemandeFacture { acompte_pourcent: Some(3000), ..demande(NatureFacture::Acompte) }).unwrap();
    let a = emettre(&mut conn, a.id).unwrap();
    ecrire(&conn, "5-acompte", a.id);
    let s1 = transferts::facturer(&mut conn, t.id, DemandeFacture { avancement: Some(5000), ..demande(NatureFacture::Situation) }).unwrap();
    let s1 = emettre(&mut conn, s1.id).unwrap();
    ecrire(&conn, "6-situation", s1.id);
    let solde = transferts::facturer(&mut conn, t.id, demande(NatureFacture::Solde)).unwrap();
    let solde = emettre(&mut conn, solde.id).unwrap();
    ecrire(&conn, "7-solde", solde.id);
    let av = transferts::crediter(&mut conn, f.id, crate::ventes::NatureAvoir::Annulation).unwrap();
    let av = emettre(&mut conn, av.id).unwrap();
    ecrire(&conn, "8-avoir", av.id);
    // Cas de TVA particuliers : autoliquidation, livraison intracommunautaire, export, remise globale.
    let t20 = taux(&conn, 2000);
    let ligne = |taux: i64| vec![SaisieLigne { unite: Some("h".into()), ..SaisieLigne::libre("Pose de menuiseries", 10_000, 550_000, taux) }];
    for (nom, client) in [
        ("9-autoliquidation", client_pro(&mut conn, "Bâtisseurs du Rhône", Some("FR64443061841"), None, Some("Sous-traitance BTP"))),
        ("10-intracommunautaire", client_pro(&mut conn, "Menuiserie de Bruxelles", Some("BE0123456749"), Some("Belgique"), Some("Union européenne"))),
        ("11-export", client_pro(&mut conn, "Chalets de Genève", None, Some("Suisse"), Some("Export hors UE"))),
    ] {
        let taux_client = taux_du_client(&conn, client, t20);
        let x = repo::creer(&mut conn, facture(client, ligne(taux_client))).unwrap();
        let x = emettre(&mut conn, x.id).unwrap();
        ecrire(&conn, nom, x.id);
    }
    let x = repo::creer(
        &mut conn,
        crate::ventes::model::SaisieDocument { remise_globale: crate::commun::calcul::RemiseGlobale::Pourcentage(1000), ..facture(client, ligne(t20)) },
    )
    .unwrap();
    let x = emettre(&mut conn, x.id).unwrap();
    ecrire(&conn, "12-remise-globale", x.id);
    // Sous-lignes : éco-contribution et unité offerte, remise de 10 % ; avoir d'un retour.
    let (f, _) = facture_avec_sous_lignes(&mut conn, client);
    ecrire(&conn, "14-eco-remise", f.id);
    let av = avoir_d_un_retour(&mut conn, &f);
    ecrire(&conn, "15-avoir-eco", av.id);
    // Produit configuré (étape C7a) : fenêtre et pose en sous-ligne.
    let f = facture_configuree(&mut conn, client);
    ecrire(&conn, "16-ligne-configuree", f.id);
    // Devis d'une fenêtre configurée, avec son dessin (étape C7b).
    let lignes = lignes_configurees(&mut conn, client);
    let d = repo::creer(&mut conn, devis(client, lignes)).unwrap();
    ecrire(&conn, "17-devis-configure", d.id);
    // Facture électronique (étape 12A) : entreprise avec un chantier (biens et pose, mixte), son
    // avoir ; organisme public avec son code service.
    let (pro, chantier) = entreprise_avec_chantier(&mut conn, "Hôtel des Alpes");
    let mixte = vec![
        SaisieLigne::libre("Fenêtre en chêne", 2_000, 85_000_000, t20),
        SaisieLigne { unite: Some("h".into()), ..SaisieLigne::libre("Pose", 6_000, 550_000, t20) },
    ];
    let x = repo::creer(&mut conn, crate::ventes::model::SaisieDocument { adresse_chantier_id: chantier, ..facture(pro, mixte) }).unwrap();
    let x = emettre(&mut conn, x.id).unwrap();
    ecrire(&conn, "18-entreprise-chantier", x.id);
    let av = transferts::crediter(&mut conn, x.id, crate::ventes::NatureAvoir::Annulation).unwrap();
    let av = emettre(&mut conn, av.id).unwrap();
    ecrire(&conn, "19-avoir-entreprise", av.id);
    let mairie = crate::clients::repo::creer(
        &mut conn,
        SaisieClient {
            type_client: TypeClient::Collectivite,
            raison_sociale: Some("Mairie de Villeurbanne".into()),
            siret: Some(crate::ventes::tests::siret_de_test("Mairie de Villeurbanne")),
            code_service: Some("SERVICES-TECHNIQUES".into()),
            adresse: Some(Adresse { ligne1: Some("Place Lazare Goujon".into()), code_postal: Some("69100".into()), ville: Some("Villeurbanne".into()), ..Default::default() }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let x = repo::creer(&mut conn, facture(mairie, ligne(t20))).unwrap();
    let x = emettre(&mut conn, x.id).unwrap();
    ecrire(&conn, "20-collectivite", x.id);
    // Franchise en base de TVA : une autre entreprise.
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    conn.execute("UPDATE societe SET regime_tva = 'franchise', tva_intracom = NULL", []).unwrap();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Petit", None);
    let x = repo::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Étagère en chêne", 1_000, 1_500_000, t20)])).unwrap();
    let x = emettre(&mut conn, x.id).unwrap();
    ecrire(&conn, "13-franchise", x.id);
    // Franchise en base, facture à une entreprise (règle G1.47 : catégorie E sans numéro de TVA).
    let (pro, _) = entreprise_avec_chantier(&mut conn, "Hôtel des Cimes");
    let x = repo::creer(&mut conn, facture(pro, vec![SaisieLigne::libre("Étagère en chêne", 1_000, 1_500_000, t20)])).unwrap();
    let x = emettre(&mut conn, x.id).unwrap();
    ecrire(&conn, "22-franchise-entreprise", x.id);
    // Option pour la TVA sur les débits : une autre entreprise, une prestation à une entreprise.
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    conn.execute("UPDATE societe SET tva_sur_debits = 1", []).unwrap();
    let t20 = taux(&conn, 2000);
    let (pro, _) = entreprise_avec_chantier(&mut conn, "Hôtel des Alpes");
    let x = repo::creer(&mut conn, facture(pro, vec![SaisieLigne { unite: Some("h".into()), ..SaisieLigne::libre("Entretien des menuiseries", 4_000, 550_000, t20) }])).unwrap();
    let x = emettre(&mut conn, x.id).unwrap();
    ecrire(&conn, "21-tva-debits", x.id);
    std::fs::write(dossier.join("circuits.json"), serde_json::to_string_pretty(&*circuits.borrow()).unwrap()).unwrap();
}

#[test]
fn sous_lignes_imprimees() {
    use crate::commun::calcul::{RemiseGlobale, TypeLigne};
    use crate::ventes::rattachement::Rattachement;
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Dupont", Some(t20));
    let tablette: i64 = conn.query_row("SELECT id FROM articles WHERE code = 'TAB-CHE-SM'", [], |r| r.get(0)).unwrap();
    let parent = SaisieLigne {
        type_ligne: TypeLigne::Article,
        article_id: Some(tablette),
        ..SaisieLigne::libre("Tablette chêne massif", 3_000, 1_800_000, t20)
    };
    let eco = SaisieLigne {
        rattachement: Some(Rattachement::EcoContribution),
        rattachee_a: Some(0),
        ..SaisieLigne::libre("dont éco-contribution ameublement", 3_000, 5_000, t20)
    };
    let mut saisie = devis(client, vec![parent, eco]);
    saisie.remise_globale = RemiseGlobale::Pourcentage(500);
    let d = repo::creer(&mut conn, saisie).unwrap();
    let t = texte(&rendu(&conn, &d).document);
    // Sous-ligne en retrait ; remise hors éco-contribution ; « dont éco-contribution » HT et TTC.
    contient(&t, &["↳ dont éco-contribution ameublement", "1,50 €", "Remise (hors éco-contribution) -27,00 €"]);
    contient(&t, &["Total HT 514,50 €", "dont éco-contribution 1,50 € HT (1,80 € TTC)"]);
}

/// Commande de 3 m² de tablette (+ 1 offert, éco sur 4 m²), remise de 10 %, livrée puis facturée.
fn facture_avec_sous_lignes(conn: &mut Connection, client: i64) -> (DocumentDetail, DocumentDetail) {
    use crate::commun::calcul::{RemiseGlobale, TypeLigne};
    use crate::ventes::rattachement::Rattachement;
    let t20 = taux(conn, 2000);
    let tablette: i64 = conn.query_row("SELECT id FROM articles WHERE code = 'TAB-CHE-SM'", [], |r| r.get(0)).unwrap();
    let article = SaisieLigne {
        type_ligne: TypeLigne::Article,
        article_id: Some(tablette),
        code: Some("TAB-CHE-SM".into()),
        unite: Some("m²".into()),
        ..SaisieLigne::libre("Tablette chêne massif", 3_000, 1_800_000, t20)
    };
    let offert = SaisieLigne {
        type_ligne: TypeLigne::Article,
        article_id: Some(tablette),
        rattachement: Some(Rattachement::QuantiteOfferte),
        rattachee_a: Some(0),
        ..SaisieLigne::libre("", 1_000, 0, t20)
    };
    let eco = SaisieLigne {
        code: Some("EA-RANG".into()),
        rattachement: Some(Rattachement::EcoContribution),
        rattachee_a: Some(0),
        ..SaisieLigne::libre("dont éco-contribution ameublement", 4_000, 5_000, t20)
    };
    let c = repo::creer(
        conn,
        crate::ventes::model::SaisieDocument { remise_globale: RemiseGlobale::Pourcentage(1000), ..crate::ventes::tests::commande(client, vec![article, offert, eco]) },
    )
    .unwrap();
    let b = transferts::transformer(conn, c.id, TypeDocument::BonLivraison).unwrap();
    let b = etat(conn, b.id, Action::Valider).unwrap();
    let f = transferts::facturer_livraisons(conn, &[b.id]).unwrap();
    (emettre(conn, f.id).unwrap(), b)
}

/// Avoir partiel : 1 m² rendu (l'éco suit).
fn avoir_d_un_retour(conn: &mut Connection, f: &DocumentDetail) -> DocumentDetail {
    let av = transferts::crediter(conn, f.id, crate::ventes::NatureAvoir::Partiel).unwrap();
    let mut s = crate::ventes::model::SaisieDocument::depuis(&av);
    let garder = [s.lignes[0].id, s.lignes[2].id];
    s.lignes = crate::ventes::rattachement::retenir(s.lignes, |l| garder.contains(&l.id));
    s.lignes[0].quantite = 1_000;
    let av = repo::modifier(conn, av.id, s).unwrap();
    emettre(conn, av.id).unwrap()
}

#[test]
fn sous_lignes_livrees_facturees_et_facturx() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Dupont", Some(t20));
    let (f, b) = facture_avec_sous_lignes(&mut conn, client);
    // Bon de livraison : l'unité offerte, pas l'éco-contribution (un montant).
    let t = texte(&rendu(&conn, &b).document);
    contient(&t, &["Tablette chêne massif", "↳ dont 1 offert"]);
    assert!(!t.contains("éco-contribution"), "{t}");
    // Facture : biens ; remise de 10 % sur 540 € (pas sur l'éco de 2 €) ; notes des sous-lignes.
    assert_eq!((f.totaux.remise_ht, f.totaux.eco_contribution_ht), (5_400, 200));
    let (_, xml) = xml_de(&conn, f.clone());
    contient(&xml, &[
        "<ram:ID>B1</ram:ID>",
        "<ram:BasisAmount>540.00</ram:BasisAmount>",
        "<ram:ActualAmount>54.00</ram:ActualAmount>",
        "Unités offertes de la ligne 1",
        "Éco-contribution de la ligne 1",
    ]);
    // Avoir d'un retour d'1 m² : l'éco d'1 m² suit.
    let av = avoir_d_un_retour(&mut conn, &f);
    assert_eq!(av.totaux.eco_contribution_ht, 50);
    let (_, xml) = xml_de(&conn, av);
    contient(&xml, &["<ram:TypeCode>381</ram:TypeCode>", "Éco-contribution de la ligne 1"]);
}

/// Commande livrée ailleurs qu'à l'adresse de facturation : le lieu s'imprime (la clé
/// `libelleLieu` des données, en camelCase comme les autres).
#[test]
fn commande_avec_lieu_de_livraison() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let t20 = taux(&conn, 2000);
    let client = crate::clients::repo::creer(
        &mut conn,
        SaisieClient {
            nom: Some("Martin".into()),
            adresse: Some(Adresse { ligne1: Some("2 rue Neuve".into()), code_postal: Some("69001".into()), ville: Some("Lyon".into()), ..Default::default() }),
            autres_adresses: vec![Adresse {
                type_adresse: crate::tiers::adresses::TypeAdresse::Livraison,
                ligne1: Some("Chalet des Aiguilles".into()),
                code_postal: Some("74400".into()),
                ville: Some("Chamonix".into()),
                ..Default::default()
            }],
            ..Default::default()
        },
    )
    .unwrap();
    let livraison = crate::clients::repo::lire(&conn, client.id).unwrap().autres_adresses[0].id;
    let c = repo::creer(
        &mut conn,
        crate::ventes::model::SaisieDocument {
            adresse_chantier_id: livraison,
            ..crate::ventes::tests::commande(client.id, vec![SaisieLigne::libre("Escalier", 1_000, 1_000_000, t20)])
        },
    )
    .unwrap();
    let t = texte(&rendu(&conn, &c).document);
    contient(&t, &["Chalet des Aiguilles", "Chamonix"]);
}

/// Entreprise française (SIRET) avec une adresse de chantier à Chamonix ; l'identifiant de ce
/// chantier.
fn entreprise_avec_chantier(conn: &mut Connection, nom: &str) -> (i64, Option<i64>) {
    let client = crate::clients::repo::creer(
        conn,
        SaisieClient {
            type_client: TypeClient::Entreprise,
            raison_sociale: Some(nom.into()),
            siret: Some(crate::ventes::tests::siret_de_test(nom)),
            adresse: Some(Adresse { ligne1: Some("2 rue Neuve".into()), code_postal: Some("69001".into()), ville: Some("Lyon".into()), ..Default::default() }),
            autres_adresses: vec![Adresse {
                type_adresse: crate::tiers::adresses::TypeAdresse::Livraison,
                ligne1: Some("Chalet des Aiguilles".into()),
                code_postal: Some("74400".into()),
                ville: Some("Chamonix".into()),
                ..Default::default()
            }],
            ..Default::default()
        },
    )
    .unwrap();
    let chantier = crate::clients::repo::lire(conn, client.id).unwrap().autres_adresses[0].id;
    (client.id, chantier)
}

/// Règles françaises de la facture électronique (étape 12A) : adresse du chantier (BG-15),
/// option pour la TVA sur les débits (BT-8), notes PMD, PMT et AAB d'une facture et d'un avoir à
/// une entreprise (BR-FR-05), chacune une seule fois (BR-FR-06).
#[test]
fn facturx_regles_francaises() {
    use crate::pdp::circuit::{Circuit, EtatPlateforme};
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    conn.execute("UPDATE societe SET tva_sur_debits = 1", []).unwrap();
    let t20 = taux(&conn, 2000);
    let (client, chantier) = entreprise_avec_chantier(&mut conn, "Hôtel des Alpes");
    let pose = vec![SaisieLigne { unite: Some("h".into()), ..SaisieLigne::libre("Pose de menuiseries", 10_000, 550_000, t20) }];
    let (f, xml) = emise_et_xml(&mut conn, crate::ventes::model::SaisieDocument { adresse_chantier_id: chantier, ..facture(client, pose) });
    assert_eq!((f.circuit, f.plateforme), (Some(Circuit::B2b), Some(EtatPlateforme::NonTransmise)));
    contient(&xml, &["<ram:ShipToTradeParty>", "Chalet des Aiguilles", "<ram:CityName>Chamonix</ram:CityName>", "<ram:DueDateTypeCode>5</ram:DueDateTypeCode>"]);
    let une_fois = |xml: &str| {
        for code in ["PMD", "PMT", "AAB"] {
            assert_eq!(xml.matches(&format!("<ram:SubjectCode>{code}</ram:SubjectCode>")).count(), 1, "{code} :\n{xml}");
        }
    };
    une_fois(&xml);
    // Avoir : les mêmes notes (elles ne s'impriment pas sur l'avoir).
    let av = transferts::crediter(&mut conn, f.id, crate::ventes::NatureAvoir::Annulation).unwrap();
    let av = emettre(&mut conn, av.id).unwrap();
    assert_eq!(av.circuit, Some(Circuit::B2b));
    let (_, xml) = xml_de(&conn, av);
    une_fois(&xml);
    // Des biens : pas d'option sur les débits (le chantier du client est repris par défaut).
    let (_, xml) = emise_et_xml(&mut conn, facture(client, vec![SaisieLigne::libre("Escalier", 1_000, 1_000_000, t20)]));
    assert!(!xml.contains("DueDateTypeCode") && xml.contains("Chamonix"), "{xml}");
    // Particulier livré chez lui : e-reporting, pas d'état auprès de la plateforme, pas d'adresse
    // de livraison ni d'indemnité de 40 €.
    let p = particulier(&mut conn, "Durand", None);
    let (f, xml) = emise_et_xml(&mut conn, facture(p, vec![SaisieLigne::libre("Table", 1_000, 1_000_000, t20)]));
    assert_eq!((f.circuit, f.plateforme), (Some(Circuit::B2c), None));
    assert!(!xml.contains("ShipToTradeParty") && !xml.contains("<ram:SubjectCode>PMT</ram:SubjectCode>"), "{xml}");
}

/// Lignes d'une fenêtre configurée (1 200 × 1 450 mm, avec pose en sous-ligne), étape C7a ;
/// l'exemple est installé s'il ne l'est pas.
fn lignes_configurees(conn: &mut Connection, client: i64) -> Vec<SaisieLigne> {
    lignes_configurees_avec(conn, client, serde_json::json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "pose": true } }), 1_000)
}

/// Lignes d'une fenêtre configurée avec cette saisie, pour cette quantité (millièmes).
fn lignes_configurees_avec(conn: &mut Connection, client: i64, saisie: serde_json::Value, quantite: i64) -> Vec<SaisieLigne> {
    let catalogue: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM articles WHERE code = 'MO-POSE')", [], |r| r.get(0)).unwrap();
    if !catalogue {
        crate::catalogue::exemple::installer(conn).unwrap();
    }
    let fenetre: i64 = match conn.query_row("SELECT id FROM articles WHERE code = 'FEN-BOIS-SM'", [], |r| r.get(0)) {
        Ok(id) => id,
        Err(_) => crate::configurateur::exemple::installer(conn).unwrap().article_id,
    };
    let saisie = serde_json::from_value(saisie).unwrap();
    let p = crate::ventes::prix::preparer_lignes(
        conn,
        &crate::ventes::model::ContexteLignes { client_id: Some(client), ..Default::default() },
        &[crate::ventes::model::DemandeLigne { article_id: fenetre, quantite: Some(quantite), configuration: Some(saisie) }],
    )
    .unwrap()
    .remove(0);
    let mut lignes = vec![p.ligne.clone()];
    lignes.extend(p.sous_lignes.iter().map(|s| SaisieLigne { rattachee_a: Some(0), ..s.ligne.clone() }));
    lignes
}

/// Facture émise d'une fenêtre configurée, étape C7a.
fn facture_configuree(conn: &mut Connection, client: i64) -> DocumentDetail {
    let lignes = lignes_configurees(conn, client);
    let f = repo::creer(conn, facture(client, lignes)).unwrap();
    emettre(conn, f.id).unwrap()
}

/// Nombre d'images posées dans le document (logo, dessins).
fn images(doc: &PagedDocument) -> usize {
    fn compter(frame: &Frame) -> usize {
        frame
            .items()
            .map(|(_, item)| match item {
                FrameItem::Group(g) => compter(&g.frame),
                FrameItem::Image(..) => 1,
                _ => 0,
            })
            .sum()
    }
    doc.pages().iter().map(|p| compter(&p.frame)).sum()
}

/// Dessin des produits configurés (étape C7b) : sous la ligne des devis et des commandes, si le
/// réglage le veut ; jamais sur les bons de livraison et les factures ; une copie abîmée
/// s'imprime sans dessin.
#[test]
fn dessin_des_produits_configures() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Dupont", Some(t20));
    let lignes = lignes_configurees(&mut conn, client);
    let d = repo::creer(&mut conn, devis(client, lignes.clone())).unwrap();
    let r = rendu(&conn, &d);
    assert_eq!(images(&r.document), 1, "le dessin de la fenêtre");
    assert!(r.avertissements.is_empty(), "{:?}", r.avertissements);
    contient(&texte(&r.document), &["Fenêtre bois Chêne Deux vantaux, 1200 × 1450 mm", "Largeur : 1200 mm"]);
    assert_eq!(rendu(&conn, &d).pdf, r.pdf, "reproductible");
    let c = repo::creer(&mut conn, crate::ventes::tests::commande(client, lignes.clone())).unwrap();
    assert_eq!(images(&rendu(&conn, &c).document), 1, "commande : le dessin aussi");
    let f = facture_configuree(&mut conn, client);
    assert_eq!(images(&rendu(&conn, &f).document), 0, "facture : sans dessin");
    // Réglage coupé : plus de dessin.
    conn.execute("UPDATE parametres_documents SET dessin_configures = 0", []).unwrap();
    assert_eq!(images(&rendu(&conn, &d).document), 0);
    conn.execute("UPDATE parametres_documents SET dessin_configures = 1", []).unwrap();
    // Copie abîmée (dessin illisible, couleur hors format) : imprimée sans dessin, sans erreur.
    for dessin in [r##"{"largeur": "grand"}"##, r##"{"largeur": 1200, "hauteur": 1450, "couleurInterieure": "rouge", "couleurExterieure": "#383e42", "imposte": null, "allege": null, "vantaux": [], "poignee": "standard"}"##] {
        conn.execute(
            &format!("UPDATE documents_vente_lignes SET configuration = json_set(configuration, '$.dessin', json('{dessin}')) WHERE id = ?1"),
            [d.lignes[0].id],
        )
        .unwrap();
        let d = repo::lire(&conn, d.id).unwrap();
        let r = rendu(&conn, &d);
        assert_eq!(images(&r.document), 0);
        contient(&texte(&r.document), &["Fenêtre bois Chêne Deux vantaux"]);
    }
    // Modèle sans dessin : la photo de l'article, à la place du dessin.
    let article = d.lignes[0].article_id.expect("article");
    let media = crate::configurateur::tests_photo::photographier(&mut conn, article);
    conn.execute(
        "UPDATE documents_vente_lignes SET configuration = json_set(configuration, '$.dessin', json('null'), '$.photo', ?2) WHERE id = ?1",
        [d.lignes[0].id, media],
    )
    .unwrap();
    let d = repo::lire(&conn, d.id).unwrap();
    let r = rendu(&conn, &d);
    assert_eq!(images(&r.document), 1, "la photo de l'article : {:?}", r.avertissements);
    assert!(r.avertissements.is_empty(), "{:?}", r.avertissements);
}

/// Ligne configurée (étape C7a) : texte et réponses imprimés, pose en sous-ligne, note Factur-X.
#[test]
fn ligne_configuree_imprimee_et_facturx() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Dupont", Some(t20));
    let f = facture_configuree(&mut conn, client);
    let (f, xml) = xml_de(&conn, f);
    let t = texte(&rendu(&conn, &f).document);
    contient(&t, &["Fenêtre bois Chêne Deux vantaux, 1200 × 1450 mm", "Largeur : 1200 mm", "↳ Main-d"]);
    contient(&xml, &["Fenêtre bois Chêne Deux vantaux, 1200 × 1450 mm", "Article ajouté par la configuration de la ligne 1"]);
}

/// Variantes d'un produit configuré (étape U4) : sous la ligne des devis et des commandes, avec
/// leur écart pour la quantité, hors du total ; les impossibles ne sont pas imprimées ; rien sur
/// la facture ; la copie suit du devis à la commande.
#[test]
fn variantes_des_produits_configures() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Dupont", Some(t20));
    let reponses = serde_json::json!({ "largeur": 1200, "hauteur": 1450 });
    let sans = lignes_configurees_avec(&mut conn, client, serde_json::json!({ "reponses": reponses }), 2_000);
    let avec = lignes_configurees_avec(
        &mut conn,
        client,
        serde_json::json!({
            "reponses": reponses,
            "variantes": [
                { "nom": "Triple vitrage", "reponses": { "vitrage": "tv" } },
                { "nom": "Pin", "reponses": { "essence": "pin" } },
                { "nom": "Étroite à deux vantaux", "reponses": { "largeur": 600, "composition": "2v" } }
            ]
        }),
        2_000,
    );
    let d_sans = repo::creer(&mut conn, devis(client, sans)).unwrap();
    let d = repo::creer(&mut conn, devis(client, avec.clone())).unwrap();
    assert_eq!(d.totaux.total_ht, d_sans.totaux.total_ht, "les variantes ne comptent pas dans le total");
    let t = texte(&rendu(&conn, &d).document);
    // 165,30 € × 2 ; le pin coûte 90 € de moins × 2.
    contient(
        &t,
        &[
            "Variante « Triple vitrage » : Vitrage : Triple vitrage 4/12/4/12/4, + 330,60 € HT (non comprise dans le total)",
            "Variante « Pin » : Essence de bois : Pin, − 180,00 € HT (non comprise dans le total)",
        ],
    );
    assert!(!t.contains("Étroite"), "variante impossible imprimée : {t}");
    assert!(!texte(&rendu(&conn, &d_sans).document).contains("Variante"));
    // Commande issue du devis : la copie et ses variantes suivent.
    etat(&mut conn, d.id, Action::Finaliser).unwrap();
    let c = transferts::transformer(&mut conn, d.id, TypeDocument::CommandeClient).unwrap();
    assert_eq!(c.lignes[0].configuration, d.lignes[0].configuration);
    contient(&texte(&rendu(&conn, &c).document), &["Variante « Triple vitrage »"]);
    // Facture : rien.
    let f = repo::creer(&mut conn, facture(client, avec)).unwrap();
    let f = emettre(&mut conn, f.id).unwrap();
    assert!(!texte(&rendu(&conn, &f).document).contains("Variante"));
}

/// Code de configuration (étape U5) : sous la ligne des devis et des commandes quand le modèle le
/// demande ; jamais sur la facture.
#[test]
fn code_des_produits_configures() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Dupont", Some(t20));
    let lignes = lignes_configurees(&mut conn, client);
    conn.execute_batch(
        "UPDATE questions_reponses SET code_externe = upper(substr(code, 1, 2)) WHERE question_id = (SELECT id FROM questions WHERE code = 'essence');
         UPDATE modeles_configuration SET gabarit_code = '{essence}-{largeur}x{hauteur}', imprimer_code = 1 WHERE code = 'FEN-BOIS';",
    )
    .unwrap();
    let sans = repo::creer(&mut conn, devis(client, lignes)).unwrap();
    assert!(!texte(&rendu(&conn, &sans).document).contains("Code :"), "configurée avant le gabarit : rien");
    let lignes = lignes_configurees(&mut conn, client);
    let d = repo::creer(&mut conn, devis(client, lignes.clone())).unwrap();
    contient(&texte(&rendu(&conn, &d).document), &["Code : CH-1200x1450"]);
    let f = repo::creer(&mut conn, facture(client, lignes)).unwrap();
    let f = emettre(&mut conn, f.id).unwrap();
    assert!(!texte(&rendu(&conn, &f).document).contains("Code :"));
}

/// Troisième audit (17) : un caractère que les polices ne dessinent pas (emoji, idéogramme) ne
/// fait plus échouer le PDF : il est remplacé par « ? », un avertissement le cite.
#[test]
fn caractere_hors_police_remplace() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let t10 = taux(&conn, 1000);
    let client = particulier(&mut conn, "Dupont", Some(t10));
    let d = repo::creer(&mut conn, devis(client, vec![SaisieLigne::libre("Escalier 😀 平面", 1_000, 32_000_000, t10)])).unwrap();
    let r = rendu(&conn, &d);
    assert!(r.pdf.starts_with(b"%PDF-"));
    contient(&texte(&r.document), &["Escalier ? ??"]);
    assert!(r.avertissements.iter().any(|a| a.contains("remplacés par « ? »") && a.contains('😀')), "{:?}", r.avertissements);
}

/// Troisième audit (30) : Factur-X garde la suite d'une désignation sur plusieurs lignes.
#[test]
fn facturx_designation_sur_plusieurs_lignes() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Petit", None);
    let (_, xml) = emise_et_xml(&mut conn, facture(client, vec![SaisieLigne::libre("Fenêtre bois\n1200 × 1450 mm", 1_000, 1_500_000, t20)]));
    contient(&xml, &["<ram:Name>Fenêtre bois</ram:Name>", "1200 × 1450 mm"]);
}

/// Quatrième audit (17) : un trait d'union conditionnel (collé depuis Word) disparaît, sans
/// « ? » ni avertissement.
#[test]
fn caractere_invisible_ignore() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let t10 = taux(&conn, 1000);
    let client = particulier(&mut conn, "Dupont", Some(t10));
    let d = repo::creer(&mut conn, devis(client, vec![SaisieLigne::libre("Fenê\u{AD}tre", 1_000, 32_000_000, t10)])).unwrap();
    let r = rendu(&conn, &d);
    contient(&texte(&r.document), &["Fenêtre"]);
    assert!(!r.avertissements.iter().any(|a| a.contains("remplacés")), "{:?}", r.avertissements);
}

/// Photo d'un produit configuré (modèle sans dessin) : imprimée sous sa ligne, si son média est
/// une image que l'impression sait lire.
#[test]
fn photo_d_un_produit_configure() {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let article: i64 = conn.query_row("SELECT id FROM articles ORDER BY id LIMIT 1", [], |r| r.get(0)).unwrap();
    let media = crate::configurateur::tests_photo::photographier(&mut conn, article);
    let photo = super::photo_imprimee(&conn, 7, media).expect("photo");
    assert_eq!((photo.1.as_str(), photo.2.as_slice()), ("/photos/7.png", crate::configurateur::tests_photo::PNG));
    conn.execute("UPDATE medias SET type_mime = 'image/bmp' WHERE id = ?1", [media]).unwrap();
    assert!(super::photo_imprimee(&conn, 7, media).is_none(), "format que l'impression ne lit pas");
    assert!(super::photo_imprimee(&conn, 7, 999_999).is_none(), "média supprimé");
}
