//! Tests de la comptabilité (étape 10A) : écritures des factures, avoirs, règlements, remises de
//! chèques, rejets, remboursements, écarts ; TVA sur les encaissements ; file des sources,
//! lignes gardées, contre-passation d'une écriture validée et réglages qui ne la touchent pas ;
//! exercices créés ; anomalies.

use std::collections::BTreeMap;

use rusqlite::Connection;

use super::model::Ecriture;
use super::{parametres, repo};
use crate::db::ouvrir_en_memoire;
use crate::reglements::model::{SaisieAffectation, SaisieCredit, SaisieRemboursement, SaisieReglement, SaisieRemise};
use crate::reglements::{remboursements, remises, repo as reglements};
use crate::relances::propositions::plus_jours;
use crate::commun::calcul::RemiseGlobale;
use crate::ventes::model::{DemandeFacture, DocumentDetail, SaisieLigne};
use crate::ventes::repo::{self as ventes, aujourd_hui};
use crate::ventes::tests::{devis_tilleuls, emettre, facture, particulier, societe_complete, taux};
use crate::ventes::{transferts, NatureAvoir, NatureFacture};

/// Base avec une société, un exercice couvrant l'an dernier et cette année, la comptabilité
/// commençant au début de l'an dernier.
fn base() -> Connection {
    let conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let annee: i32 = aujourd_hui()[..4].parse().unwrap();
    conn.execute("UPDATE exercices SET date_debut = ?1", [format!("{}-01-01", annee - 1)]).unwrap();
    conn.execute("UPDATE parametres_comptabilite SET debut = ?1", [format!("{}-01-01", annee - 1)]).unwrap();
    conn
}

fn ligne(designation: &str, unite: &str, quantite: i64, prix: i64, t: i64) -> SaisieLigne {
    SaisieLigne { unite: Some(unite.into()), ..SaisieLigne::libre(designation, quantite, prix, t) }
}

fn facture_du(conn: &mut Connection, client: i64, lignes: Vec<SaisieLigne>, date: &str, reglage: impl FnOnce(&mut crate::ventes::model::SaisieDocument)) -> DocumentDetail {
    let mut s = facture(client, lignes);
    reglage(&mut s);
    let f = ventes::creer(conn, s).unwrap();
    crate::ventes::emission::emettre(conn, f.id, Some(date.into())).unwrap()
}

fn echeance(d: &DocumentDetail, nature: crate::reglements::model::NatureEcheance) -> i64 {
    d.paiement.as_ref().unwrap().echeances.iter().find(|e| e.nature == nature).unwrap().id
}

fn net(d: &DocumentDetail) -> i64 {
    echeance(d, crate::reglements::model::NatureEcheance::Net)
}

fn reglement(client: i64, date: &str, moyen: &str, montant: i64, affectations: Vec<(i64, i64)>) -> SaisieReglement {
    SaisieReglement {
        client_id: Some(client),
        date: date.into(),
        moyen: moyen.into(),
        montant,
        reference: (moyen == "cheque").then(|| "1234567".into()),
        banque_emettrice: (moyen == "cheque").then(|| "LCL".into()),
        affectations: affectations.into_iter().map(|(echeance_id, montant)| SaisieAffectation { echeance_id, montant }).collect(),
        ..Default::default()
    }
}

fn ecritures(conn: &mut Connection, source: &str) -> Vec<Ecriture> {
    repo::de_la_source(conn, source).unwrap()
}

/// (compte, débit, crédit) d'une écriture, dans l'ordre.
fn lignes(e: &Ecriture) -> Vec<(String, i64, i64)> {
    e.lignes.iter().map(|l| (l.compte.clone(), l.debit, l.credit)).collect()
}

/// Solde (débit − crédit) de chaque compte, toutes écritures confondues.
fn soldes(conn: &mut Connection) -> BTreeMap<String, i64> {
    repo::actualiser(conn).unwrap();
    let mut stmt = conn.prepare("SELECT compte, sum(debit) - sum(credit) FROM ecritures_lignes GROUP BY compte").unwrap();
    stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))).unwrap().map(Result::unwrap).collect()
}

fn solde(conn: &mut Connection, compte: &str) -> i64 {
    soldes(conn).get(compte).copied().unwrap_or(0)
}

/// Toutes les écritures sont équilibrées.
fn equilibrees(conn: &Connection) -> bool {
    let n: i64 = conn
        .query_row(
            "SELECT count(*) FROM (SELECT ecriture_id FROM ecritures_lignes GROUP BY ecriture_id HAVING sum(debit) <> sum(credit))",
            [],
            |r| r.get(0),
        )
        .unwrap();
    n == 0
}

fn banque(conn: &Connection) -> i64 {
    conn.execute("INSERT INTO banques (nom, iban, bic, par_defaut) VALUES ('Crédit Agricole', 'FR7630006000011234567890189', 'AGRIFRPP', 1)", []).unwrap();
    conn.last_insert_rowid()
}

#[test]
fn facture_avec_remise_retenue_et_tva_en_attente() {
    let mut conn = base();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Dupont", None);
    // 100 € de fournitures (biens) et 10 h de pose à 45 € (services), remise de 10 %, retenue de 5 %.
    let f = facture_du(
        &mut conn,
        client,
        vec![ligne("Parquet", "u", 1_000, 1_000_000, t20), ligne("Pose", "h", 10_000, 450_000, t20)],
        &aujourd_hui(),
        |s| {
            s.remise_globale = RemiseGlobale::Pourcentage(1000);
            s.retenue_pourcent = 500;
        },
    );
    assert_eq!((f.totaux.total_ht, f.totaux.total_tva, f.totaux.retenue_garantie, f.totaux.net_a_payer), (49_500, 9_900, 2_970, 56_430));
    let e = ecritures(&mut conn, &format!("vente:{}", f.id));
    assert_eq!(e.len(), 1);
    let e = &e[0];
    assert_eq!((e.resume.journal.as_str(), e.resume.piece_ref.clone(), e.resume.total), ("VE", f.numero.clone().unwrap(), 59_400));
    // Remise répartie (10 € et 45 €), TVA des services (81 €) en attente, des biens (18 €) collectée.
    assert_eq!(
        lignes(e),
        [
            ("411".into(), 56_430, 0),
            ("4117".into(), 2_970, 0),
            ("707".into(), 0, 9_000),
            ("704".into(), 0, 40_500),
            ("44571".into(), 0, 1_800),
            ("44574".into(), 0, 8_100),
        ]
    );
    let client_ligne = &e.lignes[0];
    assert_eq!((client_ligne.client_id, client_ligne.tiers_code.is_some(), client_ligne.echeance.is_some()), (Some(client), true, true));
    assert!(e.lignes[2].client_id.is_none(), "les produits n'ont pas de tiers");
    assert!(equilibrees(&conn));

    // Option pour la TVA sur les débits : toute la TVA est collectée tout de suite.
    conn.execute("UPDATE societe SET tva_sur_debits = 1", []).unwrap();
    let e = ecritures(&mut conn, &format!("vente:{}", f.id));
    assert_eq!(e[0].lignes.iter().filter(|l| l.compte == "44571").map(|l| l.credit).sum::<i64>(), 9_900);
}

#[test]
fn cheque_remis_puis_rejete_et_tva_sur_encaissements() {
    let mut conn = base();
    let t20 = taux(&conn, 2000);
    let b = banque(&conn);
    let client = particulier(&mut conn, "Dupont", None);
    let jour = aujourd_hui();
    let f = facture_du(&mut conn, client, vec![ligne("Pose", "h", 10_000, 1_000_000, t20)], &jour, |_| {});
    let c = reglements::creer(&mut conn, reglement(client, &jour, "cheque", 120_000, vec![(net(&f), 120_000)])).unwrap();
    // Chèque reçu : 5112 jusqu'à sa remise.
    let e = ecritures(&mut conn, &format!("reglement:{}", c.resume.id));
    assert_eq!(lignes(&e[0]), [("5112".into(), 120_000, 0), ("411".into(), 0, 120_000)]);
    assert_eq!(e[0].resume.journal, "BQ");
    // TVA du mois : les 200 € en attente passent en 44571.
    let mois = &jour[..7];
    let t = ecritures(&mut conn, &format!("tva_enc:{mois}"));
    assert_eq!(lignes(&t[0]), [("44574".into(), 20_000, 0), ("44571".into(), 0, 20_000)]);
    assert_eq!(t[0].resume.journal, "OD");

    // Remise validée : la banque reçoit, 5112 se vide.
    let r = remises::creer(&mut conn, SaisieRemise { date: jour.clone(), banque_id: Some(b), remarque: None, cheques: vec![c.resume.id] }).unwrap();
    assert!(ecritures(&mut conn, &format!("remise:{}", r.resume.id)).is_empty(), "brouillon : rien");
    remises::valider(&mut conn, r.resume.id).unwrap();
    let e = ecritures(&mut conn, &format!("remise:{}", r.resume.id));
    assert_eq!(lignes(&e[0]), [("512".into(), 120_000, 0), ("5112".into(), 0, 120_000)]);
    assert!(e[0].lignes[1].libelle.contains("1234567"));
    assert_eq!(solde(&mut conn, "5112"), 0);

    // Rejeté après la remise : repris sur la banque ; la TVA redevient en attente.
    reglements::rejeter(&mut conn, c.resume.id, &jour, Some("Sans provision".into())).unwrap();
    let e = ecritures(&mut conn, &format!("reglement:{}", c.resume.id));
    assert_eq!(e.len(), 2);
    assert_eq!(lignes(&e[1]), [("411".into(), 120_000, 0), ("512".into(), 0, 120_000)]);
    assert!(ecritures(&mut conn, &format!("tva_enc:{mois}")).is_empty(), "encaissé puis rejeté dans le mois : rien ne passe");
    let s = soldes(&mut conn);
    assert_eq!((s["411"], s["44574"], s.get("44571").copied().unwrap_or(0)), (120_000, -20_000, 0));
    assert!(equilibrees(&conn));
}

#[test]
fn facture_mixte_payee_en_trois_fois_sur_plusieurs_mois() {
    let mut conn = base();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Martin", None);
    // 1 000 € de pose (TVA 200 € en attente) et 1 € de fourniture (TVA 0,20 € collectée).
    let f = facture_du(&mut conn, client, vec![ligne("Pose", "h", 1_000, 10_000_000, t20), ligne("Vis", "u", 1_000, 10_000, t20)], &plus_jours(&aujourd_hui(), -70), |_| {});
    let ttc = f.totaux.total_ttc;
    assert_eq!(ttc, 120_120);
    for (jours, montant) in [(-65, 40_000), (-35, 40_000), (-2, ttc - 80_000)] {
        reglements::creer(&mut conn, reglement(client, &plus_jours(&aujourd_hui(), jours), "virement", montant, vec![(net(&f), montant)])).unwrap();
    }
    // Ce qui est passé chaque mois fait exactement les 200 € en attente.
    let s = soldes(&mut conn);
    assert_eq!(s["44574"], 0, "toute la TVA en attente est passée : {s:?}");
    assert_eq!(s["44571"], -20_020);
    assert_eq!(s["411"], 0);
    let mois: i64 = conn.query_row("SELECT count(*) FROM ecritures WHERE source LIKE 'tva_enc:%'", [], |r| r.get(0)).unwrap();
    assert!(mois >= 2, "une écriture par mois d'encaissement");
    assert!(equilibrees(&conn));
}

#[test]
fn avoir_rembourse_et_ecarts() {
    let mut conn = base();
    let t20 = taux(&conn, 2000);
    let b = banque(&conn);
    let client = particulier(&mut conn, "Durand", None);
    let jour = aujourd_hui();
    let f = facture_du(&mut conn, client, vec![ligne("Pose", "h", 1_000, 1_000_000, t20)], &jour, |_| {});
    reglements::creer(&mut conn, reglement(client, &jour, "virement", 12_000, vec![(net(&f), 12_000)])).unwrap();
    // Avoir d'annulation de la facture payée : le crédit est remboursé par chèque.
    let av = transferts::crediter(&mut conn, f.id, NatureAvoir::Annulation).unwrap();
    let av = emettre(&mut conn, av.id).unwrap();
    let e = ecritures(&mut conn, &format!("vente:{}", av.id));
    assert_eq!(lignes(&e[0]), [("704".into(), 10_000, 0), ("44574".into(), 2_000, 0), ("411".into(), 0, 12_000)]);
    let rb = remboursements::creer(
        &mut conn,
        SaisieRemboursement {
            client_id: Some(client),
            date: jour.clone(),
            moyen: "cheque".into(),
            montant: 12_000,
            banque_id: Some(b),
            reference: Some("0000042".into()),
            remarque: None,
            credits: vec![SaisieCredit { type_credit: "avoir".into(), id: av.id, montant: 12_000 }],
        },
    )
    .unwrap();
    let e = ecritures(&mut conn, &format!("reglement:{}", rb.id));
    assert_eq!(lignes(&e[0]), [("411".into(), 12_000, 0), ("512".into(), 0, 12_000)], "un chèque émis sort de la banque");
    let s = soldes(&mut conn);
    assert_eq!((s["411"], s.get("44574").copied().unwrap_or(0), s.get("44571").copied().unwrap_or(0)), (0, 0, 0), "{s:?}");

    // Écarts : 0,50 € abandonné, 0,30 € de trop-perçu gardé.
    let g = facture_du(&mut conn, client, vec![ligne("Pose", "h", 1_000, 1_000_000, t20)], &jour, |_| {});
    let mut s1 = reglement(client, &jour, "virement", 11_950, vec![(net(&g), 11_950)]);
    s1.ecarts = vec![SaisieAffectation { echeance_id: net(&g), montant: 50 }];
    let r1 = reglements::creer(&mut conn, s1).unwrap();
    let h = facture_du(&mut conn, client, vec![ligne("Pose", "h", 1_000, 1_000_000, t20)], &jour, |_| {});
    let mut s2 = reglement(client, &jour, "virement", 12_030, vec![(net(&h), 12_000)]);
    s2.ecart_excedent = 30;
    reglements::creer(&mut conn, s2).unwrap();
    let s = soldes(&mut conn);
    assert_eq!((s["658"], s["758"], s["411"]), (50, -30, 0), "{s:?}");
    let ecart: i64 = conn.query_row("SELECT id FROM affectations WHERE credit_type = 'ecart'", [], |r| r.get(0)).unwrap();
    let e = ecritures(&mut conn, &format!("ecart:{ecart}"));
    assert_eq!((e[0].resume.journal.as_str(), lignes(&e[0])), ("OD", vec![("658".into(), 50, 0), ("411".into(), 0, 50)]));
    assert_eq!(e[0].resume.lien.as_ref().map(|l| l.route.clone()), Some(format!("/encaissements/{}", r1.resume.id)));
    assert!(equilibrees(&conn));
}

