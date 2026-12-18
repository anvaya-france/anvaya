//! Évaluation d'une expression analysée, dans un `Contexte` (réponses, variables,
//! propriétés, sous-produits…). Règles du vide (NULL) : docs/expressions.md.

use std::cmp::Ordering;
use std::collections::HashMap;

use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::Serialize;

use super::syntaxe::{CibleDans, Expression, Genre, Noeud, OpBinaire, OpUnaire, Reference};
use super::{Etendue, ErreurExpression, ResultatExpr};
use crate::tr;

/// Valeur d'une expression. Les nombres sont exacts, en unités courantes.
#[derive(Debug, Clone, PartialEq)]
pub enum Valeur {
    Null,
    Nombre(Decimal),
    Texte(String),
    Booleen(bool),
    /// Codes des réponses d'une question à choix multiple.
    Liste(Vec<String>),
}

impl Valeur {
    /// Nom du type, glissé dans les messages (« ici {type_obtenu} »).
    pub fn nom_type(&self) -> String {
        match self {
            Self::Null => tr!(sens = "nom de type de valeur"; "vide"),
            Self::Nombre(_) => tr!(sens = "nom de type de valeur"; "un nombre"),
            Self::Texte(_) => tr!(sens = "nom de type de valeur"; "un texte"),
            Self::Booleen(_) => tr!(sens = "nom de type de valeur"; "oui/non"),
            Self::Liste(_) => tr!(sens = "nom de type de valeur"; "une liste"),
        }
    }
}

impl From<Decimal> for Valeur {
    fn from(n: Decimal) -> Self {
        Self::Nombre(n)
    }
}

/// Valeur prête à afficher ou à comparer (nombre en texte exact, ex. « 137.7 »).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", content = "valeur", rename_all = "snake_case")]
pub enum ValeurAffichee {
    Vide,
    Nombre(String),
    Texte(String),
    Booleen(bool),
    Liste(Vec<String>),
}

impl From<&Valeur> for ValeurAffichee {
    fn from(v: &Valeur) -> Self {
        match v {
            Valeur::Null => Self::Vide,
            Valeur::Nombre(n) => Self::Nombre(n.normalize().to_string()),
            Valeur::Texte(t) => Self::Texte(t.clone()),
            Valeur::Booleen(b) => Self::Booleen(*b),
            Valeur::Liste(l) => Self::Liste(l.clone()),
        }
    }
}

/// Ce qu'une expression peut lire. Une référence absente vaut NULL.
pub trait Contexte {
    /// Valeur d'une référence : « largeur », « article.essence », « client.tarif »,
    /// « poignee.couleur » (propriété de l'article choisi), « quantite », « prix_base »…
    fn valeur(&self, cle: &str) -> Valeur;
    /// Libellé de la réponse choisie à une question (`label(question)`).
    fn libelle(&self, _question: &str) -> Option<String> {
        None
    }
    /// Sous-produits d'un emplacement ; `None` si `code` n'est pas un emplacement.
    fn sous_produits(&self, _code: &str) -> Option<Vec<&dyn Contexte>> {
        None
    }
    /// Produit parent (depuis un sous-produit).
    fn parent(&self) -> Option<&dyn Contexte> {
        None
    }
    /// Valeurs standard d'une question nombre, en ordre croissant (étape U3) ; vide : aucune.
    fn standards(&self, _question: &str) -> Vec<Decimal> {
        Vec::new()
    }
}

/// Contexte en mémoire : essais (Aide › Formules de calcul) et tests.
#[derive(Debug, Clone, Default)]
pub struct ContexteSimple {
    pub valeurs: HashMap<String, Valeur>,
    pub libelles: HashMap<String, String>,
    pub sous_produits: HashMap<String, Vec<ContexteSimple>>,
    pub parent: Option<Box<ContexteSimple>>,
    /// Valeurs standard des questions nombre (étape U3).
    pub standards: HashMap<String, Vec<Decimal>>,
}

