//! Produits configurés sur les lignes de documents (étape C7a) : préparation de la ligne et de
//! ses sous-lignes, contrôles à l'enregistrement, copie de la configuration gardée telle quelle
//! tout au long de la chaîne des ventes.

use rusqlite::Connection;
use serde_json::{json, Value};

use super::model::{ContexteLignes, DemandeLigne, DocumentDetail, LignePreparee, SaisieDocument, SaisieLigne};
use super::rattachement::{self, Rattachement};
use super::tests::{adresse, commande, demande, devis, emettre, etat, societe_complete};
use super::{prix, repo, transferts, Action, NatureAvoir, NatureFacture, TypeDocument};
use crate::catalogue::remises::RemiseClient;
use crate::commun::calcul::TypeLigne;
use crate::db::ouvrir_en_memoire;
use crate::error::AppError;

/// 1/10 000 € depuis des euros.
fn eur(e: f64) -> i64 {
    (e * 10_000.0).round() as i64
}

struct Base {
    conn: Connection,
    client: i64,
    fenetre: i64,
}

/// Catalogue de départ, fenêtre de l'exemple (éco-contribution PMCB de 1,20 €), client à −10 %
/// sur les menuiseries extérieures.
fn base() -> Base {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let fenetre = crate::configurateur::exemple::installer(&mut conn).unwrap().article_id;
    conn.execute("INSERT INTO articles_eco_contributions (article_id, filiere, montant) VALUES (?1, 'pmcb', 12000)", [fenetre]).unwrap();
    societe_complete(&conn);
    let famille: i64 = conn.query_row("SELECT id FROM familles_articles WHERE code = 'MENU_EXT'", [], |r| r.get(0)).unwrap();
    let client = crate::clients::repo::creer(
        &mut conn,
        crate::clients::model::SaisieClient {
            nom: Some("Durand".into()),
            prenom: Some("Jeanne".into()),
            adresse: adresse("3 chemin des Vignes", "69110", "Sainte-Foy-lès-Lyon"),
            remises: Some(vec![RemiseClient { famille_id: Some(famille), remise: 1000, ..Default::default() }]),
            ..Default::default()
        },
    )
    .unwrap()
    .id;
    Base { conn, client, fenetre }
}

fn article(conn: &Connection, code: &str) -> i64 {
    conn.query_row("SELECT id FROM articles WHERE code = ?1", [code], |r| r.get(0)).unwrap()
}

fn preparer(b: &Base, article_id: i64, quantite: i64, configuration: Option<Value>) -> Result<LignePreparee, AppError> {
    prix::preparer_lignes(
        &b.conn,
        &ContexteLignes { client_id: Some(b.client), ..Default::default() },
        &[DemandeLigne { article_id, quantite: Some(quantite), configuration: configuration.map(|v| serde_json::from_value(v).unwrap()) }],
    )
    .map(|mut l| l.remove(0))
}

/// Fenêtre 1 200 × 1 450 mm avec pose (4 h par fenêtre : ceil(1,74 m² × 1,5 + 1)).
fn avec_pose() -> Value {
    json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "pose": true } })
}

/// La ligne préparée puis ses sous-lignes (et les leurs), à partir de la position `debut`.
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

/// (code, rattachement, position de la ligne de rattachement, quantité) de chaque ligne.
fn structure(d: &DocumentDetail) -> Vec<(Option<String>, Option<Rattachement>, Option<usize>, i64)> {
    d.lignes
        .iter()
        .map(|l| (l.code.clone(), l.rattachement, l.ligne_rattachee_id.map(|id| d.lignes.iter().position(|x| x.id == id).unwrap()), l.quantite))
        .collect()
}

fn erreur(e: AppError) -> (String, String) {
    match e {
        AppError::Validation { champ, message } | AppError::Doublon { champ, message } => (champ, message),
        AppError::Base { message } => (String::new(), message),
    }
}

