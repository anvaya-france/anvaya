//! Documents de vente dans la langue du document (phase 4c) : rendus en pseudo-langue, chaque
//! texte écrit par anvaya doit sortir encadré de `⟦…⟧`. Les documents sont enregistrés en
//! français (la base refuse la pseudo-langue), puis passés en pseudo-langue en mémoire, mentions
//! recalculées, comme le fait l'émission.

use rusqlite::Connection;
use en16931_formats::zugferd;

use super::tests::texte;
use super::{emetteur, facturx, fichiers, rendre_document};
use crate::clients::model::{SaisieClient, TypeClient};
use crate::db::ouvrir_en_memoire;
use crate::i18n::{pseudo, Langue};
use crate::tiers::adresses::Adresse;
use crate::ventes::model::{DocumentDetail, SaisieLigne};
use crate::ventes::tests::{commande_de_menuiseries, devis, etat, facture, particulier, societe_complete, taux};
use crate::ventes::{repo, transferts, Action, Etat, TypeDocument};

/// Textes configurables (Préférences, taux) vidés : ceux d'anvaya seuls sont vérifiés ici ; les
/// textes configurables ont leur test (`textes_configurables_d_une_facture_en_pseudo_langue`).
fn sans_textes_configurables(conn: &Connection) {
    conn.execute_batch(
        "UPDATE parametres_documents SET penalites_retard = '', escompte = '', mentions_devis = '', mentions_facture = '',
                conditions_generales = '', mention_dechets = '';
         UPDATE taux_tva SET mention = NULL;
         UPDATE societe SET capital = 1000000, forme_juridique = 'SARL', code_ape = '1623Z', telephone = '04 78 00 00 00',
                assurance_nom = 'MAAF Pro', assurance_police = 'DEC-42', mediateur_nom = 'Médiateur du bâtiment';",
    )
    .unwrap();
}

/// Le document relu, passé en pseudo-langue, mentions recalculées dans cette langue.
fn en_pseudo(conn: &Connection, id: i64) -> DocumentDetail {
    let mut d = repo::lire(conn, id).unwrap();
    d.langue = Langue::Pseudo;
    d.mentions = repo::mentions_du_document(conn, &d).unwrap().mentions;
    d
}

/// Le texte sans ce qui est entre `⟦…⟧`.
fn hors_crochets(t: &str) -> String {
    let mut sortie = String::new();
    let mut profondeur = 0;
    for c in t.chars() {
        match c {
            '⟦' => profondeur += 1,
            '⟧' => profondeur -= 1,
            _ if profondeur == 0 => sortie.push(c),
            _ => {}
        }
    }
    sortie
}

/// Libellés français fixes qui ne doivent jamais rester hors des crochets.
const FRANCAIS: &[&str] = &[
    "Devis", "DEVIS", "PROJET", "BROUILLON", "Facture", "FACTURE", "Bon de livraison", "BON DE LIVRAISON", "Total", "TVA ", "Page",
    "Date", "Client", "Désignation", "Qté", "Unité", "PU HT", "Rem.", "valable", "Acompte", "Assurance", "Bon pour accord", "Lieu",
    "N°", "Objet", "au capital", "Tél.", "Votre référence", "Interlocuteur", "Échéance", "Sous-total", "Remise", "Net à payer",
    "Paiement", "Indemnité", "SIREN du client", "Catégorie", "Règlement", "Merci", "Commandé", "Livré", "Reste", "Reçu par le client",
    "offert", "éco-contribution", "attention", "Numéro attribué", "suite", "médiateur", "litige", "Qualification", "HT", "TTC",
];

/// Les libellés attendus sont en pseudo-langue ; hors des crochets, aucun libellé français fixe.
fn verifier(t: &str, attendus: &[&str]) {
    for a in attendus {
        assert!(t.contains(&format!("⟦{a}")), "« ⟦{a} » absent de :\n{t}");
    }
    let reste = hors_crochets(t);
    for f in FRANCAIS {
        assert!(!reste.contains(f), "« {f} » hors des crochets :\n{reste}\n\ntexte complet :\n{t}");
    }
}

