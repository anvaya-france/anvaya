//! Découpage d'une expression en jetons, avec leur position (en caractères).

use std::str::FromStr;

use rust_decimal::Decimal;

use super::{Etendue, ErreurExpression, ResultatExpr};
use crate::tr;

#[derive(Debug, Clone, PartialEq)]
pub enum Jeton {
    Nombre(Decimal),
    Texte(String),
    /// Code ou nom de fonction, tel qu'écrit.
    Mot(String),
    Et,
    Ou,
    Non,
    Dans,
    Vrai,
    Faux,
    Nul,
    ParenG,
    ParenD,
    CrochetG,
    CrochetD,
    Virgule,
    Point,
    Plus,
    Moins,
    Fois,
    Divise,
    Egal,
    Different,
    Inf,
    InfEgal,
    Sup,
    SupEgal,
    Fin,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JetonPos {
    pub jeton: Jeton,
    pub etendue: Etendue,
}

fn erreur<T>(debut: usize, fin: usize, message: impl Into<String>) -> ResultatExpr<T> {
    Err(ErreurExpression::new(Etendue::new(debut, fin), message))
}

/// Jetons de l'expression, terminés par `Jeton::Fin`.
pub fn decouper(texte: &str) -> ResultatExpr<Vec<JetonPos>> {
    let c: Vec<char> = texte.chars().collect();
    let mut jetons = Vec::new();
    let mut i = 0;
    let pousser = |jetons: &mut Vec<JetonPos>, jeton, debut, fin| jetons.push(JetonPos { jeton, etendue: Etendue::new(debut, fin) });
    while i < c.len() {
        let x = c[i];
        if x.is_whitespace() {
            i += 1;
            continue;
        }
        let debut = i;
        if x.is_ascii_digit() {
            while i < c.len() && c[i].is_ascii_digit() {
                i += 1;
            }
            if i + 1 < c.len() && c[i] == '.' && c[i + 1].is_ascii_digit() {
                i += 1;
                while i < c.len() && c[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let ecrit: String = c[debut..i].iter().collect();
            let valeur = Decimal::from_str(&ecrit).or_else(|_| erreur(debut, i, tr!("Nombre trop grand.")))?;
            pousser(&mut jetons, Jeton::Nombre(valeur), debut, i);
            if i < c.len() && (c[i].is_ascii_alphabetic() || c[i] == '_') {
                return erreur(debut, i + 1, tr!("Un nombre est collé à un mot : ajoutez une opération (ex. 2 * largeur)."));
            }
            continue;
        }
        if x.is_ascii_alphabetic() || x == '_' {
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            if i < c.len() && c[i].is_alphabetic() {
                return erreur(debut, i + 1, tr!("Les codes s'écrivent sans accents : lettres a-z, chiffres et _."));
            }
            let mot: String = c[debut..i].iter().collect();
            let jeton = match mot.to_lowercase().as_str() {
                "and" => Jeton::Et,
                "or" => Jeton::Ou,
                "not" => Jeton::Non,
                "in" => Jeton::Dans,
                "true" => Jeton::Vrai,
                "false" => Jeton::Faux,
                "null" => Jeton::Nul,
                _ => Jeton::Mot(mot),
            };
            pousser(&mut jetons, jeton, debut, i);
            continue;
        }
        if x.is_alphabetic() {
            return erreur(debut, debut + 1, tr!("Les codes s'écrivent sans accents : lettres a-z, chiffres et _."));
        }
        if x == '\'' {
            let mut valeur = String::new();
            i += 1;
            loop {
                if i >= c.len() {
                    return erreur(debut, c.len(), tr!("Texte non terminé : il manque l'apostrophe de fin."));
                }
                if c[i] == '\'' {
                    if i + 1 < c.len() && c[i + 1] == '\'' {
                        valeur.push('\'');
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                valeur.push(c[i]);
                i += 1;
            }
            pousser(&mut jetons, Jeton::Texte(valeur), debut, i);
            continue;
        }
        let suivant = c.get(i + 1).copied();
        let (jeton, longueur) = match (x, suivant) {
            ('<', Some('>')) => (Jeton::Different, 2),
            ('<', Some('=')) => (Jeton::InfEgal, 2),
            ('>', Some('=')) => (Jeton::SupEgal, 2),
            ('<', _) => (Jeton::Inf, 1),
            ('>', _) => (Jeton::Sup, 1),
            ('=', Some('=')) => return erreur(debut, debut + 2, tr!("Pour comparer, un seul = suffit.")),
            ('!', Some('=')) => return erreur(debut, debut + 2, tr!("« Différent de » s'écrit <>.")),
            ('=', _) => (Jeton::Egal, 1),
            ('(', _) => (Jeton::ParenG, 1),
            (')', _) => (Jeton::ParenD, 1),
            ('[', _) => (Jeton::CrochetG, 1),
            (']', _) => (Jeton::CrochetD, 1),
            (',', _) => (Jeton::Virgule, 1),
            ('.', _) => (Jeton::Point, 1),
            ('+', _) => (Jeton::Plus, 1),
            ('-', _) => (Jeton::Moins, 1),
            ('*', _) => (Jeton::Fois, 1),
            ('/', _) => (Jeton::Divise, 1),
            ('"', _) => return erreur(debut, debut + 1, tr!("Un texte s'écrit entre apostrophes : 'ob'.")),
            ('&', _) => return erreur(debut, debut + 1, tr!("« Et » s'écrit AND.")),
            ('|', _) => return erreur(debut, debut + 1, tr!("« Ou » s'écrit OR.")),
            _ => return erreur(debut, debut + 1, tr!("Caractère inattendu : « {caractere} ».", caractere = x)),
        };
        pousser(&mut jetons, jeton, debut, debut + longueur);
        i += longueur;
    }
    jetons.push(JetonPos { jeton: Jeton::Fin, etendue: Etendue::new(c.len(), c.len()) });
    Ok(jetons)
}
