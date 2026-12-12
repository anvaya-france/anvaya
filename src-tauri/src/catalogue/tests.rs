//! Tests du catalogue : articles, ouvrages, prix, remises et catalogue d'exemple.

use rusqlite::Connection;
use serde_json::json;

use super::exemple;
use super::familles::{self, FamilleArticle};
use super::model::{
    SaisieArticle, SaisieAssociation, SaisieBareme, SaisieComposant, SaisieEcoArticle, SaisieFournisseurArticle, SaisiePalier,
    SaisiePrixParticulier, SaisieProprieteArticle, SaisieReference,
};
use super::tarification::TypeBareme;
use super::prix::{self, ContextePrix, OriginePrix};
use super::remises::RemiseClient;
use super::repo;
use super::{ModePrix, Nature};
use crate::clients;
use crate::commun::audit;
use crate::db::ouvrir_en_memoire;
use crate::error::AppError;
use crate::parametres::{comptes, tarifs, tva};

fn id(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn unite(conn: &Connection, code: &str) -> i64 {
    conn.query_row("SELECT id FROM unites WHERE code = ?1", [code], |r| r.get(0)).unwrap()
}

fn taux_20(conn: &Connection) -> i64 {
    id(conn, "SELECT id FROM taux_tva WHERE taux = 2000")
}

/// Identifiants de référence (unité « u », TVA 20 %), lus une fois par test.
struct Ref {
    u: i64,
    tva: i64,
}

fn refs(conn: &Connection) -> Ref {
    Ref { u: unite(conn, "u"), tva: taux_20(conn) }
}

/// Article simple au prix fixe : 1/10 000 € (10 € → 100 000).
fn article(k: &Ref, designation: &str, achat: i64, vente: i64) -> SaisieArticle {
    SaisieArticle {
        designation: Some(designation.into()),
        unite_id: Some(k.u),
        taux_tva_id: Some(k.tva),
        prix_achat: Some(achat),
        prix_vente: Some(vente),
        ..Default::default()
    }
}

fn ouvrage(k: &Ref, designation: &str, composants: &[(i64, i64)]) -> SaisieArticle {
    SaisieArticle {
        nature: Nature::Ouvrage,
        mode_prix: Some(ModePrix::Composants),
        prix_vente: None,
        prix_achat: None,
        composants: composants
            .iter()
            .map(|&(article_id, quantite)| SaisieComposant { article_id: Some(article_id), quantite: Some(quantite), perte: 0 })
            .collect(),
        ..article(k, designation, 0, 0)
    }
}

fn champ<T: std::fmt::Debug>(r: crate::error::Resultat<T>) -> String {
    match r {
        Err(AppError::Validation { champ, .. } | AppError::Doublon { champ, .. }) => champ,
        autre => panic!("erreur attendue, obtenu {autre:?}"),
    }
}

/// Saisie équivalente à une fiche (ce que renvoie le formulaire sans modification).
fn saisie_de(conn: &Connection, id: i64) -> SaisieArticle {
    let d = repo::lire(conn, id).unwrap();
    SaisieArticle {
        modele_configuration_id: d.modele_configuration_id,
        code: Some(d.code),
        designation: Some(d.designation),
        description: d.description,
        nature: d.nature,
        famille_id: d.famille_id,
        unite_id: Some(d.unite_id),
        taux_tva_id: d.taux_tva_id,
        prix_achat: d.prix_achat,
        mode_prix: d.mode_prix,
        coefficient: d.coefficient,
        prix_vente: d.prix_vente,
        compte_vente: d.compte_vente,
        compte_achat: d.compte_achat,
        code_barre: d.code_barre,
        longueur: d.longueur,
        largeur: d.largeur,
        epaisseur: d.epaisseur,
        perte_defaut: Some(d.perte_defaut),
        notes: d.notes,
        composants: d
            .composants
            .iter()
            .map(|c| SaisieComposant { article_id: Some(c.article_id), quantite: Some(c.quantite), perte: c.perte })
            .collect(),
        fournisseurs: d
            .fournisseurs
            .iter()
            .map(|f| SaisieFournisseurArticle {
                fournisseur_id: Some(f.fournisseur_id),
                reference: f.reference.clone(),
                prix_achat: Some(f.prix_achat),
                remise: f.remise,
                conditionnement: f.conditionnement,
                delai_jours: f.delai_jours,
                date_prix: f.date_prix.clone(),
                principal: f.principal,
            })
            .collect(),
        prix_particuliers: d
            .prix_particuliers
            .iter()
            .map(|p| SaisiePrixParticulier {
                tarif_id: p.tarif_id,
                quantite_min: p.quantite_min,
                prix: p.prix,
                remise: p.remise,
                debut: p.debut.clone(),
                fin: p.fin.clone(),
                libelle: p.libelle.clone(),
            })
            .collect(),
        baremes: d
            .baremes
            .iter()
            .map(|b| SaisieBareme {
                id: Some(b.id),
                nom: Some(b.nom.clone()),
                sorte: b.sorte,
                type_bareme: b.type_bareme,
                prix: b.prix,
                remise: b.remise,
                prix_pour: Some(b.prix_pour),
                prix_min: b.prix_min,
                debut: b.debut.clone(),
                fin: b.fin.clone(),
                priorite: b.priorite,
                paliers: b.paliers.clone(),
                lignes: b.lignes.clone(),
            })
            .collect(),
        proprietes: d
            .proprietes
            .iter()
            .map(|p| SaisieProprieteArticle { propriete_id: Some(p.propriete_id), valeur: p.valeur.clone(), valeur_id: p.valeur_id })
            .collect(),
        references: d
            .references
            .iter()
            .map(|r| SaisieReference { type_reference: r.type_reference, reference: Some(r.reference.clone()) })
            .collect(),
        associations: d
            .associations
            .iter()
            .map(|s| SaisieAssociation { article_id: Some(s.article_id), type_association: s.type_association, quantite: Some(s.quantite) })
            .collect(),
        eco_contributions: d
            .eco_contributions
            .iter()
            .map(|e| SaisieEcoArticle {
                filiere: Some(e.filiere.clone()),
                eco_contribution_id: e.eco_contribution_id,
                montant: e.montant,
                expression_montant: e.expression_montant.clone(),
            })
            .collect(),
    }
}

#[test]
fn catalogue_d_exemple() {
    let mut conn = ouvrir_en_memoire();
    let k = refs(&conn);
    let bilan = exemple::installer(&mut conn).unwrap();
    assert_eq!((bilan.familles, bilan.articles), (13, 35));
    let liste = repo::lister(&conn, false).unwrap();
    assert_eq!(liste.len(), 35);
    assert_eq!(liste.iter().filter(|a| a.nature == Nature::Ouvrage).count(), 4);

    let valeurs = |code: &str| {
        let a = liste.iter().find(|a| a.code == code).unwrap();
        (a.cout, a.prix_vente)
    };
    // Mêmes valeurs que le scénario de bout en bout 50-catalogue.
    assert_eq!(valeurs("PAR-CHE-14"), (380_000, 513_000), "coefficient 1,35");
    assert_eq!(valeurs("OUV-PARQ"), (635_400, 902_340), "somme des composants, 8 % de perte");
    assert_eq!(valeurs("OUV-PLIN"), (100_500, 145_725), "coefficient 1,45 sur le déboursé");
    assert_eq!(valeurs("KIT-PORTE"), (573_000, 916_800));
    assert_eq!(valeurs("OUV-BLOC"), (2_823_000, 4_181_800), "contient le kit de quincaillerie");
    let parquet = liste.iter().find(|a| a.code == "OUV-PARQ").unwrap();
    assert_eq!((parquet.marge.taux_marge, parquet.marge.taux_marque), (Some(4201), Some(2958)));

    // Comptes : par nature, faute de famille ou d'article qui en indique un.
    let fiche = repo::lire(&conn, parquet.id).unwrap();
    assert_eq!(fiche.compte_vente_effectif.as_ref().map(|c| (c.numero.as_str(), c.origine)), Some(("704", "defaut")));
    assert_eq!(fiche.libelles.famille.as_deref(), Some("Ouvrages"));

    // Le premier article créé par l'utilisateur reçoit ART00001 ; l'exemple ne s'installe qu'une fois.
    let cree = repo::creer(&mut conn, article(&k, "Tasseau", 1_000, 2_000)).unwrap();
    assert_eq!(cree.code, "ART00001");
    assert_eq!(champ(exemple::installer(&mut conn)), "catalogue");
}

#[test]
fn codes_doublons_et_historique() {
    let mut conn = ouvrir_en_memoire();
    let k = refs(&conn);
    repo::creer(&mut conn, SaisieArticle { code: Some("ART00002".into()), ..article(&k, "Réservé", 1, 1) }).unwrap();
    assert_eq!(repo::creer(&mut conn, article(&k, "A", 1, 1)).unwrap().code, "ART00001");
    assert_eq!(repo::creer(&mut conn, article(&k, "B", 1, 1)).unwrap().code, "ART00003", "code déjà pris sauté");
    assert_eq!(champ(repo::creer(&mut conn, SaisieArticle { code: Some("art00001".into()), ..article(&k, "C", 1, 1) })), "code");

    let id = repo::creer(&mut conn, article(&k, "Vis", 1_000, 2_000)).unwrap().id;
    let avant = repo::lire(&conn, id).unwrap();
    let inchange = { let s = saisie_de(&conn, id); repo::modifier(&mut conn, id, s) }.unwrap();
    assert_eq!(inchange.modifie_le, avant.modifie_le, "rien n'est écrit sans changement");
    let mut saisie = saisie_de(&conn, id);
    saisie.prix_vente = Some(2_500);
    saisie.notes = Some("Boîte de 100".into());
    repo::modifier(&mut conn, id, saisie).unwrap();
    let h = audit::historique(&conn, "article", id).unwrap();
    assert_eq!(h.len(), 2);
    assert_eq!(h[1].details, Some(json!({ "champs": ["notes", "prixVente"] })));

    repo::archiver(&mut conn, id).unwrap();
    assert!(!repo::lister(&conn, false).unwrap().iter().any(|a| a.id == id));
    assert_eq!(repo::lire(&conn, id).unwrap().statut, super::Statut::Archive);
    repo::restaurer(&mut conn, id).unwrap();
}

#[test]
fn ouvrages_imbriques_circulaires_et_profonds() {
    let mut conn = ouvrir_en_memoire();
    let k = refs(&conn);
    let planche = repo::creer(&mut conn, article(&k, "Planche", 100_000, 150_000)).unwrap().id;
    let mo = repo::creer(&mut conn, article(&k, "Main-d'œuvre", 320_000, 520_000)).unwrap().id;
    let caisson = repo::creer(&mut conn, ouvrage(&k, "Caisson", &[(planche, 2_000), (mo, 500)])).unwrap();
    assert_eq!((caisson.evaluation.cout, caisson.evaluation.prix_vente), (360_000, 560_000));
    let meuble = repo::creer(&mut conn, ouvrage(&k, "Meuble", &[(caisson.id, 3_000)])).unwrap();
    assert_eq!(meuble.evaluation.prix_vente, 1_680_000);

    // Le prix d'un composant change : les ouvrages suivent, à tous les niveaux.
    let mut saisie = saisie_de(&conn, planche);
    saisie.prix_vente = Some(200_000);
    repo::modifier(&mut conn, planche, saisie).unwrap();
    assert_eq!(repo::lire(&conn, meuble.id).unwrap().evaluation.prix_vente, 1_980_000);
    assert_eq!(repo::lire(&conn, planche).unwrap().utilise_dans.len(), 1);

    // Le caisson ne peut pas contenir le meuble qui le contient : rien n'est enregistré.
    let mut circulaire = saisie_de(&conn, caisson.id);
    circulaire.composants.push(SaisieComposant { article_id: Some(meuble.id), quantite: Some(1_000), perte: 0 });
    assert_eq!(champ(repo::modifier(&mut conn, caisson.id, circulaire)), "composants");
    assert_eq!(repo::lire(&conn, caisson.id).unwrap().composants.len(), 2);
    let mut lui_meme = saisie_de(&conn, caisson.id);
    lui_meme.composants.push(SaisieComposant { article_id: Some(caisson.id), quantite: Some(1_000), perte: 0 });
    assert_eq!(champ(repo::modifier(&mut conn, caisson.id, lui_meme)), "composants.2.articleId");

    // Huit niveaux au plus.
    let mut precedent = meuble.id;
    let mut erreur = None;
    for niveau in 3..=10 {
        match repo::creer(&mut conn, ouvrage(&k, &format!("Niveau {niveau}"), &[(precedent, 1_000)])) {
            Ok(o) => precedent = o.id,
            Err(e) => {
                erreur = Some((niveau, e));
                break;
            }
        }
    }
    let (niveau, e) = erreur.expect("profondeur limitée");
    assert_eq!(niveau, 9);
    assert!(e.to_string().contains("niveaux"), "{e}");
}

#[test]
fn fournisseur_principal_et_tarif_desactive() {
    let mut conn = ouvrir_en_memoire();
    let k = refs(&conn);
    conn.execute_batch(
        "INSERT INTO fournisseurs (code, raison_sociale, compte_collectif) VALUES ('FRS00001', 'Scierie du Jura', '401');
         INSERT INTO fournisseurs (code, raison_sociale, compte_collectif) VALUES ('FRS00002', 'Négoce Bois', '401');",
    )
    .unwrap();
    let f = |id: i64, prix: i64, remise: i64, principal: bool| SaisieFournisseurArticle {
        fournisseur_id: Some(id),
        prix_achat: Some(prix),
        remise,
        principal,
        ..Default::default()
    };
    let mut saisie = article(&k, "Chêne 27", 999, 500_000);
    saisie.fournisseurs = vec![f(1, 400_000, 1_500, false), f(2, 380_000, 0, true)];
    let a = repo::creer(&mut conn, saisie).unwrap();
    assert_eq!(a.prix_achat, Some(380_000), "prix d'achat repris du fournisseur principal");
    assert_eq!(a.fournisseurs[0].prix_net, 340_000);
    assert_eq!(repo::lister_du_fournisseur(&conn, 1).unwrap().len(), 1);

    // Un tarif désactivé : pas de nouveau prix, mais un prix existant reste.
    let pros = tarifs::enregistrer(&conn, tarifs::Tarif { nom: "Pros".into(), actif: true, ..Default::default() }).unwrap();
    let mut avec_prix = saisie_de(&conn, a.id);
    avec_prix.prix_particuliers =
        vec![SaisiePrixParticulier { tarif_id: Some(pros), prix: Some(450_000), ..Default::default() }];
    repo::modifier(&mut conn, a.id, avec_prix).unwrap();
    tarifs::enregistrer(&conn, tarifs::Tarif { id: Some(pros), nom: "Pros".into(), actif: false, ..Default::default() }).unwrap();
    let mut garde = saisie_de(&conn, a.id);
    garde.notes = Some("ok".into());
    assert!(repo::modifier(&mut conn, a.id, garde).is_ok());
    let mut nouveau = article(&k, "Hêtre", 1, 1);
    nouveau.prix_particuliers = vec![SaisiePrixParticulier { tarif_id: Some(pros), prix: Some(1), ..Default::default() }];
    assert_eq!(champ(repo::creer(&mut conn, nouveau)), "prixParticuliers.0.tarifId");
    // Un tarif qui contient des prix ne se supprime pas.
    assert!(tarifs::supprimer(&conn, pros).unwrap_err().to_string().contains("prix d'articles"));
}

#[test]
fn proposition_de_prix() {
    let mut conn = ouvrir_en_memoire();
    let k = refs(&conn);
    let bois = familles::enregistrer(&conn, FamilleArticle { nom: "Bois".into(), actif: true, ..Default::default() }).unwrap();
    let chene =
        familles::enregistrer(&conn, FamilleArticle { nom: "Chêne".into(), parent_id: Some(bois), actif: true, ..Default::default() })
            .unwrap();
    let pros = tarifs::enregistrer(&conn, tarifs::Tarif { nom: "Pros".into(), actif: true, ..Default::default() }).unwrap();
    let ligne = |tarif: Option<i64>, qte: i64, prix: Option<i64>, remise: Option<i64>, debut: Option<&str>, fin: Option<&str>| {
        SaisiePrixParticulier {
            tarif_id: tarif,
            quantite_min: qte,
            prix,
            remise,
            debut: debut.map(Into::into),
            fin: fin.map(Into::into),
            libelle: None,
        }
    };
    let mut saisie = article(&k, "Plateau chêne", 600_000, 1_000_000);
    saisie.famille_id = Some(chene);
    saisie.prix_particuliers =
        vec![ligne(Some(pros), 0, Some(920_000), None, None, None), ligne(Some(pros), 10_000, Some(880_000), None, None, None)];
    // Prix pour tous les clients : barèmes (−15 % à partir de 20, promotion de juin −5 %).
    saisie.baremes = vec![
        SaisieBareme {
            paliers: vec![SaisiePalier { quantite_min: 20_000, prix: None, remise: Some(1_500) }],
            ..Default::default()
        },
        SaisieBareme {
            type_bareme: TypeBareme::Promotion,
            remise: Some(500),
            debut: Some("2026-06-01".into()),
            fin: Some("2026-06-30".into()),
            ..Default::default()
        },
    ];
    let a = repo::creer(&mut conn, saisie).unwrap().id;
    let particulier = clients::repo_pour_tests::creer_particulier(&mut conn, "Dupont");
    let pro = clients::repo_pour_tests::creer_particulier(&mut conn, "Atelier");
    conn.execute("UPDATE clients SET tarif_id = ?1 WHERE id = ?2", [pros, pro]).unwrap();

    let proposer = |conn: &Connection, client: Option<i64>, qte: i64, date: &str| {
        prix::proposer(conn, a, &ContextePrix { client_id: client, tarif_id: None, date: Some(date.into()) }, qte).unwrap()
    };
    // Sans liste de prix ni promotion : prix de base.
    let p = proposer(&conn, Some(particulier), 1_000, "2026-05-15");
    assert_eq!((p.prix_unitaire, p.remise, p.origine), (1_000_000, 0, OriginePrix::Base));
    // Promotion de juin (−5 %) pour tous.
    let p = proposer(&conn, Some(particulier), 1_000, "2026-06-15");
    assert_eq!((p.prix_unitaire, p.remise, p.prix_net, p.origine), (1_000_000, 500, 950_000, OriginePrix::Promotion));
    // Liste de prix du client : la ligne de plus grande quantité atteinte, et elle bat la promotion.
    let p = proposer(&conn, Some(pro), 1_000, "2026-06-15");
    assert_eq!((p.prix_unitaire, p.origine, p.libelle.as_str()), (920_000, OriginePrix::Tarif, "Tarif Pros"));
    assert_eq!(proposer(&conn, Some(pro), 12_000, "2026-05-15").prix_unitaire, 880_000);
    // Prix par quantité (−15 % à partir de 20) : meilleur que la liste de prix.
    let p = proposer(&conn, Some(pro), 20_000, "2026-05-15");
    assert_eq!((p.remise, p.prix_net, p.origine), (1_500, 850_000, OriginePrix::Quantite));

    // Remise client : article, sinon famille, sinon famille parente ; jamais cumulée.
    let remise = |article_id: Option<i64>, famille_id: Option<i64>, remise: i64| RemiseClient { article_id, famille_id, remise, libelle: None };
    clients::repo_pour_tests::definir_remises(&mut conn, particulier, vec![remise(None, Some(bois), 1_000)]);
    let p = proposer(&conn, Some(particulier), 1_000, "2026-06-15");
    assert_eq!((p.prix_unitaire, p.remise, p.origine), (1_000_000, 1_000, OriginePrix::RemiseClient));
    assert!(p.libelle.contains("Bois"), "{}", p.libelle);
    clients::repo_pour_tests::definir_remises(
        &mut conn,
        particulier,
        vec![remise(None, Some(bois), 1_000), remise(Some(a), None, 300)],
    );
    // La remise sur l'article (3 %) remplace celle de la famille ; la promotion (5 %) l'emporte.
    let p = proposer(&conn, Some(particulier), 1_000, "2026-06-15");
    assert_eq!((p.remise, p.origine), (500, OriginePrix::Promotion));
    // À égalité, le premier candidat (le départ) reste.
    clients::repo_pour_tests::definir_remises(&mut conn, pro, vec![remise(Some(a), None, 0_800)]);
    let p = prix::proposer(&conn, a, &ContextePrix { client_id: Some(pro), tarif_id: None, date: Some("2026-05-15".into()) }, 1_000).unwrap();
    assert_eq!((p.prix_unitaire, p.remise, p.origine), (920_000, 800, OriginePrix::RemiseClient));

    // Vue « Tarifs et promotions ».
    assert_eq!(prix::lister(&conn, Some(pros), false).unwrap().len(), 2);
    assert_eq!(prix::lister(&conn, None, false).unwrap().len(), 4);
}

#[test]
fn remises_dans_la_fiche_client() {
    let mut conn = ouvrir_en_memoire();
    let bois = familles::enregistrer(&conn, FamilleArticle { nom: "Bois".into(), actif: true, ..Default::default() }).unwrap();
    let id = clients::repo_pour_tests::creer_particulier(&mut conn, "Dupont");
    clients::repo_pour_tests::definir_remises(
        &mut conn,
        id,
        vec![RemiseClient { famille_id: Some(bois), remise: 1_000, ..Default::default() }],
    );
    let fiche = clients::repo_pour_tests::lire(&conn, id);
    assert_eq!(fiche.remises.len(), 1);
    assert_eq!(fiche.remises[0].libelle.as_deref(), Some("Bois"));
    // Sans `remises` dans la saisie, elles ne changent pas.
    clients::repo_pour_tests::modifier_sans_remises(&mut conn, id);
    assert_eq!(clients::repo_pour_tests::lire(&conn, id).remises.len(), 1);
    // Une famille qui porte une remise client ne se supprime pas.
    assert!(familles::supprimer(&conn, bois).is_err());
    // Doublon refusé.
    let doublon = vec![
        RemiseClient { famille_id: Some(bois), remise: 1_000, ..Default::default() },
        RemiseClient { famille_id: Some(bois), remise: 500, ..Default::default() },
    ];
    assert!(super::remises::valider(&doublon).is_err());
}

#[test]
fn garde_fous_du_catalogue() {
    let mut conn = ouvrir_en_memoire();
    let k = refs(&conn);
    let taux_10 = id(&conn, "SELECT id FROM taux_tva WHERE taux = 1000");
    let mut saisie = SaisieArticle { taux_tva_id: Some(taux_10), ..article(&k, "Prestation", 0, 1) };
    saisie.compte_vente = Some("7061".into());
    assert_eq!(champ(repo::creer(&mut conn, saisie.clone())), "compteVente", "compte inexistant");
    saisie.compte_vente = Some("601".into());
    assert_eq!(champ(repo::creer(&mut conn, saisie.clone())), "compteVente", "classe 7 attendue");
    saisie.compte_vente = Some("708".into());
    let a = repo::creer(&mut conn, saisie).unwrap();
    assert_eq!(a.compte_vente_effectif.as_ref().map(|c| c.origine), Some("article"));
    // Compte et taux utilisés par un article : protégés.
    assert!(comptes::changer_actif(&conn, "708", false).is_err());
    assert!(tva::supprimer(&conn, taux_10).is_err());
    // Famille avec articles : suppression refusée ; son compte est hérité.
    let f = familles::enregistrer(
        &conn,
        FamilleArticle { nom: "Divers".into(), compte_achat: Some("604".into()), actif: true, ..Default::default() },
    )
    .unwrap();
    let mut range = saisie_de(&conn, a.id);
    range.famille_id = Some(f);
    let apres = repo::modifier(&mut conn, a.id, range).unwrap();
    assert_eq!(
        apres.compte_achat_effectif.as_ref().map(|c| (c.numero.as_str(), c.origine)),
        Some(("604", "famille"))
    );
    assert!(familles::supprimer(&conn, f).is_err());
    // Unité utilisée : suppression refusée.
    assert!(super::unites::supprimer(&conn, unite(&conn, "u")).is_err());
}

#[test]
fn codes_des_familles() {
    let conn = ouvrir_en_memoire();
    let famille = |nom: &str, code: Option<&str>, parent: Option<i64>| {
        familles::enregistrer(
            &conn,
            FamilleArticle { nom: nom.into(), code: code.map(Into::into), parent_id: parent, actif: true, ..Default::default() },
        )
    };
    let code_de = |id: i64| -> String { conn.query_row("SELECT code FROM familles_articles WHERE id = ?1", [id], |r| r.get(0)).unwrap() };
    // Construit à partir du nom : majuscules sans accents, _ entre les mots.
    let mo = famille("Main d'œuvre", None, None).unwrap();
    assert_eq!(code_de(mo), "MAIN_D_OEUVRE");
    let bois = famille("Bois massif", None, None).unwrap();
    let chene = famille("Chêne", None, Some(bois)).unwrap();
    assert_eq!(code_de(chene), "CHENE");
    // Même nom à un autre niveau : le code reçoit un suffixe.
    let autre = famille("Chêne", None, Some(mo)).unwrap();
    assert_eq!(code_de(autre), "CHENE_2");
    let long = famille("Quincaillerie d'agencement intérieur", None, None).unwrap();
    assert_eq!(code_de(long), "QUINCAILLERIE_D_AGEN");
    // Code saisi : unique dans le catalogue, sans tenir compte de la casse.
    assert_eq!(champ(famille("Panneaux", Some("chene"), None)), "code");
    let panneaux = famille("Panneaux", Some("PAN"), None).unwrap();
    assert_eq!(code_de(panneaux), "PAN");
    // Modifier sans changer de code garde le sien.
    let lu = familles::lister(&conn).unwrap().into_iter().find(|f| f.id == Some(panneaux)).unwrap();
    assert_eq!(lu.code.as_deref(), Some("PAN"));
    familles::enregistrer(&conn, FamilleArticle { nom: "Panneaux bois".into(), ..lu }).unwrap();
    assert_eq!(code_de(panneaux), "PAN");
}

#[test]
fn reglages_herites_de_la_famille() {
    let mut conn = ouvrir_en_memoire();
    let k = refs(&conn);
    let t10 = id(&conn, "SELECT id FROM taux_tva WHERE taux = 1000");
    let bois = familles::enregistrer(
        &conn,
        FamilleArticle {
            nom: "Bois".into(),
            mode_prix: Some(ModePrix::Coefficient),
            coefficient: Some(1_400),
            taux_tva_id: Some(t10),
            actif: true,
            ..Default::default()
        },
    )
    .unwrap();
    let chene = familles::enregistrer(&conn, FamilleArticle { nom: "Chêne".into(), parent_id: Some(bois), actif: true, ..Default::default() }).unwrap();
    // Article qui ne fixe ni mode, ni coefficient, ni TVA : tout vient de « Bois » (famille parente).
    let saisie = SaisieArticle {
        designation: Some("Avivé chêne".into()),
        famille_id: Some(chene),
        unite_id: Some(k.u),
        taux_tva_id: None,
        prix_achat: Some(100_000),
        mode_prix: None,
        ..Default::default()
    };
    let a = repo::creer(&mut conn, saisie.clone()).unwrap();
    assert_eq!(a.evaluation.prix_vente, 140_000, "coût × coefficient de la famille");
    assert_eq!((a.reglages.mode, a.reglages.coefficient, a.reglages.taux_tva_id), (ModePrix::Coefficient, Some(1_400), Some(t10)));
    assert!(a.reglages.mode_herite && a.reglages.coefficient_herite && a.reglages.taux_herite);
    assert_eq!((a.taux_tva, a.taux_tva_id), (1_000, None));
    let ligne = repo::lister(&conn, false).unwrap().into_iter().find(|l| l.id == a.id).unwrap();
    assert_eq!((ligne.taux_tva, ligne.mode_prix, ligne.prix_vente), (1_000, ModePrix::Coefficient, 140_000));
    // La ligne de devis prend le taux hérité.
    let preparee = crate::ventes::prix::preparer_lignes(
        &conn,
        &Default::default(),
        &[crate::ventes::model::DemandeLigne { article_id: a.id, quantite: Some(1_000), configuration: None }],
    )
    .unwrap()
    .remove(0);
    assert_eq!(preparee.ligne.taux_tva_id, Some(t10));
    // L'article garde la main : son propre coefficient l'emporte.
    let b = repo::creer(&mut conn, SaisieArticle { designation: Some("Avivé premier choix".into()), coefficient: Some(2_000), ..saisie.clone() }).unwrap();
    assert_eq!(b.evaluation.prix_vente, 200_000);
    // Sans famille qui les donne, TVA et coefficient sont demandés.
    let orphelin = SaisieArticle { famille_id: None, designation: Some("Sans famille".into()), ..saisie.clone() };
    assert_eq!(champ(repo::creer(&mut conn, orphelin)), "tauxTvaId");
    let sans_coef = SaisieArticle {
        famille_id: None,
        designation: Some("Sans coefficient".into()),
        taux_tva_id: Some(k.tva),
        mode_prix: Some(ModePrix::Coefficient),
        ..saisie
    };
    assert_eq!(champ(repo::creer(&mut conn, sans_coef)), "coefficient");
}

#[test]
fn baremes_enregistres_par_id() {
    let mut conn = ouvrir_en_memoire();
    let k = refs(&conn);
    let mut saisie = article(&k, "Panneau chêne", 500_000, 1_000_000);
    saisie.baremes = vec![
        SaisieBareme {
            nom: Some("Par quantité".into()),
            paliers: vec![
                SaisiePalier { quantite_min: 20_000, prix: None, remise: Some(1_500) },
                SaisiePalier { quantite_min: 5_000, prix: Some(950_000), remise: None },
            ],
            ..Default::default()
        },
        SaisieBareme { sorte: super::tarification::SorteBareme::Achat, prix: Some(450_000), ..Default::default() },
    ];
    let a = repo::creer(&mut conn, saisie).unwrap();
    assert_eq!(a.baremes.len(), 2);
    let vente = a.baremes.iter().find(|b| b.sorte == super::tarification::SorteBareme::Vente).unwrap();
    assert_eq!(vente.paliers.iter().map(|p| p.quantite_min).collect::<Vec<_>>(), [5_000, 20_000]);
    assert!(vente.lignes.is_empty() && !vente.partage && vente.en_cours);
    // Le barème d'achat donne le coût.
    assert_eq!((a.evaluation.cout, a.source_cout), (450_000, super::model::SourceCout::Bareme));
    // Prix proposé : 12 unités → 95 € ; 25 → −15 %.
    let proposer = |q: i64| prix::proposer(&conn, a.id, &ContextePrix::default(), q).unwrap();
    assert_eq!((proposer(12_000).prix_unitaire, proposer(12_000).origine), (950_000, OriginePrix::Quantite));
    assert_eq!((proposer(25_000).remise, proposer(25_000).libelle.as_str()), (1_500, "Par quantité"));
    assert_eq!(proposer(1_000).origine, OriginePrix::Base);

    // Modifier un palier garde le même barème ; retirer le barème d'achat le supprime.
    let id_vente = vente.id;
    let mut saisie = saisie_de(&conn, a.id);
    saisie.baremes.retain(|b| b.id == Some(id_vente));
    saisie.baremes[0].paliers[0].prix = Some(900_000);
    let a = repo::modifier(&mut conn, a.id, saisie).unwrap();
    assert_eq!(a.baremes.iter().map(|b| b.id).collect::<Vec<_>>(), [id_vente]);
    assert_eq!(a.baremes[0].paliers[0].prix, Some(900_000));
    assert_eq!(a.source_cout, super::model::SourceCout::PrixAchat);
    assert_eq!(id(&conn, "SELECT count(*) FROM baremes"), 1);
    assert_eq!(id(&conn, "SELECT count(*) FROM grilles_prix"), 1);
    // Passer à un prix simple supprime la grille devenue inutile.
    let mut saisie = saisie_de(&conn, a.id);
    saisie.baremes[0].paliers.clear();
    saisie.baremes[0].prix = Some(990_000);
    repo::modifier(&mut conn, a.id, saisie).unwrap();
    assert_eq!(id(&conn, "SELECT count(*) FROM grilles_prix"), 0);
    // Historique : la modification des barèmes est tracée.
    let champs = audit::historique(&conn, "article", a.id).unwrap();
    assert!(champs.iter().any(|e| e.details.as_ref().is_some_and(|d| d.to_string().contains("baremes"))), "{champs:?}");
    // Un barème d'un autre article est refusé.
    let autre = repo::creer(&mut conn, article(&k, "Autre", 1, 2)).unwrap();
    let mut saisie = saisie_de(&conn, autre.id);
    saisie.baremes = vec![SaisieBareme { id: Some(id_vente), prix: Some(1), ..Default::default() }];
    assert_eq!(champ(repo::modifier(&mut conn, autre.id, saisie)), "baremes.0");
}

#[test]
fn prix_sur_demande() {
    let mut conn = ouvrir_en_memoire();
    let k = refs(&conn);
    let a = repo::creer(&mut conn, SaisieArticle { prix_vente: None, ..article(&k, "Escalier sur mesure", 0, 0) }).unwrap();
    assert!(a.evaluation.sur_demande);
    assert!(repo::lister(&conn, false).unwrap().iter().any(|l| l.id == a.id && l.sur_demande));
    let p = prix::proposer(&conn, a.id, &ContextePrix::default(), 1_000).unwrap();
    assert!(p.sur_demande);
    assert_eq!((p.prix_unitaire, p.libelle.as_str()), (0, "Prix sur demande"));
    // Un ouvrage « somme des composants » qui en contient un est aussi sur demande.
    let pose = repo::creer(&mut conn, article(&k, "Pose", 300_000, 500_000)).unwrap();
    let ouvrage = repo::creer(&mut conn, ouvrage(&k, "Escalier posé", &[(a.id, 1_000), (pose.id, 8_000)])).unwrap();
    assert!(ouvrage.evaluation.sur_demande);
    // Sur un devis laissé à 0 € : point d'attention.
    let client = clients::repo_pour_tests::creer_particulier(&mut conn, "Dupont");
    let ligne = crate::ventes::prix::preparer_lignes(
        &conn,
        &crate::ventes::model::ContexteLignes { client_id: Some(client), ..Default::default() },
        &[crate::ventes::model::DemandeLigne { article_id: a.id, quantite: Some(1_000), configuration: None }],
    )
    .unwrap()
    .remove(0);
    assert!(ligne.sur_demande);
    let devis = crate::ventes::repo::creer(
        &mut conn,
        crate::ventes::model::SaisieDocument {
            type_document: crate::ventes::TypeDocument::Devis,
            client_id: Some(client),
            date: crate::ventes::repo::aujourd_hui(),
            lignes: vec![ligne.ligne],
            ..Default::default()
        },
    )
    .unwrap();
    assert!(devis.avertissements.iter().any(|a| a.contains("Ligne 1 : prix sur demande")), "{:?}", devis.avertissements);
    // Un barème donne un prix à l'article sur demande.
    let mut saisie = saisie_de(&conn, a.id);
    saisie.baremes = vec![SaisieBareme { prix: Some(2_500_000), ..Default::default() }];
    repo::modifier(&mut conn, a.id, saisie).unwrap();
    let p = prix::proposer(&conn, a.id, &ContextePrix::default(), 1_000).unwrap();
    assert_eq!((p.sur_demande, p.prix_unitaire, p.origine), (false, 2_500_000, OriginePrix::Bareme));
}

#[test]
fn baremes_du_catalogue_d_exemple() {
    let mut conn = ouvrir_en_memoire();
    exemple::installer(&mut conn).unwrap();
    let article = |code: &str| id(&conn, &format!("SELECT id FROM articles WHERE code = '{code}'"));
    let proposer = |code: &str, q: i64| prix::proposer(&conn, article(code), &ContextePrix::default(), q).unwrap();
    // Tablette au m² : 180 €, 165 € à partir de 2 m², −15 % à partir de 5 m² mais jamais sous 155 €.
    assert_eq!(proposer("TAB-CHE-SM", 1_000).prix_net, 1_800_000);
    assert_eq!((proposer("TAB-CHE-SM", 2_000).prix_net, proposer("TAB-CHE-SM", 2_000).origine), (1_650_000, OriginePrix::Quantite));
    assert_eq!((proposer("TAB-CHE-SM", 6_000).prix_unitaire, proposer("TAB-CHE-SM", 6_000).remise), (1_550_000, 0));
    // Lasure : promotion de lancement −10 % en cours.
    let p = proposer("LAS-EXT", 1_000);
    assert_eq!((p.remise, p.origine, p.libelle.as_str()), (1_000, OriginePrix::Promotion, "Promotion de lancement"));
    // Règle d'exemple : vis inox −10 % dès 10 boîtes.
    let vis = proposer("VIS-INOX-550", 10_000);
    assert_eq!((vis.remise, vis.origine), (1_000, OriginePrix::Regle));
    assert_eq!(proposer("VIS-INOX-550", 9_000).origine, OriginePrix::Base);
    // MDF : coût donné par le barème d'achat (10,90 € au lieu de 11,50 €), prix au coefficient.
    let mdf = repo::lire(&conn, article("MDF-19")).unwrap();
    assert_eq!((mdf.evaluation.cout, mdf.evaluation.prix_vente, mdf.source_cout), (109_000, 147_150, super::model::SourceCout::Bareme));
}

#[test]
fn regles_de_prix_dans_la_proposition() {
    use super::regles::{self, ActionPrix, RegleDePrix};
    let mut conn = ouvrir_en_memoire();
    let k = refs(&conn);
    let mut saisie = article(&k, "Vis inox 5 × 50", 500_000, 1_000_000);
    saisie.code = Some("VIS".into());
    saisie.baremes = vec![SaisieBareme { type_bareme: TypeBareme::Promotion, remise: Some(500), ..Default::default() }];
    let a = repo::creer(&mut conn, saisie).unwrap();
    let regle = |nom: &str, action, expression: &str, condition: Option<&str>, priorite| RegleDePrix {
        id: None,
        nom: nom.into(),
        priorite,
        actif: true,
        condition: condition.map(Into::into),
        action,
        expression: Some(expression.into()),
        bareme_id: None,
    };
    // fixer_prix relève le prix de base de la vente : la promotion −5 % s'y applique.
    regles::enregistrer(&mut conn, regle("Hausse vis", ActionPrix::FixerPrix, "120", Some("article.code = 'VIS'"), 0)).unwrap();
    let proposer = |conn: &Connection, client: Option<i64>, q: i64| {
        prix::proposer(conn, a.id, &ContextePrix { client_id: client, ..Default::default() }, q).unwrap()
    };
    let p = proposer(&conn, None, 1_000);
    assert_eq!((p.prix_unitaire, p.remise, p.prix_base, p.origine), (1_200_000, 500, 1_200_000, OriginePrix::Promotion));
    // Une règle de remise est un candidat de plus : −10 % dès 10 bat la promotion.
    regles::enregistrer(&mut conn, regle("Vis -10 %", ActionPrix::RemisePourcent, "10", Some("quantite >= 10"), 0)).unwrap();
    let p = proposer(&conn, None, 12_000);
    assert_eq!((p.prix_unitaire, p.remise, p.origine, p.libelle.as_str()), (1_200_000, 1_000, OriginePrix::Regle, "Règle « Vis -10 % »"));
    // Une remise client de 8 % ne s'y ajoute pas ; la règle reste la meilleure.
    let client = clients::repo_pour_tests::creer_particulier(&mut conn, "Dupont");
    clients::repo_pour_tests::definir_remises(&mut conn, client, vec![RemiseClient { article_id: Some(a.id), remise: 800, ..Default::default() }]);
    assert_eq!(proposer(&conn, Some(client), 12_000).origine, OriginePrix::Regle);
    assert_eq!(proposer(&conn, Some(client), 1_000).origine, OriginePrix::RemiseClient, "8 % bat la promotion de 5 %");
    // « Pourquoi ce prix ? » : tous les candidats, le retenu, les règles appliquées.
    let d = prix::detailler(&conn, a.id, &ContextePrix { client_id: Some(client), ..Default::default() }, 12_000).unwrap();
    assert_eq!(d.candidats.len(), 4, "{:?}", d.candidats);
    assert_eq!(d.candidats.iter().filter(|c| c.retenu).map(|c| c.origine).collect::<Vec<_>>(), [OriginePrix::Regle]);
    assert_eq!(d.regles, ["Hausse vis", "Vis -10 %"]);
    // La liste de la Bibliothèque garde le prix de l'article (les règles dépendent de la vente).
    assert_eq!(repo::lister(&conn, false).unwrap().iter().find(|l| l.id == a.id).unwrap().prix_vente, 1_000_000);
    // Une règle donne un prix à un article sur demande.
    let escalier = repo::creer(&mut conn, SaisieArticle { prix_vente: None, ..article(&k, "Escalier", 0, 0) }).unwrap();
    regles::enregistrer(&mut conn, regle("Prix escalier", ActionPrix::FixerPrix, "2500", Some(&format!("article.code = '{}'", escalier.code)), 0)).unwrap();
    let p = prix::proposer(&conn, escalier.id, &ContextePrix::default(), 1_000).unwrap();
    assert_eq!((p.sur_demande, p.prix_unitaire, p.libelle.as_str()), (false, 25_000_000, "Règle « Prix escalier »"));
}

#[test]
fn enregistrement_des_regles_de_prix() {
    use super::regles::{self, ActionPrix, RegleDePrix};
    let mut conn = ouvrir_en_memoire();
    let regle = |nom: &str, action, expression: &str, condition: Option<&str>| RegleDePrix {
        id: None,
        nom: nom.into(),
        priorite: 0,
        actif: true,
        condition: condition.map(Into::into),
        action,
        expression: Some(expression.into()),
        bareme_id: None,
    };
    let id = regles::enregistrer(&mut conn, regle("Quincaillerie", ActionPrix::RemisePourcent, "5", Some("'QUINCAILLERIE' IN article.familles"))).unwrap();
    // Nom unique (sans la casse).
    let doublon = regles::enregistrer(&mut conn, regle("quincaillerie", ActionPrix::RemisePourcent, "5", None));
    assert!(matches!(doublon, Err(AppError::Doublon { ref champ, .. }) if champ == "nom"));
    // Code inconnu du catalogue, pourcentage hors limites, formule mal écrite.
    assert_eq!(champ(regles::enregistrer(&mut conn, regle("A", ActionPrix::RemisePourcent, "5", Some("largeur > 1000")))), "condition");
    assert_eq!(champ(regles::enregistrer(&mut conn, regle("B", ActionPrix::RemisePourcent, "150", None))), "expression");
    assert_eq!(champ(regles::enregistrer(&mut conn, regle("C", ActionPrix::FixerPrix, "10 *", None))), "expression");
    assert_eq!(champ(regles::enregistrer(&mut conn, regle("D", ActionPrix::FixerPrix, "quantite > 3", None))), "expression");
    // Modifier, désactiver, supprimer ; tout est tracé.
    let mut lue = regles::lister(&conn, false).unwrap().remove(0);
    lue.actif = false;
    regles::enregistrer(&mut conn, lue.clone()).unwrap();
    assert!(regles::lister(&conn, true).unwrap().is_empty());
    regles::supprimer(&mut conn, id).unwrap();
    assert!(regles::lister(&conn, false).unwrap().is_empty());
    let actions: Vec<String> = audit::historique(&conn, regles::ENTITE, id).unwrap().into_iter().map(|e| e.action).collect();
    assert_eq!(actions.len(), 3, "{actions:?}");
}

#[test]
fn grilles_a_conditions_et_formules() {
    use super::model::{SaisieConditionGrille, SaisieLigneGrille};
    let mut conn = ouvrir_en_memoire();
    let k = refs(&conn);
    let pros = tarifs::enregistrer(&conn, tarifs::Tarif { nom: "Pros".into(), actif: true, ..Default::default() }).unwrap();
    let condition = |operande: &str, operateur: &str, valeur: &str| SaisieConditionGrille {
        operande: operande.into(),
        operateur: operateur.into(),
        valeur: valeur.into(),
        valeur_max: None,
    };
    let ligne = |prix: Option<i64>, formule: Option<&str>, conditions: Vec<SaisieConditionGrille>| SaisieLigneGrille {
        prix,
        remise: None,
        formule: formule.map(Into::into),
        priorite: 0,
        conditions,
    };
    let mut saisie = article(&k, "Porte sur mesure", 3_000_000, 6_000_000);
    saisie.baremes = vec![SaisieBareme {
        nom: Some("Prix pros".into()),
        lignes: vec![
            ligne(Some(800_000), Some("prix_base * 5"), vec![condition("client.tarif", "egal", "Pros")]),
            ligne(None, Some("100 * 10"), vec![condition("quantite", "sup_egal", "100")]),
        ],
        ..Default::default()
    }];
    let a = repo::creer(&mut conn, saisie.clone()).unwrap();
    assert_eq!(a.baremes[0].lignes.len(), 2, "relu en lignes, pas en paliers");
    assert!(a.baremes[0].paliers.is_empty());
    // Client « Pros » : 80 € × 5 = 400 € (formule de la ligne) ; sans tarif, la grille ne s'applique pas.
    let atelier = clients::repo_pour_tests::creer_particulier(&mut conn, "Atelier");
    conn.execute("UPDATE clients SET tarif_id = ?1 WHERE id = ?2", [pros, atelier]).unwrap();
    let p = prix::proposer(&conn, a.id, &ContextePrix { client_id: Some(atelier), ..Default::default() }, 1_000).unwrap();
    assert_eq!((p.prix_unitaire, p.libelle.as_str()), (4_000_000, "Prix pros"));
    assert_eq!(prix::proposer(&conn, a.id, &ContextePrix::default(), 1_000).unwrap().prix_unitaire, 6_000_000);
    // Refusés à l'enregistrement : référence inconnue, valeur non numérique, formule fausse.
    let avec = |l: SaisieLigneGrille| {
        let mut s = saisie.clone();
        s.designation = Some("Essai".into());
        s.baremes[0].lignes = vec![l];
        s
    };
    assert_eq!(champ(repo::creer(&mut conn, avec(ligne(Some(1), None, vec![condition("largeur", "sup", "1000")])))), "baremes.0.lignes.0.conditions.0.operande");
    assert_eq!(champ(repo::creer(&mut conn, avec(ligne(Some(1), None, vec![condition("quantite", "sup", "beaucoup")])))), "baremes.0.lignes.0.conditions.0.valeur");
    assert_eq!(champ(repo::creer(&mut conn, avec(ligne(None, Some("prix_base *"), vec![])))), "baremes.0.lignes.0.formule");
    assert_eq!(champ(repo::creer(&mut conn, avec(ligne(Some(1), None, vec![condition("article.familles", "sup", "X")])))), "baremes.0.lignes.0.conditions.0.operateur");
}

// ---------------------------------------------------------------------------
// Données d'articles (C4a) : propriétés, références, articles liés, éco-contribution.
// ---------------------------------------------------------------------------

mod donnees {
    use super::*;
    use crate::catalogue::eco::{self, EcoContribution};
    use crate::catalogue::familles::ProprieteAttendue;
    use crate::catalogue::model::{SaisieConditionGrille, SaisieLigneGrille, TypeAssociation, TypeReference};
    use crate::catalogue::proprietes::{self, Propriete, TypeDonnee, ValeurPropriete};
    use crate::catalogue::regles::{self, ActionPrix, RegleDePrix};

    fn propriete(conn: &mut Connection, nom: &str, type_donnee: TypeDonnee, plus: impl FnOnce(&mut Propriete)) -> i64 {
        let mut p = Propriete { nom: nom.into(), type_donnee, ..Default::default() };
        plus(&mut p);
        proprietes::enregistrer(conn, p).unwrap()
    }

    fn lue(conn: &Connection, id: i64) -> Propriete {
        proprietes::lire(conn, id).unwrap().unwrap()
    }

    fn valeurs(libelles: &[&str]) -> Vec<ValeurPropriete> {
        libelles.iter().map(|l| ValeurPropriete { libelle: (*l).into(), ..Default::default() }).collect()
    }

    fn valeur(propriete: i64, v: &str) -> SaisieProprieteArticle {
        SaisieProprieteArticle { propriete_id: Some(propriete), valeur: Some(v.into()), valeur_id: None }
    }

    fn regle(nom: &str, action: ActionPrix, expression: &str, condition: &str) -> RegleDePrix {
        RegleDePrix {
            id: None,
            nom: nom.into(),
            priorite: 0,
            actif: true,
            condition: Some(condition.into()),
            action,
            expression: Some(expression.into()),
            bareme_id: None,
        }
    }

    #[test]
    fn definitions_des_proprietes() {
        let mut conn = ouvrir_en_memoire();
        let k = refs(&conn);
        let essence = propriete(&mut conn, "Essence", TypeDonnee::Liste, |p| p.valeurs = valeurs(&["Chêne", "Hêtre"]));
        let e = lue(&conn, essence);
        assert_eq!(e.code.as_deref(), Some("essence"), "code construit à partir du nom");
        assert_eq!(e.valeurs.iter().map(|v| v.code.clone().unwrap()).collect::<Vec<_>>(), ["chene", "hetre"]);
        let classe = propriete(&mut conn, "Classe d'emploi", TypeDonnee::Nombre, |p| {
            p.valeur_min = Some(1.0);
            p.valeur_max = Some(5.0);
        });
        assert_eq!(lue(&conn, classe).code.as_deref(), Some("classe_d_emploi"));
        // Codes refusés : attribut de l'article, mot réservé, majuscules, déjà pris.
        for code in ["designation", "quantite", "Essence", "essence"] {
            let p = Propriete { nom: "X".into(), code: Some(code.into()), ..Default::default() };
            assert_eq!(champ(proprietes::enregistrer(&mut conn, p)), "code", "{code}");
        }
        let invalide = |p: Propriete| Propriete { nom: "Essai".into(), ..p };
        let format = invalide(Propriete { regex_validation: Some("[".into()), ..Default::default() });
        assert_eq!(champ(proprietes::enregistrer(&mut conn, format)), "regexValidation");
        let bornes = invalide(Propriete { type_donnee: TypeDonnee::Nombre, valeur_min: Some(5.0), valeur_max: Some(1.0), ..Default::default() });
        assert_eq!(champ(proprietes::enregistrer(&mut conn, bornes)), "valeurMax");
        let defaut = invalide(Propriete { type_donnee: TypeDonnee::Liste, valeurs: valeurs(&["Oui"]), valeur_defaut: Some("Non".into()), ..Default::default() });
        assert_eq!(champ(proprietes::enregistrer(&mut conn, defaut)), "valeurDefaut");
        let vide = invalide(Propriete { type_donnee: TypeDonnee::Liste, ..Default::default() });
        assert_eq!(champ(proprietes::enregistrer(&mut conn, vide)), "valeurs");

        // Une valeur portée par un article : renommée, l'article la garde ; retirée : refusé.
        let a = repo::creer(&mut conn, SaisieArticle { proprietes: vec![valeur(essence, "chene")], ..article(&k, "Plateau", 1, 1) }).unwrap();
        let mut e = lue(&conn, essence);
        e.valeurs[0].libelle = "Chêne massif".into();
        proprietes::enregistrer(&mut conn, e.clone()).unwrap();
        let fiche = repo::lire(&conn, a.id).unwrap();
        assert_eq!((fiche.proprietes[0].valeur.as_deref(), fiche.proprietes[0].libelle.as_deref()), (Some("chene"), Some("Chêne massif")));
        let mut sans = e.clone();
        sans.valeurs.remove(0);
        assert_eq!(champ(proprietes::enregistrer(&mut conn, sans)), "valeurs");
        // Le type ne change plus ; la propriété ne se supprime pas tant qu'un article l'a.
        assert_eq!(champ(proprietes::enregistrer(&mut conn, Propriete { type_donnee: TypeDonnee::Texte, ..e.clone() })), "typeDonnee");
        assert_eq!(champ(proprietes::supprimer(&mut conn, essence)), "id");
        // Une formule l'utilise : ni nouveau code, ni suppression.
        regles::enregistrer(&mut conn, regle("Classe 3", ActionPrix::RemisePourcent, "5", "article.classe_d_emploi >= 3")).unwrap();
        let c = lue(&conn, classe);
        assert_eq!(champ(proprietes::enregistrer(&mut conn, Propriete { code: Some("classe".into()), ..c })), "code");
        assert_eq!(champ(proprietes::supprimer(&mut conn, classe)), "id");
        // Une propriété inutilisée se supprime ; tout est tracé.
        let note = propriete(&mut conn, "Note", TypeDonnee::Texte, |_| {});
        proprietes::supprimer(&mut conn, note).unwrap();
        assert_eq!(audit::historique(&conn, proprietes::ENTITE, note).unwrap().len(), 2);
    }

    #[test]
    fn valeurs_des_proprietes() {
        let mut conn = ouvrir_en_memoire();
        let k = refs(&conn);
        let essence = propriete(&mut conn, "Essence", TypeDonnee::Liste, |p| p.valeurs = valeurs(&["Chêne", "Hêtre"]));
        let couleur = propriete(&mut conn, "Couleur", TypeDonnee::Liste, |p| p.valeurs = valeurs(&["Blanc"]));
        let classe = propriete(&mut conn, "Classe d'emploi", TypeDonnee::Nombre, |p| {
            p.valeur_min = Some(1.0);
            p.valeur_max = Some(5.0);
        });
        let traite = propriete(&mut conn, "Traité autoclave", TypeDonnee::Booleen, |_| {});
        let livre = propriete(&mut conn, "Livré le", TypeDonnee::Date, |_| {});
        let atelier = propriete(&mut conn, "Référence atelier", TypeDonnee::Texte, |p| p.regex_validation = Some("[A-Z]{2}-[0-9]+".into()));
        let a = repo::creer(
            &mut conn,
            SaisieArticle {
                proprietes: vec![
                    valeur(essence, "chene"),
                    valeur(classe, "3,5"),
                    valeur(traite, "true"),
                    valeur(livre, "2026-12-11"),
                    valeur(atelier, "AT-12"),
                ],
                ..article(&k, "Plateau", 1, 1)
            },
        )
        .unwrap();
        let lues: Vec<(String, Option<String>)> = a.proprietes.iter().map(|p| (p.code.clone(), p.valeur.clone())).collect();
        for (code, v) in [("essence", "chene"), ("classe_d_emploi", "3.5"), ("traite_autoclave", "true"), ("livre_le", "2026-12-11"), ("reference_atelier", "AT-12")] {
            assert!(lues.contains(&(code.to_string(), Some(v.to_string()))), "{code} : {lues:?}");
        }
        // Rien n'est écrit sans changement.
        let inchange = { let s = saisie_de(&conn, a.id); repo::modifier(&mut conn, a.id, s) }.unwrap();
        assert_eq!(inchange.modifie_le, a.modifie_le);
        // L'erreur désigne la ligne du formulaire.
        let avec = |v: Vec<SaisieProprieteArticle>| SaisieArticle { proprietes: v, ..article(&k, "Essai", 1, 1) };
        assert_eq!(champ(repo::creer(&mut conn, avec(vec![valeur(essence, "chene"), valeur(classe, "7")]))), "proprietes.1.valeur");
        assert_eq!(champ(repo::creer(&mut conn, avec(vec![valeur(atelier, "at-12")]))), "proprietes.0.valeur");
        assert_eq!(champ(repo::creer(&mut conn, avec(vec![valeur(livre, "11/12/2026")]))), "proprietes.0.valeur");
        let blanc = lue(&conn, couleur).valeurs[0].id;
        let autre = SaisieProprieteArticle { propriete_id: Some(essence), valeur: None, valeur_id: blanc };
        assert_eq!(champ(repo::creer(&mut conn, avec(vec![autre]))), "proprietes.0.valeur", "valeur d'une autre propriété");
        assert_eq!(champ(repo::creer(&mut conn, avec(vec![valeur(essence, "chene"), valeur(essence, "hetre")]))), "proprietes.1.proprieteId");

        // Obligatoire : attendue par la famille parente ; une ligne vide désigne sa valeur.
        let bois = familles::enregistrer(
            &conn,
            FamilleArticle {
                nom: "Bois".into(),
                actif: true,
                proprietes: vec![ProprieteAttendue { propriete_id: essence, obligatoire: true }],
                ..Default::default()
            },
        )
        .unwrap();
        let chene = familles::enregistrer(&conn, FamilleArticle { nom: "Chêne".into(), parent_id: Some(bois), actif: true, ..Default::default() }).unwrap();
        let dans = |f: i64, v: Vec<SaisieProprieteArticle>| SaisieArticle { famille_id: Some(f), proprietes: v, ..article(&k, "Tasseau", 1, 1) };
        assert_eq!(champ(repo::creer(&mut conn, dans(chene, vec![]))), "proprietes");
        let vide = SaisieProprieteArticle { propriete_id: Some(essence), valeur: None, valeur_id: None };
        assert_eq!(champ(repo::creer(&mut conn, dans(chene, vec![vide]))), "proprietes.0.valeur");
        repo::creer(&mut conn, dans(chene, vec![valeur(essence, "Hêtre")])).unwrap();
        assert_eq!(familles::lister(&conn).unwrap().iter().find(|f| f.id == Some(bois)).unwrap().proprietes.len(), 1);
        // Le drapeau « obligatoire » de la propriété ne joue que là où elle est attendue.
        let mut c = lue(&conn, classe);
        c.obligatoire = true;
        proprietes::enregistrer(&mut conn, c).unwrap();
        repo::creer(&mut conn, article(&k, "Sans famille", 1, 1)).unwrap();
        let bois_lue = familles::lister(&conn).unwrap().into_iter().find(|f| f.id == Some(bois)).unwrap();
        familles::enregistrer(
            &conn,
            FamilleArticle {
                proprietes: vec![ProprieteAttendue { propriete_id: essence, obligatoire: true }, ProprieteAttendue { propriete_id: classe, obligatoire: false }],
                ..bois_lue
            },
        )
        .unwrap();
        assert_eq!(champ(repo::creer(&mut conn, dans(chene, vec![valeur(essence, "chene")]))), "proprietes");
        // Historique : « proprietes ».
        let mut s = saisie_de(&conn, a.id);
        s.proprietes[1].valeur = Some("2".into());
        repo::modifier(&mut conn, a.id, s).unwrap();
        let dernier = audit::historique(&conn, repo::ENTITE, a.id).unwrap().pop().unwrap();
        assert!(dernier.details.unwrap().to_string().contains("proprietes"));
    }

    #[test]
    fn formules_lisent_les_proprietes() {
        let mut conn = ouvrir_en_memoire();
        let k = refs(&conn);
        let essence = propriete(&mut conn, "Essence", TypeDonnee::Liste, |p| p.valeurs = valeurs(&["Chêne", "Hêtre"]));
        let classe = propriete(&mut conn, "Classe d'emploi", TypeDonnee::Nombre, |_| {});
        let traite = propriete(&mut conn, "Traité", TypeDonnee::Booleen, |_| {});
        let grille = SaisieBareme {
            nom: Some("Classe 3 et plus".into()),
            lignes: vec![SaisieLigneGrille {
                prix: Some(500_000),
                conditions: vec![SaisieConditionGrille {
                    operande: "article.classe_d_emploi".into(),
                    operateur: "sup_egal".into(),
                    valeur: "3".into(),
                    valeur_max: None,
                }],
                ..Default::default()
            }],
            ..Default::default()
        };
        let creer = |conn: &mut Connection, nom: &str, v: Vec<SaisieProprieteArticle>| {
            repo::creer(conn, SaisieArticle { proprietes: v, baremes: vec![grille.clone()], ..article(&k, nom, 100_000, 1_000_000) }).unwrap().id
        };
        let chene = creer(&mut conn, "Chêne", vec![valeur(essence, "chene"), valeur(classe, "4")]);
        let hetre = creer(&mut conn, "Hêtre", vec![valeur(essence, "hetre"), valeur(classe, "1"), valeur(traite, "oui")]);
        let rien = creer(&mut conn, "Sans propriété", vec![]);
        let proposer = |conn: &Connection, id: i64| prix::proposer(conn, id, &ContextePrix::default(), 1_000).unwrap();
        // Grille : la classe d'emploi (nombre) donne 50 € dès la classe 3.
        assert_eq!(proposer(&conn, chene).prix_unitaire, 500_000);
        assert_eq!(proposer(&conn, hetre).prix_unitaire, 1_000_000);
        // Règles : l'essence (code de la valeur) et un oui/non ; une valeur absente est vide.
        regles::enregistrer(&mut conn, regle("Hêtre −20 %", ActionPrix::RemisePourcent, "20", "article.essence = 'hetre'")).unwrap();
        regles::enregistrer(&mut conn, regle("Traité −1 €", ActionPrix::RemiseMontant, "1", "article.traite")).unwrap();
        let p = proposer(&conn, hetre);
        assert_eq!((p.origine, p.libelle.as_str()), (OriginePrix::Regle, "Règles « Hêtre −20 % », « Traité −1 € »"));
        assert_eq!(p.prix_net, 790_000, "100 € − 20 %, puis − 1 €");
        assert_eq!(proposer(&conn, rien).origine, OriginePrix::Base, "propriétés absentes : conditions fausses");
    }

    #[test]
    fn references_et_articles_lies() {
        let mut conn = ouvrir_en_memoire();
        let k = refs(&conn);
        let reference = |t: TypeReference, r: &str| SaisieReference { type_reference: t, reference: Some(r.into()) };
        let vide = SaisieReference { type_reference: TypeReference::Autre, reference: None };
        let serrure = repo::creer(
            &mut conn,
            SaisieArticle {
                references: vec![reference(TypeReference::Fabricant, "SE-4050-CL"), vide.clone(), reference(TypeReference::AncienCode, "SER1")],
                ..article(&k, "Serrure", 1, 1)
            },
        )
        .unwrap();
        assert_eq!(serrure.references.len(), 2, "ligne vide ignorée");
        let doublon = vec![reference(TypeReference::Fabricant, "X-1"), reference(TypeReference::Fabricant, "x-1")];
        assert_eq!(champ(repo::creer(&mut conn, SaisieArticle { references: doublon, ..article(&k, "Essai", 1, 1) })), "references.1.reference");
        let resume = repo::lister(&conn, false).unwrap().into_iter().find(|a| a.id == serrure.id).unwrap();
        assert_eq!(resume.references, ["SER1", "SE-4050-CL"]);

        // Articles liés : pas lui-même, pas un archivé (sauf déjà lié), une fois par type.
        let bequille = repo::creer(&mut conn, article(&k, "Béquille", 1, 1)).unwrap().id;
        let cylindre = repo::creer(&mut conn, article(&k, "Cylindre", 1, 1)).unwrap().id;
        let lien = |id: i64, t: TypeAssociation| SaisieAssociation { article_id: Some(id), type_association: t, quantite: None };
        let mut s = saisie_de(&conn, serrure.id);
        s.associations = vec![lien(serrure.id, TypeAssociation::Associe)];
        assert_eq!(champ(repo::modifier(&mut conn, serrure.id, s.clone())), "associations.0.articleId");
        s.associations = vec![lien(bequille, TypeAssociation::Associe), lien(bequille, TypeAssociation::Associe)];
        assert_eq!(champ(repo::modifier(&mut conn, serrure.id, s.clone())), "associations.1.articleId");
        s.associations = vec![lien(bequille, TypeAssociation::Associe), lien(bequille, TypeAssociation::Accessoire), lien(cylindre, TypeAssociation::Obligatoire)];
        let fiche = repo::modifier(&mut conn, serrure.id, s.clone()).unwrap();
        assert_eq!(fiche.associations.len(), 3);
        assert_eq!(fiche.associations[0].quantite, 1000, "1 par défaut");
        assert_eq!(repo::lire(&conn, bequille).unwrap().liees_depuis.len(), 2, "« Lié depuis »");
        repo::archiver(&mut conn, cylindre).unwrap();
        repo::modifier(&mut conn, serrure.id, s.clone()).unwrap(); // déjà lié : gardé
        let autre = repo::creer(&mut conn, article(&k, "Autre serrure", 1, 1)).unwrap().id;
        let mut s2 = saisie_de(&conn, autre);
        s2.associations = vec![lien(cylindre, TypeAssociation::Substitut)];
        assert_eq!(champ(repo::modifier(&mut conn, autre, s2)), "associations.0.articleId");
    }

    #[test]
    fn eco_contributions() {
        let mut conn = ouvrir_en_memoire();
        let k = refs(&conn);
        let ligne = |filiere: &str, code: &str, montant: i64| EcoContribution {
            filiere: filiere.into(),
            code: code.into(),
            libelle: format!("Ligne {code}"),
            montant,
            actif: true,
            ..Default::default()
        };
        let etagere = eco::enregistrer(&conn, ligne("ameublement", "EA-1", 5_000)).unwrap();
        assert!(matches!(eco::enregistrer(&conn, ligne("ameublement", "ea-1", 1)), Err(AppError::Doublon { .. })));
        eco::enregistrer(&conn, ligne("pmcb", "EA-1", 12_000)).unwrap(); // même code, autre filière
        assert_eq!(champ(eco::enregistrer(&conn, ligne("Ameublement", "X", 1))), "filiere");
        let poids = propriete(&mut conn, "Poids", TypeDonnee::Nombre, |_| {});
        let eco_ligne = |filiere: &str, bareme: Option<i64>, montant: Option<i64>, formule: Option<&str>| SaisieEcoArticle {
            filiere: Some(filiere.into()),
            eco_contribution_id: bareme,
            montant,
            expression_montant: formule.map(Into::into),
        };
        // Ligne du barème, montant propre, formule.
        let a = repo::creer(&mut conn, SaisieArticle { eco_contributions: vec![eco_ligne("ameublement", Some(etagere), None, None)], ..article(&k, "Étagère", 100_000, 200_000) }).unwrap();
        assert_eq!((a.evaluation.eco_contribution, a.eco_montants.clone()), (5_000, vec![Some(5_000)]));
        assert_eq!(a.evaluation.prix_vente, 200_000, "hors prix");
        let b = repo::creer(&mut conn, SaisieArticle { eco_contributions: vec![eco_ligne("deee", None, Some(1_200), None)], ..article(&k, "Visseuse", 1, 1) }).unwrap();
        let c = repo::creer(
            &mut conn,
            SaisieArticle {
                proprietes: vec![valeur(poids, "12")],
                eco_contributions: vec![eco_ligne("autre", None, None, Some("article.poids * 0.12"))],
                ..article(&k, "Plateau", 1, 1)
            },
        )
        .unwrap();
        assert_eq!(c.evaluation.eco_contribution, 14_400, "12 kg × 0,12 €");
        // Somme des composants : quantité × perte ; un prix fixe garde ses propres lignes.
        let mut kit = ouvrage(&k, "Kit", &[(a.id, 2_000), (b.id, 1_000)]);
        kit.composants[0].perte = 1_000;
        let kit = repo::creer(&mut conn, kit).unwrap();
        assert_eq!(kit.evaluation.eco_contribution, 11_000 + 1_200);
        let mut kit_fixe = ouvrage(&k, "Kit au prix fixe", &[(a.id, 2_000)]);
        kit_fixe.mode_prix = Some(ModePrix::Fixe);
        kit_fixe.prix_vente = Some(500_000);
        kit_fixe.eco_contributions = vec![eco_ligne("ameublement", None, Some(300), None)];
        assert_eq!(repo::creer(&mut conn, kit_fixe).unwrap().evaluation.eco_contribution, 300);
        let mut kit_somme = ouvrage(&k, "Kit refusé", &[(a.id, 1_000)]);
        kit_somme.eco_contributions = vec![eco_ligne("ameublement", None, Some(300), None)];
        assert_eq!(champ(repo::creer(&mut conn, kit_somme)), "ecoContributions");
        // Contrôles : filière de la ligne, une ligne par filière, une seule source.
        let avec = |e: Vec<SaisieEcoArticle>| SaisieArticle { eco_contributions: e, ..article(&k, "Essai", 1, 1) };
        assert_eq!(champ(repo::creer(&mut conn, avec(vec![eco_ligne("deee", Some(etagere), None, None)]))), "ecoContributions.0.ecoContributionId");
        assert_eq!(champ(repo::creer(&mut conn, avec(vec![eco_ligne("deee", None, Some(1), None), eco_ligne("deee", None, Some(2), None)]))), "ecoContributions.1.filiere");
        assert_eq!(champ(repo::creer(&mut conn, avec(vec![eco_ligne("deee", Some(etagere), Some(2), None)]))), "ecoContributions.0.source");
        assert_eq!(champ(repo::creer(&mut conn, avec(vec![eco_ligne("deee", None, None, Some("article.inconnue * 2"))]))), "ecoContributions.0.expressionMontant");
        // Changer le barème change l'article ; une ligne utilisée ne se supprime pas ;
        // désactivée, elle reste sur les articles qui l'ont, mais n'est plus proposée.
        let mut l = eco::lister(&conn).unwrap().into_iter().find(|l| l.id == Some(etagere)).unwrap();
        assert_eq!(l.articles, 1);
        l.montant = 6_000;
        eco::enregistrer(&conn, l.clone()).unwrap();
        assert_eq!(repo::lire(&conn, a.id).unwrap().evaluation.eco_contribution, 6_000);
        assert_eq!(champ(eco::supprimer(&mut conn, etagere)), "id");
        eco::enregistrer(&conn, EcoContribution { actif: false, ..l }).unwrap();
        let s = saisie_de(&conn, a.id);
        assert_eq!(repo::modifier(&mut conn, a.id, s).unwrap().evaluation.eco_contribution, 6_000);
        assert_eq!(champ(repo::creer(&mut conn, avec(vec![eco_ligne("ameublement", Some(etagere), None, None)]))), "ecoContributions.0.ecoContributionId");
        // Le simulateur l'affiche ; une évaluation sans éco-contribution ne la sérialise pas.
        assert_eq!(prix::detailler(&conn, a.id, &ContextePrix::default(), 1_000).unwrap().eco_contribution, 6_000);
        let json = serde_json::to_value(repo::lire(&conn, b.id).unwrap().evaluation).unwrap();
        assert_eq!(json["ecoContribution"], 1_200);
        let json = serde_json::to_value(super::super::calcul::Evaluation::default()).unwrap();
        assert!(json.get("ecoContribution").is_none());
    }

    #[test]
    fn donnees_du_catalogue_d_exemple() {
        let mut conn = ouvrir_en_memoire();
        exemple::installer(&mut conn).unwrap();
        let props = proprietes::lister(&conn).unwrap();
        assert_eq!(props.iter().map(|p| p.code.clone().unwrap()).collect::<Vec<_>>(), ["essence", "classe_emploi", "poids"]);
        assert_eq!(eco::lister(&conn).unwrap().len(), 3);
        let liste = repo::lister(&conn, false).unwrap();
        let avec_eco: Vec<&str> = liste.iter().filter(|a| {
            repo::lire(&conn, a.id).unwrap().evaluation.eco_contribution != 0
        }).map(|a| a.code.as_str()).collect();
        assert_eq!(avec_eco, ["TAB-CHE-SM"], "aucun article des devis de test n'a d'éco-contribution");
        let chene = liste.iter().filter(|a| a.proprietes.get("essence").map(String::as_str) == Some("chene")).count();
        assert_eq!(chene, 6);
        let serrure = liste.iter().find(|a| a.code == "SER-ENC").unwrap();
        assert_eq!(serrure.references, ["SE-4050-CL"]);
        let fiche = repo::lire(&conn, serrure.id).unwrap();
        assert_eq!(fiche.associations.iter().map(|s| s.code.as_str()).collect::<Vec<_>>(), ["BEQ-INOX"]);
        let n: i64 = conn.query_row("SELECT count(*) FROM articles_associations", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 3, "dont la lambourde obligatoire sous la lame de terrasse (étape C4b)");
        let bois = familles::lister(&conn).unwrap().into_iter().find(|f| f.code.as_deref() == Some("BOIS")).unwrap();
        assert_eq!(bois.proprietes.len(), 2);
        assert!(bois.proprietes.iter().all(|p| !p.obligatoire));
    }
}