fn rendu_texte(conn: &Connection, d: &DocumentDetail) -> String {
    let e = emetteur::du_document(conn, d.id).unwrap();
    texte_pdf(&rendre_document(conn, d, &e).unwrap().document)
}

/// Texte du PDF. Les polices n'ont ni `⟦` ni `⟧` : l'impression les remplace par « ? » (les
/// données du test n'en ont pas) ; on les remet, un « ? » sur deux ouvrant.
fn texte_pdf(doc: &typst_layout::PagedDocument) -> String {
    let mut ouvert = false;
    texte(doc)
        .chars()
        .map(|c| match c {
            '?' => {
                ouvert = !ouvert;
                if ouvert { '⟦' } else { '⟧' }
            }
            c => c,
        })
        .collect::<String>()
        // Le filigrane et les titres de colonnes alignés à droite sont posés en plusieurs morceaux.
        .replace("⟦ ", "⟦")
}

fn client_pro(conn: &mut Connection) -> i64 {
    crate::clients::repo::creer(
        conn,
        SaisieClient {
            type_client: TypeClient::Entreprise,
            raison_sociale: Some("Club de voile du Lac".into()),
            siret: Some(crate::ventes::tests::siret_de_test("Club de voile du Lac")),
            email: Some("club@exemple.fr".into()),
            adresse: Some(Adresse { ligne1: Some("1 rue du Port".into()), code_postal: Some("74000".into()), ville: Some("Annecy".into()), ..Default::default() }),
            ..Default::default()
        },
    )
    .unwrap()
    .id
}

#[test]
fn devis_en_pseudo_langue() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    sans_textes_configurables(&conn);
    let t10 = taux(&conn, 1000);
    let client = particulier(&mut conn, "Dupont", Some(t10));
    let mut s = devis(
        client,
        vec![
            SaisieLigne::libre("Escalier en chêne massif", 1_000, 32_000_000, t10),
            SaisieLigne { remise: 500, ..SaisieLigne::libre("Pose", 8_000, 550_000, t10) },
        ],
    );
    s.objet = Some("Escalier".into());
    s.reference_client = Some("REF-7".into());
    s.date_validite = Some("2027-01-31".into());
    let d = repo::creer(&mut conn, s).unwrap();
    let d = en_pseudo(&conn, d.id);
    assert!(d.mentions.iter().all(|m| m.texte.starts_with('⟦')), "{:?}", d.mentions);
    let t = rendu_texte(&conn, &d);
    verifier(&t, &["DEVIS", "PROJET", "Total HT", "Désignation", "PU HT", "Devis valable jusqu'au", "Date, signature", "Page", "N°", "Objet :"]);
    assert!(t.contains("Escalier en chêne massif") && t.contains("Dupont"), "données du test : {t}");
    // Nom du fichier : le type de document dans la langue du document.
    assert!(fichiers::nom_fichier(&d).starts_with(&pseudo("Devis")), "{}", fichiers::nom_fichier(&d));
}

