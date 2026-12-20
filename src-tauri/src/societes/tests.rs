use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::*;
use crate::db::Db;
use crate::sauvegarde::{lister_sauvegardes, sauvegarde_de_fermeture, sauvegarder_vers};

struct DossierTemp(PathBuf);

impl DossierTemp {
    fn new(nom: &str) -> Self {
        let d = std::env::temp_dir().join(format!("anvaya-societes-{}-{nom}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Self(d)
    }

    fn emplacements(&self) -> Emplacements {
        Emplacements { dossier_donnees: self.0.join("donnees"), documents: self.0.join("Documents").join("anvaya") }
    }
}

impl Drop for DossierTemp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn principale(e: &Emplacements, registre: &Registre) -> SocieteOuverte {
    e.societe(registre.entree(PRINCIPALE).unwrap())
}

fn nb_clients(conn: &Connection) -> i64 {
    conn.query_row("SELECT count(*) FROM clients", [], |r| r.get(0)).unwrap()
}

fn ajouter_client(conn: &Connection, nom: &str) {
    conn.execute("INSERT INTO clients (code, type, nom, compte_collectif) VALUES (?1, 'particulier', ?1, '411')", [nom]).unwrap();
}

fn origines(dossier: &Path) -> Vec<&'static str> {
    lister_sauvegardes(dossier).into_iter().map(|s| s.origine).collect()
}

#[test]
fn registre_au_premier_lancement_puis_relu() {
    let d = DossierTemp::new("registre");
    let e = d.emplacements();
    // Sans registre (installation neuve ou mise à jour) : la principale seule, `anvaya.db` à la racine.
    let mut registre = Registre::charger(&e.dossier_donnees);
    assert_eq!(registre, Registre::default());
    assert_eq!(e.chemin_base(registre.entree(PRINCIPALE).unwrap()), e.dossier_donnees.join("anvaya.db"));

    let conn = ouvrir_base(&principale(&e, &registre), true).unwrap();
    conn.execute("UPDATE societe SET raison_sociale = 'Atelier du Chêne', forme_juridique = 'EI', siret = '73282932000074', configuree = 1 WHERE id = 1", [])
        .unwrap();
    noter_ouverture(&mut registre, PRINCIPALE, &conn);
    registre.enregistrer(&e.dossier_donnees).unwrap();
    assert!(!e.dossier_donnees.join("societes.json.tmp").exists(), "écrit d'un coup");

    let relu = Registre::charger(&e.dossier_donnees);
    assert_eq!(relu, registre);
    let p = relu.entree(PRINCIPALE).unwrap();
    assert_eq!((p.nom.as_str(), p.siren.as_deref()), ("Atelier du Chêne EI", Some("732829320")));
    assert!(p.ouverte_le.is_some());
}

#[test]
fn logo_des_autres_societes_dans_la_liste() {
    let d = DossierTemp::new("logo");
    let e = d.emplacements();
    let mut registre = Registre::charger(&e.dossier_donnees);
    let conn = ouvrir_base(&principale(&e, &registre), true).unwrap();
    let deux = creer_vide(&e, &mut registre, "Menuiserie Deux").unwrap();
    let base_deux = Connection::open(e.chemin_base(&deux)).unwrap();
    base_deux.execute("UPDATE societe SET logo = x'89504E47', logo_type = 'image/png' WHERE id = 1", []).unwrap();
    drop(base_deux);

    // Une autre société : son logo lu dans sa base (lecture seule).
    let autre = commands::info(&e, &deux, None);
    assert_eq!(autre.logo.as_deref(), Some("data:image/png;base64,iVBORw=="));
    // L'ouverte : lu dans sa connexion ; sans logo, rien.
    assert_eq!(commands::info(&e, registre.entree(PRINCIPALE).unwrap(), Some(&conn)).logo, None);
    // Base introuvable : ni erreur ni logo.
    fs::remove_file(e.chemin_base(&deux)).unwrap();
    let perdue = commands::info(&e, &deux, None);
    assert!(perdue.introuvable && perdue.logo.is_none());
}

#[test]
fn creer_ajouter_retirer() {
    let d = DossierTemp::new("creer");
    let e = d.emplacements();
    let mut registre = Registre::charger(&e.dossier_donnees);
    let conn = ouvrir_base(&principale(&e, &registre), true).unwrap();
    ajouter_client(&conn, "Dupont");

    assert!(creer_vide(&e, &mut registre, "  ").is_err(), "un nom est demandé");
    let deux = creer_vide(&e, &mut registre, "Menuiserie Deux").unwrap();
    assert_eq!(deux.base, format!("Societes/{}/anvaya.db", deux.id));
    assert_eq!(deux.id.len(), 8);
    let base = e.chemin_base(&deux);
    assert!(base.is_file());
    let neuve = Connection::open(&base).unwrap();
    assert_eq!(neuve.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).unwrap(), db::version_schema());
    assert_eq!(nb_clients(&neuve), 0, "vide");
    let (nom, configuree): (String, bool) =
        neuve.query_row("SELECT raison_sociale, configuree FROM societe", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!((nom.as_str(), configuree), ("Menuiserie Deux", false), "le nom pré-rempli, l'assistant demandera le reste");
    drop(neuve);
    let s2 = e.societe(&deux);
    assert_eq!(s2.dossier_documents, e.documents.join("Menuiserie Deux"));
    assert_eq!(s2.dossier_sauvegardes, base.parent().unwrap().join("Sauvegardes"));
    assert_eq!(s2.nom_dossier_drive, "anvaya - Sauvegardes - Menuiserie Deux");
    assert_eq!(principale(&e, &registre).nom_dossier_drive, "anvaya - Sauvegardes", "la principale garde son dossier Drive");

    // Un homonyme : un autre dossier de documents.
    fs::create_dir_all(e.documents.join("Menuiserie Deux")).unwrap();
    let homonyme = creer_vide(&e, &mut registre, "Menuiserie Deux").unwrap();
    assert_ne!(e.societe(&homonyme).dossier_documents, s2.dossier_documents);

    // Depuis une sauvegarde : vérifiée, copiée, son nom lu dedans.
    conn.execute("UPDATE societe SET raison_sociale = 'Atelier du Chêne' WHERE id = 1", []).unwrap();
    let copie = d.0.join("atelier.sqlite");
    sauvegarder_vers(&conn, &copie).unwrap();
    let ajoutee = ajouter_depuis_sauvegarde(&e, &mut registre, &copie).unwrap();
    assert_eq!(ajoutee.nom, "Atelier du Chêne");
    assert_eq!(nb_clients(&Connection::open(e.chemin_base(&ajoutee)).unwrap()), 1);
    let texte = d.0.join("notes.sqlite");
    fs::write(&texte, "pas une base").unwrap();
    let avant = fs::read_dir(e.dossier_donnees.join("Societes")).unwrap().count();
    assert!(ajouter_depuis_sauvegarde(&e, &mut registre, &texte).is_err());
    assert_eq!(fs::read_dir(e.dossier_donnees.join("Societes")).unwrap().count(), avant, "aucun dossier laissé");
    assert_eq!(registre.societes.len(), 4);

    // Retirer : jamais l'ouverte ni la principale ; le dossier est mis de côté, rien n'est supprimé.
    assert!(retirer(&e, &mut registre, &deux.id, &deux.id).is_err());
    assert!(retirer(&e, &mut registre, PRINCIPALE, &deux.id).is_err());
    let destination = retirer(&e, &mut registre, &deux.id, PRINCIPALE).unwrap().unwrap();
    assert!(destination.join("anvaya.db").is_file());
    assert!(destination.starts_with(e.dossier_donnees.join("Societes").join("Retirees")));
    assert!(!base.exists());
    assert!(registre.entree(&deux.id).is_none());
    // Remise dans la liste depuis sa base mise de côté.
    let revenue = ajouter_depuis_sauvegarde(&e, &mut registre, &destination.join("anvaya.db")).unwrap();
    assert_eq!(revenue.nom, "Menuiserie Deux");
    assert_ne!(revenue.id, deux.id);
}

#[test]
fn registre_illisible_refait_et_base_introuvable() {
    let d = DossierTemp::new("illisible");
    let e = d.emplacements();
    let mut registre = Registre::charger(&e.dossier_donnees);
    drop(ouvrir_base(&principale(&e, &registre), true).unwrap());
    let deux = creer_vide(&e, &mut registre, "Société Deux").unwrap();
    registre.derniere = deux.id.clone();
    registre.enregistrer(&e.dossier_donnees).unwrap();

    // La dernière ouverte au démarrage.
    let (entree, avertissement) = societe_de_demarrage(&e, &Registre::charger(&e.dossier_donnees));
    assert_eq!((entree.id.as_str(), avertissement), (deux.id.as_str(), None));

    // Registre abîmé : mis de côté et refait depuis les dossiers (les retirées n'y reviennent pas).
    fs::create_dir_all(e.dossier_donnees.join("Societes").join("Retirees")).unwrap();
    fs::write(e.dossier_donnees.join("societes.json"), "{ pas du json").unwrap();
    let refait = Registre::charger(&e.dossier_donnees);
    assert!(e.dossier_donnees.join("societes.json.illisible").is_file());
    let ids: Vec<&str> = refait.societes.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, [PRINCIPALE, deux.id.as_str()]);
    assert_eq!(refait.entree(&deux.id).unwrap().nom, "Société Deux");
    assert_eq!(refait.derniere, PRINCIPALE);

