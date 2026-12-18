//! Tests des documents de vente : verrouillage des documents émis, garde-fous des paramètres,
//! règle de TVA, cycle de vie des devis, mentions.

use rusqlite::Connection;

use super::model::{ContexteLignes, DemandeLigne, DetailsTransition, SaisieDocument, SaisieLigne};
use super::model::{DemandeFacture, DocumentDetail, Echeance, EtatLivraison};
use super::{echeancier, emission, facturation, prix, repo, suivi, transferts, Action, Etat, NatureAvoir, NatureFacture, TypeDocument};
use crate::catalogue::exemple;
use crate::clients::model::{SaisieClient, TypeClient};
use crate::clients::repo as clients;
use crate::commun::audit;
use crate::commun::calcul::{RemiseGlobale, TypeLigne};
use crate::db::ouvrir_en_memoire;
use crate::error::AppError;
use crate::parametres::{categories, commerciaux, reglements, tarifs, tva};
use crate::tiers::adresses::Adresse;
use crate::tiers::contacts::Contact;

fn id(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

pub(crate) fn taux(conn: &Connection, centiemes: i64) -> i64 {
    conn.query_row("SELECT id FROM taux_tva WHERE taux = ?1 ORDER BY id LIMIT 1", [centiemes], |r| r.get(0)).unwrap()
}

fn article(conn: &Connection, code: &str) -> i64 {
    conn.query_row("SELECT id FROM articles WHERE code = ?1", [code], |r| r.get(0)).unwrap()
}

pub(crate) fn adresse(ligne1: &str, cp: &str, ville: &str) -> Option<Adresse> {
    Some(Adresse { ligne1: Some(ligne1.into()), code_postal: Some(cp.into()), ville: Some(ville.into()), ..Default::default() })
}

pub(crate) fn particulier(conn: &mut Connection, nom: &str, taux_tva_id: Option<i64>) -> i64 {
    clients::creer(
        conn,
        SaisieClient {
            nom: Some(nom.into()),
            prenom: Some("Jean".into()),
            adresse: adresse("12 rue des Lilas", "69007", "Lyon"),
            taux_tva_id,
            ..Default::default()
        },
    )
    .unwrap()
    .id
}

/// Chiffre qui rend `chiffres` + lui valide pour la clé de Luhn (SIREN, SIRET).
fn cle_luhn(chiffres: &str) -> char {
    let somme: u32 = chiffres
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| {
            let d = u32::from(b - b'0');
            if i % 2 == 0 {
                let x = d * 2;
                if x > 9 { x - 9 } else { x }
            } else {
                d
            }
        })
        .sum();
    char::from(b'0' + ((10 - somme % 10) % 10) as u8)
}

/// SIRET valide et propre à chaque nom (une entreprise française a toujours un SIREN : la
/// facture électronique l'exige, phase 12).
pub(crate) fn siret_de_test(nom: &str) -> String {
    let empreinte = nom.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    let base = format!("{:08}", empreinte % 100_000_000);
    let siren = format!("{base}{}", cle_luhn(&base));
    let debut = format!("{siren}0001");
    format!("{debut}{}", cle_luhn(&debut))
}

pub(crate) fn entreprise(conn: &mut Connection, nom: &str, categorie: Option<i64>) -> i64 {
    clients::creer(
        conn,
        SaisieClient {
            type_client: TypeClient::Entreprise,
            raison_sociale: Some(nom.into()),
            siret: Some(siret_de_test(nom)),
            adresse: adresse("4 quai du Port", "74500", "Évian-les-Bains"),
            categorie_comptable_id: categorie,
            contacts: vec![
                Contact { nom: Some("Roux".into()), prenom: Some("Paul".into()), ..Default::default() },
                Contact { nom: Some("Lenoir".into()), prenom: Some("Marie".into()), principal: true, ..Default::default() },
            ],
            ..Default::default()
        },
    )
    .unwrap()
    .id
}

pub(crate) fn devis(client: i64, lignes: Vec<SaisieLigne>) -> SaisieDocument {
    SaisieDocument {
        type_document: TypeDocument::Devis,
        client_id: Some(client),
        date: repo::aujourd_hui(),
        lignes,
        ..Default::default()
    }
}

fn champ(e: AppError) -> String {
    match e {
        AppError::Validation { champ, .. } | AppError::Doublon { champ, .. } => champ,
        AppError::Base { message } => format!("base: {message}"),
    }
}

fn message(e: AppError) -> String {
    e.to_string()
}

fn message_et_champ(e: &AppError) -> (String, String) {
    match e {
        AppError::Validation { champ, message } | AppError::Doublon { champ, message } => (message.clone(), champ.clone()),
        AppError::Base { message } => (message.clone(), String::new()),
    }
}

fn evenements(conn: &Connection, id: i64) -> Vec<String> {
    audit::historique(conn, "devis", id).unwrap().into_iter().map(|e| e.action).collect()
}

#[test]
fn version_du_schema_et_reglage_des_dechets() {
    let conn = ouvrir_en_memoire();
    assert_eq!(id(&conn, "PRAGMA user_version"), crate::db::version_schema());
    assert_eq!(conn.query_row("SELECT mention_dechets FROM parametres_documents", [], |r| r.get::<_, String>(0)).unwrap(), "");
}

#[test]
fn facture_emise_inalterable() {
    let mut conn = ouvrir_en_memoire();
    let client = particulier(&mut conn, "Dupont", None);
    let t20 = taux(&conn, 2000);
    conn.execute_batch(&format!(
        "INSERT INTO documents_vente (id, type, date, etat, client_id, client_code, client_nom, client_type)
         VALUES (50, 'facture', '2026-12-01', 'brouillon', {client}, 'CLI00001', 'Jean Dupont', 'particulier');
         INSERT INTO documents_vente_lignes (id, document_id, ordre, type, designation, quantite, prix_unitaire, taux_tva_id, taux_tva, total_ht)
         VALUES (500, 50, 0, 'libre', 'Pose', 1000, 1000000, {t20}, 2000, 10000);
         INSERT INTO documents_vente_tva (document_id, ordre, taux_tva_id, taux_tva, base_ht, remise, deduction_ht, deduction_tva, net_ht, tva)
         VALUES (50, 0, {t20}, 2000, 10000, 0, 0, 0, 10000, 2000);"
    ))
    .unwrap();
    // Une facture ne s'émet qu'avec son PDF d'émission, archivé une seule fois.
    let emettre_sql = "UPDATE documents_vente SET numero = 'F2026-00001', etat = 'emis' WHERE id = 50";
    let e = conn.execute(emettre_sql, []).unwrap_err();
    assert!(e.to_string().contains("qu'avec son PDF"), "{e}");
    let pdf = |origine: &str, sha: char| {
        format!(
            "INSERT INTO documents_fichiers (document_id, version, origine, nom_fichier, sha256, taille, contenu, modele)
             VALUES (50, (SELECT coalesce(max(version), 0) + 1 FROM documents_fichiers WHERE document_id = 50), '{origine}',
                     'F.pdf', '{}', 4, x'25504446', 'test')",
            sha.to_string().repeat(64)
        )
    };
    conn.execute(&pdf("emission", 'a'), []).unwrap();
    assert!(conn.execute(&pdf("emission", 'b'), []).is_err(), "un seul PDF d'émission");
    conn.execute(emettre_sql, []).unwrap();
    for sql in [
        "UPDATE documents_fichiers SET nom_fichier = 'autre.pdf' WHERE document_id = 50".to_string(),
        "DELETE FROM documents_fichiers WHERE document_id = 50".to_string(),
        pdf("export", 'c'),
        pdf("reconstitution", 'd'),
    ] {
        assert!(conn.execute(&sql, []).is_err(), "{sql}");
    }

    for sql in [
        "UPDATE documents_vente SET total_ht = 1 WHERE id = 50",
        "DELETE FROM documents_vente WHERE id = 50",
        "UPDATE documents_vente_lignes SET quantite = 2000 WHERE id = 500",
        "DELETE FROM documents_vente_lignes WHERE id = 500",
        "INSERT INTO documents_vente_lignes (document_id, ordre, type, designation) VALUES (50, 1, 'texte', 'Ajout')",
        "UPDATE documents_vente_tva SET tva = 0 WHERE document_id = 50",
        "DELETE FROM documents_vente_tva WHERE document_id = 50",
    ] {
        let e = conn.execute(sql, []).expect_err(sql);
        assert!(e.to_string().contains("établissez un avoir"), "{sql} : {e}");
    }
    // Un brouillon se supprime, avec ses lignes.
    conn.execute_batch(&format!(
        "INSERT INTO documents_vente (id, type, date, etat, client_id, client_code, client_nom, client_type)
         VALUES (51, 'facture', '2026-12-02', 'brouillon', {client}, 'CLI00001', 'Jean Dupont', 'particulier');
         INSERT INTO documents_vente_lignes (document_id, ordre, type, designation) VALUES (51, 0, 'texte', 'Brouillon');
         DELETE FROM documents_vente WHERE id = 51;"
    ))
    .unwrap();
    assert_eq!(id(&conn, "SELECT count(*) FROM documents_vente_lignes WHERE document_id = 51"), 0);
    // Un numéro est obligatoire hors brouillon de facture, et unique par type.
    assert!(conn
        .execute(
            &format!("INSERT INTO documents_vente (type, date, etat, client_id, client_code, client_nom, client_type) VALUES ('devis', '2026-12-01', 'en_cours', {client}, 'C', 'N', 'particulier')"),
            [],
        )
        .is_err());
}

