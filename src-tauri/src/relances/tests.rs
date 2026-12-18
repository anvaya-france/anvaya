//! Tests des relances (étape 6C) : propositions selon les délais, l'intervalle, le litige, la date
//! convenue et la suspension ; pénalités et indemnité des professionnels ; relances figées ;
//! lettre et impression groupée ; email avec la lettre et les factures.

use std::time::Duration;

use rusqlite::Connection;

use super::model::{DemandeRelance, ReglagesRelances, SaisieSuiviEcheance};
use super::{lettres, parametres, penalites, propositions, repo};
use crate::db::ouvrir_en_memoire;
use crate::error::AppError;
use crate::reglements::statut;
use crate::ventes::model::{DocumentDetail, SaisieLigne};
use crate::ventes::repo::{self as ventes, aujourd_hui};
use crate::ventes::tests::{emettre, entreprise, facture, particulier, societe_complete, taux};

fn message(e: AppError) -> String {
    match e {
        AppError::Validation { message, .. } | AppError::Doublon { message, .. } | AppError::Base { message } => message,
    }
}

/// Le jour dans `n` jours (les factures sont émises aujourd'hui, payables à réception).
fn dans(n: i64) -> String {
    propositions::plus_jours(&aujourd_hui(), n)
}

fn facture_emise(conn: &mut Connection, client: i64, ht: i64) -> DocumentDetail {
    let t20 = taux(conn, 2000);
    let f = ventes::creer(conn, facture(client, vec![SaisieLigne::libre("Travaux", 1_000, ht * 100, t20)])).unwrap();
    emettre(conn, f.id).unwrap()
}

fn echeance(f: &DocumentDetail) -> i64 {
    f.paiement.as_ref().unwrap().echeances[0].id
}

fn demande(client: i64, niveau: i64, canal: &str) -> DemandeRelance {
    DemandeRelance { client_id: client, niveau, canal: canal.into(), note: None }
}

#[test]
fn propositions_selon_les_delais() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let hotel = entreprise(&mut conn, "Hôtel du Lac", None);
    conn.execute("UPDATE clients SET email = 'compta@hotel-du-lac.fr' WHERE id = ?1", [hotel]).unwrap();
    let f = facture_emise(&mut conn, hotel, 1_000_00);

    // Pas avant le délai du premier niveau (7 jours de retard).
    assert!(propositions::a_faire(&conn, &dans(3)).unwrap().is_empty());
    let p = propositions::a_faire(&conn, &dans(8)).unwrap();
    assert_eq!(p.len(), 1);
    assert_eq!((p[0].niveau, p[0].canal.as_str(), p[0].total_du, p[0].penalites, p[0].indemnites), (1, "email", 1_200_00, 0, 0));
    assert_eq!(p[0].date_limite, dans(16), "date limite : relance + 8 jours");
    assert!(p[0].a_faire);

    let r1 = repo::creer(&mut conn, &demande(hotel, 1, "lettre"), &dans(8), false).unwrap();
    let r1 = repo::lire(&conn, r1).unwrap();
    assert!(r1.resume.numero.starts_with('R'));
    assert_eq!(r1.resume.factures, [f.numero.clone().unwrap()]);
    assert!(r1.corps.contains("Sauf erreur ou omission") && r1.corps.contains(f.numero.as_deref().unwrap()), "{}", r1.corps);
    assert_eq!(statut::echeances_ouvertes(&conn, Some(hotel), None).unwrap()[0].derniere_relance_niveau, Some(1));
    // Relances figées.
    assert!(conn.execute("UPDATE relances SET objet = 'x'", []).is_err());
    assert!(conn.execute("DELETE FROM relances", []).is_err());
    assert!(conn.execute("DELETE FROM relances_lignes", []).is_err());

    // Pas deux relances à moins de 10 jours ; puis le niveau 2, avec pénalités et indemnité.
    assert!(propositions::a_faire(&conn, &dans(12)).unwrap().is_empty());
    let p = propositions::a_faire(&conn, &dans(22)).unwrap();
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].niveau, 2);
    let attendues = penalites::interets(1_200_00, &aujourd_hui(), &dans(22), &[], 825);
    assert_eq!((p[0].penalites, p[0].indemnites), (attendues, penalites::INDEMNITE_FORFAITAIRE));
    assert_eq!(p[0].total_reclame, 1_200_00 + attendues + 40_00);

    // Litige : plus proposé, ni à la demande.
    let e = echeance(&f);
    repo::modifier_suivi(&mut conn, e, SaisieSuiviEcheance { litige: true, motif_litige: Some("Porte abîmée".into()), ..Default::default() }).unwrap();
    assert!(propositions::a_faire(&conn, &dans(22)).unwrap().is_empty());
    assert!(message(propositions::pour_client(&conn, &dans(22), hotel, None).unwrap_err()).contains("litige"));
    // Date convenue : le retard part d'elle.
    repo::modifier_suivi(&mut conn, e, SaisieSuiviEcheance { date_report: Some(dans(20)), ..Default::default() }).unwrap();
    assert!(propositions::a_faire(&conn, &dans(22)).unwrap().is_empty(), "2 jours de retard sur la date convenue");
    assert!(repo::modifier_suivi(&mut conn, e, SaisieSuiviEcheance { date_report: Some("2000-01-01".into()), ..Default::default() }).is_err());
    repo::modifier_suivi(&mut conn, e, SaisieSuiviEcheance::default()).unwrap();
    assert!(conn.execute("UPDATE echeances_clients SET date_echeance = '2000-01-01'", []).is_err(), "la date de la facture ne change pas");

    // Client suspendu : plus proposé ; à la demande, avec un avertissement.
    repo::suspendre(&mut conn, hotel, true, Some("Échéancier accordé".into())).unwrap();
    assert!(propositions::a_faire(&conn, &dans(22)).unwrap().is_empty());
    let manuel = propositions::pour_client(&conn, &dans(22), hotel, None).unwrap();
    assert!(manuel.avertissements.iter().any(|a| a.contains("Échéancier accordé")));
    repo::suspendre(&mut conn, hotel, false, None).unwrap();

    // Mise en demeure : ensuite, plus aucune proposition (contentieux).
    repo::creer(&mut conn, &demande(hotel, 2, "lettre"), &dans(22), false).unwrap();
    let r3 = repo::creer(&mut conn, &demande(hotel, 3, "lettre"), &dans(40), false).unwrap();
    let r3 = repo::lire(&conn, r3).unwrap();
    assert!(r3.resume.penalites > 0 && r3.resume.indemnites == 40_00);
    assert!(propositions::a_faire(&conn, &dans(120)).unwrap().is_empty());
    assert_eq!(repo::lister(&conn, Some(hotel), None).unwrap().len(), 3);
    assert_eq!(repo::lister(&conn, None, Some(f.id)).unwrap().len(), 3);
}

