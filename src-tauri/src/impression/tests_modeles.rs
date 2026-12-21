//! Modèles d'impression : rendu de « Standard », réglages, colonnes imposées, choix du modèle,
//! validation, archivage, factures émises figées, aperçu, courriers à la charte.

use rusqlite::Connection;

use super::exemples::{self, ExempleApercu};
use super::modeles::*;
use super::rendu::Rendu;
use super::tests::{texte, textes_page};
use super::{emetteur, pdf_du_document, rendre_document, rendre_document_habille};
use crate::configurateur::tests_photo::PNG;
use crate::db::ouvrir_en_memoire;
use crate::i18n::Langue;
use crate::ventes::model::{DocumentDetail, SaisieDocument, SaisieLigne};
use crate::ventes::repo;
use crate::ventes::tests::{devis, emettre, facture, particulier, societe_complete, taux};

fn rendu(conn: &Connection, d: &DocumentDetail) -> Rendu {
    let e = emetteur::du_document(conn, d.id).unwrap();
    rendre_document(conn, d, &e).unwrap()
}

/// Une ligne avec code, unité et remise, et une ligne simple (TVA à 10 %).
fn lignes(conn: &Connection) -> Vec<SaisieLigne> {
    let t10 = taux(conn, 1000);
    vec![
        SaisieLigne { code: Some("POR-83".into()), unite: Some("u".into()), remise: 500, ..SaisieLigne::libre("Porte en chêne", 2_000, 4_200_000, t10) },
        SaisieLigne::libre("Pose", 8_000, 550_000, t10),
    ]
}

fn base() -> (Connection, i64) {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let client = particulier(&mut conn, "Dupont", None);
    (conn, client)
}

/// Un modèle enregistré avec ces réglages, modèle par défaut des types donnés.
fn modele(conn: &mut Connection, nom: &str, reglages: ReglagesModele, defauts: &[&str]) -> i64 {
    let id = creer(conn, nom, None).unwrap().id;
    enregistrer(conn, id, SaisieModele { nom: nom.into(), reglages, defauts: defauts.iter().map(|t| t.to_string()).collect() }).unwrap();
    id
}

#[test]
fn standard_rend_comme_sans_style() {
    let (mut conn, client) = base();
    let l = lignes(&conn);
    let d = repo::creer(&mut conn, devis(client, l)).unwrap();
    let avec = rendu(&conn, &d).pdf;
    // Les mêmes données sans la clé `style` : les valeurs par défaut du gabarit sont celles de
    // « Standard », donc de la mise en page d'origine.
    let e = emetteur::du_document(&conn, d.id).unwrap();
    let p = crate::parametres::documents::lire(&conn).unwrap();
    let mut donnees = serde_json::to_value(super::donnees::construire(&d, &e, &p, None, None, &Default::default())).unwrap();
    donnees.as_object_mut().unwrap().remove("style");
    let sans = super::rendu::rendre(super::PRINCIPAL, vec![("/donnees.json", serde_json::to_vec(&donnees).unwrap())], &format!("anvaya/devis/{}", d.id), &d.modifie_le)
        .unwrap()
        .pdf;
    assert_eq!(avec, sans);
}

