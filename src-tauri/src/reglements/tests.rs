//! Tests des règlements clients (étape 6A) : échéances à l'émission, encaissements partiels et
//! sur plusieurs factures, avoirs imputés, écarts, acomptes reçus avant facture, ventilation de
//! TVA, verrous, encours.

use rusqlite::Connection;

use super::model::{EtatPaiement, NatureEcheance, ParametresReglements, SaisieAffectation, SaisieReglement};
use super::{repo, statut};
use crate::db::ouvrir_en_memoire;
use crate::error::AppError;
use crate::ventes::model::{DemandeFacture, DocumentDetail, SaisieLigne};
use crate::ventes::repo::{self as ventes, aujourd_hui};
use crate::ventes::tests::{devis_tilleuls, emettre, entreprise, facture, particulier, societe_complete, taux};
use crate::ventes::{transferts, Action, NatureAvoir, NatureFacture};

fn champ(e: AppError) -> String {
    match e {
        AppError::Validation { champ, .. } => champ,
        autre => panic!("erreur de validation attendue : {autre:?}"),
    }
}

fn message(e: AppError) -> String {
    match e {
        AppError::Validation { message, .. } | AppError::Doublon { message, .. } | AppError::Base { message } => message,
    }
}

/// Facture émise de `ht` centimes HT à 20 % pour le client.
fn facture_emise(conn: &mut Connection, client: i64, ht: i64) -> DocumentDetail {
    let t20 = taux(conn, 2000);
    let f = ventes::creer(conn, facture(client, vec![SaisieLigne::libre("Travaux", 1_000, ht * 100, t20)])).unwrap();
    emettre(conn, f.id).unwrap()
}

fn echeance_nette(d: &DocumentDetail) -> i64 {
    d.paiement.as_ref().unwrap().echeances.iter().find(|e| e.nature == NatureEcheance::Net).unwrap().id
}

fn reglement(client: i64, montant: i64, affectations: Vec<(i64, i64)>) -> SaisieReglement {
    SaisieReglement {
        client_id: Some(client),
        date: aujourd_hui(),
        moyen: "virement".into(),
        montant,
        affectations: affectations.into_iter().map(|(echeance_id, montant)| SaisieAffectation { echeance_id, montant }).collect(),
        ..Default::default()
    }
}

fn lire(conn: &Connection, id: i64) -> DocumentDetail {
    ventes::lire(conn, id).unwrap()
}

fn etat(conn: &Connection, id: i64) -> (EtatPaiement, i64, i64) {
    let p = lire(conn, id).paiement.expect("facture émise");
    (p.etat, p.regle, p.reste)
}

#[test]
fn echeances_creees_a_l_emission() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let client = particulier(&mut conn, "Dupont", None);
    let f = facture_emise(&mut conn, client, 1_000_00);
    let p = f.paiement.as_ref().unwrap();
    assert_eq!(p.echeances.len(), 1);
    assert_eq!((p.echeances[0].montant, p.echeances[0].date_echeance.as_str()), (1_200_00, f.date_echeance.as_deref().unwrap()));
    assert_eq!((p.etat, p.regle, p.reste), (EtatPaiement::NonPayee, 0, 1_200_00));
    assert!(f.actions.contains(&Action::Encaisser));
    // La liste des factures porte le même état.
    let liste = ventes::lister(&conn, crate::ventes::TypeDocument::Facture).unwrap();
    assert_eq!(liste[0].paiement.as_ref().unwrap().reste, 1_200_00);
    // Une échéance ne se modifie ni ne se supprime.
    assert!(conn.execute("UPDATE echeances_clients SET montant = 1", []).is_err());
    assert!(conn.execute("DELETE FROM echeances_clients", []).is_err());

    // Retenue de garantie : une échéance pour le net, une pour la retenue à sa libération.
    let d = devis_tilleuls(&mut conn);
    let s = transferts::facturer(&mut conn, d.id, DemandeFacture { avancement: Some(5000), nature: NatureFacture::Situation, ..Default::default() }).unwrap();
    let s = emettre(&mut conn, s.id).unwrap();
    let p = s.paiement.as_ref().unwrap();
    let natures: Vec<(NatureEcheance, i64)> = p.echeances.iter().map(|e| (e.nature, e.montant)).collect();
    assert_eq!(natures, [(NatureEcheance::Net, 61_845), (NatureEcheance::Retenue, 3_255)]);
    assert_eq!(p.echeances[1].date_echeance.as_str(), s.date_echeance_retenue.as_deref().unwrap());
}

#[test]
fn encaissement_partiel_puis_solde() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let client = particulier(&mut conn, "Dupont", None);
    let f = facture_emise(&mut conn, client, 1_000_00);
    let e = echeance_nette(&f);

    let r1 = repo::creer(&mut conn, reglement(client, 500_00, vec![(e, 500_00)])).unwrap();
    assert!(r1.resume.numero.starts_with("RG"));
    assert_eq!((r1.resume.affecte, r1.resume.libre), (500_00, 0));
    assert_eq!(r1.resume.factures, [f.numero.clone().unwrap()]);
    assert_eq!(etat(&conn, f.id), (EtatPaiement::Partielle, 500_00, 700_00));

    // Plus que le reste dû : refusé.
    let trop = repo::creer(&mut conn, reglement(client, 800_00, vec![(e, 800_00)])).unwrap_err();
    assert!(message(trop).contains("dépasse le reste dû"));
    // Pas de date à venir.
    let demain = (chrono::Local::now().date_naive() + chrono::Duration::days(1)).format("%Y-%m-%d").to_string();
    assert!(repo::creer(&mut conn, SaisieReglement { date: demain, ..reglement(client, 1_00, vec![]) }).is_err());

    repo::creer(&mut conn, reglement(client, 700_00, vec![(e, 700_00)])).unwrap();
    let f = lire(&conn, f.id);
    assert_eq!(f.paiement.as_ref().map(|p| (p.etat, p.reste)), Some((EtatPaiement::Payee, 0)));
    assert!(!f.actions.contains(&Action::Encaisser), "rien à encaisser");
    assert_eq!(f.paiement.as_ref().unwrap().affectations.len(), 2);

    // Annuler le premier règlement (erreur de saisie, avec un motif) : la facture est de nouveau
    // partiellement payée ; le règlement reste, il ne compte plus.
    assert!(message(repo::annuler(&mut conn, r1.resume.id, None).unwrap_err()).contains("motif"));
    let annule = repo::annuler(&mut conn, r1.resume.id, Some("Saisi deux fois".into())).unwrap();
    assert!(annule.resume.rejete && annule.resume.annule && !annule.modifiable && !annule.affectable);
    assert_eq!((annule.resume.date_rejet.as_deref(), annule.motif_rejet.as_deref()), (Some(r1.resume.date.as_str()), Some("Saisi deux fois")));
    assert!(annule.rejet_enregistre_le.is_some());
    assert_eq!(etat(&conn, f.id), (EtatPaiement::Partielle, 700_00, 500_00));
    assert!(repo::annuler(&mut conn, r1.resume.id, Some("Encore".into())).is_err(), "annulé une seule fois");
    let audit = crate::commun::audit::historique(&conn, "reglement", r1.resume.id).unwrap();
    assert_eq!(audit.iter().map(|a| a.action.as_str()).collect::<Vec<_>>(), ["creation", "modification"]);
    // Rien ne se supprime, même en SQL.
    assert!(conn.execute("DELETE FROM reglements_clients WHERE id = ?1", [r1.resume.id]).is_err());
    assert!(conn.execute("DELETE FROM affectations", []).is_err());
    assert!(conn.execute("DELETE FROM affectations_tva", []).is_err());
}