#[test]
fn particulier_sans_penalites_et_minimum() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let dupont = particulier(&mut conn, "Dupont", None);
    facture_emise(&mut conn, dupont, 1_000_00);
    let p = propositions::pour_client(&conn, &dans(30), dupont, Some(3)).unwrap();
    assert_eq!((p.penalites, p.indemnites, p.canal.as_str()), (0, 0, "lettre"), "particulier : rien de plus, pas d'email : lettre");
    assert!(p.avertissements.is_empty() || p.avertissements.iter().all(|a| !a.contains("suspendues")));

    // Montant minimum.
    let mut r = parametres::lire_reglages(&conn).unwrap();
    r.parametres.montant_minimum = 2_000_00;
    parametres::enregistrer(&mut conn, r.clone()).unwrap();
    assert!(propositions::a_faire(&conn, &dans(30)).unwrap().is_empty());

    // Réglages contrôlés : variable inconnue, délais dans l'ordre.
    let mut faux: ReglagesRelances = r.clone();
    faux.niveaux[0].corps_lettre = "Bonjour {inconnue}".into();
    assert!(message(parametres::enregistrer(&mut conn, faux).unwrap_err()).contains("Variable inconnue"));
    let mut faux = r.clone();
    faux.niveaux[1].delai_jours = 1;
    assert!(parametres::enregistrer(&mut conn, faux).is_err());
}