#[test]
fn cycle_de_vie_d_un_devis() {
    let mut conn = ouvrir_en_memoire();
    let (t10, t20) = (taux(&conn, 1000), taux(&conn, 2000));
    let client = particulier(&mut conn, "Dupont", Some(t10));
    let annee = &repo::aujourd_hui()[..4];
    let lignes = vec![
        SaisieLigne { type_ligne: TypeLigne::Titre, designation: "Cuisine".into(), ..Default::default() },
        SaisieLigne::libre("Pose de caissons", 10_000, 500_000, t10),
        SaisieLigne::libre("Plan de travail", 1_000, 1_000_000, t20),
    ];

    // Création : numéro, état, totaux, récapitulatif de TVA, adresses proposées.
    let d = repo::creer(&mut conn, devis(client, lignes)).unwrap();
    assert_eq!(d.numero.as_deref(), Some(format!("D{annee}-0001").as_str()));
    assert_eq!(d.etat, Etat::EnCours);
    assert_eq!((d.totaux.total_ht, d.totaux.total_tva, d.totaux.total_ttc), (60_000, 7_000, 67_000));
    assert_eq!(d.tva.len(), 2);
    assert_eq!(d.tva[0].libelle.as_deref(), Some("TVA 20 %"));
    assert_eq!(d.lignes[0].total_ht, None);
    assert_eq!(d.lignes[1].total_ht, Some(50_000));
    assert_eq!(d.adresse_facturation.as_deref(), Some("12 rue des Lilas\n69007 Lyon"));
    assert_eq!(d.adresse_chantier, d.adresse_facturation, "à défaut, l'adresse principale");
    assert_eq!(d.actions, [Action::Modifier, Action::Finaliser, Action::Dupliquer, Action::Supprimer]);
    assert_eq!(evenements(&conn, d.id), ["creation"]);

    // Enregistrer sans rien changer n'écrit rien.
    let saisie = |d: &super::model::DocumentDetail| SaisieDocument {
        lignes: d
            .lignes
            .iter()
            .map(|l| SaisieLigne {
                id: Some(l.id),
                type_ligne: l.type_ligne,
                designation: l.designation.clone(),
                quantite: l.quantite,
                prix_unitaire: l.prix_unitaire,
                taux_tva_id: l.taux_tva_id,
                ..Default::default()
            })
            .collect(),
        date_validite: d.date_validite.clone(),
        adresse_facturation_id: d.adresse_facturation_id,
        adresse_chantier_id: d.adresse_chantier_id,
        contact_id: d.contact_id,
        condition_paiement_id: d.condition_paiement_id,
        ..devis(client, vec![])
    };
    let meme = repo::modifier(&mut conn, d.id, saisie(&d)).unwrap();
    assert_eq!(meme.modifie_le, d.modifie_le);
    assert_eq!(evenements(&conn, d.id), ["creation"]);

    // Modifier une quantité : les identifiants des lignes sont conservés, le journal le dit.
    let mut s = saisie(&d);
    s.lignes[1].quantite = 12_000;
    let m = repo::modifier(&mut conn, d.id, s).unwrap();
    assert_eq!(m.lignes.iter().map(|l| l.id).collect::<Vec<_>>(), d.lignes.iter().map(|l| l.id).collect::<Vec<_>>());
    assert_eq!(m.totaux.total_ht, 70_000);
    let historique = audit::historique(&conn, "devis", d.id).unwrap();
    assert_eq!(historique.last().unwrap().details.as_ref().unwrap()["champs"], serde_json::json!(["lignes"]));
    let mut inconnue = saisie(&m);
    inconnue.lignes[1].id = Some(9999);
    assert_eq!(champ(repo::modifier(&mut conn, d.id, inconnue).unwrap_err()), "lignes.1");

    // Finaliser : mentions figées ; puis accepter (pas dans le futur) ; plus modifiable.
    let f = repo::changer_etat(&mut conn, d.id, Action::Finaliser, DetailsTransition::default()).unwrap();
    assert_eq!(f.etat, Etat::EnAttente);
    assert!(f.mentions_figees && f.emis_le.is_some());
    assert!(f.mentions.iter().any(|m| m.code == "certification_tva_10"));
    let demain = DetailsTransition { date: Some("2999-01-01".into()), motif: None };
    assert_eq!(champ(repo::changer_etat(&mut conn, d.id, Action::Accepter, demain).unwrap_err()), "date");
    let a = repo::changer_etat(&mut conn, d.id, Action::Accepter, DetailsTransition::default()).unwrap();
    assert_eq!((a.etat, a.date_acceptation.as_deref()), (Etat::Accepte, Some(repo::aujourd_hui().as_str())));
    assert!(repo::modifier(&mut conn, d.id, saisie(&a)).unwrap_err().to_string().contains("n'est plus modifiable"));
    assert!(repo::supprimer(&mut conn, d.id).is_err(), "un devis accepté ne se supprime pas");
    assert_eq!(champ(repo::changer_etat(&mut conn, d.id, Action::Finaliser, DetailsTransition::default()).unwrap_err()), "action");

    // Rouvrir, refuser avec un motif, supprimer.
    repo::changer_etat(&mut conn, d.id, Action::Reouvrir, DetailsTransition::default()).unwrap();
    let r = repo::changer_etat(&mut conn, d.id, Action::Refuser, DetailsTransition { date: None, motif: Some(" Trop cher ".into()) }).unwrap();
    assert_eq!((r.etat, r.motif_refus.as_deref()), (Etat::Refuse, Some("Trop cher")));
    let historique = audit::historique(&conn, "devis", d.id).unwrap();
    let finalisation = historique.iter().find(|e| e.action == "validation").unwrap().details.clone().unwrap();
    assert_eq!(finalisation["action"], "finaliser");
    assert_eq!((finalisation["de"].as_str(), finalisation["vers"].as_str()), (Some("en_cours"), Some("en_attente")));

    // Dupliquer : nouveau numéro, en cours, mêmes lignes.
    let copie = repo::dupliquer(&mut conn, d.id).unwrap();
    assert_eq!(copie.numero.as_deref(), Some(format!("D{annee}-0002").as_str()));
    assert_eq!((copie.etat, copie.lignes.len(), copie.totaux.total_ht), (Etat::EnCours, 3, 70_000));
    assert!(copie.lignes.iter().all(|l| !r.lignes.iter().any(|x| x.id == l.id)));

    repo::supprimer(&mut conn, d.id).unwrap();
    assert!(repo::lire(&conn, d.id).is_err());
    assert_eq!(evenements(&conn, d.id).last().map(String::as_str), Some("suppression"));
    assert_eq!(repo::lister(&conn, TypeDocument::Devis).unwrap().len(), 1);
}

#[test]
fn modifier_un_devis_envoye_recalcule_les_mentions_figees() {
    let mut conn = ouvrir_en_memoire();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Martin", None);
    let s = SaisieDocument { acompte_pourcent: Some(3000), ..devis(client, vec![SaisieLigne::libre("Porte", 1_000, 1_000_000, t20)]) };
    let d = repo::creer(&mut conn, s.clone()).unwrap();
    repo::changer_etat(&mut conn, d.id, Action::Finaliser, DetailsTransition::default()).unwrap();
    let acompte = |d: &super::model::DocumentDetail| d.mentions.iter().find(|m| m.code == "acompte").unwrap().texte.clone();
    assert!(acompte(&repo::lire(&conn, d.id).unwrap()).contains("36,00 €"));
    let mut s2 = s;
    s2.lignes[0].id = Some(d.lignes[0].id);
    s2.lignes[0].quantite = 2_000;
    let m = repo::modifier(&mut conn, d.id, s2).unwrap();
    assert!(m.mentions_figees);
    assert!(acompte(&m).contains("72,00 €"), "{}", acompte(&m));
}

#[test]
fn regle_de_tva_et_prix_des_lignes() {
    let mut conn = ouvrir_en_memoire();
    exemple::installer(&mut conn).unwrap();
    let (t10, t20) = (taux(&conn, 1000), taux(&conn, 2000));
    let autoliquidation = id(&conn, "SELECT id FROM taux_tva WHERE mention LIKE '%283-2 nonies%'");
    let sous_traitance = id(&conn, "SELECT id FROM categories_comptables WHERE nom LIKE 'Sous-traitance%'");
    let pose = article(&conn, "MO-POSE");
    let renovation = particulier(&mut conn, "Dupont", Some(t10));
    let pro = entreprise(&mut conn, "Hôtel du Lac", None);
    let btp = entreprise(&mut conn, "Bâti Sud", Some(sous_traitance));

    let preparer = |conn: &Connection, client| {
        prix::preparer_lignes(
            conn,
            &ContexteLignes { client_id: Some(client), ..Default::default() },
            &[DemandeLigne { article_id: pose, quantite: Some(8_000), configuration: None }],
        )
        .unwrap()
        .remove(0)
    };
    // Client à 10 % > taux de l'article ; sinon taux de l'article ; catégorie > tout.
    let l = preparer(&conn, renovation);
    assert_eq!((l.ligne.taux_tva_id, l.taux_tva, l.ligne.quantite), (Some(t10), 1000, 8_000));
    assert_eq!(l.ligne.code.as_deref(), Some("MO-POSE"));
    assert!(l.ligne.prix_unitaire > 0 && l.ligne.cout_unitaire.is_some());
    assert_eq!(preparer(&conn, pro).ligne.taux_tva_id, Some(t20));
    assert_eq!(preparer(&conn, btp).ligne.taux_tva_id, Some(autoliquidation));
    let infos = repo::infos_client(&conn, btp).unwrap();
    assert_eq!((infos.taux_impose_id, infos.taux_tva_id), (Some(autoliquidation), Some(autoliquidation)));

    // Un autre taux que celui imposé par la catégorie est refusé.
    let mut ligne = preparer(&conn, btp).ligne;
    ligne.taux_tva_id = Some(t20);
    let e = repo::creer(&mut conn, devis(btp, vec![ligne.clone()])).unwrap_err();
    assert_eq!(champ(e), "lignes.0.tauxTvaId");
    ligne.taux_tva_id = Some(autoliquidation);
    let d = repo::creer(&mut conn, devis(btp, vec![ligne])).unwrap();
    assert_eq!(d.totaux.total_tva, 0);
    let tva: Vec<_> = d.mentions.iter().filter(|m| m.code == "tva").map(|m| m.texte.as_str()).collect();
    assert_eq!(tva, ["Autoliquidation : TVA due par le preneur (art. 283-2 nonies du CGI)."]);
    assert!(!d.mentions.iter().any(|m| m.code == "mediateur"));

    // Franchise en base : aucune TVA, quelle que soit la saisie.
    conn.execute("UPDATE societe SET regime_tva = 'franchise'", []).unwrap();
    assert_eq!(preparer(&conn, renovation).ligne.taux_tva_id, None);
    let f = repo::creer(&mut conn, devis(renovation, vec![SaisieLigne::libre("Pose", 1_000, 1_000_000, t20)])).unwrap();
    assert_eq!((f.lignes[0].taux_tva_id, f.totaux.total_tva, f.tva.len()), (None, 0, 1));
    assert_eq!(f.tva[0].libelle.as_deref(), Some("TVA non applicable"));
    assert!(f.mentions.iter().any(|m| m.code == "franchise"));
    assert!(!f.mentions.iter().any(|m| m.code.starts_with("certification")));
}

#[test]
fn preparation_d_un_nouveau_devis() {
    let mut conn = ouvrir_en_memoire();
    conn.execute("UPDATE parametres_documents SET mention_dechets = 'Évacuation en déchèterie.'", []).unwrap();
    conn.execute("UPDATE societe SET mediateur_nom = 'Médiateur du bâtiment'", []).unwrap();
    let client = particulier(&mut conn, "Dupont", None);
    let s = repo::nouveau(&conn, TypeDocument::Devis, Some(client), None).unwrap();
    let aujourd_hui = repo::aujourd_hui();
    assert_eq!(s.date, aujourd_hui);
    assert!(s.date_validite.as_deref().is_some_and(|v| v > aujourd_hui.as_str()));
    assert_eq!(s.acompte_pourcent, Some(3000));
    assert_eq!(s.gestion_dechets.as_deref(), Some("Évacuation en déchèterie."));
    assert!(s.adresse_facturation_id.is_some() && s.contact_id.is_none());
    assert_eq!(s.condition_paiement_id, Some(1));
    assert!(repo::nouveau(&conn, TypeDocument::Avoir, None, None).is_err(), "un avoir vient d'une facture");

    let t20 = taux(&conn, 2000);
    let d = repo::creer(&mut conn, SaisieDocument { lignes: vec![SaisieLigne::libre("Porte", 1_000, 1_000_000, t20)], ..s }).unwrap();
    assert_eq!(d.contact, None);
    let codes: Vec<_> = d.mentions.iter().map(|m| m.code.as_str()).collect();
    assert!(codes.contains(&"dechets") && codes.contains(&"mediateur") && codes.contains(&"acompte"), "{codes:?}");
    assert!(d.avertissements.iter().any(|a| a.contains("début des travaux")), "{:?}", d.avertissements);

    // Client professionnel : le contact principal est proposé ; un contact d'un autre client est refusé.
    let hotel = entreprise(&mut conn, "Hôtel du Lac", None);
    let s = repo::nouveau(&conn, TypeDocument::Devis, Some(hotel), None).unwrap();
    let infos = repo::infos_client(&conn, hotel).unwrap();
    assert_eq!(infos.contacts.len(), 2);
    assert_eq!(s.contact_id, infos.contacts.iter().find(|c| c.principal).map(|c| c.id));
    let e = repo::creer(&mut conn, SaisieDocument { contact_id: Some(9999), ..s.clone() }).unwrap_err();
    assert_eq!(champ(e), "contactId");
    let e = repo::creer(&mut conn, SaisieDocument { adresse_chantier_id: d.adresse_facturation_id, ..s.clone() }).unwrap_err();
    assert_eq!(champ(e), "adresseChantierId", "adresse du client Dupont");
    let h = repo::creer(&mut conn, s).unwrap();
    assert_eq!(h.contact.as_deref(), Some("Marie Lenoir"));
    assert!(!h.mentions.iter().any(|m| m.code == "mediateur"), "médiateur : particuliers seulement");
}

#[test]
fn client_bloque_ou_archive() {
    let mut conn = ouvrir_en_memoire();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Dupont", None);
    let d = repo::creer(&mut conn, devis(client, vec![SaisieLigne::libre("Porte", 1_000, 1_000_000, t20)])).unwrap();
    conn.execute("UPDATE clients SET bloque = 1, motif_blocage = 'Impayés' WHERE id = ?1", [client]).unwrap();

    let e = repo::creer(&mut conn, devis(client, vec![])).unwrap_err();
    assert!(message(e).contains("bloqué (Impayés)"));
    assert!(repo::lire(&conn, d.id).unwrap().avertissements.iter().any(|a| a.contains("Client bloqué : Impayés")));
    let e = repo::changer_etat(&mut conn, d.id, Action::Finaliser, DetailsTransition::default()).unwrap_err();
    assert_eq!(champ(e), "clientId");
    assert!(repo::dupliquer(&mut conn, d.id).is_err());

    conn.execute("UPDATE clients SET bloque = 0, motif_blocage = NULL, archive = 1 WHERE id = ?1", [client]).unwrap();
    assert!(message(repo::creer(&mut conn, devis(client, vec![])).unwrap_err()).contains("archivé"));
    let martin = particulier(&mut conn, "Martin", None);
    let vide = repo::creer(&mut conn, devis(martin, vec![])).unwrap();
    let e = repo::changer_etat(&mut conn, vide.id, Action::Finaliser, DetailsTransition::default()).unwrap_err();
    assert_eq!(champ(e), "lignes", "rien à chiffrer");
}

