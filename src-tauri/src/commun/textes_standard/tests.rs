use std::collections::BTreeSet;

use rusqlite::Connection;

use super::*;
use crate::commun::textes::{self, traduit, TexteTraduit};
use crate::db::ouvrir_en_memoire;

/// La valeur d'un champ dans une base neuve (fins de ligne ramenées à LF : une migration lue en
/// CRLF les garde).
fn valeur(conn: &Connection, table: &str, cle: &str, id: &dyn ToSql, champ: &str) -> Option<String> {
    conn.query_row(&format!("SELECT {champ} FROM {table} WHERE {cle} = ?1"), [id], |r| r.get::<_, Option<String>>(0))
        .unwrap_or_else(|e| panic!("{table}.{champ} : {e}"))
        .map(|v| v.replace("\r\n", "\n"))
}

fn cle_de(table: &str) -> &'static str {
    match TEXTES.iter().find(|(t, _, _)| *t == table).map(|(_, l, _)| *l) {
        Some(Ligne::ParCle(c)) => c,
        _ => "id",
    }
}

fn compter(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).unwrap()
}

/// Les noms `{…}` d'un texte.
fn variables(texte: &str) -> BTreeSet<String> {
    let mut noms = BTreeSet::new();
    let mut reste = texte;
    while let Some(i) = reste.find('{') {
        let Some(fin) = reste[i..].find('}') else { break };
        noms.insert(reste[i + 1..i + fin].to_string());
        reste = &reste[i + fin + 1..];
    }
    noms
}

#[test]
fn textes_identiques_aux_migrations() {
    let conn = ouvrir_en_memoire();
    let fr = textes(Langue::Fr);
    // Chaque texte standard est exactement celui que les migrations écrivent.
    for s in &fr {
        match s.ligne {
            Some(id) => assert_eq!(valeur(&conn, s.table, cle_de(s.table), &id, s.champ).as_deref(), Some(s.texte.as_str()), "{}.{} ({id})", s.table, s.champ),
            None => assert!(METIERS.iter().any(|m| m.dechets == s.texte), "texte de déchets sans métier : {}", s.texte),
        }
    }
    // Chaque métier a son texte de déchets, identique.
    for m in METIERS {
        assert_eq!(dechets(m.code, Langue::Fr).as_deref(), Some(m.dechets), "{}", m.code);
    }
    // Et rien ne manque : tout texte configurable non vide d'une base neuve est un texte standard.
    for (table, ligne, champs) in TEXTES {
        let cle = match ligne {
            Ligne::ParCle(c) => *c,
            Ligne::Unique => "id",
        };
        for champ in *champs {
            let lignes: Vec<(i64, Option<String>)> = conn
                .prepare(&format!("SELECT {cle}, {champ} FROM {table}"))
                .unwrap()
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            for (id, v) in lignes.into_iter().filter(|(_, v)| v.as_deref().is_some_and(|v| !v.trim().is_empty())) {
                assert!(
                    fr.iter().any(|s| s.table == *table && s.champ == *champ && s.ligne == Some(id)),
                    "{table}.{champ} ({id}) n'est pas un texte standard : {v:?}"
                );
            }
        }
    }
    // Libellés d'une nouvelle société : ceux des migrations.
    for l in libelles(Langue::Fr) {
        let cle: &dyn ToSql = match &l.cle {
            Cle::Id(id) => id,
            Cle::Code(code) => code,
        };
        assert_eq!(valeur(&conn, l.table, l.colonne_cle, cle, l.colonne).as_deref(), Some(l.texte.as_str()), "{}.{}", l.table, l.colonne);
    }
    for (table, colonne) in [("unites", "libelle"), ("modeles_email", "nom"), ("categories_comptables", "nom"), ("niveaux_relance", "libelle"), ("moyens_paiement", "libelle")] {
        let n = libelles(Langue::Fr).iter().filter(|l| l.table == table && l.colonne == colonne).count() as i64;
        assert_eq!(compter(&conn, &format!("SELECT count(*) FROM {table}")), n, "{table} : chaque ligne a son libellé");
    }
}