#[test]
fn un_virement_pour_deux_factures_et_credit_libre() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let client = entreprise(&mut conn, "Hôtel du Lac", None);
    let autre = particulier(&mut conn, "Martin", None);
    let f1 = facture_emise(&mut conn, client, 100_00);
    let f2 = facture_emise(&mut conn, client, 200_00);
    let fa = facture_emise(&mut conn, autre, 50_00);
    let (e1, e2) = (echeance_nette(&f1), echeance_nette(&f2));

    // Une échéance d'un autre client est refusée.
    assert!(repo::creer(&mut conn, reglement(client, 60_00, vec![(echeance_nette(&fa), 60_00)])).is_err());

    // 400 € : 120 + 240 affectés, 40 € restent au crédit du client.
    let r = repo::creer(&mut conn, reglement(client, 400_00, vec![(e1, 120_00), (e2, 240_00)])).unwrap();
    assert_eq!((r.resume.affecte, r.resume.libre), (360_00, 40_00));
    assert_eq!(etat(&conn, f1.id).0, EtatPaiement::Payee);
    assert_eq!(etat(&conn, f2.id).0, EtatPaiement::Payee);
    let s = statut::situation_client(&conn, client).unwrap();
    assert_eq!((s.total_du, s.credit_libre, s.solde), (0, 40_00, -40_00));
    assert_eq!(s.credits[0].type_credit, "reglement");
    assert_eq!(statut::encours(&conn, client).unwrap(), -40_00);

    // Le montant reçu ne se modifie pas : une correction annule le règlement et le remplace.
    assert_eq!(champ(repo::repartir(&mut conn, r.resume.id, reglement(client, 300_00, vec![(e1, 120_00), (e2, 180_00)])).unwrap_err()), "montant");
    let corriger = |conn: &mut Connection, s: SaisieReglement| repo::corriger(conn, r.resume.id, s, Some("Montant mal saisi".into()));
    let moins = corriger(&mut conn, reglement(client, 300_00, vec![(e1, 120_00), (e2, 240_00)])).unwrap_err();
    assert!(message(moins).contains("dépassent le montant"));
    let ancien = r.resume.id;
    let r = corriger(&mut conn, reglement(client, 300_00, vec![(e1, 120_00), (e2, 180_00)])).unwrap();
    assert_eq!(r.resume.libre, 0);
    assert_ne!(r.resume.id, ancien);
    assert_eq!(r.remplace_id, Some(ancien));
    assert_eq!(etat(&conn, f2.id), (EtatPaiement::Partielle, 180_00, 60_00));
    // La liste des échéances ouvertes, et celle vue depuis ce règlement (sa part comptée comme libre).
    let ouvertes = statut::echeances_ouvertes(&conn, Some(client), None).unwrap();
    assert_eq!(ouvertes.iter().map(|e| e.reste).collect::<Vec<_>>(), [60_00]);
    let pour_modifier = statut::echeances_ouvertes(&conn, Some(client), Some(r.resume.id)).unwrap();
    assert_eq!(pour_modifier.iter().map(|e| e.reste).collect::<Vec<_>>(), [120_00, 240_00]);
}

#[test]
fn avoirs_imputes() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let client = particulier(&mut conn, "Dupont", None);

    // Avoir d'annulation sur une facture non payée : imputé, la facture est « Annulée ».
    let f = facture_emise(&mut conn, client, 100_00);
    let av = transferts::crediter(&mut conn, f.id, NatureAvoir::Annulation).unwrap();
    let av = emettre(&mut conn, av.id).unwrap();
    let c = av.credit.as_ref().unwrap();
    assert_eq!((c.montant, c.impute, c.libre), (120_00, 120_00, 0));
    let f = lire(&conn, f.id);
    assert!(f.annulee && f.paiement.is_none() && !f.actions.contains(&Action::Encaisser));
    assert_eq!(statut::encours(&conn, client).unwrap(), 0);

    // Avoir partiel sur une facture déjà payée : le crédit reste au client, puis s'impute ailleurs.
    let g = facture_emise(&mut conn, client, 200_00);
    repo::creer(&mut conn, reglement(client, 240_00, vec![(echeance_nette(&g), 240_00)])).unwrap();
    let partiel = transferts::crediter(&mut conn, g.id, NatureAvoir::Partiel).unwrap();
    let mut saisie = crate::ventes::model::SaisieDocument::depuis(&partiel);
    let i = saisie.lignes.iter().position(|l| l.type_ligne.a_un_montant()).unwrap();
    saisie.lignes[i].quantite = 250;
    let partiel = ventes::modifier(&mut conn, partiel.id, saisie).unwrap();
    let partiel = emettre(&mut conn, partiel.id).unwrap();
    assert_eq!(partiel.credit.as_ref().map(|c| (c.montant, c.libre)), Some((60_00, 60_00)));
    let h = facture_emise(&mut conn, client, 100_00);
    let eh = echeance_nette(&h);
    // Plus que le crédit de l'avoir : refusé.
    assert!(repo::imputer_avoir(&mut conn, partiel.id, vec![SaisieAffectation { echeance_id: eh, montant: 70_00 }]).is_err());
    repo::imputer_avoir(&mut conn, partiel.id, vec![SaisieAffectation { echeance_id: eh, montant: 60_00 }]).unwrap();
    assert_eq!(etat(&conn, h.id), (EtatPaiement::Partielle, 60_00, 60_00));
    assert_eq!(lire(&conn, partiel.id).credit.unwrap().libre, 0);
    // Retirer l'imputation : le crédit redevient libre.
    repo::imputer_avoir(&mut conn, partiel.id, vec![]).unwrap();
    assert_eq!(etat(&conn, h.id).0, EtatPaiement::NonPayee);
    assert_eq!(statut::credits_libres(&conn, Some(client)).unwrap().iter().map(|c| c.libre).sum::<i64>(), 60_00);
}

#[test]
fn avoirs_sur_une_facture_avec_retenue() {
    let mut conn = ouvrir_en_memoire();
    let d = devis_tilleuls(&mut conn);
    let s = transferts::facturer(&mut conn, d.id, DemandeFacture { avancement: Some(5000), nature: NatureFacture::Situation, ..Default::default() }).unwrap();
    let s = emettre(&mut conn, s.id).unwrap();
    // Le net est payé ; l'avoir d'annulation (65 100 TTC) solde la retenue, le reste est un crédit.
    let net = echeance_nette(&s);
    repo::creer(&mut conn, reglement(s.client_id, 61_845, vec![(net, 61_845)])).unwrap();
    assert_eq!(etat(&conn, s.id).0, EtatPaiement::Retenue, "net payé, retenue pas encore libérable");
    let av = transferts::crediter(&mut conn, s.id, NatureAvoir::Annulation).unwrap();
    let av = emettre(&mut conn, av.id).unwrap();
    let c = av.credit.unwrap();
    assert_eq!((c.montant, c.impute, c.libre), (65_100, 3_255, 61_845));
    assert_eq!(c.imputations.iter().map(|i| i.nature).collect::<Vec<_>>(), [NatureEcheance::Retenue]);
}