#[test]
fn preparation_d_une_ligne_configuree() {
    let b = base();
    let p = preparer(&b, b.fenetre, 2_000, Some(avec_pose())).unwrap();
    let l = &p.ligne;
    // Texte, description et prix de la configuration ; remise du client ; coût configuré.
    assert_eq!(l.designation, "Fenêtre bois Chêne Deux vantaux, 1200 × 1450 mm");
    assert!(l.description.as_deref().unwrap().lines().any(|x| x == "Largeur : 1200 mm"), "{:?}", l.description);
    assert_eq!((l.type_ligne, l.article_id, l.code.as_deref(), l.quantite), (TypeLigne::Article, Some(b.fenetre), Some("FEN-BOIS-SM"), 2_000));
    assert_eq!((l.prix_unitaire, l.remise, l.cout_unitaire), (eur(870.0), 1000, Some(eur(515.4))), "la pose n'est pas dans le prix");
    assert_eq!(p.origine_prix, crate::catalogue::prix::OriginePrix::RemiseClient);
    assert!(l.taux_tva_id.is_some() && !p.sur_demande);
    let c = l.configuration.as_ref().unwrap();
    assert_eq!((c["version"].as_i64(), c["article"]["id"].as_i64(), c["saisie"]["reponses"]["pose"].as_bool()), (Some(1), Some(b.fenetre), Some(true)));
    // Sous-lignes : éco-contribution PMCB (même quantité), pose 4 h × 2 au prix du client.
    let sous: Vec<(Option<Rattachement>, Option<&str>, i64, i64)> =
        p.sous_lignes.iter().map(|s| (s.ligne.rattachement, s.ligne.code.as_deref(), s.ligne.quantite, s.ligne.prix_unitaire)).collect();
    let pose_seule = preparer(&b, article(&b.conn, "MO-POSE"), 8_000, None).unwrap();
    assert_eq!(
        sous,
        [
            (Some(Rattachement::EcoContribution), None, 2_000, 12_000),
            (Some(Rattachement::AjoutConfiguration), Some("MO-POSE"), 8_000, pose_seule.ligne.prix_unitaire),
        ]
    );
    assert_eq!(p.sous_lignes[0].ligne.designation, "dont éco-contribution PMCB");
    assert_eq!(p.sous_lignes[1].ligne.remise, pose_seule.ligne.remise, "la pose a son propre prix client");
    assert!(p.sous_lignes[1].ligne.configuration.is_none());

    // Sans ses réponses, ou incomplète : refusée ; un article qui ne se configure pas ne prend pas de réponses.
    let (_, m) = erreur(preparer(&b, b.fenetre, 1_000, None).unwrap_err());
    assert!(m.contains("se configure : utilisez « Configurer »"), "{m}");
    let (champ, m) = erreur(preparer(&b, b.fenetre, 1_000, Some(json!({ "reponses": { "largeur": 3000, "hauteur": 1450 } }))).unwrap_err());
    assert_eq!(champ, "configuration");
    assert!(m.contains("configuration incomplète (largeur : Au plus 2400 mm.)"), "{m}");
    let (_, m) = erreur(preparer(&b, article(&b.conn, "MO-POSE"), 1_000, Some(json!({}))).unwrap_err());
    assert!(m.contains("ne se configure plus"), "{m}");
}

#[test]
fn enregistrement_et_controles() {
    let mut b = base();
    let p = preparer(&b, b.fenetre, 2_000, Some(avec_pose())).unwrap();
    let d = repo::creer(&mut b.conn, devis(b.client, a_plat(&p, 0))).unwrap();
    assert_eq!(
        structure(&d),
        [
            (Some("FEN-BOIS-SM".into()), None, None, 2_000),
            (None, Some(Rattachement::EcoContribution), Some(0), 2_000),
            (Some("MO-POSE".into()), Some(Rattachement::AjoutConfiguration), Some(0), 8_000),
        ]
    );
    assert_eq!(d.lignes[0].configuration, p.ligne.configuration, "copie gardée telle quelle");
    assert_eq!(d.totaux.eco_contribution_ht, 240, "1,20 € × 2");
    // Relue, puis réenregistrée avec une autre quantité : la copie ne bouge pas, l'éco suit.
    let mut s = SaisieDocument::depuis(&repo::lire(&b.conn, d.id).unwrap());
    s.lignes[0].quantite = 3_000;
    let d = repo::modifier(&mut b.conn, d.id, s).unwrap();
    assert_eq!((d.lignes[0].configuration.as_ref(), d.lignes[1].quantite), (p.ligne.configuration.as_ref(), 3_000));

    // Une nouvelle ligne de l'article sans sa configuration : refusée.
    let mut s = SaisieDocument::depuis(&d);
    let sans = SaisieLigne { configuration: None, rattachement: None, rattachee_a: None, ..p.ligne.clone() };
    s.lignes.push(sans.clone());
    let (champ, m) = erreur(repo::modifier(&mut b.conn, d.id, s).unwrap_err());
    assert_eq!(champ, "lignes.3.code");
    assert!(m.contains("se configure"), "{m}");
    // Copie illisible : d'un autre article, sans saisie, d'une autre version.
    for copie in [json!({ "version": 1, "article": { "id": 1 }, "saisie": {} }), json!({ "version": 1, "article": { "id": b.fenetre } }), json!({ "version": 2 })] {
        let mut s = SaisieDocument::depuis(&d);
        s.lignes.push(SaisieLigne { configuration: Some(copie), ..sans.clone() });
        assert_eq!(erreur(repo::modifier(&mut b.conn, d.id, s).unwrap_err()), ("lignes.3".into(), "Ligne 4 : configuration illisible.".into()));
    }
    // Une ligne libre perd la copie ; un article ajouté sous une ligne non configurée est refusé.
    let mut s = SaisieDocument::depuis(&d);
    s.lignes.push(SaisieLigne { configuration: p.ligne.configuration.clone(), ..SaisieLigne::libre("Déplacement", 1_000, eur(40.0), p.ligne.taux_tva_id.unwrap()) });
    let d = repo::modifier(&mut b.conn, d.id, s).unwrap();
    assert!(d.lignes[3].configuration.is_none());
    let mut s = SaisieDocument::depuis(&d);
    s.lignes[0].configuration = None;
    let (champ, _) = erreur(repo::modifier(&mut b.conn, d.id, s).unwrap_err());
    assert_eq!(champ, "lignes.2", "la pose se rattache à une ligne configurée");

    // La base refuse une copie illisible ou sur une ligne qui n'est pas un article.
    let refus = |sql: &str| b.conn.execute(sql, [d.lignes[3].id]).unwrap_err().to_string();
    assert!(refus("UPDATE documents_vente_lignes SET configuration = '{\"version\": 1}' WHERE id = ?1").contains("Configuration de ligne illisible"));
    let fenetre_ligne = d.lignes[0].id;
    assert!(b.conn.execute("UPDATE documents_vente_lignes SET configuration = 'pas du json' WHERE id = ?1", [fenetre_ligne]).unwrap_err().to_string().contains("illisible"));

    // Un article devenu configurable après coup : ses lignes enregistrées restent acceptées.
    let poignee = preparer(&b, article(&b.conn, "POI-FEN-STD"), 1_000, None).unwrap();
    let d2 = repo::creer(&mut b.conn, devis(b.client, vec![poignee.ligne.clone()])).unwrap();
    b.conn.execute("UPDATE articles SET modele_configuration_id = (SELECT id FROM modeles_configuration WHERE code = 'FEN-BOIS') WHERE code = 'POI-FEN-STD'", []).unwrap();
    assert!(repo::modifier(&mut b.conn, d2.id, SaisieDocument::depuis(&d2)).is_ok());
}

