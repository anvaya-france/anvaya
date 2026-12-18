//! Tests des documents d'achat : demandes de prix, commandes fournisseurs, prix du fournisseur,
//! « Commander aux fournisseurs » depuis un devis, impression (7A) ; réceptions, reste à
//! recevoir, achats suivis depuis la vente (7B) ; factures et avoirs fournisseurs (7C) ;
//! paiements, compte fournisseur et virements SEPA (7D).

use rusqlite::Connection;

use super::model::{ChoixCommande, DemandeCommandes, DocumentAchat, EtatReception, SaisieAchat, SaisieLigneAchat};
use super::model::{SaisieAffectationFournisseur, SaisieImputationAvoir, SaisiePaiement, SaisieRemboursement, SaisieVirement};
use super::{envoi, factures, impression, paiements, repo, sepa, suivi, transferts, ActionAchat, EtatAchat, LieuLivraison, TypeAchat};
use crate::commun::calcul::TypeLigne;
use crate::db::ouvrir_en_memoire;
use crate::fournisseurs::model::SaisieFournisseur;
use crate::tiers::adresses::Adresse;
use crate::tiers::contacts::Contact;
use crate::ventes::model::SaisieLigne;
use crate::ventes::repo::aujourd_hui;
use crate::ventes::tests::{devis, etat, particulier, societe_complete, taux};
use crate::ventes::Action;

fn fournisseur(conn: &mut Connection, nom: &str) -> i64 {
    crate::fournisseurs::repo::creer(
        conn,
        SaisieFournisseur {
            raison_sociale: Some(nom.into()),
            email: Some("commandes@exemple.fr".into()),
            adresse: Some(Adresse { ligne1: Some("Zone artisanale".into()), code_postal: Some("39300".into()), ville: Some("Champagnole".into()), ..Default::default() }),
            contacts: vec![Contact { nom: Some("Roux".into()), prenom: Some("Anne".into()), email: Some("anne.roux@exemple.fr".into()), principal: true, ..Default::default() }],
            notre_numero_client: Some("CL-4521".into()),
            ..Default::default()
        },
    )
    .unwrap()
    .id
}

fn article(conn: &Connection, code: &str) -> i64 {
    conn.query_row("SELECT id FROM articles WHERE code = ?1", [code], |r| r.get(0)).unwrap()
}

fn prix_fournisseur(conn: &Connection, article: i64, fournisseur: i64, prix: i64, remise: i64, conditionnement: Option<i64>, principal: bool) {
    conn.execute(
        "INSERT INTO articles_fournisseurs (article_id, fournisseur_id, reference, prix_achat, remise, conditionnement, principal)
         VALUES (?1, ?2, 'REF-' || ?1, ?3, ?4, ?5, ?6)",
        rusqlite::params![article, fournisseur, prix, remise, conditionnement, principal],
    )
    .unwrap();
}

fn saisie(type_document: TypeAchat, fournisseur: i64, lignes: Vec<SaisieLigneAchat>) -> SaisieAchat {
    SaisieAchat { type_document, fournisseur_id: Some(fournisseur), date: aujourd_hui(), lignes, ..Default::default() }
}

