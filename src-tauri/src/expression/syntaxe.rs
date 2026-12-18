//! Analyse syntaxique (descente récursive), du moins prioritaire au plus prioritaire :
//! OR, AND, NOT, comparaisons et IN, + -, * /, moins unaire.

use rust_decimal::Decimal;

use super::lexique::{decouper, Jeton, JetonPos};
use super::{Etendue, ErreurExpression, ResultatExpr, LONGUEUR_MAX, PROFONDEUR_MAX};
use crate::tr;

/// Opérateurs binaires enchaînés au plus dans une formule (la profondeur de l'arbre).
pub const CHAINE_MAX: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpBinaire {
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
    Et,
    Ou,
}

impl OpBinaire {
    pub fn symbole(self) -> &'static str {
        match self {
            Self::Plus => "+",
            Self::Moins => "-",
            Self::Fois => "*",
            Self::Divise => "/",
            Self::Egal => "=",
            Self::Different => "<>",
            Self::Inf => "<",
            Self::InfEgal => "<=",
            Self::Sup => ">",
            Self::SupEgal => ">=",
            Self::Et => "AND",
            Self::Ou => "OR",
        }
    }

    pub fn est_calcul(self) -> bool {
        matches!(self, Self::Plus | Self::Moins | Self::Fois | Self::Divise)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpUnaire {
    Moins,
    Non,
}

/// `racine`, `racine.champ` ou `racine[index].champ`.
#[derive(Debug, Clone, PartialEq)]
pub struct Reference {
    pub racine: String,
    pub etendue_racine: Etendue,
    pub index: Option<Box<Noeud>>,
    pub champ: Option<(String, Etendue)>,
}

impl Reference {
    /// Clé lisible : « largeur », « article.essence », « vantaux[…].ouverture ».
    pub fn cle(&self) -> String {
        match (&self.index, &self.champ) {
            (None, None) => self.racine.clone(),
            (None, Some((c, _))) => format!("{}.{c}", self.racine),
            (Some(_), Some((c, _))) => format!("{}[].{c}", self.racine),
            (Some(_), None) => format!("{}[]", self.racine),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CibleDans {
    Liste(Vec<Noeud>),
    Valeur(Box<Noeud>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Genre {
    Nombre(Decimal),
    Texte(String),
    Booleen(bool),
    Nul,
    Reference(Reference),
    Unaire(OpUnaire, Box<Noeud>),
    Binaire(OpBinaire, Box<Noeud>, Box<Noeud>),
    Dans(Box<Noeud>, CibleDans),
    /// Appel de fonction ; `nom` en minuscules.
    Appel { nom: String, etendue_nom: Etendue, arguments: Vec<Noeud> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Noeud {
    pub genre: Genre,
    pub etendue: Etendue,
}

/// Expression analysée (jamais stockée : le texte l'est, et il est réanalysé à l'usage).
#[derive(Debug, Clone, PartialEq)]
pub struct Expression {
    pub texte: String,
    pub racine: Noeud,
    /// Virgules collées entre deux nombres (« 1,5 ») : indice pour les messages d'erreur.
    pub(crate) virgules_decimales: Vec<usize>,
}

impl Expression {
    /// Analyse la syntaxe ; les références et les types sont contrôlés par `verifier`.
    pub fn analyser(texte: &str) -> ResultatExpr<Self> {
        let longueur = texte.chars().count();
        if texte.trim().is_empty() {
            return Err(ErreurExpression::new(Etendue::new(0, 0), tr!("Saisissez une formule.")));
        }
        if longueur > LONGUEUR_MAX {
            return Err(ErreurExpression::new(
                Etendue::new(LONGUEUR_MAX, longueur),
                tr!("Formule trop longue : {longueur_max} caractères au plus.", longueur_max = LONGUEUR_MAX),
            ));
        }
        let jetons = decouper(texte)?;
        let virgules_decimales = jetons
            .windows(3)
            .filter_map(|f| match (&f[0].jeton, &f[1].jeton, &f[2].jeton) {
                (Jeton::Nombre(_), Jeton::Virgule, Jeton::Nombre(_))
                    if f[0].etendue.fin == f[1].etendue.debut && f[1].etendue.fin == f[2].etendue.debut =>
                {
                    Some(f[1].etendue.debut)
                }
                _ => None,
            })
            .collect();
        let mut analyseur = Analyseur { jetons, position: 0, profondeur: 0, chaine: 0 };
        let racine = analyseur.ou()?;
        analyseur.fin_attendue()?;
        // La profondeur réelle de l'arbre, et non le nombre total d'opérations : des opérations
        // réparties dans plusieurs groupes ou arguments restent permises (audit : 200 opérations
        // au total refusaient des formules ordinaires). Une chaîne `a OR b OR …` reste bornée à
        // 200 maillons, comme avant.
        if hauteur(&racine) > CHAINE_MAX {
            return erreur(racine.etendue, tr!("Formule trop longue : {chaine_max} opérations enchaînées au plus.", chaine_max = CHAINE_MAX));
        }
        Ok(Self { texte: texte.to_string(), racine, virgules_decimales })
    }

    /// Références utilisées, sans doublon, dans l'ordre d'apparition (codes à renseigner
    /// pour essayer une formule).
    pub fn references(&self) -> Vec<String> {
        let mut liste = Vec::new();
        parcourir(&self.racine, &mut |n| {
            if let Genre::Reference(r) = &n.genre {
                let cle = r.cle();
                if !liste.contains(&cle) {
                    liste.push(cle);
                }
            }
        });
        liste
    }
}

/// Visite chaque nœud (préfixe).
/// Opérations enchaînées sur le plus long chemin de l'arbre (`+ - * / AND OR`) : comme
/// l'ancien compteur, `a OR b OR …` en compte un par maillon ; les comparaisons, appels,
/// parenthèses et signes n'en ajoutent pas (l'analyse les borne déjà à `PROFONDEUR_MAX`).
/// Sixième audit : la hauteur complète refusait une chaîne de 200 maillons.
fn hauteur(noeud: &Noeud) -> usize {
    let comparaison = |op: &OpBinaire| {
        matches!(op, OpBinaire::Egal | OpBinaire::Different | OpBinaire::Inf | OpBinaire::InfEgal | OpBinaire::Sup | OpBinaire::SupEgal)
    };
    match &noeud.genre {
        Genre::Unaire(_, n) => hauteur(n),
        Genre::Binaire(op, g, d) if comparaison(op) => hauteur(g).max(hauteur(d)),
        Genre::Binaire(_, g, d) => 1 + hauteur(g).max(hauteur(d)),
        Genre::Dans(g, cible) => hauteur(g).max(match cible {
            CibleDans::Liste(l) => l.iter().map(hauteur).max().unwrap_or(0),
            CibleDans::Valeur(n) => hauteur(n),
        }),
        Genre::Appel { arguments, .. } => arguments.iter().map(hauteur).max().unwrap_or(0),
        Genre::Reference(r) => r.index.as_deref().map_or(0, hauteur),
        Genre::Nombre(_) | Genre::Texte(_) | Genre::Booleen(_) | Genre::Nul => 0,
    }
}

pub fn parcourir(noeud: &Noeud, visite: &mut impl FnMut(&Noeud)) {
    visite(noeud);
    match &noeud.genre {
        Genre::Unaire(_, n) => parcourir(n, visite),
        Genre::Binaire(_, g, d) => {
            parcourir(g, visite);
            parcourir(d, visite);
        }
        Genre::Dans(g, cible) => {
            parcourir(g, visite);
            match cible {
                CibleDans::Liste(l) => l.iter().for_each(|n| parcourir(n, visite)),
                CibleDans::Valeur(n) => parcourir(n, visite),
            }
        }
        Genre::Appel { arguments, .. } => arguments.iter().for_each(|n| parcourir(n, visite)),
        Genre::Reference(r) => {
            if let Some(i) = &r.index {
                parcourir(i, visite);
            }
        }
        Genre::Nombre(_) | Genre::Texte(_) | Genre::Booleen(_) | Genre::Nul => {}
    }
}

struct Analyseur {
    jetons: Vec<JetonPos>,
    position: usize,
    profondeur: usize,
    /// Opérateurs enchaînés (`1+1+…`) : chacun ajoute un niveau à l'arbre (audit : ils
    /// échappaient à la limite d'imbrication).
    chaine: usize,
}

fn erreur<T>(etendue: Etendue, message: impl Into<String>) -> ResultatExpr<T> {
    Err(ErreurExpression::new(etendue, message))
}

fn noeud(genre: Genre, etendue: Etendue) -> Noeud {
    Noeud { genre, etendue }
}

fn binaire(op: OpBinaire, g: Noeud, d: Noeud) -> Noeud {
    let etendue = g.etendue.jusqua(d.etendue);
    noeud(Genre::Binaire(op, Box::new(g), Box::new(d)), etendue)
}

impl Analyseur {
    fn voir(&self) -> &Jeton {
        &self.jetons[self.position].jeton
    }

    fn voir_apres(&self) -> &Jeton {
        &self.jetons[(self.position + 1).min(self.jetons.len() - 1)].jeton
    }

    fn courant(&self) -> &JetonPos {
        &self.jetons[self.position]
    }

    fn avancer(&mut self) -> JetonPos {
        let j = self.jetons[self.position].clone();
        if self.position < self.jetons.len() - 1 {
            self.position += 1;
        }
        j
    }

    fn entrer(&mut self) -> ResultatExpr<()> {
        self.profondeur += 1;
        if self.profondeur > PROFONDEUR_MAX {
            return erreur(self.courant().etendue, tr!("Formule trop imbriquée."));
        }
        Ok(())
    }

    fn sortir(&mut self) {
        self.profondeur -= 1;
    }

    /// Un opérateur de plus dans une chaîne : l'arbre gagne un niveau.
    /// Garde-fou du nombre total d'opérations (la longueur de la formule le borne déjà) ; la
    /// profondeur, elle, est contrôlée sur l'arbre construit.
    fn enchainer(&mut self) -> ResultatExpr<()> {
        self.chaine += 1;
        if self.chaine > super::LONGUEUR_MAX {
            return erreur(self.courant().etendue, tr!("Formule trop longue : {chaine_max} opérations enchaînées au plus.", chaine_max = CHAINE_MAX));
        }
        Ok(())
    }

    /// Message pour une virgule mal placée : décimale écrite à la française, ou virgule en trop.
    fn message_virgule(&self) -> String {
        let i = self.position;
        let colle = |a: &JetonPos, b: &JetonPos| a.etendue.fin == b.etendue.debut;
        if i > 0
            && i + 1 < self.jetons.len()
            && matches!(self.jetons[i - 1].jeton, Jeton::Nombre(_))
            && matches!(self.jetons[i + 1].jeton, Jeton::Nombre(_))
            && colle(&self.jetons[i - 1], &self.jetons[i])
            && colle(&self.jetons[i], &self.jetons[i + 1])
        {
            tr!("Les décimales s'écrivent avec un point : 1.5 (la virgule sépare les arguments d'une fonction).")
        } else {
            tr!("Virgule inattendue : les virgules séparent les arguments d'une fonction, ex. round(x, 2).")
        }
    }

    /// Après la formule complète, plus rien n'est attendu.
    fn fin_attendue(&self) -> ResultatExpr<()> {
        let j = self.courant();
        match &j.jeton {
            Jeton::Fin => Ok(()),
            Jeton::ParenD => erreur(j.etendue, tr!("Parenthèse fermante en trop.")),
            Jeton::Virgule => erreur(j.etendue, self.message_virgule()),
            Jeton::CrochetD => erreur(j.etendue, tr!("Crochet fermant en trop.")),
            _ => erreur(j.etendue, tr!("Opération manquante entre deux valeurs (ex. +, *, =, AND).")),
        }
    }

    fn ou(&mut self) -> ResultatExpr<Noeud> {
        let mut g = self.et()?;
        while self.voir() == &Jeton::Ou {
            self.avancer();
            let d = self.et()?;
            self.enchainer()?;
            g = binaire(OpBinaire::Ou, g, d);
        }
        Ok(g)
    }

    fn et(&mut self) -> ResultatExpr<Noeud> {
        let mut g = self.non()?;
        while self.voir() == &Jeton::Et {
            self.avancer();
            let d = self.non()?;
            self.enchainer()?;
            g = binaire(OpBinaire::Et, g, d);
        }
        Ok(g)
    }

    fn non(&mut self) -> ResultatExpr<Noeud> {
        if self.voir() == &Jeton::Non {
            let j = self.avancer();
            self.entrer()?;
            let n = self.non()?;
            self.sortir();
            let etendue = j.etendue.jusqua(n.etendue);
            return Ok(noeud(Genre::Unaire(OpUnaire::Non, Box::new(n)), etendue));
        }
        self.comparaison()
    }

    fn operateur_comparaison(&self) -> Option<OpBinaire> {
        Some(match self.voir() {
            Jeton::Egal => OpBinaire::Egal,
            Jeton::Different => OpBinaire::Different,
            Jeton::Inf => OpBinaire::Inf,
            Jeton::InfEgal => OpBinaire::InfEgal,
            Jeton::Sup => OpBinaire::Sup,
            Jeton::SupEgal => OpBinaire::SupEgal,
            _ => return None,
        })
    }

    fn comparaison(&mut self) -> ResultatExpr<Noeud> {
        let g = self.additive()?;
        let resultat = if let Some(op) = self.operateur_comparaison() {
            self.avancer();
            let d = self.additive()?;
            binaire(op, g, d)
        } else if self.voir() == &Jeton::Dans {
            self.avancer();
            self.dans(g)?
        } else if self.voir() == &Jeton::Non && self.voir_apres() == &Jeton::Dans {
            // « x NOT IN (…) » : NOT (x IN (…))
            self.avancer();
            self.avancer();
            let dans = self.dans(g)?;
            let etendue = dans.etendue;
            noeud(Genre::Unaire(OpUnaire::Non, Box::new(dans)), etendue)
        } else {
            return Ok(g);
        };
        if self.operateur_comparaison().is_some() || self.voir() == &Jeton::Dans {
            return erreur(
                self.courant().etendue,
                tr!("Une seule comparaison à la fois : reliez-les avec AND (ex. largeur >= 400 AND largeur <= 1600)."),
            );
        }
        Ok(resultat)
    }

    /// Cible de IN : une liste entre parenthèses, ou une valeur (question à choix multiple).
    fn dans(&mut self, g: Noeud) -> ResultatExpr<Noeud> {
        if self.voir() == &Jeton::ParenG {
            self.avancer();
            self.entrer()?;
            let mut elements = Vec::new();
            if self.voir() == &Jeton::ParenD {
                return erreur(self.courant().etendue, tr!("Liste vide : indiquez au moins une valeur, ex. ('ob', 'fixe')."));
            }
            loop {
                elements.push(self.ou()?);
                match self.voir() {
                    Jeton::Virgule => {
                        self.avancer();
                    }
                    Jeton::ParenD => break,
                    _ => return erreur(self.courant().etendue, tr!("Parenthèse fermante attendue à la fin de la liste.")),
                }
            }
            let fermante = self.avancer();
            self.sortir();
            let etendue = g.etendue.jusqua(fermante.etendue);
            Ok(noeud(Genre::Dans(Box::new(g), CibleDans::Liste(elements)), etendue))
        } else {
            let cible = self.unaire()?;
            let etendue = g.etendue.jusqua(cible.etendue);
            Ok(noeud(Genre::Dans(Box::new(g), CibleDans::Valeur(Box::new(cible))), etendue))
        }
    }

    fn additive(&mut self) -> ResultatExpr<Noeud> {
        let mut g = self.multiplicative()?;
        loop {
            let op = match self.voir() {
                Jeton::Plus => OpBinaire::Plus,
                Jeton::Moins => OpBinaire::Moins,
                _ => return Ok(g),
            };
            self.avancer();
            let d = self.multiplicative()?;
            self.enchainer()?;
            g = binaire(op, g, d);
        }
    }

    fn multiplicative(&mut self) -> ResultatExpr<Noeud> {
        let mut g = self.unaire()?;
        loop {
            let op = match self.voir() {
                Jeton::Fois => OpBinaire::Fois,
                Jeton::Divise => OpBinaire::Divise,
                _ => return Ok(g),
            };
            self.avancer();
            let d = self.unaire()?;
            self.enchainer()?;
            g = binaire(op, g, d);
        }
    }

    fn unaire(&mut self) -> ResultatExpr<Noeud> {
        if self.voir() == &Jeton::Moins {
            let j = self.avancer();
            self.entrer()?;
            let n = self.unaire()?;
            self.sortir();
            let etendue = j.etendue.jusqua(n.etendue);
            return Ok(noeud(Genre::Unaire(OpUnaire::Moins, Box::new(n)), etendue));
        }
        self.primaire()
    }

    fn primaire(&mut self) -> ResultatExpr<Noeud> {
        let j = self.courant().clone();
        let genre = match &j.jeton {
            Jeton::Nombre(n) => Genre::Nombre(*n),
            Jeton::Texte(t) => Genre::Texte(t.clone()),
            Jeton::Vrai => Genre::Booleen(true),
            Jeton::Faux => Genre::Booleen(false),
            Jeton::Nul => Genre::Nul,
            Jeton::ParenG => {
                self.entrer()?;
                self.avancer();
                let mut interieur = self.ou()?;
                if self.voir() != &Jeton::ParenD {
                    return match self.voir() {
                        Jeton::Virgule => erreur(self.courant().etendue, self.message_virgule()),
                        _ => erreur(self.courant().etendue, tr!("Parenthèse fermante attendue.")),
                    };
                }
                let fermante = self.avancer();
                self.sortir();
                interieur.etendue = j.etendue.jusqua(fermante.etendue);
                return Ok(interieur);
            }
            Jeton::Mot(m) => {
                let m = m.clone();
                self.avancer();
                return if self.voir() == &Jeton::ParenG { self.appel(m, j.etendue) } else { self.reference(m, j.etendue) };
            }
            Jeton::Fin => return erreur(j.etendue, tr!("Formule incomplète : une valeur est attendue.")),
            Jeton::ParenD => return erreur(j.etendue, tr!("Une valeur est attendue avant la parenthèse fermante.")),
            Jeton::Virgule => return erreur(j.etendue, self.message_virgule()),
            Jeton::Et | Jeton::Ou | Jeton::Dans => {
                return erreur(j.etendue, tr!("Une valeur est attendue avant ce mot-clé."));
            }
            _ => return erreur(j.etendue, tr!("Une valeur est attendue ici (nombre, texte, code ou parenthèse).")),
        };
        self.avancer();
        Ok(noeud(genre, j.etendue))
    }

    fn appel(&mut self, nom: String, etendue_nom: Etendue) -> ResultatExpr<Noeud> {
        self.entrer()?;
        self.avancer(); // (
        let mut arguments = Vec::new();
        if self.voir() != &Jeton::ParenD {
            loop {
                arguments.push(self.ou()?);
                match self.voir() {
                    Jeton::Virgule => {
                        self.avancer();
                    }
                    Jeton::ParenD => break,
                    _ => {
                        return erreur(
                            self.courant().etendue,
                            tr!("Parenthèse fermante attendue après les arguments de {fonction}(…).", fonction = nom.to_lowercase()),
                        )
                    }
                }
            }
        }
        let fermante = self.avancer();
        self.sortir();
        Ok(noeud(Genre::Appel { nom: nom.to_lowercase(), etendue_nom, arguments }, etendue_nom.jusqua(fermante.etendue)))
    }

    fn reference(&mut self, racine: String, etendue_racine: Etendue) -> ResultatExpr<Noeud> {
        let mut fin = etendue_racine;
        let mut index = None;
        if self.voir() == &Jeton::CrochetG {
            self.avancer();
            self.entrer()?;
            let i = self.ou()?;
            if self.voir() != &Jeton::CrochetD {
                return erreur(self.courant().etendue, tr!("Crochet fermant ] attendu."));
            }
            fin = self.avancer().etendue;
            self.sortir();
            index = Some(Box::new(i));
            if self.voir() != &Jeton::Point {
                return erreur(
                    fin,
                    tr!("Après {racine}[…], indiquez le code voulu, ex. {racine}[1].ouverture.", racine = racine),
                );
            }
        }
        let mut champ = None;
        if self.voir() == &Jeton::Point {
            let point = self.avancer();
            match self.courant().jeton.clone() {
                Jeton::Mot(c) => {
                    let e = self.avancer().etendue;
                    champ = Some((c, e));
                    fin = e;
                }
                _ => return erreur(point.etendue, tr!("Un code est attendu après le point (ex. article.essence).")),
            }
            if self.voir() == &Jeton::Point {
                return erreur(self.courant().etendue, tr!("Une référence a au plus deux parties (ex. article.essence)."));
            }
        }
        Ok(noeud(Genre::Reference(Reference { racine, etendue_racine, index, champ }), etendue_racine.jusqua(fin)))
    }
}