#[test]
fn chaque_reglage_se_rend_sur_plusieurs_pages() {
    let (mut conn, client) = base();
    conn.execute("UPDATE societe SET logo = ?1, logo_type = 'image/png' WHERE id = 1", [PNG]).unwrap();
    conn.execute("INSERT INTO charte_labels (ordre, nom, contenu, type) VALUES (1, 'RGE', ?1, 'image/png'), (2, 'Qualibat', ?1, 'image/png')", [PNG])
        .unwrap();
    enregistrer_charte(&conn, SaisieCharte { couleur: "#1D4E89".into(), texte_pied: Some("Artisan certifié RGE".into()) }).unwrap();
    let t10 = taux(&conn, 1000);
    let mut l = lignes(&conn);
    l.extend((0..45).map(|i| SaisieLigne::libre(&format!("Fourniture n° {i}"), 1_000, 100_000, t10)));
    let d = repo::creer(&mut conn, devis(client, l)).unwrap();
    let e = emetteur::du_document(&conn, d.id).unwrap();
    let variantes = [
        ReglagesModele { logo_position: PositionLogo::Cote, ..Default::default() },
        ReglagesModele { logo_taille: TailleLogo::Grand, nom_emetteur: false, titre_couleur: false, ..Default::default() },
        ReglagesModele { logo_taille: TailleLogo::Petit, adresse: CoteAdresse::Gauche, ..Default::default() },
        ReglagesModele { entete_tableau: EnteteTableau::Clair, zebre: true, ..Default::default() },
        ReglagesModele { entete_tableau: EnteteTableau::Filet, quadrillage: Quadrillage::Complet, ..Default::default() },
        ReglagesModele { quadrillage: Quadrillage::Aucun, taille_texte: TailleTexte::Grande, marges: Marges::Larges, ..Default::default() },
        ReglagesModele {
            taille_texte: TailleTexte::Petite,
            marges: Marges::Etroites,
            references: false,
            signature: false,
            pagination: false,
            couleur: Some("#0f766e".into()),
            ..Default::default()
        },
    ];
    for (i, r) in variantes.iter().enumerate() {
        let h = habillage(&conn, r, None, crate::i18n::Langue::Fr).unwrap();
        let rendu = rendre_document_habille(&conn, &d, &e, &h).unwrap();
        assert!(rendu.avertissements.is_empty(), "variante {i} : {:?}", rendu.avertissements);
        assert!(rendu.pages >= 2, "variante {i} : plusieurs pages");
        let t = texte(&rendu.document);
        assert!(t.contains("Artisan certifié RGE") && t.contains("SIRET 73282932000074"), "variante {i} : pied de page\n{t}");
        assert_eq!(t.contains("Page 1 /"), r.pagination, "variante {i} : pagination");
        assert_eq!(t.contains("Bon pour accord"), r.signature, "variante {i} : cadre de signature");
    }
}

#[test]
fn adresse_dans_la_fenetre_quelles_que_soient_les_marges() {
    let (mut conn, client) = base();
    let l = lignes(&conn);
    let d = repo::creer(&mut conn, devis(client, l)).unwrap();
    let e = emetteur::du_document(&conn, d.id).unwrap();
    for (adresse, marges, gauche) in [
        (CoteAdresse::Droite, Marges::Normales, 110.0),
        (CoteAdresse::Droite, Marges::Etroites, 110.0),
        (CoteAdresse::Droite, Marges::Larges, 110.0),
        (CoteAdresse::Gauche, Marges::Normales, 20.0),
        (CoteAdresse::Gauche, Marges::Larges, 20.0),
    ] {
        let h = habillage(&conn, &ReglagesModele { adresse, marges, ..Default::default() }, None, crate::i18n::Langue::Fr).unwrap();
        let r = rendre_document_habille(&conn, &d, &e, &h).unwrap();
        let textes = textes_page(&r.document, 0);
        let (x, y, _) = textes.iter().find(|(_, _, t)| t.contains("Jean Dupont") || t.contains("Dupont Jean")).cloned().expect("nom du client");
        assert!((gauche..gauche + 15.0).contains(&x) && (45.0..60.0).contains(&y), "{adresse:?} {marges:?} : adresse en ({x:.1} ; {y:.1}) mm");
        // Fenêtre à gauche : l'entreprise passe à droite, sous le titre.
        let (xe, _, _) = textes.iter().find(|(_, _, t)| t.contains("Atelier du Chêne")).cloned().expect("nom de l'entreprise");
        assert_eq!(xe > 100.0, adresse == CoteAdresse::Gauche, "{adresse:?} : entreprise en x = {xe:.1} mm");
    }
}