#[test]
fn garde_fous_des_parametres_utilises_par_un_document() {
    let mut conn = ouvrir_en_memoire();
    conn.execute_batch(
        "INSERT INTO taux_tva (libelle, taux, compte_collecte, compte_deductible, ordre) VALUES ('TVA DOM 8,5 %', 850, '44571', '44566', 9);
         INSERT INTO commerciaux (nom) VALUES ('Morel');
         INSERT INTO tarifs (nom) VALUES ('Collectivités');
         INSERT INTO conditions_paiement (libelle, jours) VALUES ('15 jours', 15);
         INSERT INTO categories_comptables (nom) VALUES ('Clients DOM');",
    )
    .unwrap();
    let dom = id(&conn, "SELECT id FROM taux_tva WHERE taux = 850");
    let commercial = id(&conn, "SELECT id FROM commerciaux WHERE nom = 'Morel'");
    let tarif = id(&conn, "SELECT id FROM tarifs WHERE nom = 'Collectivités'");
    let condition = id(&conn, "SELECT id FROM conditions_paiement WHERE libelle = '15 jours'");
    let categorie = id(&conn, "SELECT id FROM categories_comptables WHERE nom = 'Clients DOM'");
    let client = entreprise(&mut conn, "Hôtel du Lac", Some(categorie));
    let d = repo::creer(
        &mut conn,
        SaisieDocument {
            commercial_id: Some(commercial),
            tarif_id: Some(tarif),
            condition_paiement_id: Some(condition),
            remise_globale: RemiseGlobale::Pourcentage(500),
            ..devis(client, vec![SaisieLigne::libre("Porte", 1_000, 1_000_000, dom)])
        },
    )
    .unwrap();
    assert_eq!(d.libelles.commercial.as_deref(), Some("Morel"));
    assert_eq!(d.condition_paiement.as_deref(), Some("15 jours"));
    assert_eq!((d.totaux.remise_ht, d.totaux.total_ht), (500, 9_500));
    // Le client n'y fait plus référence : seul le document retient ces éléments.
    conn.execute("UPDATE clients SET categorie_comptable_id = NULL WHERE id = ?1", [client]).unwrap();

    assert!(message(tva::supprimer(&conn, dom).unwrap_err()).contains("documents"));
    let renomme = tva::SaisieTaux {
        id: Some(dom),
        libelle: "TVA Outre-mer 8,5 %".into(),
        taux: 850,
        compte_collecte: Some("44571".into()),
        compte_deductible: Some("44566".into()),
        mention: None,
        actif: true,
        categorie_tva: None,
        code_exoneration: None,
    };
    tva::enregistrer(&conn, renomme.clone()).unwrap();
    let e = tva::enregistrer(&conn, tva::SaisieTaux { taux: 900, ..renomme }).unwrap_err();
    assert_eq!(champ(e), "taux");
    assert!(message(commerciaux::supprimer(&conn, commercial).unwrap_err()).contains("document"));
    assert!(message(tarifs::supprimer(&conn, tarif).unwrap_err()).contains("document"));
    assert!(message(reglements::supprimer_condition(&conn, condition).unwrap_err()).contains("documents"));
    assert!(message(categories::supprimer(&conn, categorie).unwrap_err()).contains("documents"));

    repo::supprimer(&mut conn, d.id).unwrap();
    commerciaux::supprimer(&conn, commercial).unwrap();
    tarifs::supprimer(&conn, tarif).unwrap();
}

#[test]
fn tarif_desactive_du_client_toujours_accepte() {
    let mut conn = ouvrir_en_memoire();
    conn.execute_batch("INSERT INTO tarifs (nom) VALUES ('Professionnels'); INSERT INTO tarifs (nom) VALUES ('Revendeurs');").unwrap();
    let pros = id(&conn, "SELECT id FROM tarifs WHERE nom = 'Professionnels'");
    let revendeurs = id(&conn, "SELECT id FROM tarifs WHERE nom = 'Revendeurs'");
    let client = entreprise(&mut conn, "Club de voile du Lac", None);
    conn.execute("UPDATE clients SET tarif_id = ?1 WHERE id = ?2", [pros, client]).unwrap();
    conn.execute("UPDATE tarifs SET actif = 0", []).unwrap();
    let s = repo::nouveau(&conn, TypeDocument::Devis, Some(client), None).unwrap();
    assert_eq!(s.tarif_id, Some(pros));
    let d = repo::creer(&mut conn, s.clone()).unwrap();
    assert_eq!(d.libelles.tarif.as_deref(), Some("Professionnels"), "le tarif du client reste accepté");
    let e = repo::creer(&mut conn, SaisieDocument { tarif_id: Some(revendeurs), ..s }).unwrap_err();
    assert_eq!(champ(e), "tarifId", "un autre tarif désactivé est refusé");
}

// ---------------------------------------------------------------------------
// Étape 4B : commandes et bons de livraison
// ---------------------------------------------------------------------------

/// Ligne d'article de la bibliothèque, au prix et à la TVA proposés.
pub(crate) fn ligne_article(conn: &Connection, code: &str, quantite: i64) -> SaisieLigne {
    prix::preparer_lignes(
        conn,
        &ContexteLignes::default(),
        &[DemandeLigne { article_id: article(conn, code), quantite: Some(quantite), configuration: None }],
    )
    .unwrap()
    .remove(0)
    .ligne
}

pub(crate) fn titre(texte: &str) -> SaisieLigne {
    SaisieLigne { type_ligne: TypeLigne::Titre, designation: texte.into(), ..Default::default() }
}

pub(crate) fn commande(client: i64, lignes: Vec<SaisieLigne>) -> SaisieDocument {
    SaisieDocument { type_document: TypeDocument::CommandeClient, ..devis(client, lignes) }
}

pub(crate) fn etat(conn: &mut Connection, id: i64, action: Action) -> Result<DocumentDetail, AppError> {
    repo::changer_etat(conn, id, action, DetailsTransition::default())
}

fn suivi_de<'a>(d: &'a DocumentDetail, code: &str) -> &'a super::model::SuiviLigne {
    let ligne = d.lignes.iter().find(|l| l.code.as_deref() == Some(code) || l.designation == code).unwrap();
    d.suivi.iter().find(|s| s.ligne_id == ligne.id).unwrap()
}

fn quantite(d: &DocumentDetail, code: &str) -> i64 {
    d.lignes.iter().find(|l| l.code.as_deref() == Some(code) || l.designation == code).unwrap().quantite
}

/// Commande « Club de voile » : portes, paumelles et plinthe suivies ; pose et réglages non suivis.
pub(crate) fn commande_de_menuiseries(conn: &mut Connection) -> DocumentDetail {
    exemple::installer(conn).unwrap();
    let t20 = taux(conn, 2000);
    let client = entreprise(conn, "Club de voile du Lac", None);
    let lignes = vec![
        titre("Menuiseries"),
        ligne_article(conn, "POR-ALV-83", 3_000),
        ligne_article(conn, "PAU-140", 6_000),
        SaisieLigne { unite: Some("ml".into()), ..SaisieLigne::libre("Plinthe", 2_500, 120_000, t20) },
        titre("Pose"),
        ligne_article(conn, "MO-POSE", 4_000),
        SaisieLigne { unite: Some("h".into()), ..SaisieLigne::libre("Réglages", 2_000, 550_000, t20) },
    ];
    repo::creer(conn, commande(client, lignes)).unwrap()
}

#[test]
fn devis_vers_commande() {
    let mut conn = ouvrir_en_memoire();
    let t10 = taux(&conn, 1000);
    let client = particulier(&mut conn, "Dupont", Some(t10));
    let annee = &repo::aujourd_hui()[..4];
    let d = repo::creer(&mut conn, devis(client, vec![titre("Cuisine"), SaisieLigne::libre("Caissons", 4_000, 1_000_000, t10)])).unwrap();
    assert_eq!(champ(transferts::transformer(&mut conn, d.id, TypeDocument::CommandeClient).unwrap_err()), "action", "devis non finalisé");
    etat(&mut conn, d.id, Action::Finaliser).unwrap();

    // Devis en attente → commande : le devis est accepté au passage.
    let c = transferts::transformer(&mut conn, d.id, TypeDocument::CommandeClient).unwrap();
    assert_eq!(c.numero.as_deref(), Some(format!("C{annee}-0001").as_str()));
    assert_eq!((c.type_document, c.etat, c.lignes.len()), (TypeDocument::CommandeClient, Etat::EnCours, 2));
    let devis_lu = repo::lire(&conn, d.id).unwrap();
    assert_eq!(c.lignes.iter().map(|l| l.ligne_source_id).collect::<Vec<_>>(), devis_lu.lignes.iter().map(|l| Some(l.id)).collect::<Vec<_>>());
    assert_eq!((devis_lu.etat, devis_lu.date_acceptation.as_deref()), (Etat::Accepte, Some(repo::aujourd_hui().as_str())));
    assert!(!devis_lu.actions.contains(&Action::CreerCommande) && !devis_lu.actions.contains(&Action::Reouvrir));
    assert_eq!(c.liens.iter().map(|l| (l.sens, l.type_document)).collect::<Vec<_>>(), [("source", TypeDocument::Devis)]);
    assert_eq!(c.livraison, Some(EtatLivraison::Aucune), "ligne libre sans unité : une marchandise, à livrer");
    let creation = audit::historique(&conn, "commande_client", c.id).unwrap().remove(0).details.unwrap();
    assert_eq!(creation["depuis"]["numero"], serde_json::json!(devis_lu.numero));
    assert!(audit::historique(&conn, "devis", d.id).unwrap().iter().any(|e| e.details.as_ref().is_some_and(|x| x["action"] == "accepter")));

    // Une seule commande active par devis ; après annulation, le devis est libre.
    let e = transferts::transformer(&mut conn, d.id, TypeDocument::CommandeClient).unwrap_err();
    assert!(message(e).contains("a déjà une commande"));
    etat(&mut conn, c.id, Action::Annuler).unwrap();
    let c2 = transferts::transformer(&mut conn, d.id, TypeDocument::CommandeClient).unwrap();
    assert_eq!(c2.numero.as_deref(), Some(format!("C{annee}-0002").as_str()));
    let e = etat(&mut conn, c.id, Action::Reouvrir).unwrap_err();
    assert!(message(e).contains("autre commande"), "la commande annulée ne revient pas");
    assert_eq!(champ(transferts::transformer(&mut conn, c2.id, TypeDocument::Devis).unwrap_err()), "type");
}

