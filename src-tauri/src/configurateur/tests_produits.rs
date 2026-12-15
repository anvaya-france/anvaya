//! Tests de l'étape G1 : un configurateur pour tout produit. Exemples « PC assemblé » (prix des
//! articles, quantités, compatibilité par les propriétés) et « Vélo sur mesure » ; réponses
//! tirées d'une famille ; contrôles des formules ; partage au format 2.

use rusqlite::Connection;
use serde_json::{json, Value};

use super::etat::SaisieConfiguration;
use super::exemple::{self, Exemple};
use super::partage;
use super::questions::{self, ModePrixReponse, PrixReponse, SaisieQuestion, SaisieReponse};
use super::{evaluer, DemandeConfiguration, EtatConfiguration, QuestionEtat};
use crate::catalogue::model::{SaisieArticle, SaisieProprieteArticle};
use crate::catalogue::{repo, ModePrix, Nature};
use crate::db::ouvrir_en_memoire;
use crate::error::{AppError, Resultat};

fn neuve() -> Connection {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    conn
}

fn avec(e: Exemple) -> (Connection, i64) {
    let mut conn = neuve();
    let bilan = exemple::installer_exemple(&mut conn, e).unwrap();
    (conn, bilan.article_id)
}

fn essai(conn: &Connection, article_id: i64, saisie: Value) -> EtatConfiguration {
    let demande = DemandeConfiguration { article_id, saisie: serde_json::from_value::<SaisieConfiguration>(saisie).unwrap(), ..Default::default() };
    evaluer(conn, &demande).unwrap()
}

fn question<'a>(e: &'a EtatConfiguration, chemin: &str) -> &'a QuestionEtat {
    e.etapes
        .iter()
        .flat_map(|x| x.questions.iter())
        .find(|q| q.chemin == chemin)
        .unwrap_or_else(|| panic!("question {chemin} absente"))
}

/// Codes des réponses proposées (non grisées).
fn proposees(e: &EtatConfiguration, chemin: &str) -> Vec<String> {
    question(e, chemin).reponses.iter().filter(|r| r.disponible).map(|r| r.code.clone()).collect()
}

fn erreur<'a>(e: &'a EtatConfiguration, chemin: &str) -> Option<&'a str> {
    e.erreurs.iter().find(|x| x.chemin == chemin).map(|x| x.message.as_str())
}

fn champ<T: std::fmt::Debug>(r: Resultat<T>) -> (String, String) {
    match r {
        Err(AppError::Validation { champ, message } | AppError::Doublon { champ, message }) => (champ, message),
        autre => panic!("erreur attendue, obtenu {autre:?}"),
    }
}

fn eur(e: f64) -> i64 {
    (e * 10_000.0).round() as i64
}