impl Contexte for ContexteSimple {
    fn valeur(&self, cle: &str) -> Valeur {
        self.valeurs.get(cle).cloned().unwrap_or(Valeur::Null)
    }
    fn libelle(&self, question: &str) -> Option<String> {
        self.libelles.get(question).cloned()
    }
    fn sous_produits(&self, code: &str) -> Option<Vec<&dyn Contexte>> {
        self.sous_produits.get(code).map(|l| l.iter().map(|c| c as &dyn Contexte).collect())
    }
    fn parent(&self) -> Option<&dyn Contexte> {
        self.parent.as_deref().map(|p| p as &dyn Contexte)
    }
    fn standards(&self, question: &str) -> Vec<Decimal> {
        self.standards.get(question).cloned().unwrap_or_default()
    }
}

impl Expression {
    pub fn evaluer(&self, ctx: &dyn Contexte) -> ResultatExpr<Valeur> {
        evaluer(&self.racine, ctx)
    }

    /// Condition : vide = faux.
    pub fn condition(&self, ctx: &dyn Contexte) -> ResultatExpr<bool> {
        verite(&self.evaluer(ctx)?, self.racine.etendue)
    }

    /// Nombre attendu (prix, quantité…) : vide est une erreur.
    pub fn nombre(&self, ctx: &dyn Contexte) -> ResultatExpr<Decimal> {
        match self.evaluer(ctx)? {
            Valeur::Nombre(n) => Ok(n),
            Valeur::Null => Err(ErreurExpression::new(
                self.racine.etendue,
                tr!("Valeur manquante : une valeur utilisée par la formule est vide."),
            )),
            v => Err(ErreurExpression::new(self.racine.etendue, tr!("La formule donne {type_obtenu} au lieu d'un nombre.", type_obtenu = v.nom_type()))),
        }
    }
}

/// Fonctions connues : nom, nombre d'arguments minimum et maximum (`None` = sans limite).
pub const FONCTIONS: &[(&str, usize, Option<usize>)] = &[
    ("if", 3, Some(3)),
    ("coalesce", 1, None),
    ("is_null", 1, Some(1)),
    ("least", 2, None),
    ("greatest", 2, None),
    ("floor", 1, Some(1)),
    ("ceil", 1, Some(1)),
    ("round", 1, Some(2)),
    ("label", 1, Some(1)),
    ("count", 1, Some(2)),
    ("sum", 2, Some(2)),
    ("min", 2, Some(2)),
    ("max", 2, Some(2)),
    ("est_standard", 1, Some(1)),
    ("standard_dessous", 1, Some(1)),
    ("standard_dessus", 1, Some(1)),
];

pub fn arite(nom: &str) -> Option<(usize, Option<usize>)> {
    FONCTIONS.iter().find(|(n, ..)| *n == nom).map(|(_, a, b)| (*a, *b))
}

fn erreur<T>(etendue: Etendue, message: impl Into<String>) -> ResultatExpr<T> {
    Err(ErreurExpression::new(etendue, message))
}

/// Vrai ou faux ; vide = faux ; 0 et 1 sont acceptés (réponses oui/non écrites 0 / 1).
pub fn verite(v: &Valeur, etendue: Etendue) -> ResultatExpr<bool> {
    match v {
        Valeur::Null => Ok(false),
        Valeur::Booleen(b) => Ok(*b),
        Valeur::Nombre(n) if *n == Decimal::ZERO => Ok(false),
        Valeur::Nombre(n) if *n == Decimal::ONE => Ok(true),
        autre => erreur(etendue, tr!("Une condition vaut vrai ou faux ; ici {type_obtenu}.", type_obtenu = autre.nom_type())),
    }
}

fn nombre_de(v: Valeur, etendue: Etendue) -> ResultatExpr<Option<Decimal>> {
    match v {
        Valeur::Null => Ok(None),
        Valeur::Nombre(n) => Ok(Some(n)),
        autre => erreur(etendue, tr!("Un nombre est attendu ; ici {type_obtenu}.", type_obtenu = autre.nom_type())),
    }
}