#[test]
fn chaine_des_ventes() {
    let mut b = base();
    let p = preparer(&b, b.fenetre, 2_000, Some(avec_pose())).unwrap();
    let copie = p.ligne.configuration.clone();
    let d = repo::creer(&mut b.conn, devis(b.client, a_plat(&p, 0))).unwrap();
    // Copie : même configuration.
    let double = repo::dupliquer(&mut b.conn, d.id).unwrap();
    assert_eq!((structure(&double), double.lignes[0].configuration.clone()), (structure(&d), copie.clone()));
    etat(&mut b.conn, d.id, Action::Finaliser).unwrap();

    // Devis → commande → bon de livraison (la pose, une prestation, ne se livre pas) → facture
    // de la commande → avoir : la copie et la pose suivent.
    let c = transferts::transformer(&mut b.conn, d.id, TypeDocument::CommandeClient).unwrap();
    let bl = transferts::transformer(&mut b.conn, c.id, TypeDocument::BonLivraison).unwrap();
    assert_eq!(structure(&c), structure(&d));
    assert_eq!(structure(&bl), structure(&d)[..2]);
    let bl = etat(&mut b.conn, bl.id, Action::Valider).unwrap();
    let f = transferts::facturer(&mut b.conn, c.id, demande(NatureFacture::Standard)).unwrap();
    let f = emettre(&mut b.conn, f.id).unwrap();
    assert_eq!(structure(&f), structure(&d));
    for doc in [&c, &bl, &f] {
        assert_eq!(doc.lignes[0].configuration, copie, "{:?}", doc.type_document);
    }
    assert!(f.lignes.iter().all(|l| l.compte_vente.is_some()), "chaque ligne a son compte, la pose aussi");
    let av = transferts::crediter(&mut b.conn, f.id, NatureAvoir::Partiel).unwrap();
    assert_eq!((structure(&av), av.lignes[0].configuration.clone()), (structure(&d), copie.clone()));
    // Avoir d'une fenêtre sans sa pose : la pose reste sur la facture.
    let mut s = SaisieDocument::depuis(&av);
    let pose = s.lignes[2].id;
    s.lignes = rattachement::retenir(s.lignes, |l| l.id != pose);
    s.lignes[0].quantite = 1_000;
    let av = repo::modifier(&mut b.conn, av.id, s).unwrap();
    assert_eq!(structure(&av), [(Some("FEN-BOIS-SM".into()), None, None, 1_000), (None, Some(Rattachement::EcoContribution), Some(0), 1_000)]);
    emettre(&mut b.conn, av.id).unwrap();

    // Commande saisie directement : la pose se détache si la fenêtre n'est pas reprise.
    let p = preparer(&b, b.fenetre, 1_000, Some(avec_pose())).unwrap();
    let c2 = repo::creer(&mut b.conn, commande(b.client, a_plat(&p, 0))).unwrap();
    let bl2 = transferts::transformer(&mut b.conn, c2.id, TypeDocument::BonLivraison).unwrap();
    let mut s = SaisieDocument::depuis(&bl2);
    let fenetre = s.lignes[0].id;
    s.lignes = rattachement::retenir(s.lignes, |l| l.id != fenetre);
    assert!(s.lignes.is_empty(), "la fenêtre emporte ses sous-lignes");
    let reprise = rattachement::reprendre(&c2.lignes, rattachement::Titres::Tous, |l| (l.id != c2.lignes[0].id).then(|| repo::copie_ligne(l)));
    assert_eq!(
        reprise.iter().map(|l| (l.code.clone(), l.rattachement)).collect::<Vec<_>>(),
        [(Some("MO-POSE".into()), None)],
        "pose détachée ; l'éco de la fenêtre part avec elle"
    );
}