#[test]
fn ecarts_de_reglement() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let client = particulier(&mut conn, "Dupont", None);
    let f = facture_emise(&mut conn, client, 100_00);
    let e = echeance_nette(&f);

    // Payé 119,50 € : l'écart de 0,50 € solde la facture.
    let mut s = reglement(client, 119_50, vec![(e, 119_50)]);
    s.ecarts = vec![SaisieAffectation { echeance_id: e, montant: 50 }];
    let r = repo::creer(&mut conn, s).unwrap();
    assert_eq!(etat(&conn, f.id).0, EtatPaiement::Payee);
    assert!(r.affectations.iter().any(|a| a.ecart && a.montant == 50));
    repo::annuler(&mut conn, r.resume.id, Some("Mauvais client".into())).unwrap();
    assert_eq!(etat(&conn, f.id).1, 0, "l'écart s'annule avec son règlement");

    // Au-delà de l'écart toléré (1 €) : refusé.
    let mut s = reglement(client, 118_00, vec![(e, 118_00)]);
    s.ecarts = vec![SaisieAffectation { echeance_id: e, montant: 2_00 }];
    assert!(message(repo::creer(&mut conn, s.clone()).unwrap_err()).contains("écart toléré"));
    repo::enregistrer_parametres(&conn, ParametresReglements { ecart_max: 5_00 }).unwrap();
    repo::creer(&mut conn, s).unwrap();
    assert_eq!(etat(&conn, f.id).0, EtatPaiement::Payee);

    // Un écart qui ne solde pas l'échéance est refusé.
    let g = facture_emise(&mut conn, client, 100_00);
    let mut s = reglement(client, 50_00, vec![(echeance_nette(&g), 50_00)]);
    s.ecarts = vec![SaisieAffectation { echeance_id: echeance_nette(&g), montant: 1_00 }];
    assert!(repo::creer(&mut conn, s).is_err());

    // Trop-perçu de 0,30 € passé en produit plutôt que laissé au crédit.
    let mut s = reglement(client, 120_30, vec![(echeance_nette(&g), 120_00)]);
    s.ecart_excedent = 30;
    let r = repo::creer(&mut conn, s).unwrap();
    assert_eq!((r.resume.affecte, r.resume.libre), (120_30, 0));
    assert_eq!(statut::encours(&conn, client).unwrap(), 0);
}

#[test]
fn acompte_recu_puis_facture_d_acompte() {
    let mut conn = ouvrir_en_memoire();
    let d = devis_tilleuls(&mut conn);
    assert!(d.actions.contains(&Action::EncaisserAcompte));
    // Chèque de 390,60 € reçu à la signature, avant toute facture.
    let r = repo::creer(
        &mut conn,
        SaisieReglement { moyen: "cheque".into(), document_lie_id: Some(d.id), reference: Some("1234567".into()), ..reglement(d.client_id, 39_060, vec![]) },
    )
    .unwrap();
    assert_eq!(r.resume.libre, 39_060);
    assert_eq!(r.resume.document_lie_numero, d.numero);
    assert_eq!(lire(&conn, d.id).acomptes_recus.iter().map(|a| a.libre).collect::<Vec<_>>(), [39_060]);

    // La facture d'acompte émise : le chèque lui est affecté automatiquement.
    let a = transferts::facturer(&mut conn, d.id, DemandeFacture { acompte_pourcent: Some(3000), nature: NatureFacture::Acompte, ..Default::default() }).unwrap();
    let a = emettre(&mut conn, a.id).unwrap();
    assert_eq!(a.paiement.as_ref().map(|p| (p.etat, p.reste)), Some((EtatPaiement::Payee, 0)));
    assert_eq!(lire(&conn, d.id).acomptes_recus[0].libre, 0);
    // Ventilation de TVA enregistrée : 325,50 HT + 65,10 TVA.
    let (ttc, ht, tva): (i64, i64, i64) = conn
        .query_row("SELECT sum(montant_ttc), sum(base_ht), sum(tva) FROM affectations_tva", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap();
    assert_eq!((ttc, ht, tva), (39_060, 32_550, 6_510));

    // Un devis en cours qui a reçu un acompte (même annulé depuis) ne se supprime pas.
    let t20 = taux(&conn, 2000);
    let encours = ventes::creer(&mut conn, crate::ventes::tests::devis(d.client_id, vec![SaisieLigne::libre("Escalier", 1_000, 1_000_000, t20)])).unwrap();
    let acompte = repo::creer(&mut conn, SaisieReglement { document_lie_id: Some(encours.id), ..reglement(d.client_id, 10_00, vec![]) }).unwrap();
    repo::annuler(&mut conn, acompte.resume.id, Some("Mauvais devis".into())).unwrap();
    assert!(message(ventes::supprimer(&mut conn, encours.id).unwrap_err()).contains("acompte"));

    // Un acompte se rattache à un devis ou une commande de ce client.
    let autre = particulier(&mut conn, "Martin", None);
    assert!(repo::creer(&mut conn, SaisieReglement { document_lie_id: Some(d.id), ..reglement(autre, 10_00, vec![]) }).is_err());
    assert!(repo::creer(&mut conn, SaisieReglement { document_lie_id: Some(a.id), ..reglement(d.client_id, 10_00, vec![]) }).is_err());
}

#[test]
fn verrous_et_controles() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let client = particulier(&mut conn, "Dupont", None);
    let f = facture_emise(&mut conn, client, 100_00);
    let r = repo::creer(&mut conn, reglement(client, 20_00, vec![(echeance_nette(&f), 20_00)])).unwrap();
    assert!(r.modifiable);

    // Espèces : signalées au-delà de 1 000 €, en caisse (pas de banque).
    let especes = repo::creer(&mut conn, SaisieReglement { moyen: "especes".into(), ..reglement(client, 1_500_00, vec![]) }).unwrap();
    assert!(especes.avertissements[0].contains("L112-6"));
    assert_eq!(especes.banque_id, None);
    assert!(repo::creer(&mut conn, SaisieReglement { moyen: "inconnu".into(), ..reglement(client, 1_00, vec![]) }).is_err());
    assert!(repo::creer(&mut conn, reglement(client, 0, vec![])).is_err());

    // Exercice clôturé : plus de modification, ni de nouveau règlement à cette date.
    conn.execute("UPDATE exercices SET cloture = 1 WHERE ?1 BETWEEN date_debut AND date_fin", [aujourd_hui()]).unwrap();
    assert!(!repo::lire(&conn, r.resume.id).unwrap().modifiable);
    assert!(message(repo::annuler(&mut conn, r.resume.id, Some("Erreur".into())).unwrap_err()).contains("exercice clôturé"));
    assert!(repo::creer(&mut conn, reglement(client, 1_00, vec![])).is_err());

    // Les déclencheurs refusent ce que le code ne laisserait jamais passer.
    let e = echeance_nette(&f);
    assert!(conn
        .execute("INSERT INTO affectations (credit_type, reglement_id, debit_type, echeance_id, montant, date) VALUES ('reglement', ?1, 'echeance', ?2, 99999, '2026-01-01')", [r.resume.id, e])
        .is_err());
}

#[test]
fn plafond_d_encours_deduit_les_reglements() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let client = particulier(&mut conn, "Dupont", None);
    conn.execute("UPDATE clients SET encours_max = 15000 WHERE id = ?1", [client]).unwrap();
    let f = facture_emise(&mut conn, client, 100_00);
    let t20 = taux(&conn, 2000);
    let brouillon = ventes::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Suite", 1_000, 50_00 * 100, t20)])).unwrap();
    assert!(brouillon.avertissements.iter().any(|a| a.contains("Encours du client")), "{:?}", brouillon.avertissements);
    repo::creer(&mut conn, reglement(client, 120_00, vec![(echeance_nette(&f), 120_00)])).unwrap();
    let brouillon = lire(&conn, brouillon.id);
    assert!(!brouillon.avertissements.iter().any(|a| a.contains("Encours du client")), "règlement déduit");
}

// ---------------------------------------------------------------------------
// Étape 6B : remises de chèques, rejets, remboursements, reçus
// ---------------------------------------------------------------------------

