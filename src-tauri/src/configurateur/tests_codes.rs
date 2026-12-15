//! Tests de l'étape U5 : codes de configuration écrits par le gabarit du modèle et relus,
//! contrôles du gabarit, liste de codes collée, commande fournisseur d'un produit configuré.

use rusqlite::Connection;
use serde_json::{json, Value};

use super::code::{self, analyser, CodeColle};
use super::etat::SaisieConfiguration;
use super::exemple::{self, Exemple};
use super::{evaluer, modeles, questions, DemandeConfiguration, EtatConfiguration};
use crate::db::ouvrir_en_memoire;
use crate::error::{AppError, Resultat};

fn fenetre() -> (Connection, i64, i64) {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let bilan = exemple::installer_exemple(&mut conn, Exemple::Fenetre).unwrap();
    let modele: i64 = conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [bilan.article_id], |r| r.get(0)).unwrap();
    (conn, bilan.article_id, modele)
}

/// Codes externes des essences et des ouvertures de vantail.
fn codes_externes(conn: &Connection) {
    for (question, reponse, externe) in [
        ("essence", "chene", "CH"),
        ("essence", "pin", "PI"),
        ("essence", "meleze", "ME"),
        ("ouverture", "oscillo_g", "OG"),
        ("ouverture", "oscillo_d", "OD"),
        ("ouverture", "francaise_g", "FG"),
        ("ouverture", "francaise_d", "FD"),
        ("ouverture", "soufflet", "SO"),
        ("ouverture", "fixe", "FX"),
    ] {
        let n = conn
            .execute(
                "UPDATE questions_reponses SET code_externe = ?3 WHERE code = ?2 AND question_id = (SELECT id FROM questions WHERE code = ?1)",
                [question, reponse, externe],
            )
            .unwrap();
        assert_eq!(n, 1, "{question}.{reponse}");
    }
}

fn gabarit(conn: &mut Connection, modele: i64, g: Option<&str>, imprimer: bool) -> Resultat<()> {
    let mut m = modeles::lire(conn, modele)?.modele;
    m.gabarit_code = g.map(String::from);
    m.imprimer_code = imprimer;
    modeles::enregistrer(conn, m).map(|_| ())
}

fn champ<T: std::fmt::Debug>(r: Resultat<T>) -> (String, String) {
    match r {
        Err(AppError::Validation { champ, message } | AppError::Doublon { champ, message }) => (champ, message),
        autre => panic!("erreur attendue, obtenu {autre:?}"),
    }
}

fn essai(conn: &Connection, article_id: i64, saisie: SaisieConfiguration) -> EtatConfiguration {
    evaluer(conn, &DemandeConfiguration { article_id, saisie, ..Default::default() }).unwrap()
}

fn saisie(v: Value) -> SaisieConfiguration {
    serde_json::from_value(v).unwrap()
}

const GABARIT: &str = "{essence}{largeur:4}{hauteur:4}-{vantaux[1].ouverture}{vantaux[2].ouverture}{pose:P/-}";