// ---------------------------------------------------------------------------
// Règles de validation des devis (étape C7b).
// ---------------------------------------------------------------------------

mod validation {
    use super::*;
    use crate::catalogue::regles::{self, ActionPrix, ActionValidation, RegleDePrix, RegleValidation};
    use crate::commun::calcul::RemiseGlobale;
    use crate::ventes::controles;

    fn regle(nom: &str, action: ActionValidation, condition: &str, message: &str) -> RegleValidation {
        RegleValidation { id: None, nom: nom.into(), priorite: 0, actif: true, condition: Some(condition.into()), action, message: message.into() }
    }

    #[test]
    fn regles_enregistrees_et_controlees() {
        let mut b = base();
        let c = &mut b.conn;
        // Message obligatoire ; références contrôlées ; ligne.… seulement dans ces règles.
        let (champ, _) = erreur(regles::enregistrer_validation(c, regle("Vide", ActionValidation::Avertir, "ligne.remise > 20", " ")).unwrap_err());
        assert_eq!(champ, "message");
        let (champ, m) = erreur(regles::enregistrer_validation(c, regle("Faute", ActionValidation::Avertir, "ligne.remis > 20", "x")).unwrap_err());
        assert_eq!(champ, "condition");
        assert!(m.contains("Vouliez-vous dire « ligne.remise »"), "{m}");
        let (champ, m) = erreur(regles::enregistrer_validation(c, regle("Message", ActionValidation::Avertir, "", "Remise {ligne.taux}")).unwrap_err());
        assert_eq!(champ, "message");
        assert!(m.starts_with("{ligne.taux} :"), "{m}");
        let prix = RegleDePrix {
            id: None,
            nom: "Prix".into(),
            priorite: 0,
            actif: true,
            condition: Some("ligne.remise > 20".into()),
            action: ActionPrix::RemisePourcent,
            expression: Some("5".into()),
            bareme_id: None,
        };
        let (_, m) = erreur(regles::enregistrer(c, prix.clone()).unwrap_err());
        assert!(m.contains("règles de validation des devis"), "{m}");
        assert!(crate::expression::refus_code("ligne").is_some() && crate::expression::refus_code("document").is_some(), "mots réservés");
        // Un nom unique, toutes règles confondues.
        regles::enregistrer(c, RegleDePrix { condition: None, ..prix }).unwrap();
        assert!(matches!(regles::enregistrer_validation(c, regle("prix", ActionValidation::Avertir, "", "x")).unwrap_err(), AppError::Doublon { .. }));
        let id = regles::enregistrer_validation(c, regle("Remise à vérifier", ActionValidation::Avertir, "ligne.remise > 20", "Remise de {ligne.remise} %.")).unwrap();
        assert_eq!(regles::lister_validation(c, false).unwrap().len(), 1);
        assert!(!regles::lister(c, false).unwrap().iter().any(|r| r.nom == "Remise à vérifier"), "les règles de prix à part");
        assert!(regles::supprimer(c, id).is_err(), "pas par la liste des règles de prix");
        regles::supprimer_validation(c, id).unwrap();
        assert!(regles::lister_validation(c, false).unwrap().is_empty());
    }