use super::model::{SaisieCredit, SaisieRemboursement, SaisieRemise};
use super::{impression as pdf, remboursements, remises};

fn banque(conn: &Connection) -> i64 {
    conn.execute(
        "INSERT INTO banques (nom, domiciliation, iban, bic, par_defaut) VALUES ('Crédit Agricole', 'Agence de Lyon', 'FR7630006000011234567890189', 'AGRIFRPP', 1)",
        [],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn cheque(client: i64, montant: i64, numero: &str, affectations: Vec<(i64, i64)>) -> SaisieReglement {
    SaisieReglement {
        moyen: "cheque".into(),
        reference: Some(numero.into()),
        banque_emettrice: Some("LCL".into()),
        ..reglement(client, montant, affectations)
    }
}

fn demain() -> String {
    (chrono::Local::now().date_naive() + chrono::Duration::days(1)).format("%Y-%m-%d").to_string()
}

#[test]
fn remise_de_cheques_en_banque() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let b = banque(&conn);
    let client = particulier(&mut conn, "Dupont", None);
    let f = facture_emise(&mut conn, client, 100_00);
    let c1 = repo::creer(&mut conn, cheque(client, 120_00, "1234567", vec![(echeance_nette(&f), 120_00)])).unwrap();
    assert_eq!(c1.banque_id, None, "un chèque attend sa remise : pas encore de banque");
    let c2 = repo::creer(&mut conn, SaisieReglement { deposer_apres_le: Some(demain()), ..cheque(client, 50_00, "7654321", vec![]) }).unwrap();
    assert_eq!(remises::cheques_a_remettre(&conn, None).unwrap().len(), 2);

    // Un chèque à encaissement différé ne se remet pas avant sa date.
    let saisie = |cheques: Vec<i64>| SaisieRemise { date: aujourd_hui(), banque_id: Some(b), remarque: None, cheques };
    let refus = remises::creer(&mut conn, saisie(vec![c1.resume.id, c2.resume.id])).unwrap_err();
    assert!(message(refus).contains("ne se remet pas en banque avant"));
    assert!(remises::creer(&mut conn, SaisieRemise { banque_id: None, ..saisie(vec![c1.resume.id]) }).is_err());

    // Brouillon : pas de numéro ; supprimé, le chèque attend de nouveau.
    let r = remises::creer(&mut conn, saisie(vec![c1.resume.id])).unwrap();
    assert_eq!((r.resume.numero.as_deref(), r.resume.nombre, r.resume.total, r.resume.etat.as_str()), (None, 1, 120_00, "brouillon"));
    let apercu = pdf::pdf_bordereau(&conn, r.resume.id).unwrap();
    assert!(apercu.octets.starts_with(b"%PDF-") && !apercu.fige);
    assert!(repo::lire(&conn, c1.resume.id).unwrap().modifiable, "sur un bordereau en préparation, le chèque se modifie encore");
    assert!(remises::creer(&mut conn, saisie(vec![c1.resume.id])).is_err(), "déjà sur un bordereau");
    remises::supprimer(&mut conn, r.resume.id).unwrap();
    assert_eq!(repo::lire(&conn, c1.resume.id).unwrap().resume.remise_id, None);

    // Validé : numéro, banque des chèques, PDF archivé et servi tel quel ; plus rien ne change.
    let r = remises::creer(&mut conn, saisie(vec![c1.resume.id])).unwrap();
    let r = remises::valider(&mut conn, r.resume.id).unwrap();
    let annee = &aujourd_hui()[0..4];
    assert_eq!(r.resume.numero.as_deref(), Some(format!("RC{annee}-0001").as_str()));
    assert_eq!(r.resume.etat, "validee");
    let c1 = repo::lire(&conn, c1.resume.id).unwrap();
    assert_eq!(c1.banque_id, Some(b));
    assert!(c1.depose && !c1.modifiable && c1.affectable);
    let original = pdf::pdf_bordereau(&conn, r.resume.id).unwrap();
    assert!(original.fige);
    assert_eq!(pdf::pdf_bordereau(&conn, r.resume.id).unwrap().octets, original.octets);
    assert!(remises::supprimer(&mut conn, r.resume.id).is_err());
    assert!(conn.execute("DELETE FROM remises_cheques", []).is_err());
    assert!(conn.execute("UPDATE reglements_clients SET montant = 1 WHERE id = ?1", [c1.resume.id]).is_err());
    assert!(conn.execute("DELETE FROM fichiers_pieces", []).is_err());
    assert!(message(repo::annuler(&mut conn, c1.resume.id, Some("Erreur".into())).unwrap_err()).contains("remis en banque"));
    assert!(message(repo::corriger(&mut conn, c1.resume.id, cheque(client, 100_00, "1234567", vec![]), Some("Erreur".into())).unwrap_err()).contains("remis en banque"));
    // Le montant ne change plus ; la répartition, si.
    let refus = repo::repartir(&mut conn, c1.resume.id, cheque(client, 100_00, "1234567", vec![(echeance_nette(&f), 100_00)])).unwrap_err();
    assert!(message(refus).contains("seule sa répartition"));
    let c1 = repo::repartir(&mut conn, c1.resume.id, cheque(client, 120_00, "1234567", vec![(echeance_nette(&f), 100_00)])).unwrap();
    assert_eq!(c1.resume.libre, 20_00);
}

#[test]
fn cheque_rejete_apres_sa_remise() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let b = banque(&conn);
    let client = particulier(&mut conn, "Dupont", None);
    let f = facture_emise(&mut conn, client, 100_00);
    let c = repo::creer(&mut conn, cheque(client, 120_00, "1234567", vec![(echeance_nette(&f), 120_00)])).unwrap();
    let r = remises::creer(&mut conn, SaisieRemise { date: aujourd_hui(), banque_id: Some(b), remarque: None, cheques: vec![c.resume.id] }).unwrap();
    remises::valider(&mut conn, r.resume.id).unwrap();
    assert_eq!(etat(&conn, f.id).0, EtatPaiement::Payee);

    assert!(repo::rejeter(&mut conn, c.resume.id, "2000-01-01", None).is_err(), "pas avant la réception du chèque");
    assert!(repo::rejeter(&mut conn, c.resume.id, &demain(), None).is_err(), "pas un jour à venir");
    assert!(message(repo::rejeter(&mut conn, c.resume.id, &aujourd_hui(), Some("  ".into())).unwrap_err()).contains("motif"));
    let rejete = repo::rejeter(&mut conn, c.resume.id, &aujourd_hui(), Some("Sans provision".into())).unwrap();
    assert!(rejete.resume.rejete && !rejete.resume.annule && !rejete.modifiable && !rejete.affectable);
    assert_eq!(rejete.motif_rejet.as_deref(), Some("Sans provision"));
    assert_eq!(etat(&conn, f.id), (EtatPaiement::NonPayee, 0, 120_00), "la facture est de nouveau due");
    assert_eq!(statut::encours(&conn, client).unwrap(), 120_00);
    let annulees: i64 = conn.query_row("SELECT count(*) FROM affectations WHERE annulee_le IS NOT NULL", [], |r| r.get(0)).unwrap();
    assert_eq!(annulees, 1, "affectation annulée, conservée");
    assert!(repo::rejeter(&mut conn, c.resume.id, &aujourd_hui(), None).is_err(), "rejeté une seule fois");
    assert!(pdf::recu(&conn, c.resume.id).is_err(), "pas de reçu pour un chèque rejeté");
    let audit = crate::commun::audit::historique(&conn, "reglement", c.resume.id).unwrap();
    assert!(audit.iter().any(|a| a.details.as_ref().is_some_and(|d| d["action"] == "rejeter")));
}