#[test]
fn traductions_completes_et_variables_identiques() {
    let fr = textes(Langue::Fr);
    for langue in [Langue::EnGb, Langue::EsEs] {
        let traduits = textes(langue);
        assert_eq!(traduits.len(), fr.len());
        for (f, t) in fr.iter().zip(&traduits) {
            assert_eq!((f.table, f.ligne, f.champ), (t.table, t.ligne, t.champ));
            assert_ne!(f.texte, t.texte, "{} : texte non traduit ({}.{})", langue.code(), f.table, f.champ);
            assert_eq!(variables(&f.texte), variables(&t.texte), "{} : variables de {}.{}", langue.code(), f.table, f.champ);
        }
        let libelles_fr = libelles(Langue::Fr);
        let libelles_l = libelles(langue);
        assert_eq!(libelles_l.len(), libelles_fr.len());
        for (f, t) in libelles_fr.iter().zip(&libelles_l) {
            assert_eq!((f.table, f.cle, f.colonne), (t.table, t.cle, t.colonne));
        }
        assert_ne!(libelles_l[0].texte, libelles_fr[0].texte, "{} : libellés traduits", langue.code());
    }
}

/// Le texte standard d'un champ dans une langue.
fn standard(langue: Langue, table: &str, ligne: i64, champ: &str) -> String {
    let i = textes(Langue::Fr).iter().position(|s| s.table == table && s.ligne == Some(ligne) && s.champ == champ).unwrap();
    textes(langue).swap_remove(i).texte
}

fn francais(conn: &Connection, table: &str, id: i64, champ: &str) -> String {
    conn.query_row(&format!("SELECT {champ} FROM {table} WHERE {} = ?1", cle_de(table)), [id], |r| r.get(0)).unwrap()
}

fn t(champ: &str, langue: &str, texte: &str) -> TexteTraduit {
    TexteTraduit { champ: champ.into(), langue: langue.into(), texte: texte.into() }
}