#[test]
fn lettres_de_relance() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let hotel = entreprise(&mut conn, "Hôtel du Lac", None);
    let dupont = particulier(&mut conn, "Dupont", None);
    facture_emise(&mut conn, hotel, 500_00);
    facture_emise(&mut conn, dupont, 200_00);

    // Le texte de la mise en demeure : pénalités, indemnité, tableau et total réclamé.
    let prop = propositions::pour_client(&conn, &dans(40), hotel, Some(3)).unwrap();
    let n = parametres::niveau(&conn, 3).unwrap();
    let p = parametres::lire(&conn).unwrap();
    let e = crate::impression::emetteur::actuel(&conn).unwrap();
    let t = lettres::textes(&conn, &prop, &n, &p, &e).unwrap();
    assert!(t.avant.iter().any(|x| x.contains("demeurent impayées")));
    assert!(t.apres.iter().any(|x| x.contains("pénalités de retard au taux annuel de 8,25 %") && x.contains("40 € par facture")));
    assert!(t.apres.iter().any(|x| x.contains("mettons en demeure")));
    let donnees = lettres::donnees_lettre(&conn, &prop, &n, &p, &t, Some("R2026-0001"), &dans(40)).unwrap();
    assert_eq!(donnees["mention"], "Lettre recommandée avec accusé de réception");
    let totaux: Vec<&str> = donnees["tableau"]["totaux"].as_array().unwrap().iter().map(|x| x["libelle"].as_str().unwrap()).collect();
    assert_eq!(totaux, ["Restant dû", "Pénalités de retard (8,25 % l'an)", "Indemnité forfaitaire de recouvrement", "Total réclamé"]);

    // Lettres faites, archivées, imprimées ensemble ; un appel n'a pas de lettre.
    let a = repo::creer(&mut conn, &demande(hotel, 3, "lettre"), &dans(40), false).unwrap();
    let b = repo::creer(&mut conn, &demande(dupont, 1, "lettre"), &dans(40), false).unwrap();
    let pdf = lettres::pdf_relance(&conn, a).unwrap();
    assert!(pdf.fige && pdf.octets.starts_with(b"%PDF-"));
    let ensemble = lettres::imprimer(&conn, &[a, b]).unwrap();
    assert!(ensemble.starts_with(b"%PDF-"));
    let appel = repo::creer(&mut conn, &DemandeRelance { note: Some("Paiement promis vendredi".into()), ..demande(dupont, 2, "telephone") }, &dans(41), false).unwrap();
    let appel = repo::lire(&conn, appel).unwrap();
    assert_eq!((appel.resume.canal.as_str(), appel.note.as_deref()), ("telephone", Some("Paiement promis vendredi")));
    assert!(lettres::pdf_relance(&conn, appel.resume.id).is_err());
    assert_eq!(statut::echeances_ouvertes(&conn, Some(dupont), None).unwrap()[0].derniere_relance_niveau, Some(2), "l'appel compte comme un niveau");
    // Email demandé sans réglage ni adresse : refusé.
    assert!(repo::creer(&mut conn, &demande(dupont, 3, "email"), &dans(60), true).is_err());
}

#[test]
fn email_de_relance_avec_la_lettre_et_les_factures() {
    use crate::email::tests::{chemin, puits, regler};
    crate::email::coffre::pour_les_tests();
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let base = chemin("relances");
    let (port, recus) = puits();
    regler(&conn, &base, port);
    let hotel = entreprise(&mut conn, "Hôtel du Lac", None);
    conn.execute("UPDATE clients SET email = 'compta@hotel-du-lac.fr' WHERE id = ?1", [hotel]).unwrap();
    facture_emise(&mut conn, hotel, 100_00);
    facture_emise(&mut conn, hotel, 200_00);

    let id = repo::creer(&mut conn, &demande(hotel, 2, "email"), &dans(25), true).unwrap();
    assert_eq!(repo::lire(&conn, id).unwrap().resume.statut_envoi.as_deref(), Some("a_envoyer"));
    let pret = repo::preparer_email(&conn, &base, id).unwrap();
    crate::email::envoi::envoyer(&pret.canal).unwrap();
    repo::journaliser(&mut conn, &pret, None).unwrap();
    let recu = recus.recv_timeout(Duration::from_secs(10)).expect("email reçu");
    assert!(recu.rcpt.contains(&"compta@hotel-du-lac.fr".to_string()));
    assert_eq!(recu.contenu.matches("Content-Type: application/pdf").count(), 3, "la lettre et les deux factures");
    assert!(recu.contenu.contains("Relance"));
    let r = repo::lire(&conn, id).unwrap();
    assert_eq!(r.resume.statut_envoi.as_deref(), Some("envoye"));
    let journal: i64 = conn.query_row("SELECT count(*) FROM envois_email WHERE document_type = 'relance' AND document_id = ?1", [id], |x| x.get(0)).unwrap();
    assert_eq!(journal, 1);
}

#[test]
fn relance_dans_la_langue_du_client() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let hotel = entreprise(&mut conn, "Hotel on the Lake", None);
    facture_emise(&mut conn, hotel, 1_000_00);
    conn.execute("UPDATE clients SET langue = 'en-GB' WHERE id = ?1", [hotel]).unwrap();
    let r = repo::creer(&mut conn, &demande(hotel, 1, "lettre"), &dans(8), false).unwrap();
    let langue: String = conn.query_row("SELECT langue FROM relances WHERE id = ?1", [r], |x| x.get(0)).unwrap();
    assert_eq!(langue, "en-GB", "la langue du client au jour de la relance");
    // Changer ensuite la langue du client ne touche pas la relance faite, qui reste figée.
    conn.execute("UPDATE clients SET langue = 'fr' WHERE id = ?1", [hotel]).unwrap();
    let langue: String = conn.query_row("SELECT langue FROM relances WHERE id = ?1", [r], |x| x.get(0)).unwrap();
    assert_eq!(langue, "en-GB");
    assert!(conn.execute("UPDATE relances SET langue = 'fr' WHERE id = ?1", [r]).is_err());
}