fn id(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn article(conn: &mut Connection, code: &str, famille: &str, prix: &str, proprietes: &[(&str, &str)]) -> i64 {
    let tx = conn.transaction().unwrap();
    let mut valeurs = Vec::new();
    for (p, v) in proprietes {
        let pid: i64 = tx.query_row("SELECT id FROM proprietes WHERE code = ?1", [p], |r| r.get(0)).unwrap();
        valeurs.push(SaisieProprieteArticle { propriete_id: Some(pid), valeur: Some(v.to_string()), valeur_id: None });
    }
    let a = repo::creer_dans(
        &tx,
        SaisieArticle {
            code: Some(code.into()),
            designation: Some(format!("Article {code}")),
            nature: Nature::Fourniture,
            famille_id: Some(tx.query_row("SELECT id FROM familles_articles WHERE code = ?1", [famille], |r| r.get(0)).unwrap()),
            unite_id: Some(tx.query_row("SELECT id FROM unites WHERE code = 'u'", [], |r| r.get(0)).unwrap()),
            taux_tva_id: Some(tx.query_row("SELECT id FROM taux_tva WHERE taux = 2000 AND actif = 1 LIMIT 1", [], |r| r.get(0)).unwrap()),
            prix_achat: Some(eur(1.0)),
            mode_prix: Some(ModePrix::Fixe),
            prix_vente: Some(crate::commun::calcul::vers_unites(prix, 4).unwrap()),
            proprietes: valeurs,
            ..Default::default()
        },
    )
    .unwrap();
    tx.commit().unwrap();
    a
}

fn question_par_code(conn: &Connection, code: &str) -> SaisieQuestion {
    let qid: i64 = conn.query_row("SELECT id FROM questions WHERE code = ?1", [code], |r| r.get(0)).unwrap();
    questions::lire(conn, qid).unwrap().question
}

#[test]
fn pc_assemble() {
    let (conn, pc) = avec(Exemple::Pc);
    // Par défaut : montage 89 € + Ryzen 5 219 € + B650M 149 € + 2 × DDR5 16 Go 52 € + SSD 1 To
    // 72 € + 750 W 109 € + moyen tour 89 € (graphique intégré, sans système).
    let e = essai(&conn, pc, json!({}));
    assert!(e.complet && e.anomalies.is_empty(), "{:?} {:?} {:?}", e.erreurs, e.blocages, e.anomalies);
    assert_eq!((e.prix.base, e.prix.prix_unitaire), (Some(eur(89.0)), eur(831.0)));
    assert!(e.prix.options.iter().any(|o| o.libelle == "Mémoire : Barrette DDR5 16 Go × 2" && o.montant == eur(104.0)), "{:?}", e.prix.options);
    assert!(e.nomenclature.iter().any(|l| l.code == "RAM-D5-16" && l.quantite == 2000), "{:?}", e.nomenclature);
    assert_eq!(question(&e, "memoire").reponses.iter().find(|r| r.code == "ram-d5-16").unwrap().quantite, Some(2.0));
    assert_eq!(question(&e, "processeur").reponses.iter().find(|r| r.code == "cpu-r7-7800x3d").unwrap().surcout, Some(eur(409.0)));
    assert_eq!(e.texte, "PC sur mesure : Processeur AMD Ryzen 5 7600, 2 × Barrette DDR5 16 Go, SSD NVMe 1 To, Graphique intégré au processeur");
    // Compatibilité : socket, type de mémoire, format.
    assert_eq!(proposees(&e, "carte_mere"), ["cm-b650m", "cm-x670e"]);
    assert_eq!(proposees(&e, "memoire"), ["ram-d5-16", "ram-d5-32"]);
    assert_eq!(proposees(&e, "boitier"), ["boi-compact", "boi-moyen", "boi-silence"], "carte micro-ATX : tous les boîtiers");

    // Un processeur Intel sans graphique : la carte mère AM5 et le graphique intégré sont retirés.
    let e = essai(&conn, pc, json!({ "reponses": { "processeur": "cpu-i5-14400f", "carte_mere": "cm-b650m" } }));
    assert_eq!(proposees(&e, "carte_mere"), ["cm-b760m-d4", "cm-z790"]);
    assert!(erreur(&e, "carte_mere").is_some() && erreur(&e, "carte_graphique").is_some(), "{:?}", e.erreurs);
    assert!(e.notices.iter().any(|n| n.contains("Carte mère")), "{:?}", e.notices);
    assert!(!proposees(&e, "carte_graphique").contains(&"integre".to_string()));

    // Grosse carte graphique : l'alimentation de 550 W n'est plus proposée (125 + 320 + 150 W).
    let e = essai(
        &conn,
        pc,
        json!({ "reponses": { "processeur": "cpu-i7-14700k", "carte_mere": "cm-z790", "carte_graphique": "gpu-4080s", "alimentation": "alim-550" } }),
    );
    assert_eq!(proposees(&e, "alimentation"), ["alim-750", "alim-1000"]);
    assert_eq!(question(&e, "alimentation").valeur, json!("alim-750"), "choix retiré : la réponse par défaut revient");
    assert!(e.notices.iter().any(|n| n.contains("Alimentation")), "{:?}", e.notices);
    assert_eq!(proposees(&e, "boitier"), ["boi-moyen", "boi-silence"], "carte ATX : pas de boîtier compact");
    // Règle : la 4080 Super ne tient pas dans le boîtier compact.
    let e = essai(&conn, pc, json!({ "reponses": { "carte_graphique": "gpu-4080s", "boitier": "boi-compact" } }));
    assert!(e.blocages.iter().any(|b| b.contains("boîtier compact")), "{:?}", e.blocages);

    // Le prix suit le catalogue ; un article archivé n'est plus proposé.
    conn.execute("UPDATE articles SET prix_vente = ?1 WHERE code = 'CPU-R5-7600'", [eur(199.0)]).unwrap();
    conn.execute("UPDATE articles SET statut = 'archive' WHERE code = 'SSD-4T'", []).unwrap();
    let e = essai(&conn, pc, json!({}));
    assert_eq!(e.prix.prix_unitaire, eur(811.0));
    assert_eq!(question(&e, "stockage").reponses.iter().map(|r| r.code.as_str()).collect::<Vec<_>>(), ["ssd-1t", "ssd-2t"]);
}

#[test]
fn velo_sur_mesure() {
    let (conn, velo) = avec(Exemple::Velo);
    // Base 890 € (cadre aluminium, noir de série) + Shimano 105 690 € + roues aluminium 240 €.
    let e = essai(&conn, velo, json!({}));
    assert!(e.complet && e.anomalies.is_empty(), "{:?} {:?} {:?}", e.erreurs, e.blocages, e.anomalies);
    assert_eq!(e.prix.prix_unitaire, eur(1820.0));
    assert_eq!((question(&e, "taille_cadre").valeur.clone(), question(&e, "taille_cadre").fixee_par.is_some()), (json!("m"), true));
    assert_eq!(proposees(&e, "transmission"), ["tra-105", "tra-ultegra"]);
    let bleu = question(&e, "couleur").reponses.iter().find(|r| r.code == "bleu").unwrap();
    assert_eq!(bleu.surcout, Some(eur(60.0)));
    assert!(matches!(&bleu.visuel, Some(super::dessin::Visuel::Couleur { couleur }) if couleur == "#1e3a5f"));
    assert_eq!(e.delai_jours, 14);

    // En ville : moyeu Nexus et roues renforcées ; la Shimano 105 est retirée.
    let e = essai(&conn, velo, json!({ "reponses": { "usage": "ville", "taille_cycliste": 192, "transmission": "tra-105" } }));
    assert_eq!(proposees(&e, "transmission"), ["tra-nexus"]);
    assert!(erreur(&e, "transmission").is_some());
    assert_eq!(question(&e, "taille_cadre").valeur, json!("xl"));
    assert!(e.avertissements.iter().any(|a| a.contains("éclairage")), "{:?}", e.avertissements);

    // Carbone, bleu, accessoires : prix et délai ; carbone + porte-bagages bloqué.
    let e = essai(&conn, velo, json!({ "reponses": { "cadre": "carbone", "couleur": "bleu", "accessoires": ["acc-eclairage", "acc-bequille"] } }));
    assert_eq!(e.prix.prix_unitaire, eur(1820.0 + 900.0 + 60.0 + 65.0 + 19.0));
    assert_eq!(e.delai_jours, 28);
    let e = essai(&conn, velo, json!({ "reponses": { "cadre": "carbone", "accessoires": ["acc-porte"] } }));
    assert!(e.blocages.iter().any(|b| b.contains("porte-bagages")), "{:?}", e.blocages);
}

#[test]
fn reponses_d_une_famille_et_controles() {
    let (mut conn, pc) = avec(Exemple::Pc);
    let famille = id(&conn, "SELECT id FROM familles_articles WHERE code = 'INFO_SSD'");

    // Une question tirée d'une famille : une réponse par article, au prix de l'article.
    let fiche = questions::enregistrer(
        &mut conn,
        SaisieQuestion {
            libelle: "Second disque".into(),
            code: Some("second_disque".into()),
            type_question: "choix_unique".into(),
            famille_id: Some(famille),
            imprimer_devis: true,
            ..Default::default()
        },
    )
    .unwrap();
    let q = &fiche.question;
    assert_eq!(q.reponses.iter().map(|r| r.code.clone().unwrap()).collect::<Vec<_>>(), ["ssd-1t", "ssd-2t", "ssd-4t"]);
    assert!(q.reponses.iter().all(|r| r.prix.mode == ModePrixReponse::Article && r.article_id.is_some()));
    assert!(fiche.remarques.iter().any(|r| r.contains("3 réponse(s) ajoutée(s) depuis la famille « Stockage »")), "{:?}", fiche.remarques);

    // Un nouvel article de la famille : ajouté à l'enregistrement suivant ; les retouches restent.
    article(&mut conn, "SSD-8T", "INFO_SSD", "549", &[]);
    conn.execute("UPDATE articles SET statut = 'archive' WHERE code = 'SSD-2T'", []).unwrap();
    let mut s = fiche.question.clone();
    s.reponses[0].libelle = "Disque rapide 1 To".into();
    let fiche = questions::enregistrer(&mut conn, s).unwrap();
    let libelles: Vec<&str> = fiche.question.reponses.iter().map(|r| r.libelle.as_str()).collect();
    assert_eq!(libelles, ["Disque rapide 1 To", "SSD NVMe 2 To", "SSD NVMe 4 To", "Article SSD-8T"]);
    assert!(fiche.remarques.iter().any(|r| r.contains("1 réponse(s) ajoutée(s)")), "{:?}", fiche.remarques);
    assert!(fiche.remarques.iter().any(|r| r.contains("« SSD NVMe 2 To »")), "{:?}", fiche.remarques);

    // Contrôles : reponse. ailleurs que dans les filtres, propriété inconnue, quantité, prix de
    // l'article sans article, famille sur une question qui n'est pas un choix.
    let base = || SaisieQuestion {
        libelle: "Essai".into(),
        type_question: "choix_unique".into(),
        imprimer_devis: true,
        reponses: vec![SaisieReponse { libelle: "Un".into(), ..Default::default() }, SaisieReponse { libelle: "Deux".into(), ..Default::default() }],
        ..Default::default()
    };
    let mut s = base();
    s.visible_si = Some("reponse.socket = 'am5'".into());
    assert_eq!(champ(questions::enregistrer(&mut conn, s)).0, "visibleSi");
    let mut s = base();
    s.reponses_si = Some("reponse.couleur_inconnue = 'x'".into());
    let (c, m) = champ(questions::enregistrer(&mut conn, s));
    assert_eq!(c, "reponsesSi", "{m}");
    let mut s = base();
    s.reponses_si = Some("reponse.socket = processeur.socket".into());
    s.reponses[0].disponible_si = Some("reponse.consommation < 100".into());
    s.reponses[1].quantite = Some("'deux'".into());
    assert_eq!(champ(questions::enregistrer(&mut conn, s)).0, "reponses.1.quantite");
    let mut s = base();
    s.reponses[1].prix = PrixReponse { mode: ModePrixReponse::Article, prix: None, formule: None };
    assert_eq!(champ(questions::enregistrer(&mut conn, s)).0, "reponses.1.prix");
    let mut s = base();
    s.type_question = "nombre".into();
    s.reponses.clear();
    s.famille_id = Some(famille);
    assert_eq!(champ(questions::enregistrer(&mut conn, s)).0, "familleId");
    assert!(crate::expression::refus_code("reponse").is_some(), "mot réservé");

    // 200 cartes mères de plus dans la famille : la compatibilité reste rapide.
    for i in 0..200 {
        let socket = if i % 2 == 0 { "am5" } else { "lga1700" };
        article(&mut conn, &format!("CM-ESSAI-{i:03}"), "INFO_CM", "100", &[("socket", socket), ("type_memoire", "ddr5"), ("format_carte", "atx")]);
    }
    let carte_mere = question_par_code(&conn, "carte_mere");
    let fiche = questions::enregistrer(&mut conn, carte_mere).unwrap();
    assert_eq!(fiche.question.reponses.len(), 204);
    let depart = std::time::Instant::now();
    let e = essai(&conn, pc, json!({}));
    let duree = depart.elapsed();
    assert!(duree.as_millis() < 1500, "évaluation trop lente : {duree:?}");
    assert_eq!(proposees(&e, "carte_mere").len(), 102);
    assert!(e.complet, "{:?}", e.erreurs);
}

#[test]
fn partage_au_format_2() {
    let (conn, _) = avec(Exemple::Pc);
    let modele = id(&conn, "SELECT id FROM modeles_configuration WHERE code = 'PC'");
    let f = partage::exporter(&conn, modele).unwrap();
    assert_eq!(f.version, partage::VERSION, "exporté au format courant (3 depuis l'étape U3), les champs du format 2 compris");
    assert!(f.proprietes.iter().any(|p| p.code == "socket" && p.type_donnee == "liste" && p.valeurs.len() == 2));
    let cpu = f.articles.iter().find(|a| a.code == "CPU-I5-14400F").unwrap();
    assert_eq!((cpu.proprietes.get("socket").map(String::as_str), cpu.proprietes.get("graphique_integre").map(String::as_str)), (Some("lga1700"), Some("false")));
    let q = f.questions.iter().find(|q| q.code == "carte_mere").unwrap();
    assert_eq!((q.famille.as_deref(), q.reponses_si.as_deref()), (Some("INFO_CM"), Some("reponse.socket = processeur.socket")));
    let ram = f.questions.iter().find(|q| q.code == "memoire").unwrap();
    assert!(ram.reponses.iter().all(|r| r.prix_article && r.quantite.as_deref() == Some("nombre_barrettes")));
    assert_eq!(f.familles.first().map(|x| (x.code.as_str(), x.parent.is_none())), Some(("INFO", true)), "parentes d'abord");
    let texte = serde_json::to_string_pretty(&f).unwrap();
    let relu = partage::lire_json(&texte).unwrap();

    // Dans une base neuve : même prix, même compatibilité.
    let mut autre = neuve();
    let tx = autre.transaction().unwrap();
    let b = partage::importer_dans(&tx, &relu).unwrap();
    tx.commit().unwrap();
    let e = essai(&autre, b.produit_ids[0], json!({}));
    assert_eq!(e.prix.prix_unitaire, eur(831.0));
    assert_eq!(proposees(&e, "carte_mere"), ["cm-b650m", "cm-x670e"]);
    assert!(b.crees.contains(&"propriété « socket »".to_string()), "{:?}", b.crees);

    // Une propriété d'un autre type ici : refusé, la différence listée, rien de créé.
    let mut c = neuve();
    c.execute(
        "INSERT INTO proprietes (catalogue_id, code, nom, type_donnee) VALUES ((SELECT id FROM catalogues WHERE type = 'propre'), 'socket', 'Socket', 'nombre')",
        [],
    )
    .unwrap();
    let avant = id(&c, "SELECT count(*) FROM articles");
    let tx = c.transaction().unwrap();
    let (_, m) = champ(partage::importer_dans(&tx, &relu));
    drop(tx);
    assert!(m.contains("propriété socket : type nombre ici, liste dans le fichier"), "{m}");
    assert_eq!(id(&c, "SELECT count(*) FROM articles"), avant);
    // Le format 1 se lit toujours (la fenêtre de l'exemple).
    assert!(exemple::lister(&c).unwrap().iter().any(|x| x.exemple == Exemple::Fenetre));
}