/// En-tête face à face : l'entreprise à gauche et le client dans la fenêtre à droite, sur la même
/// ligne, sous leurs intitulés ; les références dessous ; quelles que soient les marges.
#[test]
fn entreprise_et_client_face_a_face() {
    let (mut conn, client) = base();
    let l = lignes(&conn);
    let d = repo::creer(&mut conn, devis(client, l)).unwrap();
    let e = emetteur::du_document(&conn, d.id).unwrap();
    for marges in [Marges::Normales, Marges::Etroites, Marges::Larges] {
        let h = habillage(&conn, &ReglagesModele { adresse: CoteAdresse::Face, marges, ..Default::default() }, None, Langue::Fr).unwrap();
        let r = rendre_document_habille(&conn, &d, &e, &h).unwrap();
        assert!(r.avertissements.is_empty(), "{marges:?} : {:?}", r.avertissements);
        let textes = textes_page(&r.document, 0);
        let trouver = |f: &dyn Fn(&str) -> bool, quoi: &str| textes.iter().find(|(_, _, t)| f(t)).cloned().unwrap_or_else(|| panic!("{quoi} absent"));
        let (xc, yc, _) = trouver(&|t| t.contains("Jean Dupont") || t.contains("Dupont Jean"), "nom du client");
        let (xe, ye, _) = trouver(&|t| t.contains("Atelier du Chêne"), "nom de l'entreprise");
        assert!((110.0..125.0).contains(&xc) && (45.0..62.0).contains(&yc), "{marges:?} : client en ({xc:.1} ; {yc:.1}) mm, dans la fenêtre");
        assert!(xe < 90.0, "{marges:?} : entreprise à gauche, x = {xe:.1} mm");
        assert!((yc - ye).abs() < 1.0, "{marges:?} : même ligne, client y = {yc:.1}, entreprise y = {ye:.1}");
        let (_, yi, _) = trouver(&|t| t == "ÉMETTEUR", "intitulé « Émetteur »");
        let (xi, yi2, _) = trouver(&|t| t == "CLIENT", "intitulé « Client »");
        assert!(yi < ye && (yi - yi2).abs() < 1.0 && xi > 105.0, "intitulés au-dessus des deux blocs");
        // Les références (code client, validité) passent sous les deux blocs.
        let (_, yr, _) = trouver(&|t| t == "Client", "référence « Client »");
        assert!(yr > yc + 5.0, "{marges:?} : références en y = {yr:.1}, sous le client ({yc:.1})");
    }
    // Les autres documents qui passent par l'en-tête : aperçu sans avertissement.
    let charte = SaisieCharte::default();
    for t in TYPES {
        let exemple = ExempleApercu { type_document: t.into(), document_id: None };
        let r = ReglagesModele { adresse: CoteAdresse::Face, ..Default::default() };
        let (pdf, _, avertissements) = exemples::apercu(&conn, r, &charte, &exemple).unwrap();
        assert!(pdf.starts_with(b"%PDF-") && avertissements.is_empty(), "{t} : {avertissements:?}");
    }
    assert_eq!(crate::achats::impression::intitule_fournisseur(Langue::Fr), "Fournisseur");
}

#[test]
fn colonnes_masquees_sauf_les_mentions_obligatoires_des_factures() {
    let (mut conn, client) = base();
    let r = ReglagesModele {
        colonnes: ColonnesModele { code: false, unite: false, prix: false, remise: false, tva: false },
        titres: Titres { designation: Some("Prestation".into()), total: Some("Montant".into()), ..Default::default() },
        ..Default::default()
    };
    modele(&mut conn, "Sans détail", r, &["devis", "facture"]);
    let l = lignes(&conn);
    let d = repo::creer(&mut conn, devis(client, l)).unwrap();
    let t = texte(&rendu(&conn, &d).document);
    assert!(t.contains("Prestation") && t.contains("Montant"), "{t}");
    for absent in ["PU HT", "Rem.", "Unité", "POR-83", "Désignation"] {
        assert!(!t.contains(absent), "devis : « {absent} » imprimé\n{t}");
    }
    // Facture : quantité, prix unitaire, remise et TVA de chaque ligne restent (CGI, ann. II,
    // art. 242 nonies A) ; le code et l'unité suivent le modèle.
    let l = lignes(&conn);
    let f = repo::creer(&mut conn, facture(client, l)).unwrap();
    let t = texte(&rendu(&conn, &f).document);
    for present in ["PU HT", "Rem.", "Prestation", "420,00"] {
        assert!(t.contains(present), "facture : « {present} » absent\n{t}");
    }
    for absent in ["Unité", "POR-83"] {
        assert!(!t.contains(absent), "facture : « {absent} » imprimé\n{t}");
    }
    let mut c = super::donnees::Colonnes { tva: true, prix: true, remise: true, code: true, ..Default::default() };
    appliquer_colonnes(&mut c, &ReglagesModele { colonnes: ColonnesModele { tva: false, ..Default::default() }, ..Default::default() }, "facture");
    assert!(c.tva && c.pu, "TVA imposée sur une facture");
    appliquer_colonnes(&mut c, &ReglagesModele { colonnes: ColonnesModele { tva: false, ..Default::default() }, ..Default::default() }, "avoir");
    assert!(c.tva, "et sur un avoir");
}