#[test]
fn remboursements_des_credits() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let b = banque(&conn);
    let client = particulier(&mut conn, "Dupont", None);
    let autre = particulier(&mut conn, "Martin", None);

    // Avoir sur une facture déjà payée : 60 € de crédit, remboursés par chèque.
    let g = facture_emise(&mut conn, client, 200_00);
    repo::creer(&mut conn, reglement(client, 240_00, vec![(echeance_nette(&g), 240_00)])).unwrap();
    let partiel = transferts::crediter(&mut conn, g.id, NatureAvoir::Partiel).unwrap();
    let mut saisie = crate::ventes::model::SaisieDocument::depuis(&partiel);
    let i = saisie.lignes.iter().position(|l| l.type_ligne.a_un_montant()).unwrap();
    saisie.lignes[i].quantite = 250;
    let partiel = ventes::modifier(&mut conn, partiel.id, saisie).unwrap();
    let partiel = emettre(&mut conn, partiel.id).unwrap();
    let rembourser = |type_credit: &str, id: i64, montant: i64, total: i64| SaisieRemboursement {
        client_id: Some(client),
        date: aujourd_hui(),
        moyen: "cheque".into(),
        montant: total,
        banque_id: Some(b),
        reference: Some("0000042".into()),
        remarque: None,
        credits: vec![SaisieCredit { type_credit: type_credit.into(), id, montant }],
    };
    assert!(remboursements::creer(&mut conn, rembourser("avoir", partiel.id, 70_00, 70_00)).is_err(), "plus que le crédit");
    assert!(remboursements::creer(&mut conn, rembourser("avoir", partiel.id, 60_00, 50_00)).is_err(), "montant ≠ crédits");
    assert!(remboursements::creer(&mut conn, SaisieRemboursement { client_id: Some(autre), ..rembourser("avoir", partiel.id, 60_00, 60_00) }).is_err());
    assert!(remboursements::creer(&mut conn, SaisieRemboursement { moyen: "carte".into(), ..rembourser("avoir", partiel.id, 60_00, 60_00) }).is_err());
    let rb = remboursements::creer(&mut conn, rembourser("avoir", partiel.id, 60_00, 60_00)).unwrap();
    assert!(rb.numero.starts_with("RB"));
    assert_eq!(rb.credits, [partiel.numero.clone().unwrap()]);
    assert_eq!(lire(&conn, partiel.id).credit.unwrap().libre, 0);
    assert_eq!(statut::encours(&conn, client).unwrap(), 0);
    // Plus de crédit libre : l'avoir ne s'impute plus.
    let h = facture_emise(&mut conn, client, 10_00);
    assert!(repo::imputer_avoir(&mut conn, partiel.id, vec![SaisieAffectation { echeance_id: echeance_nette(&h), montant: 1_00 }]).is_err());
    assert!(message(remboursements::annuler(&mut conn, rb.id, None).unwrap_err()).contains("motif"));
    let rb = remboursements::annuler(&mut conn, rb.id, Some("Chèque perdu par la poste".into())).unwrap();
    assert!(rb.annule && !rb.modifiable);
    assert_eq!((rb.motif_annulation.as_deref(), rb.credits.clone()), (Some("Chèque perdu par la poste"), vec![partiel.numero.clone().unwrap()]));
    assert_eq!(lire(&conn, partiel.id).credit.unwrap().libre, 60_00, "le crédit redevient libre");
    assert!(remboursements::annuler(&mut conn, rb.id, Some("Encore".into())).is_err(), "annulé une seule fois");
    assert!(conn.execute("DELETE FROM reglements_clients WHERE id = ?1", [rb.id]).is_err());

    // Trop-perçu sur un règlement : 30 € remboursés ; le règlement ne se supprime ni ne se rejette plus.
    let k = facture_emise(&mut conn, client, 100_00);
    let r = repo::creer(&mut conn, reglement(client, 150_00, vec![(echeance_nette(&k), 120_00)])).unwrap();
    remboursements::creer(&mut conn, rembourser("reglement", r.resume.id, 30_00, 30_00)).unwrap();
    let r = repo::lire(&conn, r.resume.id).unwrap();
    assert_eq!((r.resume.libre, r.rembourse), (0, 30_00));
    assert!(message(repo::annuler(&mut conn, r.resume.id, Some("Erreur".into())).unwrap_err()).contains("remboursée"));
    assert!(repo::rejeter(&mut conn, r.resume.id, &aujourd_hui(), Some("Impayé".into())).is_err());
    // La répartition change toujours, dans la limite de ce qui n'est pas remboursé.
    assert!(repo::repartir(&mut conn, r.resume.id, reglement(client, 150_00, vec![(echeance_nette(&k), 120_00), (echeance_nette(&h), 12_00)])).is_err());
    let r = repo::repartir(&mut conn, r.resume.id, reglement(client, 150_00, vec![(echeance_nette(&k), 110_00)])).unwrap();
    assert_eq!((r.resume.libre, r.rembourse), (10_00, 30_00));
    // Le remboursement annulé reste dans la liste.
    let liste = remboursements::lister(&conn).unwrap();
    assert_eq!(liste.iter().map(|r| r.annule).collect::<Vec<_>>(), [false, true]);
}

// ---------------------------------------------------------------------------
// Encaissements inaltérables (conformité anti-fraude, migration 0047)
// ---------------------------------------------------------------------------