fn texte_minuscule(t: &str) -> String {
    t.to_lowercase()
}

/// Égalité : vide = vide est vrai ; vide et une valeur, faux ; textes sans tenir compte de
/// la casse ; oui/non et 0 / 1 comparables. `None` : une liste (utiliser IN).
fn egal(a: &Valeur, b: &Valeur) -> Option<bool> {
    Some(match (a, b) {
        (Valeur::Liste(_), _) | (_, Valeur::Liste(_)) => return None,
        (Valeur::Null, Valeur::Null) => true,
        (Valeur::Null, _) | (_, Valeur::Null) => false,
        (Valeur::Nombre(x), Valeur::Nombre(y)) => x == y,
        (Valeur::Texte(x), Valeur::Texte(y)) => texte_minuscule(x) == texte_minuscule(y),
        (Valeur::Booleen(x), Valeur::Booleen(y)) => x == y,
        (Valeur::Booleen(b), Valeur::Nombre(n)) | (Valeur::Nombre(n), Valeur::Booleen(b)) => {
            (*b && *n == Decimal::ONE) || (!*b && *n == Decimal::ZERO)
        }
        _ => false,
    })
}

fn comparer(a: &Valeur, b: &Valeur, etendue: Etendue) -> ResultatExpr<Option<Ordering>> {
    Ok(match (a, b) {
        (Valeur::Null, _) | (_, Valeur::Null) => None,
        (Valeur::Nombre(x), Valeur::Nombre(y)) => Some(x.cmp(y)),
        (Valeur::Texte(x), Valeur::Texte(y)) => Some(texte_minuscule(x).cmp(&texte_minuscule(y))),
        (x, y) => return erreur(etendue, tr!("Comparaison impossible entre {type_gauche} et {type_droite}.", type_gauche = x.nom_type(), type_droite = y.nom_type())),
    })
}

fn reference(r: &Reference, ctx: &dyn Contexte) -> ResultatExpr<Valeur> {
    Ok(match (&r.index, &r.champ) {
        (Some(index), Some((champ, _))) => {
            let n = match nombre_de(evaluer(index, ctx)?, index.etendue)? {
                Some(n) => n,
                None => return Ok(Valeur::Null),
            };
            if n.fract() != Decimal::ZERO || n < Decimal::ONE {
                return erreur(index.etendue, tr!("Le numéro d'un sous-produit est un entier à partir de 1."));
            }
            // `to_usize` : « 2.00 » est 2 (la forme écrite garde ses zéros).
            let rang: usize = n.to_usize().unwrap_or(usize::MAX);
            match ctx.sous_produits(&r.racine) {
                Some(liste) if rang <= liste.len() => liste[rang - 1].valeur(champ),
                _ => Valeur::Null,
            }
        }
        (None, Some((champ, _))) if r.racine == "parent" => ctx.parent().map_or(Valeur::Null, |p| p.valeur(champ)),
        (None, Some((champ, _))) => ctx.valeur(&format!("{}.{champ}", r.racine)),
        (None, None) => ctx.valeur(&r.racine),
        (Some(_), None) => Valeur::Null,
    })
}

fn calculer(op: OpBinaire, g: Decimal, d: Decimal, etendue_droite: Etendue, etendue: Etendue) -> ResultatExpr<Decimal> {
    let r = match op {
        OpBinaire::Plus => g.checked_add(d),
        OpBinaire::Moins => g.checked_sub(d),
        OpBinaire::Fois => g.checked_mul(d),
        OpBinaire::Divise => {
            if d.is_zero() {
                return erreur(etendue_droite, tr!("Division par zéro."));
            }
            g.checked_div(d)
        }
        _ => unreachable!("calcul"),
    };
    r.ok_or_else(|| ErreurExpression::new(etendue, tr!("Nombre trop grand.")))
}