#[test]
fn livraisons_partielles_et_reliquats() {
    let mut conn = ouvrir_en_memoire();
    let c = commande_de_menuiseries(&mut conn);
    let annee = &repo::aujourd_hui()[..4];
    assert_eq!(c.livraison, Some(EtatLivraison::Aucune));
    let suivies: Vec<bool> = ["POR-ALV-83", "PAU-140", "Plinthe", "MO-POSE", "Réglages"].iter().map(|x| suivi_de(&c, x).livrable).collect();
    assert_eq!(suivies, [true, true, true, false, false], "main-d'œuvre et heures ne se livrent pas");
    assert!(c.actions.contains(&Action::CreerLivraison));

    // Bon prérempli : lignes suivies, titre de leur section, pilotes posés.
    let b1 = transferts::transformer(&mut conn, c.id, TypeDocument::BonLivraison).unwrap();
    assert_eq!((b1.numero.as_deref(), b1.etat), (Some(format!("BL{annee}-0001").as_str()), Etat::Brouillon));
    let designations: Vec<&str> = b1.lignes.iter().map(|l| l.designation.as_str()).collect();
    assert_eq!(designations.len(), 4, "{designations:?}");
    assert_eq!(designations[0], "Menuiseries");
    assert_eq!((quantite(&b1, "POR-ALV-83"), quantite(&b1, "Plinthe")), (3_000, 2_500));
    assert!(b1.lignes.iter().skip(1).all(|l| l.ligne_pilote_id.is_some() && l.ligne_pilote_id == l.ligne_source_id));
    let c_lu = repo::lire(&conn, c.id).unwrap();
    assert_eq!(suivi_de(&c_lu, "POR-ALV-83").en_preparation, 3_000);
    assert!(!c_lu.actions.contains(&Action::CreerLivraison), "tout est réservé par le brouillon");

    // Livraison partielle : 2 portes ; trop, ou rien, est refusé.
    let mut s = SaisieDocument::depuis(&b1);
    let porte = s.lignes.iter().position(|l| l.code.as_deref() == Some("POR-ALV-83")).unwrap();
    let paumelle = s.lignes.iter().position(|l| l.code.as_deref() == Some("PAU-140")).unwrap();
    s.lignes[paumelle].quantite = 7_000;
    assert!(message(repo::modifier(&mut conn, b1.id, s.clone()).unwrap_err()).contains("6 au plus"));
    s.lignes[paumelle].quantite = 6_000;
    s.lignes[porte].quantite = 0;
    assert_eq!(champ(repo::modifier(&mut conn, b1.id, s.clone()).unwrap_err()), format!("lignes.{porte}.quantite"));
    s.lignes[porte].quantite = 2_000;
    repo::modifier(&mut conn, b1.id, s).unwrap();
    let b1 = etat(&mut conn, b1.id, Action::Valider).unwrap();
    assert_eq!(b1.etat, Etat::Valide);
    let c_lu = repo::lire(&conn, c.id).unwrap();
    assert_eq!(c_lu.livraison, Some(EtatLivraison::Partielle));
    assert_eq!((suivi_de(&c_lu, "POR-ALV-83").livre, suivi_de(&c_lu, "POR-ALV-83").reste), (2_000, 1_000));
    let reliquats = suivi::elements_a_livrer(&conn).unwrap();
    assert_eq!(reliquats.len(), 1);
    let porte_cde = c.lignes.iter().find(|l| l.code.as_deref() == Some("POR-ALV-83")).unwrap();
    assert_eq!((reliquats[0].reste, reliquats[0].montant_ht_restant), (1_000, porte_cde.total_ht.unwrap() / 3));

    // Un brouillon réserve, sa suppression libère ; les numéros ne sont pas réutilisés.
    let b2 = transferts::transformer(&mut conn, c.id, TypeDocument::BonLivraison).unwrap();
    assert_eq!(b2.lignes.iter().filter(|l| l.ligne_pilote_id.is_some()).count(), 1);
    assert_eq!(suivi::elements_a_livrer(&conn).unwrap()[0].disponible, 0);
    repo::supprimer(&mut conn, b2.id).unwrap();
    assert_eq!(suivi::elements_a_livrer(&conn).unwrap()[0].disponible, 1_000);
    let b3 = transferts::transformer(&mut conn, c.id, TypeDocument::BonLivraison).unwrap();
    assert_eq!(b3.numero.as_deref(), Some(format!("BL{annee}-0003").as_str()));
    etat(&mut conn, b3.id, Action::Valider).unwrap();
    assert_eq!(repo::lire(&conn, c.id).unwrap().livraison, Some(EtatLivraison::Complete));
    assert!(suivi::elements_a_livrer(&conn).unwrap().is_empty());
    assert_eq!(champ(transferts::transformer(&mut conn, c.id, TypeDocument::BonLivraison).unwrap_err()), "action");

    // Dévalider : la commande redevient partielle ; les listes résument l'avancement.
    etat(&mut conn, b3.id, Action::Devalider).unwrap();
    assert_eq!(repo::lire(&conn, c.id).unwrap().livraison, Some(EtatLivraison::Partielle));
    let commandes = repo::lister(&conn, TypeDocument::CommandeClient).unwrap();
    assert_eq!(commandes[0].livraison, Some(EtatLivraison::Partielle));
    assert!(commandes[0].modifiable && !commandes[0].supprimable && commandes[0].dupliquable);
    let bons = repo::lister(&conn, TypeDocument::BonLivraison).unwrap();
    assert!(bons.iter().all(|b| b.origine == c.numero));
    assert!(bons.iter().all(|b| !b.dupliquable));
}

#[test]
fn garde_fous_d_une_commande_livree() {
    let mut conn = ouvrir_en_memoire();
    let c = commande_de_menuiseries(&mut conn);
    let b = transferts::transformer(&mut conn, c.id, TypeDocument::BonLivraison).unwrap();
    etat(&mut conn, b.id, Action::Valider).unwrap();
    let c = repo::lire(&conn, c.id).unwrap();

    // Enregistrer sans rien changer n'écrit rien (le suivi est ignoré).
    let meme = repo::modifier(&mut conn, c.id, SaisieDocument::depuis(&c)).unwrap();
    assert_eq!(meme.modifie_le, c.modifie_le);

    let porte = c.lignes.iter().position(|l| l.code.as_deref() == Some("POR-ALV-83")).unwrap();
    let mut s = SaisieDocument::depuis(&c);
    s.lignes[porte].quantite = 2_000;
    let e = repo::modifier(&mut conn, c.id, s).unwrap_err();
    assert!(message_et_champ(&e).0.contains("3 au moins"));
    assert_eq!(message_et_champ(&e).1, format!("lignes.{porte}.quantite"));
    let mut s = SaisieDocument::depuis(&c);
    s.lignes[porte].article_id = Some(article(&conn, "PAU-140"));
    assert_eq!(champ(repo::modifier(&mut conn, c.id, s).unwrap_err()), format!("lignes.{porte}.code"));
    let mut s = SaisieDocument::depuis(&c);
    s.lignes.remove(porte);
    assert!(message(repo::modifier(&mut conn, c.id, s).unwrap_err()).contains("ne peut pas être supprimée"));
    let mut s = SaisieDocument::depuis(&c);
    s.lignes[porte].quantite = 5_000;
    let plus = repo::modifier(&mut conn, c.id, s).unwrap();
    assert!(plus.actions.contains(&Action::CreerLivraison), "2 portes de plus à livrer");
    let autre = particulier(&mut conn, "Martin", None);
    let e = repo::modifier(&mut conn, c.id, SaisieDocument { client_id: Some(autre), ..SaisieDocument::depuis(&plus) }).unwrap_err();
    assert_eq!(champ(e), "clientId");

    // Annuler : seulement sans livraison ; clôturer : pas avec un brouillon en cours.
    assert_eq!(champ(etat(&mut conn, c.id, Action::Annuler).unwrap_err()), "action");
    let brouillon = transferts::transformer(&mut conn, c.id, TypeDocument::BonLivraison).unwrap();
    assert!(message(etat(&mut conn, c.id, Action::Cloturer).unwrap_err()).contains("en préparation"));
    repo::supprimer(&mut conn, brouillon.id).unwrap();
    let close = etat(&mut conn, c.id, Action::Cloturer).unwrap();
    assert_eq!(
        (close.etat, close.actions.as_slice()),
        (Etat::Cloturee, [Action::Facturer, Action::FacturerSolde, Action::Reouvrir, Action::Dupliquer, Action::EnvoyerEmail].as_slice())
    );
    assert!(suivi::elements_a_livrer(&conn).unwrap().is_empty(), "reliquat abandonné");
    assert!(message(etat(&mut conn, b.id, Action::Devalider).unwrap_err()).contains("clôturée ou annulée"));
    etat(&mut conn, c.id, Action::Reouvrir).unwrap();
    assert_eq!(suivi::elements_a_livrer(&conn).unwrap().len(), 1, "2 portes de nouveau attendues");

    // Client bloqué : ni nouveau bon, ni validation.
    let nouveau_bon = transferts::transformer(&mut conn, c.id, TypeDocument::BonLivraison).unwrap();
    conn.execute("UPDATE clients SET bloque = 1 WHERE id = ?1", [c.client_id]).unwrap();
    assert_eq!(champ(etat(&mut conn, nouveau_bon.id, Action::Valider).unwrap_err()), "clientId");
    repo::supprimer(&mut conn, nouveau_bon.id).unwrap();
    assert_eq!(champ(transferts::transformer(&mut conn, c.id, TypeDocument::BonLivraison).unwrap_err()), "clientId");
    conn.execute("UPDATE clients SET bloque = 0 WHERE id = ?1", [c.client_id]).unwrap();

    // Dupliquer : la commande sans ses liens ; un bon de livraison ne se duplique pas.
    let copie = repo::dupliquer(&mut conn, c.id).unwrap();
    assert!(copie.liens.is_empty() && copie.lignes.iter().all(|l| l.ligne_source_id.is_none()));
    assert_eq!(copie.livraison, Some(EtatLivraison::Aucune));
    assert_eq!(champ(repo::dupliquer(&mut conn, b.id).unwrap_err()), "action");
}

#[test]
fn bon_de_livraison_sans_commande() {
    let mut conn = ouvrir_en_memoire();
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Dupont", None);
    let bon = |lignes| SaisieDocument { type_document: TypeDocument::BonLivraison, date_livraison: Some("2999-01-01".into()), ..devis(client, lignes) };
    let vide = repo::creer(&mut conn, bon(vec![titre("Livraison")])).unwrap();
    assert_eq!(champ(etat(&mut conn, vide.id, Action::Valider).unwrap_err()), "lignes");
    let b = repo::creer(&mut conn, bon(vec![SaisieLigne { unite: Some("u".into()), ..SaisieLigne::libre("Étagère", 2_000, 450_000, t20) }])).unwrap();
    assert!(b.date_livraison.is_none() && b.liens.is_empty() && b.suivi.is_empty() && b.mentions.is_empty());
    let b = etat(&mut conn, b.id, Action::Valider).unwrap();
    assert_eq!((b.etat, b.actions.as_slice()), (Etat::Valide, [Action::Facturer, Action::Devalider, Action::EnvoyerEmail].as_slice()));
    assert!(repo::modifier(&mut conn, b.id, SaisieDocument::depuis(&b)).unwrap_err().to_string().contains("n'est plus modifiable"));
    assert!(repo::nouveau(&conn, TypeDocument::CommandeClient, None, Some(b.id)).is_err(), "pas de copie d'un autre type");
}

// ---------------------------------------------------------------------------
// Étape 4C : factures et avoirs
// ---------------------------------------------------------------------------

pub(crate) fn societe_complete(conn: &Connection) {
    conn.execute(
        "UPDATE societe SET raison_sociale = 'Atelier du Chêne', adresse_ligne1 = '1 rue du Bois', code_postal = '69001',
                ville = 'Lyon', pays = 'France', siret = '73282932000074', tva_intracom = 'FR44732829320'",
        [],
    )
    .unwrap();
}

pub(crate) fn emettre(conn: &mut Connection, id: i64) -> Result<DocumentDetail, AppError> {
    emission::emettre(conn, id, None)
}

pub(crate) fn facture(client: i64, lignes: Vec<SaisieLigne>) -> SaisieDocument {
    SaisieDocument { type_document: TypeDocument::Facture, ..devis(client, lignes) }
}

pub(crate) fn demande(nature: NatureFacture) -> DemandeFacture {
    DemandeFacture { nature, ..Default::default() }
}

#[test]
fn facture_libre_emise_et_inalterable() {
    let mut conn = ouvrir_en_memoire();
    let t20 = taux(&conn, 2000);
    let annee = &repo::aujourd_hui()[..4];
    let client = particulier(&mut conn, "Dupont", None);
    let f = repo::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Étagère", 1_000, 1_000_000, t20)])).unwrap();
    assert_eq!((f.numero.as_deref(), f.etat, f.actions.clone()), (None, Etat::Brouillon, vec![Action::Modifier, Action::Emettre, Action::Supprimer]));
    assert!(f.mentions.iter().any(|m| m.code == "penalites"), "{:?}", f.mentions);
    assert!(f.avertissements.iter().any(|a| a.contains("entreprise incomplète")));

    // Entreprise incomplète : émission refusée, aucun numéro consommé.
    assert_eq!(champ(emettre(&mut conn, f.id).unwrap_err()), "societe");
    societe_complete(&conn);
    assert_eq!(champ(emission::emettre(&mut conn, f.id, Some("2999-01-01".into())).unwrap_err()), "date", "date à venir");
    let f = emettre(&mut conn, f.id).unwrap();
    assert_eq!(f.numero.as_deref(), Some(format!("F{annee}-00001").as_str()));
    assert_eq!((f.etat, f.date_echeance.as_deref()), (Etat::Emis, Some(f.date.as_str())), "à réception");
    assert!(f.mentions_figees && f.lignes[0].compte_vente.as_deref() == Some("707"));
    assert_eq!(f.actions, [Action::Encaisser, Action::CreerAvoir, Action::EnvoyerEmail, Action::EnvoyerPdp]);

    // Inaltérable : ni modification, ni suppression, même en SQL.
    assert!(conn.execute("UPDATE documents_vente SET total_ht = 1 WHERE id = ?1", [f.id]).is_err());
    assert!(repo::modifier(&mut conn, f.id, SaisieDocument::depuis(&f)).is_err());
    assert!(repo::supprimer(&mut conn, f.id).is_err());

    // Chronologie, exercice clôturé, adresse, client bloqué : refusés, sans trou de numérotation.
    let g = repo::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Table", 1_000, 2_000_000, t20)])).unwrap();
    assert_eq!(champ(emission::emettre(&mut conn, g.id, Some("2000-01-01".into())).unwrap_err()), "date");
    conn.execute("UPDATE exercices SET cloture = 1", []).unwrap();
    assert_eq!(champ(emettre(&mut conn, g.id).unwrap_err()), "date", "exercice clôturé");
    conn.execute("UPDATE exercices SET cloture = 0", []).unwrap();
    conn.execute("UPDATE clients SET bloque = 1 WHERE id = ?1", [client]).unwrap();
    assert_eq!(champ(emettre(&mut conn, g.id).unwrap_err()), "clientId");
    conn.execute("UPDATE clients SET bloque = 0 WHERE id = ?1", [client]).unwrap();
    let g = emettre(&mut conn, g.id).unwrap();
    assert_eq!(g.numero.as_deref(), Some(format!("F{annee}-00002").as_str()), "pas de trou après les refus");
    let sans_adresse = clients::creer(&mut conn, SaisieClient { nom: Some("Martin".into()), ..Default::default() }).unwrap().id;
    let h = repo::creer(&mut conn, facture(sans_adresse, vec![SaisieLigne::libre("Banc", 1_000, 500_000, t20)])).unwrap();
    assert_eq!(champ(emettre(&mut conn, h.id).unwrap_err()), "adresseFacturationId");
    // L'adresse ajoutée ensuite à la fiche du client est reprise à l'émission.
    clients::modifier(
        &mut conn,
        sans_adresse,
        SaisieClient { nom: Some("Martin".into()), adresse: adresse("3 rue Neuve", "69002", "Lyon"), ..Default::default() },
    )
    .unwrap();
    let h = emettre(&mut conn, h.id).unwrap();
    assert_eq!(h.numero.as_deref(), Some(format!("F{annee}-00003").as_str()));
    assert_eq!(h.adresse_facturation.as_deref(), Some("3 rue Neuve\n69002 Lyon"));
}

