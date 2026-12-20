use std::collections::BTreeSet;

use super::*;
use crate::tr;

#[test]
fn codes_de_langue() {
    assert_eq!(Langue::depuis_code("fr"), Some(Langue::Fr));
    assert_eq!(Langue::depuis_code("fr-FR"), Some(Langue::Fr));
    assert_eq!(Langue::depuis_code("en-GB"), Some(Langue::EnGb));
    assert_eq!(Langue::depuis_code("en_US"), Some(Langue::EnGb));
    assert_eq!(Langue::depuis_code("ES-es"), Some(Langue::EsEs));
    assert_eq!(Langue::depuis_code("es-MX"), Some(Langue::EsEs));
    assert_eq!(Langue::depuis_code("de-DE"), None);
    assert_eq!(Langue::depuis_code(""), None);
    // La pseudo-langue n'existe qu'en développement (les tests sont compilés en debug).
    assert_eq!(Langue::depuis_code("qps"), Some(Langue::Pseudo));
    for langue in [Langue::Fr, Langue::EnGb, Langue::EsEs, Langue::Pseudo] {
        assert_eq!(Langue::depuis_code(langue.code()), Some(langue));
        assert_eq!(Langue::depuis_index(langue.index()), langue);
    }
    assert_eq!(serde_json::to_string(&Langue::EnGb).unwrap(), "\"en-GB\"");
}

#[test]
fn valeurs_nommees() {
    assert_eq!(formater("Ligne {numero} : {raison}.", &[("numero", &3), ("raison", &"archivé")]), "Ligne 3 : archivé.");
    // Une accolade sans valeur reste telle quelle (format de numérotation cité).
    assert_eq!(formater("Le format {AAAA}-{N} de {qui}", &[("qui", &"Devis")]), "Le format {AAAA}-{N} de Devis");
    assert_eq!(formater("{a}{a} {b", &[("a", &1)]), "11 {b");
    assert_eq!(formater("Sans valeur {x}", &[]), "Sans valeur {x}");
}

#[test]
fn macro_tr_dans_ses_quatre_formes() {
    // Le français ne passe par aucun catalogue : il ressort à l'identique.
    assert_eq!(tr!(Langue::Fr; "Le nom est obligatoire."), "Le nom est obligatoire.");
    assert_eq!(tr!(Langue::Fr; "Ligne {numero} : {raison}.", numero = 2 + 1, raison = "archivé"), "Ligne 3 : archivé.");
    assert_eq!(tr!(Langue::Fr, sens = "remise bancaire"; "Remise"), "Remise");
    assert_eq!(tr!(Langue::Fr, sens = "remise bancaire"; "Remise n° {n}", n = 4,), "Remise n° 4");
    // Sans langue : celle de l'interface (français par défaut dans les tests).
    assert_eq!(tr!("Bonjour {nom}", nom = "Léa"), "Bonjour Léa");
    assert_eq!(tr!(sens = "remise bancaire"; "Remise"), "Remise");
}

#[test]
fn traduction_absente_retombe_sur_le_francais() {
    assert_eq!(traduire(Langue::EnGb, None, "Texte qu'aucun catalogue ne connaît ✓"), "Texte qu'aucun catalogue ne connaît ✓");
    assert_eq!(tr!(Langue::EsEs; "Absent {n}", n = 1), "Absent 1");
}

#[test]
fn cle_avec_et_sans_sens() {
    assert_eq!(cle(None, "Remise"), "Remise");
    assert_eq!(cle(Some("remise bancaire"), "Remise"), "remise bancaire\u{4}Remise");
}

#[test]
fn catalogue_ignore_les_traductions_vides() {
    let c = lire_catalogue(r#"{ "Oui": "Yes", "Non": "  " }"#);
    assert_eq!(c.get("Oui").map(String::as_str), Some("Yes"));
    assert!(!c.contains_key("Non"));
    assert!(lire_catalogue("pas du JSON").is_empty());
}

#[test]
fn pseudo_langue_encadre_et_allonge() {
    let p = tr!(Langue::Pseudo; "Enregistrer {n}", n = 2);
    assert!(p.starts_with("⟦Enregistrer 2") && p.ends_with("⟧"), "{p}");
    assert!(p.chars().count() > "⟦Enregistrer 2⟧".chars().count());
}

/// Les `{…}` d'un texte : chaque traduction garde exactement ceux de la source.
fn accolades(texte: &str) -> BTreeSet<String> {
    let mut noms = BTreeSet::new();
    let mut reste = texte;
    while let Some(debut) = reste.find('{') {
        let apres = &reste[debut + 1..];
        match apres.find('}') {
            // Une valeur nommée est un nom sans blanc ni accolade (`{numero}`) ; une accolade
            // littérale du texte (« « } » sans « { » ») n'en est pas une, et `formater` la laisse.
            Some(fin) if !apres[..fin].is_empty() && !apres[..fin].contains(|c: char| c.is_whitespace() || c == '{') => {
                noms.insert(apres[..fin].to_string());
                reste = &apres[fin + 1..];
            }
            Some(_) => reste = apres,
            None => break,
        }
    }
    noms
}

#[test]
fn catalogues_lisibles_et_coherents() {
    for (nom, json) in [("en-GB", CATALOGUE_EN_GB), ("es-ES", CATALOGUE_ES_ES)] {
        let catalogue: HashMap<String, String> =
            serde_json::from_str(json).unwrap_or_else(|e| panic!("src-tauri/i18n/{nom}.json illisible : {e}"));
        for (source, traduction) in &catalogue {
            if traduction.trim().is_empty() {
                continue;
            }
            let texte_source = source.rsplit(SEPARATEUR_SENS).next().unwrap_or(source);
            assert_eq!(
                accolades(texte_source),
                accolades(traduction),
                "{nom} : les valeurs nommées diffèrent entre « {texte_source} » et « {traduction} »"
            );
        }
    }
}

#[test]
fn message_de_declencheur_traduit_a_l_execution() {
    let message = String::from("Un document émis ne peut pas être modifié : établissez un avoir.");
    assert_eq!(traduire_texte(Langue::Fr, &message), message);
    assert_eq!(traduire_texte(Langue::EnGb, "Texte inconnu"), "Texte inconnu");
    assert!(traduire_texte(Langue::Pseudo, &message).starts_with("⟦Un document"));
}


#[test]
fn langue_du_systeme() {
    // Identifiants de langue Windows : la variante régionale ne compte pas.
    assert_eq!(depuis_langid(0x040c), Some(Langue::Fr)); // fr-FR
    assert_eq!(depuis_langid(0x080c), Some(Langue::Fr)); // fr-BE
    assert_eq!(depuis_langid(0x0809), Some(Langue::EnGb)); // en-GB
    assert_eq!(depuis_langid(0x0409), Some(Langue::EnGb)); // en-US
    assert_eq!(depuis_langid(0x0c0a), Some(Langue::EsEs)); // es-ES
    assert_eq!(depuis_langid(0x080a), Some(Langue::EsEs)); // es-MX
    assert_eq!(depuis_langid(0x0407), None); // de-DE
    assert_eq!(depuis_langid(0x0816), None); // pt-PT
    // Sur la machine de test : une langue proposée ou rien, jamais la pseudo-langue.
    assert_ne!(langue_systeme(), Some(Langue::Pseudo));
}