#[test]
fn modele_du_document_puis_du_client_puis_du_type() {
    let (mut conn, client) = base();
    let a = modele(&mut conn, "Défaut des devis", Default::default(), &["devis"]);
    let b = modele(&mut conn, "Client", Default::default(), &[]);
    let c = modele(&mut conn, "Document", ReglagesModele { titres: Titres { designation: Some("Ouvrage".into()), ..Default::default() }, ..Default::default() }, &[]);
    let l = lignes(&conn);
    let d = repo::creer(&mut conn, devis(client, l)).unwrap();
    let effectif = |conn: &Connection| {
        let m = pour_document(conn, Cible::Vente, d.id).unwrap();
        (m.id, m.source)
    };
    assert_eq!(effectif(&conn), (a, Source::Defaut));
    choisir(&conn, Cible::Client, client, Some(b)).unwrap();
    assert_eq!(effectif(&conn), (b, Source::Client));
    let choix_doc = choisir(&conn, Cible::Vente, d.id, Some(c)).unwrap();
    assert_eq!((choix_doc.choisi, choix_doc.effectif.map(|m| (m.nom, m.source))), (Some(c), Some(("Document".into(), Source::Document))));
    // Le modèle retenu est celui qui s'imprime.
    assert!(texte(&rendu(&conn, &d).document).contains("Ouvrage"));
    choisir(&conn, Cible::Vente, d.id, None).unwrap();
    assert_eq!(effectif(&conn), (b, Source::Client));
    choisir(&conn, Cible::Client, client, None).unwrap();
    assert_eq!(effectif(&conn), (a, Source::Defaut));
    enregistrer(&mut conn, a, SaisieModele { nom: "Défaut des devis".into(), reglages: Default::default(), defauts: Vec::new() }).unwrap();
    assert_eq!(effectif(&conn), (STANDARD, Source::Standard));
    // Un seul modèle par défaut par type : le dernier choisi l'emporte.
    modele(&mut conn, "Devis 1", Default::default(), &["devis"]);
    let deux = modele(&mut conn, "Devis 2", Default::default(), &["devis", "commande_client"]);
    assert_eq!(par_defaut(&conn, "devis").unwrap().id, deux);
    assert_eq!(lire(&conn, deux).unwrap().defauts, ["devis", "commande_client"]);
}

#[test]
fn reglages_charte_et_labels_valides() {
    let (mut conn, _) = base();
    assert!(creer(&conn, "  ", None).is_err(), "un nom est demandé");
    let id = creer(&conn, "Chantier", None).unwrap().id;
    assert!(creer(&conn, "chantier", None).is_err(), "nom déjà pris, majuscules comprises");
    let copie = creer(&conn, "Chantier (copie)", Some(id)).unwrap();
    assert_eq!(copie.reglages, ReglagesModele::default());
    let saisie = |r: ReglagesModele| SaisieModele { nom: "Chantier".into(), reglages: r, defauts: Vec::new() };
    assert!(enregistrer(&mut conn, id, saisie(ReglagesModele { couleur: Some("bleu".into()), ..Default::default() })).is_err());
    let m = enregistrer(
        &mut conn,
        id,
        saisie(ReglagesModele {
            couleur: Some("1D4E89".into()),
            titres: Titres { prix: Some("  Prix  ".into()), quantite: Some(String::new()), ..Default::default() },
            ..Default::default()
        }),
    )
    .unwrap();
    assert_eq!(m.reglages.couleur.as_deref(), Some("#1d4e89"));
    assert_eq!((m.reglages.titres.prix.as_deref(), m.reglages.titres.quantite.as_deref()), (Some("Prix"), None));
    let trop_long = ReglagesModele { titres: Titres { total: Some("x".repeat(31)), ..Default::default() }, ..Default::default() };
    assert!(enregistrer(&mut conn, id, saisie(trop_long)).is_err());
    assert!(enregistrer(&mut conn, id, SaisieModele { defauts: vec!["inconnu".into()], ..saisie(Default::default()) }).is_err());
    assert!(enregistrer(&mut conn, STANDARD, SaisieModele { nom: "Autre".into(), reglages: Default::default(), defauts: Vec::new() }).is_err());
    // Un réglage enregistré par une version plus ancienne garde les valeurs de « Standard ».
    conn.execute("UPDATE modeles_impression SET reglages = '{\"zebre\":true}' WHERE id = ?1", [id]).unwrap();
    assert_eq!(lire(&conn, id).unwrap().reglages, ReglagesModele { zebre: true, ..Default::default() });

    assert!(enregistrer_charte(&conn, SaisieCharte { couleur: "#12345".into(), texte_pied: None }).is_err());
    assert!(enregistrer_charte(&conn, SaisieCharte { couleur: "#123456".into(), texte_pied: Some("deux\nlignes".into()) }).is_err());
    let charte = enregistrer_charte(&conn, SaisieCharte { couleur: "#ABCDEF".into(), texte_pied: Some("  ".into()) }).unwrap();
    assert_eq!((charte.couleur.as_str(), charte.texte_pied), ("#abcdef", None));

    let dossier = std::env::temp_dir().join(format!("anvaya-labels-{}", std::process::id()));
    std::fs::create_dir_all(&dossier).unwrap();
    let png = dossier.join("rge.png");
    std::fs::write(&png, PNG).unwrap();
    for _ in 0..4 {
        ajouter_label(&conn, &png).unwrap();
    }
    assert!(ajouter_label(&conn, &png).is_err(), "4 labels au plus");
    let charte = lire_charte(&conn).unwrap();
    assert_eq!(charte.labels.len(), 4);
    assert_eq!(charte.labels[0].nom, "rge");
    assert!(charte.labels[0].image.starts_with("data:image/png;base64,"));
    retirer_label(&conn, charte.labels[0].id).unwrap();
    let texte_brut = dossier.join("notes.txt");
    std::fs::write(&texte_brut, "pas une image").unwrap();
    assert!(ajouter_label(&conn, &texte_brut).is_err(), "une image seulement");
    let gros = dossier.join("gros.png");
    std::fs::write(&gros, vec![0u8; 1024 * 1024 + 1]).unwrap();
    assert!(ajouter_label(&conn, &gros).is_err(), "1 Mo au plus");
    std::fs::remove_dir_all(&dossier).ok();
}