#[test]
fn factures_des_livraisons_et_avoirs() {
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let c = commande_de_menuiseries(&mut conn);
    let annee = &repo::aujourd_hui()[..4];
    let b = transferts::transformer(&mut conn, c.id, TypeDocument::BonLivraison).unwrap();
    etat(&mut conn, b.id, Action::Valider).unwrap();
    let a_facturer = facturation::a_facturer(&conn).unwrap();
    assert_eq!(a_facturer.bons.len(), 1);

    // Facture des bons : brouillon, le bon est réservé (ni refacturé, ni dévalidé).
    let f = transferts::facturer_livraisons(&mut conn, &[b.id]).unwrap();
    assert_eq!((f.contrat_id, f.etat, f.numero.as_deref()), (Some(c.id), Etat::Brouillon, None));
    assert!(f.lignes.iter().filter(|l| l.type_ligne.a_un_montant()).all(|l| l.ligne_pilote_id.is_some() && l.ligne_source_id.is_some()));
    assert!(transferts::facturer_livraisons(&mut conn, &[b.id]).is_err());
    let bon = repo::lire(&conn, b.id).unwrap();
    assert_eq!(bon.actions, [Action::EnvoyerEmail], "ni refacturé, ni dévalidé");
    assert!(facturation::a_facturer(&conn).unwrap().bons.is_empty());
    let f = emettre(&mut conn, f.id).unwrap();
    assert_eq!(f.numero.as_deref(), Some(format!("F{annee}-00001").as_str()));
    assert!(f.mentions.iter().any(|m| m.code == "indemnite"), "client professionnel : 40 €");
    assert_eq!(f.categorie_operation.as_deref(), Some("biens"));

    // Le reste de la commande (pose, réglages) se facture aux quantités ; elle se termine.
    let reste = transferts::facturer(&mut conn, c.id, demande(NatureFacture::Standard)).unwrap();
    let codes: Vec<&str> = reste.lignes.iter().filter(|l| l.type_ligne.a_un_montant()).map(|l| l.designation.as_str()).collect();
    assert_eq!(codes.len(), 2, "{codes:?}");
    assert!(repo::lire(&conn, c.id).unwrap().actions.iter().all(|a| !matches!(a, Action::Facturer | Action::FacturerSolde)));
    repo::supprimer(&mut conn, reste.id).unwrap();

    // Avoir partiel : plafonné ; avoir d'annulation : la facture est annulée, le bon refacturable.
    let partiel = transferts::crediter(&mut conn, f.id, NatureAvoir::Partiel).unwrap();
    let mut s = SaisieDocument::depuis(&partiel);
    let i = s.lignes.iter().position(|l| l.type_ligne.a_un_montant()).unwrap();
    s.lignes[i].quantite *= 2;
    assert!(message(repo::modifier(&mut conn, partiel.id, s.clone()).unwrap_err()).contains("au plus restent à créditer"));
    s.lignes[i].quantite /= 2;
    s.lignes[i].prix_unitaire /= 10;
    let gardee = s.lignes[i].id;
    s.lignes.retain(|l| !l.type_ligne.a_un_montant() || l.id == gardee);
    let partiel = repo::modifier(&mut conn, partiel.id, s).unwrap();
    let partiel = emettre(&mut conn, partiel.id).unwrap();
    assert_eq!(partiel.numero.as_deref(), Some(format!("AV{annee}-0001").as_str()));
    assert!(partiel.mentions.iter().any(|m| m.texte.starts_with("Avoir sur facture n° F")));
    assert!(repo::supprimer(&mut conn, partiel.id).is_err(), "un avoir émis ne se supprime pas");
    assert!(message(transferts::crediter(&mut conn, f.id, NatureAvoir::Annulation).unwrap_err()).contains("avoir partiel"));
    // Un second avoir partiel propose ce qui reste à créditer sur la ligne déjà créditée.
    let ligne = &f.lignes[f.lignes.iter().position(|l| l.id == partiel.lignes.iter().find(|x| x.type_ligne.a_un_montant()).unwrap().ligne_source_id.unwrap()).unwrap()];
    let reste = ligne.total_ht.unwrap() - partiel.lignes.iter().find(|x| x.type_ligne.a_un_montant()).unwrap().total_ht.unwrap();
    let second = transferts::crediter(&mut conn, f.id, NatureAvoir::Partiel).unwrap();
    let proposee = second.lignes.iter().find(|x| x.ligne_source_id == Some(ligne.id)).unwrap();
    assert_eq!((proposee.quantite, proposee.total_ht), (1000, Some(reste)));
    repo::supprimer(&mut conn, second.id).unwrap();
    // Une autre facture, annulée entièrement.
    let g = transferts::facturer(&mut conn, c.id, demande(NatureFacture::Standard)).unwrap();
    let g = emettre(&mut conn, g.id).unwrap();
    let annulation = transferts::crediter(&mut conn, g.id, NatureAvoir::Annulation).unwrap();
    assert_eq!(annulation.totaux.total_ttc, g.totaux.total_ttc);
    emettre(&mut conn, annulation.id).unwrap();
    let g = repo::lire(&conn, g.id).unwrap();
    assert!(g.annulee && g.etat_affiche == "annulee" && g.actions.is_empty());
    assert!(repo::lire(&conn, c.id).unwrap().actions.contains(&Action::Facturer), "la pose est de nouveau à facturer");
}

/// Résidence Les Tilleuls : devis de 1 085,00 € HT (1 302,00 € TTC), retenue de garantie 5 %.
pub(crate) fn devis_tilleuls(conn: &mut Connection) -> DocumentDetail {
    societe_complete(conn);
    let t20 = taux(conn, 2000);
    let client = entreprise(conn, "Résidence Les Tilleuls", None);
    let d = repo::creer(
        conn,
        SaisieDocument {
            retenue_pourcent: 500,
            ..devis(client, vec![SaisieLigne::libre("Agencement", 1_000, 8_000_000, t20), SaisieLigne::libre("Pose", 1_000, 2_850_000, t20)])
        },
    )
    .unwrap();
    etat(conn, d.id, Action::Finaliser).unwrap();
    etat(conn, d.id, Action::Accepter).unwrap()
}

fn totaux(d: &DocumentDetail) -> (i64, i64, i64, i64, i64) {
    (d.totaux.total_ht, d.totaux.total_tva, d.totaux.total_ttc, d.totaux.retenue_garantie, d.totaux.net_a_payer)
}

#[test]
fn acompte_situation_et_solde() {
    let mut conn = ouvrir_en_memoire();
    let d = devis_tilleuls(&mut conn);
    assert_eq!((d.totaux.total_ht, d.totaux.total_ttc), (108_500, 130_200));
    assert!(d.actions.contains(&Action::FacturerAcompte) && d.actions.contains(&Action::CreerCommande));

    // Acompte de 30 % : une ligne par taux, sans retenue, compte 4191.
    let a = transferts::facturer(&mut conn, d.id, DemandeFacture { acompte_pourcent: Some(3000), ..demande(NatureFacture::Acompte) }).unwrap();
    assert_eq!(totaux(&a), (32_550, 6_510, 39_060, 0, 39_060));
    let a = emettre(&mut conn, a.id).unwrap();
    assert_eq!(a.lignes[0].compte_vente.as_deref(), Some("4191"));
    assert!(a.mentions.iter().any(|m| m.texte.starts_with("Facture d'acompte de 30 % sur devis")));
    let d = repo::lire(&conn, d.id).unwrap();
    assert!(!d.actions.contains(&Action::CreerCommande), "devis facturé directement : plus de commande");

    // Situation à 50 % : avancement cumulé, retenue de 5 %, acompte non encore déduit.
    let s1 = transferts::facturer(&mut conn, d.id, DemandeFacture { avancement: Some(5000), ..demande(NatureFacture::Situation) }).unwrap();
    assert_eq!(totaux(&s1), (54_250, 10_850, 65_100, 3_255, 61_845));
    assert_eq!(s1.situation_numero, Some(1));
    assert!(s1.avertissements.iter().any(|x| x.contains("Acomptes à déduire")), "{:?}", s1.avertissements);
    let s1 = emettre(&mut conn, s1.id).unwrap();
    assert!(s1.mentions.iter().any(|m| m.code == "situation" && m.texte.contains("avancement cumulé 50 %")), "{:?}", s1.mentions);
    let d = repo::lire(&conn, d.id).unwrap();
    assert!(d.actions.contains(&Action::FacturerSituation) && !d.actions.contains(&Action::Facturer), "mode avancement");

    // Un avancement qui baisse est refusé.
    let baisse = transferts::facturer(&mut conn, d.id, demande(NatureFacture::Situation)).unwrap();
    let mut s = SaisieDocument::depuis(&baisse);
    s.lignes[0].avancement = Some(4000);
    assert_eq!(champ(repo::modifier(&mut conn, baisse.id, s).unwrap_err()), "lignes.0.avancement");
    repo::supprimer(&mut conn, baisse.id).unwrap();

    // Solde : le reste des travaux et la déduction exacte de l'acompte.
    let solde = transferts::facturer(&mut conn, d.id, demande(NatureFacture::Solde)).unwrap();
    assert_eq!(totaux(&solde), (21_700, 4_340, 26_040, 3_255, 22_785));
    assert_eq!(solde.lignes.iter().filter(|l| l.type_ligne == TypeLigne::Deduction).count(), 1);
    let solde = emettre(&mut conn, solde.id).unwrap();
    assert!(solde.mentions.iter().any(|m| m.code == "acompte_deduit"));
    assert_eq!(a.totaux.total_ttc + s1.totaux.total_ttc + solde.totaux.total_ttc, 130_200, "le client paie exactement le devis");
    let d = repo::lire(&conn, d.id).unwrap();
    assert!(!d.actions.iter().any(|x| matches!(x, Action::FacturerAcompte | Action::FacturerSituation | Action::FacturerSolde)));

    // Annuler la facture de solde : l'acompte redevient à déduire sur le prochain solde.
    let av = transferts::crediter(&mut conn, solde.id, NatureAvoir::Annulation).unwrap();
    assert_eq!(av.totaux.total_ttc, solde.totaux.total_ttc);
    emettre(&mut conn, av.id).unwrap();
    let nouveau = transferts::facturer(&mut conn, d.id, demande(NatureFacture::Solde)).unwrap();
    assert_eq!(totaux(&nouveau), totaux(&solde));
}