/// Affectations d'un règlement : (id, échéance, montant, annulée le, annulation saisie).
fn affectations_de(conn: &Connection, reglement: i64) -> Vec<(i64, Option<i64>, i64, Option<String>, bool)> {
    conn.prepare("SELECT id, echeance_id, montant, annulee_le, annulation_enregistree_le IS NOT NULL FROM affectations WHERE reglement_id = ?1 ORDER BY id")
        .unwrap()
        .query_map([reglement], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn repartir_sans_toucher_a_ce_qui_a_ete_recu() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let client = entreprise(&mut conn, "Hôtel du Lac", None);
    let f1 = facture_emise(&mut conn, client, 100_00);
    let f2 = facture_emise(&mut conn, client, 200_00);
    let (e1, e2) = (echeance_nette(&f1), echeance_nette(&f2));
    let r = repo::creer(&mut conn, reglement(client, 300_00, vec![(e1, 120_00), (e2, 100_00)])).unwrap();
    let avant = affectations_de(&conn, r.resume.id);

    // Même répartition : rien ne s'écrit, pas même au journal.
    repo::repartir(&mut conn, r.resume.id, reglement(client, 300_00, vec![(e1, 120_00), (e2, 100_00)])).unwrap();
    assert_eq!(affectations_de(&conn, r.resume.id), avant);
    assert_eq!(crate::commun::audit::historique(&conn, "reglement", r.resume.id).unwrap().len(), 1);

    // F2 réglée de 180 € : la part sur F1 garde son affectation, celle sur F2 est annulée à sa
    // propre date (jamais en vigueur) et remplacée.
    let r = repo::repartir(&mut conn, r.resume.id, SaisieReglement { remarque: Some("Virement groupé".into()), ..reglement(client, 300_00, vec![(e1, 120_00), (e2, 180_00)]) }).unwrap();
    assert_eq!((r.resume.libre, r.remarque.as_deref()), (0, Some("Virement groupé")));
    let apres = affectations_de(&conn, r.resume.id);
    assert_eq!(apres.len(), 3);
    assert_eq!(apres[0], avant[0], "part inchangée gardée");
    let (_, _, _, annulee, saisie) = &apres[1];
    assert_eq!((annulee.as_deref(), *saisie), (Some(aujourd_hui().as_str()), true), "annulée à sa propre date");
    assert_eq!((apres[2].1, apres[2].2, apres[2].3.as_deref()), (Some(e2), 180_00, None));
    assert_eq!(etat(&conn, f2.id), (EtatPaiement::Partielle, 180_00, 60_00));

    // Ce qui a été reçu ne change pas : chaque champ est refusé, avec le renvoi vers « Corriger ».
    let base = || reglement(client, 300_00, vec![(e1, 120_00), (e2, 180_00)]);
    let autre = particulier(&mut conn, "Martin", None);
    let refus = [
        (SaisieReglement { client_id: Some(autre), ..base() }, "clientId"),
        (SaisieReglement { date: jour(-1), ..base() }, "date"),
        (SaisieReglement { moyen: "carte".into(), ..base() }, "moyen"),
        (SaisieReglement { montant: 301_00, ..base() }, "montant"),
        (SaisieReglement { reference: Some("VIR-42".into()), ..base() }, "reference"),
    ];
    for (s, attendu) in refus {
        let AppError::Validation { champ, message } = repo::repartir(&mut conn, r.resume.id, s).unwrap_err() else { panic!("validation") };
        assert_eq!(champ, attendu);
        assert!(message.contains("Corriger"), "{message}");
    }
    // Les déclencheurs refusent ce que le code ne laisserait jamais passer.
    let id = r.resume.id;
    for sql in [
        "UPDATE reglements_clients SET montant = 1 WHERE id = ?1",
        "UPDATE reglements_clients SET date = '2000-01-01' WHERE id = ?1",
        "UPDATE reglements_clients SET moyen = 'especes', banque_id = NULL WHERE id = ?1",
        "UPDATE reglements_clients SET numero = 'X' WHERE id = ?1",
        "UPDATE reglements_clients SET date_rejet = date, nature_rejet = 'erreur', rejet_enregistre_le = 'x' WHERE id = ?1",
        "UPDATE affectations SET annulee_le = NULL WHERE reglement_id = ?1",
        "UPDATE affectations SET annulee_le = '2000-01-01' WHERE reglement_id = ?1 AND annulee_le IS NULL",
        "DELETE FROM affectations WHERE reglement_id = ?1",
        "DELETE FROM reglements_clients WHERE id = ?1",
    ] {
        assert!(conn.execute(sql, [id]).is_err(), "{sql}");
    }
    assert!(conn.execute("UPDATE reglements_clients SET remarque = 'Note' WHERE id = ?1", [id]).is_ok(), "la remarque change");
}

#[test]
fn corriger_un_reglement_l_annule_et_le_remplace() {
    use super::etats;
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let client = entreprise(&mut conn, "Hôtel du Lac", None);
    let f = facture_du(&mut conn, client, 1_000_00, &jour(-10));
    let e = echeance_nette(&f);
    // 1 020 € saisis au lieu de 1 200 €.
    let r = repo::creer(&mut conn, reglement_du(client, &jour(-5), 1_020_00, vec![(e, 1_020_00)])).unwrap();
    let corriger = |conn: &mut Connection, s: SaisieReglement, motif: Option<&str>| repo::corriger(conn, r.resume.id, s, motif.map(String::from));

    assert!(message(corriger(&mut conn, reglement_du(client, &jour(-5), 1_200_00, vec![(e, 1_200_00)]), None).unwrap_err()).contains("motif"));
    let meme = corriger(&mut conn, reglement_du(client, &jour(-5), 1_020_00, vec![(e, 1_020_00)]), Some("Rien")).unwrap_err();
    assert!(message(meme).contains("Rien n'a changé"));
    let n = corriger(&mut conn, reglement_du(client, &jour(-5), 1_200_00, vec![(e, 1_200_00)]), Some("Montant mal saisi")).unwrap();

    // Le nouveau : son numéro, la référence à l'ancien ; la facture payée.
    assert_ne!(n.resume.numero, r.resume.numero);
    assert_eq!((n.remplace_id, n.remplace_numero.as_deref()), (Some(r.resume.id), Some(r.resume.numero.as_str())));
    assert!(n.modifiable && !n.resume.rejete);
    assert_eq!(etat(&conn, f.id).0, EtatPaiement::Payee);
    // L'ancien : annulé à sa propre date, avec le motif et le lien vers le nouveau.
    let a = repo::lire(&conn, r.resume.id).unwrap();
    assert!(a.resume.annule && a.resume.rejete && !a.modifiable);
    assert_eq!((a.motif_rejet.as_deref(), a.remplace_par_id, a.remplace_par_numero.as_deref()), (Some("Montant mal saisi"), Some(n.resume.id), Some(n.resume.numero.as_str())));
    assert!(affectations_de(&conn, r.resume.id).iter().all(|x| x.3.as_deref() == Some(jour(-5).as_str()) && x.4));
    assert!(repo::corriger(&mut conn, r.resume.id, reglement_du(client, &jour(-5), 1_200_00, vec![]), Some("Encore".into())).is_err(), "un règlement annulé ne se corrige plus");
    // Une seule correction par règlement annulé, même en SQL.
    assert!(conn
        .execute("INSERT INTO reglements_clients (numero, client_id, date, moyen, montant, remplace_id) VALUES ('X1', ?1, ?2, 'virement', 1, ?3)", rusqlite::params![client, jour(-5), r.resume.id])
        .is_err());

    // L'annulé ne compte à aucune date : ni au relevé, ni à la situation, qui concordent.
    for n in [-10, -6, -5, -1, 0] {
        let releve = etats::releve(&conn, client, &jour(-30), &jour(n)).unwrap();
        let situation = etats::situation(&conn, client, &jour(n)).unwrap();
        assert_eq!(releve.solde_final, situation.solde, "au jour {n}");
    }
    let releve = etats::releve(&conn, client, &jour(-30), &aujourd_hui()).unwrap();
    assert_eq!(releve.mouvements.iter().map(|m| (m.nature, m.numero.clone())).collect::<Vec<_>>(), [("facture", f.numero.clone()), ("reglement", Some(n.resume.numero.clone()))]);
    assert_eq!(releve.solde_final, 0);
    // La liste garde les deux.
    let liste = repo::lister(&conn, Some(client), None).unwrap();
    assert_eq!(liste.iter().map(|x| (x.numero.clone(), x.annule)).collect::<Vec<_>>(), [(n.resume.numero.clone(), false), (r.resume.numero.clone(), true)]);
    // Journal : l'annulation de l'ancien (motif, remplaçant), la création du nouveau (remplacé).
    let audit = crate::commun::audit::historique(&conn, "reglement", r.resume.id).unwrap();
    let correction = audit.iter().find(|x| x.details.as_ref().is_some_and(|d| d["action"] == "corriger")).unwrap();
    assert_eq!(correction.details.as_ref().unwrap()["remplacePar"], n.resume.numero.as_str());
    let audit = crate::commun::audit::historique(&conn, "reglement", n.resume.id).unwrap();
    assert_eq!(audit[0].details.as_ref().unwrap()["remplace"], r.resume.numero.as_str());
}

#[test]
fn recu_de_paiement() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let client = particulier(&mut conn, "Dupont", None);
    let f = facture_emise(&mut conn, client, 100_00);
    let r = repo::creer(&mut conn, SaisieReglement { moyen: "especes".into(), ..reglement(client, 150_00, vec![(echeance_nette(&f), 120_00)]) }).unwrap();
    let recu = pdf::recu(&conn, r.resume.id).unwrap();
    assert!(recu.octets.starts_with(b"%PDF-"));
    assert!(recu.nom.starts_with("Reçu RG") && recu.nom.ends_with("Jean Dupont.pdf"), "{}", recu.nom);
    assert_eq!(pdf::recu(&conn, r.resume.id).unwrap().octets, recu.octets, "reproductible");
}