#[test]
fn mise_en_place_a_l_ouverture() {
    let mut conn = ouvrir_en_memoire();
    mettre_en_place(&conn).unwrap();
    let attendues = textes(Langue::Fr).iter().filter(|s| s.ligne.is_some()).count() as i64 * 2;
    assert_eq!(compter(&conn, "SELECT count(*) FROM textes_traduits WHERE francais_standard IS NOT NULL"), attendues);

    // Un devis en anglais, une relance en espagnol, une mention de TVA : la traduction standard.
    let objet = francais(&conn, "modeles_email", 1, "objet");
    assert_eq!(traduit(&conn, "modeles_email", 1, "objet", Langue::EnGb, &objet), standard(Langue::EnGb, "modeles_email", 1, "objet"));
    let lettre = francais(&conn, "niveaux_relance", 2, "corps_lettre");
    assert_eq!(traduit(&conn, "niveaux_relance", 2, "corps_lettre", Langue::EsEs, &lettre), standard(Langue::EsEs, "niveaux_relance", 2, "corps_lettre"));
    let mention = francais(&conn, "taux_tva", 5, "mention");
    assert_eq!(traduit(&conn, "taux_tva", 5, "mention", Langue::EnGb, &mention), standard(Langue::EnGb, "taux_tva", 5, "mention"));
    assert_eq!(traduit(&conn, "taux_tva", 5, "mention", Langue::Fr, &mention), mention);

    // Idempotent : une deuxième ouverture n'écrit rien.
    let avant = conn.total_changes();
    mettre_en_place(&conn).unwrap();
    assert_eq!(conn.total_changes(), avant);

    // Une traduction saisie n'est jamais remplacée ; renvoyée telle quelle, une traduction
    // automatique le reste.
    textes::enregistrer(&mut conn, "taux_tva", 1, vec![t("libelle", "en-GB", "Standard rate"), t("libelle", "es-ES", &standard(Langue::EsEs, "taux_tva", 1, "libelle"))]).unwrap();
    mettre_en_place(&conn).unwrap();
    let source = |langue: &str| -> Option<String> {
        conn.query_row(
            "SELECT francais_standard FROM textes_traduits WHERE table_nom = 'taux_tva' AND ligne_id = 1 AND champ = 'libelle' AND langue = ?1",
            [langue],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(traduit(&conn, "taux_tva", 1, "libelle", Langue::EnGb, "TVA 20 %"), "Standard rate");
    assert_eq!(source("en-GB"), None, "saisie");
    assert_eq!(source("es-ES").as_deref(), Some("TVA 20 %"), "toujours automatique");

    // Le français change : la traduction automatique ne sert plus, tout de suite, et part à
    // l'ouverture suivante ; la traduction saisie reste.
    conn.execute("UPDATE taux_tva SET libelle = 'TVA normale' WHERE id = 1", []).unwrap();
    assert_eq!(traduit(&conn, "taux_tva", 1, "libelle", Langue::EsEs, "TVA normale"), "TVA normale");
    assert_eq!(traduit(&conn, "taux_tva", 1, "libelle", Langue::EnGb, "TVA normale"), "Standard rate");
    assert_eq!(textes::lire(&conn, "taux_tva", 1).unwrap(), vec![t("libelle", "en-GB", "Standard rate")]);
    mettre_en_place(&conn).unwrap();
    assert_eq!(compter(&conn, "SELECT count(*) FROM textes_traduits WHERE table_nom = 'taux_tva' AND ligne_id = 1"), 1);
    // Revenu au texte standard : sa traduction revient (l'anglais saisi reste).
    conn.execute("UPDATE taux_tva SET libelle = 'TVA 20 %' WHERE id = 1", []).unwrap();
    mettre_en_place(&conn).unwrap();
    assert_eq!(traduit(&conn, "taux_tva", 1, "libelle", Langue::EsEs, "TVA 20 %"), standard(Langue::EsEs, "taux_tva", 1, "libelle"));
    assert_eq!(traduit(&conn, "taux_tva", 1, "libelle", Langue::EnGb, "TVA 20 %"), "Standard rate");

    // Une traduction modifiée devient saisie ; vidée, elle reste vide (le français est utilisé) et
    // la traduction standard ne revient pas.
    textes::enregistrer(&mut conn, "modeles_email", 4, vec![t("objet", "en-GB", "Invoice {numero}"), t("objet", "es-ES", "")]).unwrap();
    mettre_en_place(&conn).unwrap();
    let objet = francais(&conn, "modeles_email", 4, "objet");
    assert_eq!(traduit(&conn, "modeles_email", 4, "objet", Langue::EnGb, &objet), "Invoice {numero}");
    assert_eq!(traduit(&conn, "modeles_email", 4, "objet", Langue::EsEs, &objet), objet);
    assert_eq!(textes::lire(&conn, "modeles_email", 4).unwrap().iter().filter(|t| t.champ == "objet").count(), 1);

    // Français changé puis anglais saisi : l'espagnol automatique, que l'écran ne montrait plus,
    // n'est pas gardé vide ; il revient avec le texte standard.
    conn.execute("UPDATE niveaux_relance SET objet_email = 'Petit rappel' WHERE niveau = 1", []).unwrap();
    textes::enregistrer(&mut conn, "niveaux_relance", 1, vec![t("objet_email", "en-GB", "Gentle reminder"), t("objet_email", "es-ES", "")]).unwrap();
    assert_eq!(compter(&conn, "SELECT count(*) FROM textes_traduits WHERE table_nom = 'niveaux_relance' AND ligne_id = 1 AND champ = 'objet_email'"), 1);
    conn.execute("UPDATE niveaux_relance SET objet_email = 'Rappel de paiement : {entreprise}' WHERE niveau = 1", []).unwrap();
    mettre_en_place(&conn).unwrap();
    let objet = "Rappel de paiement : {entreprise}";
    assert_eq!(traduit(&conn, "niveaux_relance", 1, "objet_email", Langue::EsEs, objet), standard(Langue::EsEs, "niveaux_relance", 1, "objet_email"));
    assert_eq!(traduit(&conn, "niveaux_relance", 1, "objet_email", Langue::EnGb, objet), "Gentle reminder");

    // Une traduction automatique d'une ancienne version suit la traduction standard.
    conn.execute("UPDATE textes_traduits SET texte = 'Old' WHERE table_nom = 'parametres_documents' AND champ = 'escompte' AND langue = 'en-GB'", []).unwrap();
    mettre_en_place(&conn).unwrap();
    let escompte = francais(&conn, "parametres_documents", 1, "escompte");
    assert_eq!(traduit(&conn, "parametres_documents", 1, "escompte", Langue::EnGb, &escompte), standard(Langue::EnGb, "parametres_documents", 1, "escompte"));
}

#[test]
fn fins_de_ligne_et_texte_de_dechets() {
    let conn = ouvrir_en_memoire();
    // Une base créée depuis des migrations en CRLF : le texte reste standard.
    conn.execute("UPDATE niveaux_relance SET corps_email = replace(replace(corps_email, char(13), ''), char(10), char(13) || char(10)) WHERE niveau = 1", [])
        .unwrap();
    // Texte de gestion des déchets d'un métier, repris par l'assistant.
    conn.execute("UPDATE parametres_documents SET mention_dechets = ?1", [crate::parametres::metiers::metier_de("plomberie").unwrap().dechets]).unwrap();
    mettre_en_place(&conn).unwrap();
    let corps = francais(&conn, "niveaux_relance", 1, "corps_email");
    assert!(corps.contains("\r\n"));
    assert_eq!(traduit(&conn, "niveaux_relance", 1, "corps_email", Langue::EnGb, &corps), standard(Langue::EnGb, "niveaux_relance", 1, "corps_email"));
    let mention = francais(&conn, "parametres_documents", 1, "mention_dechets");
    assert_eq!(traduit(&conn, "parametres_documents", 1, "mention_dechets", Langue::EsEs, &mention), dechets("plomberie", Langue::EsEs).unwrap());
    // Saisi dans un formulaire (fins de ligne LF) : toujours le même texte.
    assert_eq!(traduit(&conn, "niveaux_relance", 1, "corps_email", Langue::EnGb, &corps.replace("\r\n", "\n")), standard(Langue::EnGb, "niveaux_relance", 1, "corps_email"));
}

#[test]
fn listes_dans_la_langue_de_l_interface() {
    let conn = ouvrir_en_memoire();
    mettre_en_place(&conn).unwrap();
    let taux = crate::parametres::tva::lister(&conn, Langue::EnGb).unwrap();
    let t1 = taux.iter().find(|t| t.id == 1).unwrap();
    assert_eq!((t1.libelle.as_str(), t1.libelle_affiche.as_str()), ("TVA 20 %", standard(Langue::EnGb, "taux_tva", 1, "libelle").as_str()));
    let francais = crate::parametres::tva::lister(&conn, Langue::Fr).unwrap();
    assert!(francais.iter().all(|t| t.libelle_affiche == t.libelle));

    let conditions = crate::parametres::reglements::lister_conditions(&conn, Langue::EsEs).unwrap();
    let c1 = conditions.iter().find(|c| c.id == Some(1)).unwrap();
    assert_eq!((c1.libelle.as_str(), c1.libelle_affiche.as_str()), ("À réception", standard(Langue::EsEs, "conditions_paiement", 1, "libelle").as_str()));

    let modeles = crate::email::modeles::lister(&conn, Langue::EnGb).unwrap();
    let devis = modeles.iter().find(|m| m.id == Some(1)).unwrap();
    assert_eq!(devis.objet, "Devis {numero} – {entreprise}");
    assert_eq!(devis.objet_affiche, standard(Langue::EnGb, "modeles_email", 1, "objet"));
}

#[test]
fn libelles_d_une_nouvelle_societe() {
    let conn = ouvrir_en_memoire();
    // Un libellé déjà changé ne bouge pas.
    conn.execute("UPDATE unites SET libelle = 'heure(s)' WHERE code = 'h'", []).unwrap();
    localiser_nouvelle_societe(&conn, Langue::EnGb).unwrap();
    let lire = |sql: &str| -> String { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
    let anglais = libelles(Langue::EnGb);
    let attendu = |table: &str, colonne: &str, cle: Cle| anglais.iter().find(|l| l.table == table && l.colonne == colonne && l.cle == cle).unwrap().texte.clone();
    assert_eq!(lire("SELECT libelle FROM unites WHERE code = 'm²'"), attendu("unites", "libelle", Cle::Code("m²")));
    assert_eq!(lire("SELECT libelle FROM unites WHERE code = 'h'"), "heure(s)");
    assert_eq!(lire("SELECT nom FROM catalogues WHERE code = 'MES_ARTICLES'"), attendu("catalogues", "nom", Cle::Code("MES_ARTICLES")));
    assert_eq!(lire("SELECT nom FROM modeles_email WHERE id = 1"), attendu("modeles_email", "nom", Cle::Id(1)));
    assert_eq!(lire("SELECT nom FROM categories_comptables WHERE id = 2"), attendu("categories_comptables", "nom", Cle::Id(2)));
    assert_eq!(lire("SELECT libelle FROM niveaux_relance WHERE niveau = 3"), attendu("niveaux_relance", "libelle", Cle::Id(3)));
    assert_eq!(lire("SELECT libelle FROM moyens_paiement WHERE code = 'cheque'"), attendu("moyens_paiement", "libelle", Cle::Code("cheque")));
    // Restent en français : plan comptable, journaux, préfixes de numérotation, textes configurables.
    assert_eq!(lire("SELECT libelle FROM journaux WHERE code = 'VE'"), "Ventes");
    assert_eq!(lire("SELECT format FROM sequences WHERE cle = 'devis'"), "D{AAAA}-{N:4}");
    assert_eq!(lire("SELECT libelle FROM taux_tva WHERE id = 1"), "TVA 20 %");
    assert_eq!(lire("SELECT libelle FROM comptes WHERE numero = '411'"), {
        let neuve = ouvrir_en_memoire();
        neuve.query_row("SELECT libelle FROM comptes WHERE numero = '411'", [], |r| r.get::<_, String>(0)).unwrap()
    });

    // En français, rien ne change.
    let conn = ouvrir_en_memoire();
    let avant = conn.total_changes();
    localiser_nouvelle_societe(&conn, Langue::Fr).unwrap();
    assert_eq!(conn.total_changes(), avant);
}

#[test]
fn libelles_d_une_nouvelle_societe_suivent_un_changement_de_langue() {
    // Assistant de démarrage (phase 7) : anglais, puis espagnol, puis retour au français.
    let conn = ouvrir_en_memoire();
    let lire = |sql: &str| -> String { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
    let attendu = |l: Langue, table: &str, cle: Cle| libelles(l).into_iter().find(|x| x.table == table && x.cle == cle).unwrap().texte;
    localiser_nouvelle_societe(&conn, Langue::EnGb).unwrap();
    // Un libellé changé par l'utilisateur ne bouge plus.
    conn.execute("UPDATE unites SET libelle = 'heure(s)' WHERE code = 'h'", []).unwrap();
    localiser_nouvelle_societe(&conn, Langue::EsEs).unwrap();
    assert_eq!(lire("SELECT nom FROM modeles_email WHERE id = 4"), attendu(Langue::EsEs, "modeles_email", Cle::Id(4)));
    assert_eq!(lire("SELECT libelle FROM moyens_paiement WHERE code = 'cheque'"), attendu(Langue::EsEs, "moyens_paiement", Cle::Code("cheque")));
    assert_eq!(lire("SELECT libelle FROM unites WHERE code = 'm²'"), attendu(Langue::EsEs, "unites", Cle::Code("m²")));
    assert_eq!(lire("SELECT libelle FROM unites WHERE code = 'h'"), "heure(s)");
    localiser_nouvelle_societe(&conn, Langue::Fr).unwrap();
    // De retour en français : chaque libellé par défaut est exactement celui d'une base neuve.
    let neuve = ouvrir_en_memoire();
    for l in libelles(Langue::Fr) {
        let cle: &dyn ToSql = match &l.cle {
            Cle::Id(id) => id,
            Cle::Code(code) => code,
        };
        let sql = format!("SELECT {} FROM {} WHERE {} = ?1", l.colonne, l.table, l.colonne_cle);
        let ici: String = conn.query_row(&sql, [cle], |r| r.get(0)).unwrap();
        let la: String = neuve.query_row(&sql, [cle], |r| r.get(0)).unwrap();
        if l.table == "unites" && l.cle == Cle::Code("h") {
            assert_eq!(ici, "heure(s)");
        } else {
            assert_eq!(ici, la, "{}.{} ({:?})", l.table, l.colonne, l.cle);
        }
    }
    // La pseudo-langue ne change rien.
    let avant = conn.total_changes();
    localiser_nouvelle_societe(&conn, Langue::Pseudo).unwrap();
    assert_eq!(conn.total_changes(), avant);
}