#[test]
fn gabarits_analyses_et_controles() {
    // Analyse : accolades doublées, formats, rangs des sous-produits.
    assert_eq!(analyser("{{X}}-{essence}").unwrap().len(), 2);
    for (g, morceau) in [
        ("FEN-", "aucun champ"),
        ("{essence", "non fermée"),
        ("essence}", "sans « { »"),
        ("{largeur:x}", "un nombre de chiffres"),
        ("{pose:P/p}", "deux textes différents"),
        ("{vantaux.ouverture}", "avec son rang"),
        ("{Essence}", "code d'une question"),
        ("{article:4}", "sans format"),
    ] {
        let m = analyser(g).unwrap_err();
        assert!(m.contains(morceau), "{g} : {m}");
    }

    let (mut conn, _, modele) = fenetre();
    // Sans codes externes : la liste des réponses à coder.
    let (c, m) = champ(gabarit(&mut conn, modele, Some("{essence}-{largeur}"), false));
    assert_eq!((c.as_str(), m.as_str()), ("gabaritCode", "{essence} : donnez un code externe aux réponses de « Essence de bois » : Chêne, Pin, Mélèze."));
    codes_externes(&conn);
    for (g, attendu) in [
        ("{largeur}{hauteur}", "{largeur}{hauteur} : deux champs collés ne se relisent pas toujours"),
        ("{teinte}", "{teinte} : « teinte » n'est pas une question de ce modèle."),
        ("{volets[1].lame}", "n'est pas une question du sous-produit « volets[1] »"),
        ("{essence:4}", "s'écrit sans format"),
        ("{largeur:P/-}", "un nombre s'écrit tel quel ou sur n chiffres"),
        ("{article}{essence}", "{article}{essence} : deux champs collés"),
        ("{vitrage}", "donnez un code externe aux réponses de « Vitrage »"),
    ] {
        let (c, m) = champ(gabarit(&mut conn, modele, Some(g), false));
        assert!(c == "gabaritCode" && m.contains(attendu), "{g} : {c} {m}");
    }
    // Imprimer sans gabarit : refusé ; un gabarit juste s'enregistre et se relit.
    assert_eq!(champ(gabarit(&mut conn, modele, None, true)).0, "imprimerCode");
    gabarit(&mut conn, modele, Some(GABARIT), true).unwrap();
    let m = modeles::lire(&conn, modele).unwrap().modele;
    assert_eq!((m.gabarit_code.as_deref(), m.imprimer_code), (Some(GABARIT), true));

    // Une question citée ne perd pas ses codes externes, ni leur unicité.
    let id: i64 = conn.query_row("SELECT id FROM questions WHERE code = 'essence'", [], |r| r.get(0)).unwrap();
    let mut q = questions::lire(&conn, id).unwrap().question;
    q.reponses[1].code_externe = Some("ch".into());
    assert_eq!(champ(questions::enregistrer(&mut conn, q.clone())), ("reponses.1.codeExterne".into(), "Deux réponses portent ce code externe.".into()));
    q.reponses[1].code_externe = None;
    let (c, m) = champ(questions::enregistrer(&mut conn, q));
    assert_eq!(c, "reponses");
    assert!(m.starts_with("Code de configuration du modèle « Fenêtre bois") && m.contains("Pin"), "{m}");
}