/// Le document tel que le formulaire le renverrait (pour le modifier).
fn saisie_de(d: &DocumentAchat) -> SaisieAchat {
    SaisieAchat {
        type_document: d.type_document,
        fournisseur_id: Some(d.fournisseur_id),
        date: d.date.clone(),
        contact_id: d.contact_id,
        objet: d.objet.clone(),
        reference_fournisseur: d.reference_fournisseur.clone(),
        date_livraison: d.date_livraison.clone(),
        lieu_livraison: d.lieu_livraison,
        adresse_livraison: d.adresse_livraison.clone(),
        numero_fournisseur: d.numero_fournisseur.clone(),
        date_reception: d.date_reception.clone(),
        date_echeance: d.date_echeance.clone(),
        lignes: d
            .lignes
            .iter()
            .map(|l| SaisieLigneAchat {
                id: Some(l.id),
                type_ligne: l.type_ligne,
                article_id: l.article_id,
                code: l.code.clone(),
                designation: l.designation.clone(),
                unite: l.unite.clone(),
                nature: l.nature.clone(),
                quantite: l.quantite,
                prix_unitaire: l.prix_unitaire,
                remise: l.remise,
                taux_tva_id: l.taux_tva_id,
                montant: l.montant,
                compte_achat: l.compte_achat.clone(),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

fn base() -> Connection {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    conn
}

#[test]
fn demande_de_prix_acceptee_devient_commande() {
    let mut conn = base();
    let scierie = fournisseur(&mut conn, "Scierie du Jura");
    let t20 = taux(&conn, 2000);
    let parquet = article(&conn, "PAR-CHE-14");
    let lignes = vec![
        SaisieLigneAchat { type_ligne: TypeLigne::Article, article_id: Some(parquet), quantite: 20_000, ..SaisieLigneAchat::libre("Parquet chêne 14 mm", 20_000, 0, t20) },
        SaisieLigneAchat::libre("Livraison sur chantier", 1_000, 0, t20),
    ];
    let dp = repo::creer(&mut conn, saisie(TypeAchat::DemandePrix, scierie, lignes)).unwrap();
    let annee = &aujourd_hui()[0..4];
    assert_eq!(dp.numero.as_deref(), Some(format!("DP{annee}-0001").as_str()));
    assert_eq!((dp.etat, dp.fournisseur_nom.as_str(), dp.contact.as_deref()), (EtatAchat::Brouillon, "Scierie du Jura", Some("Anne Roux")));
    assert_eq!(dp.notre_numero_client.as_deref(), Some("CL-4521"));
    assert!(dp.adresse_livraison.as_deref().unwrap().contains("Atelier du Chêne"), "livraison à l'entreprise par défaut");
    // Une demande de prix s'imprime sans prix.
    let donnees = impression::donnees(&conn, &dp).unwrap();
    assert!(!donnees.colonnes.prix && donnees.totaux.is_empty());
    assert!(impression::pdf(&conn, dp.id).unwrap().octets.starts_with(b"%PDF-"));

    assert!(transferts::accepter_demande(&mut conn, dp.id).is_err(), "pas encore envoyée");
    let dp = repo::changer_etat(&mut conn, dp.id, ActionAchat::MarquerEnvoyee, None).unwrap();
    assert!(dp.envoye_le.is_some() && !dp.actions.contains(&ActionAchat::Modifier));
    let cf = transferts::accepter_demande(&mut conn, dp.id).unwrap();
    assert_eq!((cf.type_document, cf.etat, cf.lignes.len()), (TypeAchat::CommandeFournisseur, EtatAchat::Brouillon, 2));
    assert_eq!(cf.lignes[0].ligne_source_id, Some(dp.lignes[0].id));
    assert_eq!(cf.liens.iter().map(|l| (l.sens.as_str(), l.id)).collect::<Vec<_>>(), [("source", dp.id)]);
    let dp = repo::lire(&conn, dp.id).unwrap();
    assert_eq!((dp.etat, dp.actions.as_slice()), (EtatAchat::Acceptee, [ActionAchat::Dupliquer].as_slice()));
    assert!(repo::supprimer(&mut conn, dp.id).is_err());
}

#[test]
fn commande_lignes_etats_et_suppression() {
    let mut conn = base();
    let quincaillerie = fournisseur(&mut conn, "Quincaillerie Bois");
    let t20 = taux(&conn, 2000);
    let mut lignes = vec![SaisieLigneAchat::libre("Vis inox 5×50", 4_000, 125_000, t20), SaisieLigneAchat::libre("Colle", 1_000, 99_000, t20)];
    lignes[0].remise = 1000;
    let cf = repo::creer(&mut conn, saisie(TypeAchat::CommandeFournisseur, quincaillerie, lignes)).unwrap();
    // 4 × 12,50 € − 10 % = 45,00 € ; 9,90 € ; TVA 20 % sur 54,90 €.
    assert_eq!((cf.total_ht, cf.total_tva, cf.total_ttc), (5_490, 1_098, 6_588));
    assert_eq!(cf.tva.len(), 1);
    // Modifiée : la ligne gardée garde son identifiant, la ligne retirée disparaît.
    let mut s = saisie(TypeAchat::CommandeFournisseur, quincaillerie, vec![SaisieLigneAchat { id: Some(cf.lignes[0].id), ..SaisieLigneAchat::libre("Vis inox 5×50", 6_000, 125_000, t20) }]);
    s.lieu_livraison = LieuLivraison::Autre;
    assert!(repo::modifier(&mut conn, cf.id, s.clone()).is_err(), "une autre adresse demande l'adresse");
    s.adresse_livraison = Some("Chantier Dupont\n12 rue des Lilas\n69007 Lyon".into());
    let cf = repo::modifier(&mut conn, cf.id, s).unwrap();
    assert_eq!((cf.lignes.len(), cf.lignes[0].id, cf.total_ht), (1, cf.lignes[0].id, 7_500));
    assert!(cf.adresse_livraison.as_deref().unwrap().starts_with("Chantier Dupont"));
    // Contrôles des lignes.
    let vide = SaisieLigneAchat::libre("", 1_000, 100, t20);
    assert!(repo::creer(&mut conn, saisie(TypeAchat::CommandeFournisseur, quincaillerie, vec![vide])).is_err());
    let sans_tva = SaisieLigneAchat { taux_tva_id: None, ..SaisieLigneAchat::libre("Colle", 1_000, 100, t20) };
    assert!(repo::creer(&mut conn, saisie(TypeAchat::CommandeFournisseur, quincaillerie, vec![sans_tva])).is_err());

    // États : envoyée, rouverte, clôturée avec un motif ; dupliquée.
    let cf = repo::changer_etat(&mut conn, cf.id, ActionAchat::MarquerEnvoyee, None).unwrap();
    assert!(repo::modifier(&mut conn, cf.id, saisie(TypeAchat::CommandeFournisseur, quincaillerie, vec![])).is_err());
    let cf = repo::changer_etat(&mut conn, cf.id, ActionAchat::Rouvrir, None).unwrap();
    assert_eq!(cf.etat, EtatAchat::Brouillon);
    assert!(repo::changer_etat(&mut conn, cf.id, ActionAchat::Cloturer, None).is_err(), "pas en brouillon");
    repo::changer_etat(&mut conn, cf.id, ActionAchat::MarquerEnvoyee, None).unwrap();
    let cf = repo::changer_etat(&mut conn, cf.id, ActionAchat::Cloturer, Some("Reste abandonné".into())).unwrap();
    assert_eq!((cf.etat, cf.motif.as_deref()), (EtatAchat::Cloturee, Some("Reste abandonné")));
    let copie = transferts::dupliquer(&mut conn, cf.id).unwrap();
    assert_eq!((copie.etat, copie.lignes.len()), (EtatAchat::Brouillon, 1));
    assert_ne!(copie.numero, cf.numero);
    assert_eq!(repo::lister(&conn, TypeAchat::CommandeFournisseur).unwrap().len(), 2);

    // Un brouillon se supprime ; pas un document déjà envoyé (fichier archivé).
    let brouillon = repo::creer(&mut conn, saisie(TypeAchat::CommandeFournisseur, quincaillerie, vec![SaisieLigneAchat::libre("Colle", 1_000, 99_000, t20)])).unwrap();
    {
        let tx = conn.transaction().unwrap();
        envoi::archiver(&tx, copie.id, "envoi", "Commande.pdf", "application/pdf", b"%PDF-1.7").unwrap();
        tx.commit().unwrap();
    }
    assert!(!repo::lire(&conn, copie.id).unwrap().actions.contains(&ActionAchat::Supprimer));
    assert!(conn.execute("DELETE FROM documents_achat WHERE id = ?1", [copie.id]).is_err(), "fichier archivé");
    assert!(conn.execute("UPDATE documents_achat_fichiers SET nom_fichier = 'x'", []).is_err());
    repo::supprimer(&mut conn, brouillon.id).unwrap();
    assert!(repo::lire(&conn, brouillon.id).is_err());
}

#[test]
fn commande_imprimee_et_email_prepare() {
    crate::email::coffre::pour_les_tests();
    let mut conn = base();
    let quincaillerie = fournisseur(&mut conn, "Quincaillerie Bois");
    let t20 = taux(&conn, 2000);
    let ligne = SaisieLigneAchat { code: Some("QB-VIS550".into()), ..SaisieLigneAchat::libre("Vis inox 5×50", 4_000, 125_000, t20) };
    let mut s = saisie(TypeAchat::CommandeFournisseur, quincaillerie, vec![ligne]);
    s.reference_fournisseur = Some("Offre 88".into());
    s.lieu_livraison = LieuLivraison::Autre;
    s.adresse_livraison = Some("Chantier Dupont\n12 rue des Lilas\n69007 Lyon".into());
    let cf = repo::creer(&mut conn, s).unwrap();

    // Une commande s'imprime avec ses prix, la référence du fournisseur et le lieu de livraison.
    let d = impression::donnees(&conn, &cf).unwrap();
    assert!(d.colonnes.prix && d.colonnes.code);
    assert_eq!((d.lignes[0].code.as_str(), d.totaux.len()), ("QB-VIS550", 3));
    assert!(d.totaux[2].fort && d.totaux[2].montant.contains("60,00"), "{}", d.totaux[2].montant);
    assert_eq!(d.destinataire.attention.as_deref(), Some("À l'attention de Anne Roux"));
    let refs: Vec<(&str, &str)> = d.references.iter().map(|r| (r.libelle.as_str(), r.valeur.as_str())).collect();
    assert_eq!(refs, [("Notre n° client", "CL-4521"), ("Votre référence", "Offre 88")]);
    assert_eq!(d.chantier.as_deref().map(|l| l[0].as_str()), Some("Chantier Dupont"));
    assert!(impression::pdf(&conn, cf.id).unwrap().octets.starts_with(b"%PDF-"));

    // Email : au contact de la commande, modèle « Commande fournisseur », l'adresse du fournisseur proposée.
    let prep = envoi::preparer(&conn, std::path::Path::new("C:/test/achats.db"), cf.id, None).unwrap();
    assert_eq!(prep.a, "anne.roux@exemple.fr");
    let numero = cf.numero.clone().unwrap();
    assert!(prep.objet.starts_with(&format!("Commande {numero}")), "{}", prep.objet);
    assert!(prep.suggestions.iter().any(|x| x.email == "commandes@exemple.fr"));
    assert!(prep.piece_jointe.contains(&numero), "{}", prep.piece_jointe);
}

#[test]
fn prix_et_tva_du_fournisseur() {
    let mut conn = base();
    let scierie = fournisseur(&mut conn, "Scierie du Jura");
    let negoce = fournisseur(&mut conn, "Négoce Bois");
    let parquet = article(&conn, "PAR-CHE-14");
    prix_fournisseur(&conn, parquet, scierie, 420_000, 1000, Some(2_000), true);
    let p = repo::preparer_ligne(&conn, Some(scierie), parquet).unwrap();
    assert_eq!((p.code.as_deref(), p.prix_unitaire, p.remise, p.conditionnement, p.prix_du_fournisseur), (Some(format!("REF-{parquet}").as_str()), 420_000, 1000, Some(2_000), true));
    // Le taux d'achat est le taux par défaut, pas le taux de vente de l'article.
    assert_eq!(p.taux_tva, 2000);
    // Un fournisseur qui ne le vend pas : le prix d'achat de l'article, sa référence.
    let q = repo::preparer_ligne(&conn, Some(negoce), parquet).unwrap();
    assert_eq!((q.code.as_deref(), q.remise, q.prix_du_fournisseur), (Some("PAR-CHE-14"), 0, false));
}

#[test]
fn commander_aux_fournisseurs_depuis_un_devis() {
    let mut conn = base();
    let t10 = taux(&conn, 1000);
    let scierie = fournisseur(&mut conn, "Scierie du Jura");
    let droguerie = fournisseur(&mut conn, "Droguerie Centrale");
    let (parquet, colle, ouvrage, pose) = (article(&conn, "PAR-CHE-14"), article(&conn, "COL-PAR"), article(&conn, "OUV-PARQ"), article(&conn, "MO-POSE"));
    prix_fournisseur(&conn, parquet, scierie, 420_000, 0, Some(2_000), true);
    prix_fournisseur(&conn, colle, droguerie, 90_000, 0, None, true);
    let client = particulier(&mut conn, "Dupont", Some(t10));
    let ligne = |a: i64, q: i64, nom: &str| SaisieLigne { type_ligne: TypeLigne::Article, article_id: Some(a), ..SaisieLigne::libre(nom, q, 450_000, t10) };
    let d = crate::ventes::repo::creer(
        &mut conn,
        devis(client, vec![ligne(ouvrage, 20_000, "Parquet posé"), ligne(parquet, 5_000, "Parquet en plus"), ligne(pose, 2_000, "Pose")]),
    )
    .unwrap();
    assert!(transferts::proposer_commandes(&conn, d.id).is_err(), "un devis non accepté");
    etat(&mut conn, d.id, Action::Finaliser).unwrap();
    let d = etat(&mut conn, d.id, Action::Accepter).unwrap();

    let p = transferts::proposer_commandes(&conn, d.id).unwrap();
    let vue: Vec<(&str, i64, i64, Option<i64>)> = p.lignes.iter().map(|l| (l.code.as_str(), l.quantite_vendue, l.quantite_proposee, l.fournisseur_id)).collect();
    // Ouvrage de 20 m² : 21,6 m² de parquet (perte de 8 %), arrondis à 22 m² (conditionnement
    // 2 m²), et 24 kg de colle ; 5 m² de parquet en plus, arrondis à 6 m² ; la pose
    // (main-d'œuvre) ne se commande pas.
    assert_eq!(vue, [("PAR-CHE-14", 21_600, 22_000, Some(scierie)), ("COL-PAR", 24_000, 24_000, Some(droguerie)), ("PAR-CHE-14", 5_000, 6_000, Some(scierie))]);
    assert_eq!(p.lignes[0].ouvrage.as_deref(), Some("Parquet posé"));
    assert!(p.adresse_chantier.as_deref().is_some_and(|a| a.contains("Lilas")), "le chantier du devis");

    let choix: Vec<ChoixCommande> = p
        .lignes
        .iter()
        .map(|l| ChoixCommande { ligne_vente_id: l.ligne_vente_id, article_id: l.article_id, fournisseur_id: l.fournisseur_id.unwrap(), quantite: l.quantite_proposee })
        .collect();
    let vide = DemandeCommandes { document_vente_id: d.id, lieu_livraison: LieuLivraison::Chantier, date_livraison: None, lignes: vec![] };
    assert!(transferts::creer_commandes(&mut conn, vide).is_err());
    let commandes = transferts::creer_commandes(&mut conn, DemandeCommandes { document_vente_id: d.id, lieu_livraison: LieuLivraison::Chantier, date_livraison: None, lignes: choix }).unwrap();
    assert_eq!(commandes.iter().map(|c| c.fournisseur_id).collect::<Vec<_>>(), [scierie, droguerie]);
    assert!(commandes.iter().all(|c| c.origine_vente == d.numero));
    let a = repo::lire(&conn, commandes[0].id).unwrap();
    assert_eq!((a.lignes.len(), a.document_vente_id, a.lignes[0].prix_unitaire), (2, Some(d.id), 420_000));
    assert!(a.lignes.iter().all(|l| l.ligne_vente_id.is_some()));
    assert_eq!((a.lieu_livraison, a.adresse_livraison.as_deref().is_some_and(|x| x.contains("Lilas"))), (LieuLivraison::Chantier, true));
    assert_eq!(transferts::commandes_du_document_vente(&conn, d.id).unwrap().len(), 2);

    // Tout est commandé ; une commande annulée rend ses lignes à commander.
    let p = transferts::proposer_commandes(&conn, d.id).unwrap();
    assert!(p.lignes.is_empty() && p.avertissements[0].contains("Rien à commander"), "{:?}", p.avertissements);
    repo::changer_etat(&mut conn, a.id, ActionAchat::MarquerEnvoyee, None).unwrap();
    repo::changer_etat(&mut conn, a.id, ActionAchat::Annuler, Some("Fournisseur en rupture".into())).unwrap();
    assert_eq!(transferts::proposer_commandes(&conn, d.id).unwrap().lignes.len(), 2);
}

#[test]
fn receptions_partielles_depassement_et_cloture() {
    let mut conn = base();
    let quincaillerie = fournisseur(&mut conn, "Quincaillerie Bois");
    let t20 = taux(&conn, 2000);
    let ligne = |nom: &str, quantite: i64, unite: &str| SaisieLigneAchat { unite: Some(unite.into()), ..SaisieLigneAchat::libre(nom, quantite, 125_000, t20) };
    let lignes = vec![ligne("Vis inox 5×50", 4_000, "boîte"), ligne("Équerres 90", 10_000, "u"), ligne("Port", 1_000, "forfait")];
    let mut s = saisie(TypeAchat::CommandeFournisseur, quincaillerie, lignes);
    s.date_livraison = Some(aujourd_hui());
    let cf = repo::creer(&mut conn, s).unwrap();
    assert_eq!(cf.reception, Some(EtatReception::Aucune));
    assert!(transferts::receptionner(&mut conn, cf.id).is_err(), "une commande en brouillon ne se réceptionne pas");
    let cf = repo::changer_etat(&mut conn, cf.id, ActionAchat::MarquerEnvoyee, None).unwrap();
    assert!(cf.actions.contains(&ActionAchat::Receptionner));
    assert_eq!(cf.suivi.iter().map(|s| s.recevable).collect::<Vec<_>>(), [true, true, false], "le port ne se reçoit pas");

    // 1re réception : tout le reste est proposé ; arrivent 2 boîtes de vis, pas les équerres.
    let br = transferts::receptionner(&mut conn, cf.id).unwrap();
    let annee = &aujourd_hui()[0..4];
    assert_eq!((br.numero.as_deref(), br.etat), (Some(format!("BR{annee}-0001").as_str()), EtatAchat::Brouillon));
    assert_eq!(br.lignes.iter().map(|l| (l.quantite, l.ligne_pilote_id)).collect::<Vec<_>>(), [(4_000, Some(cf.lignes[0].id)), (10_000, Some(cf.lignes[1].id))]);
    assert_eq!(br.liens.iter().map(|l| (l.sens.as_str(), l.id)).collect::<Vec<_>>(), [("source", cf.id)]);
    let lue = repo::lire(&conn, cf.id).unwrap();
    assert!(!lue.actions.contains(&ActionAchat::Receptionner), "tout le reste est sur la réception en brouillon");
    assert!(!lue.actions.contains(&ActionAchat::Annuler) && !lue.actions.contains(&ActionAchat::Rouvrir));
    assert!(transferts::receptionner(&mut conn, cf.id).is_err());

    let mut m = saisie_de(&br);
    m.reference_fournisseur = Some("BL-7781".into());
    m.lignes[0].quantite = 0;
    assert!(repo::modifier(&mut conn, br.id, m.clone()).is_err(), "quantité reçue nulle");
    m.lignes[0].quantite = 2_000;
    m.lignes.truncate(1);
    let autre = fournisseur(&mut conn, "Autre fournisseur");
    assert!(repo::modifier(&mut conn, br.id, SaisieAchat { fournisseur_id: Some(autre), ..m.clone() }).is_err(), "le fournisseur de la commande");
    let br = repo::modifier(&mut conn, br.id, m).unwrap();
    let br = transferts::valider_reception(&mut conn, br.id, false).unwrap();
    assert_eq!((br.etat, br.actions.as_slice()), (EtatAchat::Valide, [ActionAchat::Facturer, ActionAchat::Rouvrir].as_slice()));
    let cf = repo::lire(&conn, cf.id).unwrap();
    assert_eq!(cf.reception, Some(EtatReception::Partielle));
    assert_eq!(cf.suivi.iter().map(|s| (s.recu, s.reste)).collect::<Vec<_>>(), [(2_000, 2_000), (0, 10_000), (0, 1_000)]);

    // Éléments à recevoir : 2 boîtes (25,00 € HT) et les équerres ; en retard passé la date souhaitée.
    let elements = suivi::elements_a_recevoir(&conn, &aujourd_hui()).unwrap();
    let vue: Vec<(&str, i64, i64, bool)> = elements.iter().map(|e| (e.designation.as_str(), e.reste, e.montant_ht_restant, e.en_retard)).collect();
    assert_eq!(vue, [("Vis inox 5×50", 2_000, 2_500, false), ("Équerres 90", 10_000, 12_500, false)]);
    assert!(suivi::elements_a_recevoir(&conn, "2999-01-01").unwrap().iter().all(|e| e.en_retard));

    // 2e réception : 3 boîtes de vis (5 pour 4 commandées) se confirment ; les équerres arrivent.
    let br2 = transferts::receptionner(&mut conn, cf.id).unwrap();
    assert_eq!(br2.lignes.iter().map(|l| l.quantite).collect::<Vec<_>>(), [2_000, 10_000]);
    let mut m = saisie_de(&br2);
    m.lignes[0].quantite = 3_000;
    let br2 = repo::modifier(&mut conn, br2.id, m).unwrap();
    let e = transferts::valider_reception(&mut conn, br2.id, false).unwrap_err();
    assert!(e.to_string().contains("Vis inox 5×50 : 5 reçus pour 4 commandés"), "{e}");
    transferts::valider_reception(&mut conn, br2.id, true).unwrap();
    let cf = repo::lire(&conn, cf.id).unwrap();
    assert_eq!((cf.reception, cf.actions.contains(&ActionAchat::Receptionner)), (Some(EtatReception::Complete), false));
    assert_eq!(cf.suivi[0].reste, 0);
    assert!(suivi::elements_a_recevoir(&conn, &aujourd_hui()).unwrap().is_empty());
    assert_eq!(repo::lister(&conn, TypeAchat::CommandeFournisseur).unwrap()[0].reception, Some(EtatReception::Complete));
    let receptions = repo::lister(&conn, TypeAchat::BonReception).unwrap();
    assert!(receptions.len() == 2 && receptions.iter().all(|r| r.source_numero == cf.numero && r.reception.is_none()));

    // Le bon de réception s'imprime sans prix, avec le bon de livraison et la commande.
    let d = impression::donnees(&conn, &repo::lire(&conn, br.id).unwrap()).unwrap();
    assert!(!d.colonnes.prix && d.totaux.is_empty());
    let refs: Vec<(&str, &str)> = d.references.iter().map(|r| (r.libelle.as_str(), r.valeur.as_str())).collect();
    assert_eq!(refs, [("Notre n° client", "CL-4521"), ("Bon de livraison n°", "BL-7781"), ("Commande n°", cf.numero.as_deref().unwrap())]);

    // Rouverte puis supprimée, la 2e réception rend ses quantités à recevoir.
    let br2 = repo::changer_etat(&mut conn, br2.id, ActionAchat::Rouvrir, None).unwrap();
    assert_eq!(br2.etat, EtatAchat::Brouillon);
    assert_eq!(repo::lire(&conn, cf.id).unwrap().reception, Some(EtatReception::Partielle));
    repo::supprimer(&mut conn, br2.id).unwrap();
    assert!(repo::lire(&conn, cf.id).unwrap().actions.contains(&ActionAchat::Receptionner));

    // Clôturée : le reste est abandonné, plus rien n'est attendu.
    let cf = repo::changer_etat(&mut conn, cf.id, ActionAchat::Cloturer, Some("Équerres abandonnées".into())).unwrap();
    assert!(!cf.actions.contains(&ActionAchat::Receptionner));
    assert_eq!(cf.reception, Some(EtatReception::Partielle));
    assert!(suivi::elements_a_recevoir(&conn, &aujourd_hui()).unwrap().is_empty());

    // Une réception sans commande ; vide, elle ne se valide pas.
    let vide = repo::creer(&mut conn, saisie(TypeAchat::BonReception, quincaillerie, vec![])).unwrap();
    assert!(transferts::valider_reception(&mut conn, vide.id, false).is_err());
    let libre = repo::creer(&mut conn, saisie(TypeAchat::BonReception, quincaillerie, vec![ligne("Chevilles", 50_000, "u")])).unwrap();
    assert!(libre.suivi.is_empty());
    assert_eq!(transferts::valider_reception(&mut conn, libre.id, false).unwrap().etat, EtatAchat::Valide);
}

#[test]
fn achats_suivis_depuis_le_devis_et_la_commande_client() {
    let mut conn = base();
    let t10 = taux(&conn, 1000);
    let scierie = fournisseur(&mut conn, "Scierie du Jura");
    let parquet = article(&conn, "PAR-CHE-14");
    prix_fournisseur(&conn, parquet, scierie, 420_000, 0, None, true);
    let client = particulier(&mut conn, "Dupont", Some(t10));
    let ligne = SaisieLigne { type_ligne: TypeLigne::Article, article_id: Some(parquet), ..SaisieLigne::libre("Parquet chêne", 12_000, 450_000, t10) };
    let d = crate::ventes::repo::creer(&mut conn, devis(client, vec![ligne])).unwrap();
    etat(&mut conn, d.id, Action::Finaliser).unwrap();
    let d = etat(&mut conn, d.id, Action::Accepter).unwrap();
    let p = transferts::proposer_commandes(&conn, d.id).unwrap();
    let choix = vec![ChoixCommande { ligne_vente_id: p.lignes[0].ligne_vente_id, article_id: parquet, fournisseur_id: scierie, quantite: 12_000 }];
    let cf = transferts::creer_commandes(&mut conn, DemandeCommandes { document_vente_id: d.id, lieu_livraison: LieuLivraison::Entreprise, date_livraison: None, lignes: choix }).unwrap();
    repo::changer_etat(&mut conn, cf[0].id, ActionAchat::MarquerEnvoyee, None).unwrap();
    let br = transferts::receptionner(&mut conn, cf[0].id).unwrap();
    let mut m = saisie_de(&br);
    m.lignes[0].quantite = 5_000;
    repo::modifier(&mut conn, br.id, m).unwrap();
    transferts::valider_reception(&mut conn, br.id, false).unwrap();
    let vue = |conn: &Connection, id: i64| -> Vec<(i64, Option<i64>, i64, i64)> {
        suivi::de_la_vente(conn, id).unwrap().iter().map(|s| (s.ligne_vente_id, s.article_id, s.commande, s.recu)).collect()
    };
    assert_eq!(vue(&conn, d.id), [(d.lignes[0].id, Some(parquet), 12_000, 5_000)]);

    // La commande client tirée du devis voit les mêmes achats, et n'a plus rien à commander.
    let commande = crate::ventes::transferts::transformer(&mut conn, d.id, crate::ventes::TypeDocument::CommandeClient).unwrap();
    assert_eq!(vue(&conn, commande.id), [(commande.lignes[0].id, Some(parquet), 12_000, 5_000)]);
    assert_eq!(transferts::commandes_du_document_vente(&conn, commande.id).unwrap().len(), 1);
    let p = transferts::proposer_commandes(&conn, commande.id).unwrap();
    assert!(p.lignes.is_empty(), "déjà commandé depuis le devis : {:?}", p.lignes.iter().map(|l| l.quantite_proposee).collect::<Vec<_>>());
}

/// Commande envoyée de 10 m² de parquet (prix de la scierie) et de 2 h de pose (qui ne se reçoit pas).
fn commande_envoyee(conn: &mut Connection, fournisseur: i64, parquet: i64, t20: i64) -> DocumentAchat {
    let parquet = SaisieLigneAchat {
        type_ligne: TypeLigne::Article,
        article_id: Some(parquet),
        nature: Some("fourniture".into()),
        unite: Some("m²".into()),
        code: Some("SC-PAR14".into()),
        ..SaisieLigneAchat::libre("Parquet chêne 14 mm", 10_000, 420_000, t20)
    };
    let pose = SaisieLigneAchat { unite: Some("h".into()), ..SaisieLigneAchat::libre("Pose par le fournisseur", 2_000, 450_000, t20) };
    let cf = repo::creer(conn, saisie(TypeAchat::CommandeFournisseur, fournisseur, vec![parquet, pose])).unwrap();
    repo::changer_etat(conn, cf.id, ActionAchat::MarquerEnvoyee, None).unwrap()
}

#[test]
fn factures_des_receptions_et_des_prestations() {
    let mut conn = base();
    let scierie = fournisseur(&mut conn, "Scierie du Jura");
    let t20 = taux(&conn, 2000);
    let parquet = article(&conn, "PAR-CHE-14");
    prix_fournisseur(&conn, parquet, scierie, 420_000, 0, None, true);
    let cf = commande_envoyee(&mut conn, scierie, parquet, t20);
    assert!(cf.actions.contains(&ActionAchat::Facturer), "la pose se facture sans réception");

    // 6 m² reçus, facturés depuis la réception.
    let br = transferts::receptionner(&mut conn, cf.id).unwrap();
    let mut m = saisie_de(&br);
    m.lignes[0].quantite = 6_000;
    repo::modifier(&mut conn, br.id, m).unwrap();
    let br = transferts::valider_reception(&mut conn, br.id, false).unwrap();
    assert_eq!(br.actions, [ActionAchat::Facturer, ActionAchat::Rouvrir]);
    let ff = factures::facturer_receptions(&mut conn, &[br.id]).unwrap();
    assert_eq!((ff.type_document, ff.etat, ff.numero.as_deref()), (TypeAchat::FactureFournisseur, EtatAchat::Brouillon, None));
    assert_eq!(ff.lignes.iter().map(|l| (l.quantite, l.ligne_pilote_id, l.ligne_source_id)).collect::<Vec<_>>(), [(6_000, Some(cf.lignes[0].id), Some(br.lignes[0].id))]);
    assert!(ff.date_echeance.is_some(), "échéance d'après les conditions des fournisseurs");
    assert!(repo::lire(&conn, br.id).unwrap().actions.is_empty(), "facturée : ni refacturée ni rouverte");
    assert!(factures::facturer_receptions(&mut conn, &[br.id]).is_err());
    let cf = repo::lire(&conn, cf.id).unwrap();
    assert_eq!(cf.suivi.iter().map(|s| s.facture).collect::<Vec<_>>(), [6_000, 0]);

    // La commande facture ce qui reste : la pose ; supprimée, la facture la rend à facturer.
    let ff2 = factures::facturer_commande(&mut conn, cf.id).unwrap();
    assert_eq!(ff2.lignes.iter().map(|l| (l.designation.as_str(), l.quantite)).collect::<Vec<_>>(), [("Pose par le fournisseur", 2_000)]);
    assert!(!repo::lire(&conn, cf.id).unwrap().actions.contains(&ActionAchat::Facturer));
    repo::supprimer(&mut conn, ff2.id).unwrap();
    assert!(repo::lire(&conn, cf.id).unwrap().actions.contains(&ActionAchat::Facturer));

    // Sans le numéro du fournisseur, pas d'enregistrement ; la facture dit son prix, et un transport en saisie rapide.
    let e = factures::enregistrer(&mut conn, ff.id).unwrap_err();
    assert!(e.to_string().contains("numéro de la facture du fournisseur"), "{e}");
    let mut m = saisie_de(&ff);
    m.numero_fournisseur = Some("F-2026-118".into());
    m.lignes[0].prix_unitaire = 430_000;
    m.lignes.push(SaisieLigneAchat { montant: Some(1_500), compte_achat: Some("6241".into()), ..SaisieLigneAchat::libre("Transport", 0, 0, t20) });
    let ff = repo::modifier(&mut conn, ff.id, m).unwrap();
    assert!(ff.controles.iter().any(|c| c.message.starts_with("Prix de la commande : 42,00")), "{:?}", ff.controles);
    // 6 × 43,00 + 15,00 = 273,00 € HT ; TVA 54,60 € ; 327,60 € TTC.
    assert_eq!((ff.total_ht, ff.total_ttc), (27_300, 32_760));

    // Pièce jointe : un PDF ou une image, rien d'autre.
    assert!(factures::joindre_piece(&mut conn, ff.id, "facture.txt", b"bonjour").is_err());
    let ff = factures::joindre_piece(&mut conn, ff.id, "F-2026-118.pdf", b"%PDF-1.7 facture").unwrap();
    assert_eq!((ff.fichiers.len(), ff.fichiers[0].origine.as_str(), ff.fichiers[0].mime.as_str()), (1, "piece_fournisseur", "application/pdf"));

    let ff = factures::enregistrer(&mut conn, ff.id).unwrap();
    let annee = &aujourd_hui()[0..4];
    assert_eq!((ff.numero.clone(), ff.etat), (Some(format!("FF{annee}-00001")), EtatAchat::Enregistree));
    assert_eq!(ff.actions, [ActionAchat::CreerAvoir, ActionAchat::Rouvrir]);
    let comptes: Vec<Option<&str>> = ff.lignes.iter().map(|l| l.compte_achat.as_deref()).collect();
    assert_eq!(comptes, [Some("601"), Some("6241")], "matières (nature de l'article), transport choisi");
    assert!(repo::modifier(&mut conn, ff.id, saisie_de(&ff)).is_err(), "enregistrée : verrouillée");
    assert!(conn.execute("DELETE FROM documents_achat_fichiers WHERE document_id = ?1", [ff.id]).is_err(), "la facture jointe reste");

    // Prix payé 43,00 € au lieu de 42,00 € : « Mettre à jour le prix d'achat ».
    assert_eq!(ff.ecarts_prix.iter().map(|e| (e.ancien_net, e.nouveau_net, e.principal)).collect::<Vec<_>>(), [(Some(420_000), 430_000, true)]);
    let ff = factures::mettre_a_jour_prix(&mut conn, ff.id, &[ff.ecarts_prix[0].ligne_id]).unwrap();
    assert!(ff.ecarts_prix.is_empty());
    let (prix_fournisseur, prix_article): (i64, i64) = conn
        .query_row(
            "SELECT af.prix_achat, a.prix_achat FROM articles_fournisseurs af JOIN articles a ON a.id = af.article_id WHERE af.article_id = ?1 AND af.fournisseur_id = ?2",
            [parquet, scierie],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((prix_fournisseur, prix_article), (430_000, 430_000), "fournisseur principal : le prix d'achat de l'article suit");

    // Doublon (même fournisseur, même numéro, même année), même écrit autrement.
    let mut doublon = saisie(TypeAchat::FactureFournisseur, scierie, vec![SaisieLigneAchat { montant: Some(1_000), ..SaisieLigneAchat::libre("Divers", 0, 0, t20) }]);
    doublon.numero_fournisseur = Some(" f-2026-118 ".into());
    let e = repo::creer(&mut conn, doublon.clone()).unwrap_err();
    assert!(e.to_string().contains(&format!("Déjà saisie : la facture FF{annee}-00001")), "{e}");
    let autre = fournisseur(&mut conn, "Autre scierie");
    assert!(repo::creer(&mut conn, SaisieAchat { fournisseur_id: Some(autre), ..doublon }).is_ok(), "même numéro chez un autre fournisseur");

    // Rouverte puis réenregistrée : le même numéro.
    let ff = repo::changer_etat(&mut conn, ff.id, ActionAchat::Rouvrir, None).unwrap();
    assert_eq!((ff.etat, ff.actions.contains(&ActionAchat::Supprimer)), (EtatAchat::Brouillon, false));
    let ff = factures::enregistrer(&mut conn, ff.id).unwrap();
    assert_eq!(ff.numero, Some(format!("FF{annee}-00001")));

    // Avoir sur la facture : ses lignes reprises, son propre numéro fournisseur, AF….
    let av = factures::crediter(&mut conn, ff.id).unwrap();
    assert_eq!((av.type_document, av.lignes.len(), av.liens[0].id), (TypeAchat::AvoirFournisseur, 2, ff.id));
    let mut m = saisie_de(&av);
    m.numero_fournisseur = Some("AV-12".into());
    m.lignes.truncate(1);
    m.lignes[0].quantite = 1_000;
    repo::modifier(&mut conn, av.id, m).unwrap();
    let av = factures::enregistrer(&mut conn, av.id).unwrap();
    assert_eq!((av.numero.clone(), av.total_ht), (Some(format!("AF{annee}-00001")), 4_300));
    assert_eq!(repo::lire(&conn, ff.id).unwrap().actions, [ActionAchat::CreerAvoir], "un avoir en est issu : ne se rouvre plus");
    let liste = repo::lister(&conn, TypeAchat::FactureFournisseur).unwrap();
    assert!(liste.iter().any(|f| f.numero_fournisseur.as_deref() == Some("F-2026-118") && f.date_echeance.is_some()));
}

#[test]
fn facture_libre_en_saisie_rapide() {
    let mut conn = base();
    let station = fournisseur(&mut conn, "Station du Lac");
    conn.execute("UPDATE fournisseurs SET compte_charge = '6061' WHERE id = ?1", [station]).unwrap();
    let t20 = taux(&conn, 2000);
    let carburant = SaisieLigneAchat { montant: Some(8_250), ..SaisieLigneAchat::libre("Gazole", 0, 0, t20) };
    let mut s = saisie(TypeAchat::FactureFournisseur, station, vec![carburant]);
    s.numero_fournisseur = Some("T-555".into());
    s.date = "2026-03-10".into();
    let ff = repo::creer(&mut conn, s).unwrap();
    // 30 jours fin de mois (conditions des fournisseurs par défaut).
    assert_eq!(ff.date_echeance.as_deref(), Some("2026-04-30"));
    assert_eq!(factures::echeance(&conn, station, "2026-03-10").unwrap().as_deref(), Some("2026-04-30"));
    // Un brouillon jamais enregistré, même avec sa facture jointe, se supprime (saisi en double).
    let ff = factures::joindre_piece(&mut conn, ff.id, "ticket.jpg", &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2]).unwrap();
    assert_eq!(ff.fichiers[0].mime, "image/jpeg");
    assert!(ff.actions.contains(&ActionAchat::Supprimer));
    let mut copie = SaisieAchat { numero_fournisseur: Some("T-556".into()), ..saisie_de(&ff) };
    copie.lignes.iter_mut().for_each(|l| l.id = None);
    let copie = repo::creer(&mut conn, copie).unwrap();
    repo::supprimer(&mut conn, ff.id).unwrap();
    let ff = factures::enregistrer(&mut conn, copie.id).unwrap();
    assert_eq!((ff.lignes[0].compte_achat.as_deref(), ff.total_ttc), (Some("6061"), 9_900), "le compte de charge du fournisseur");
    assert!(ff.ecarts_prix.is_empty(), "pas d'article : pas de prix à mettre à jour");
}

/// Facture (ou avoir) fournisseur en saisie rapide, enregistrée : `ht` en centimes, TVA 20 %.
fn piece_enregistree(conn: &mut Connection, type_document: TypeAchat, fournisseur: i64, numero: &str, ht: i64) -> DocumentAchat {
    let t20 = taux(conn, 2000);
    let mut s = saisie(type_document, fournisseur, vec![SaisieLigneAchat { montant: Some(ht), ..SaisieLigneAchat::libre("Fournitures", 0, 0, t20) }]);
    s.numero_fournisseur = Some(numero.into());
    let d = repo::creer(conn, s).unwrap();
    factures::enregistrer(conn, d.id).unwrap()
}

fn echeance_de(conn: &Connection, document_id: i64) -> i64 {
    conn.query_row("SELECT id FROM echeances_fournisseurs WHERE document_id = ?1", [document_id], |r| r.get(0)).unwrap()
}

fn reste(conn: &Connection, document_id: i64) -> i64 {
    repo::lire(conn, document_id).unwrap().reglement.map_or(-1, |r| r.reste)
}

#[test]
fn paiements_avoirs_cheque_et_remboursement() {
    let mut conn = base();
    let scierie = fournisseur(&mut conn, "Scierie du Jura");
    let f1 = piece_enregistree(&mut conn, TypeAchat::FactureFournisseur, scierie, "F-1", 100_000); // 1 200,00 € TTC
    let f2 = piece_enregistree(&mut conn, TypeAchat::FactureFournisseur, scierie, "F-2", 50_000); // 600,00 € TTC
    let av = piece_enregistree(&mut conn, TypeAchat::AvoirFournisseur, scierie, "AV-1", 10_000); // 120,00 € TTC
    let ouvertes = paiements::echeances_ouvertes(&conn, Some(scierie), &aujourd_hui()).unwrap();
    assert_eq!(ouvertes.iter().map(|e| (e.numero_fournisseur.as_deref(), e.reste)).collect::<Vec<_>>(), [(Some("F-1"), 120_000), (Some("F-2"), 60_000)]);
    assert!(!ouvertes[0].iban, "pas d'IBAN chez ce fournisseur");
    assert_eq!(paiements::avoirs_disponibles(&conn, scierie).unwrap().iter().map(|a| a.libre).collect::<Vec<_>>(), [12_000]);
    let (e1, e2) = (echeance_de(&conn, f1.id), echeance_de(&conn, f2.id));

    // Un chèque de 1 300,00 € : l'avoir s'impute d'abord sur F-1, puis 1 000,00 € sur F-1 et 300,00 € sur F-2.
    let paiement = |montant: i64, affectations: Vec<(i64, i64)>, avoirs: Vec<(i64, i64, i64)>| SaisiePaiement {
        fournisseur_id: Some(scierie),
        date: aujourd_hui(),
        moyen: "cheque".into(),
        montant,
        reference: Some("0001234".into()),
        affectations: affectations.into_iter().map(|(echeance_id, montant)| SaisieAffectationFournisseur { echeance_id, montant }).collect(),
        avoirs: avoirs.into_iter().map(|(avoir_id, echeance_id, montant)| SaisieImputationAvoir { avoir_id, echeance_id, montant }).collect(),
        ..Default::default()
    };
    assert!(paiements::payer(&mut conn, paiement(130_000, vec![(e1, 110_000), (e2, 20_000)], vec![(av.id, e1, 12_000)])).is_err(), "dépasse le reste de F-1");
    assert!(paiements::payer(&mut conn, paiement(130_000, vec![(e1, 100_000)], vec![])).is_err(), "tout le paiement va sur des factures");
    assert!(paiements::payer(&mut conn, paiement(0, vec![], vec![(av.id, e1, 13_000)])).is_err(), "dépasse l'avoir");
    let r = paiements::payer(&mut conn, paiement(130_000, vec![(e1, 100_000), (e2, 30_000)], vec![(av.id, e1, 12_000)])).unwrap();
    let p = r.paiement.unwrap();
    let annee = &aujourd_hui()[0..4];
    assert_eq!((p.resume.numero.as_str(), p.resume.affecte, p.resume.a_debiter, r.avoirs_imputes), (format!("PF{annee}-00001").as_str(), 130_000, true, 1));
    assert_eq!(p.affectations.len(), 3, "deux factures et l'avoir imputé avec lui");
    assert_eq!((reste(&conn, f1.id), reste(&conn, f2.id), reste(&conn, av.id)), (8_000, 30_000, 0));
    assert_eq!(repo::lire(&conn, f1.id).unwrap().actions, [ActionAchat::CreerAvoir], "payée : ne se rouvre plus");
    assert!(repo::lire(&conn, av.id).unwrap().actions.is_empty(), "avoir imputé");
    let liste = repo::lister(&conn, TypeAchat::FactureFournisseur).unwrap();
    assert_eq!(liste.iter().find(|f| f.id == f2.id).and_then(|f| f.reste), Some(30_000));

    // Le chèque émis attend « Débité le ».
    assert!(paiements::debiter(&mut conn, p.resume.id, Some("2000-01-01".into())).is_err(), "avant son émission");
    let p = paiements::debiter(&mut conn, p.resume.id, Some(aujourd_hui())).unwrap();
    assert!(!p.resume.a_debiter && p.resume.date_debit.is_some());

    // Une traite a son échéance ; un virement est débité le jour même.
    let traite = SaisiePaiement { moyen: "traite".into(), ..paiement(8_000, vec![(e1, 8_000)], vec![]) };
    assert!(paiements::payer(&mut conn, traite.clone()).is_err(), "sans échéance de traite");
    let t = paiements::payer(&mut conn, SaisiePaiement { date_debit: Some("2999-01-31".into()), ..traite }).unwrap().paiement.unwrap();
    assert_eq!(t.resume.date_debit.as_deref(), Some("2999-01-31"));
    assert_eq!(reste(&conn, f1.id), 0);

    // Un deuxième avoir, remboursé par le fournisseur.
    let av2 = piece_enregistree(&mut conn, TypeAchat::AvoirFournisseur, scierie, "AV-2", 5_000); // 60,00 € TTC
    let remboursement = SaisieRemboursement { avoir_id: av2.id, date: aujourd_hui(), moyen: "virement".into(), montant: 7_000, banque_id: None, reference: None };
    assert!(paiements::rembourser(&mut conn, remboursement.clone()).is_err(), "plus que l'avoir");
    let rb = paiements::rembourser(&mut conn, SaisieRemboursement { montant: 6_000, ..remboursement }).unwrap();
    assert_eq!((rb.resume.sens.as_str(), rb.resume.affecte, reste(&conn, av2.id)), ("remboursement", 6_000, 0));

    // Compte du fournisseur : 1 800 € de factures, 180 € d'avoirs, 60 € remboursés, 1 380 € payés.
    let c = paiements::compte(&conn, scierie, &aujourd_hui()).unwrap();
    assert_eq!((c.solde, c.a_payer, c.en_retard, c.avoirs), (30_000, 30_000, 0, 0));
    assert_eq!(c.mouvements.iter().map(|m| m.type_mouvement.as_str()).collect::<Vec<_>>(), ["facture", "facture", "avoir", "avoir", "paiement", "paiement", "remboursement"]);
    assert_eq!(c.mouvements.last().unwrap().solde, 30_000);
    let hier = paiements::compte(&conn, scierie, "2000-01-01").unwrap();
    assert!(hier.mouvements.is_empty() && hier.solde == 0, "rien avant la première facture");
    assert_eq!(paiements::compteurs(&conn, "2999-12-31"), (1, 0), "F-2 reste due, en retard en 2999");

    // Le chèque supprimé : ses factures et l'avoir imputé avec lui redeviennent à payer et à imputer.
    paiements::supprimer(&mut conn, p.resume.id).unwrap();
    assert_eq!((reste(&conn, f1.id), reste(&conn, f2.id), reste(&conn, av.id)), (112_000, 60_000, 12_000));
    // F-2 sans paiement se rouvre : son échéance s'en va, puis revient à l'enregistrement.
    let f2 = repo::changer_etat(&mut conn, f2.id, ActionAchat::Rouvrir, None).unwrap();
    assert!(f2.reglement.is_none() && paiements::echeances_ouvertes(&conn, Some(scierie), &aujourd_hui()).unwrap().len() == 1);
    factures::enregistrer(&mut conn, f2.id).unwrap();
    assert_eq!(reste(&conn, f2.id), 60_000);
    assert!(conn.execute("DELETE FROM echeances_fournisseurs WHERE document_id = ?1", [f1.id]).is_err(), "F-1 est en partie payée (traite)");
}

/// Valide un fichier pain.001 avec son schéma, si `xmllint` est installé.
fn valider_xsd(xml: &str, schema: &str) {
    let dossier = std::env::temp_dir().join(format!("anvaya-sepa-{}", std::process::id()));
    std::fs::create_dir_all(&dossier).unwrap();
    let fichier = dossier.join(format!("{schema}.xml"));
    std::fs::write(&fichier, xml).unwrap();
    let xsd = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/xsd").join(format!("{schema}.xsd"));
    match std::process::Command::new("xmllint").arg("--noout").arg("--schema").arg(&xsd).arg(&fichier).output() {
        Ok(sortie) => assert!(sortie.status.success(), "{schema} : {}", String::from_utf8_lossy(&sortie.stderr)),
        Err(_) => eprintln!("xmllint absent : validation de {schema} contre son schéma sautée"),
    }
}

#[test]
fn virement_sepa_fichier_pain001() {
    let mut conn = base();
    let banque = crate::parametres::banques::enregistrer(
        &mut conn,
        crate::parametres::banques::Banque {
            id: None,
            nom: "Crédit Agricole".into(),
            domiciliation: None,
            iban: Some("FR7630006000011234567890189".into()),
            bic: Some("AGRIFRPP".into()),
            compte: None,
            journal: None,
            par_defaut: true,
            actif: true,
            format_sepa: "pain.001.001.09".into(),
        },
        true,
    )
    .unwrap();
    let scierie = fournisseur(&mut conn, "Scierie du Jura");
    let droguerie = fournisseur(&mut conn, "Droguerie Müller & Fils");
    let sans_iban = fournisseur(&mut conn, "Quincaillerie Sans IBAN");
    conn.execute("UPDATE fournisseurs SET iban = 'FR1420041010050500013M02606', bic = 'PSSTFRPPXXX' WHERE id = ?1", [scierie]).unwrap();
    conn.execute("UPDATE fournisseurs SET iban = 'DE89370400440532013000' WHERE id = ?1", [droguerie]).unwrap();
    let f1 = piece_enregistree(&mut conn, TypeAchat::FactureFournisseur, scierie, "F-1", 100_000);
    let f2 = piece_enregistree(&mut conn, TypeAchat::FactureFournisseur, scierie, "F-2", 50_000);
    let f3 = piece_enregistree(&mut conn, TypeAchat::FactureFournisseur, droguerie, "D-77", 20_000);
    let f4 = piece_enregistree(&mut conn, TypeAchat::FactureFournisseur, sans_iban, "Q-1", 1_000);
    assert!(paiements::echeances_ouvertes(&conn, None, &aujourd_hui()).unwrap().iter().filter(|e| e.iban).count() == 3);
    let echeances: std::collections::HashMap<i64, i64> = [f1.id, f2.id, f3.id, f4.id].iter().map(|d| (*d, echeance_de(&conn, *d))).collect();
    let choix = |liste: &[(i64, i64)]| liste.iter().map(|(d, m)| SaisieAffectationFournisseur { echeance_id: echeances[d], montant: *m }).collect::<Vec<_>>();
    let virement = |echeances| SaisieVirement { banque_id: None, date_execution: aujourd_hui(), echeances };

    let e = sepa::preparer(&mut conn, virement(choix(&[(f4.id, 1_200)]))).unwrap_err();
    assert!(e.to_string().contains("Quincaillerie Sans IBAN : IBAN manquant"), "{e}");
    assert!(sepa::preparer(&mut conn, SaisieVirement { date_execution: "2000-01-01".into(), ..virement(choix(&[(f1.id, 120_000)])) }).is_err(), "date passée");
    assert!(sepa::preparer(&mut conn, virement(choix(&[(f1.id, 130_000)]))).is_err(), "plus que le reste");

    // F-1 et F-2 (en partie) à la scierie, D-77 à la droguerie : deux paiements, un fichier.
    let v = sepa::preparer(&mut conn, virement(choix(&[(f1.id, 120_000), (f3.id, 24_000), (f2.id, 20_000)]))).unwrap();
    let annee = &aujourd_hui()[0..4];
    assert_eq!((v.numero.as_str(), v.nombre, v.total, v.etat.as_str()), (format!("VS{annee}-001").as_str(), 2, 164_000, "prepare"));
    assert_eq!(v.paiements.iter().map(|p| (p.fournisseur_nom.as_str(), p.montant, p.moyen.as_str())).collect::<Vec<_>>().len(), 2);
    assert!(v.paiements.iter().all(|p| p.virement_numero.as_deref() == Some(v.numero.as_str()) && p.date_debit.as_deref() == Some(aujourd_hui().as_str())));
    assert_eq!((reste(&conn, f1.id), reste(&conn, f2.id), reste(&conn, f3.id)), (0, 40_000, 0));
    let (nom, octets) = sepa::fichier(&conn, v.id).unwrap();
    let xml = String::from_utf8(octets).unwrap();
    assert_eq!(nom, format!("Virement VS{annee}-001.xml"));
    assert!(xml.contains("urn:iso:std:iso:20022:tech:xsd:pain.001.001.09"));
    assert!(xml.contains("<NbOfTxs>2</NbOfTxs>") && xml.contains("<CtrlSum>1640.00</CtrlSum>"), "{xml}");
    assert!(xml.contains("<MsgId>VS") && xml.contains("<Nm>Atelier du Chene</Nm>"), "nom de l'entreprise, sans accent (table EPC)");
    assert!(xml.contains("FR7630006000011234567890189") && xml.contains("<BICFI>AGRIFRPP</BICFI>"));
    assert!(xml.contains("<Ustrd>Factures F-1, F-2</Ustrd>") && xml.contains("<Ustrd>Facture D-77</Ustrd>"), "{xml}");
    assert!(xml.contains("Droguerie Muller") && xml.contains("DE89370400440532013000"));
    let paiement_scierie = v.paiements.iter().find(|p| p.fournisseur_id == scierie).unwrap();
    assert!(xml.contains(&format!("<EndToEndId>{}</EndToEndId>", paiement_scierie.numero)), "le numéro du paiement");
    valider_xsd(&xml, "pain.001.001.09");

    // Un paiement d'un virement préparé ne se supprime pas seul ; le virement exporté est figé.
    assert!(paiements::supprimer(&mut conn, paiement_scierie.id).is_err());
    let v = sepa::marquer_exporte(&mut conn, v.id).unwrap();
    assert_eq!(v.etat, "exporte");
    assert!(sepa::supprimer(&mut conn, v.id).is_err());
    assert!(conn.execute("UPDATE paiements_fournisseurs SET montant = 1 WHERE id = ?1", [paiement_scierie.id]).is_err());

    // Une banque au format .03 ; supprimé, le virement préparé rend la facture à payer.
    conn.execute("UPDATE banques SET format_sepa = 'pain.001.001.03' WHERE id = ?1", [banque]).unwrap();
    let v3 = sepa::preparer(&mut conn, virement(choix(&[(f2.id, 40_000)]))).unwrap();
    let (_, octets) = sepa::fichier(&conn, v3.id).unwrap();
    let xml3 = String::from_utf8(octets).unwrap();
    assert!(xml3.contains("urn:iso:std:iso:20022:tech:xsd:pain.001.001.03") && xml3.contains("<BIC>AGRIFRPP</BIC>"));
    valider_xsd(&xml3, "pain.001.001.03");
    assert_eq!(reste(&conn, f2.id), 0);
    sepa::supprimer(&mut conn, v3.id).unwrap();
    assert_eq!(reste(&conn, f2.id), 40_000);
    assert_eq!(sepa::lister(&conn).unwrap().len(), 1);
    assert_eq!(sepa::libelle_virement(crate::i18n::Langue::Fr, &[]).as_str(), "Facture ");
}

#[test]
fn langue_du_fournisseur_puis_du_document() {
    use crate::i18n::Langue;
    let mut conn = base();
    let t20 = taux(&conn, 2000);
    // La pseudo-langue de développement n'est pas une langue de documents.
    let refus = crate::fournisseurs::repo::creer(&mut conn, SaisieFournisseur { raison_sociale: Some("Aserradero".into()), langue: Langue::Pseudo, ..Default::default() });
    assert!(matches!(refus, Err(crate::error::AppError::Validation { ref champ, .. }) if champ == "langue"), "{refus:?}");
    let aserradero = crate::fournisseurs::repo::creer(&mut conn, SaisieFournisseur { raison_sociale: Some("Aserradero".into()), langue: Langue::EsEs, ..Default::default() })
        .unwrap()
        .id;
    assert_eq!(crate::fournisseurs::repo::lire(&conn, aserradero).unwrap().langue, Langue::EsEs);
    let lignes = || vec![SaisieLigneAchat { unite: Some("u".into()), ..SaisieLigneAchat::libre("Équerres 90", 10_000, 125_000, t20) }];

    // Sans langue choisie : celle du fournisseur ; sinon la langue choisie.
    let dp = repo::creer(&mut conn, saisie(TypeAchat::DemandePrix, aserradero, lignes())).unwrap();
    assert_eq!(dp.langue, Langue::EsEs);
    let choisie = repo::creer(&mut conn, SaisieAchat { langue: Some(Langue::EnGb), ..saisie(TypeAchat::DemandePrix, aserradero, lignes()) }).unwrap();
    assert_eq!(choisie.langue, Langue::EnGb);
    let refus = repo::creer(&mut conn, SaisieAchat { langue: Some(Langue::Pseudo), ..saisie(TypeAchat::DemandePrix, aserradero, lignes()) });
    assert!(matches!(refus, Err(crate::error::AppError::Validation { ref champ, .. }) if champ == "langue"), "{refus:?}");

    // Modification : inchangée sans langue, modifiable en brouillon.
    let dp = repo::modifier(&mut conn, dp.id, saisie_de(&dp)).unwrap();
    assert_eq!(dp.langue, Langue::EsEs);
    let dp = repo::modifier(&mut conn, dp.id, SaisieAchat { langue: Some(Langue::EnGb), ..saisie_de(&dp) }).unwrap();
    assert_eq!(dp.langue, Langue::EnGb);

    // Transformation et duplication : la langue du document d'origine, pas celle du fournisseur.
    repo::changer_etat(&mut conn, dp.id, ActionAchat::MarquerEnvoyee, None).unwrap();
    let cf = transferts::accepter_demande(&mut conn, dp.id).unwrap();
    assert_eq!(cf.langue, Langue::EnGb, "commande");
    assert_eq!(transferts::dupliquer(&mut conn, cf.id).unwrap().langue, Langue::EnGb, "duplication");
    repo::changer_etat(&mut conn, cf.id, ActionAchat::MarquerEnvoyee, None).unwrap();
    let br = transferts::receptionner(&mut conn, cf.id).unwrap();
    assert_eq!(br.langue, Langue::EnGb, "réception");
}