#[test]
fn acompte_puis_solde() {
    let mut conn = ouvrir_en_memoire();
    let d = devis_tilleuls(&mut conn);
    let a = transferts::facturer(&mut conn, d.id, DemandeFacture { acompte_pourcent: Some(3000), nature: NatureFacture::Acompte, ..Default::default() }).unwrap();
    let a = emettre(&mut conn, a.id).unwrap();
    let e = ecritures(&mut conn, &format!("vente:{}", a.id));
    // Toute la TVA d'un acompte attend son encaissement ; le HT va en 4191.
    let credits: BTreeMap<String, i64> = e[0].lignes.iter().filter(|l| l.credit > 0).map(|l| (l.compte.clone(), l.credit)).collect();
    assert_eq!(credits.keys().cloned().collect::<Vec<_>>(), ["4191", "44574"]);
    assert_eq!(credits["4191"] + credits["44574"], a.totaux.total_ttc);
    // La facture de solde déduit l'acompte : 4191 revient à zéro.
    let s = transferts::facturer(&mut conn, d.id, DemandeFacture { nature: NatureFacture::Solde, ..Default::default() }).unwrap();
    let s = emettre(&mut conn, s.id).unwrap();
    assert!(s.lignes.iter().any(|l| l.type_ligne == crate::commun::calcul::TypeLigne::Deduction));
    assert_eq!(solde(&mut conn, "4191"), 0);
    assert!(equilibrees(&conn));
}

#[test]
fn file_lignes_gardees_contrepassation_et_reglages() {
    let mut conn = base();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Petit", None);
    let jour = aujourd_hui();
    let f = facture_du(&mut conn, client, vec![ligne("Pose", "h", 1_000, 1_000_000, t20)], &jour, |_| {});
    let r = reglements::creer(&mut conn, reglement(client, &jour, "virement", 12_000, vec![(net(&f), 12_000)])).unwrap();
    let premier = repo::actualiser(&mut conn).unwrap();
    assert!(premier.creees >= 3, "{premier:?}");
    assert_eq!(repo::actualiser(&mut conn).unwrap().creees, 0, "file vide : rien à refaire");

    // Tout recalculer : les lignes gardent leur identifiant (donc leur lettrage, plus tard).
    let source = format!("vente:{}", f.id);
    let avant: Vec<i64> = ecritures(&mut conn, &source)[0].lignes.iter().map(|l| l.id).collect();
    let bilan = repo::recalculer(&mut conn).unwrap();
    assert_eq!((bilan.creees, bilan.modifiees, bilan.supprimees), (0, 0, 0), "{bilan:?}");
    assert_eq!(ecritures(&mut conn, &source)[0].lignes.iter().map(|l| l.id).collect::<Vec<_>>(), avant);

    // Écriture validée : figée.
    conn.execute("UPDATE ecritures SET validee_le = '2026-12-01T00:00:00Z' WHERE source IN (?1, ?2)", [&source, &format!("reglement:{}", r.resume.id)]).unwrap();
    assert!(conn.execute("UPDATE ecritures_lignes SET debit = debit + 1 WHERE ecriture_id IN (SELECT id FROM ecritures WHERE source = ?1)", [&source]).is_err());
    assert!(conn.execute("DELETE FROM ecritures WHERE source = ?1", [&source]).is_err());

    // Un réglage change (compte de TVA du taux) : l'écriture validée ne bouge pas.
    conn.execute("INSERT INTO comptes (numero, libelle) VALUES ('445711', 'TVA collectée 20 %')", []).unwrap();
    conn.execute("UPDATE taux_tva SET compte_collecte = '445711' WHERE id = ?1", [t20]).unwrap();
    let bilan = repo::actualiser(&mut conn).unwrap();
    assert_eq!(bilan.contrepassations, 0, "un réglage ne contre-passe jamais : {bilan:?}");
    assert_eq!(ecritures(&mut conn, &source).len(), 1);

    // Le règlement est corrigé (montant) : l'annulé est contre-passé, le nouveau a son écriture.
    let mut s = reglement(client, &jour, "virement", 10_000, vec![(net(&f), 10_000)]);
    s.date = jour.clone();
    let n = reglements::corriger(&mut conn, r.resume.id, s, Some("Montant".into())).unwrap();
    let e = ecritures(&mut conn, &format!("reglement:{}", r.resume.id));
    assert_eq!(e.len(), 2, "{:?}", e.iter().map(|x| x.resume.libelle.clone()).collect::<Vec<_>>());
    assert_eq!(e.iter().filter(|x| x.resume.role == "contrepassation").count(), 1);
    let contre = e.iter().find(|x| x.resume.role == "contrepassation").unwrap();
    assert_eq!(lignes(contre), [("411".into(), 12_000, 0), ("512".into(), 0, 12_000)]);
    let e = ecritures(&mut conn, &format!("reglement:{}", n.resume.id));
    assert!(e.iter().any(|x| !x.resume.validee && x.resume.role == "normale" && x.resume.total == 10_000));
    // Un règlement annulé avant sa validation n'a plus d'écriture du tout.
    let autre = reglements::creer(&mut conn, reglement(client, &jour, "virement", 2_000, vec![(net(&f), 2_000)])).unwrap();
    assert_eq!(ecritures(&mut conn, &format!("reglement:{}", autre.resume.id)).len(), 1);
    reglements::annuler(&mut conn, autre.resume.id, Some("Doublon".into())).unwrap();
    assert!(ecritures(&mut conn, &format!("reglement:{}", autre.resume.id)).is_empty());
    assert!(equilibrees(&conn));
}