    // Base de la dernière disparue : la principale, avec un avertissement.
    fs::remove_file(e.chemin_base(&deux)).unwrap();
    let (entree, avertissement) = societe_de_demarrage(&e, &registre);
    assert_eq!(entree.id, PRINCIPALE);
    assert!(avertissement.unwrap().contains("« Société Deux » est introuvable"));
}

#[test]
fn changer_de_societe() {
    let d = DossierTemp::new("changer");
    let e = d.emplacements();
    let mut registre = Registre::charger(&e.dossier_donnees);
    let p = principale(&e, &registre);
    let conn = ouvrir_base(&p, true).unwrap();
    let deux = e.societe(&creer_vide(&e, &mut registre, "Société Deux").unwrap());
    let db = Db::new(conn, Courante::new(p.clone()));
    let changer = |cible: &SocieteOuverte| db.changer(cible.clone(), |s| ouvrir_base(s, false), sauvegarde_de_fermeture);

    // Pas de changement pendant une opération hors du verrou (envoi, appel réseau).
    ajouter_client(&db.connexion().unwrap(), "Dupont");
    let operation = db.operation();
    assert!(changer(&deux).unwrap_err().to_string().contains("opération est en cours"));
    assert_eq!(db.societe().id, PRINCIPALE);
    drop(operation);

    // La principale a changé : sauvegarde de fermeture dans son dossier, puis l'autre base.
    changer(&deux).unwrap();
    assert_eq!(db.societe().id, deux.id);
    assert_eq!(db.courante().chemin_base(), deux.chemin_base);
    assert_eq!(nb_clients(&db.connexion().unwrap()), 0);
    assert_eq!(origines(&p.dossier_sauvegardes), ["automatique"]);

    // Rien de changé dans la deuxième : pas de sauvegarde en la quittant ; la principale est intacte.
    changer(&p).unwrap();
    assert_eq!(nb_clients(&db.connexion().unwrap()), 1);
    assert!(origines(&deux.dossier_sauvegardes).is_empty());
    assert!(!db.connexion().unwrap().modifiee());

    // Une base introuvable ne s'ouvre pas : on reste où l'on est.
    let fantome = SocieteOuverte { chemin_base: d.0.join("absent").join("x").join("anvaya.db"), ..deux.clone() };
    assert!(db.changer(fantome, |_| Err(crate::error::AppError::base("introuvable")), |_, _| {}).is_err());
    assert_eq!(db.societe().id, PRINCIPALE);
}