// ---------------------------------------------------------------------------
// États (étape 6D) : relevé, situation, balance âgée, débiteurs à une date.
// ---------------------------------------------------------------------------

fn jour(n: i64) -> String {
    crate::relances::propositions::plus_jours(&aujourd_hui(), n)
}

/// Facture de `ht` centimes HT à 20 %, émise (à réception) le jour `date`.
fn facture_du(conn: &mut Connection, client: i64, ht: i64, date: &str) -> DocumentDetail {
    let t20 = taux(conn, 2000);
    let f = ventes::creer(conn, facture(client, vec![SaisieLigne::libre("Travaux", 1_000, ht * 100, t20)])).unwrap();
    crate::ventes::emission::emettre(conn, f.id, Some(date.into())).unwrap()
}

fn reglement_du(client: i64, date: &str, montant: i64, affectations: Vec<(i64, i64)>) -> SaisieReglement {
    SaisieReglement { date: date.into(), ..reglement(client, montant, affectations) }
}

#[test]
fn releve_et_situation_concordent() {
    use super::etats;
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let hotel = entreprise(&mut conn, "Hôtel du Lac", None);

    let f1 = facture_du(&mut conn, hotel, 1_000_00, &jour(-100));
    let e1 = echeance_nette(&f1);
    let r1 = repo::creer(
        &mut conn,
        SaisieReglement { moyen: "cheque".into(), reference: Some("1234567".into()), ..reglement_du(hotel, &jour(-90), 500_00, vec![(e1, 500_00)]) },
    )
    .unwrap();
    let f2 = facture_du(&mut conn, hotel, 500_00, &jour(-60));
    let a1 = transferts::crediter(&mut conn, f2.id, NatureAvoir::Annulation).unwrap();
    crate::ventes::emission::emettre(&mut conn, a1.id, Some(jour(-50))).unwrap();
    repo::creer(&mut conn, reglement_du(hotel, &jour(-40), 100_00, vec![])).unwrap();
    repo::rejeter(&mut conn, r1.resume.id, &jour(-30), Some("Provision insuffisante".into())).unwrap();
    repo::creer(
        &mut conn,
        SaisieReglement {
            ecarts: vec![SaisieAffectation { echeance_id: e1, montant: 50 }],
            ..reglement_du(hotel, &jour(-20), 1_199_50, vec![(e1, 1_199_50)])
        },
    )
    .unwrap();

    // Solde à chaque date : le relevé depuis le début et la situation disent la même chose.
    let attendus = [(-101, 0), (-100, 1_200_00), (-90, 700_00), (-60, 1_300_00), (-50, 700_00), (-40, 600_00), (-30, 1_100_00), (-20, -100_00), (0, -100_00)];
    for (n, solde) in attendus {
        let r = etats::releve(&conn, hotel, &jour(-200), &jour(n)).unwrap();
        let s = etats::situation(&conn, hotel, &jour(n)).unwrap();
        assert_eq!((r.solde_final, s.solde), (solde, solde), "au jour {n}");
    }
    // Aujourd'hui, la situation est celle du compte.
    assert_eq!(statut::situation_client(&conn, hotel).unwrap().solde, -100_00);

    // Relevé d'une période : solde à la veille, mouvements, et le rejet (après la période) absent.
    let r = etats::releve(&conn, hotel, &jour(-95), &jour(-35)).unwrap();
    assert_eq!(r.solde_initial, 1_200_00);
    let natures: Vec<(&str, i64, i64, i64)> = r.mouvements.iter().map(|m| (m.nature, m.debit, m.credit, m.solde)).collect();
    assert_eq!(
        natures,
        [("reglement", 0, 500_00, 700_00), ("facture", 600_00, 0, 1_300_00), ("avoir", 0, 600_00, 700_00), ("reglement", 0, 100_00, 600_00)]
    );
    assert_eq!((r.total_debit, r.total_credit, r.solde_final), (600_00, 1_200_00, 600_00));
    assert_eq!(r.mouvements[0].libelle, "Règlement par chèque n°\u{a0}1234567");
    // La situation à la fin de la période : F1 en partie réglée (le rejet n'a pas encore eu lieu),
    // F2 annulée par son avoir, le règlement non affecté en crédit.
    let s = etats::situation(&conn, hotel, &jour(-35)).unwrap();
    let elements: Vec<(&str, i64)> = s.elements.iter().map(|e| (e.type_element, e.reste)).collect();
    assert_eq!(elements, [("echeance", 700_00), ("reglement", -100_00)]);
    assert_eq!((s.echu, s.a_echoir, s.credits, s.solde), (700_00, 0, 100_00, 600_00));
    assert_eq!(s.elements[0].jours_retard, 65);

    // Toute la période : rejet, puis règlement et écart ; le relevé finit au solde du compte.
    let r = etats::releve(&conn, hotel, &jour(-100), &aujourd_hui()).unwrap();
    let natures: Vec<&str> = r.mouvements.iter().map(|m| m.nature).collect();
    assert_eq!(natures, ["facture", "reglement", "facture", "avoir", "reglement", "rejet", "reglement", "ecart"]);
    assert_eq!(r.mouvements[5].libelle, "Règlement rejeté : Provision insuffisante");
    assert_eq!(r.mouvements[0].echeance.as_deref(), Some(jour(-100).as_str()));

    // Contrôles.
    assert!(etats::releve(&conn, hotel, &jour(0), &jour(-1)).is_err());
    assert!(etats::situation(&conn, hotel, "13/12/2026").is_err());
    assert!(etats::situation(&conn, 9_999, &jour(0)).is_err());
}

#[test]
fn balance_agee_par_anciennete() {
    use super::etats;
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let hotel = entreprise(&mut conn, "Hôtel du Lac", None);
    let dupont = particulier(&mut conn, "Dupont", None);
    facture_emise(&mut conn, hotel, 1_000_00);
    repo::creer(&mut conn, reglement(hotel, 50_00, vec![])).unwrap();
    // Un client qui n'a qu'un crédit figure aussi, en négatif.
    repo::creer(&mut conn, reglement(dupont, 30_00, vec![])).unwrap();

    let tranche = |n: i64| -> [i64; 5] {
        let b = etats::balance_agee(&conn, &jour(n)).unwrap();
        let l = b.lignes.iter().find(|l| l.client_id == hotel).unwrap();
        [l.non_echu, l.de1a30, l.de31a60, l.de61a90, l.plus90]
    };
    let t = 1_200_00;
    assert_eq!(tranche(0), [t, 0, 0, 0, 0], "le jour de l'échéance : non échu");
    assert_eq!(tranche(1), [0, t, 0, 0, 0]);
    assert_eq!(tranche(30), [0, t, 0, 0, 0]);
    assert_eq!(tranche(31), [0, 0, t, 0, 0]);
    assert_eq!(tranche(60), [0, 0, t, 0, 0]);
    assert_eq!(tranche(61), [0, 0, 0, t, 0]);
    assert_eq!(tranche(90), [0, 0, 0, t, 0]);
    assert_eq!(tranche(91), [0, 0, 0, 0, t]);

    let b = etats::balance_agee(&conn, &jour(45)).unwrap();
    let noms: Vec<(&str, i64, i64, i64)> = b.lignes.iter().map(|l| (l.client_nom.as_str(), l.du, l.credits, l.solde)).collect();
    assert_eq!(noms, [("Hôtel du Lac", 1_200_00, 50_00, 1_150_00), ("Jean Dupont", 0, 30_00, -30_00)]);
    assert_eq!((b.total.de31a60, b.total.du, b.total.credits, b.total.solde), (1_200_00, 1_200_00, 80_00, 1_120_00));
    // Avant la facture, rien.
    assert!(etats::balance_agee(&conn, &jour(-1)).unwrap().lignes.is_empty());
}