#[test]
fn code_ecrit_et_relu() {
    let (mut conn, fen, modele) = fenetre();
    codes_externes(&conn);
    // Sans gabarit : pas de code.
    let e = essai(&conn, fen, saisie(json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } })));
    assert_eq!((e.code.as_deref(), e.configuration["code"].clone()), (None, Value::Null));
    gabarit(&mut conn, modele, Some(GABARIT), false).unwrap();

    // Écrit : réponses par défaut comprises ; un vantail absent n'écrit rien.
    let e = essai(&conn, fen, saisie(json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } })));
    assert_eq!((e.code.as_deref(), e.code_absent.as_deref()), (Some("CH12001450-OGOG-"), None));
    assert_eq!((e.configuration["code"].as_str(), e.configuration["codeImprime"].as_bool()), (Some("CH12001450-OGOG-"), Some(false)));
    let un = essai(&conn, fen, saisie(json!({ "reponses": { "largeur": 800, "hauteur": 1450, "composition": "1v" } })));
    assert_eq!(un.code.as_deref(), Some("CH08001450-OG-"));
    // Trop grand pour 4 chiffres : pas de code, et pourquoi.
    conn.execute("UPDATE modeles_configuration SET gabarit_code = '{essence}{largeur:3}' WHERE id = ?1", [modele]).unwrap();
    let e = essai(&conn, fen, saisie(json!({ "reponses": { "largeur": 1200, "hauteur": 1450 } })));
    assert_eq!((e.code, e.code_absent.as_deref()), (None, Some("« Largeur » : 1200 ne tient pas sur 3 chiffres.")));
    gabarit(&mut conn, modele, Some(GABARIT), false).unwrap();

    // Relu (casse ignorée) puis réévalué : mêmes réponses, même code, même prix.
    let lu = code::lire_code(&conn, "pi08001200-fxsop", Some(fen), None, false).unwrap();
    assert_eq!(lu.article_id, fen);
    assert_eq!(
        serde_json::to_value(&lu.saisie).unwrap(),
        json!({ "reponses": { "essence": "pin", "largeur": 800, "hauteur": 1200, "pose": true },
                "sousProduits": { "vantaux": [ { "reponses": { "ouverture": "fixe" }, "sousProduits": {} }, { "reponses": { "ouverture": "soufflet" }, "sousProduits": {} } ] } })
    );
    let e = essai(&conn, fen, lu.saisie);
    assert_eq!(e.code.as_deref(), Some("PI08001200-FXSOP"));
    let direct = essai(
        &conn,
        fen,
        saisie(json!({ "reponses": { "essence": "pin", "largeur": 800, "hauteur": 1200, "pose": true },
                       "sousProduits": { "vantaux": [ { "reponses": { "ouverture": "fixe" } }, { "reponses": { "ouverture": "soufflet" } } ] } })),
    );
    assert_eq!(e.prix.prix_unitaire, direct.prix.prix_unitaire);

    // Sans article : le seul produit dont le gabarit lit ce code.
    assert_eq!(code::lire_code(&conn, "CH12001450-OGOG-", None, None, false).unwrap().code, "FEN-BOIS-SM");

    // Ce qui ne se lit pas, à l'endroit le plus loin atteint.
    let refus = |t: &str| champ(code::lire_code(&conn, t, Some(fen), None, false)).1;
    assert_eq!(refus("X912001450-OGOG-"), "« X9 » n'est pas un code de « Essence de bois » : CH, PI, ME.");
    assert_eq!(refus("CH12001450-OGZZ-"), "« ZZ » n'est pas un code de « Ouverture » après « CH12001450-OG » : OG, OD, FG, FD, SO, FX.");
    assert_eq!(refus("CH1200"), "« Hauteur » (4 chiffres) manque à la fin du code.");
    assert_eq!(refus("CH12001450-OGOG-Z"), "« Z » en trop à la fin du code après « CH12001450-OGOG- ».");
    assert_eq!(refus("CH12001450+OGOG-"), "« - » attendu après « CH12001450 », pas « +OGOG- ».");
    assert_eq!(refus("  "), "Tapez un code.");

    // Le code de l'article dans le gabarit : reconnu sans article.
    gabarit(&mut conn, modele, Some("{article}/{essence}-{largeur}x{hauteur}"), false).unwrap();
    let e = essai(&conn, fen, saisie(json!({ "reponses": { "essence": "meleze", "largeur": 1000, "hauteur": 1250 } })));
    assert_eq!(e.code.as_deref(), Some("FEN-BOIS-SM/ME-1000x1250"));
    let lu = code::lire_code(&conn, "fen-bois-sm/me-1000x1250", None, None, false).unwrap();
    assert_eq!((lu.code.as_str(), lu.saisie.reponses.get("largeur")), ("FEN-BOIS-SM", Some(&json!(1000))));
    assert_eq!(champ(code::lire_code(&conn, "ZZZ", None, None, false)).1, "Un code d'article (FEN-BOIS-SM) attendu, pas « ZZZ ».", "un seul produit candidat : sa raison");
}