#[test]
fn acompte_en_montant_et_echeancier() {
    let mut conn = ouvrir_en_memoire();
    let d = devis_tilleuls(&mut conn);
    let c = transferts::transformer(&mut conn, d.id, TypeDocument::CommandeClient).unwrap();
    assert_eq!(c.retenue_pourcent, 500, "la retenue suit le contrat");
    let jour = repo::aujourd_hui();
    let echeance = |libelle: &str, nature, pourcent, montant| Echeance {
        id: None,
        libelle: libelle.into(),
        nature,
        pourcent,
        montant_ttc: montant,
        date_prevue: jour.clone(),
        condition_paiement_id: None,
        facture_id: None,
        facture_numero: None,
        facture_etat: None,
    };
    let lignes = vec![
        echeance("Acompte à la commande", NatureFacture::Acompte, None, Some(50_000)),
        echeance("Situation 60 %", NatureFacture::Situation, Some(6000), None),
        echeance("Solde", NatureFacture::Solde, None, None),
    ];
    assert!(echeancier::enregistrer(&mut conn, c.id, vec![echeance("Solde", NatureFacture::Solde, None, None), echeance("Solde 2", NatureFacture::Solde, None, None)]).is_err());
    echeancier::enregistrer(&mut conn, c.id, lignes).unwrap();
    let generees = echeancier::generer(&mut conn, c.id).unwrap();
    assert!(generees.iter().all(|e| e.facture_id.is_some() && e.facture_etat == Some(Etat::Brouillon)));
    let factures = repo::lister(&conn, TypeDocument::Facture).unwrap();
    assert_eq!(factures.iter().filter(|f| f.previsionnelle).count(), 3);
    let acompte = repo::lire(&conn, generees[0].facture_id.unwrap()).unwrap();
    assert_eq!(acompte.totaux.total_ttc, 50_000, "montant TTC fixe retrouvé au centime");
    let situation = repo::lire(&conn, generees[1].facture_id.unwrap()).unwrap();
    assert_eq!(situation.totaux.total_ht, 65_100);
    let solde = repo::lire(&conn, generees[2].facture_id.unwrap()).unwrap();
    assert_eq!(solde.totaux.total_ht, 43_400, "le solde suit la situation en brouillon");
    // Supprimer la situation prévue : le solde se recalcule, l'échéance redevient à facturer.
    repo::supprimer(&mut conn, situation.id).unwrap();
    assert_eq!(repo::lire(&conn, solde.id).unwrap().totaux.total_ht, 108_500);
    assert!(echeancier::lire(&conn, c.id).unwrap()[1].facture_id.is_none());
    assert_eq!(echeancier::lister(&conn).unwrap().len(), 3);
}


// ---------------------------------------------------------------------------
// Sous-lignes (étape C4b) : éco-contribution, unités offertes, articles obligatoires.
// ---------------------------------------------------------------------------

mod sous_lignes {
    use super::*;
    use crate::catalogue::regles::{self, ActionPrix, RegleDePrix};
    use crate::ventes::model::LignePreparee;
    use crate::commun::calcul::pourcentage_de;
    use crate::ventes::rattachement::{self, Rattachement};

    /// (désignation, rattachement, position de la ligne de rattachement) de chaque ligne.
    fn structure(d: &DocumentDetail) -> Vec<(String, Option<Rattachement>, Option<usize>)> {
        d.lignes
            .iter()
            .map(|l| (l.designation.clone(), l.rattachement, l.ligne_rattachee_id.map(|id| d.lignes.iter().position(|x| x.id == id).unwrap())))
            .collect()
    }

    /// Quantité de l'éco-contribution rattachée à chaque ligne de code `code`.
    fn ecos_de(d: &DocumentDetail, code: &str) -> Vec<i64> {
        d.lignes
            .iter()
            .filter(|l| l.rattachement == Some(Rattachement::EcoContribution))
            .filter(|l| d.lignes.iter().any(|p| Some(p.id) == l.ligne_rattachee_id && p.code.as_deref() == Some(code)))
            .map(|l| l.quantite)
            .collect()
    }

    fn position(s: &SaisieDocument, code: &str) -> usize {
        s.lignes.iter().position(|l| l.code.as_deref() == Some(code)).unwrap()
    }

    /// Club de voile, règle « 1 boîte offerte par 10 », éco-contribution de 0,10 € sur les vis.
    fn preparer_base(conn: &mut Connection) -> i64 {
        exemple::installer(conn).unwrap();
        societe_complete(conn);
        let client = entreprise(conn, "Club de voile du Lac", None);
        regle_offerte(conn);
        let vis = article(conn, "VIS-INOX-550");
        conn.execute("INSERT INTO articles_eco_contributions (article_id, filiere, montant) VALUES (?1, 'autre', 1000)", [vis]).unwrap();
        client
    }

    /// Lignes préparées de plusieurs articles, mises bout à bout.
    fn groupes(conn: &Connection, client: i64, articles: &[(&str, i64)]) -> Vec<SaisieLigne> {
        let mut lignes = Vec::new();
        for (code, quantite) in articles {
            let n = lignes.len();
            lignes.extend(a_plat(&preparer(conn, client, code, *quantite), n));
        }
        lignes
    }

    /// La ligne préparée puis ses sous-lignes (et celles d'un article obligatoire), à partir de
    /// la position `debut` des lignes du document.
    fn a_plat(p: &LignePreparee, debut: usize) -> Vec<SaisieLigne> {
        let mut lignes = vec![p.ligne.clone()];
        for s in &p.sous_lignes {
            let position = debut + lignes.len();
            lignes.push(SaisieLigne { rattachee_a: Some(debut), ..s.ligne.clone() });
            for ss in &s.sous_lignes {
                lignes.push(SaisieLigne { rattachee_a: Some(position), ..ss.ligne.clone() });
            }
        }
        lignes
    }

    fn preparer(conn: &Connection, client: i64, code: &str, quantite: i64) -> LignePreparee {
        prix::preparer_lignes(
            conn,
            &ContexteLignes { client_id: Some(client), ..Default::default() },
            &[DemandeLigne { article_id: article(conn, code), quantite: Some(quantite), configuration: None }],
        )
        .unwrap()
        .remove(0)
    }

    fn regle_offerte(conn: &mut Connection) {
        regles::enregistrer(
            conn,
            RegleDePrix {
                id: None,
                nom: "1 boîte offerte par 10".into(),
                priorite: 0,
                actif: true,
                condition: Some("article.code = 'VIS-INOX-550'".into()),
                action: ActionPrix::QuantiteOfferte,
                expression: Some("floor(quantite / 10)".into()),
                bareme_id: None,
            },
        )
        .unwrap();
    }

    #[test]
    fn preparation_des_sous_lignes() {
        let mut conn = ouvrir_en_memoire();
        exemple::installer(&mut conn).unwrap();
        let client = entreprise(&mut conn, "Club de voile", None);
        regle_offerte(&mut conn);
        // Une règle « quantité offerte » ne gêne plus la lecture des règles ni les prix.
        assert_eq!(regles::lister(&conn, true).unwrap().len(), 2);

        // Éco-contribution de la tablette : 3 m² × 0,50 €, même TVA, sans remise, au coût de son prix.
        let t = preparer(&conn, client, "TAB-CHE-SM", 3_000);
        assert_eq!(t.sous_lignes.len(), 1);
        let eco = &t.sous_lignes[0].ligne;
        assert_eq!(eco.rattachement, Some(Rattachement::EcoContribution));
        assert_eq!((eco.type_ligne, eco.quantite, eco.prix_unitaire, eco.remise), (TypeLigne::Libre, 3_000, 5_000, 0));
        assert_eq!((eco.code.as_deref(), eco.designation.as_str()), (Some("EA-RANG"), "dont éco-contribution ameublement"));
        assert_eq!((eco.taux_tva_id, eco.cout_unitaire), (t.ligne.taux_tva_id, Some(5_000)));

        // Unités offertes : 1 dès 10 boîtes, à 0 € ; rien à 9.
        let v = preparer(&conn, client, "VIS-INOX-550", 12_000);
        let offert = &v.sous_lignes[0].ligne;
        assert_eq!(offert.rattachement, Some(Rattachement::QuantiteOfferte));
        assert_eq!((offert.quantite, offert.prix_unitaire, offert.designation.as_str()), (1_000, 0, "dont 1 offert"));
        assert_eq!(offert.article_id, v.ligne.article_id);
        assert!(preparer(&conn, client, "VIS-INOX-550", 9_000).sous_lignes.is_empty());

        // Article obligatoire : la lambourde (× 0,4), avec sa propre éco-contribution.
        let lambourde = article(&conn, "LAM-MEL-45");
        conn.execute("INSERT INTO articles_eco_contributions (article_id, filiere, montant) VALUES (?1, 'autre', 200)", [lambourde]).unwrap();
        let m = preparer(&conn, client, "MEL-TER-27", 10_000);
        let oblig = &m.sous_lignes[0];
        assert_eq!((oblig.ligne.rattachement, oblig.ligne.article_id, oblig.ligne.quantite), (Some(Rattachement::Obligatoire), Some(lambourde), 4_000));
        assert!(oblig.ligne.prix_unitaire > 0, "prix proposé de l'article");
        assert_eq!(oblig.sous_lignes.len(), 1);
        assert_eq!((oblig.sous_lignes[0].ligne.rattachement, oblig.sous_lignes[0].ligne.quantite), (Some(Rattachement::EcoContribution), 4_000));

        // Les autres articles liés sont proposés ; un obligatoire archivé n'est pas ajouté.
        let s = preparer(&conn, client, "SER-ENC", 1_000);
        assert_eq!(s.suggestions.iter().map(|a| a.code.as_str()).collect::<Vec<_>>(), ["BEQ-INOX"]);
        assert!(s.sous_lignes.is_empty());
        crate::catalogue::repo::archiver(&mut conn, lambourde).unwrap();
        let m = preparer(&conn, client, "MEL-TER-27", 10_000);
        assert!(m.sous_lignes.is_empty());
        assert!(m.avertissements[0].contains("Lambourde mélèze 45 × 70 mm"), "{:?}", m.avertissements);
    }

    #[test]
    fn devis_avec_sous_lignes() {
        let mut conn = ouvrir_en_memoire();
        exemple::installer(&mut conn).unwrap();
        let client = entreprise(&mut conn, "Club de voile", None);
        regle_offerte(&mut conn);
        let vis = article(&conn, "VIS-INOX-550");
        conn.execute("INSERT INTO articles_eco_contributions (article_id, filiere, montant) VALUES (?1, 'autre', 1_000)", [vis]).unwrap();

        // Vis 12 (+ 1 offerte, éco sur 13), tablette 3 m² (+ éco), lame 10 ml (+ lambourde).
        let mut lignes = a_plat(&preparer(&conn, client, "VIS-INOX-550", 12_000), 0);
        let n = lignes.len();
        lignes.extend(a_plat(&preparer(&conn, client, "TAB-CHE-SM", 3_000), n));
        let n = lignes.len();
        lignes.extend(a_plat(&preparer(&conn, client, "MEL-TER-27", 10_000), n));
        // L'écran envoie une remise sur l'éco-contribution et un prix sur l'offert : le serveur les annule.
        lignes[2].remise = 500;
        lignes[1].prix_unitaire = 99_999;
        let mut saisie = devis(client, lignes);
        saisie.remise_globale = RemiseGlobale::Pourcentage(1_000);
        let d = repo::creer(&mut conn, saisie).unwrap();
        assert_eq!(d.lignes.len(), 7);
        let r: Vec<_> = d.lignes.iter().map(|l| (l.rattachement, l.ligne_rattachee_id.map(|id| d.lignes.iter().position(|x| x.id == id).unwrap()))).collect();
        assert_eq!(
            r,
            [
                (None, None),
                (Some(Rattachement::QuantiteOfferte), Some(0)),
                (Some(Rattachement::EcoContribution), Some(0)),
                (None, None),
                (Some(Rattachement::EcoContribution), Some(3)),
                (None, None),
                (Some(Rattachement::Obligatoire), Some(5)),
            ]
        );
        assert_eq!((d.lignes[1].prix_unitaire, d.lignes[2].quantite, d.lignes[2].remise), (0, 13_000, 0), "offert à 0 €, éco sur 13, sans remise");
        // « dont éco-contribution » : 13 × 0,10 + 3 × 0,50 = 2,80 € HT, à 20 % : 3,36 € TTC.
        assert_eq!((d.totaux.eco_contribution_ht, d.totaux.eco_contribution_ttc), (280, 336));
        // La remise de 10 % ne porte pas sur l'éco-contribution.
        assert_eq!(d.totaux.remise_ht, calcul_remise(&d.totaux, 1_000));

        // Réenregistrer sans changement garde tout ; un rattachement ne change pas.
        let meme = repo::modifier(&mut conn, d.id, SaisieDocument::depuis(&d)).unwrap();
        assert_eq!(meme.lignes.iter().map(|l| (l.id, l.ligne_rattachee_id)).collect::<Vec<_>>(), d.lignes.iter().map(|l| (l.id, l.ligne_rattachee_id)).collect::<Vec<_>>());
        let mut s = SaisieDocument::depuis(&d);
        s.lignes.swap(2, 1);
        s.lignes[1].rattachee_a = Some(0);
        s.lignes[2].rattachee_a = Some(0);
        s.lignes[2].quantite = 2_000;
        assert!(repo::modifier(&mut conn, d.id, s).is_ok(), "ordre des sous-lignes libre dans le groupe");
        let mut s = SaisieDocument::depuis(&repo::lire(&conn, d.id).unwrap());
        s.lignes[4].rattachee_a = Some(0);
        let e = repo::modifier(&mut conn, d.id, s).unwrap_err();
        assert_eq!(champ(e), "lignes.3", "une sous-ligne séparée de sa ligne");

        // Retirer une ligne et ses sous-lignes : tout le groupe part.
        let mut s = SaisieDocument::depuis(&repo::lire(&conn, d.id).unwrap());
        s.lignes = crate::ventes::rattachement::retenir(s.lignes, |l| l.code.as_deref() != Some("TAB-CHE-SM"));
        let sans = repo::modifier(&mut conn, d.id, s).unwrap();
        assert_eq!(sans.lignes.len(), 5);
        assert_eq!(sans.totaux.eco_contribution_ht, 140, "vis : 12 payées + 2 offertes, × 0,10 €");

        // Devis → commande : les groupes suivent ; pas encore de bon de livraison ni de facture.
        etat(&mut conn, d.id, Action::Finaliser).unwrap();
        let c = transferts::transformer(&mut conn, d.id, TypeDocument::CommandeClient).unwrap();
        assert_eq!(c.lignes.len(), 5);
        let parent = |i: usize| c.lignes[i].ligne_rattachee_id.map(|id| c.lignes.iter().position(|x| x.id == id).unwrap());
        assert_eq!((parent(1), parent(2), parent(4)), (Some(0), Some(0), Some(3)));
        assert_eq!(c.totaux.eco_contribution_ht, 140);
        // Étape C4b-2 : bon de livraison et facture (saisie directe comprise) reprennent les groupes.
        let b = transferts::transformer(&mut conn, c.id, TypeDocument::BonLivraison).unwrap();
        assert_eq!(structure(&b), structure(&c));
        let mut f = devis(client, a_plat(&preparer(&conn, client, "TAB-CHE-SM", 1_000), 0));
        f.type_document = TypeDocument::Facture;
        let f = repo::creer(&mut conn, f).unwrap();
        assert_eq!((f.lignes.len(), f.totaux.eco_contribution_ht), (2, 50));
    }

