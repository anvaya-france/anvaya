//! Textes d'un produit configuré (étape C6) : désignation de ligne à partir du modèle
//! `texte_devis` (parties `{expression}`), description des réponses, nombres à la française.

use crate::commun::format;
use crate::expression::evaluation::{Contexte, Valeur};
use crate::expression::Expression;
use crate::i18n::Langue;
use crate::tr;

/// Valeur écrite dans un texte : nombre à la française, oui/non, liste séparée par des virgules.
/// Les modèles de texte (`texte_devis`, messages des règles) sont saisis en français : ils restent
/// en français, nombres compris. Seul le oui / non suit `langue` : celle du document où la ligne
/// est ajoutée (désignation, description), ou celle de l'interface (messages).
pub fn formater(v: &Valeur, langue: Langue) -> String {
    match v {
        Valeur::Null => String::new(),
        Valeur::Nombre(n) => format::nombre(Langue::Fr, *n),
        Valeur::Texte(t) => t.clone(),
        Valeur::Booleen(true) => tr!(langue, sens = "valeur d'une réponse oui ou non, écrite dans un texte"; "oui"),
        Valeur::Booleen(false) => tr!(langue, sens = "valeur d'une réponse oui ou non, écrite dans un texte"; "non"),
        Valeur::Liste(l) => l.join(", "),
    }
}

/// Parties `{expression}` d'un modèle de texte (contrôle à l'enregistrement, recherche des
/// formules qui lisent un code) ; une accolade seule est une erreur.
pub fn parties(modele: &str) -> Result<Vec<String>, String> {
    let mut liste = Vec::new();
    let mut reste = modele;
    while let Some(i) = reste.find(['{', '}']) {
        let c = reste.as_bytes()[i];
        if reste[i + 1..].starts_with(c as char) {
            reste = &reste[i + 2..];
            continue;
        }
        if c == b'}' {
            return Err(tr!("Accolade fermante sans ouvrante : écrivez }} pour une accolade."));
        }
        let fin = reste[i + 1..].find('}').ok_or_else(|| tr!("Accolade ouvrante sans fermante : écrivez {{ pour une accolade."))?;
        liste.push(reste[i + 1..i + 1 + fin].to_string());
        reste = &reste[i + 2 + fin..];
    }
    Ok(liste)
}

/// Rend un modèle de texte : `{expression}` est remplacé par sa valeur (un oui / non dans
/// `langue`, voir [`formater`]) ; `{{` et `}}` donnent une accolade. Une partie qui ne s'évalue
/// pas donne une erreur (message dans la langue de l'interface).
pub fn rendre(modele: &str, ctx: &dyn Contexte, langue: Langue) -> Result<String, String> {
    let mut sortie = String::new();
    let mut reste = modele;
    while let Some(i) = reste.find(['{', '}']) {
        sortie.push_str(&reste[..i]);
        let c = reste.as_bytes()[i];
        if reste[i + 1..].starts_with(c as char) {
            sortie.push(c as char);
            reste = &reste[i + 2..];
            continue;
        }
        if c == b'}' {
            return Err(tr!("Accolade fermante sans ouvrante : écrivez }} pour une accolade."));
        }
        let fin = reste[i + 1..].find('}').ok_or_else(|| tr!("Accolade ouvrante sans fermante : écrivez {{ pour une accolade."))?;
        let formule = &reste[i + 1..i + 1 + fin];
        let valeur = Expression::analyser(formule).and_then(|e| e.evaluer(ctx)).map_err(|e| {
            // La partie citée avec ses accolades, telle qu'écrite dans le modèle de texte.
            tr!("{partie} : {message}", partie = format!("{{{formule}}}"), message = e.message)
        })?;
        sortie.push_str(&formater(&valeur, langue));
        reste = &reste[i + 2 + fin..];
    }
    sortie.push_str(reste);
    // Espaces doublés resserrés ligne par ligne ; les retours à la ligne voulus restent (audit :
    // le texte du devis perdait ses lignes), les lignes vides (une partie vide) partent.
    Ok(sortie
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expression::ContexteSimple;

    #[test]
    fn nombres_et_modeles() {
        let n = |t: &str| format::nombre(Langue::Fr, t.parse().unwrap());
        assert_eq!((n("1200"), n("12500"), n("2.50"), n("-1234567.5"), n("0")), ("1200".into(), "12\u{202f}500".into(), "2,5".into(), "-1\u{202f}234\u{202f}567,5".into(), "0".into()));
        let mut ctx = ContexteSimple::default();
        ctx.valeurs.insert("largeur".into(), Valeur::Nombre(1200.into()));
        ctx.valeurs.insert("pose".into(), Valeur::Booleen(true));
        ctx.libelles.insert("essence".into(), "Chêne".into());
        assert_eq!(rendre("Fenêtre {label(essence)} {largeur} mm, pose {pose} {{x}}", &ctx, Langue::Fr).unwrap(), "Fenêtre Chêne 1200 mm, pose oui {x}");
        assert_eq!(rendre("Sans {vide}  ici", &ctx, Langue::Fr).unwrap(), "Sans ici", "une valeur vide disparaît avec ses espaces");
        assert!(rendre("{largeur", &ctx, Langue::Fr).unwrap_err().contains("sans fermante"));
        assert!(rendre("{1 +}", &ctx, Langue::Fr).unwrap_err().starts_with("{1 +}"));
        // Le oui / non suit la langue du document ; le reste du modèle reste tel qu'il est saisi.
        assert_eq!(rendre("pose {pose}, {largeur} mm", &ctx, Langue::EnGb).unwrap(), "pose yes, 1200 mm");
        assert_eq!(rendre("pose {pose}", &ctx, Langue::EsEs).unwrap(), "pose sí");
        assert_eq!(formater(&Valeur::Booleen(false), Langue::EnGb), "no");
        assert_eq!(formater(&Valeur::Booleen(false), Langue::Fr), "non");
    }
}