#[test]
fn copie_avant_mise_a_jour_dans_le_dossier_de_la_societe() {
    let d = DossierTemp::new("migration");
    let e = d.emplacements();
    let mut registre = Registre::charger(&e.dossier_donnees);
    let deux = e.societe(&creer_vide(&e, &mut registre, "Société Deux").unwrap());
    // Sa base remplacée par une base en version 1 (venue d'une ancienne version).
    fs::remove_file(&deux.chemin_base).unwrap();
    {
        let conn = Connection::open(&deux.chemin_base).unwrap();
        conn.execute_batch(include_str!("../../migrations/0001_clients.sql")).unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
    }
    let conn = ouvrir_base(&deux, true).unwrap();
    assert!(!db::migration_en_attente(&conn).unwrap());
    let mut faites = origines(&deux.dossier_sauvegardes);
    faites.sort();
    assert_eq!(faites, ["automatique", "avant_mise_a_jour"]);
    assert!(!e.dossier_donnees.join("Sauvegardes").exists(), "rien dans le dossier de la principale");
}

#[test]
fn secrets_par_societe_et_cle_gemini_partagee() {
    crate::email::coffre::pour_les_tests();
    let d = DossierTemp::new("secrets");
    let e = d.emplacements();
    let mut registre = Registre::charger(&e.dossier_donnees);
    let p = principale(&e, &registre);
    let deux = e.societe(&creer_vide(&e, &mut registre, "Société Deux").unwrap());

    // SMTP, Super PDP, Google Drive : une clé par base.
    assert_ne!(crate::email::coffre::cle("smtp.exemple.fr", "moi", &p.chemin_base), crate::email::coffre::cle("smtp.exemple.fr", "moi", &deux.chemin_base));
    assert_ne!(crate::pdp::parametres::cle_coffre_secret(&p.chemin_base), crate::pdp::parametres::cle_coffre_secret(&deux.chemin_base));
    assert_ne!(crate::sauvegarde::gdrive::coffre::cle_coffre(&p.chemin_base), crate::sauvegarde::gdrive::coffre::cle_coffre(&deux.chemin_base));

    // Gemini : l'ancienne clé de la base principale devient la clé partagée du dossier des données.
    let ancienne = format!("gemini#{}", &crate::impression::fichiers::empreinte(p.chemin_base.to_string_lossy().as_bytes())[..8]);
    crate::email::coffre::ecrire(&ancienne, "AIzaAncienneCleTresLongue").unwrap();
    crate::clippy::parametres::reprendre_ancienne_cle(&e.dossier_donnees, &p.chemin_base);
    assert_eq!(crate::clippy::parametres::lire_cle_api(&e.dossier_donnees).unwrap().as_deref(), Some("AIzaAncienneCleTresLongue"));
    assert!(crate::email::coffre::lire(&ancienne).unwrap().is_none(), "l'ancienne est retirée");
    // Une seconde fois : rien ne change (la clé partagée existe).
    crate::email::coffre::ecrire(&ancienne, "AutreCle1234567890").unwrap();
    crate::clippy::parametres::reprendre_ancienne_cle(&e.dossier_donnees, &p.chemin_base);
    assert_eq!(crate::clippy::parametres::lire_cle_api(&e.dossier_donnees).unwrap().as_deref(), Some("AIzaAncienneCleTresLongue"));
    let _ = crate::email::coffre::effacer(&ancienne);
    let _ = crate::email::coffre::effacer(&crate::clippy::parametres::cle_coffre(&e.dossier_donnees));
}