#[test]
fn modele_utilise_archive_jamais_supprime() {
    let (mut conn, client) = base();
    let m = modele(&mut conn, "Chantier", Default::default(), &[]);
    let l = lignes(&conn);
    let d = repo::creer(&mut conn, devis(client, l)).unwrap();
    choisir(&conn, Cible::Vente, d.id, Some(m)).unwrap();
    assert!(supprimer(&conn, m).unwrap_err().to_string().contains("archivez-le"));
    assert_eq!(lister(&conn).unwrap().iter().find(|r| r.id == m).unwrap().documents, 1);
    archiver(&conn, m, true).unwrap();
    // Le document le garde ; un autre ne peut plus le choisir.
    assert_eq!(pour_document(&conn, Cible::Vente, d.id).unwrap().id, m);
    let l = lignes(&conn);
    let d2 = repo::creer(&mut conn, devis(client, l)).unwrap();
    assert!(choisir(&conn, Cible::Vente, d2.id, Some(m)).is_err());
    archiver(&conn, m, false).unwrap();
    choisir(&conn, Cible::Vente, d2.id, Some(m)).unwrap();
    // Un modèle par défaut ne s'archive pas ; « Standard » ni ne s'archive ni ne se supprime.
    let defaut = modele(&mut conn, "Factures", Default::default(), &["facture"]);
    assert!(archiver(&conn, defaut, true).is_err());
    assert!(archiver(&conn, STANDARD, true).is_err() && supprimer(&conn, STANDARD).is_err());
    // Supprimé : le client qui l'avait choisi revient à « selon le type », le défaut disparaît.
    let n = modele(&mut conn, "Client", Default::default(), &["avoir"]);
    choisir(&conn, Cible::Client, client, Some(n)).unwrap();
    supprimer(&conn, n).unwrap();
    assert_eq!(choix(&conn, Cible::Client, client).unwrap().choisi, None);
    assert_eq!(par_defaut(&conn, "avoir").unwrap().source, Source::Standard);
}

#[test]
fn facture_emise_garde_son_pdf() {
    let (mut conn, client) = base();
    let l = lignes(&conn);
    let f = repo::creer(&mut conn, facture(client, l)).unwrap();
    let f = emettre(&mut conn, f.id).unwrap();
    let avant = pdf_du_document(&conn, f.id).unwrap();
    modele(&mut conn, "Factures vertes", ReglagesModele { couleur: Some("#15803d".into()), zebre: true, ..Default::default() }, &["facture"]);
    let apres = pdf_du_document(&conn, f.id).unwrap();
    assert!(apres.fige);
    assert_eq!(apres.octets, avant.octets, "l'original émis ne change pas");
    assert!(choisir(&conn, Cible::Vente, f.id, Some(STANDARD)).is_err());
    assert!(choix(&conn, Cible::Vente, f.id).unwrap().fige);
}

