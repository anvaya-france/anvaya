//! Tests de l'import des catalogues fournisseurs : lecture des fichiers (encodages,
//! séparateurs, classeurs FAB-DIS), analyse, import et réimport, isolation d'un grand catalogue ;
//! puis l'utilisation de leurs articles (étape C5b) : ouvrages, lignes de devis, remises client,
//! règles, comptes, recherche.

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::analyse::{self, Action, EtatCatalogue};
use super::application;
use super::correspondance::{Champ, ReglagesImport};
use super::fichier::{self, Encodage, Format, Lecture};
use super::valeurs::EtatArticle;
use super::{analyser, lire_tout};
use crate::catalogue::articles_fournisseurs::{self, RechercheArticles};
use crate::catalogue::catalogues::{self, ReglageFamille, SaisieCatalogue};
use crate::catalogue::evaluation::Catalogue;
use crate::catalogue::model::{SaisieArticle, SaisieAssociation, SaisieComposant};
use crate::catalogue::prix::{self, ContextePrix, OriginePrix};
use crate::catalogue::regles::{self, ActionPrix, RegleDePrix};
use crate::catalogue::remises::RemiseClient;
use crate::catalogue::{repo, ModePrix, Nature, Statut};
use crate::db::ouvrir_en_memoire;
use crate::error::{AppError, Resultat};
use crate::ventes::model::{ContexteLignes, DemandeLigne, LignePreparee};

/// Dossier temporaire supprimé à la fin du test.
struct Dossier(PathBuf);