// ---------------------------------------------------------------------------
// Copie du catalogue et des réglages (14B)
// ---------------------------------------------------------------------------

fn compter(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn chaque_table_est_classee() {
    let conn = db::ouvrir_en_memoire();
    assert_eq!(copie::tables_non_classees(&conn, "main").unwrap(), Vec::<String>::new(), "une table du schéma n'est pas classée");
    for (table, _) in copie::TABLES {
        assert_eq!(
            compter(&conn, &format!("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = '{table}'")),
            1,
            "{table} classée mais absente du schéma"
        );
    }
    // Une table ajoutée par une migration sans être classée est signalée.
    conn.execute_batch("CREATE TABLE nouveautes (id INTEGER PRIMARY KEY)").unwrap();
    assert_eq!(copie::tables_non_classees(&conn, "main").unwrap(), ["nouveautes"]);
}

/// Une société avec un catalogue (de départ et fournisseur), des réglages et de l'activité.
fn source_complete(chemin: &Path) -> Connection {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    let mut conn = db::ouvrir(chemin).unwrap();
    crate::catalogue::depart::installer(&mut conn, crate::catalogue::depart::Depart::Menuiserie).unwrap();
    conn.execute_batch(
        "INSERT INTO fournisseurs (id, code, raison_sociale, compte_collectif, siret) VALUES (7, 'FRS00007', 'Bois & Co', '401', '73282932000074');
         INSERT INTO fournisseurs (id, code, raison_sociale, compte_collectif) VALUES (8, 'FRS00008', 'Sans lien', '401');
         INSERT INTO adresses (fournisseur_id, type, ligne1, code_postal, ville) VALUES (7, 'principale', '1 rue du Bois', '69001', 'Lyon');
         INSERT INTO contacts (fournisseur_id, nom) VALUES (7, 'Martin');
         INSERT INTO catalogues (id, code, nom, type, fournisseur_id) VALUES (2, 'BOIS', 'Bois & Co', 'fournisseur', 7);
         INSERT INTO articles (id, catalogue_id, code, designation, nature, unite_id, prix_vente)
              VALUES (900, 2, 'CHEV-45', 'Chevron 45', 'fourniture', (SELECT min(id) FROM unites), 1250000);
         INSERT INTO articles_composants (ouvrage_id, article_id, quantite)
              SELECT id, 900, 2000 FROM articles WHERE catalogue_id = 1 AND type = 'compose' ORDER BY id LIMIT 1;
         INSERT INTO remises_fournisseurs (catalogue_id, remise) VALUES (2, 1500);
         INSERT INTO tarifs (id, nom) VALUES (3, 'Revendeurs');
         INSERT INTO prix_particuliers (article_id, tarif_id, prix) SELECT min(id), 3, 990000 FROM articles WHERE catalogue_id = 1;
         INSERT INTO taux_tva (libelle, taux, compte_collecte, compte_deductible) VALUES ('Taux spécial', 210, '44571', '44566');
         INSERT INTO journaux (code, libelle, type) VALUES ('OD2', 'Opérations diverses bis', 'od');
         UPDATE modeles_email SET objet = 'Votre devis Atelier' WHERE id = 1;
         UPDATE sequences SET prochain = 42, periode = '2026' WHERE cle = 'facture';
         UPDATE sequences SET prochain = 9 WHERE cle IN ('fournisseur', 'article');
         UPDATE parametres_comptabilite SET journal_od = 'OD2', date_verrouillage = '2026-01-31' WHERE id = 1;
         INSERT INTO preferences (cle, valeur) VALUES ('ui.menu.compact', 'true'), ('sauvegarde.dossier', '\"D:/Sauvegardes\"'),
                                                      ('impression.dossier', '\"D:/PDF\"'), ('pdp.superpdp', '{}'), ('assistant.ignore', 'true');
         UPDATE societe SET raison_sociale = 'Atelier du Chêne', siret = '73282932000074', configuree = 1;
         INSERT INTO clients (id, code, type, nom, compte_collectif) VALUES (1, 'CLI00001', 'particulier', 'Dupont', '411');
         INSERT INTO documents_vente (type, numero, date, etat, client_id, client_code, client_nom, client_type)
              VALUES ('devis', 'D2026-0001', '2026-12-01', 'en_cours', 1, 'CLI00001', 'Dupont', 'particulier');
         INSERT INTO banques (nom, iban) VALUES ('Banque du Chêne', 'FR7630006000011234567890189');
         INSERT INTO modeles_impression (id, nom, reglages) VALUES (2, 'Chantier', '{\"zebre\":true}');
         INSERT INTO modeles_impression_defauts (type_document, modele_id) VALUES ('devis', 2);
         UPDATE charte_impression SET couleur = '#1d4e89', texte_pied = 'Artisan RGE' WHERE id = 1;
         INSERT INTO textes_traduits (table_nom, ligne_id, champ, langue, texte) VALUES
              ('modeles_email', 1, 'objet', 'en-GB', 'Your quote'), ('charte_impression', 1, 'texte_pied', 'es-ES', 'Artesano RGE'),
              ('taux_tva', (SELECT max(id) FROM taux_tva), 'libelle', 'en-GB', 'Special rate'), ('parametres_email', 1, 'signature', 'en-GB', 'Regards');
         INSERT INTO charte_labels (ordre, nom, contenu, type) VALUES (1, 'RGE', x'89504E47', 'image/png');
         UPDATE fournisseurs SET modele_impression_id = 2 WHERE id = 7;",
    )
    .unwrap();
    conn
}

#[test]
fn copie_du_catalogue_et_des_reglages() {
    let d = DossierTemp::new("copie");
    let e = d.emplacements();
    let mut registre = Registre::charger(&e.dossier_donnees);
    let p = principale(&e, &registre);
    let source = source_complete(&p.chemin_base);
    let (deux, bilan) = creer(&e, &mut registre, "Société Deux", Some((&p.chemin_base, "Atelier du Chêne"))).unwrap();
    let bilan = bilan.unwrap();
    let copie = Connection::open(e.chemin_base(&deux)).unwrap();
    let meme = |sql: &str| assert_eq!(compter(&copie, sql), compter(&source, sql), "{sql}");

    // Le catalogue entier, catalogues fournisseurs compris : les ouvrages ne changent pas.
    for table in ["articles", "articles_composants", "familles_articles", "catalogues", "modeles_configuration", "questions_reponses", "baremes", "regles", "unites", "tarifs", "prix_particuliers", "remises_fournisseurs", "taux_tva", "comptes", "journaux", "modeles_email", "categories_comptables"] {
        meme(&format!("SELECT count(*) FROM {table}"));
    }
    assert_eq!(compter(&source, "SELECT count(*) FROM articles_composants WHERE article_id = 900"), 1, "un ouvrage avec un article fournisseur");
    meme("SELECT count(*) FROM articles_composants WHERE article_id = 900");
    assert!(bilan.articles > 0 && bilan.produits_configurables > 0);
    assert_eq!((bilan.catalogues_fournisseurs, bilan.fournisseurs), (1, 1));
    assert_eq!(compter(&copie, "SELECT count(*) FROM modeles_email WHERE objet = 'Votre devis Atelier'"), 1);
    assert_eq!(compter(&copie, "SELECT count(*) FROM taux_tva WHERE libelle = 'Taux spécial'"), 1);
    // Modèles d'impression, modèles par défaut, charte et labels : avec les réglages.
    for table in ["modeles_impression", "modeles_impression_defauts", "charte_labels"] {
        meme(&format!("SELECT count(*) FROM {table}"));
    }
    assert_eq!(compter(&copie, "SELECT count(*) FROM charte_impression WHERE couleur = '#1d4e89' AND texte_pied = 'Artisan RGE'"), 1);
    assert_eq!(compter(&copie, "SELECT count(*) FROM modeles_impression_defauts WHERE type_document = 'devis' AND modele_id = 2"), 1);
    // Les traductions suivent leurs lignes (même identifiant), sauf la signature (réglages d'e-mail non repris).
    meme("SELECT count(*) FROM textes_traduits t JOIN taux_tva x ON x.id = t.ligne_id WHERE t.table_nom = 'taux_tva' AND x.libelle = 'Taux spécial' AND t.texte = 'Special rate'");
    assert_eq!(compter(&copie, "SELECT count(*) FROM textes_traduits WHERE table_nom = 'taux_tva'"), 1);
    assert_eq!(compter(&copie, "SELECT count(*) FROM textes_traduits WHERE table_nom = 'modeles_email' AND ligne_id = 1 AND texte = 'Your quote'"), 1);
    assert_eq!(compter(&copie, "SELECT count(*) FROM textes_traduits WHERE table_nom = 'charte_impression'"), 1);
    assert_eq!(compter(&copie, "SELECT count(*) FROM textes_traduits WHERE table_nom = 'parametres_email'"), 0);
    assert_eq!(compter(&copie, "SELECT count(*) FROM fournisseurs WHERE id = 7 AND modele_impression_id = 2"), 1);

    // Les fournisseurs des catalogues seulement, avec leur adresse, sans leurs contacts.
    assert_eq!(compter(&copie, "SELECT count(*) FROM fournisseurs WHERE id = 7 AND siret = '73282932000074'"), 1);
    assert_eq!(compter(&copie, "SELECT count(*) FROM fournisseurs WHERE id = 8"), 0);
    assert_eq!(compter(&copie, "SELECT count(*) FROM adresses WHERE fournisseur_id = 7"), 1);
    assert_eq!(compter(&copie, "SELECT count(*) FROM contacts"), 0);

    // Ni l'identité, ni les tiers, ni l'activité, ni la comptabilité.
    for table in ["clients", "documents_vente", "banques", "ecritures", "commerciaux"] {
        assert_eq!(compter(&copie, &format!("SELECT count(*) FROM {table}")), 0, "{table}");
    }
    let nom: String = copie.query_row("SELECT raison_sociale FROM societe", [], |r| r.get(0)).unwrap();
    assert_eq!(nom, "Société Deux");
    assert_eq!(compter(&copie, "SELECT configuree FROM societe"), 0, "l'assistant demandera son identité");

    // Numérotation : formats repris, compteurs à 1 sauf ceux des codes repris.
    let sequence = |cle: &str| -> (i64, Option<String>) {
        copie.query_row("SELECT prochain, periode FROM sequences WHERE cle = ?1", [cle], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
    };
    assert_eq!(sequence("facture"), (1, None));
    assert_eq!(sequence("fournisseur").0, 9);
    assert_eq!(sequence("article").0, 9);
    meme("SELECT count(*) FROM sequences");

    // Comptabilité : les journaux, pas le verrouillage.
    let (od, verrou): (String, Option<String>) =
        copie.query_row("SELECT journal_od, date_verrouillage FROM parametres_comptabilite", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!((od.as_str(), verrou), ("OD2", None));

    // Préférences d'affichage seulement.
    let cles: Vec<String> = copie.prepare("SELECT cle FROM preferences ORDER BY cle").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    assert_eq!(cles, ["ui.menu.compact"]);

    // Liens intacts, création notée.
    assert_eq!(compter(&copie, "SELECT count(*) FROM pragma_foreign_key_check"), 0);
    assert_eq!(compter(&copie, "SELECT count(*) FROM journal_audit WHERE entite = 'societe' AND details LIKE '%Atelier du Chêne%'"), 1);
}

#[test]
fn copie_refusee_sans_dossier_laisse() {
    let d = DossierTemp::new("copie-refusee");
    let e = d.emplacements();
    let mut registre = Registre::charger(&e.dossier_donnees);
    let p = principale(&e, &registre);
    let source = ouvrir_base(&p, false).unwrap();
    source.execute_batch("CREATE TABLE inconnue (id INTEGER PRIMARY KEY)").unwrap();
    let erreur = creer(&e, &mut registre, "Société Deux", Some((&p.chemin_base, "Principale"))).unwrap_err().to_string();
    assert!(erreur.contains("inconnue"), "{erreur}");
    assert_eq!(registre.societes.len(), 1);
    assert_eq!(fs::read_dir(e.dossier_donnees.join("Societes")).map(|d| d.count()).unwrap_or(0), 0, "aucun dossier laissé");
}

#[test]
fn nouvelle_societe_dans_la_langue_de_l_interface() {
    use crate::i18n::Langue;
    let d = DossierTemp::new("langue");
    let e = d.emplacements();
    let mut registre = Registre::charger(&e.dossier_donnees);
    let p = principale(&e, &registre);
    let source = ouvrir_base(&p, false).unwrap();
    let unite = |conn: &Connection| -> String { conn.query_row("SELECT libelle FROM unites WHERE code = 'h'", [], |r| r.get(0)).unwrap() };
    let anglais = crate::commun::textes_standard::libelles(Langue::EnGb);
    let heure = anglais.iter().find(|l| l.table == "unites" && l.cle == crate::commun::textes_standard::Cle::Code("h")).unwrap().texte.clone();
    assert_eq!(unite(&source), "heure", "la principale reste en français");

    // Nouvelle société, interface en anglais : ses libellés par défaut en anglais.
    let (neuve, _) = creer_en(&e, &mut registre, "English Ltd", None, Langue::EnGb).unwrap();
    let conn = Connection::open(e.chemin_base(&neuve)).unwrap();
    assert_eq!(unite(&conn), heure);
    let catalogue: String = conn.query_row("SELECT nom FROM catalogues WHERE type = 'propre'", [], |r| r.get(0)).unwrap();
    assert_ne!(catalogue, "Mes articles");
    // Les textes configurables gardent leur français ; leurs traductions viennent à l'ouverture.
    let taux: String = conn.query_row("SELECT libelle FROM taux_tva WHERE id = 1", [], |r| r.get(0)).unwrap();
    assert_eq!(taux, "TVA 20 %");

    // Copie d'une société : les libellés de la source.
    let (copie, _) = creer_en(&e, &mut registre, "Copie", Some((&p.chemin_base, "Principale")), Langue::EnGb).unwrap();
    let conn = Connection::open(e.chemin_base(&copie)).unwrap();
    assert_eq!(unite(&conn), "heure");

    // À l'ouverture, les traductions des textes standard sont posées.
    let ouverte = ouvrir_base(&e.societe(&neuve), false).unwrap();
    assert!(compter(&ouverte, "SELECT count(*) FROM textes_traduits WHERE francais_standard IS NOT NULL") > 0);
}

#[test]
fn langue_du_premier_lancement() {
    use crate::i18n::Langue;
    let d = DossierTemp::new("langue-demarrage");
    let e = d.emplacements();

    // Premier lancement : la langue du système, écrite au registre avant la création de la base.
    let mut registre = Registre::charger(&e.dossier_donnees);
    assert_eq!(langue_de_demarrage(&e, &mut registre, || Some(Langue::EsEs)), Langue::EsEs);
    assert_eq!(Registre::charger(&e.dossier_donnees).langue.as_deref(), Some("es-ES"));
    // Ensuite, celle du registre, quel que soit le système.
    assert_eq!(langue_de_demarrage(&e, &mut registre, || Some(Langue::EnGb)), Langue::EsEs);

    // Langue du système non proposée (ou pseudo-langue) : le français.
    let mut registre = Registre::default();
    assert_eq!(langue_de_demarrage(&e, &mut registre, || None), Langue::Fr);
    let mut registre = Registre::default();
    assert_eq!(langue_de_demarrage(&e, &mut registre, || Some(Langue::Pseudo)), Langue::Fr);

    // Installation d'avant le choix de la langue (une base existe, registre sans langue) : le français.
    let mut registre = Registre::default();
    drop(ouvrir_base(&principale(&e, &registre), false).unwrap());
    assert_eq!(langue_de_demarrage(&e, &mut registre, || Some(Langue::EnGb)), Langue::Fr);
    assert_eq!(registre.langue.as_deref(), Some("fr"));
}

#[test]
fn langue_changee_dans_une_societe_vierge() {
    use crate::commun::textes_standard::{libelles, Cle};
    use crate::i18n::Langue;
    let conn = crate::db::ouvrir_en_memoire();
    let unite = |conn: &Connection| -> String { conn.query_row("SELECT libelle FROM unites WHERE code = 'h'", [], |r| r.get(0)).unwrap() };
    let heure = |l: Langue| libelles(l).into_iter().find(|x| x.table == "unites" && x.cle == Cle::Code("h")).unwrap().texte;

    // Base neuve : vierge, ses libellés suivent la langue, aller et retour.
    assert!(societe_vierge(&conn).unwrap());
    assert!(relocaliser_si_vierge(&conn, Langue::EnGb).unwrap());
    assert_eq!(unite(&conn), heure(Langue::EnGb));
    assert!(relocaliser_si_vierge(&conn, Langue::EsEs).unwrap());
    assert_eq!(unite(&conn), heure(Langue::EsEs));
    assert!(relocaliser_si_vierge(&conn, Langue::Fr).unwrap());
    assert_eq!(unite(&conn), "heure");

    // Un client saisi : la société n'est plus vierge, rien ne change.
    ajouter_client(&conn, "Dupont");
    assert!(!societe_vierge(&conn).unwrap());
    assert!(!relocaliser_si_vierge(&conn, Langue::EnGb).unwrap());
    assert_eq!(unite(&conn), "heure");

    // Assistant terminé : plus vierge non plus.
    let conn = crate::db::ouvrir_en_memoire();
    conn.execute("UPDATE societe SET configuree = 1", []).unwrap();
    assert!(!societe_vierge(&conn).unwrap());
}