#[test]
fn apercu_sur_un_exemple_et_sur_un_document() {
    let (mut conn, client) = base();
    let r = ReglagesModele { entete_tableau: EnteteTableau::Filet, colonnes: ColonnesModele { code: false, ..Default::default() }, ..Default::default() };
    let charte = SaisieCharte { couleur: "#1d4e89".into(), texte_pied: Some("Aperçu".into()) };
    let encadre = ReglagesModele { paiement: StylePaiement::Encadre, paiement_qr: true, paiement_mentions: true, ..r.clone() };
    for t in TYPES {
        let exemple = ExempleApercu { type_document: t.into(), document_id: None };
        for reglages in [&r, &encadre] {
            let (pdf, nom, avertissements) = exemples::apercu(&conn, reglages.clone(), &charte, &exemple).unwrap();
            assert!(pdf.starts_with(b"%PDF-") && avertissements.is_empty(), "{t} : {avertissements:?}");
            assert!(nom.contains(t));
        }
    }
    let l = lignes(&conn);
    let d = repo::creer(&mut conn, devis(client, l)).unwrap();
    let documents = exemples::documents(&conn, "devis").unwrap();
    assert_eq!(documents.len(), 1);
    assert!(documents[0].1.contains("Dupont"), "{:?}", documents[0]);
    let exemple = ExempleApercu { type_document: "devis".into(), document_id: Some(d.id) };
    let (pdf, nom, _) = exemples::apercu(&conn, r, &charte, &exemple).unwrap();
    assert!(pdf.starts_with(b"%PDF-") && nom.starts_with("Devis"), "{nom}");
    // Rien n'est enregistré.
    assert_eq!(lire_charte(&conn).unwrap().couleur, COULEUR_DEFAUT);
    // Une couleur invalide est refusée, dans le modèle comme dans la charte.
    let mauvais = ReglagesModele { couleur: Some("rouge".into()), ..Default::default() };
    assert!(exemples::apercu(&conn, mauvais, &charte, &exemple).is_err());
    let mauvaise_charte = SaisieCharte { couleur: "rouge".into(), texte_pied: None };
    assert!(exemples::apercu(&conn, Default::default(), &mauvaise_charte, &exemple).is_err());
}