    #[test]
    fn livraisons_facture_et_avoirs_des_sous_lignes() {
        let mut conn = ouvrir_en_memoire();
        let client = preparer_base(&mut conn);
        // Vis 12 (+ 1 offerte, éco sur 13), tablette 3 m² (+ éco), lame 10 ml (+ lambourde × 0,4).
        let lignes = groupes(&conn, client, &[("VIS-INOX-550", 12_000), ("TAB-CHE-SM", 3_000), ("MEL-TER-27", 10_000)]);
        let c = repo::creer(&mut conn, commande(client, lignes)).unwrap();
        assert_eq!(c.lignes.len(), 7);
        let vis = c.lignes[0].designation.lines().next().unwrap().to_string();

        // Premier bon : les groupes passent ; on garde l'unité offerte pour plus tard, 2 m², 3 lambourdes.
        let b1 = transferts::transformer(&mut conn, c.id, TypeDocument::BonLivraison).unwrap();
        assert_eq!(structure(&b1), structure(&c), "les groupes passent sur le bon");
        let mut s = SaisieDocument::depuis(&b1);
        s.lignes = rattachement::retenir(s.lignes, |l| l.rattachement != Some(Rattachement::QuantiteOfferte));
        let t = position(&s, "TAB-CHE-SM");
        s.lignes[t].quantite = 2_000;
        let l = position(&s, "LAM-MEL-45");
        s.lignes[l].quantite = 3_000;
        let b1 = repo::modifier(&mut conn, b1.id, s).unwrap();
        assert_eq!((ecos_de(&b1, "VIS-INOX-550"), ecos_de(&b1, "TAB-CHE-SM")), (vec![12_000], vec![2_000]), "l'éco suit le livré");
        etat(&mut conn, b1.id, Action::Valider).unwrap();
        assert_eq!(repo::lire(&conn, c.id).unwrap().livraison, Some(EtatLivraison::Partielle));
        let reliquats = suivi::elements_a_livrer(&conn).unwrap();
        assert_eq!(reliquats.len(), 3, "offerte, tablette, lambourde ; jamais l'éco");
        assert!(reliquats.iter().all(|r| !r.designation.contains("éco-contribution")));

        // Second bon : l'unité offerte part seule (détachée, avec son éco), la lambourde aussi.
        let b2 = transferts::transformer(&mut conn, c.id, TypeDocument::BonLivraison).unwrap();
        assert_eq!(
            structure(&b2),
            vec![
                (format!("{vis} - 1 offert"), None, None),
                (b1.lignes[1].designation.clone(), Some(Rattachement::EcoContribution), Some(0)),
                (b1.lignes[2].designation.clone(), None, None),
                (b1.lignes[3].designation.clone(), Some(Rattachement::EcoContribution), Some(2)),
                (b1.lignes[5].designation.clone(), None, None),
            ]
        );
        assert_eq!((b2.lignes[0].prix_unitaire, b2.lignes[1].quantite), (0, 1_000));
        let mut s = SaisieDocument::depuis(&b2);
        s.lignes[0].quantite = 2_000;
        assert!(message(repo::modifier(&mut conn, b2.id, s).unwrap_err()).contains("1 au plus"));
        etat(&mut conn, b2.id, Action::Valider).unwrap();
        assert_eq!(repo::lire(&conn, c.id).unwrap().livraison, Some(EtatLivraison::Complete));

        // Facture des deux bons : les groupes et toutes les éco-contributions (13 × 0,10 + 3 × 0,50).
        let f = transferts::facturer_livraisons(&mut conn, &[b1.id, b2.id]).unwrap();
        let ecos: Vec<i64> = f.lignes.iter().filter(|l| l.rattachement == Some(Rattachement::EcoContribution)).map(|l| l.quantite).collect();
        assert_eq!(ecos, [12_000, 2_000, 1_000, 1_000]);
        assert_eq!(f.totaux.eco_contribution_ht, 280);
        let f = emettre(&mut conn, f.id).unwrap();
        assert_eq!(f.categorie_operation.as_deref(), Some("biens"), "l'éco-contribution ne fait pas une prestation");
        for l in f.lignes.iter().filter(|l| l.rattachement == Some(Rattachement::EcoContribution)) {
            let parent = f.lignes.iter().find(|p| Some(p.id) == l.ligne_rattachee_id).unwrap();
            assert!(parent.compte_vente.is_some());
            assert_eq!(l.compte_vente, parent.compte_vente, "compte de sa ligne");
        }
        assert!(!repo::lire(&conn, c.id).unwrap().actions.contains(&Action::Facturer), "tout est facturé");

        // Avoir partiel : geste sur les vis (éco retirée), retour d'1 m², l'unité offerte rendue.
        let p = transferts::crediter(&mut conn, f.id, NatureAvoir::Partiel).unwrap();
        assert_eq!(structure(&p), structure(&f), "les groupes passent sur l'avoir");
        let mut s = SaisieDocument::depuis(&p);
        let ids: Vec<Option<i64>> = s.lignes.iter().map(|l| l.id).collect();
        let garder = [ids[0], ids[2], ids[3], ids[6], ids[7]];
        s.lignes = rattachement::retenir(s.lignes, |l| garder.contains(&l.id));
        s.lignes[0].prix_unitaire /= 10;
        s.lignes[1].quantite = 1_000;
        s.lignes[3].quantite = 2_000;
        assert!(message(repo::modifier(&mut conn, p.id, s.clone()).unwrap_err()).contains("1 au plus restent à créditer"));
        s.lignes[3].quantite = 1_000;
        let p = repo::modifier(&mut conn, p.id, s).unwrap();
        assert_eq!(ecos_de(&p, "TAB-CHE-SM"), [1_000], "l'éco suit le retour");
        assert_eq!(p.totaux.eco_contribution_ht, 60, "1 m² × 0,50 + 1 offerte × 0,10");
        emettre(&mut conn, p.id).unwrap();
        // Second avoir : les vis, en partie créditées, comptent en équivalent d'unités (12 × 0,9).
        let q = transferts::crediter(&mut conn, f.id, NatureAvoir::Partiel).unwrap();
        let eco_vis = ecos_de(&q, "VIS-INOX-550")[0];
        assert!((10_790..=10_810).contains(&eco_vis), "{eco_vis}");
        assert!(!q.lignes.iter().any(|l| l.designation.ends_with("offert")), "l'unité offerte est déjà rendue");
    }

    #[test]
    fn factures_aux_quantites_des_sous_lignes() {
        let mut conn = ouvrir_en_memoire();
        let client = preparer_base(&mut conn);
        let lignes = groupes(&conn, client, &[("VIS-INOX-550", 12_000), ("TAB-CHE-SM", 3_000)]);
        let c = repo::creer(&mut conn, SaisieDocument { remise_globale: RemiseGlobale::Montant(1_000), ..commande(client, lignes) }).unwrap();
        let a = transferts::facturer(&mut conn, c.id, DemandeFacture { nature: NatureFacture::Acompte, acompte_pourcent: Some(3000), ..Default::default() }).unwrap();
        emettre(&mut conn, a.id).unwrap();

        // Sans l'unité offerte : la facture termine (les lignes à 0 € ne retiennent rien), déduit
        // l'acompte et porte toute la remise en montant.
        let f = transferts::facturer(&mut conn, c.id, demande(NatureFacture::Standard)).unwrap();
        let mut s = SaisieDocument::depuis(&f);
        s.lignes = rattachement::retenir(s.lignes, |l| l.rattachement != Some(Rattachement::QuantiteOfferte));
        let f = repo::modifier(&mut conn, f.id, s).unwrap();
        assert!(f.lignes.iter().any(|l| l.type_ligne == TypeLigne::Deduction), "acompte déduit");
        assert_eq!((f.totaux.remise_ht, ecos_de(&f, "VIS-INOX-550")), (1_000, vec![12_000]));
        // Une déduction glissée avant un groupe : les rattachements restent justes.
        let mut s = SaisieDocument::depuis(&f);
        let d = s.lignes.iter().position(|l| l.type_ligne == TypeLigne::Deduction).unwrap();
        let deduction = s.lignes.remove(d);
        for l in &mut s.lignes {
            l.rattachee_a = l.rattachee_a.map(|p| if p >= d { p - 1 } else { p }).map(|p| p + 1);
        }
        s.lignes.insert(0, deduction);
        let f2 = repo::modifier(&mut conn, f.id, s).unwrap();
        assert_eq!((ecos_de(&f2, "VIS-INOX-550"), ecos_de(&f2, "TAB-CHE-SM")), (vec![12_000], vec![3_000]));
        let f = emettre(&mut conn, f2.id).unwrap();
        assert!(f.totaux.total_ttc > 0);

        // Reste l'unité offerte : détachée, avec son éco ; ni déduction, ni remise, total positif.
        let g = transferts::facturer(&mut conn, c.id, demande(NatureFacture::Standard)).unwrap();
        assert_eq!(g.lignes.len(), 2);
        assert_eq!((g.lignes[0].rattachement, g.lignes[0].prix_unitaire, g.lignes[1].quantite), (None, 0, 1_000));
        assert!(g.lignes[0].designation.ends_with("- 1 offert"));
        assert_eq!((g.totaux.remise_ht, g.totaux.total_ht), (0, 10));
        emettre(&mut conn, g.id).unwrap();
        assert!(!repo::lire(&conn, c.id).unwrap().actions.contains(&Action::Facturer));

        // Commande clôturée après une livraison partielle : l'éco suit le livré.
        let lignes = groupes(&conn, client, &[("TAB-CHE-SM", 3_000)]);
        let c2 = repo::creer(&mut conn, commande(client, lignes)).unwrap();
        let b = transferts::transformer(&mut conn, c2.id, TypeDocument::BonLivraison).unwrap();
        let mut s = SaisieDocument::depuis(&b);
        s.lignes[0].quantite = 2_000;
        let b = repo::modifier(&mut conn, b.id, s).unwrap();
        etat(&mut conn, b.id, Action::Valider).unwrap();
        etat(&mut conn, c2.id, Action::Cloturer).unwrap();
        let h = transferts::facturer(&mut conn, c2.id, demande(NatureFacture::Standard)).unwrap();
        assert_eq!(h.lignes.iter().map(|l| l.quantite).collect::<Vec<_>>(), [2_000, 2_000]);
        assert!(!repo::lire(&conn, c2.id).unwrap().actions.contains(&Action::Facturer), "l'éco ne reste pas à facturer seule");
    }