    #[test]
    fn devis_controle_ligne_par_ligne_et_en_entier() {
        let mut b = base();
        let p = preparer(&b, b.fenetre, 1_000, Some(avec_pose())).unwrap();
        let t20 = p.ligne.taux_tva_id.unwrap();
        let mut lignes = a_plat(&p, 0);
        lignes.push(SaisieLigne { remise: 3500, ..SaisieLigne::libre("Déplacement", 1_000, eur(100.0), t20) });
        let d = repo::creer(&mut b.conn, devis(b.client, lignes)).unwrap();
        assert!(d.blocages.is_empty() && !d.avertissements.iter().any(|a| a.contains("Remise")), "sans règle, rien");
        let regles_ = [
            regle("Remise à vérifier", ActionValidation::Avertir, "ligne.remise > 20", "Remise de {ligne.remise} %."),
            regle("Devis important", ActionValidation::Avertir, "document.total_ht > 500", "Devis de {round(document.total_ht, 0)} € HT."),
            regle("Chêne large", ActionValidation::Avertir, "essence = 'chene' AND largeur >= 1200", "{label(essence)} en {largeur} mm."),
            regle("Marge trop faible", ActionValidation::Bloquer, "ligne.taux_marque < 5", "Marge de {round(ligne.taux_marque, 1)} % sur {article.code}."),
            regle("Formule fausse", ActionValidation::Bloquer, "ligne.prix_unitaire / 0 > 1", "Jamais."),
            RegleValidation { actif: false, ..regle("Inactive", ActionValidation::Bloquer, "", "Jamais non plus.") },
        ];
        for r in regles_ {
            regles::enregistrer_validation(&mut b.conn, r).unwrap();
        }
        let c = controles::controler(&b.conn, &repo::lire(&b.conn, d.id).unwrap()).unwrap();
        assert!(c.blocages.is_empty(), "{:?}", c.blocages);
        assert_eq!(
            c.avertissements,
            [
                "Ligne 4 : Remise de 35 %.".to_string(),
                format!("Devis de {} € HT.", (d.totaux.total_ht as f64 / 100.0).round()),
                "Ligne 1 : Chêne en 1200 mm.".to_string(),
            ]
        );

        // La pose vendue sous son coût (34 €) : bloquant ; le devis le montre et ne se finalise pas.
        let mut s = SaisieDocument::depuis(&repo::lire(&b.conn, d.id).unwrap());
        s.lignes[2].prix_unitaire = eur(30.0);
        let d = repo::modifier(&mut b.conn, d.id, s).unwrap();
        assert_eq!(d.blocages, ["Ligne 3 : Marge de -13,3 % sur MO-POSE."]);
        assert!(d.avertissements.contains(&"Ligne 4 : Remise de 35 %.".to_string()));
        let (champ, m) = erreur(etat(&mut b.conn, d.id, Action::Finaliser).unwrap_err());
        assert_eq!(champ, "regles");
        assert!(m.contains("ne peut pas être finalisé : Ligne 3 : Marge de -13,3 %"), "{m}");
        // Prix corrigé : finalisé ; une modification qui bloquerait est alors refusée.
        let mut s = SaisieDocument::depuis(&d);
        s.lignes[2].prix_unitaire = eur(55.0);
        repo::modifier(&mut b.conn, d.id, s).unwrap();
        let d = etat(&mut b.conn, d.id, Action::Finaliser).unwrap();
        let mut s = SaisieDocument::depuis(&d);
        s.lignes[2].prix_unitaire = eur(20.0);
        let (champ, m) = erreur(repo::modifier(&mut b.conn, d.id, s).unwrap_err());
        assert_eq!(champ, "regles");
        assert!(m.contains("ne peut pas être enregistré"), "{m}");

        // Remise globale en montant : son équivalent en %.
        let doc = repo::lire(&b.conn, d.id).unwrap();
        let brut = doc.totaux.total_brut_ht;
        let mut avec_remise = doc.clone();
        avec_remise.remise_globale = RemiseGlobale::Montant(brut / 10);
        regles::enregistrer_validation(&mut b.conn, regle("Remise globale", ActionValidation::Avertir, "document.remise >= 10", "Remise globale de {document.remise} %.")).unwrap();
        let c = controles::controler(&b.conn, &avec_remise).unwrap();
        assert!(c.avertissements.contains(&"Remise globale de 10 %.".to_string()), "{:?}", c.avertissements);
    }
}

// ---------------------------------------------------------------------------
// Réponses « Fichier » (étape C7b).
// ---------------------------------------------------------------------------

mod fichiers {
    use super::*;
    use crate::configurateur::fichiers;
    use crate::configurateur::questions::{self, SaisieQuestion};

    /// Question « Plan de pose » (fichier, obligatoire), ajoutée à l'étape « pose » de la fenêtre.
    fn question_plan(conn: &mut Connection) {
        let q = questions::enregistrer(
            conn,
            SaisieQuestion { code: Some("plan".into()), type_question: "fichier".into(), libelle: "Plan de pose".into(), obligatoire: true, imprimer_devis: true, ..Default::default() },
        )
        .unwrap();
        conn.execute(
            "INSERT INTO modeles_etapes_questions (modele_id, etape_id, question_id, ordre)
             SELECT m.id, e.id, ?1, 99 FROM modeles_configuration m JOIN modeles_etapes e ON e.modele_id = m.id
              WHERE m.code = 'FEN-BOIS' AND e.code = 'pose'",
            [q.question.id.unwrap()],
        )
        .unwrap();
    }