/// Sous-produits d'un emplacement (premier argument de count, sum, min, max).
fn emplacement<'c>(arg: &Noeud, ctx: &'c dyn Contexte) -> Option<Vec<&'c dyn Contexte>> {
    match &arg.genre {
        Genre::Reference(Reference { racine, index: None, champ: None, .. }) => ctx.sous_produits(racine),
        _ => None,
    }
}

fn appel(nom: &str, etendue_nom: Etendue, args: &[Noeud], etendue: Etendue, ctx: &dyn Contexte) -> ResultatExpr<Valeur> {
    let Some((min, max)) = arite(nom) else {
        return erreur(etendue_nom, tr!("Fonction inconnue : « {nom} ».", nom = nom));
    };
    if args.len() < min || max.is_some_and(|m| args.len() > m) {
        return erreur(etendue, tr!("Nombre d'arguments incorrect pour {nom}(…).", nom = nom));
    }
    let nombre = |i: usize| -> ResultatExpr<Option<Decimal>> { nombre_de(evaluer(&args[i], ctx)?, args[i].etendue) };
    Ok(match nom {
        "if" => {
            if verite(&evaluer(&args[0], ctx)?, args[0].etendue)? {
                evaluer(&args[1], ctx)?
            } else {
                evaluer(&args[2], ctx)?
            }
        }
        "coalesce" => {
            for a in args {
                let v = evaluer(a, ctx)?;
                if v != Valeur::Null {
                    return Ok(v);
                }
            }
            Valeur::Null
        }
        "is_null" => Valeur::Booleen(evaluer(&args[0], ctx)? == Valeur::Null),
        "least" | "greatest" => {
            let mut resultat: Option<Decimal> = None;
            for i in 0..args.len() {
                let Some(n) = nombre(i)? else { return Ok(Valeur::Null) };
                resultat = Some(match resultat {
                    None => n,
                    Some(r) if nom == "least" => r.min(n),
                    Some(r) => r.max(n),
                });
            }
            resultat.map_or(Valeur::Null, Valeur::Nombre)
        }
        "floor" => nombre(0)?.map_or(Valeur::Null, |n| Valeur::Nombre(n.floor())),
        "ceil" => nombre(0)?.map_or(Valeur::Null, |n| Valeur::Nombre(n.ceil())),
        "round" => {
            let decimales = if args.len() == 2 {
                match nombre(1)? {
                    Some(d) if d.fract().is_zero() && d >= Decimal::ZERO && d <= Decimal::TEN => d.to_u32().unwrap_or(0),
                    Some(_) => return erreur(args[1].etendue, tr!("Le nombre de décimales va de 0 à 10.")),
                    None => return Ok(Valeur::Null),
                }
            } else {
                0
            };
            nombre(0)?.map_or(Valeur::Null, |n| Valeur::Nombre(n.round_dp_with_strategy(decimales, RoundingStrategy::MidpointAwayFromZero)))
        }
        // Valeurs standard d'une question nombre (étape U3) : sans liste, toute valeur est
        // standard ; une question vide aussi (pas de majoration sur ce qui manque).
        "est_standard" | "standard_dessous" | "standard_dessus" => {
            let Genre::Reference(Reference { racine, index: None, champ: None, .. }) = &args[0].genre else {
                return erreur(args[0].etendue, tr!("{nom}(…) s'applique à une question nombre du produit, ex. {nom}(largeur).", nom = nom));
            };
            let standards = ctx.standards(racine);
            let valeur = nombre(0)?;
            match (nom, valeur) {
                ("est_standard", None) => Valeur::Booleen(true),
                ("est_standard", Some(v)) => Valeur::Booleen(standards.is_empty() || standards.contains(&v)),
                (_, None) => Valeur::Null,
                ("standard_dessous", Some(v)) => standards.iter().filter(|s| **s <= v).max().copied().map_or(Valeur::Null, Valeur::Nombre),
                (_, Some(v)) => standards.iter().filter(|s| **s >= v).min().copied().map_or(Valeur::Null, Valeur::Nombre),
            }
        }
        "label" => match &args[0].genre {
            Genre::Reference(r) if r.index.is_none() && r.champ.is_none() => ctx.libelle(&r.racine).map_or(Valeur::Null, Valeur::Texte),
            Genre::Reference(r) if r.racine == "parent" && r.index.is_none() => {
                let champ = r.champ.as_ref().map(|(c, _)| c.as_str()).unwrap_or_default();
                ctx.parent().and_then(|p| p.libelle(champ)).map_or(Valeur::Null, Valeur::Texte)
            }
            // Question d'un sous-produit : label(vantaux[2].ouverture) (audit : refusé à
            // l'évaluation alors que la vérification l'acceptait).
            Genre::Reference(Reference { racine, index: Some(index), champ: Some((champ, _)), .. }) => {
                let n = match nombre_de(evaluer(index, ctx)?, index.etendue)? {
                    Some(n) => n,
                    None => return Ok(Valeur::Null),
                };
                if n.fract() != Decimal::ZERO || n < Decimal::ONE {
                    return erreur(index.etendue, tr!("Le numéro d'un sous-produit est un entier à partir de 1."));
                }
                let rang: usize = n.to_usize().unwrap_or(usize::MAX);
                match ctx.sous_produits(racine) {
                    Some(liste) if rang <= liste.len() => liste[rang - 1].libelle(champ).map_or(Valeur::Null, Valeur::Texte),
                    _ => Valeur::Null,
                }
            }
            _ => return erreur(args[0].etendue, tr!("label(…) s'applique à une question à choix, ex. label(poignee).")),
        },
        "count" => {
            if let Some(liste) = emplacement(&args[0], ctx) {
                if args.len() == 2 {
                    let mut n = 0;
                    for enfant in liste {
                        if verite(&evaluer(&args[1], enfant)?, args[1].etendue)? {
                            n += 1;
                        }
                    }
                    Valeur::Nombre(Decimal::from(n))
                } else {
                    Valeur::Nombre(Decimal::from(liste.len()))
                }
            } else {
                if args.len() == 2 {
                    return erreur(args[0].etendue, tr!("count(…, condition) s'utilise avec des sous-produits, ex. count(vantaux, ouverture = 'ob')."));
                }
                match evaluer(&args[0], ctx)? {
                    Valeur::Liste(l) => Valeur::Nombre(Decimal::from(l.len())),
                    Valeur::Null => Valeur::Nombre(Decimal::ZERO),
                    Valeur::Texte(_) => Valeur::Nombre(Decimal::ONE),
                    autre => return erreur(args[0].etendue, tr!("count(…) compte des sous-produits ou des réponses ; ici {type_obtenu}.", type_obtenu = autre.nom_type())),
                }
            }
        }
        "sum" | "min" | "max" => {
            let Some(liste) = emplacement(&args[0], ctx) else {
                return erreur(args[0].etendue, tr!("{nom}(…) s'utilise avec des sous-produits, ex. {nom}(vantaux, largeur).", nom = nom));
            };
            let mut valeurs = Vec::new();
            for enfant in liste {
                if let Some(n) = nombre_de(evaluer(&args[1], enfant)?, args[1].etendue)? {
                    valeurs.push(n);
                }
            }
            match nom {
                "sum" => {
                    let mut total = Decimal::ZERO;
                    for v in valeurs {
                        total = total.checked_add(v).ok_or_else(|| ErreurExpression::new(etendue, tr!("Nombre trop grand.")))?;
                    }
                    Valeur::Nombre(total)
                }
                "min" => valeurs.into_iter().min().map_or(Valeur::Null, Valeur::Nombre),
                _ => valeurs.into_iter().max().map_or(Valeur::Null, Valeur::Nombre),
            }
        }
        _ => return erreur(etendue_nom, tr!("Fonction inconnue : « {nom} ».", nom = nom)),
    })
}