#[test]
fn debiteurs_du_plus_echu_au_moins_echu() {
    use super::etats;
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let a = entreprise(&mut conn, "Atelier Bois", None);
    let b = entreprise(&mut conn, "Boulangerie Roux", None);
    let c = entreprise(&mut conn, "Cave Martin", None);
    conn.execute("UPDATE clients SET telephone = '04 78 00 00 00', encours_max = 500000 WHERE id = ?1", [a]).unwrap();

    facture_du(&mut conn, a, 1_000_00, &jour(-10));
    let fb = facture_du(&mut conn, b, 3_000_00, &jour(-5));
    repo::creer(&mut conn, reglement_du(b, &jour(-5), 3_000_00, vec![(echeance_nette(&fb), 3_000_00)])).unwrap();
    let fc = facture_du(&mut conn, c, 5_000_00, &jour(-2));
    // Échéance reportée dans 30 jours : rien d'échu.
    conn.execute("UPDATE echeances_clients SET date_report = ?1 WHERE document_id = ?2", rusqlite::params![jour(30), fc.id]).unwrap();
    crate::relances::repo::creer(
        &mut conn,
        &crate::relances::model::DemandeRelance { client_id: a, niveau: 1, canal: "telephone".into(), note: Some("Appel au comptable".into()) },
        &aujourd_hui(),
        false,
    )
    .unwrap();

    let liste = etats::debiteurs(&conn, &aujourd_hui()).unwrap();
    let ordre: Vec<(&str, i64, i64)> = liste.iter().map(|d| (d.client_nom.as_str(), d.echu, d.du)).collect();
    assert_eq!(ordre, [("Atelier Bois", 1_200_00, 1_200_00), ("Boulangerie Roux", 600_00, 600_00), ("Cave Martin", 0, 6_000_00)]);
    let (da, db, dc) = (&liste[0], &liste[1], &liste[2]);
    assert_eq!((da.retard_max, da.plus_ancienne_echeance.as_deref(), da.telephone.as_deref()), (10, Some(jour(-10).as_str()), Some("04 78 00 00 00")));
    assert_eq!((da.derniere_relance_niveau, da.encours_max, da.delai_moyen, da.nombre_factures), (Some(1), Some(5_000_00), None, 1));
    assert_eq!((db.delai_moyen, db.dernier_reglement.as_deref()), (Some(0), Some(jour(-5).as_str())));
    assert_eq!((dc.retard_max, dc.plus_ancienne_echeance.as_deref()), (0, Some(jour(30).as_str())));

    // Six jours plus tôt, seul l'atelier devait quelque chose.
    let avant = etats::debiteurs(&conn, &jour(-6)).unwrap();
    assert_eq!(avant.iter().map(|d| d.client_id).collect::<Vec<_>>(), [a]);
    assert_eq!(avant[0].derniere_relance_niveau, None, "la relance est postérieure");
}

#[test]
fn releves_et_etats_imprimes() {
    use super::model::ModeReleve;
    use super::releves;
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let hotel = entreprise(&mut conn, "Hôtel du Lac", None);
    let f = facture_du(&mut conn, hotel, 1_000_00, &jour(-40));
    repo::creer(&mut conn, reglement_du(hotel, &jour(-20), 400_00, vec![(echeance_nette(&f), 400_00)])).unwrap();

    let pdf = |p: crate::impression::pieces::PdfPiece| {
        assert!(p.octets.starts_with(b"%PDF-"), "{}", p.nom);
        p
    };
    let r = pdf(releves::pdf_releve(&conn, hotel, ModeReleve::Releve, &jour(-60), &aujourd_hui()).unwrap());
    assert!(r.nom.starts_with("Relevé de compte - Hôtel du Lac - ") && r.nom.ends_with(".pdf"), "{}", r.nom);
    pdf(releves::pdf_releve(&conn, hotel, ModeReleve::Situation, &aujourd_hui(), &aujourd_hui()).unwrap());
    pdf(releves::pdf_balance_agee(&conn, &jour(45)).unwrap());
    pdf(releves::pdf_debiteurs(&conn, &aujourd_hui()).unwrap());
    // Un compte vide s'imprime aussi.
    let vide = particulier(&mut conn, "Dupont", None);
    pdf(releves::pdf_releve(&conn, vide, ModeReleve::Situation, &aujourd_hui(), &aujourd_hui()).unwrap());
    // Rien n'a encore été envoyé à ce client.
    assert!(crate::impression::pieces::pdf(&conn, crate::impression::pieces::TypePiece::Releve, hotel).is_err());
}

#[test]
fn releve_envoye_par_email() {
    use std::time::Duration;

    use super::model::ModeReleve;
    use super::releves;
    use crate::email::envoi::SaisieEnvoi;
    use crate::email::tests::{chemin, puits, regler};
    use crate::impression::pieces::{self, TypePiece};
    crate::email::coffre::pour_les_tests();
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let base = chemin("releves");
    let (port, recus) = puits();
    regler(&conn, &base, port);
    let hotel = entreprise(&mut conn, "Hôtel du Lac", None);
    conn.execute("UPDATE clients SET email = 'compta@hotel-du-lac.fr' WHERE id = ?1", [hotel]).unwrap();
    facture_emise(&mut conn, hotel, 100_00);

    let au = aujourd_hui();
    let p = releves::preparer_envoi(&conn, &base, hotel, ModeReleve::Situation, &au).unwrap();
    assert_eq!(p.a, "compta@hotel-du-lac.fr");
    assert!(p.objet.starts_with("Relevé de compte : ") && !p.objet.contains('{'), "{}", p.objet);
    assert!(p.corps.contains("Veuillez trouver ci-joint le relevé de votre compte."), "{}", p.corps);
    assert!(p.piece_jointe.starts_with("Situation de compte - Hotel du Lac"), "{}", p.piece_jointe);

    let saisie = SaisieEnvoi { a: p.a.clone(), cc: String::new(), objet: p.objet.clone(), corps: p.corps.clone() };
    let pret = releves::preparer_message(&conn, &base, hotel, ModeReleve::Situation, &au, &au, &saisie).unwrap();
    crate::email::envoi::envoyer(&pret.canal).unwrap();
    releves::journaliser(&mut conn, &pret, None).unwrap();
    let recu = recus.recv_timeout(Duration::from_secs(10)).expect("email reçu");
    assert!(recu.rcpt.contains(&"compta@hotel-du-lac.fr".to_string()));
    assert_eq!(recu.contenu.matches("Content-Type: application/pdf").count(), 1);

    let journal: i64 =
        conn.query_row("SELECT count(*) FROM envois_email WHERE document_type = 'releve' AND document_id = ?1 AND statut = 'envoye'", [hotel], |x| x.get(0)).unwrap();
    assert_eq!(journal, 1);
    // Archivé, rattaché au client : c'est le dernier relevé envoyé.
    let dernier = pieces::pdf(&conn, TypePiece::Releve, hotel).unwrap();
    assert!(dernier.fige && dernier.octets.starts_with(b"%PDF-"));
    // Pas dans le journal des emails des documents de vente.
    assert!(crate::email::envoi::lister(&conn, hotel).unwrap().is_empty());
    // Sans destinataire : refusé.
    assert!(releves::preparer_message(&conn, &base, hotel, ModeReleve::Situation, &au, &au, &SaisieEnvoi { a: String::new(), ..saisie }).is_err());
}