    #[test]
    fn reponse_fichier_jointe_et_gardee() {
        let mut b = base();
        question_plan(&mut b.conn);
        let (champ, _) = erreur(
            questions::enregistrer(
                &mut b.conn,
                SaisieQuestion { code: Some("photo".into()), type_question: "fichier".into(), libelle: "Photo".into(), valeur_defaut: Some("x.jpg".into()), ..Default::default() },
            )
            .unwrap_err(),
        );
        assert_eq!(champ, "valeurDefaut", "pas de valeur par défaut pour un fichier");
        let dims = |plan: Value| json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "plan": plan } });
        // Obligatoire et absent, inconnu, mal formé : configuration incomplète.
        for (plan, attendu) in [
            (Value::Null, "plan : Réponse obligatoire."),
            (json!({ "fichier": 999, "nom": "plan.pdf" }), "plan : Fichier joint introuvable"),
            (json!({ "nom": "plan.pdf" }), "plan : Fichier joint illisible"),
        ] {
            let (_, m) = erreur(preparer(&b, b.fenetre, 1_000, Some(dims(plan))).unwrap_err());
            assert!(m.contains(attendu), "{m}");
        }
        // Joint : la ligne le nomme, la copie le liste.
        let dossier = std::env::temp_dir().join(format!("anvaya-plan-{}", std::process::id()));
        std::fs::create_dir_all(&dossier).unwrap();
        std::fs::write(dossier.join("plan.pdf"), b"%PDF-1.7 plan de pose").unwrap();
        let f = fichiers::ajouter(&b.conn, &dossier.join("plan.pdf")).unwrap();
        let p = preparer(&b, b.fenetre, 1_000, Some(dims(json!({ "fichier": f.fichier, "nom": "plan-cuisine.pdf" })))).unwrap();
        assert!(p.ligne.description.as_deref().unwrap().lines().any(|l| l == "Plan de pose : plan-cuisine.pdf"), "{:?}", p.ligne.description);
        let copie = p.ligne.configuration.clone().unwrap();
        assert_eq!(
            copie["fichiers"],
            json!([{ "question": "plan", "libelle": "Plan de pose", "fichier": f.fichier, "nom": "plan-cuisine.pdf", "typeMime": "application/pdf", "taille": 21 }])
        );
        // Enregistré, repris sur la commande ; le nettoyage le garde même ancien.
        let d = repo::creer(&mut b.conn, devis(b.client, a_plat(&p, 0))).unwrap();
        etat(&mut b.conn, d.id, Action::Finaliser).unwrap();
        let c = transferts::transformer(&mut b.conn, d.id, TypeDocument::CommandeClient).unwrap();
        assert_eq!(c.lignes[0].configuration.as_ref().unwrap()["fichiers"][0]["fichier"], json!(f.fichier));
        b.conn.execute("UPDATE fichiers_configuration SET cree_le = '2000-01-01T00:00:00Z'", []).unwrap();
        assert_eq!(fichiers::nettoyer(&b.conn).unwrap(), 0);
        assert!(fichiers::infos(&b.conn, f.fichier).unwrap().is_some());
        let _ = std::fs::remove_dir_all(&dossier);
    }
}

// ---------------------------------------------------------------------------
// Deuxième audit de l'assistant de chiffrage.
// ---------------------------------------------------------------------------

mod audit {
    use super::*;
    use crate::catalogue::regles::{self, ActionPrix, RegleDePrix};

    /// M2 : une ligne déjà transmise au fournisseur garde sa configuration ; sa quantité reste libre.
    #[test]
    fn configuration_commandee_figee() {
        let mut b = base();
        let p = preparer(&b, b.fenetre, 1_000, Some(avec_pose())).unwrap();
        let d = repo::creer(&mut b.conn, devis(b.client, a_plat(&p, 0))).unwrap();
        let fournisseur = crate::fournisseurs::repo::creer(
            &mut b.conn,
            crate::fournisseurs::model::SaisieFournisseur { raison_sociale: Some("Menuiserie du Jura".into()), ..Default::default() },
        )
        .unwrap()
        .id;
        b.conn
            .execute(
                "INSERT INTO documents_achat (type, numero, date, etat, fournisseur_id, fournisseur_code, fournisseur_nom)
                 VALUES ('commande_fournisseur', 'CF-0001', '2026-12-15', 'envoyee', ?1, 'F1', 'Menuiserie du Jura')",
                [fournisseur],
            )
            .unwrap();
        let achat = b.conn.last_insert_rowid();
        b.conn
            .execute(
                "INSERT INTO documents_achat_lignes (document_id, ordre, type, article_id, designation, quantite, ligne_vente_id) VALUES (?1, 1, 'article', ?2, 'Fenêtre', 1000, ?3)",
                [achat, b.fenetre, d.lignes[0].id],
            )
            .unwrap();
        // Autre largeur : refusée.
        let autre = preparer(&b, b.fenetre, 1_000, Some(json!({ "reponses": { "largeur": 1000, "hauteur": 1450, "pose": true } }))).unwrap();
        let mut s = SaisieDocument::depuis(&d);
        s.lignes[0].configuration = autre.ligne.configuration.clone();
        let (champ, m) = erreur(repo::modifier(&mut b.conn, d.id, s).unwrap_err());
        assert_eq!(champ, "lignes.0.configuration");
        assert!(m.contains("déjà transmise au fournisseur (CF-0001)"), "{m}");
        // La quantité change : permis.
        let mut s = SaisieDocument::depuis(&d);
        s.lignes[0].quantite = 2_000;
        assert!(repo::modifier(&mut b.conn, d.id, s).is_ok());
        // Commande annulée : la configuration change de nouveau.
        b.conn.execute("UPDATE documents_achat SET etat = 'annulee' WHERE id = ?1", [achat]).unwrap();
        let d = repo::lire(&b.conn, d.id).unwrap();
        let mut s = SaisieDocument::depuis(&d);
        s.lignes[0].configuration = autre.ligne.configuration.clone();
        assert!(repo::modifier(&mut b.conn, d.id, s).is_ok());
    }