pub fn evaluer(n: &Noeud, ctx: &dyn Contexte) -> ResultatExpr<Valeur> {
    Ok(match &n.genre {
        Genre::Nombre(x) => Valeur::Nombre(*x),
        Genre::Texte(t) => Valeur::Texte(t.clone()),
        Genre::Booleen(b) => Valeur::Booleen(*b),
        Genre::Nul => Valeur::Null,
        Genre::Reference(r) => reference(r, ctx)?,
        Genre::Unaire(OpUnaire::Moins, x) => match nombre_de(evaluer(x, ctx)?, x.etendue)? {
            Some(v) => Valeur::Nombre(-v),
            None => Valeur::Null,
        },
        Genre::Unaire(OpUnaire::Non, x) => Valeur::Booleen(!verite(&evaluer(x, ctx)?, x.etendue)?),
        Genre::Binaire(OpBinaire::Et, g, d) => {
            Valeur::Booleen(verite(&evaluer(g, ctx)?, g.etendue)? && verite(&evaluer(d, ctx)?, d.etendue)?)
        }
        Genre::Binaire(OpBinaire::Ou, g, d) => {
            Valeur::Booleen(verite(&evaluer(g, ctx)?, g.etendue)? || verite(&evaluer(d, ctx)?, d.etendue)?)
        }
        Genre::Binaire(op, g, d) if op.est_calcul() => {
            let a = nombre_de(evaluer(g, ctx)?, g.etendue)?;
            let b = nombre_de(evaluer(d, ctx)?, d.etendue)?;
            match (a, b) {
                (Some(a), Some(b)) => Valeur::Nombre(calculer(*op, a, b, d.etendue, n.etendue)?),
                _ => Valeur::Null,
            }
        }
        Genre::Binaire(op, g, d) => {
            let a = evaluer(g, ctx)?;
            let b = evaluer(d, ctx)?;
            let resultat = match op {
                OpBinaire::Egal | OpBinaire::Different => match egal(&a, &b) {
                    Some(e) => e == (*op == OpBinaire::Egal),
                    None => return erreur(n.etendue, tr!("Une question à choix multiple se teste avec IN, ex. 'ob' IN options.")),
                },
                _ => match comparer(&a, &b, n.etendue)? {
                    None => false,
                    Some(ordre) => match op {
                        OpBinaire::Inf => ordre == Ordering::Less,
                        OpBinaire::InfEgal => ordre != Ordering::Greater,
                        OpBinaire::Sup => ordre == Ordering::Greater,
                        _ => ordre != Ordering::Less,
                    },
                },
            };
            Valeur::Booleen(resultat)
        }
        Genre::Dans(g, cible) => {
            let a = evaluer(g, ctx)?;
            if a == Valeur::Null {
                return Ok(Valeur::Booleen(false));
            }
            let present = match cible {
                CibleDans::Liste(elements) => {
                    let mut trouve = false;
                    for e in elements {
                        let b = evaluer(e, ctx)?;
                        // Un code de réponse « 2 » est le nombre 2 (audit : `vantaux IN (1, 2)`
                        // était toujours faux pour une question à choix).
                        let ok = match (&a, &b) {
                            (Valeur::Nombre(x), Valeur::Texte(t)) | (Valeur::Texte(t), Valeur::Nombre(x)) => t.trim().parse::<Decimal>().is_ok_and(|y| y == *x),
                            _ => egal(&a, &b).unwrap_or(false),
                        };
                        if ok {
                            trouve = true;
                            break;
                        }
                    }
                    trouve
                }
                CibleDans::Valeur(v) => match evaluer(v, ctx)? {
                    Valeur::Liste(codes) => match &a {
                        Valeur::Texte(t) => codes.iter().any(|c| texte_minuscule(c) == texte_minuscule(t)),
                        Valeur::Nombre(x) => codes.iter().any(|c| c.parse::<Decimal>().is_ok_and(|y| y == *x)),
                        _ => false,
                    },
                    Valeur::Null => false,
                    autre => egal(&a, &autre).unwrap_or(false),
                },
            };
            Valeur::Booleen(present)
        }
        Genre::Appel { nom, etendue_nom, arguments } => appel(nom, *etendue_nom, arguments, n.etendue, ctx)?,
    })
}