#[test]
fn facture_emise_en_pseudo_langue_pdf_et_facturx() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    sans_textes_configurables(&conn);
    let t20 = taux(&conn, 2000);
    let client = client_pro(&mut conn);
    let f = repo::creer(
        &mut conn,
        facture(client, vec![SaisieLigne::libre("Table en chêne", 1_000, 9_000_000, t20), SaisieLigne { remise: 1000, ..SaisieLigne::libre("Chaises", 4_000, 1_500_000, t20) }]),
    )
    .unwrap();
    // Brouillon : filigrane et numéro à venir.
    let brouillon = en_pseudo(&conn, f.id);
    let t = rendu_texte(&conn, &brouillon);
    verifier(&t, &["FACTURE", "BROUILLON", "Numéro attribué à l'émission"]);

    // Émission (comme `emission::emettre`) : numéro, mentions et Factur-X dans la langue du document.
    let mut d = brouillon;
    d.numero = Some("F2026-00042".into());
    d.etat = Etat::Emis;
    d.mentions = repo::mentions_du_document(&conn, &d).unwrap().mentions;
    let e = emetteur::actuel(&conn).unwrap();
    let rendu = rendre_document(&conn, &d, &e).unwrap();
    let t = texte_pdf(&rendu.document);
    verifier(&t, &["FACTURE", "Total HT", "Total TTC", "Paiement à réception de la facture", "Indemnité forfaitaire", "SIREN du client", "Rem."]);
    assert!(!t.contains("BROUILLON"));
    let titre = format!("{} F2026-00042", super::donnees::titre(d.langue, &d, &e.societe));
    let pdf = facturx::incorporer(&conn, &d, &e, &rendu.pdf, &titre).unwrap();
    let x = zugferd::extract(&pdf, &zugferd::Limits::default()).unwrap();
    let xml = String::from_utf8(x.xml).unwrap();
    // Notes (mentions, BG-1), conditions de paiement (BT-20), motifs de remise : écrits par anvaya.
    let textes = |balise: &str| -> Vec<String> {
        let (ouvre, ferme) = (format!("<ram:{balise}>"), format!("</ram:{balise}>"));
        xml.split(&ouvre).skip(1).filter_map(|x| x.split(&ferme).next()).map(str::to_string).collect()
    };
    let notes = textes("Content");
    assert!(!notes.is_empty(), "{xml}");
    for n in notes.iter().chain(textes("Reason").iter()) {
        assert!(n.starts_with('⟦'), "texte du Factur-X hors langue du document : {n}\n{xml}");
    }
    assert!(textes("Reason").iter().any(|r| r.starts_with("⟦Remise")), "{xml}");
    let conditions: Vec<String> = xml
        .split("<ram:SpecifiedTradePaymentTerms>")
        .skip(1)
        .filter_map(|x| x.split("</ram:SpecifiedTradePaymentTerms>").next())
        .flat_map(|bloc| bloc.split("<ram:Description>").skip(1).filter_map(|x| x.split("</ram:Description>").next()).map(str::to_string).collect::<Vec<_>>())
        .collect();
    assert!(conditions.iter().all(|c| c.starts_with('⟦')) && !conditions.is_empty(), "{conditions:?}\n{xml}");
    // Les codes ne changent pas.
    assert!(xml.contains("<ram:TypeCode>380</ram:TypeCode>") && xml.contains("<ram:ReasonCode>95</ram:ReasonCode>"), "{xml}");
}

#[test]
fn bloc_paiement_en_pseudo_langue() {
    use super::modeles::{creer, enregistrer, ReglagesModele, SaisieModele, StylePaiement};
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    sans_textes_configurables(&conn);
    conn.execute("INSERT INTO banques (nom, iban, bic, par_defaut, actif) VALUES ('Crédit Agricole', 'FR7630006000011234567890189', 'AGRIFRPP', 1, 1)", [])
        .unwrap();
    // Encadré, QR code et mentions de paiement sous le bloc : le modèle par défaut des factures.
    let reglages = ReglagesModele { paiement: StylePaiement::Encadre, paiement_qr: true, paiement_mentions: true, ..Default::default() };
    let modele = creer(&conn, "Encadré", None).unwrap().id;
    enregistrer(&mut conn, modele, SaisieModele { nom: "Encadré".into(), reglages, defauts: vec!["facture".into()] }).unwrap();
    let t20 = taux(&conn, 2000);
    let client = client_pro(&mut conn);
    let f = repo::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Table en chêne", 1_000, 9_000_000, t20)])).unwrap();
    let mut d = en_pseudo(&conn, f.id);
    d.numero = Some("F2026-00042".into());
    d.etat = Etat::Emis;
    d.mentions = repo::mentions_du_document(&conn, &d).unwrap().mentions;
    let rendu = rendre_document(&conn, &d, &emetteur::actuel(&conn).unwrap()).unwrap();
    let t = texte_pdf(&rendu.document);
    verifier(
        &t,
        &["Paiement", "Moyen de paiement", "Virement", "Titulaire du compte", "Banque", "Référence", "Merci d'indiquer le numéro F2026-00042", "Scannez avec", "Indemnité forfaitaire"],
    );
    assert!(t.contains("IBAN FR76 3000") && t.contains("BIC AGRIFRPP"), "sigles et coordonnées tels quels : {t}");
}