/// Une banque par défaut avec IBAN et BIC ; renvoie une condition de paiement par chèque.
fn banque_et_cheque(conn: &Connection) -> i64 {
    conn.execute_batch(
        "INSERT INTO banques (nom, iban, bic, par_defaut, actif) VALUES ('Crédit Agricole', 'FR7630006000011234567890189', 'AGRIFRPP', 1, 1);
         INSERT INTO conditions_paiement (libelle, jours, moyen, ordre) VALUES ('Chèque à réception', 0, 'cheque', 9);",
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// Une facture émise avec cette condition de paiement.
fn facture_emise(conn: &mut Connection, client: i64, condition: i64) -> DocumentDetail {
    let l = lignes(conn);
    let f = repo::creer(conn, SaisieDocument { condition_paiement_id: Some(condition), ..facture(client, l) }).unwrap();
    emettre(conn, f.id).unwrap()
}

fn paiement(style: StylePaiement, qr: bool, mentions: bool) -> ReglagesModele {
    ReglagesModele { paiement: style, paiement_qr: qr, paiement_mentions: mentions, ..Default::default() }
}

fn rendu_avec(conn: &Connection, d: &DocumentDetail, r: &ReglagesModele) -> Rendu {
    let e = emetteur::du_document(conn, d.id).unwrap();
    let rendu = rendre_document_habille(conn, d, &e, &habillage(conn, r, None, Langue::Fr).unwrap()).unwrap();
    assert!(rendu.avertissements.is_empty(), "{:?}", rendu.avertissements);
    rendu
}

/// Images posées sur les pages (logo, labels, QR code…).
fn images(rendu: &Rendu) -> usize {
    use typst::layout::{Frame, FrameItem};
    fn dans(frame: &Frame) -> usize {
        frame
            .items()
            .map(|(_, item)| match item {
                FrameItem::Group(g) => dans(&g.frame),
                FrameItem::Image(..) => 1,
                _ => 0,
            })
            .sum()
    }
    rendu.document.pages().iter().map(|p| dans(&p.frame)).sum()
}

#[test]
fn bloc_paiement_encadre_sur_les_factures() {
    let (mut conn, client) = base();
    let cheque = banque_et_cheque(&conn);
    let f = facture_emise(&mut conn, client, 1);
    let numero = f.numero.clone().unwrap();
    let t = texte(&rendu_avec(&conn, &f, &paiement(StylePaiement::Encadre, false, false)).document);
    for attendu in [
        "Moyen de paiement Virement",
        "Conditions À réception",
        "Titulaire du compte Atelier du Chêne",
        "Banque Crédit Agricole",
        "IBAN FR76 3000 6000 0112 3456 7890 189",
        "BIC AGRIFRPP",
        &format!("Référence {numero}"),
        &format!("Merci d'indiquer le numéro {numero} dans le libellé du virement."),
    ] {
        assert!(t.contains(attendu), "« {attendu} » absent :\n{t}");
    }
    assert!(!t.contains("Règlement par virement"), "pas les lignes d'origine en plus :\n{t}");

    // « Standard » : les lignes de règlement d'origine, sans encadré.
    let t = texte(&rendu_avec(&conn, &f, &ReglagesModele::default()).document);
    assert!(t.contains("Règlement par virement : Crédit Agricole") && !t.contains("Moyen de paiement"), "{t}");

    // Un devis n'a pas de bloc de paiement.
    let l = lignes(&conn);
    let d = repo::creer(&mut conn, devis(client, l)).unwrap();
    let t = texte(&rendu_avec(&conn, &d, &paiement(StylePaiement::Encadre, true, true)).document);
    assert!(!t.contains("Moyen de paiement") && !t.contains("IBAN"), "{t}");

    // Par chèque : à l'ordre de l'entreprise, le numéro au dos du chèque, pas de QR code.
    let fc = facture_emise(&mut conn, client, cheque);
    let n = fc.numero.clone().unwrap();
    let rendu = rendu_avec(&conn, &fc, &paiement(StylePaiement::Encadre, true, false));
    let t = texte(&rendu.document);
    for attendu in ["Moyen de paiement Chèque", "À l'ordre de Atelier du Chêne", &format!("Merci d'indiquer le numéro {n} au dos du chèque.")] {
        assert!(t.contains(attendu), "« {attendu} » absent :\n{t}");
    }
    assert!(!t.contains("dans le libellé du virement") && !t.contains("Scannez"), "{t}");
    assert_eq!(images(&rendu), 0, "pas de QR code pour un chèque");

    // Sans coordonnées bancaires imprimées : le moyen, les conditions et la référence seulement.
    conn.execute("UPDATE parametres_documents SET rib_sur_factures = 0", []).unwrap();
    let t = texte(&rendu_avec(&conn, &f, &paiement(StylePaiement::Encadre, true, false)).document);
    assert!(t.contains("Moyen de paiement Virement") && t.contains(&format!("Référence {numero}")) && !t.contains("IBAN"), "{t}");
}

#[test]
fn qr_code_de_paiement_et_mentions_sous_le_bloc() {
    let (mut conn, client) = base();
    banque_et_cheque(&conn);
    let f = facture_emise(&mut conn, client, 1);
    let penalites = f.mentions.iter().find(|m| m.code == "penalites").expect("mention des pénalités").texte.clone();
    let debut: String = penalites.split_whitespace().take(4).collect::<Vec<_>>().join(" ");
    for style in [StylePaiement::Encadre, StylePaiement::Filet] {
        let rendu = rendu_avec(&conn, &f, &paiement(style, true, true));
        assert_eq!(images(&rendu), 1, "{style:?} : le QR code");
        let t = texte(&rendu.document);
        assert!(t.contains("Scannez avec l'application de votre banque pour payer."), "{style:?} : légende\n{t}");
        // Les mentions de paiement : une seule fois, juste après le bloc (après l'IBAN).
        assert_eq!(t.matches(&debut).count(), 1, "{style:?} : « {debut} » une fois\n{t}");
        assert!(t.find(&debut) > t.find("IBAN FR76"), "{style:?} : mentions après le bloc\n{t}");
        assert!(t.contains("Paiement à réception de la facture."), "{style:?} : l'échéance reste imprimée\n{t}");
    }
    // Sans l'option, ni QR code ni mentions déplacées.
    let rendu = rendu_avec(&conn, &f, &paiement(StylePaiement::Encadre, false, false));
    assert_eq!(images(&rendu), 0);
    // Un brouillon (sans numéro) n'a pas de QR code.
    let l = lignes(&conn);
    let brouillon = repo::creer(&mut conn, SaisieDocument { condition_paiement_id: Some(1), ..facture(client, l) }).unwrap();
    assert_eq!(images(&rendu_avec(&conn, &brouillon, &paiement(StylePaiement::Encadre, true, false))), 0);
}

#[test]
fn courriers_a_la_charte() {
    let (conn, _) = base();
    enregistrer_charte(&conn, SaisieCharte { couleur: "#1d4e89".into(), texte_pied: Some("Artisan RGE".into()) }).unwrap();
    conn.execute("UPDATE societe SET logo = ?1, logo_type = 'image/png' WHERE id = 1", [PNG]).unwrap();
    let h = habillage_charte(&conn, crate::i18n::Langue::Fr).unwrap();
    assert_eq!((h.style.accent.as_str(), h.style.texte_pied.as_deref(), h.style.marge_bas), ("#1d4e89", Some("Artisan RGE"), 26.0));
    let donnees = serde_json::json!({
        "rappel": "Lettre", "filigrane": null, "ligneLegale": "Atelier du Chêne · SIRET 73282932000074",
        "emetteur": { "nom": "Atelier du Chêne", "lignes": ["1 rue du Bois", "69001 Lyon"], "logo": null },
        "destinataire": { "nom": "M. Jean Dupont", "lignes": ["12 rue des Lilas", "69007 Lyon"] },
        "lieuDate": "Lyon, le 11/12/2026", "objet": "Rappel d'échéance",
        "corps": ["Madame, Monsieur,"], "signature": ["La direction"],
    });
    let (pdf, avertissements) = crate::reglements::impression::rendre(&conn, "lettre", donnees, "test/lettre", "2026-12-11", crate::i18n::Langue::Fr).unwrap();
    assert!(pdf.starts_with(b"%PDF-") && avertissements.is_empty(), "{avertissements:?}");
}

/// Échantillons des réglages, pour relecture : `ANVAYA_ECHANTILLONS_DIR=… cargo test echantillons_modeles -- --ignored`.
#[test]
#[ignore]
fn echantillons_modeles() {
    let dossier = std::path::PathBuf::from(std::env::var("ANVAYA_ECHANTILLONS_DIR").expect("ANVAYA_ECHANTILLONS_DIR"));
    std::fs::create_dir_all(&dossier).unwrap();
    let (conn, _) = base();
    // Le logo de l'application, et deux fois comme label, pour juger de la mise en page.
    let logo = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/assets/logo-anvaya.png")).unwrap_or_else(|_| PNG.to_vec());
    conn.execute("UPDATE societe SET logo = ?1, logo_type = 'image/png' WHERE id = 1", [&logo]).unwrap();
    conn.execute("INSERT INTO charte_labels (ordre, nom, contenu, type) VALUES (1, 'A', ?1, 'image/png'), (2, 'B', ?1, 'image/png')", [&logo]).unwrap();
    let charte = SaisieCharte { couleur: "#1d4e89".into(), texte_pied: Some("Artisan certifié RGE · Qualibat 2026".into()) };
    let variantes = [
        ("standard", ReglagesModele::default()),
        ("logo-cote-grand", ReglagesModele { logo_position: PositionLogo::Cote, logo_taille: TailleLogo::Grand, ..Default::default() }),
        ("fenetre-gauche", ReglagesModele { adresse: CoteAdresse::Gauche, ..Default::default() }),
        ("face-a-face", ReglagesModele { adresse: CoteAdresse::Face, ..Default::default() }),
        ("face-a-face-logo-grand", ReglagesModele { adresse: CoteAdresse::Face, logo_taille: TailleLogo::Grand, marges: Marges::Larges, ..Default::default() }),
        ("entete-clair-zebre", ReglagesModele { entete_tableau: EnteteTableau::Clair, zebre: true, ..Default::default() }),
        ("entete-filet-complet", ReglagesModele { entete_tableau: EnteteTableau::Filet, quadrillage: Quadrillage::Complet, titre_couleur: false, ..Default::default() }),
        ("paiement-encadre-qr", paiement(StylePaiement::Encadre, true, true)),
        ("paiement-filet-qr", paiement(StylePaiement::Filet, true, true)),
        ("sobre", ReglagesModele {
            quadrillage: Quadrillage::Aucun,
            colonnes: ColonnesModele { code: false, unite: false, ..Default::default() },
            taille_texte: TailleTexte::Grande,
            marges: Marges::Larges,
            ..Default::default()
        }),
    ];
    for (nom, r) in variantes {
        for t in ["devis", "facture"] {
            let exemple = ExempleApercu { type_document: t.into(), document_id: None };
            let (pdf, _, _) = exemples::apercu(&conn, r.clone(), &charte, &exemple).unwrap();
            std::fs::write(dossier.join(format!("{t}-{nom}.pdf")), pdf).unwrap();
        }
    }
}