    #[test]
    fn situations_echeancier_et_avoirs_des_sous_lignes() {
        let mut conn = ouvrir_en_memoire();
        let client = preparer_base(&mut conn);
        let lignes = groupes(&conn, client, &[("TAB-CHE-SM", 3_000), ("VIS-INOX-550", 12_000)]);
        let d = repo::creer(&mut conn, SaisieDocument { remise_globale: RemiseGlobale::Pourcentage(1_000), ..devis(client, lignes) }).unwrap();
        etat(&mut conn, d.id, Action::Finaliser).unwrap();
        let d = etat(&mut conn, d.id, Action::Accepter).unwrap();

        // Situation à 50 % : sans les unités offertes ; l'éco à l'avancement de sa ligne, hors remise.
        let s1 = transferts::facturer(&mut conn, d.id, DemandeFacture { nature: NatureFacture::Situation, avancement: Some(5000), ..Default::default() }).unwrap();
        assert!(s1.lignes.iter().all(|l| l.rattachement != Some(Rattachement::QuantiteOfferte)));
        assert_eq!(ecos_de(&s1, "VIS-INOX-550"), [13_000], "éco du marché : payées + offertes");
        for l in s1.lignes.iter().filter(|l| l.rattachement == Some(Rattachement::EcoContribution)) {
            assert_eq!(l.avancement, Some(5000));
        }
        assert_eq!(s1.totaux.remise_ht, pourcentage_de(s1.totaux.total_brut_ht - s1.totaux.eco_contribution_ht, 1_000));
        let s1 = emettre(&mut conn, s1.id).unwrap();
        // Avoir d'annulation : copie exacte (l'éco garde la quantité du marché).
        let annulation = transferts::crediter(&mut conn, s1.id, NatureAvoir::Annulation).unwrap();
        assert_eq!(structure(&annulation), structure(&s1));
        assert_eq!((annulation.totaux.total_ttc, ecos_de(&annulation, "VIS-INOX-550")), (s1.totaux.total_ttc, vec![13_000]));
        repo::supprimer(&mut conn, annulation.id).unwrap();

        let solde = transferts::facturer(&mut conn, d.id, demande(NatureFacture::Solde)).unwrap();
        assert!(solde.lignes.iter().filter(|l| l.ligne_pilote_id.is_some()).all(|l| l.avancement == Some(10_000)));
        let solde = emettre(&mut conn, solde.id).unwrap();
        assert_eq!(s1.totaux.total_brut_ht + solde.totaux.total_brut_ht, d.totaux.total_brut_ht, "tout le marché");
        assert_eq!(s1.totaux.eco_contribution_ht + solde.totaux.eco_contribution_ht, d.totaux.eco_contribution_ht);

        // Avoir partiel d'une situation : l'éco au prorata du montant crédité.
        let p = transferts::crediter(&mut conn, solde.id, NatureAvoir::Partiel).unwrap();
        let mut s = SaisieDocument::depuis(&p);
        let t = position(&s, "TAB-CHE-SM");
        let tab = s.lignes[t].id;
        s.lignes = rattachement::retenir(s.lignes, |l| l.id == tab || l.rattachee_a == Some(t) && l.rattachement == Some(Rattachement::EcoContribution));
        s.lignes[0].prix_unitaire /= 2;
        let p = repo::modifier(&mut conn, p.id, s).unwrap();
        let source = |id: Option<i64>| solde.lignes.iter().find(|l| Some(l.id) == id).unwrap();
        let (tab_f, eco_f) = (source(p.lignes[0].ligne_source_id), source(p.lignes[1].ligne_source_id));
        let attendu = crate::commun::calcul::diviser_arrondi(eco_f.total_ht.unwrap() as i128 * p.lignes[0].total_ht.unwrap() as i128, tab_f.total_ht.unwrap() as i128) as i64;
        assert_eq!(p.lignes[1].total_ht, Some(attendu));

        // Échéancier d'une commande à sous-lignes : acompte, situation, solde générés.
        let lignes = groupes(&conn, client, &[("TAB-CHE-SM", 2_000)]);
        let c = repo::creer(&mut conn, commande(client, lignes)).unwrap();
        let jour = repo::aujourd_hui();
        let echeance = |libelle: &str, nature, pourcent| Echeance {
            id: None,
            libelle: libelle.into(),
            nature,
            pourcent,
            montant_ttc: None,
            date_prevue: jour.clone(),
            condition_paiement_id: None,
            facture_id: None,
            facture_numero: None,
            facture_etat: None,
        };
        echeancier::enregistrer(
            &mut conn,
            c.id,
            vec![echeance("Acompte", NatureFacture::Acompte, Some(3000)), echeance("Situation", NatureFacture::Situation, Some(6000)), echeance("Solde", NatureFacture::Solde, None)],
        )
        .unwrap();
        let generees = echeancier::generer(&mut conn, c.id).unwrap();
        assert!(generees.iter().all(|e| e.facture_id.is_some()));
        let solde = repo::lire(&conn, generees[2].facture_id.unwrap()).unwrap();
        assert_eq!(ecos_de(&solde, "TAB-CHE-SM"), [2_000]);
        assert!(solde.lignes.iter().filter(|l| l.ligne_pilote_id.is_some()).all(|l| l.avancement == Some(10_000)));
    }

    /// Remise globale en % sur le HT remisable (hors éco-contribution).
    fn calcul_remise(t: &super::super::model::Totaux, pourcentage: i64) -> i64 {
        crate::commun::calcul::pourcentage_de(t.total_brut_ht - t.eco_contribution_ht, pourcentage)
    }

    #[test]
    fn structure_refusee_et_suppression_protegee() {
        let mut conn = ouvrir_en_memoire();
        exemple::installer(&mut conn).unwrap();
        let client = entreprise(&mut conn, "Club de voile", None);
        // Une éco-contribution avant sa ligne, ou une sous-ligne d'un autre article : refusées.
        let mut lignes = a_plat(&preparer(&conn, client, "TAB-CHE-SM", 2_000), 0);
        lignes.swap(0, 1);
        lignes[0].rattachee_a = Some(1);
        lignes[1].rattachee_a = None;
        assert_eq!(champ(repo::creer(&mut conn, devis(client, lignes)).unwrap_err()), "lignes.0");
        let mut lignes = a_plat(&preparer(&conn, client, "TAB-CHE-SM", 2_000), 0);
        lignes[1].type_ligne = TypeLigne::Article;
        lignes[1].article_id = Some(article(&conn, "PAU-140"));
        assert_eq!(champ(repo::creer(&mut conn, devis(client, lignes)).unwrap_err()), "lignes.1");

        // Une sous-ligne reprise sur un autre document protège son groupe : tout est contrôlé
        // avant de supprimer, avec un message qui nomme la ligne (l'éco-contribution et son article).
        let lignes = a_plat(&preparer(&conn, client, "TAB-CHE-SM", 2_000), 0);
        let d = repo::creer(&mut conn, devis(client, lignes)).unwrap();
        let autre = repo::creer(&mut conn, devis(client, vec![SaisieLigne::libre("Pose", 1_000, 100_000, d.lignes[0].taux_tva_id.unwrap())])).unwrap();
        conn.execute("UPDATE documents_vente_lignes SET ligne_source_id = ?1 WHERE id = ?2", [d.lignes[1].id, autre.lignes[0].id]).unwrap();
        let mut s = SaisieDocument::depuis(&d);
        s.lignes.clear();
        s.lignes.push(SaisieLigne::libre("Pose", 1_000, 100_000, d.lignes[0].taux_tva_id.unwrap()));
        let m = message(repo::modifier(&mut conn, d.id, s).unwrap_err());
        assert!(m.contains("dont éco-contribution ameublement (Tablette chêne massif sur mesure)") && m.contains("reprise"), "{m}");
        assert_eq!(repo::lire(&conn, d.id).unwrap().lignes.len(), 2, "rien n'est supprimé");
    }
}

#[test]
fn langue_du_document_copiee_du_client_puis_du_document() {
    use crate::i18n::Langue;
    let mut conn = ouvrir_en_memoire();
    societe_complete(&conn);
    let t20 = taux(&conn, 2000);
    let client = particulier(&mut conn, "Smith", None);
    let fiche = clients::lire(&conn, client).unwrap();
    assert_eq!(fiche.langue, Langue::Fr, "français par défaut");
    let mut saisie = SaisieClient {
        type_client: fiche.type_client,
        nom: fiche.nom.clone(),
        prenom: fiche.prenom.clone(),
        adresse: fiche.adresse.clone(),
        langue: Langue::EnGb,
        ..Default::default()
    };
    assert_eq!(clients::modifier(&mut conn, client, saisie.clone()).unwrap().langue, Langue::EnGb);

    // Un nouveau document prend la langue du client.
    assert_eq!(repo::infos_client(&conn, client).unwrap().langue, Langue::EnGb);
    let s = repo::nouveau(&conn, TypeDocument::Devis, Some(client), None).unwrap();
    assert_eq!(s.langue, Langue::EnGb);
    let d = repo::creer(&mut conn, SaisieDocument { lignes: vec![SaisieLigne::libre("Bookcase", 1_000, 1_000_000, t20)], ..s }).unwrap();
    assert_eq!(d.langue, Langue::EnGb);

    // Modifiable en brouillon, comme le reste de l'en-tête ; jamais la pseudo-langue.
    let d = repo::modifier(&mut conn, d.id, SaisieDocument { langue: Langue::EsEs, ..SaisieDocument::depuis(&d) }).unwrap();
    assert_eq!(d.langue, Langue::EsEs);
    let refus = repo::modifier(&mut conn, d.id, SaisieDocument { langue: Langue::Pseudo, ..SaisieDocument::depuis(&d) });
    assert_eq!(champ(refus.unwrap_err()), "langue");

    // Changer la langue du client ne touche pas les documents existants.
    saisie.langue = Langue::Fr;
    clients::modifier(&mut conn, client, saisie).unwrap();
    assert_eq!(repo::lire(&conn, d.id).unwrap().langue, Langue::EsEs);

    // Duplication, transformation, facture, avoir : la langue du document d'origine.
    assert_eq!(repo::dupliquer(&mut conn, d.id).unwrap().langue, Langue::EsEs, "duplication");
    etat(&mut conn, d.id, Action::Finaliser).unwrap();
    let c = transferts::transformer(&mut conn, d.id, TypeDocument::CommandeClient).unwrap();
    assert_eq!(c.langue, Langue::EsEs, "commande");
    let f = transferts::facturer(&mut conn, c.id, demande(NatureFacture::Standard)).unwrap();
    assert_eq!(f.langue, Langue::EsEs, "facture");
    let f = emettre(&mut conn, f.id).unwrap();
    assert_eq!(f.langue, Langue::EsEs, "l'émission garde la langue");
    assert!(conn.execute("UPDATE documents_vente SET langue = 'fr' WHERE id = ?1", [f.id]).is_err(), "figée à l'émission");
    let av = transferts::crediter(&mut conn, f.id, NatureAvoir::Annulation).unwrap();
    assert_eq!(av.langue, Langue::EsEs, "avoir");
}

#[test]
fn langue_d_un_acompte_et_d_une_situation() {
    use crate::i18n::Langue;
    let mut conn = ouvrir_en_memoire();
    let d = devis_tilleuls(&mut conn);
    // Devis en anglais pour un client passé depuis à l'espagnol : les factures suivent le devis.
    conn.execute("UPDATE documents_vente SET langue = 'en-GB' WHERE id = ?1", [d.id]).unwrap();
    conn.execute("UPDATE clients SET langue = 'es-ES' WHERE id = ?1", [d.client_id]).unwrap();
    let a = transferts::facturer(&mut conn, d.id, DemandeFacture { acompte_pourcent: Some(3000), ..demande(NatureFacture::Acompte) }).unwrap();
    assert_eq!(a.langue, Langue::EnGb, "acompte");
    emettre(&mut conn, a.id).unwrap();
    let s = transferts::facturer(&mut conn, d.id, DemandeFacture { avancement: Some(5000), ..demande(NatureFacture::Situation) }).unwrap();
    assert_eq!(s.langue, Langue::EnGb, "situation");
    emettre(&mut conn, s.id).unwrap();
    let solde = transferts::facturer(&mut conn, d.id, demande(NatureFacture::Solde)).unwrap();
    assert_eq!(solde.langue, Langue::EnGb, "solde");
}