#[test]
fn bon_de_livraison_en_pseudo_langue() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    sans_textes_configurables(&conn);
    let c = commande_de_menuiseries(&mut conn);
    let b = transferts::transformer(&mut conn, c.id, TypeDocument::BonLivraison).unwrap();
    let b = etat(&mut conn, b.id, Action::Valider).unwrap();
    let d = en_pseudo(&conn, b.id);
    let t = rendu_texte(&conn, &d);
    verifier(&t, &["BON DE LIVRAISON", "Commandé", "Livré", "Reste", "Reçu par le client", "Commande"]);
    assert!(t.contains("Plinthe") && t.contains("Club de voile du Lac"), "{t}");
}

#[test]
fn email_d_une_facture_en_pseudo_langue() {
    crate::email::coffre::pour_les_tests();
    let mut conn = ouvrir_en_memoire();
    let base = crate::email::tests::chemin("langue-4c");
    societe_complete(&conn);
    crate::email::tests::regler(&conn, &base, 2525);
    let t20 = taux(&conn, 2000);
    let client = crate::clients::repo::creer(
        &mut conn,
        SaisieClient {
            nom: Some("Durand".into()),
            civilite: Some(crate::tiers::Civilite::Madame),
            email: Some("durand@exemple.fr".into()),
            adresse: Some(Adresse { ligne1: Some("3 rue Neuve".into()), code_postal: Some("69002".into()), ville: Some("Lyon".into()), ..Default::default() }),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    let f = repo::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Table en chêne", 1_000, 9_000_000, t20)])).unwrap();
    let mut d = repo::lire(&conn, f.id).unwrap();
    d.langue = Langue::Pseudo;
    d.numero = Some("F2026-00042".into());

    // Modèle enregistré, sans traduction : son français (encadré en pseudo-langue), ses variables
    // dans la langue du document.
    let modele = crate::email::modeles::enregistrer(
        &mut conn,
        crate::email::modeles::ModeleEmail {
            nom: "Variables".into(),
            type_document: Some("facture".into()),
            objet: "{type_document} {numero}".into(),
            corps: "{formule}\n{echeance}\n{net_a_payer}\n{date}".into(),
            actif: true,
            ..Default::default()
        },
    )
    .unwrap();
    let prep = crate::email::envoi::preparer_document(&conn, &base, &d, Some(modele)).unwrap();
    let modele_pseudo = |texte: &str, valeurs: &[(&str, String)]| {
        let valeurs: std::collections::HashMap<&str, String> = valeurs.iter().cloned().collect();
        crate::email::modeles::resoudre(&pseudo(texte), &valeurs)
    };
    assert_eq!(
        prep.objet,
        modele_pseudo("{type_document} {numero}", &[("type_document", pseudo("facture")), ("numero", "F2026-00042".into())]),
        "titre en minuscule dans la langue du document"
    );
    let lignes: Vec<&str> = prep.corps.lines().collect();
    assert_eq!(lignes[0], format!("⟦{}", crate::i18n::formater(&pseudo("Bonjour Madame {nom},"), &[("nom", &"Durand")])));
    assert_eq!(lignes[1], pseudo("jour de réception de la facture"));
    assert_eq!(lignes[2], crate::commun::format::euros(Langue::Pseudo, d.totaux.net_a_payer));
    // Pièce jointe : le type de document dans la langue du document (en ASCII).
    assert!(prep.piece_jointe.starts_with("-Facture") && prep.piece_jointe.contains("F2026-00042 - Durand"), "{}", prep.piece_jointe);

    // Sans modèle : objet et corps par défaut dans la langue du document.
    conn.execute("DELETE FROM modeles_email WHERE type_document = 'facture'", []).unwrap();
    let prep = crate::email::envoi::preparer_document(&conn, &base, &d, None).unwrap();
    assert_eq!(prep.objet, format!("{} F2026-00042", pseudo("Facture")));
    assert!(prep.corps.starts_with("⟦Bonjour Madame Durand,"), "{}", prep.corps);
    // Sans civilité : « Madame, Monsieur, ».
    conn.execute("UPDATE clients SET civilite = NULL", []).unwrap();
    let prep = crate::email::envoi::preparer_document(&conn, &base, &d, None).unwrap();
    assert!(prep.corps.starts_with(&pseudo("Madame, Monsieur,")), "{}", prep.corps);
    // Le français ne change pas.
    assert_eq!(crate::email::envoi::formule_civilite(Langue::Fr, "M. et Mme", "Roux").as_deref(), Some("Bonjour Monsieur et Madame Roux,"));
    assert_eq!(crate::email::envoi::formule_sans_nom(Langue::Fr), "Madame, Monsieur,");
}

/// Textes écrits dans les lignes à leur création : acompte, déduction, unités offertes.
#[test]
fn lignes_creees_dans_la_langue_du_document() {
    use crate::ventes::rattachement::{designation_offerte, designation_offerte_detachee};
    assert_eq!(designation_offerte(Langue::Fr, 1000), "dont 1 offert");
    assert_eq!(designation_offerte(Langue::Fr, 2500), "dont 2,5 offerts");
    assert_eq!(designation_offerte(Langue::Pseudo, 2000), crate::i18n::formater(&pseudo("dont {quantite} offerts"), &[("quantite", &"2")]));
    assert_eq!(designation_offerte_detachee(Langue::Fr, "Vis\nboîte", 1000), "Vis - 1 offert");
    assert!(designation_offerte_detachee(Langue::Pseudo, "", 3000).starts_with("⟦Unités offertes - 3 offerts"));

    let mut conn = ouvrir_en_memoire();
    let d = crate::ventes::tests::devis_tilleuls(&mut conn);
    let fr = crate::ventes::facturation::lignes_acompte(Langue::Fr, &d, Some(3000), None).unwrap();
    assert!(fr[0].designation.starts_with(&format!("Acompte de 30 % sur devis {} (", d.numero.as_deref().unwrap())), "{}", fr[0].designation);
    let qps = crate::ventes::facturation::lignes_acompte(Langue::Pseudo, &d, Some(3000), None).unwrap();
    assert!(qps.iter().all(|l| l.designation.starts_with("⟦Acompte de 30 % sur devis")), "{:?}", qps.iter().map(|l| &l.designation).collect::<Vec<_>>());
    let sans = crate::ventes::facturation::lignes_acompte(Langue::Pseudo, &d, None, Some(10_000)).unwrap();
    assert!(sans[0].designation.starts_with("⟦Acompte sur devis"), "{}", sans[0].designation);
}

/// Les mentions figées d'un document émis ne changent pas avec sa langue.
#[test]
fn mentions_figees_inchangees() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Martin", Some(t20));
    let f = repo::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Table", 1_000, 9_000_000, t20)])).unwrap();
    let f = crate::ventes::tests::emettre(&mut conn, f.id).unwrap();
    assert!(f.mentions_figees && f.mentions.iter().all(|m| !m.texte.contains('⟦')));
    let mut relue = repo::lire(&conn, f.id).unwrap();
    relue.langue = Langue::Pseudo;
    assert_eq!(relue.mentions, f.mentions, "lues depuis le JSON figé");
}

/// Textes configurables (étape 4d) d'une facture en pseudo-langue : mention du taux de TVA,
/// pénalités, escompte, mentions de facture, CGV et pied de la charte dans le PDF ; modèle
/// d'e-mail et signature dans l'e-mail. Sans traduction enregistrée, la pseudo-langue encadre
/// le français : chaque texte passe bien par `commun::textes::traduit`.
#[test]
fn textes_configurables_d_une_facture_en_pseudo_langue() {
    crate::email::coffre::pour_les_tests();
    let mut conn = ouvrir_en_memoire();
    let base = crate::email::tests::chemin("textes-4d");
    societe_complete(&conn);
    crate::email::tests::regler(&conn, &base, 2526);
    let t20 = taux(&conn, 2000);
    conn.execute_batch(&format!(
        "UPDATE parametres_documents SET penalites_retard = 'Pénalités au taux légal majoré.', escompte = 'Aucun escompte consenti.',
                mentions_facture = 'Merci de votre confiance.', conditions_generales = 'Conditions générales : travaux garantis un an.',
                cgv_facture = 1;
         UPDATE taux_tva SET mention = 'Mention propre au taux normal.' WHERE id = {t20};
         UPDATE charte_impression SET texte_pied = 'Artisan certifié du bois' WHERE id = 1;"
    ))
    .unwrap();
    let client = client_pro(&mut conn);
    let f = repo::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Table en chêne", 1_000, 9_000_000, t20)])).unwrap();
    let mut d = en_pseudo(&conn, f.id);
    d.numero = Some("F2026-00042".into());
    d.etat = Etat::Emis;
    d.mentions = repo::mentions_du_document(&conn, &d).unwrap().mentions;
    for texte in ["Pénalités au taux légal majoré.", "Aucun escompte consenti.", "Merci de votre confiance.", "Mention propre au taux normal."] {
        assert!(d.mentions.iter().any(|m| m.texte == pseudo(texte)), "« {texte} » absent des mentions : {:?}", d.mentions);
    }

    // Le PDF : mentions, CGV et pied de la charte.
    let e = emetteur::actuel(&conn).unwrap();
    let rendu = rendre_document(&conn, &d, &e).unwrap();
    let t = texte_pdf(&rendu.document);
    verifier(
        &t,
        &[
            "FACTURE", "Pénalités au taux légal", "Aucun escompte", "Merci de votre confiance", "Mention propre au taux", "Conditions générales : travaux",
            "Artisan certifié du bois",
        ],
    );
    // Factur-X : les notes (pénalités, escompte, mentions) dans la langue du document.
    let titre = format!("{} F2026-00042", super::donnees::titre(d.langue, &d, &e.societe));
    let pdf = facturx::incorporer(&conn, &d, &e, &rendu.pdf, &titre).unwrap();
    let xml = String::from_utf8(zugferd::extract(&pdf, &zugferd::Limits::default()).unwrap().xml).unwrap();
    for texte in ["Pénalités au taux légal majoré.", "Aucun escompte consenti."] {
        assert!(xml.contains(&format!("<ram:Content>{}</ram:Content>", pseudo(texte))), "{texte}\n{xml}");
    }

    // L'e-mail : le modèle et la signature (`L'équipe de {entreprise}`).
    let modele = crate::email::modeles::enregistrer(
        &mut conn,
        crate::email::modeles::ModeleEmail {
            nom: "Envoi".into(),
            type_document: Some("facture".into()),
            objet: "Votre facture {numero}".into(),
            corps: "{formule}\n\nVeuillez trouver votre facture ci-jointe.\n\n{signature}".into(),
            actif: true,
            ..Default::default()
        },
    )
    .unwrap();
    let prep = crate::email::envoi::preparer_document(&conn, &base, &d, Some(modele)).unwrap();
    assert!(prep.objet.starts_with("⟦Votre facture F2026-00042·") && prep.objet.ends_with('⟧'), "{}", prep.objet);
    assert!(prep.corps.starts_with("⟦⟦Madame, Monsieur,") && prep.corps.contains("⟦L'équipe de Atelier du Chêne"), "{}", prep.corps);
    let hors = hors_crochets(&prep.corps) + &hors_crochets(&prep.objet);
    assert!(!hors.chars().any(char::is_alphabetic), "hors de la langue du document : {hors}");
    // Sans modèle : la signature aussi.
    conn.execute("DELETE FROM modeles_email WHERE type_document = 'facture'", []).unwrap();
    let prep = crate::email::envoi::preparer_document(&conn, &base, &d, None).unwrap();
    assert!(prep.corps.ends_with(&crate::email::modeles::resoudre(&pseudo("L'équipe de {entreprise}"), &std::collections::HashMap::from([("entreprise", e.societe.nom_commercial.clone().unwrap_or_else(|| e.nom_legal.clone()))]))), "{}", prep.corps);

    // Le pied de la charte des courriers (lettres de relance, relevés, reçus).
    let h = super::modeles::habillage_charte(&conn, Langue::Pseudo).unwrap();
    assert_eq!(h.style.texte_pied, Some(pseudo("Artisan certifié du bois")));
    assert_eq!(super::modeles::habillage_charte(&conn, Langue::Fr).unwrap().style.texte_pied.as_deref(), Some("Artisan certifié du bois"));
}

/// Textes copiés sur un document à l'enregistrement (condition de paiement, libellé du taux de
/// TVA, gestion des déchets) : dans la langue du document, depuis les traductions enregistrées ;
/// en français sans traduction ou pour un document en français.
#[test]
fn textes_copies_dans_la_langue_du_document() {
    use crate::commun::textes::{self, TexteTraduit};
    let t = |champ: &str, langue: &str, texte: &str| TexteTraduit { champ: champ.into(), langue: langue.into(), texte: texte.into() };
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    conn.execute("UPDATE societe SET activite = 'travaux' WHERE id = 1", []).unwrap();
    conn.execute("UPDATE parametres_documents SET mention_dechets = 'Évacuation en déchèterie professionnelle.' WHERE id = 1", []).unwrap();
    let t20 = taux(&conn, 2000);
    let (condition, libelle_fr): (i64, String) = conn.query_row("SELECT id, libelle FROM conditions_paiement ORDER BY id LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    let libelle_taux: String = conn.query_row("SELECT libelle FROM taux_tva WHERE id = ?1", [t20], |r| r.get(0)).unwrap();
    textes::enregistrer(&mut conn, "conditions_paiement", condition, vec![t("libelle", "en-GB", "Payment terms in English")]).unwrap();
    textes::enregistrer(&mut conn, "taux_tva", t20, vec![t("libelle", "en-GB", "Standard VAT")]).unwrap();
    textes::enregistrer(&mut conn, "parametres_documents", 1, vec![t("mention_dechets", "es-ES", "Retirada a un punto limpio.")]).unwrap();
    let client = client_pro(&mut conn);

    let creer = |conn: &mut Connection, langue: Langue| {
        let mut s = facture(client, vec![SaisieLigne::libre("Table en chêne", 1_000, 9_000_000, t20)]);
        s.condition_paiement_id = Some(condition);
        s.langue = langue;
        repo::creer(conn, s).unwrap()
    };
    let anglais = creer(&mut conn, Langue::EnGb);
    assert_eq!(anglais.condition_paiement.as_deref(), Some("Payment terms in English"));
    assert_eq!(anglais.tva[0].libelle.as_deref(), Some("Standard VAT"));
    // Espagnol sans traduction : le français.
    let espagnol = creer(&mut conn, Langue::EsEs);
    assert_eq!(espagnol.condition_paiement.as_deref(), Some(libelle_fr.as_str()));
    assert_eq!(espagnol.tva[0].libelle.as_deref(), Some(libelle_taux.as_str()));
    // Le français ne change pas.
    let francais = creer(&mut conn, Langue::Fr);
    assert_eq!(francais.condition_paiement.as_deref(), Some(libelle_fr.as_str()));
    assert_eq!(francais.tva[0].libelle.as_deref(), Some(libelle_taux.as_str()));

    // Gestion des déchets proposée sur un nouveau devis : dans la langue du client.
    let s = repo::nouveau(&conn, TypeDocument::Devis, Some(client), None).unwrap();
    assert_eq!(s.gestion_dechets.as_deref(), Some("Évacuation en déchèterie professionnelle."));
    conn.execute("UPDATE clients SET langue = 'es-ES' WHERE id = ?1", [client]).unwrap();
    let s = repo::nouveau(&conn, TypeDocument::Devis, Some(client), None).unwrap();
    assert_eq!((s.langue, s.gestion_dechets.as_deref()), (Langue::EsEs, Some("Retirada a un punto limpio.")));
}