    /// M3 : les unités offertes d'un produit configuré n'ont pas de copie : elles sont celles de
    /// leur ligne (la commande fournisseur lit la configuration de la ligne).
    #[test]
    fn unites_offertes_sans_copie() {
        let mut b = base();
        regles::enregistrer(
            &mut b.conn,
            RegleDePrix {
                id: None,
                nom: "1 fenêtre offerte par 3".into(),
                priorite: 0,
                actif: true,
                condition: Some("article.code = 'FEN-BOIS-SM'".into()),
                action: ActionPrix::QuantiteOfferte,
                expression: Some("floor(quantite / 3)".into()),
                bareme_id: None,
            },
        )
        .unwrap();
        let p = preparer(&b, b.fenetre, 3_000, Some(avec_pose())).unwrap();
        let offerte = p.sous_lignes.iter().find(|s| s.ligne.rattachement == Some(Rattachement::QuantiteOfferte)).expect("unité offerte");
        assert!(offerte.ligne.configuration.is_none());
        // Le devis s'enregistre (la sous-ligne est dispensée de copie) et se commande.
        let d = repo::creer(&mut b.conn, devis(b.client, a_plat(&p, 0))).unwrap();
        etat(&mut b.conn, d.id, Action::Finaliser).unwrap();
        let d = etat(&mut b.conn, d.id, Action::Accepter).unwrap();
        let menuisier = crate::fournisseurs::repo::creer(
            &mut b.conn,
            crate::fournisseurs::model::SaisieFournisseur { raison_sociale: Some("Menuiserie du Jura".into()), ..Default::default() },
        )
        .unwrap()
        .id;
        b.conn.execute("INSERT INTO articles_fournisseurs (article_id, fournisseur_id, prix_achat, principal) VALUES (?1, ?2, 1, 1)", [b.fenetre, menuisier]).unwrap();
        let prop = crate::achats::transferts::proposer_commandes(&b.conn, d.id).unwrap();
        let ligne_offerte = d.lignes.iter().find(|l| l.rattachement == Some(Rattachement::QuantiteOfferte)).unwrap().id;
        let proposee = prop.lignes.iter().find(|l| l.ligne_vente_id == ligne_offerte).expect("unités offertes à commander");
        assert_eq!(proposee.designation, d.lignes[0].designation, "le texte de la configuration de la ligne");
    }

    /// M11 : les avertissements de la configuration suivent la ligne préparée.
    #[test]
    fn avertissements_de_la_configuration_transmis() {
        let b = base();
        let p = preparer(&b, b.fenetre, 1_000, Some(json!({ "reponses": { "largeur": 2000, "hauteur": 1500, "pose": true } }))).unwrap();
        assert!(p.avertissements.iter().any(|a| a == "FEN-BOIS-SM : Au-delà de 2,5 m², prévoir deux poseurs."), "{:?}", p.avertissements);
    }

    fn fournisseur(b: &mut Base) -> i64 {
        crate::fournisseurs::repo::creer(
            &mut b.conn,
            crate::fournisseurs::model::SaisieFournisseur { raison_sociale: Some("Menuiserie du Jura".into()), ..Default::default() },
        )
        .unwrap()
        .id
    }