#[test]
fn liste_collee_et_commande_fournisseur() {
    let (mut conn, fen, modele) = fenetre();
    codes_externes(&conn);
    gabarit(&mut conn, modele, Some(GABARIT), true).unwrap();
    crate::ventes::tests::societe_complete(&conn);
    let t20 = crate::ventes::tests::taux(&conn, 2000);
    let client = crate::ventes::tests::particulier(&mut conn, "Dupont", Some(t20));
    let contexte = crate::ventes::model::ContexteLignes { client_id: Some(client), ..Default::default() };

    // Trois codes collés : deux lignes préparées (la pose en sous-ligne), un refus expliqué.
    let colles = [
        CodeColle { texte: "CH12001450-OGOG-".into(), quantite: Some(2_000), brut: None },
        CodeColle { texte: "PI08001200-FXSOP".into(), quantite: None, brut: None },
        CodeColle { texte: "XX".into(), quantite: None, brut: None },
    ];
    let r = code::preparer_lignes(&conn, &contexte, &colles).unwrap();
    assert_eq!(r.iter().map(|x| (x.ligne.is_some(), x.erreur.is_some())).collect::<Vec<_>>(), [(true, false), (true, false), (false, true)]);
    assert!(r[2].erreur.as_deref().unwrap().contains("« XX »"), "{:?}", r[2].erreur);
    let p0 = r[0].ligne.clone().unwrap();
    let p1 = r[1].ligne.clone().unwrap();
    assert_eq!((p0.ligne.quantite, p0.ligne.article_id), (2_000, Some(fen)));
    assert_eq!(p0.ligne.configuration.as_ref().unwrap()["code"].as_str(), Some("CH12001450-OGOG-"));
    assert!(p1.sous_lignes.iter().any(|s| s.ligne.code.as_deref() == Some("MO-POSE")), "la pose en sous-ligne");
    let trop: Vec<CodeColle> = (0..=code::CODES_MAX).map(|_| CodeColle { texte: "CH".into(), quantite: None, brut: None }).collect();
    assert_eq!(champ(code::preparer_lignes(&conn, &contexte, &trop)).0, "codes");

    // Devis accepté, commandé au fournisseur : le code, le texte et les réponses, au coût configuré.
    let lignes = vec![p0.ligne.clone()];
    let d = crate::ventes::repo::creer(&mut conn, crate::ventes::tests::devis(client, lignes)).unwrap();
    crate::ventes::tests::etat(&mut conn, d.id, crate::ventes::Action::Finaliser).unwrap();
    let d = crate::ventes::tests::etat(&mut conn, d.id, crate::ventes::Action::Accepter).unwrap();
    let menuisier = crate::fournisseurs::repo::creer(
        &mut conn,
        crate::fournisseurs::model::SaisieFournisseur { raison_sociale: Some("Menuiserie du Jura".into()), ..Default::default() },
    )
    .unwrap()
    .id;
    conn.execute("INSERT INTO articles_fournisseurs (article_id, fournisseur_id, prix_achat, principal) VALUES (?1, ?2, 1, 1)", [fen, menuisier]).unwrap();
    let p = crate::achats::transferts::proposer_commandes(&conn, d.id).unwrap();
    assert_eq!(p.lignes.iter().map(|l| (l.code.as_str(), l.designation.as_str())).collect::<Vec<_>>(), [("CH12001450-OGOG-", d.lignes[0].designation.as_str())]);
    let choix = vec![crate::achats::model::ChoixCommande { ligne_vente_id: p.lignes[0].ligne_vente_id, article_id: fen, fournisseur_id: menuisier, quantite: 2_000 }];
    let c = crate::achats::transferts::creer_commandes(
        &mut conn,
        crate::achats::model::DemandeCommandes { document_vente_id: d.id, lieu_livraison: crate::achats::LieuLivraison::Entreprise, date_livraison: None, lignes: choix },
    )
    .unwrap();
    let a = crate::achats::repo::lire(&conn, c[0].id).unwrap();
    let l = &a.lignes[0];
    assert_eq!((l.code.as_deref(), l.designation.as_str()), (Some("CH12001450-OGOG-"), d.lignes[0].designation.as_str()));
    assert!(l.description.as_deref().is_some_and(|x| x.contains("Largeur : 1200 mm")), "{:?}", l.description);
    assert_eq!((l.prix_unitaire, l.remise), (d.lignes[0].cout_unitaire.unwrap(), 0), "au coût configuré, pas au prix de l'article de base");
}

#[test]
fn gabarit_et_codes_partages() {
    let (mut conn, _, modele) = fenetre();
    codes_externes(&conn);
    gabarit(&mut conn, modele, Some(GABARIT), true).unwrap();
    let f = super::partage::exporter(&conn, modele).unwrap();
    let f = super::partage::lire_json(&serde_json::to_string_pretty(&f).unwrap()).unwrap();
    let racine = f.modeles.iter().find(|m| m.code == "FEN-BOIS").unwrap();
    assert_eq!((racine.gabarit_code.as_deref(), racine.imprimer_code), (Some(GABARIT), true));
    let pin = f.questions.iter().find(|q| q.code == "essence").unwrap().reponses.iter().find(|r| r.code == "pin").unwrap();
    assert_eq!(pin.code_externe.as_deref(), Some("PI"));

    // Dans une base neuve : le même code s'écrit.
    let mut autre = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut autre).unwrap();
    let tx = autre.transaction().unwrap();
    let b = super::partage::importer_dans(&tx, &f).unwrap();
    tx.commit().unwrap();
    let e = essai(&autre, b.produit_ids[0], saisie(json!({ "reponses": { "essence": "pin", "largeur": 1200, "hauteur": 1450 } })));
    assert_eq!((e.code.as_deref(), e.configuration["codeImprime"].as_bool()), (Some("PI12001450-OGOG-"), Some(true)));
}