impl Dossier {
    fn new(nom: &str) -> Self {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("anvaya-import-{nom}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }

    fn fichier(&self, nom: &str, octets: &[u8]) -> PathBuf {
        let chemin = self.0.join(nom);
        std::fs::write(&chemin, octets).unwrap();
        chemin
    }
}

impl Drop for Dossier {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn textes(f: &fichier::Feuille) -> Vec<Vec<String>> {
    f.lignes.iter().map(|(_, c)| c.iter().map(|x| x.texte()).collect()).collect()
}

#[test]
fn lecture_des_fichiers_csv() {
    let d = Dossier::new("csv");
    let lire = |chemin: &Path| fichier::lire(chemin, &Lecture::default(), None).unwrap();
    // UTF-8 avec BOM, point-virgule, champ entre guillemets avec séparateur et retour à la ligne.
    let mut octets = vec![0xEF, 0xBB, 0xBF];
    octets.extend("Réf;Désignation;Prix\nCHE-27;\"Chêne; sec\nqualité A\";1 850,00\n".as_bytes());
    let f = lire(&d.fichier("bom.csv", &octets));
    assert_eq!((f.format, f.encodage, f.separateur), (Format::Csv, Some(Encodage::Utf8), Some(';')));
    assert_eq!(textes(&f)[1], ["CHE-27", "Chêne; sec\nqualité A", "1 850,00"]);
    assert_eq!(f.lignes[1].0, 2, "numéro de ligne dans le fichier");
    // Windows-1252 (Excel « CSV ») : les accents sont relus.
    let (ansi, _, _) = encoding_rs::WINDOWS_1252.encode("Réf;Désignation\nHET;Hêtre étuvé\n");
    let f = lire(&d.fichier("ansi.csv", &ansi));
    assert_eq!((f.encodage, textes(&f)[1][1].as_str()), (Some(Encodage::Windows1252), "Hêtre étuvé"));
    // UTF-16 LE (Excel « Texte Unicode ») séparé par des tabulations.
    let mut seize = vec![0xFF, 0xFE];
    for u in "Réf\tPrix\r\nA1\t12,5\r\n".encode_utf16() {
        seize.extend(u.to_le_bytes());
    }
    let f = lire(&d.fichier("unicode.txt", &seize));
    assert_eq!((f.encodage, f.separateur, textes(&f)[1].clone()), (Some(Encodage::Utf16Le), Some('\t'), vec!["A1".to_string(), "12,5".to_string()]));
    // Virgule et barre verticale ; un « .xls » qui est en fait un CSV.
    assert_eq!(lire(&d.fichier("virgule.csv", b"ref,prix\nA,1.5\nB,2.5\n")).separateur, Some(','));
    assert_eq!(lire(&d.fichier("barre.csv", b"ref|prix\nA|1,5\n")).separateur, Some('|'));
    assert_eq!(lire(&d.fichier("faux.xls", b"ref;prix\nA;1\n")).format, Format::Csv);
    // Séparateur choisi par l'utilisateur.
    let choisi = Lecture { separateur: Some(",".into()), ..Default::default() };
    assert_eq!(fichier::lire(&d.fichier("choisi.csv", b"a;b,c\n"), &choisi, None).unwrap().lignes[0].1.len(), 2);
    // Refus : vide, introuvable.
    let vide = fichier::lire(&d.fichier("vide.csv", b""), &Lecture::default(), None).unwrap_err();
    assert!(vide.to_string().contains("vide"), "{vide}");
    let absent = fichier::lire(&d.0.join("absent.csv"), &Lecture::default(), None).unwrap_err();
    assert!(absent.to_string().contains("introuvable"), "{absent}");
}

/// Classeur FAB-DIS 2.3 (ou 3.0) : cartouche, feuille commerce avec deux lignes de titre.
fn classeur_fabdis(chemin: &Path, feuille_commerce: &str) {
    let mut c = rust_xlsxwriter::Workbook::new();
    c.add_worksheet().set_name("00_CARTOUCHE").unwrap().write_string(0, 0, "FAB-DIS").unwrap();
    let f = c.add_worksheet();
    f.set_name(feuille_commerce).unwrap();
    f.write_string(0, 0, "Fichier FAB-DIS 2.3 — Quincaillerie de l'Ain").unwrap();
    f.write_string(1, 0, "Onglet commerce").unwrap();
    let entetes = [
        "MARQUE", "REFCIALE", "LIBELLE30", "LIBELLE80", "LIBELLE240", "TARIF", "QT", "UB", "GTIN13", "TVA", "FAM1", "FAM1L", "FAM2", "FAM2L", "DATETARIF", "STA",
    ];
    for (i, e) in entetes.iter().enumerate() {
        f.write_string(2, i as u16, *e).unwrap();
    }
    // Référence et EAN en nombres (Excel), prix pour 100, date en numéro de série.
    f.write_string(3, 0, "QUINC").unwrap();
    f.write_number(3, 1, 12345.0).unwrap();
    f.write_string(3, 2, "Paumelle").unwrap();
    f.write_string(3, 3, "Paumelle 140 mm acier").unwrap();
    f.write_string(3, 4, "Paumelle à lames égales, acier zingué").unwrap();
    f.write_number(3, 5, 1250.0).unwrap();
    f.write_number(3, 6, 100.0).unwrap();
    f.write_string(3, 7, "EA").unwrap();
    f.write_number(3, 8, 3165140123456.0).unwrap();
    f.write_number(3, 9, 20.0).unwrap();
    f.write_string(3, 10, "PAU").unwrap();
    f.write_string(3, 11, "Paumelles").unwrap();
    f.write_string(3, 12, "AC").unwrap();
    f.write_string(3, 13, "Acier").unwrap();
    f.write_number(3, 14, 46037.0).unwrap();
    f.write_string(3, 15, "A").unwrap();
    // LIBELLE80 vide : LIBELLE30 ; article arrêté.
    f.write_string(4, 0, "QUINC").unwrap();
    f.write_string(4, 1, "VIS-450").unwrap();
    f.write_string(4, 2, "Vis 4 × 50").unwrap();
    f.write_string(4, 5, "8,50").unwrap();
    f.write_number(4, 6, 1.0).unwrap();
    f.write_string(4, 7, "PK").unwrap();
    f.write_string(4, 10, "VIS").unwrap();
    f.write_string(4, 11, "Visserie").unwrap();
    f.write_string(4, 15, "S").unwrap();
    c.save(chemin).unwrap();
}

#[test]
fn classeurs_fabdis_et_excel() {
    let d = Dossier::new("xlsx");
    let chemin = d.0.join("fabdis-2.3.xlsx");
    classeur_fabdis(&chemin, "01_COMMERCE");
    let infos = analyser(&chemin, &Lecture::default(), None).unwrap();
    assert_eq!((infos.format, infos.fabdis.as_deref(), infos.feuille.as_deref(), infos.ligne_entete), (Format::Xlsx, Some("2.3"), Some("01_COMMERCE"), 3));
    assert_eq!(infos.reglages.colonnes[&Champ::Designation], ["LIBELLE80", "LIBELLE30"]);
    assert!(!infos.memorisee);
    let lu = lire_tout(&chemin, &infos.reglages).unwrap();
    assert!(lu.erreurs.is_empty(), "{:?}", lu.erreurs);
    let p = &lu.lignes[0];
    assert_eq!((p.reference.as_str(), p.designation.as_str(), p.description.as_deref()), ("12345", "Paumelle 140 mm acier", Some("Paumelle à lames égales, acier zingué")));
    assert_eq!((p.prix_fichier, p.quantite_prix, p.prix_public), (Some(12_500_000), 100_000, Some(125_000)), "12,50 € l'unité");
    assert_eq!((p.unite.as_deref(), p.ean.as_deref(), p.tva, p.date_prix.as_deref()), (Some("EA"), Some("3165140123456"), Some(2000), Some("2026-01-15")));
    assert_eq!(p.familles, [("PAU".to_string(), "Paumelles".to_string()), ("PAU/AC".to_string(), "Acier".to_string())]);
    let v = &lu.lignes[1];
    assert_eq!((v.designation.as_str(), v.prix_public, v.etat), ("Vis 4 × 50", Some(85_000), EtatArticle::Arrete));
    // FAB-DIS 3.0 ; classeur ordinaire reconnu par ses intitulés.
    let trois = d.0.join("fabdis-3.0.xlsx");
    classeur_fabdis(&trois, "B01_COMMERCE");
    assert_eq!(analyser(&trois, &Lecture::default(), None).unwrap().fabdis.as_deref(), Some("3.0"));
    let ordinaire = d.0.join("tarif.xlsx");
    let mut c = rust_xlsxwriter::Workbook::new();
    let f = c.add_worksheet();
    for (i, e) in ["Réf.", "Libellé", "Prix public HT"].iter().enumerate() {
        f.write_string(0, i as u16, *e).unwrap();
    }
    f.write_string(1, 0, "007").unwrap();
    f.write_string(1, 1, "Tasseau").unwrap();
    f.write_number(1, 2, 3.2).unwrap();
    c.save(&ordinaire).unwrap();
    let infos = analyser(&ordinaire, &Lecture::default(), None).unwrap();
    assert_eq!((infos.fabdis.clone(), infos.reglages.colonnes[&Champ::Reference].clone()), (None, vec!["Réf.".to_string()]));
    let lu = lire_tout(&ordinaire, &infos.reglages).unwrap();
    assert_eq!((lu.lignes[0].reference.as_str(), lu.lignes[0].prix_public), ("007", Some(32_000)), "zéros de tête gardés");
}

/// Fournisseur et catalogue « Scierie du Jura ».
fn base() -> (Connection, i64) {
    let mut conn = ouvrir_en_memoire();
    conn.execute("INSERT INTO fournisseurs (code, raison_sociale, compte_collectif) VALUES ('FRS1', 'Scierie du Jura', '401')", []).unwrap();
    let tx = conn.transaction().unwrap();
    let id = catalogues::enregistrer(&tx, SaisieCatalogue { nom: "Scierie du Jura".into(), fournisseur_id: Some(1), actif: true, ..Default::default() }).unwrap();
    tx.commit().unwrap();
    (conn, id)
}

const ENTETE: &str = "Référence;Désignation;Prix public HT;Unité;Famille;Libellé famille;Sous-famille;Libellé sous-famille;TVA;État\n";

fn csv(lignes: &[&str]) -> Vec<u8> {
    format!("Tarif Scierie du Jura 2026\n\n{ENTETE}{}\n", lignes.join("\n")).into_bytes()
}

fn reglages(chemin: &Path) -> ReglagesImport {
    analyser(chemin, &Lecture::default(), None).unwrap().reglages
}

fn importer(conn: &mut Connection, catalogue: i64, chemin: &Path, r: &ReglagesImport, partiel: bool) -> Resultat<application::BilanImport> {
    let lu = lire_tout(chemin, r)?;
    application::importer(conn, catalogue, &lu, r, partiel, "tarif.csv", None)
}

fn modifie_le(conn: &Connection, code: &str) -> String {
    conn.query_row("SELECT modifie_le FROM articles WHERE code = ?1 AND catalogue_id <> 1", [code], |r| r.get(0)).unwrap()
}

const CHE: &str = "CHE-27-SEC;Chêne sec 27 mm;1 850,00;M3;BOIS;Bois massif;FEUIL;Feuillus;20;";
const HET: &str = "HET-27;Hêtre étuvé 27 mm;1 420,00;M3;BOIS;Bois massif;FEUIL;Feuillus;20;";
const SAP: &str = "SAP-RAB;Sapin raboté 27 × 200;6,20;ML;BOIS;Bois massif;RES;Résineux;20;";
const BAD: &str = "BAD-1;Ligne en erreur;12,3x;U;BOIS;Bois massif;;;20;";
const MEL: &str = "MEL-LAM-21;Lame mélèze 21 mm;4,90;M2;BOIS;Bois massif;RES;Résineux;20;";
const DOUG: &str = "DOUG-45;Douglas 45 × 70;3,15;ML;BOIS;Bois massif;RES;Résineux;20;";

#[test]
fn import_reimport_et_archivage() {
    let d = Dossier::new("import");
    let (mut conn, cat) = base();
    let premier = d.fichier("jura.csv", &csv(&[CHE, HET, SAP, BAD, MEL, DOUG]));
    let r = reglages(&premier);
    assert_eq!(r.colonnes[&Champ::Famille2], ["Sous-famille"]);
    // Aperçu : 5 créés, 1 erreur (ligne 7), 3 familles.
    let lu = lire_tout(&premier, &r).unwrap();
    assert_eq!((lu.ligne_entete, lu.lignes.len(), lu.virgule_decimale), (3, 5, true));
    assert_eq!(lu.erreurs.iter().map(|e| (e.ligne, e.bloquante)).collect::<Vec<_>>(), [(7, true)]);
    assert!(lu.erreurs[0].message.contains("Prix illisible"), "{:?}", lu.erreurs);
    let plan = analyse::comparer(&lu, &EtatCatalogue::charger(&conn, cat).unwrap(), &r, false);
    assert_eq!((plan.compteurs.crees, plan.compteurs.erreurs, plan.compteurs.familles_creees, plan.blocage()), (5, 1, 3, None));
    let bilan = importer(&mut conn, cat, &premier, &r, false).unwrap();
    assert_eq!((bilan.compteurs.crees, bilan.import.crees, bilan.import.erreurs), (5, 5, 1));
    let prix: i64 = conn.query_row("SELECT prix_vente FROM articles WHERE code = 'CHE-27-SEC' AND catalogue_id = ?1", [cat], |r| r.get(0)).unwrap();
    assert_eq!(prix, 18_500_000);
    let m3: String = conn
        .query_row("SELECT u.code FROM articles a JOIN unites u ON u.id = a.unite_id WHERE a.code = 'CHE-27-SEC' AND a.catalogue_id = ?1", [cat], |r| r.get(0))
        .unwrap();
    assert_eq!(m3, "m³");
    assert!(application::reglages_memorises(&conn, cat).unwrap().is_some_and(|m| m.lecture.ligne_entete == Some(3)));
    assert_eq!(catalogues::lire(&conn, cat).unwrap().articles, 5);
    let journal: i64 = conn.query_row("SELECT count(*) FROM journal_audit WHERE entite = 'catalogue' AND details LIKE '%import%'", [], |r| r.get(0)).unwrap();
    assert_eq!(journal, 1);

    // Prix : remise du catalogue 10 %, Feuillus −30 % liés à « Bois massif » ×1,35.
    let feuillus: i64 = conn.query_row("SELECT id FROM familles_articles WHERE catalogue_id = ?1 AND code = 'BOIS/FEUIL'", [cat], |r| r.get(0)).unwrap();
    let regler = |conn: &mut Connection, r: ReglageFamille| {
        let tx = conn.transaction().unwrap();
        catalogues::regler(&tx, cat, &r).unwrap();
        tx.commit().unwrap();
    };
    regler(&mut conn, ReglageFamille { famille_id: None, remise: Some(1000), famille_liee_id: None });
    conn.execute("INSERT INTO familles_articles (catalogue_id, code, nom, mode_prix, coefficient) VALUES (1, 'BOIS_MASSIF', 'Bois massif', 'coefficient', 1350)", []).unwrap();
    let bois_massif = conn.last_insert_rowid();
    regler(&mut conn, ReglageFamille { famille_id: Some(feuillus), remise: Some(3000), famille_liee_id: Some(bois_massif) });
    let page = articles_fournisseurs::chercher(&conn, cat, &RechercheArticles { texte: "chene".into(), ..Default::default() }).unwrap();
    assert_eq!(page.total, 1, "sans accent");
    assert_eq!((page.articles[0].prix.cout, page.articles[0].prix.prix_vente), (12_950_000, 17_482_500));
    let mel = articles_fournisseurs::chercher(&conn, cat, &RechercheArticles { texte: "MEL-LAM".into(), ..Default::default() }).unwrap();
    assert_eq!((mel.articles[0].prix.cout, mel.articles[0].prix.prix_vente), (44_100, 49_000), "remise du catalogue, prix public");
    let fiche = articles_fournisseurs::lire(&conn, page.articles[0].id).unwrap();
    assert_eq!(fiche.article.prix.famille_liee.as_ref().map(|f| f.chemin.as_str()), Some("Bois massif"));

    // Réimport : le chêne change, le douglas disparaît (archivé), un châtaignier arrive.
    let avant = modifie_le(&conn, "HET-27");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let deuxieme = d.fichier("jura2.csv", &csv(&[&CHE.replace("1 850,00", "1 900,00"), HET, SAP, MEL, "CHA-27;Châtaignier 27 mm;1 600,00;M3;BOIS;Bois massif;FEUIL;Feuillus;20;"]));
    let b = importer(&mut conn, cat, &deuxieme, &r, false).unwrap();
    let c = &b.compteurs;
    assert_eq!((c.crees, c.modifies, c.inchanges, c.archives, c.reactives), (1, 1, 3, 1, 0));
    assert_eq!(modifie_le(&conn, "HET-27"), avant, "une ligne inchangée n'est pas réécrite");
    let statut: String = conn.query_row("SELECT statut FROM articles WHERE code = 'DOUG-45'", [], |r| r.get(0)).unwrap();
    assert_eq!(statut, "archive");
    // Il revient : réactivé ; fichier partiel : rien d'archivé.
    let b = importer(&mut conn, cat, &premier, &r, false).unwrap();
    assert_eq!((b.compteurs.reactives, b.compteurs.archives), (1, 1), "douglas revenu, châtaignier absent");
    let partiel = d.fichier("partiel.csv", &csv(&[&CHE.replace("1 850,00", "1 950,00")]));
    let b = importer(&mut conn, cat, &partiel, &r, true).unwrap();
    assert_eq!((b.compteurs.modifies, b.compteurs.archives, b.import.partiel), (1, 0, true));
    // Une ligne en erreur n'archive pas son article ; état « S » : archivé.
    let erreur = d.fichier("erreur.csv", &csv(&[&CHE.replace("1 850,00", "x"), HET, SAP, MEL, &DOUG.replace(";20;", ";20;S")]));
    let b = importer(&mut conn, cat, &erreur, &r, false).unwrap();
    let che: String = conn.query_row("SELECT statut FROM articles WHERE code = 'CHE-27-SEC'", [], |r| r.get(0)).unwrap();
    assert_eq!(che, "actif");
    assert_eq!((b.compteurs.arretes, b.compteurs.erreurs), (1, 1));
    let doug: String = conn.query_row("SELECT statut FROM articles WHERE code = 'DOUG-45'", [], |r| r.get(0)).unwrap();
    assert_eq!(doug, "archive");
    // Historique : 5 imports.
    assert_eq!(catalogues::imports(&conn, cat).unwrap().len(), 5);
}

#[test]
fn refus_et_choix_a_faire() {
    let d = Dossier::new("refus");
    let (mut conn, cat) = base();
    // Aucune ligne valide : rien n'est importé.
    let vide = d.fichier("vide.csv", &csv(&[BAD]));
    let r = reglages(&vide);
    assert!(importer(&mut conn, cat, &vide, &r, false).unwrap_err().to_string().contains("aucune ligne d'article valide"));
    // Référence en double ; unité et taux inconnus, puis choisis.
    let fichier = d.fichier("inconnus.csv", &csv(&[CHE, &CHE.replace("Chêne sec", "Chêne"), "PAL-1;Palette;12,00;PAL;;;;;19,6;"]));
    let lu = lire_tout(&fichier, &r).unwrap();
    assert!(lu.erreurs.iter().any(|e| e.ligne == 5 && e.message == "Référence en double : déjà vue ligne 4."), "{:?}", lu.erreurs);
    let etat = EtatCatalogue::charger(&conn, cat).unwrap();
    let plan = analyse::comparer(&lu, &etat, &r, false);
    let blocage = plan.blocage().unwrap();
    assert!(blocage.contains("Unités inconnues : PAL (1 ligne)"), "{blocage}");
    assert!(importer(&mut conn, cat, &fichier, &r, false).is_err());
    let palette = etat.unites.iter().find(|u| u.code == "lot").unwrap().id;
    let mut choisi = r.clone();
    choisi.unites.insert("PAL".into(), palette);
    let blocage = analyse::comparer(&lu, &etat, &choisi, false).blocage().unwrap();
    assert!(blocage.contains("19,6 %"), "{blocage}");
    choisi.tva.insert("1960".into(), None);
    let b = importer(&mut conn, cat, &fichier, &choisi, false).unwrap();
    assert_eq!(b.compteurs.crees, 2);
    let taux: Option<i64> = conn.query_row("SELECT taux_tva_id FROM articles WHERE code = 'PAL-1'", [], |r| r.get(0)).unwrap();
    assert_eq!(taux, None, "sans TVA");
    // Deux familles de même libellé sous le même parent : la seconde porte son code.
    let doublon = d.fichier("familles.csv", &csv(&["A1;A;1,00;U;BOIS;Bois;F1;Feuillus;20;", "A2;B;1,00;U;BOIS;Bois;F2;Feuillus;20;"]));
    importer(&mut conn, cat, &doublon, &r, true).unwrap();
    let noms: Vec<String> = conn
        .prepare("SELECT nom FROM familles_articles WHERE catalogue_id = ?1 AND code LIKE 'BOIS/F_' ORDER BY code")
        .unwrap()
        .query_map([cat], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(noms, ["Feuillus (F1)", "Feuillus (F2)"], "« Feuillus » est déjà pris par BOIS/FEUIL");
    // Correspondance : colonne disparue.
    let mut disparue = r.clone();
    disparue.colonnes.insert(Champ::Ean, vec!["EAN".into()]);
    assert!(lire_tout(&doublon, &disparue).unwrap_err().to_string().contains("« EAN » n'est plus dans le fichier"));
}

#[test]
fn articles_fournisseurs_en_lecture_seule() {
    let d = Dossier::new("lecture");
    let (mut conn, cat) = base();
    let f = d.fichier("jura.csv", &csv(&[CHE]));
    importer(&mut conn, cat, &f, &reglages(&f), false).unwrap();
    let id: i64 = conn.query_row("SELECT id FROM articles WHERE code = 'CHE-27-SEC' AND catalogue_id = ?1", [cat], |r| r.get(0)).unwrap();
    let famille: i64 = conn.query_row("SELECT id FROM familles_articles WHERE code = 'BOIS' AND catalogue_id = ?1", [cat], |r| r.get(0)).unwrap();
    let lecture_seule = |e: crate::error::AppError| assert!(e.to_string().contains("lecture seule"), "{e}");
    lecture_seule(crate::catalogue::repo::lire(&conn, id).unwrap_err());
    lecture_seule(crate::catalogue::repo::archiver(&mut conn, id).unwrap_err());
    // Le simulateur de prix l'accepte (étape C5b) : prix public, sans réglage.
    assert_eq!(prix::detailler(&conn, id, &Default::default(), 1000).unwrap().propose.prix_unitaire, 18_500_000);
    assert!(crate::catalogue::familles::supprimer(&conn, famille).unwrap_err().to_string().contains("catalogue fournisseur"));
    let suppression = catalogues::supprimer(&conn.transaction().unwrap(), cat);
    assert!(suppression.is_ok(), "aucun document ne l'utilise : {suppression:?}");
}

#[test]
fn grand_catalogue_isole() {
    let d = Dossier::new("grand");
    let (mut conn, cat) = base();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let mut texte = String::from("Référence;Désignation;Prix;Unité\n");
    for i in 0..20_000 {
        texte.push_str(&format!("REF{i:05};Article {i};{},50;U\n", i % 500 + 1));
    }
    let f = d.fichier("grand.csv", texte.as_bytes());
    let r = reglages(&f);
    let b = importer(&mut conn, cat, &f, &r, false).unwrap();
    assert_eq!(b.compteurs.crees, 20_000);
    // « Mes articles » ne voit rien du catalogue fournisseur.
    assert_eq!(crate::catalogue::repo::lister(&conn, false).unwrap().len(), 35);
    assert_eq!(crate::catalogue::evaluation::Catalogue::charger(&conn).unwrap().evaluer_tout().unwrap().len(), 35);
    let page = articles_fournisseurs::chercher(&conn, cat, &RechercheArticles { taille: 50, page: 3, ..Default::default() }).unwrap();
    assert_eq!((page.articles.len(), page.total, page.articles[0].code.as_str()), (50, 20_000, "REF00150"));
    let cherche = articles_fournisseurs::chercher(&conn, cat, &RechercheArticles { texte: "article 1999".into(), ..Default::default() }).unwrap();
    assert!(cherche.articles.iter().any(|a| a.code == "REF01999"), "{:?}", cherche.articles.iter().map(|a| &a.code).collect::<Vec<_>>());
    // Réimport du même fichier : rien n'est réécrit.
    let b = importer(&mut conn, cat, &f, &r, false).unwrap();
    assert_eq!((b.compteurs.inchanges, b.compteurs.crees, b.compteurs.modifies, b.compteurs.archives), (20_000, 0, 0, 0));
    assert!(analyse::comparer(&lire_tout(&f, &r).unwrap(), &EtatCatalogue::charger(&conn, cat).unwrap(), &r, false)
        .lignes
        .iter()
        .all(|l| l.action == Action::Inchange));
}

/// Classeur FAB-DIS 2.3 d'exemple (fournisseur fictif), lu par le test suivant et par le
/// scénario de bout en bout : `cargo test generer_fixture_fabdis -- --ignored`.
fn fixture_fabdis() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/catalogue/import/fabdis-2.3.xlsx"))
}

#[test]
#[ignore]
fn generer_fixture_fabdis() {
    let chemin = fixture_fabdis();
    std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    classeur_fabdis(&chemin, "01_COMMERCE");
}

#[test]
fn fixture_fabdis_lisible() {
    let infos = analyser(&fixture_fabdis(), &Lecture::default(), None).unwrap();
    assert_eq!((infos.fabdis.as_deref(), infos.ligne_entete), (Some("2.3"), 3));
    let lu = lire_tout(&fixture_fabdis(), &infos.reglages).unwrap();
    assert_eq!(lu.lignes.iter().map(|l| l.reference.as_str()).collect::<Vec<_>>(), ["12345", "VIS-450"]);
}

// --- Utilisation des articles fournisseurs (étape C5b) ---

const PLA: &str = "PLA-SUR;Plateau chêne sur mesure;;U;BOIS;Bois massif;FEUIL;Feuillus;20;";

/// « Scierie du Jura » importé (CHE à 1 850 €, HET, SAP, MEL, PLA sans prix) : remise du
/// catalogue 10 %, Feuillus −30 % liés à « Bois massif » de « Mes articles » (×1,35,
/// TVA 10 %, compte 701) ; les Résineux ne sont pas liés.
struct Jura {
    d: Dossier,
    conn: Connection,
    cat: i64,
    r: ReglagesImport,
    bois_massif: i64,
}

impl Jura {
    fn new(nom: &str) -> Self {
        let d = Dossier::new(nom);
        let (mut conn, cat) = base();
        let f = d.fichier("jura.csv", &csv(&[CHE, HET, SAP, MEL, PLA]));
        let r = reglages(&f);
        assert_eq!(importer(&mut conn, cat, &f, &r, false).unwrap().compteurs.crees, 5);
        let t10: i64 = conn.query_row("SELECT id FROM taux_tva WHERE taux = 1000", [], |r| r.get(0)).unwrap();
        conn.execute(
            "INSERT INTO familles_articles (catalogue_id, code, nom, mode_prix, coefficient, taux_tva_id, compte_vente)
             VALUES (1, 'BOIS_MASSIF', 'Bois massif', 'coefficient', 1350, ?1, '701')",
            [t10],
        )
        .unwrap();
        let bois_massif = conn.last_insert_rowid();
        let feuillus: i64 = conn.query_row("SELECT id FROM familles_articles WHERE catalogue_id = ?1 AND code = 'BOIS/FEUIL'", [cat], |r| r.get(0)).unwrap();
        for reglage in [
            ReglageFamille { famille_id: None, remise: Some(1000), famille_liee_id: None },
            ReglageFamille { famille_id: Some(feuillus), remise: Some(3000), famille_liee_id: Some(bois_massif) },
        ] {
            let tx = conn.transaction().unwrap();
            catalogues::regler(&tx, cat, &reglage).unwrap();
            tx.commit().unwrap();
        }
        Self { d, conn, cat, r, bois_massif }
    }

    fn article(&self, code: &str) -> i64 {
        self.conn.query_row("SELECT id FROM articles WHERE code = ?1 AND catalogue_id = ?2", rusqlite::params![code, self.cat], |r| r.get(0)).unwrap()
    }

    /// Réimporte le catalogue avec ces lignes.
    fn reimporter(&mut self, nom: &str, lignes: &[&str]) -> application::BilanImport {
        let f = self.d.fichier(nom, &csv(lignes));
        importer(&mut self.conn, self.cat, &f, &self.r, false).unwrap()
    }

    fn preparer(&self, client: Option<i64>, article_id: i64) -> LignePreparee {
        crate::ventes::prix::preparer_lignes(
            &self.conn,
            &ContexteLignes { client_id: client, ..Default::default() },
            &[DemandeLigne { article_id, quantite: Some(1_000), configuration: None }],
        )
        .unwrap()
        .remove(0)
    }
}

fn champ_et_message<T: std::fmt::Debug>(r: Resultat<T>) -> (String, String) {
    match r {
        Err(e @ AppError::Validation { .. }) => {
            let AppError::Validation { ref champ, .. } = e else { unreachable!() };
            (champ.clone(), e.to_string())
        }
        autre => panic!("erreur de validation attendue, obtenu {autre:?}"),
    }
}

fn unite_u(conn: &Connection) -> (i64, i64) {
    let u = conn.query_row("SELECT id FROM unites WHERE code = 'u'", [], |r| r.get(0)).unwrap();
    let t20 = conn.query_row("SELECT id FROM taux_tva WHERE taux = 2000", [], |r| r.get(0)).unwrap();
    (u, t20)
}

/// Ouvrage « Escalier chêne posé » : CHE × 0,5 + pose × 6 (somme des composants).
fn escalier(conn: &Connection, che: i64, pose: i64, code: &str) -> SaisieArticle {
    let (u, t20) = unite_u(conn);
    SaisieArticle {
        code: Some(code.into()),
        designation: Some("Escalier chêne posé".into()),
        nature: Nature::Ouvrage,
        mode_prix: Some(ModePrix::Composants),
        unite_id: Some(u),
        taux_tva_id: Some(t20),
        composants: [(che, 500), (pose, 6_000)]
            .into_iter()
            .map(|(article_id, quantite)| SaisieComposant { article_id: Some(article_id), quantite: Some(quantite), perte: 0 })
            .collect(),
        ..Default::default()
    }
}

#[test]
fn ouvrage_avec_un_composant_fournisseur() {
    let mut j = Jura::new("ouvrage");
    let (che, het) = (j.article("CHE-27-SEC"), j.article("HET-27"));
    let (u, t20) = unite_u(&j.conn);
    let pose = SaisieArticle {
        code: Some("MO-POSE".into()),
        designation: Some("Pose".into()),
        unite_id: Some(u),
        taux_tva_id: Some(t20),
        prix_achat: Some(320_000),
        prix_vente: Some(520_000),
        ..Default::default()
    };
    let pose = repo::creer(&mut j.conn, pose).unwrap().id;
    let saisie = escalier(&j.conn, che, pose, "ESC-CHENE");
    let o = repo::creer(&mut j.conn, saisie.clone()).unwrap();
    // CHE : 1 850 € − 30 % = 1 295 € de coût, × 1,35 = 1 748,25 € ; la moitié, plus 6 × pose.
    assert_eq!((o.evaluation.cout, o.evaluation.prix_vente), (8_395_000, 11_861_250));
    let c = o.composants.iter().find(|c| c.article_id == che).unwrap();
    assert_eq!(
        (c.code.as_str(), c.catalogue.as_deref(), c.catalogue_id, c.cout_unitaire, c.prix_unitaire, c.prix),
        ("CHE-27-SEC", Some("Scierie du Jura"), Some(j.cat), 12_950_000, 17_482_500, 8_741_250)
    );
    assert_eq!(o.composants.iter().find(|c| c.article_id == pose).unwrap().catalogue, None, "composant de « Mes articles »");
    // La Bibliothèque, « Tarifs et promotions » et l'évaluation complète le lisent.
    assert_eq!(repo::lister(&j.conn, false).unwrap().iter().find(|l| l.id == o.id).unwrap().prix_vente, 11_861_250);
    assert!(prix::lister(&j.conn, None, false).is_ok());
    assert!(Catalogue::charger(&j.conn).unwrap().evaluer_tout().unwrap().iter().any(|(id, e)| *id == o.id && e.prix_vente == 11_861_250));
    // Fiche de l'article fournisseur : « Utilisé dans » ; simulateur de prix.
    let fiche = articles_fournisseurs::lire(&j.conn, che).unwrap();
    assert_eq!(fiche.utilise_dans.iter().map(|u| (u.code.as_str(), u.quantite)).collect::<Vec<_>>(), [("ESC-CHENE", 500)]);
    assert!(articles_fournisseurs::lire(&j.conn, het).unwrap().utilise_dans.is_empty());
    assert_eq!(prix::detailler(&j.conn, che, &ContextePrix::default(), 1_000).unwrap().propose.prix_unitaire, 17_482_500);

    // Réimport : le chêne passe à 1 900 € ; l'ouvrage suit (1 330 € × 1,35 = 1 795,50 €).
    j.reimporter("hausse.csv", &[&CHE.replace("1 850,00", "1 900,00"), HET, SAP, MEL, PLA]);
    assert_eq!(repo::lire(&j.conn, o.id).unwrap().evaluation.prix_vente, 12_097_500);

    // Réimport sans le chêne : l'aperçu prévient, le bilan aussi ; le fichier partiel non.
    let sans = j.d.fichier("sans-chene.csv", &csv(&[HET, SAP, MEL, PLA]));
    let lu = lire_tout(&sans, &j.r).unwrap();
    let etat = EtatCatalogue::charger(&j.conn, j.cat).unwrap();
    let touches = |partiel: bool| {
        analyse::comparer(&lu, &etat, &j.r, partiel).ouvrages_touches.into_iter().map(|t| (t.ouvrage, t.designation, t.composant)).collect::<Vec<_>>()
    };
    let attendu = vec![("ESC-CHENE".to_string(), "Escalier chêne posé".to_string(), "CHE-27-SEC".to_string())];
    assert_eq!(touches(false), attendu);
    assert!(touches(true).is_empty(), "un fichier partiel n'archive rien");
    let bilan = j.reimporter("sans-chene.csv", &[HET, SAP, MEL, PLA]);
    assert_eq!((bilan.compteurs.archives, bilan.ouvrages_touches.len()), (1, 1));
    // L'ouvrage reste lisible et chiffré ; son composant est marqué archivé.
    let o2 = repo::lire(&j.conn, o.id).unwrap();
    assert_eq!(o2.evaluation.prix_vente, 12_097_500);
    assert_eq!(o2.composants.iter().find(|c| c.article_id == che).unwrap().statut, Statut::Archive);
    assert!(repo::lister(&j.conn, false).is_ok() && prix::lister(&j.conn, None, false).is_ok());
    // Il s'enregistre encore tel quel ; un nouvel ouvrage ne peut plus prendre le chêne.
    repo::modifier(&mut j.conn, o.id, saisie.clone()).unwrap();
    let nouveau = escalier(&j.conn, che, pose, "ESC-2");
    let (champ, message) = champ_et_message(repo::creer(&mut j.conn, nouveau));
    assert_eq!(champ, "composants.0.articleId");
    assert!(message.contains("est archivé"), "{message}");
    // Le catalogue désactivé : plus de nouveau composant, l'ouvrage existant s'enregistre.
    j.conn.execute("UPDATE catalogues SET actif = 0 WHERE id = ?1", [j.cat]).unwrap();
    let nouveau = escalier(&j.conn, het, pose, "ESC-3");
    let (champ, message) = champ_et_message(repo::creer(&mut j.conn, nouveau));
    assert_eq!(champ, "composants.0.articleId");
    assert!(message.contains("Le catalogue « Scierie du Jura » est désactivé."), "{message}");
    repo::modifier(&mut j.conn, o.id, saisie).unwrap();
    // Un article lié vient toujours de « Mes articles ».
    let lie = SaisieArticle {
        designation: Some("Marche".into()),
        unite_id: Some(u),
        taux_tva_id: Some(t20),
        prix_vente: Some(100_000),
        associations: vec![SaisieAssociation { article_id: Some(het), type_association: Default::default(), quantite: None }],
        ..Default::default()
    };
    assert_eq!(champ_et_message(repo::creer(&mut j.conn, lie)).0, "associations.0.articleId");
}

#[test]
fn ligne_de_devis_d_un_article_fournisseur() {
    let mut j = Jura::new("devis");
    let (che, sap, pla) = (j.article("CHE-27-SEC"), j.article("SAP-RAB"), j.article("PLA-SUR"));
    // Prix de la famille liée, TVA de la famille liée (10 %) plutôt que celle du fichier (20 %).
    let p = j.preparer(None, che);
    assert_eq!(
        (p.ligne.code.as_deref(), p.ligne.nature.as_deref(), p.ligne.prix_unitaire, p.ligne.remise, p.ligne.cout_unitaire, p.taux_tva),
        (Some("CHE-27-SEC"), Some("fourniture"), 17_482_500, 0, Some(12_950_000), 1_000)
    );
    assert_eq!(p.ligne.unite.as_deref(), Some("m³"));
    // Sans famille liée : prix public, TVA du fichier.
    let s = j.preparer(None, sap);
    assert_eq!((s.ligne.prix_unitaire, s.ligne.cout_unitaire, s.taux_tva), (62_000, Some(55_800), 2_000));
    // Les règles voient les familles du fournisseur puis la famille liée.
    let mut catalogue = Catalogue::charger(&j.conn).unwrap();
    catalogue.ajouter_fournisseurs(&j.conn, &[che]).unwrap();
    let contexte = catalogue.contexte(che, 1_000);
    assert_eq!(contexte.article_familles, ["BOIS/FEUIL", "BOIS", "BOIS_MASSIF"]);
    assert_eq!((contexte.article_famille.as_deref(), contexte.article_nature.as_deref()), (Some("BOIS/FEUIL"), Some("fourniture")));

    // Remise client sur la famille « Bois massif » : −10 % sur l'article fournisseur lié.
    let client = crate::ventes::tests::particulier(&mut j.conn, "Dupont", None);
    crate::clients::repo_pour_tests::definir_remises(
        &mut j.conn,
        client,
        vec![RemiseClient { famille_id: Some(j.bois_massif), remise: 1_000, ..Default::default() }],
    );
    let p = j.preparer(Some(client), che);
    assert_eq!((p.ligne.prix_unitaire, p.ligne.remise, p.origine_prix), (17_482_500, 1_000, OriginePrix::RemiseClient));
    assert_eq!(j.preparer(Some(client), sap).ligne.remise, 0, "les Résineux ne sont pas liés");
    // Une règle sur la famille liée l'emporte (−15 %) ; elle apparaît dans « Pourquoi ce prix ? ».
    let regle = RegleDePrix {
        id: None,
        nom: "Bois massif −15 %".into(),
        priorite: 0,
        actif: true,
        condition: Some("'BOIS_MASSIF' IN article.familles".into()),
        action: ActionPrix::RemisePourcent,
        expression: Some("15".into()),
        bareme_id: None,
    };
    regles::enregistrer(&mut j.conn, regle).unwrap();
    let p = j.preparer(Some(client), che);
    assert_eq!((p.ligne.remise, p.origine_prix), (1_500, OriginePrix::Regle));
    let detail = prix::detailler(&j.conn, che, &ContextePrix { client_id: Some(client), ..Default::default() }, 1_000).unwrap();
    assert_eq!(detail.regles, ["Bois massif −15 %"]);

    // Sans prix public : « sur demande », et le point d'attention du devis.
    let d = j.preparer(Some(client), pla);
    assert!(d.sur_demande);
    assert_eq!(d.ligne.prix_unitaire, 0);
    let devis = crate::ventes::repo::creer(&mut j.conn, crate::ventes::tests::devis(client, vec![d.ligne])).unwrap();
    assert!(devis.avertissements.iter().any(|a| a.contains("Ligne 1 : prix sur demande")), "{:?}", devis.avertissements);

    // Émission : compte de la famille liée ; sinon celui de la nature ; la catégorie du client d'abord.
    // (Un autre client : `definir_remises` réécrit la fiche sans son adresse.)
    crate::ventes::tests::societe_complete(&j.conn);
    let client = crate::ventes::tests::particulier(&mut j.conn, "Martin", None);
    let lignes = vec![j.preparer(Some(client), che).ligne, j.preparer(Some(client), sap).ligne];
    let f = crate::ventes::repo::creer(&mut j.conn, crate::ventes::tests::facture(client, lignes.clone())).unwrap();
    let f = crate::ventes::tests::emettre(&mut j.conn, f.id).unwrap();
    let comptes = |f: &crate::ventes::model::DocumentDetail| f.lignes.iter().map(|l| l.compte_vente.clone().unwrap_or_default()).collect::<Vec<_>>();
    assert_eq!(comptes(&f), ["701", "707"]);
    j.conn.execute("INSERT INTO categories_comptables (nom, compte_vente) VALUES ('Export', '7082')", []).unwrap();
    j.conn.execute("UPDATE clients SET categorie_comptable_id = last_insert_rowid() WHERE id = ?1", [client]).unwrap();
    let g = crate::ventes::repo::creer(&mut j.conn, crate::ventes::tests::facture(client, lignes)).unwrap();
    assert_eq!(comptes(&crate::ventes::tests::emettre(&mut j.conn, g.id).unwrap()), ["7082", "7082"]);
}

#[test]
fn recherche_dans_les_catalogues_pour_les_lignes() {
    let mut j = Jura::new("recherche");
    j.conn.execute("INSERT INTO fournisseurs (code, raison_sociale, compte_collectif) VALUES ('FRS2', 'Bois de l''Est', '401')", []).unwrap();
    let tx = j.conn.transaction().unwrap();
    let est = catalogues::enregistrer(&tx, SaisieCatalogue { nom: "Bois de l'Est".into(), fournisseur_id: Some(2), actif: true, ..Default::default() }).unwrap();
    tx.commit().unwrap();
    let f = j.d.fichier("est.csv", &csv(&["CHE-27-SEC-L;Chêne sec 27 mm long;2 100,00;M3;BOIS;Bois;;;20;", "ERA-1;Érable 27 mm;1 300,00;M3;BOIS;Bois;;;20;"]));
    importer(&mut j.conn, est, &f, &reglages(&f), false).unwrap();
    let trouves = |conn: &Connection, texte: &str, limite: i64| {
        articles_fournisseurs::chercher_pour_lignes(conn, texte, limite)
            .unwrap()
            .into_iter()
            .map(|a| format!("{} {}", a.catalogue, a.code))
            .collect::<Vec<_>>()
    };
    // Code exact d'abord (quelle que soit la casse), puis début de code, puis par catalogue.
    assert_eq!(trouves(&j.conn, "che-27-sec", 8), ["Scierie du Jura CHE-27-SEC", "Bois de l'Est CHE-27-SEC-L"]);
    assert_eq!(trouves(&j.conn, "chene", 8), ["Bois de l'Est CHE-27-SEC-L", "Scierie du Jura CHE-27-SEC", "Scierie du Jura PLA-SUR"]);
    assert_eq!(trouves(&j.conn, "ÉRABLE", 8), ["Bois de l'Est ERA-1"], "sans accents ni casse");
    assert_eq!(trouves(&j.conn, "chene", 1).len(), 1);
    assert!(trouves(&j.conn, "  ", 8).is_empty());
    // Chaque résultat porte son prix, son coût, sa TVA et son unité.
    let che = articles_fournisseurs::chercher_pour_lignes(&j.conn, "CHE-27-SEC", 8).unwrap().remove(0);
    assert_eq!(
        (che.prix_vente, che.cout, che.taux_tva, che.unite.as_str(), che.nature, che.catalogue_id, che.sur_demande),
        (17_482_500, 12_950_000, Some(1_000), "m³", "fourniture", j.cat, false)
    );
    assert!(articles_fournisseurs::chercher_pour_lignes(&j.conn, "plateau", 8).unwrap()[0].sur_demande);
    // Article archivé, catalogue désactivé : plus proposés.
    j.conn.execute("UPDATE articles SET statut = 'archive' WHERE id = ?1", [che.id]).unwrap();
    assert_eq!(trouves(&j.conn, "chene", 8), ["Bois de l'Est CHE-27-SEC-L", "Scierie du Jura PLA-SUR"]);
    j.conn.execute("UPDATE catalogues SET actif = 0 WHERE id = ?1", [est]).unwrap();
    assert_eq!(trouves(&j.conn, "chene", 8), ["Scierie du Jura PLA-SUR"]);
}