    /// Troisième audit (2, 7) : commandée au fournisseur depuis le devis, la ligne de la commande
    /// client tirée du devis garde sa configuration ; facturée, aussi.
    #[test]
    fn configuration_figee_par_famille_et_facture() {
        let mut b = base();
        let p = preparer(&b, b.fenetre, 1_000, Some(avec_pose())).unwrap();
        let autre = preparer(&b, b.fenetre, 1_000, Some(json!({ "reponses": { "largeur": 1000, "hauteur": 1450, "pose": true } }))).unwrap();
        let d = repo::creer(&mut b.conn, devis(b.client, a_plat(&p, 0))).unwrap();
        etat(&mut b.conn, d.id, Action::Finaliser).unwrap();
        let c = transferts::transformer(&mut b.conn, d.id, TypeDocument::CommandeClient).unwrap();
        let f = fournisseur(&mut b);
        b.conn
            .execute(
                "INSERT INTO documents_achat (type, numero, date, etat, fournisseur_id, fournisseur_code, fournisseur_nom)
                 VALUES ('commande_fournisseur', 'CF-0002', '2026-12-15', 'envoyee', ?1, 'F1', 'Menuiserie du Jura')",
                [f],
            )
            .unwrap();
        let achat = b.conn.last_insert_rowid();
        b.conn
            .execute(
                "INSERT INTO documents_achat_lignes (document_id, ordre, type, article_id, designation, quantite, ligne_vente_id) VALUES (?1, 1, 'article', ?2, 'Fenêtre', 1000, ?3)",
                [achat, b.fenetre, d.lignes[0].id],
            )
            .unwrap();
        let mut s = SaisieDocument::depuis(&c);
        s.lignes[0].configuration = autre.ligne.configuration.clone();
        let (_, m) = erreur(repo::modifier(&mut b.conn, c.id, s).unwrap_err());
        assert!(m.contains("déjà transmise au fournisseur (CF-0002)"), "{m}");
        // Commande fournisseur annulée, mais commande client facturée (brouillon) : figée aussi.
        b.conn.execute("UPDATE documents_achat SET etat = 'annulee' WHERE id = ?1", [achat]).unwrap();
        transferts::facturer(&mut b.conn, c.id, demande(NatureFacture::Standard)).unwrap();
        let c = repo::lire(&b.conn, c.id).unwrap();
        let mut s = SaisieDocument::depuis(&c);
        s.lignes[0].configuration = autre.ligne.configuration.clone();
        let (_, m) = erreur(repo::modifier(&mut b.conn, c.id, s).unwrap_err());
        assert!(m.contains("déjà facturée"), "{m}");
    }

    /// Troisième audit (3) : une ligne configurée « sur demande » à 0 € garde l'avertissement.
    #[test]
    fn configuration_sur_demande_signalee() {
        let mut b = base();
        let p = preparer(&b, b.fenetre, 1_000, Some(avec_pose())).unwrap();
        let mut lignes = a_plat(&p, 0);
        lignes[0].prix_unitaire = 0;
        if let Some(c) = lignes[0].configuration.as_mut() {
            c["surDemande"] = json!(true);
        }
        let d = repo::creer(&mut b.conn, devis(b.client, lignes)).unwrap();
        assert!(d.avertissements.iter().any(|a| a == "Ligne 1 : prix sur demande, à indiquer."), "{:?}", d.avertissements);
    }

    /// Troisième audit (16) : la copie porte une description pour le fabricant, avec toutes les
    /// réponses (imprimées ou non) ; la commande fournisseur la reprend.
    #[test]
    fn description_pour_le_fabricant() {
        let mut b = base();
        b.conn.execute("UPDATE questions SET imprimer_devis = 0 WHERE code = 'poignee'", []).unwrap();
        let p = preparer(&b, b.fenetre, 1_000, Some(json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "poignee": "cle" } }))).unwrap();
        assert!(!p.ligne.description.as_deref().unwrap_or_default().contains("Poignée"), "pas imprimée pour le client");
        let fab: Vec<String> = serde_json::from_value(p.ligne.configuration.as_ref().unwrap()["descriptionFabrication"].clone()).unwrap();
        assert!(fab.iter().any(|l| l.starts_with("Poignée")), "{fab:?}");
        let d = repo::creer(&mut b.conn, devis(b.client, a_plat(&p, 0))).unwrap();
        etat(&mut b.conn, d.id, Action::Finaliser).unwrap();
        let d = etat(&mut b.conn, d.id, Action::Accepter).unwrap();
        let f = fournisseur(&mut b);
        b.conn.execute("INSERT INTO articles_fournisseurs (article_id, fournisseur_id, prix_achat, principal) VALUES (?1, ?2, 1, 1)", [b.fenetre, f]).unwrap();
        let prop = crate::achats::transferts::proposer_commandes(&b.conn, d.id).unwrap();
        let choix = vec![crate::achats::model::ChoixCommande { ligne_vente_id: prop.lignes[0].ligne_vente_id, article_id: b.fenetre, fournisseur_id: f, quantite: 1_000 }];
        let cf = crate::achats::transferts::creer_commandes(
            &mut b.conn,
            crate::achats::model::DemandeCommandes { document_vente_id: d.id, lieu_livraison: crate::achats::LieuLivraison::Entreprise, date_livraison: None, lignes: choix },
        )
        .unwrap();
        let a = crate::achats::repo::lire(&b.conn, cf[0].id).unwrap();
        assert!(a.lignes[0].description.as_deref().is_some_and(|x| x.contains("Poignée")), "{:?}", a.lignes[0].description);
    }
}