#[test]
fn exercice_suivant_cree_et_anomalies() {
    let mut conn = base();
    let fin: String = conn.query_row("SELECT max(date_fin) FROM exercices", [], |r| r.get(0)).unwrap();
    let mut bilan = Default::default();
    let id = parametres::exercice_pour(&conn, &plus_jours(&fin, 10), &mut bilan).unwrap();
    let (debut, fin_suivant): (String, String) = conn.query_row("SELECT date_debut, date_fin FROM exercices WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(debut, plus_jours(&fin, 1));
    assert!(fin_suivant.ends_with("-12-31"), "{fin_suivant}");
    let bilan: super::model::Actualisation = bilan;
    assert_eq!(bilan.exercices_crees.len(), 1);

    // Plus de compte de TVA collectée : l'écriture n'est pas faite, l'anomalie le dit.
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Roux", None);
    let f = facture_du(&mut conn, client, vec![ligne("Pose", "h", 1_000, 1_000_000, t20)], &aujourd_hui(), |_| {});
    conn.execute("UPDATE taux_tva SET compte_collecte = NULL", []).unwrap();
    conn.execute("DELETE FROM comptes_defaut WHERE cle = 'tva_collectee'", []).unwrap();
    let t = repo::tableau(&mut conn).unwrap();
    assert!(t.ecritures.iter().all(|e| e.source.as_deref() != Some(&format!("vente:{}", f.id))));
    let a = t.anomalies.iter().find(|a| a.source == format!("vente:{}", f.id)).expect("anomalie");
    assert_eq!(a.gravite, "erreur");
    assert!(a.message.contains("TVA collectée"), "{}", a.message);
    assert_eq!(a.lien.as_ref().map(|l| l.route.clone()), Some(format!("/factures/{}", f.id)));

    // Le début de la comptabilité : pas avant le premier exercice, figé une fois une écriture validée.
    let mut p = parametres::lire(&conn).unwrap();
    p.debut = "1990-01-01".into();
    assert!(parametres::enregistrer(&conn, p.clone()).is_err());
    p.journal_ventes = "HA".into();
    p.debut = parametres::lire(&conn).unwrap().debut;
    assert!(parametres::enregistrer(&conn, p).is_err(), "journal des ventes de type achats");
}

#[test]
fn anomalie_relue_dans_la_langue_de_l_interface() {
    use crate::i18n::Langue;
    let mut conn = base();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Roux", None);
    let f = facture_du(&mut conn, client, vec![ligne("Pose", "h", 1_000, 1_000_000, t20)], &aujourd_hui(), |_| {});
    conn.execute("UPDATE taux_tva SET compte_collecte = NULL", []).unwrap();
    conn.execute("DELETE FROM comptes_defaut WHERE cle = 'tva_collectee'", []).unwrap();
    repo::actualiser(&mut conn).unwrap();
    let source = format!("vente:{}", f.id);
    let francais: String = conn.query_row("SELECT message FROM compta_anomalies WHERE source = ?1", [&source], |r| r.get(0)).unwrap();
    assert!(francais.contains("TVA collectée"), "{francais}");
    // Le message enregistré dans une autre langue (l'interface a changé depuis le calcul).
    conn.execute("UPDATE compta_anomalies SET message = 'Default account missing' WHERE source = ?1", [&source]).unwrap();
    let message = |langue: Langue| {
        repo::anomalies_en(&conn, langue).unwrap().into_iter().find(|a| a.source == source).expect("anomalie").message
    };
    assert_eq!(message(Langue::Fr), francais, "relue en français, quelle que soit la langue enregistrée");
    let anglais = crate::tr!(Langue::EnGb; "Compte par défaut « {libelle} » manquant : réglez-le dans Préférences › Comptes par défaut.", libelle = crate::parametres::comptes::libelle_defaut("tva_collectee", Langue::EnGb));
    assert_eq!(message(Langue::EnGb), anglais);
    assert_ne!(anglais, francais, "traduction attendue dans src-tauri/i18n/en-GB.json");
    assert!(message(Langue::Pseudo).starts_with('⟦'));

    // Une anomalie que le calcul ne retrouve plus garde son message enregistré.
    conn.execute("INSERT INTO compta_anomalies (source, gravite, message) VALUES ('vente:999999', 'erreur', 'Compte manquant.')", []).unwrap();
    let a = repo::anomalies_en(&conn, Langue::EnGb).unwrap();
    assert_eq!(a.iter().find(|a| a.source == "vente:999999").map(|a| a.message.as_str()), Some("Compte manquant."));
}

// ---------------------------------------------------------------------------
// Étape 10B : achats, paiements fournisseurs, virements SEPA, traites, autoliquidation,
// TVA sur les décaissements, à-nouveaux.
// ---------------------------------------------------------------------------

use crate::achats::model::{SaisieAchat, SaisieAffectationFournisseur, SaisieLigneAchat, SaisiePaiement, SaisieVirement};
use crate::achats::TypeAchat;
use crate::fournisseurs::model::SaisieFournisseur;

fn fournisseur(conn: &mut Connection, nom: &str, reglage: impl FnOnce(&mut SaisieFournisseur)) -> i64 {
    let mut s = SaisieFournisseur { raison_sociale: Some(nom.into()), iban: Some("DE89370400440532013000".into()), ..Default::default() };
    reglage(&mut s);
    crate::fournisseurs::repo::creer(conn, s).unwrap().id
}

/// Facture (ou avoir) fournisseur en saisie rapide, enregistrée : (montant HT, compte, taux).
fn achat_enregistre(conn: &mut Connection, type_document: TypeAchat, fournisseur_id: i64, numero: &str, date: &str, lignes: &[(i64, &str, i64)]) -> crate::achats::model::DocumentAchat {
    let s = SaisieAchat {
        type_document,
        fournisseur_id: Some(fournisseur_id),
        date: date.into(),
        numero_fournisseur: Some(numero.into()),
        lignes: lignes
            .iter()
            .map(|(ht, compte, t)| SaisieLigneAchat { montant: Some(*ht), compte_achat: Some((*compte).into()), ..SaisieLigneAchat::libre("Achat", 0, 0, *t) })
            .collect(),
        ..Default::default()
    };
    let d = crate::achats::repo::creer(conn, s).unwrap();
    crate::achats::factures::enregistrer(conn, d.id).unwrap()
}

fn echeance_fournisseur(conn: &Connection, document_id: i64) -> i64 {
    conn.query_row("SELECT id FROM echeances_fournisseurs WHERE document_id = ?1", [document_id], |r| r.get(0)).unwrap()
}

fn payer(conn: &mut Connection, fournisseur_id: i64, date: &str, moyen: &str, banque: Option<i64>, echeances: Vec<(i64, i64)>, date_debit: Option<String>) -> i64 {
    let montant = echeances.iter().map(|e| e.1).sum();
    crate::achats::paiements::payer(
        conn,
        SaisiePaiement {
            fournisseur_id: Some(fournisseur_id),
            date: date.into(),
            moyen: moyen.into(),
            montant,
            banque_id: banque,
            reference: Some("0000001".into()),
            date_debit,
            affectations: echeances.into_iter().map(|(echeance_id, montant)| SaisieAffectationFournisseur { echeance_id, montant }).collect(),
            ..Default::default()
        },
    )
    .unwrap()
    .paiement
    .unwrap()
    .resume
    .id
}

#[test]
fn facture_fournisseur_biens_services_et_immobilisation() {
    let mut conn = base();
    let t20 = taux(&conn, 2000);
    let f = fournisseur(&mut conn, "Scierie du Jura", |_| {});
    // 100 € de bois (601), 50 € de prestation (604), 200 € de machine (2154), TVA 20 %.
    let d = achat_enregistre(&mut conn, TypeAchat::FactureFournisseur, f, "SJ-1", &aujourd_hui(), &[(10_000, "601", t20), (5_000, "604", t20), (20_000, "2154", t20)]);
    let e = ecritures(&mut conn, &format!("achat:{}", d.id));
    assert_eq!(e[0].resume.journal, "HA");
    assert_eq!(
        lignes(&e[0]),
        [
            ("601".into(), 10_000, 0),
            ("604".into(), 5_000, 0),
            ("2154".into(), 20_000, 0),
            ("44562".into(), 4_000, 0),
            ("44566".into(), 2_000, 0),
            ("44564".into(), 1_000, 0),
            ("401".into(), 0, 42_000),
        ]
    );
    let fournisseur_ligne = e[0].lignes.last().unwrap();
    assert_eq!((fournisseur_ligne.fournisseur_id, fournisseur_ligne.echeance.is_some()), (Some(f), true));
    assert!(e[0].resume.libelle.contains("SJ-1"));

    // Le fournisseur a opté pour les débits : la TVA de ses services se déduit tout de suite.
    conn.execute("UPDATE fournisseurs SET tva_sur_debits = 1 WHERE id = ?1", [f]).unwrap();
    let e = ecritures(&mut conn, &format!("achat:{}", d.id));
    assert!(e[0].lignes.iter().all(|l| l.compte != "44564"));
    assert_eq!(e[0].lignes.iter().find(|l| l.compte == "44566").map(|l| l.debit), Some(3_000));

    // Avoir fournisseur : l'inverse.
    let av = achat_enregistre(&mut conn, TypeAchat::AvoirFournisseur, f, "SJ-AV-1", &aujourd_hui(), &[(1_000, "601", t20)]);
    let e = ecritures(&mut conn, &format!("achat:{}", av.id));
    assert_eq!(lignes(&e[0]), [("401".into(), 1_200, 0), ("601".into(), 0, 1_000), ("44566".into(), 0, 200)]);

    // Écriture validée : la facture ne se rouvre plus.
    assert!(crate::achats::repo::lire(&conn, d.id).unwrap().actions.contains(&crate::achats::ActionAchat::Rouvrir));
    conn.execute("UPDATE ecritures SET validee_le = '2026-12-01T00:00:00Z' WHERE source = ?1", [format!("achat:{}", d.id)]).unwrap();
    assert!(!crate::achats::repo::lire(&conn, d.id).unwrap().actions.contains(&crate::achats::ActionAchat::Rouvrir));
    assert!(equilibrees(&conn));
}

#[test]
fn autoliquidation_ue_et_sous_traitance() {
    let mut conn = base();
    let ue: i64 = conn.query_row("SELECT id FROM categories_comptables WHERE categorie_tva = 'K'", [], |r| r.get(0)).unwrap();
    let exoneree: i64 = conn.query_row("SELECT id FROM taux_tva WHERE taux = 0 AND categorie_tva = 'E' ORDER BY id LIMIT 1", [], |r| r.get(0)).unwrap();
    let autoliquidee: i64 = conn.query_row("SELECT id FROM taux_tva WHERE categorie_tva = 'AE' ORDER BY id LIMIT 1", [], |r| r.get(0)).unwrap();
    // Bois acheté en Allemagne (catégorie Union européenne) : TVA due au taux de la catégorie (20 %).
    let allemand = fournisseur(&mut conn, "Holz AG", |s| s.categorie_comptable_id = Some(ue));
    let d = achat_enregistre(&mut conn, TypeAchat::FactureFournisseur, allemand, "R-55", &aujourd_hui(), &[(100_000, "601", exoneree)]);
    let e = ecritures(&mut conn, &format!("achat:{}", d.id));
    assert_eq!(lignes(&e[0]), [("601".into(), 100_000, 0), ("44566".into(), 20_000, 0), ("4452".into(), 0, 20_000), ("401".into(), 0, 100_000)]);
    // Sous-traitance du bâtiment (taux d'autoliquidation) : TVA due en 44571, au taux réglé sur la catégorie.
    conn.execute("UPDATE categories_comptables SET taux_autoliquidation = 1000 WHERE categorie_tva = 'K'", []).unwrap();
    let sous_traitant = fournisseur(&mut conn, "Plaquiste", |_| {});
    let s = achat_enregistre(&mut conn, TypeAchat::FactureFournisseur, sous_traitant, "P-1", &aujourd_hui(), &[(50_000, "604", autoliquidee)]);
    let e = ecritures(&mut conn, &format!("achat:{}", s.id));
    assert_eq!(lignes(&e[0]), [("604".into(), 50_000, 0), ("44566".into(), 10_000, 0), ("44571".into(), 0, 10_000), ("401".into(), 0, 50_000)]);
    // Le taux de la catégorie UE a changé : la facture allemande (provisoire) suit.
    let e = ecritures(&mut conn, &format!("achat:{}", d.id));
    assert_eq!(e[0].lignes.iter().find(|l| l.compte == "4452").map(|l| l.credit), Some(10_000));
    assert!(equilibrees(&conn));
}

#[test]
fn paiements_traite_virement_sepa_remboursement_et_tva_sur_decaissements() {
    let mut conn = base();
    let t20 = taux(&conn, 2000);
    let b = banque(&conn);
    let f = fournisseur(&mut conn, "Bureau d'études", |_| {});
    let jour = aujourd_hui();
    // Une prestation de 100 € HT payée par virement : la TVA en attente passe en 44566.
    let d1 = achat_enregistre(&mut conn, TypeAchat::FactureFournisseur, f, "BE-1", &jour, &[(10_000, "604", t20)]);
    let e1 = echeance_fournisseur(&conn, d1.id);
    let p1 = payer(&mut conn, f, &jour, "virement", Some(b), vec![(e1, 12_000)], None);
    let e = ecritures(&mut conn, &format!("paiement:{p1}"));
    assert_eq!((e[0].resume.journal.as_str(), lignes(&e[0])), ("BQ", vec![("401".into(), 12_000, 0), ("512".into(), 0, 12_000)]));
    let t = ecritures(&mut conn, &format!("tva_dec:{}", &jour[..7]));
    assert_eq!(lignes(&t[0]), [("44566".into(), 2_000, 0), ("44564".into(), 0, 2_000)]);
    assert_eq!(solde(&mut conn, "44564"), 0);

    // Traite : acceptée (401 / 403), puis payée à son échéance si elle est arrivée.
    let d2 = achat_enregistre(&mut conn, TypeAchat::FactureFournisseur, f, "BE-2", &plus_jours(&jour, -20), &[(5_000, "601", t20)]);
    let e2 = echeance_fournisseur(&conn, d2.id);
    let p2 = payer(&mut conn, f, &plus_jours(&jour, -20), "traite", Some(b), vec![(e2, 6_000)], Some(plus_jours(&jour, -5)));
    let e = ecritures(&mut conn, &format!("paiement:{p2}"));
    assert_eq!(e.len(), 2);
    assert_eq!(lignes(&e[0]), [("401".into(), 6_000, 0), ("403".into(), 0, 6_000)]);
    assert_eq!(lignes(&e[1]), [("403".into(), 6_000, 0), ("512".into(), 0, 6_000)]);
    let d3 = achat_enregistre(&mut conn, TypeAchat::FactureFournisseur, f, "BE-3", &jour, &[(5_000, "601", t20)]);
    let e3 = echeance_fournisseur(&conn, d3.id);
    let p3 = payer(&mut conn, f, &jour, "traite", Some(b), vec![(e3, 6_000)], Some(plus_jours(&jour, 30)));
    assert_eq!(ecritures(&mut conn, &format!("paiement:{p3}")).len(), 1, "échéance à venir : pas encore payée");
    assert_eq!(solde(&mut conn, "403"), -6_000);

    // Virement SEPA de deux factures : une écriture pour le lot, aucune pour ses paiements.
    let autre = fournisseur(&mut conn, "Quincaillerie", |_| {});
    let d4 = achat_enregistre(&mut conn, TypeAchat::FactureFournisseur, f, "BE-4", &jour, &[(1_000, "601", t20)]);
    let d5 = achat_enregistre(&mut conn, TypeAchat::FactureFournisseur, autre, "Q-9", &jour, &[(2_000, "601", t20)]);
    let (e4, e5) = (echeance_fournisseur(&conn, d4.id), echeance_fournisseur(&conn, d5.id));
    let v = crate::achats::sepa::preparer(
        &mut conn,
        SaisieVirement {
            banque_id: Some(b),
            date_execution: jour.clone(),
            echeances: vec![SaisieAffectationFournisseur { echeance_id: e4, montant: 1_200 }, SaisieAffectationFournisseur { echeance_id: e5, montant: 2_400 }],
        },
    )
    .unwrap();
    let e = ecritures(&mut conn, &format!("virement:{}", v.id));
    assert_eq!(lignes(&e[0]), [("401".into(), 1_200, 0), ("401".into(), 2_400, 0), ("512".into(), 0, 3_600)]);
    assert_eq!(e[0].lignes.iter().filter_map(|l| l.fournisseur_id).collect::<Vec<_>>(), [f, autre]);
    let paiements_du_lot: i64 = conn.query_row("SELECT count(*) FROM ecritures WHERE source IN (SELECT 'paiement:' || id FROM paiements_fournisseurs WHERE virement_id = ?1)", [v.id], |r| r.get(0)).unwrap();
    assert_eq!(paiements_du_lot, 0);

    // Avoir fournisseur remboursé : banque / 401 ; sa TVA en attente y revient.
    let av = achat_enregistre(&mut conn, TypeAchat::AvoirFournisseur, f, "BE-AV", &jour, &[(1_000, "604", t20)]);
    let r = crate::achats::paiements::rembourser(
        &mut conn,
        crate::achats::model::SaisieRemboursement { avoir_id: av.id, date: jour.clone(), moyen: "virement".into(), montant: 1_200, banque_id: Some(b), reference: None },
    )
    .unwrap();
    let e = ecritures(&mut conn, &format!("paiement:{}", r.resume.id));
    assert_eq!(lignes(&e[0]), [("512".into(), 1_200, 0), ("401".into(), 0, 1_200)]);
    let s = soldes(&mut conn);
    assert_eq!(s.get("44564").copied().unwrap_or(0), 0, "{s:?}");
    // Le fournisseur : seule la traite à venir reste en 403, tout le reste est payé.
    assert_eq!(s["401"], 0, "{s:?}");
    assert!(equilibrees(&conn));
}

#[test]
fn a_nouveaux_au_debut_de_la_comptabilite() {
    let mut conn = base();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Ancien", None);
    let jour = aujourd_hui();
    let avant = plus_jours(&jour, -20);
    // Avant le début : une facture de 1 200 € payée 500 €, un acompte de 100 € non affecté, une
    // facture fournisseur de 600 € impayée.
    let f = facture_du(&mut conn, client, vec![ligne("Pose", "h", 1_000, 10_000_000, t20)], &avant, |_| {});
    reglements::creer(&mut conn, reglement(client, &avant, "virement", 50_000, vec![(net(&f), 50_000)])).unwrap();
    let acompte = reglements::creer(&mut conn, reglement(client, &avant, "virement", 10_000, vec![])).unwrap();
    let frs = fournisseur(&mut conn, "Ancien fournisseur", |_| {});
    let a = achat_enregistre(&mut conn, TypeAchat::FactureFournisseur, frs, "AF-1", &avant, &[(50_000, "601", t20)]);
    assert!(!ecritures(&mut conn, &format!("vente:{}", f.id)).is_empty(), "comptabilisée tant que le début est plus tôt");

    // La comptabilité commence dans anvaya il y a dix jours : ces pièces n'y sont plus, ce qui
    // restait ouvert entre en à-nouveaux.
    let debut = plus_jours(&jour, -10);
    let mut p = parametres::lire(&conn).unwrap();
    p.debut = debut.clone();
    parametres::enregistrer(&conn, p).unwrap();
    assert!(ecritures(&mut conn, &format!("vente:{}", f.id)).is_empty());
    let ouv = ecritures(&mut conn, &format!("ouv_vente:{}", f.id));
    assert_eq!((ouv[0].resume.journal.as_str(), ouv[0].resume.origine.as_str(), ouv[0].resume.date.clone()), ("AN", "ouverture", debut.clone()));
    assert_eq!(lignes(&ouv[0]), [("411".into(), 70_000, 0), ("890".into(), 0, 70_000)]);
    let ouv = ecritures(&mut conn, &format!("ouv_reglement:{}", acompte.resume.id));
    assert_eq!(lignes(&ouv[0]), [("890".into(), 10_000, 0), ("411".into(), 0, 10_000)]);
    let ouv = ecritures(&mut conn, &format!("ouv_achat:{}", a.id));
    assert_eq!(lignes(&ouv[0]), [("890".into(), 60_000, 0), ("401".into(), 0, 60_000)]);

    // Après le début : le reste de la facture payé, l'acompte affecté ; 411 revient à zéro.
    reglements::creer(&mut conn, reglement(client, &jour, "virement", 60_000, vec![(net(&f), 60_000)])).unwrap();
    reglements::repartir(&mut conn, acompte.resume.id, reglement(client, &avant, "virement", 10_000, vec![(net(&f), 10_000)])).unwrap();
    let s = soldes(&mut conn);
    assert_eq!(s["411"], 0, "{s:?}");
    assert!(equilibrees(&conn));
}

// ---------------------------------------------------------------------------
// Étape 10C : écritures saisies, consultation, grand livre, balance, journaux.
// ---------------------------------------------------------------------------

use super::model::{FiltreEtat, GenreEtat, SaisieEcriture, SaisieLigneEcriture};
use super::{etats, impression, saisie};
use crate::error::{AppError, Resultat};

fn l(compte: &str, debit: i64, credit: i64) -> SaisieLigneEcriture {
    SaisieLigneEcriture { compte: compte.into(), debit, credit, ..Default::default() }
}

fn au_client(client: i64, ligne: SaisieLigneEcriture) -> SaisieLigneEcriture {
    SaisieLigneEcriture { client_id: Some(client), ..ligne }
}

fn od(date: &str, piece: &str, lignes: Vec<SaisieLigneEcriture>) -> SaisieEcriture {
    SaisieEcriture { journal: "OD".into(), date: date.into(), piece_ref: piece.into(), libelle: format!("Pièce {piece}"), lignes }
}

/// Champ et message d'une erreur de saisie.
fn refus<T: std::fmt::Debug>(r: Resultat<T>) -> (String, String) {
    match r {
        Err(AppError::Validation { champ, message }) => (champ, message),
        autre => panic!("refus attendu : {autre:?}"),
    }
}

fn manuelles(conn: &Connection) -> i64 {
    conn.query_row("SELECT count(*) FROM ecritures WHERE origine = 'manuelle'", [], |r| r.get(0)).unwrap()
}

#[test]
fn ecriture_saisie_verifiee_modifiee_supprimee() {
    let mut conn = base();
    let jour = aujourd_hui();
    let client = particulier(&mut conn, "Martin", None);
    let frais = |lignes| SaisieEcriture { journal: "BQ".into(), ..od(&jour, "REL-11", lignes) };
    let ids = saisie::creer(&mut conn, &[frais(vec![l("627", 1_250, 0), l("512", 0, 1_250)])]).unwrap();
    let e = repo::lire(&conn, ids[0]).unwrap();
    assert_eq!((e.resume.origine.as_str(), e.resume.journal.as_str(), e.resume.total), ("manuelle", "BQ", 1_250));
    assert_eq!(e.lignes[0].libelle, "Pièce REL-11", "le libellé de l'écriture par défaut");

    // Ce qui est refusé, avec le champ fautif.
    let (c, m) = refus(saisie::creer(&mut conn, &[od(&jour, "X", vec![l("627", 1_000, 0), l("512", 0, 900)])]));
    assert!(c == "lignes" && m.contains("pas équilibrée"), "{c} {m}");
    let (c, _) = refus(saisie::creer(&mut conn, &[od(&jour, "X", vec![l("627", 1_000, 0), l("999", 0, 1_000)])]));
    assert_eq!(c, "lignes.1.compte");
    let (c, m) = refus(saisie::creer(&mut conn, &[od(&jour, "X", vec![l("411", 1_000, 0), l("758", 0, 1_000)])]));
    assert!(c == "lignes.0.tiers" && m.contains("collectif"), "{c} {m}");
    let (c, _) = refus(saisie::creer(&mut conn, &[od(&jour, "X", vec![au_client(client, l("512", 1_000, 0)), l("758", 0, 1_000)])]));
    assert_eq!(c, "lignes.0.tiers");
    let (c, _) = refus(saisie::creer(&mut conn, &[od(&jour, "X", vec![l("627", 1_000, 1_000), l("512", 0, 1_000)])]));
    assert_eq!(c, "lignes.0.debit");
    let (c, _) = refus(saisie::creer(&mut conn, &[od(&jour, "X", vec![l("627", 0, 0), l("512", 0, 1_000)])]));
    assert_eq!(c, "lignes.0.debit");
    let (c, _) = refus(saisie::creer(&mut conn, &[od(&jour, "X", vec![l("627", 1_000, 0)])]));
    assert_eq!(c, "lignes");
    let (c, _) = refus(saisie::creer(&mut conn, &[SaisieEcriture { journal: "ZZ".into(), ..od(&jour, "X", vec![]) }]));
    assert_eq!(c, "journal");
    let (c, _) = refus(saisie::creer(&mut conn, &[od(&jour, " ", vec![l("627", 1_000, 0), l("512", 0, 1_000)])]));
    assert_eq!(c, "pieceRef");
    let debut = parametres::lire(&conn).unwrap().debut;
    let (c, m) = refus(saisie::creer(&mut conn, &[od(&plus_jours(&debut, -1), "X", vec![l("627", 1_000, 0), l("512", 0, 1_000)])]));
    assert!(c == "date" && m.contains("commence"), "{c} {m}");
    conn.execute("INSERT INTO comptes (numero, libelle, actif) VALUES ('62799', 'Ancien compte', 0)", []).unwrap();
    let (c, m) = refus(saisie::creer(&mut conn, &[od(&jour, "X", vec![l("62799", 1_000, 0), l("512", 0, 1_000)])]));
    assert!(c == "lignes.0.compte" && m.contains("désactivé"), "{c} {m}");

    // Plusieurs pièces : toutes ou aucune ; l'erreur nomme la pièce.
    let avant = manuelles(&conn);
    let (c, m) = refus(saisie::creer(
        &mut conn,
        &[od(&jour, "A", vec![l("627", 100, 0), l("512", 0, 100)]), od(&jour, "B", vec![l("627", 100, 0), l("512", 0, 90)])],
    ));
    assert!(c == "pieces.1.lignes" && m.starts_with("Pièce B : "), "{c} {m}");
    assert_eq!(manuelles(&conn), avant);

    // Un client sur 411, avec une échéance.
    let od1 = saisie::creer(&mut conn, &[od(&jour, "OD-1", vec![SaisieLigneEcriture { echeance: Some(jour.clone()), ..au_client(client, l("411", 5_000, 0)) }, l("758", 0, 5_000)])])
        .unwrap()[0];
    let e = repo::lire(&conn, od1).unwrap();
    assert_eq!((e.lignes[0].tiers_code.is_some(), e.lignes[0].echeance.as_deref()), (true, Some(jour.as_str())));

    // Modifier : la ligne inchangée garde son identifiant.
    let avant = repo::lire(&conn, ids[0]).unwrap();
    saisie::modifier(&mut conn, ids[0], &frais(vec![l("627", 1_000, 0), l("44566", 250, 0), l("512", 0, 1_250)])).unwrap();
    let apres = repo::lire(&conn, ids[0]).unwrap();
    let id_512 = |e: &Ecriture| e.lignes.iter().find(|x| x.compte == "512").map(|x| x.id);
    assert_eq!((apres.lignes.len(), id_512(&apres)), (3, id_512(&avant)));

    // Une écriture automatique ou validée ne se touche pas ici.
    let t20 = taux(&conn, 2000);
    let f = facture_du(&mut conn, client, vec![ligne("Pose", "h", 1_000, 1_000_000, t20)], &jour, |_| {});
    let auto = ecritures(&mut conn, &format!("vente:{}", f.id))[0].resume.id;
    let (_, m) = refus(saisie::supprimer(&mut conn, auto));
    assert!(m.contains("calculée"), "{m}");
    conn.execute("UPDATE ecritures SET validee_le = '2026-12-01T00:00:00Z' WHERE id = ?1", [od1]).unwrap();
    let (_, m) = refus(saisie::modifier(&mut conn, od1, &od(&jour, "OD-1", vec![l("627", 1, 0), l("512", 0, 1)])));
    assert!(m.contains("validée"), "{m}");

    // Date verrouillée.
    conn.execute("UPDATE parametres_comptabilite SET date_verrouillage = ?1", [plus_jours(&jour, -1)]).unwrap();
    let (c, m) = refus(saisie::creer(&mut conn, &[od(&plus_jours(&jour, -1), "X", vec![l("627", 1_000, 0), l("512", 0, 1_000)])]));
    assert!(c == "date" && m.contains("validée jusqu'au"), "{c} {m}");

    // Supprimer ; le journal d'audit garde la trace.
    saisie::supprimer(&mut conn, ids[0]).unwrap();
    assert!(repo::lire(&conn, ids[0]).is_err());
    let traces: i64 = conn.query_row("SELECT count(*) FROM journal_audit WHERE entite = 'ecriture' AND entite_id = ?1", [ids[0]], |r| r.get(0)).unwrap();
    assert_eq!(traces, 3);
    assert!(equilibrees(&conn));
}

#[test]
fn reports_grand_livre_balance_consultation_et_journaux() {
    let mut conn = base();
    let annee: i32 = aujourd_hui()[..4].parse().unwrap();
    let (an, cette) = (annee - 1, annee);
    // Deux exercices : l'an dernier et cette année.
    conn.execute("UPDATE exercices SET date_fin = ?1", [format!("{an}-12-31")]).unwrap();
    conn.execute("INSERT INTO exercices (date_debut, date_fin) VALUES (?1, ?2)", [format!("{cette}-01-01"), format!("{cette}-12-31")]).unwrap();
    let client = particulier(&mut conn, "Durand", None);
    let d = |a: i32, mj: &str| format!("{a}-{mj}");
    saisie::creer(
        &mut conn,
        &[
            // L'an dernier : apport en capital, une prestation, des honoraires.
            od(&d(an, "03-01"), "K-1", vec![l("512", 100_000, 0), l("101", 0, 100_000)]),
            od(&d(an, "06-15"), "V-1", vec![au_client(client, l("411", 30_000, 0)), l("706", 0, 30_000)]),
            od(&d(an, "07-01"), "H-1", vec![l("6226", 10_000, 0), l("512", 0, 10_000)]),
            // Cette année : le client paie, d'autres honoraires.
            od(&d(cette, "02-10"), "R-1", vec![l("512", 30_000, 0), au_client(client, l("411", 0, 30_000))]),
            od(&d(cette, "03-05"), "H-2", vec![l("6226", 4_000, 0), l("512", 0, 4_000)]),
        ],
    )
    .unwrap();
    let f = FiltreEtat { du: d(cette, "01-01"), au: d(cette, "12-31"), ..Default::default() };

    // Balance générale : les comptes de bilan reprennent leur solde, pas les charges ni les produits.
    let b = etats::balance(&mut conn, &f).unwrap();
    let m = |n: &str| b.lignes.iter().find(|x| x.numero == n).map(|x| x.montants.clone()).unwrap_or_default();
    let m512 = m("512");
    assert_eq!((m512.ouverture_debit, m512.debit, m512.credit, m512.solde_debit), (90_000, 30_000, 4_000, 116_000));
    let m6226 = m("6226");
    assert_eq!((m6226.ouverture_debit, m6226.debit, m6226.solde_debit), (0, 4_000, 4_000));
    assert!(b.lignes.iter().all(|x| x.numero != "706"), "produit de l'an dernier sans report");
    assert_eq!(m("101").ouverture_credit, 100_000);
    let m411 = m("411");
    assert_eq!((m411.ouverture_debit, m411.credit, m411.solde_debit, m411.solde_credit), (30_000, 30_000, 0, 0));
    assert_eq!((b.total.debit, b.total.credit), (34_000, 34_000));
    assert_eq!(b.classes.iter().map(|c| c.classe.as_str()).collect::<Vec<_>>(), ["1", "4", "5", "6"]);
    assert_eq!(b.classes.iter().find(|c| c.classe == "5").map(|c| c.montants.solde_debit), Some(116_000));

    // Balance des clients : un compte auxiliaire par client.
    let bc = etats::balance(&mut conn, &FiltreEtat { genre: GenreEtat::Clients, ..f.clone() }).unwrap();
    assert_eq!(bc.lignes.len(), 1);
    assert_eq!((bc.lignes[0].client_id, bc.lignes[0].montants.ouverture_debit, bc.lignes[0].montants.solde_debit), (Some(client), 30_000, 0));

    // Grand livre de 5 à 6 : 512 et 6226, solde progressif depuis le report.
    let g = etats::grand_livre(&mut conn, &FiltreEtat { compte_de: Some("5".into()), compte_a: Some("6".into()), ..f.clone() }).unwrap();
    assert_eq!(g.comptes.iter().map(|c| c.numero.as_str()).collect::<Vec<_>>(), ["512", "6226"]);
    assert_eq!(g.comptes[0].report, 90_000);
    assert_eq!(g.comptes[0].mouvements.iter().map(|x| x.solde).collect::<Vec<_>>(), [120_000, 116_000]);
    assert_eq!((g.debit, g.credit), (34_000, 4_000));

    // Consultation d'un client (tous ses comptes), puis de 411 pour ce client.
    let c = etats::consultation(&mut conn, &FiltreEtat { client_id: Some(client), ..f.clone() }).unwrap();
    assert_eq!((c.report, c.credit, c.solde, c.mouvements.len()), (30_000, 30_000, 0, 1));
    let c = etats::consultation(&mut conn, &FiltreEtat { compte: Some("411".into()), client_id: Some(client), ..f.clone() }).unwrap();
    assert!(c.libelle.contains("Durand"), "{}", c.libelle);
    assert_eq!((c.numero.as_str(), c.report, c.solde), ("411", 30_000, 0));
    // Un compte sans mouvement : vide, pas d'erreur.
    let c = etats::consultation(&mut conn, &FiltreEtat { compte: Some("627".into()), ..f.clone() }).unwrap();
    assert!(c.mouvements.is_empty() && c.solde == 0);

    // Validées seulement.
    conn.execute("UPDATE ecritures SET validee_le = '2026-12-01T00:00:00Z' WHERE piece_ref = 'R-1'", []).unwrap();
    let bv = etats::balance(&mut conn, &FiltreEtat { validees: true, ..f.clone() }).unwrap();
    assert_eq!((bv.total.debit, bv.total.credit), (30_000, 30_000));

    // Journaux : centralisateur sur les deux années, détail d'OD cette année.
    let tout = FiltreEtat { du: d(an, "01-01"), ..f.clone() };
    let j = etats::centralisateur(&mut conn, &tout).unwrap();
    assert_eq!((j.lignes.len(), j.ecritures, j.debit, j.credit), (5, 5, 174_000, 174_000));
    let dj = etats::journal(&mut conn, &FiltreEtat { journal: Some("OD".into()), ..f.clone() }).unwrap();
    assert_eq!((dj.lignes.len(), dj.debit), (4, 34_000));
    assert!(dj.lignes.iter().filter(|x| x.validee).count() == 2);

    // Les états imprimés.
    let pdf = |p: crate::impression::pieces::PdfPiece| assert!(p.octets.starts_with(b"%PDF-"), "{}", p.nom);
    pdf(impression::pdf_consultation(&mut conn, &FiltreEtat { client_id: Some(client), ..f.clone() }).unwrap());
    pdf(impression::pdf_grand_livre(&mut conn, &FiltreEtat { compte_de: Some("4".into()), ..f.clone() }).unwrap());
    pdf(impression::pdf_balance(&mut conn, &f).unwrap());
    pdf(impression::pdf_journaux(&mut conn, &tout).unwrap());
    pdf(impression::pdf_journaux(&mut conn, &FiltreEtat { journal: Some("OD".into()), ..f.clone() }).unwrap());

    // L'an dernier clôturé : ses à-nouveaux (phase 11) reprendront les soldes, pas le report.
    conn.execute("UPDATE exercices SET cloture = 1 WHERE date_fin = ?1", [d(an, "12-31")]).unwrap();
    let b = etats::balance(&mut conn, &f).unwrap();
    assert_eq!(b.lignes.iter().find(|x| x.numero == "512").map(|x| x.montants.ouverture_debit), Some(0));
    assert!(equilibrees(&conn));
}

// ---------------------------------------------------------------------------
// Étape 10D : lettrage, concordance, validation, verrouillage.
// ---------------------------------------------------------------------------

use super::model::{FiltreLettrage, VueLettrage};
use super::{lettrage, validation};

/// Codes de lettrage des lignes d'une source sur un compte.
fn codes(conn: &mut Connection, source: &str, compte: &str) -> Vec<Option<String>> {
    repo::actualiser(conn).unwrap();
    let mut stmt = conn
        .prepare("SELECT l.lettrage FROM ecritures_lignes l JOIN ecritures e ON e.id = l.ecriture_id WHERE e.source = ?1 AND l.compte = ?2 ORDER BY l.id")
        .unwrap();
    stmt.query_map(params![source, compte], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
}

/// Le lettrage d'une source sur un compte est-il partiel ?
fn partiel(conn: &mut Connection, compte: &str, client: i64, code: &str) -> bool {
    let t = lettrage::tableau(conn, &FiltreLettrage { compte: compte.into(), client_id: Some(client), vue: VueLettrage::Toutes, ..Default::default() }).unwrap();
    t.lignes.iter().filter(|l| l.lettrage.as_deref() == Some(code)).all(|l| l.partiel)
}

use rusqlite::params;

#[test]
fn codes_de_lettrage_qui_se_suivent() {
    assert_eq!(lettrage::code_suivant(None), "AA");
    assert_eq!(lettrage::code_suivant(Some("AA")), "AB");
    assert_eq!(lettrage::code_suivant(Some("AZ")), "BA");
    assert_eq!(lettrage::code_suivant(Some("ZZ")), "AAA");
    assert_eq!(lettrage::code_suivant(Some("AZZ")), "BAA");
}

#[test]
fn lettrage_automatique_des_clients_et_des_fournisseurs() {
    let mut conn = base();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Lettré", None);
    let jour = aujourd_hui();
    let pose = || vec![ligne("Pose", "h", 1_000, 10_000_000, t20)];

    // Payée en entier : la facture et le règlement prennent le même code, complet.
    let f1 = facture_du(&mut conn, client, pose(), &jour, |_| {});
    let r1 = reglements::creer(&mut conn, reglement(client, &jour, "virement", 120_000, vec![(net(&f1), 120_000)])).unwrap();
    let code = codes(&mut conn, &format!("vente:{}", f1.id), "411")[0].clone().expect("facture lettrée");
    assert_eq!(code, "AA");
    assert_eq!(codes(&mut conn, &format!("reglement:{}", r1.resume.id), "411"), [Some(code.clone())]);
    assert!(!partiel(&mut conn, "411", client, &code));

    // Payée en partie : lettrage partiel, complété par le second règlement sous le même code.
    let f2 = facture_du(&mut conn, client, pose(), &jour, |_| {});
    reglements::creer(&mut conn, reglement(client, &jour, "virement", 50_000, vec![(net(&f2), 50_000)])).unwrap();
    let c2 = codes(&mut conn, &format!("vente:{}", f2.id), "411")[0].clone().expect("partiel");
    assert_eq!(c2, "AB");
    assert!(partiel(&mut conn, "411", client, &c2));
    reglements::creer(&mut conn, reglement(client, &jour, "virement", 70_000, vec![(net(&f2), 70_000)])).unwrap();
    assert_eq!(codes(&mut conn, &format!("vente:{}", f2.id), "411")[0].as_deref(), Some("AB"));
    assert!(!partiel(&mut conn, "411", client, "AB"));

    // Une facture impayée n'est pas lettrée ; un chèque rejeté se lettre avec son rejet.
    let f3 = facture_du(&mut conn, client, pose(), &jour, |_| {});
    assert_eq!(codes(&mut conn, &format!("vente:{}", f3.id), "411"), [None]);
    let cheque = reglements::creer(&mut conn, reglement(client, &jour, "cheque", 120_000, vec![(net(&f3), 120_000)])).unwrap();
    assert!(codes(&mut conn, &format!("vente:{}", f3.id), "411")[0].is_some());
    reglements::rejeter(&mut conn, cheque.resume.id, &jour, Some("Sans provision".into())).unwrap();
    assert_eq!(codes(&mut conn, &format!("vente:{}", f3.id), "411"), [None], "le rejet rend la facture due");
    let rejet = codes(&mut conn, &format!("reglement:{}", cheque.resume.id), "411");
    assert!(rejet.len() == 2 && rejet[0].is_some() && rejet[0] == rejet[1], "{rejet:?}");

    // Les codes ne changent pas d'une actualisation à l'autre ; un code abandonné ne resert pas.
    repo::recalculer(&mut conn).unwrap();
    assert_eq!(codes(&mut conn, &format!("vente:{}", f1.id), "411")[0].as_deref(), Some("AA"));
    let f4 = facture_du(&mut conn, client, pose(), &jour, |_| {});
    reglements::creer(&mut conn, reglement(client, &jour, "virement", 120_000, vec![(net(&f4), 120_000)])).unwrap();
    let c4 = codes(&mut conn, &format!("vente:{}", f4.id), "411")[0].clone().unwrap();
    assert!(!["AA", "AB"].contains(&c4.as_str()) && c4 != rejet[0].clone().unwrap(), "{c4}");

    // Fournisseur : facture et paiement par virement ; traite acceptée : 403 se lettre à l'échéance.
    let b = banque(&conn);
    let f = fournisseur(&mut conn, "Scierie lettrée", |_| {});
    let a = achat_enregistre(&mut conn, TypeAchat::FactureFournisseur, f, "SL-1", &jour, &[(10_000, "601", t20)]);
    let ea = echeance_fournisseur(&conn, a.id);
    let p = payer(&mut conn, f, &jour, "virement", Some(b), vec![(ea, 12_000)], None);
    let ca = codes(&mut conn, &format!("achat:{}", a.id), "401");
    assert!(ca[0].is_some() && ca == codes(&mut conn, &format!("paiement:{p}"), "401"), "{ca:?}");
    let a2 = achat_enregistre(&mut conn, TypeAchat::FactureFournisseur, f, "SL-2", &plus_jours(&jour, -20), &[(10_000, "601", t20)]);
    let ea2 = echeance_fournisseur(&conn, a2.id);
    let traite = payer(&mut conn, f, &plus_jours(&jour, -20), "traite", Some(b), vec![(ea2, 12_000)], Some(plus_jours(&jour, -5)));
    let c403 = codes(&mut conn, &format!("paiement:{traite}"), "403");
    assert!(c403.len() == 2 && c403[0].is_some() && c403[0] == c403[1], "{c403:?}");

    // Validées, les écritures gardent leur lettrage et se lettrent encore.
    conn.execute("UPDATE ecritures SET validee_le = '2026-12-01T00:00:00Z', numero = 'X' || id", []).unwrap();
    let f5 = facture_du(&mut conn, client, pose(), &jour, |_| {});
    reglements::creer(&mut conn, reglement(client, &jour, "virement", 120_000, vec![(net(&f5), 120_000)])).unwrap();
    assert!(codes(&mut conn, &format!("vente:{}", f5.id), "411")[0].is_some());
    assert_eq!(codes(&mut conn, &format!("vente:{}", f1.id), "411")[0].as_deref(), Some("AA"));
}

#[test]
fn lettrage_manuel_par_montant_et_delettrage() {
    let mut conn = base();
    let jour = aujourd_hui();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Pénalisé", None);
    let autre = particulier(&mut conn, "Autre", None);
    // Une pénalité facturée par OD, payée par OD ; une facture impayée à côté.
    let f = facture_du(&mut conn, client, vec![ligne("Pose", "h", 1_000, 10_000_000, t20)], &jour, |_| {});
    let penalite = saisie::creer(&mut conn, &[od(&jour, "PEN-1", vec![au_client(client, l("411", 4_000, 0)), l("7631", 0, 4_000)])]).unwrap()[0];
    let paye = saisie::creer(&mut conn, &[od(&jour, "VIR PEN-1", vec![l("512", 4_000, 0), au_client(client, l("411", 0, 4_000))])]).unwrap()[0];
    let ligne_411 = |conn: &Connection, ecriture: i64| -> i64 {
        conn.query_row("SELECT id FROM ecritures_lignes WHERE ecriture_id = ?1 AND compte = '411'", [ecriture], |r| r.get(0)).unwrap()
    };
    let (lp, lv) = (ligne_411(&conn, penalite), ligne_411(&conn, paye));

    // Lettrage par montant et référence : la pénalité et son paiement, pas la facture.
    assert_eq!(lettrage::par_montant(&mut conn, "411", Some(client), None).unwrap(), 1);
    let t = lettrage::tableau(&mut conn, &FiltreLettrage { compte: "411".into(), client_id: Some(client), ..Default::default() }).unwrap();
    assert_eq!(t.lignes.len(), 1, "à lettrer : la facture seule");
    assert_eq!(t.solde_non_lettre, 120_000);
    assert_eq!(codes(&mut conn, &format!("vente:{}", f.id), "411"), [None]);

    // Délettrer, puis lettrer à la main ; le partiel se complète.
    assert_eq!(lettrage::delettrer(&mut conn, &[lp]).unwrap(), 2);
    let ef = f_ecriture(&mut conn, f.id);
    let lf = ligne_411(&conn, ef);
    let r = lettrage::lettrer(&mut conn, &[lp, lf]).unwrap();
    assert!(r.partiel && r.lignes == 2, "{r:?}");
    let r = lettrage::lettrer(&mut conn, &[lv, lp]).unwrap();
    assert_eq!((r.lignes, r.code.as_str()), (3, r.code.as_str()), "le groupe s'agrandit");
    assert!(r.partiel, "facture 1 200 € + pénalité − 40 € : partiel");

    // Refus : deux clients, une ligne lettrée d'après les affectations, une ligne seule.
    let fa = facture_du(&mut conn, autre, vec![ligne("Pose", "h", 1_000, 10_000_000, t20)], &jour, |_| {});
    let efa = f_ecriture(&mut conn, fa.id);
    let lfa = ligne_411(&conn, efa);
    let refus = lettrage::lettrer(&mut conn, &[lv, lfa]).unwrap_err();
    assert!(refus.to_string().contains("même client"), "{refus}");
    reglements::creer(&mut conn, reglement(autre, &jour, "virement", 120_000, vec![(net(&fa), 120_000)])).unwrap();
    repo::actualiser(&mut conn).unwrap();
    let auto = ligne_411(&conn, efa);
    assert!(lettrage::delettrer(&mut conn, &[auto]).unwrap_err().to_string().contains("affectations"));
    let seule = saisie::creer(&mut conn, &[od(&jour, "X", vec![au_client(autre, l("411", 100, 0)), l("7631", 0, 100)])]).unwrap()[0];
    let ls = ligne_411(&conn, seule);
    assert!(lettrage::lettrer(&mut conn, &[ls]).is_err());

    // Le journal d'audit garde lettrages et délettrages.
    let traces: i64 = conn.query_row("SELECT count(*) FROM journal_audit WHERE entite = 'lettrage'", [], |r| r.get(0)).unwrap();
    assert_eq!(traces, 4);
}

/// L'écriture d'une facture émise (après actualisation).
fn f_ecriture(conn: &mut Connection, document: i64) -> i64 {
    repo::actualiser(conn).unwrap();
    conn.query_row("SELECT id FROM ecritures WHERE source = ?1", [format!("vente:{document}")], |r| r.get(0)).unwrap()
}

#[test]
fn concordance_des_comptes_clients_et_fournisseurs() {
    let mut conn = base();
    let jour = aujourd_hui();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Concordant", None);
    let f = facture_du(&mut conn, client, vec![ligne("Pose", "h", 1_000, 10_000_000, t20)], &jour, |_| {});
    reglements::creer(&mut conn, reglement(client, &jour, "virement", 50_000, vec![(net(&f), 50_000)])).unwrap();
    reglements::creer(&mut conn, reglement(client, &jour, "virement", 10_000, vec![])).unwrap();
    let frs = fournisseur(&mut conn, "Concordant SA", |_| {});
    let b = banque(&conn);
    let a = achat_enregistre(&mut conn, TypeAchat::FactureFournisseur, frs, "C-1", &jour, &[(10_000, "601", t20)]);
    let ea = echeance_fournisseur(&conn, a.id);
    payer(&mut conn, frs, &jour, "virement", Some(b), vec![(ea, 5_000)], None);
    achat_enregistre(&mut conn, TypeAchat::AvoirFournisseur, frs, "C-AV", &jour, &[(1_000, "601", t20)]);
    repo::actualiser(&mut conn).unwrap();
    let c = validation::concordance(&conn).unwrap();
    assert!(c.clients.is_empty() && c.fournisseurs.is_empty(), "{c:?}");
    assert_eq!((c.clients_comptabilite, c.clients_gestion), (60_000, 60_000));
    assert_eq!((c.fournisseurs_comptabilite, c.fournisseurs_gestion), (-5_800, -5_800));

    // Une écriture saisie sur 411 : le compte du client ne concorde plus.
    saisie::creer(&mut conn, &[od(&jour, "OD-411", vec![au_client(client, l("411", 2_500, 0)), l("7631", 0, 2_500)])]).unwrap();
    let c = validation::concordance(&conn).unwrap();
    assert_eq!(c.clients.len(), 1);
    assert_eq!((c.clients[0].id, c.clients[0].comptabilite, c.clients[0].gestion), (client, 62_500, 60_000));
}

#[test]
fn validation_numerotation_verrouillage_et_restauration() {
    let mut conn = base();
    let annee: i32 = aujourd_hui()[..4].parse().unwrap();
    let (an, cette) = (annee - 1, annee);
    conn.execute("UPDATE exercices SET date_fin = ?1", [format!("{an}-12-31")]).unwrap();
    conn.execute("INSERT INTO exercices (date_debut, date_fin) VALUES (?1, ?2)", [format!("{cette}-01-01"), format!("{cette}-12-31")]).unwrap();
    let jour = aujourd_hui();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Validé", None);
    let d = |a: i32, mj: &str| format!("{a}-{mj}");
    saisie::creer(
        &mut conn,
        &[
            od(&d(an, "05-02"), "B", vec![l("627", 100, 0), l("512", 0, 100)]),
            od(&d(an, "03-01"), "A", vec![l("627", 100, 0), l("512", 0, 100)]),
            od(&d(cette, "01-15"), "C", vec![l("627", 100, 0), l("512", 0, 100)]),
        ],
    )
    .unwrap();
    let f = facture_du(&mut conn, client, vec![ligne("Pose", "h", 1_000, 10_000_000, t20)], &jour, |_| {});

    // Avant la validation : une copie pour la restauration.
    let dossier = std::env::temp_dir().join(format!("anvaya-validation-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dossier);
    let avant = dossier.join("avant.sqlite");
    crate::sauvegarde::sauvegarder_vers(&conn, &avant).unwrap();
    assert!(validation::avertissement_restauration(&conn, &avant).unwrap().is_none(), "rien de validé");

    // Aperçu, puis validation jusqu'à aujourd'hui avec verrouillage.
    let a = validation::apercu(&mut conn, &jour).unwrap();
    assert_eq!(a.a_valider, 4);
    assert!(a.bloquantes.is_empty() && a.concordance.clients.is_empty(), "{a:?}");
    assert!(validation::valider(&mut conn, None, &plus_jours(&jour, 1), true).unwrap_err().to_string().contains("avenir"));
    let bilan = validation::valider(&mut conn, Some(&dossier), &jour, true).unwrap();
    assert_eq!(bilan.validees, 4);
    assert!(bilan.sauvegarde.as_deref().is_some_and(|s| std::path::Path::new(s).is_file()), "{:?}", bilan.sauvegarde);
    let copie = std::path::Path::new(bilan.sauvegarde.as_deref().unwrap_or_default());
    assert!(copie.file_name().unwrap().to_string_lossy().starts_with("avant-validation-"), "{copie:?}");
    let origines: Vec<&str> = crate::sauvegarde::lister_sauvegardes(copie.parent().unwrap()).iter().map(|s| s.origine).collect();
    assert_eq!(origines, ["avant_validation"], "pas une sauvegarde automatique (sa rotation ne la touche pas)");
    assert_eq!(bilan.date_verrouillage.as_deref(), Some(jour.as_str()));
    let numero = |piece: &str| -> String { conn.query_row("SELECT numero FROM ecritures WHERE piece_ref = ?1", [piece], |r| r.get(0)).unwrap() };
    assert_eq!((numero("A"), numero("B"), numero("C")), ("000001".into(), "000002".into(), "000001".into()), "par exercice, dans l'ordre des dates");
    let vente: String = conn.query_row("SELECT numero FROM ecritures WHERE source = ?1", [format!("vente:{}", f.id)], |r| r.get(0)).unwrap();
    assert_eq!(vente, "000002");
    assert_eq!(bilan.numeros.len(), 2);

    // Verrouillé : plus rien ne se date d'aujourd'hui ; une pièce du jour va au lendemain.
    let refus = saisie::creer(&mut conn, &[od(&jour, "D", vec![l("627", 100, 0), l("512", 0, 100)])]).unwrap_err();
    assert!(refus.to_string().contains("validée jusqu'au"), "{refus}");
    let f2 = facture_du(&mut conn, client, vec![ligne("Pose", "h", 1_000, 10_000_000, t20)], &jour, |_| {});
    let e2 = ecritures(&mut conn, &format!("vente:{}", f2.id));
    assert_eq!((e2[0].resume.date.clone(), e2[0].resume.piece_date.clone()), (plus_jours(&jour, 1), jour.clone()));
    assert!(validation::valider(&mut conn, None, &plus_jours(&jour, -1), true).unwrap_err().to_string().contains("ne recule pas"));
    assert!(validation::valider(&mut conn, None, &jour, true).unwrap_err().to_string().contains("Aucune écriture"));
    assert!(conn.execute("UPDATE parametres_comptabilite SET date_verrouillage = ?1", [plus_jours(&jour, -3)]).is_err(), "le verrou ne recule jamais");

    // Une écriture qui ne peut pas être faite bloque la validation.
    conn.execute("INSERT INTO compta_anomalies (source, gravite, message) VALUES ('vente:999999', 'erreur', 'Compte manquant.')", []).unwrap();
    assert!(validation::apercu(&mut conn, &jour).unwrap().bloquantes.len() == 1);
    conn.execute("DELETE FROM compta_anomalies WHERE source = 'vente:999999'", []).unwrap();

    // Restaurer la copie d'avant : avertissement.
    let message = validation::avertissement_restauration(&conn, &avant).unwrap().expect("avertissement");
    assert!(message.contains("les 4 écritures validées depuis seront perdues"), "{message}");
    let apres = dossier.join("apres.sqlite");
    crate::sauvegarde::sauvegarder_vers(&conn, &apres).unwrap();
    assert!(validation::avertissement_restauration(&conn, &apres).unwrap().is_none());

    // Le journal d'audit ; les exercices et leur dernier numéro.
    let traces: i64 = conn.query_row("SELECT count(*) FROM journal_audit WHERE entite = 'comptabilite' AND action = 'validation'", [], |r| r.get(0)).unwrap();
    assert_eq!(traces, 1);
    let x = validation::exercices(&conn).unwrap();
    assert_eq!(x.iter().map(|e| (e.validees, e.dernier_numero.clone())).collect::<Vec<_>>(), [(2, Some("000002".into())), (2, Some("000002".into()))]);
    let x = validation::creer_exercice_suivant(&conn).unwrap();
    assert_eq!(x.last().map(|e| e.date_debut.clone()), Some(format!("{}-01-01", cette + 1)));
    let _ = std::fs::remove_dir_all(&dossier);
}

// ---------------------------------------------------------------------------
// Étape 10E : relevés bancaires et rapprochement.
// ---------------------------------------------------------------------------

use super::rapprochement::{self, SaisieDepuisReleve};
use super::releves;

/// Un relevé CAMT.053 du compte de `banque()` : (date, montant en centimes, libellé, identifiant).
fn camt(id: &str, ouverture: i64, operations: &[(&str, i64, &str, &str)]) -> Vec<u8> {
    let euros = |c: i64| format!("{}.{:02}", c.abs() / 100, c.abs() % 100);
    let sens = |c: i64| if c < 0 { "DBIT" } else { "CRDT" };
    let cloture = ouverture + operations.iter().map(|o| o.1).sum::<i64>();
    let mut x = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.02"><BkToCstmrStmt><GrpHdr><MsgId>{id}</MsgId></GrpHdr>
<Stmt><Id>{id}</Id><Acct><Id><IBAN>FR7630006000011234567890189</IBAN></Id></Acct>
<Bal><Tp><CdOrPrtry><Cd>OPBD</Cd></CdOrPrtry></Tp><Amt Ccy="EUR">{}</Amt><CdtDbtInd>{}</CdtDbtInd><Dt><Dt>{}</Dt></Dt></Bal>
<Bal><Tp><CdOrPrtry><Cd>CLBD</Cd></CdOrPrtry></Tp><Amt Ccy="EUR">{}</Amt><CdtDbtInd>{}</CdtDbtInd><Dt><Dt>{}</Dt></Dt></Bal>"#,
        euros(ouverture),
        sens(ouverture),
        operations.first().map(|o| o.0).unwrap_or("2026-01-01"),
        euros(cloture),
        sens(cloture),
        operations.last().map(|o| o.0).unwrap_or("2026-01-01"),
    );
    for (date, montant, libelle, ident) in operations {
        x.push_str(&format!(
            "<Ntry><Amt Ccy=\"EUR\">{}</Amt><CdtDbtInd>{}</CdtDbtInd><Sts>BOOK</Sts><BookgDt><Dt>{date}</Dt></BookgDt><AcctSvcrRef>{ident}</AcctSvcrRef><AddtlNtryInf>{libelle}</AddtlNtryInf></Ntry>",
            euros(*montant),
            sens(*montant)
        ));
    }
    x.push_str("</Stmt></BkToCstmrStmt></Document>");
    x.into_bytes()
}

fn operation(conn: &Connection, libelle: &str) -> i64 {
    conn.query_row("SELECT id FROM releves_lignes WHERE libelle LIKE ?1 ORDER BY id DESC LIMIT 1", [format!("{libelle}%")], |r| r.get(0)).unwrap()
}

fn pointee(conn: &Connection, ligne: i64) -> bool {
    conn.query_row("SELECT pointage_id IS NOT NULL FROM releves_lignes WHERE id = ?1", [ligne], |r| r.get(0)).unwrap()
}

#[test]
fn import_controles_et_doublons() {
    let mut conn = base();
    let b = banque(&conn);
    let jour = aujourd_hui();
    let ops = [(jour.as_str(), 120_000, "VIR RECU DUPONT", "B1"), (jour.as_str(), -1_250, "FRAIS TENUE DE COMPTE", "B2")];
    let bilan = releves::importer_octets(&mut conn, b, "dec.xml", &camt("R1", 10_000, &ops), None).unwrap();
    assert_eq!((bilan.releves, bilan.operations, bilan.doublons), (1, 2, 0));
    // Le même fichier : refusé ; un relevé qui recouvre le premier : ses opérations déjà là écartées.
    assert!(releves::importer_octets(&mut conn, b, "dec.xml", &camt("R1", 10_000, &ops), None).unwrap_err().to_string().contains("déjà importé"));
    let plus = [ops[0], ops[1], (jour.as_str(), 5_000, "VIR RECU MARTIN", "B3")];
    let bilan = releves::importer_octets(&mut conn, b, "dec2.xml", &camt("R2", 10_000, &plus), None).unwrap();
    assert_eq!((bilan.operations, bilan.doublons), (1, 2));
    assert!(bilan.avertissements.iter().any(|a| a.contains("solde initial")), "{:?}", bilan.avertissements);
    // Un relevé qui ne s'équilibre pas, un autre compte : refusés.
    let faux = String::from_utf8(camt("R3", 0, &[(jour.as_str(), 100, "X", "B9")])).unwrap().replace("<Amt Ccy=\"EUR\">1.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt>", "<Amt Ccy=\"EUR\">2.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt>");
    assert!(releves::importer_octets(&mut conn, b, "faux.xml", faux.as_bytes(), None).unwrap_err().to_string().contains("ne s'équilibre pas"));
    let autre = String::from_utf8(camt("R4", 0, &[(jour.as_str(), 100, "X", "B8")])).unwrap().replace("FR7630006000011234567890189", "FR7610107001011234567890129");
    assert!(releves::importer_octets(&mut conn, b, "autre.xml", autre.as_bytes(), None).unwrap_err().to_string().contains("pas de « Crédit Agricole »"));

    // CFONB 120 et CSV sur la même banque.
    use super::releves::cfonb::tests::enregistrement;
    let cfonb = [
        enregistrement("01", "011226", "", "0000000000000{", ""),
        enregistrement("04", "021226", "PRLV EDF", "0000000000459}", ""),
        enregistrement("07", "311226", "", "0000000000459}", ""),
    ]
    .join("\r\n");
    assert_eq!(releves::importer_octets(&mut conn, b, "releve.txt", cfonb.as_bytes(), None).unwrap().operations, 1);
    let csv = format!("Date;Libellé;Montant\n{};COTISATION CARTE;-3,50\n", crate::commun::format::date(crate::i18n::Langue::Fr, &jour));
    let c = releves::tableur::deviner(&releves::tableur::apercu(&csv, 5).0, &releves::tableur::apercu(&csv, 5).1);
    assert!(releves::importer_octets(&mut conn, b, "releve.csv", csv.as_bytes(), None).unwrap_err().to_string().contains("colonnes"));
    assert_eq!(releves::importer_octets(&mut conn, b, "releve.csv", csv.as_bytes(), Some(c)).unwrap().operations, 1);
    let retenue: i64 = conn.query_row("SELECT count(*) FROM releves_csv WHERE banque_id = ?1", [b], |r| r.get(0)).unwrap();
    assert_eq!(retenue, 1, "colonnes retenues pour la banque");
    let traces: i64 = conn.query_row("SELECT count(*) FROM journal_audit WHERE entite = 'releve'", [], |r| r.get(0)).unwrap();
    assert_eq!(traces, 4);
}

#[test]
fn rapprochement_automatique_manuel_et_etat() {
    let mut conn = base();
    let b = banque(&conn);
    let t20 = taux(&conn, 2000);
    let jour = aujourd_hui();
    let client = particulier(&mut conn, "Rapproché", None);
    let pose = |ht: i64| vec![ligne("Pose", "h", 1_000, ht, t20)];
    let f1 = facture_du(&mut conn, client, pose(10_000_000), &jour, |_| {});
    let f2 = facture_du(&mut conn, client, pose(5_000_000), &jour, |_| {});
    let f3 = facture_du(&mut conn, client, pose(2_500_000), &jour, |_| {});
    // Deux règlements du même montant : la référence (le n° de la facture) départage.
    let f4 = facture_du(&mut conn, client, pose(10_000_000), &jour, |_| {});
    reglements::creer(&mut conn, reglement(client, &jour, "virement", 120_000, vec![(net(&f1), 120_000)])).unwrap();
    reglements::creer(&mut conn, reglement(client, &jour, "virement", 120_000, vec![(net(&f4), 120_000)])).unwrap();
    let r2 = reglements::creer(&mut conn, reglement(client, &jour, "virement", 60_000, vec![(net(&f2), 60_000)])).unwrap();
    let numero = |d: &DocumentDetail| d.numero.clone().unwrap();
    let ops = [
        (jour.as_str(), 120_000, format!("VIR SEPA RECU {}", numero(&f4)), "A1"),
        (jour.as_str(), 120_000, format!("VIR SEPA RECU {}", numero(&f1)), "A2"),
        (jour.as_str(), 60_000, "VIR SEPA RECU RAPPROCHE".to_string(), "A3"),
        (jour.as_str(), -1_250, "FRAIS TENUE DE COMPTE NOV".to_string(), "A4"),
        (jour.as_str(), 30_000, format!("VIR DURAND {}", numero(&f3)), "A5"),
        (jour.as_str(), 25_000, "REMISE ESPECES".to_string(), "A6"),
    ];
    let ops_ref: Vec<(&str, i64, &str, &str)> = ops.iter().map(|(d, m, l, i)| (*d, *m, l.as_str(), *i)).collect();
    let bilan = releves::importer_octets(&mut conn, b, "dec.xml", &camt("R1", 0, &ops_ref), None).unwrap();
    assert_eq!(bilan.pointees, 3, "les deux virements de 1 200 € (par leur facture) et celui de 600 €");
    let reglement_de = |conn: &Connection, ligne: i64| -> String {
        conn.query_row(
            "SELECT e.source FROM ecritures_lignes l JOIN ecritures e ON e.id = l.ecriture_id JOIN releves_lignes r ON r.pointage_id = l.pointage_id WHERE r.id = ?1",
            [ligne],
            |r| r.get(0),
        )
        .unwrap()
    };
    let r_f4: i64 = conn.query_row("SELECT reglement_id FROM affectations a JOIN echeances_clients e ON e.id = a.echeance_id WHERE e.document_id = ?1", [f4.id], |r| r.get(0)).unwrap();
    assert_eq!(reglement_de(&conn, operation(&conn, &format!("VIR SEPA RECU {}", numero(&f4)))), format!("reglement:{r_f4}"));

    // Une opération de frais : son écriture, sa contrepartie retenue.
    let frais = operation(&conn, "FRAIS TENUE");
    let e = rapprochement::creer_ecriture(&mut conn, &SaisieDepuisReleve { ligne_id: frais, compte: "627".into(), libelle: String::new(), client_id: None, fournisseur_id: None, retenir: true }).unwrap();
    let lue = repo::lire(&conn, e).unwrap();
    assert_eq!((lue.resume.origine.as_str(), lue.resume.journal.as_str(), lignes(&lue)), ("releve", "BQ", vec![("512".into(), 0, 1_250), ("627".into(), 1_250, 0)]));
    assert!(pointee(&conn, frais));

    // Le virement de Durand : la facture citée est proposée ; son règlement enregistré, l'opération se pointe.
    let durand = operation(&conn, "VIR DURAND");
    let s = rapprochement::suggestion(&conn, durand).unwrap();
    assert_eq!((s.client_id, s.echeances.contains(&net(&f3))), (Some(client), true));
    assert!(!rapprochement::pointer_operation(&mut conn, durand).unwrap(), "rien à pointer encore");
    reglements::creer(&mut conn, reglement(client, &jour, "virement", 30_000, vec![(net(&f3), 30_000)])).unwrap();
    assert!(rapprochement::pointer_operation(&mut conn, durand).unwrap());

    // Les espèces remises : pointées à la main avec une écriture saisie ; des totaux différents refusés.
    let especes = operation(&conn, "REMISE ESPECES");
    let od = saisie::creer(&mut conn, &[SaisieEcriture { journal: "BQ".into(), ..od(&jour, "ESP-1", vec![l("512", 25_000, 0), l("53", 0, 25_000)]) }]).unwrap()[0];
    let l512: i64 = conn.query_row("SELECT id FROM ecritures_lignes WHERE ecriture_id = ?1 AND compte = '512'", [od], |r| r.get(0)).unwrap();
    assert!(rapprochement::pointer(&mut conn, b, &[especes, durand], &[l512]).is_err(), "déjà pointée");
    let p = rapprochement::pointer(&mut conn, b, &[especes], &[l512]).unwrap();
    let t = rapprochement::tableau(&mut conn, b, true).unwrap();
    assert!(t.releve.is_empty() && t.ecritures.is_empty(), "tout est pointé : {t:?}");
    assert_eq!(t.pointages.len(), 6);

    // État de rapprochement : la banque et le compte concordent.
    let etat = rapprochement::etat(&mut conn, b, None).unwrap();
    assert_eq!((etat.solde_releve, etat.ecart), (Some(353_750), Some(0)), "{etat:?}");
    rapprochement::depointer(&conn, p).unwrap();
    let etat = rapprochement::etat(&mut conn, b, None).unwrap();
    assert_eq!((etat.ecritures.len(), etat.releve.len(), etat.ecart), (1, 1, Some(0)), "dépointées : de part et d'autre, l'écart reste nul");
    crate::compta::impression::pdf_etat_rapprochement(&mut conn, b, None).unwrap();

    // Un règlement modifié : son écriture change, le pointage ne tient plus.
    let virement_600 = operation(&conn, "VIR SEPA RECU RAPPROCHE");
    assert!(pointee(&conn, virement_600));
    reglements::corriger(&mut conn, r2.resume.id, reglement(client, &jour, "virement", 55_000, vec![(net(&f2), 55_000)]), Some("Montant".into())).unwrap();
    let t = rapprochement::tableau(&mut conn, b, false).unwrap();
    assert!(!pointee(&conn, virement_600) && t.releve.iter().any(|l| l.id == virement_600));

    // Le mois suivant : les frais retrouvent leur compte d'eux-mêmes.
    let suivant = [(jour.as_str(), -1_250, "FRAIS TENUE DE COMPTE DEC", "C1")];
    releves::importer_octets(&mut conn, b, "jan.xml", &camt("R2", 353_750, &suivant), None).unwrap();
    let t = rapprochement::tableau(&mut conn, b, false).unwrap();
    assert_eq!(t.releve.iter().find(|l| l.libelle.starts_with("FRAIS TENUE DE COMPTE DEC")).and_then(|l| l.contrepartie.clone()).as_deref(), Some("627"));
    let (faites, erreurs) = rapprochement::creer_ecritures_connues(&mut conn, b).unwrap();
    assert_eq!((faites, erreurs.len()), (1, 0));
    assert!(equilibrees(&conn));
}

#[test]
fn ecritures_anterieures_et_operation_pour_plusieurs_lignes() {
    let mut conn = base();
    let b = banque(&conn);
    let jour = aujourd_hui();
    let avant = plus_jours(&jour, -40);
    // Le solde de la banque repris à l'ouverture, avant le premier relevé.
    saisie::creer(&mut conn, &[SaisieEcriture { journal: "AN".into(), ..od(&avant, "AN-BQ", vec![l("512", 100_000, 0), l("890", 0, 100_000)]) }]).unwrap();
    // Deux remises d'espèces le même jour, créditées en une fois par la banque.
    for (piece, montant) in [("ESP-1", 10_000), ("ESP-2", 15_000)] {
        saisie::creer(&mut conn, &[SaisieEcriture { journal: "BQ".into(), ..od(&jour, piece, vec![l("512", montant, 0), l("53", 0, montant)]) }]).unwrap();
    }
    let bilan = releves::importer_octets(&mut conn, b, "r.xml", &camt("R1", 90_000, &[(jour.as_str(), 25_000, "VERSEMENT ESPECES", "E1")]), None).unwrap();
    assert_eq!(bilan.pointees, 1, "une opération pour deux lignes");
    let t = rapprochement::tableau(&mut conn, b, false).unwrap();
    assert_eq!(t.anterieures, 1);
    let (n, avertissement) = rapprochement::pointer_anterieures(&mut conn, b).unwrap();
    assert_eq!(n, 1);
    assert!(avertissement.is_some_and(|a| a.contains("solde initial")), "1 000 € au compte, 900 € au relevé");
    let etat = rapprochement::etat(&mut conn, b, None).unwrap();
    assert_eq!(etat.ecart, Some(-10_000));
}

// ---------------------------------------------------------------------------
// Étape 10F : exports pour le comptable, imports d'écritures.
// ---------------------------------------------------------------------------

use super::echanges::export::{self, ComptesTiers, DemandeExportCompta, FormatExport};
use super::echanges::import::{self, ModeImport};
use std::collections::HashMap;

/// Dossier temporaire d'un test (vidé).
fn dossier(nom: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("anvaya-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Octets ISO-8859-15 lus comme Latin-1 (les lettres du français sont aux mêmes places).
fn latin1(octets: &[u8]) -> String {
    octets.iter().map(|&b| b as char).collect()
}

fn demande(format: FormatExport) -> DemandeExportCompta {
    DemandeExportCompta { format, exercice_id: None, du: None, au: None, journal: None, nouvelles_seulement: false, comptes_tiers: ComptesTiers::Collectif }
}

/// Une facture réglée et une pénalité saisie, du jour ; l'exercice. TVA sur les débits : pas
/// d'écriture de fin de mois (datée après aujourd'hui, elle ne se validerait pas).
fn activite(conn: &mut Connection) -> (i64, i64) {
    conn.execute("UPDATE societe SET tva_sur_debits = 1", []).unwrap();
    let t20 = taux(conn, 2000);
    let jour = aujourd_hui();
    let client = particulier(conn, "Exporté", None);
    let f = facture_du(conn, client, vec![ligne("Pose", "h", 1_000, 10_000_000, t20)], &jour, |_| {});
    reglements::creer(conn, reglement(client, &jour, "virement", 120_000, vec![(net(&f), 120_000)])).unwrap();
    saisie::creer(conn, &[od(&jour, "PEN-1", vec![au_client(client, l("411", 4_000, 0)), l("7631", 0, 4_000)])]).unwrap();
    conn.execute("UPDATE ecritures SET libelle = 'Pénalité de retard' WHERE piece_ref = 'PEN-1'", []).unwrap();
    conn.execute("UPDATE ecritures_lignes SET libelle = 'Pénalité de retard' WHERE ecriture_id = (SELECT id FROM ecritures WHERE piece_ref = 'PEN-1')", []).unwrap();
    let exercice: i64 = conn.query_row("SELECT id FROM exercices ORDER BY date_debut LIMIT 1", [], |r| r.get(0)).unwrap();
    (client, exercice)
}

#[test]
fn fec_provisoire_puis_definitif() {
    let mut conn = base();
    let (_, exercice) = activite(&mut conn);
    let fec = DemandeExportCompta { exercice_id: Some(exercice), ..demande(FormatExport::Fec) };
    // Rien n'est validé : le FEC définitif est refusé, le provisoire numérote P000001…
    let a = export::apercu(&mut conn, &fec).unwrap();
    assert!(a.erreurs.first().is_some_and(|e| e.contains("ne sont pas validées")), "{a:?}");
    assert!(export::contenu(&mut conn, &fec).is_err());
    let provisoire = DemandeExportCompta { exercice_id: Some(exercice), ..demande(FormatExport::FecProvisoire) };
    let a = export::apercu(&mut conn, &provisoire).unwrap();
    assert!(a.erreurs.is_empty() && a.nom_fichier.starts_with("732829320FEC") && a.nom_fichier.ends_with("_provisoire.txt"), "{a:?}");
    let c = export::contenu(&mut conn, &provisoire).unwrap();
    let texte = latin1(&c.octets);
    let lignes: Vec<&str> = texte.split("\r\n").filter(|l| !l.is_empty()).collect();
    assert_eq!(
        lignes[0],
        "JournalCode\tJournalLib\tEcritureNum\tEcritureDate\tCompteNum\tCompteLib\tCompAuxNum\tCompAuxLib\tPieceRef\tPieceDate\tEcritureLib\tDebit\tCredit\tEcritureLet\tDateLet\tValidDate\tMontantdevise\tIdevise"
    );
    assert!(lignes.iter().all(|l| l.split('\t').count() == 18), "18 colonnes partout");
    assert!(lignes[1].split('\t').nth(2) == Some("P000001"));
    assert!(c.octets.contains(&0xE9), "« é » en ISO-8859-15");
    let penalite = lignes.iter().find(|l| l.contains("PEN-1") && l.contains("\t411\t")).unwrap();
    let champs: Vec<&str> = penalite.split('\t').collect();
    assert!(champs[6].starts_with("CLI") && champs[11] == "40,00" && champs[12] == "0,00" && champs[15].is_empty(), "{champs:?}");

    // Validé : le FEC définitif, numéros continus, date de validation, lettrage.
    validation::valider(&mut conn, None, &aujourd_hui(), false).unwrap();
    let c = export::contenu(&mut conn, &fec).unwrap();
    let texte = latin1(&c.octets);
    let lignes: Vec<Vec<&str>> = texte.split("\r\n").filter(|l| !l.is_empty()).skip(1).map(|l| l.split('\t').collect()).collect();
    let mut numeros: Vec<&str> = lignes.iter().map(|l| l[2]).collect();
    numeros.dedup();
    assert_eq!(numeros, (1..=numeros.len()).map(|i| format!("{i:06}")).collect::<Vec<_>>().iter().map(String::as_str).collect::<Vec<_>>());
    assert!(lignes.iter().all(|l| l[15].len() == 8), "ValidDate partout");
    assert!(lignes.iter().any(|l| l[4] == "411" && l[13] == "AA" && l[14].len() == 8), "la facture et son règlement lettrés");
    let exportees: i64 = conn.query_row("SELECT count(*) FROM ecritures WHERE exportee_le IS NOT NULL", [], |r| r.get(0)).unwrap();
    assert_eq!(exportees, 0, "le FEC ne pose pas de date d'export");
}

#[test]
fn formats_du_comptable_et_nouvelles_seulement() {
    let mut conn = base();
    let (_, _) = activite(&mut conn);
    let jour = aujourd_hui();
    let periode = |f: FormatExport| DemandeExportCompta { du: Some(jour.clone()), au: Some(jour.clone()), ..demande(f) };
    // Rien de validé : rien à exporter.
    let a = export::apercu(&mut conn, &periode(FormatExport::EbpPivot)).unwrap();
    assert_eq!((a.ecritures, a.non_validees > 0), (0, true));
    assert!(export::contenu(&mut conn, &periode(FormatExport::EbpPivot)).unwrap_err().to_string().contains("ne le sont pas encore"));
    validation::valider(&mut conn, None, &jour, false).unwrap();

    let ebp = latin1(&export::contenu(&mut conn, &periode(FormatExport::EbpPivot)).unwrap().octets);
    assert!(ebp.starts_with("###EBPPivotV1\r\n"));
    assert!(ebp.lines().skip(1).all(|l| l.ends_with(",EUR") && l.split(',').count() == 11), "{ebp}");
    assert!(ebp.contains("\"Penalite de retard\""), "ASCII sans accents");
    let sage = export::contenu(&mut conn, &DemandeExportCompta { comptes_tiers: ComptesTiers::Auxiliaire, ..periode(FormatExport::SageXimport) }).unwrap();
    let sage = latin1(&sage.octets);
    assert!(sage.lines().all(|l| l.chars().count() == 137), "largeur fixe");
    assert!(sage.lines().any(|l| l[35..46].starts_with("CLI")), "compte auxiliaire : le code du client");
    let quadra = latin1(&export::contenu(&mut conn, &periode(FormatExport::Quadratus)).unwrap().octets);
    assert!(quadra.lines().all(|l| l.starts_with('M') && l.chars().count() == 155), "{quadra}");
    assert!(quadra.lines().any(|l| &l[1..9] == "41100000" && &l[43..55] == "000000004000"), "{quadra}");
    let cegid = latin1(&export::contenu(&mut conn, &periode(FormatExport::CegidCcmx)).unwrap().octets);
    assert!(cegid.lines().all(|l| l.split(',').count() == 10 && l.ends_with(',')), "{cegid}");

    // Exporté pour de bon : la date d'export ; puis « nouvelles seulement » : plus rien.
    let d = dossier("export-ebp");
    let bilan = export::exporter(&mut conn, &periode(FormatExport::EbpPivot), &d.join("ebp.txt")).unwrap();
    assert!(bilan.ecritures > 0 && d.join("ebp.txt").is_file());
    let nouvelles = DemandeExportCompta { nouvelles_seulement: true, ..periode(FormatExport::EbpPivot) };
    assert_eq!(export::apercu(&mut conn, &nouvelles).unwrap().ecritures, 0);
    let h = super::echanges::historique(&conn).unwrap();
    assert_eq!((h.len(), h[0].sens.as_str(), h[0].format.as_str()), (1, "export", "ebp_pivot"));
    let _ = std::fs::remove_dir_all(&d);
}

/// Soldes par compte (débit − crédit), toutes écritures.
fn soldes_comptes(conn: &mut Connection) -> BTreeMap<String, i64> {
    let mut s = soldes(conn);
    s.retain(|_, v| *v != 0);
    s
}

#[test]
fn import_fec_aller_retour_a_nouveaux_et_tableur() {
    // Aller : le FEC provisoire d'une base.
    let mut a = base();
    let (_, exercice) = activite(&mut a);
    let d = dossier("import-fec");
    let fec = d.join("732829320FEC.txt");
    std::fs::write(&fec, export::contenu(&mut a, &DemandeExportCompta { exercice_id: Some(exercice), ..demande(FormatExport::FecProvisoire) }).unwrap().octets).unwrap();
    // Retour dans une autre base : mêmes soldes ; le client inconnu, ses lignes sans tiers.
    let mut b = base();
    let analyse = import::analyser(&b, &fec).unwrap();
    assert!(analyse.erreurs.is_empty(), "{analyse:?}");
    assert!(analyse.tiers_inconnus.iter().any(|t| t.starts_with("CLI")));
    let journaux: HashMap<String, String> = analyse.journaux.iter().map(|j| (j.code.clone(), j.propose.clone())).collect();
    assert_eq!(journaux.get("VE").map(String::as_str), Some("VE"));
    let bilan = import::importer(&mut b, &fec, ModeImport::Ecritures, &journaux).unwrap();
    assert_eq!(bilan.ecritures, analyse.ecritures);
    assert_eq!(soldes_comptes(&mut b), soldes_comptes(&mut a));
    let origines: i64 = b.query_row("SELECT count(*) FROM ecritures WHERE origine = 'import' AND echange_id = ?1", [bilan.echange_id], |r| r.get(0)).unwrap();
    assert_eq!(origines, bilan.ecritures);
    // Le même fichier : refusé ; annulé, il se réimporte.
    assert!(import::importer(&mut b, &fec, ModeImport::Ecritures, &journaux).unwrap_err().to_string().contains("déjà importé"));
    assert_eq!(super::echanges::annuler_import(&mut b, bilan.echange_id).unwrap() as i64, bilan.ecritures);
    import::importer(&mut b, &fec, ModeImport::Ecritures, &journaux).unwrap();

    // À-nouveaux d'après le FEC de l'exercice précédent : bilan, résultat, tiers en 890.
    let mut c = base();
    let debut = parametres::lire(&c).unwrap().debut;
    let fec_precedent = d.join("precedent.txt");
    let entete = "JournalCode\tJournalLib\tEcritureNum\tEcritureDate\tCompteNum\tCompteLib\tCompAuxNum\tCompAuxLib\tPieceRef\tPieceDate\tEcritureLib\tDebit\tCredit\tEcritureLet\tDateLet\tValidDate\tMontantdevise\tIdevise";
    let ligne_fec = |j: &str, n: u32, compte: &str, lib: &str, aux: &str, debit: &str, credit: &str| {
        format!("{j}\tJournal\t{n}\t20240115\t{compte}\t{lib}\t{aux}\t\tP{n}\t20240115\tEcriture {n}\t{debit}\t{credit}\t\t\t20241231\t\t")
    };
    let texte = [
        entete.to_string(),
        ligne_fec("BQ", 1, "512", "Banque", "", "1000,00", "0,00"),
        ligne_fec("BQ", 1, "101", "Capital", "", "0,00", "1000,00"),
        ligne_fec("VT", 2, "411", "Clients", "0DUPONT", "300,00", "0,00"),
        ligne_fec("VT", 2, "706", "Prestations", "", "0,00", "300,00"),
        ligne_fec("BQ", 3, "6226", "Honoraires", "", "100,00", "0,00"),
        ligne_fec("BQ", 3, "51299", "Banque secondaire", "", "0,00", "100,00"),
    ]
    .join("\r\n");
    std::fs::write(&fec_precedent, texte).unwrap();
    let analyse = import::analyser(&c, &fec_precedent).unwrap();
    assert_eq!((analyse.avant_debut, analyse.comptes_a_creer.iter().any(|x| x.numero == "51299")), (3, true));
    let journaux: HashMap<String, String> = analyse.journaux.iter().map(|j| (j.code.clone(), j.propose.clone())).collect();
    assert_eq!(journaux.get("VT").map(String::as_str), Some("VE"), "« VT » proposé en ventes");
    assert!(import::importer(&mut c, &fec_precedent, ModeImport::Ecritures, &journaux).unwrap_err().to_string().contains("à-nouveaux"));
    let bilan = import::importer(&mut c, &fec_precedent, ModeImport::ANouveaux, &journaux).unwrap();
    assert_eq!(bilan.ecritures, 1);
    let an: (String, String, String) = c.query_row("SELECT journal, date, origine FROM ecritures WHERE echange_id = ?1", [bilan.echange_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
    assert_eq!(an, ("AN".into(), debut.clone(), "import".into()));
    let s = soldes_comptes(&mut c);
    assert_eq!((s.get("512"), s.get("51299"), s.get("101"), s.get("120"), s.get("890")), (Some(&100_000), Some(&-10_000), Some(&-100_000), Some(&-20_000), Some(&30_000)), "{s:?}");
    assert!(!s.contains_key("411") && !s.contains_key("706"), "{s:?}");

    // Un tableau CSV : déséquilibré refusé, compte inconnu refusé, puis importé.
    let jour = crate::commun::format::date(crate::i18n::Langue::Fr, &aujourd_hui());
    let csv = d.join("ecritures.csv");
    std::fs::write(&csv, format!("Journal;Date;Pièce;Compte;Libellé;Débit;Crédit\nOD;{jour};SAL-1;641;Salaires;2 000,00;\nOD;{jour};SAL-1;421;Salaires;;1 900,00\n")).unwrap();
    assert!(import::analyser(&c, &csv).unwrap().erreurs.iter().any(|e| e.contains("déséquilibrée")));
    std::fs::write(&csv, format!("Journal;Date;Pièce;Compte;Libellé;Débit;Crédit\nOD;{jour};SAL-1;641;Salaires;2 000,00;\nOD;{jour};SAL-1;99999;Salaires;;2 000,00\n")).unwrap();
    assert!(import::analyser(&c, &csv).unwrap().erreurs.iter().any(|e| e.contains("99999")));
    std::fs::write(&csv, format!("Journal;Date;Pièce;Compte;Libellé;Débit;Crédit\nOD;{jour};SAL-1;641;Salaires;2 000,00;\nOD;{jour};SAL-1;421;Salaires;;2 000,00\n")).unwrap();
    let journaux: HashMap<String, String> = [("OD".to_string(), "OD".to_string())].into();
    let bilan = import::importer(&mut c, &csv, ModeImport::Ecritures, &journaux).unwrap();
    assert_eq!((bilan.ecritures, bilan.lignes), (1, 2));
    assert!(equilibrees(&c));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn import_tableur_en_tetes_anglais_et_espagnols() {
    let c = base();
    let d = dossier("import-en-tetes");
    let jour = crate::commun::format::date(crate::i18n::Langue::Fr, &aujourd_hui());
    let csv = d.join("ecritures.csv");
    let fichiers = [
        // Anglais : débit et crédit, puis montant et sens.
        format!("Journal;Date;Reference;Account;Description;Debit;Credit;Third party;Due date\nOD;{jour};SAL-1;641;Wages;2 000,00;;;\nOD;{jour};SAL-1;421;Wages;;2 000,00;;\n"),
        format!("Journal;Date;Ref;Account;Label;Amount;Direction\nOD;{jour};SAL-1;641;Wages;2 000,00;Dr\nOD;{jour};SAL-1;421;Wages;2 000,00;Cr\n"),
        // Espagnol (accents et casse indifférents) : debe et haber, puis importe et sentido (D / H).
        format!("DIARIO;Fecha;Asiento;Cuenta;Concepto;Debe;Haber;Tercero;Vencimiento\nOD;{jour};SAL-1;641;Nóminas;2 000,00;;;\nOD;{jour};SAL-1;421;Nóminas;;2 000,00;;\n"),
        format!("Diario;Fecha;Documento;Cuenta;Descripción;Importe;Sentido\nOD;{jour};SAL-1;641;Nóminas;2 000,00;D\nOD;{jour};SAL-1;421;Nóminas;2 000,00;H\n"),
        // Les en-têtes français restent reconnus, avec ou sans accent.
        format!("JOURNAL;Date;Piece;Compte;Libelle;Debit;Credit\nOD;{jour};SAL-1;641;Salaires;2 000,00;\nOD;{jour};SAL-1;421;Salaires;;2 000,00\n"),
    ];
    for contenu in fichiers {
        std::fs::write(&csv, &contenu).unwrap();
        let analyse = import::analyser(&c, &csv).unwrap();
        assert!(analyse.erreurs.is_empty(), "{contenu}\n{:?}", analyse.erreurs);
        assert_eq!((analyse.ecritures, analyse.lignes), (1, 2), "{contenu}");
    }
    // Une colonne manquante est citée dans les trois langues.
    std::fs::write(&csv, format!("Journal;Date;Account;Amount\nOD;{jour};641;10,00\n")).unwrap();
    let erreur = import::analyser(&c, &csv).unwrap_err().to_string();
    assert!(erreur.contains("Débit / Debit / Debe"), "{erreur}");
    let _ = std::fs::remove_dir_all(&d);
}
