//! Contrôle d'une expression à l'enregistrement : références connues du catalogue, types
//! compatibles, résultat attendu par le champ (`Usage`). Messages en français, avec la
//! partie fautive.

use serde::{Deserialize, Serialize};

use super::dictionnaire::Dictionnaire;
use super::evaluation::{arite, FONCTIONS};
use super::syntaxe::{CibleDans, Expression, Genre, Noeud, OpBinaire, OpUnaire, Reference};
use super::{plus_proche, Etendue, ErreurExpression, ResultatExpr, MOTS_RESERVES};

/// Type d'une valeur, connu à l'enregistrement (`Inconnu` : tout type, ex. null).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeExpr {
    Nombre,
    Texte,
    Booleen,
    Date,
    Liste,
    Inconnu,
}

impl TypeExpr {
    pub fn libelle(self) -> &'static str {
        match self {
            Self::Nombre => "un nombre",
            Self::Texte => "un texte",
            Self::Booleen => "oui/non",
            Self::Date => "une date",
            Self::Liste => "une liste",
            Self::Inconnu => "une valeur",
        }
    }

    fn accepte(self, attendu: TypeExpr) -> bool {
        self == attendu || self == Self::Inconnu
    }
}

/// Ce que le champ attend de la formule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Usage {
    /// Formule d'une ligne de grille de prix : un nombre (€) ; prix_base permis.
    FormuleGrille,
    /// Quantité, montant, remise, nombre de sous-produits : un nombre.
    Nombre,
    /// Condition (inclure_si, visible_si, condition de règle…) : vrai ou faux.
    Condition,
    /// Valeur de tout type (variable, réponse fixée…).
    Valeur,
    /// Une seule référence (opérande d'une condition de grille).
    Operande,
}

/// Contrôle l'expression : renvoie le type de son résultat.
pub fn verifier(expression: &Expression, usage: Usage, dico: &Dictionnaire) -> ResultatExpr<TypeExpr> {
    let v = Verificateur { dico, usage, expression };
    let racine = &expression.racine;
    // « 1,5 » : dans une fonction, la virgule se lirait comme un séparateur d'arguments.
    if let Some(&virgule) = expression.virgules_decimales.first() {
        return erreur(
            Etendue::new(virgule, virgule + 1),
            "Les décimales s'écrivent avec un point : 1.5. Pour séparer deux arguments, mettez une espace après la virgule.",
        );
    }
    if usage == Usage::Operande && !matches!(racine.genre, Genre::Reference(_)) {
        return erreur(racine.etendue, "Indiquez une seule référence, ex. largeur ou article.essence.");
    }
    let t = v.type_de(racine)?;
    match usage {
        Usage::FormuleGrille | Usage::Nombre if !t.accepte(TypeExpr::Nombre) => {
            erreur(racine.etendue, format!("Le résultat doit être un nombre ; ici {}.", t.libelle()))
        }
        Usage::Condition if !t.accepte(TypeExpr::Booleen) => erreur(
            racine.etendue,
            format!("Le résultat doit être une condition, vraie ou fausse (ex. largeur > 1200) ; ici {}.", t.libelle()),
        ),
        _ => Ok(t),
    }
}

/// Analyse et contrôle un texte en une fois.
pub fn verifier_texte(texte: &str, usage: Usage, dico: &Dictionnaire) -> ResultatExpr<(Expression, TypeExpr)> {
    let e = Expression::analyser(texte)?;
    let t = verifier(&e, usage, dico)?;
    Ok((e, t))
}

fn erreur<T>(etendue: Etendue, message: impl Into<String>) -> ResultatExpr<T> {
    Err(ErreurExpression::new(etendue, message))
}

/// Deux types qui peuvent se comparer (vide accepté ; date = texte ISO ; oui/non = 0 / 1).
fn compatibles(a: TypeExpr, b: TypeExpr) -> bool {
    use TypeExpr::*;
    a == b
        || a == Inconnu
        || b == Inconnu
        || matches!((a, b), (Date, Texte) | (Texte, Date) | (Booleen, Nombre) | (Nombre, Booleen))
}

/// Ce qu'on lit d'un article en plus de ses propriétés (un code de propriété ne peut pas
/// reprendre ces noms).
pub const ATTRIBUTS_ARTICLE: [&str; 5] = ["code", "designation", "famille", "familles", "nature"];

/// Chiffres d'une ligne de devis lus par les règles de validation (étape C7b) : prix unitaire HT
/// avant remise (€), remise (%), total HT (€), taux de marque et taux de marge (%).
pub const CHIFFRES_LIGNE: [&str; 5] = ["prix_unitaire", "remise", "total_ht", "taux_marque", "taux_marge"];
/// Chiffres du devis : total HT (€), remise globale (%), taux de marque et de marge (%).
pub const CHIFFRES_DOCUMENT: [&str; 4] = ["total_ht", "remise", "taux_marque", "taux_marge"];

/// Noms français courants des fonctions, pour la suggestion.
const ALIAS: &[(&str, &str)] = &[
    ("si", "if"),
    ("arrondi", "round"),
    ("arrondir", "round"),
    ("plancher", "floor"),
    ("ent", "floor"),
    ("plafond", "ceil"),
    ("compte", "count"),
    ("nb", "count"),
    ("nombre", "count"),
    ("somme", "sum"),
    ("mini", "min"),
    ("maxi", "max"),
    ("libelle", "label"),
    ("est_nul", "is_null"),
    ("estvide", "is_null"),
    ("plus_petit", "least"),
    ("plus_grand", "greatest"),
];

/// Signature affichée dans les messages d'arguments.
fn signature(nom: &str) -> &'static str {
    match nom {
        "if" => "if(condition, si vrai, si faux)",
        "coalesce" => "coalesce(valeur, valeur si vide…)",
        "is_null" => "is_null(valeur)",
        "least" => "least(a, b…)",
        "greatest" => "greatest(a, b…)",
        "floor" => "floor(nombre)",
        "ceil" => "ceil(nombre)",
        "round" => "round(nombre, décimales)",
        "label" => "label(question)",
        "count" => "count(sous-produits ou question) ou count(sous-produits, condition)",
        "sum" => "sum(sous-produits, nombre)",
        "min" => "min(sous-produits, nombre)",
        "max" => "max(sous-produits, nombre)",
        "est_standard" => "est_standard(question nombre)",
        "standard_dessous" => "standard_dessous(question nombre)",
        "standard_dessus" => "standard_dessus(question nombre)",
        _ => "",
    }
}

struct Verificateur<'a> {
    dico: &'a Dictionnaire,
    usage: Usage,
    expression: &'a Expression,
}

impl Verificateur<'_> {
    fn code_inconnu(&self, code: &str, etendue: Etendue, candidats: Vec<&str>) -> ErreurExpression {
        let minuscule = code.to_lowercase();
        if minuscule != code && (candidats.contains(&minuscule.as_str()) || self.dico.ouvert) {
            return ErreurExpression::new(etendue, format!("Les codes s'écrivent en minuscules : « {minuscule} »."));
        }
        match plus_proche(code, candidats) {
            Some(s) => ErreurExpression::new(etendue, format!("Code inconnu : « {code} ». Vouliez-vous dire « {s} » ?")),
            None => ErreurExpression::new(etendue, format!("Code inconnu : « {code} » (ni question ni variable du catalogue).")),
        }
    }

    /// Type d'un code d'un produit (question ou variable), ou erreur s'il est inconnu.
    fn type_code(&self, code: &str, etendue: Etendue) -> ResultatExpr<TypeExpr> {
        if let Some(t) = self.dico.type_code(code) {
            return Ok(t);
        }
        if self.dico.ouvert && super::code_valide(code) && !MOTS_RESERVES.contains(&code) {
            return Ok(TypeExpr::Inconnu);
        }
        Err(self.code_inconnu(code, etendue, self.dico.codes()))
    }

    fn propriete(&self, code: &str, etendue: Etendue, avec_code: bool) -> ResultatExpr<TypeExpr> {
        if let Some(t) = self.dico.proprietes.get(code) {
            return Ok(*t);
        }
        if self.dico.ouvert && super::code_valide(code) {
            return Ok(TypeExpr::Inconnu);
        }
        let mut candidats: Vec<&str> = self.dico.proprietes.keys().map(String::as_str).collect();
        if avec_code {
            candidats.extend(ATTRIBUTS_ARTICLE);
        }
        Err(match plus_proche(code, candidats) {
            Some(s) => ErreurExpression::new(etendue, format!("Propriété inconnue : « {code} ». Vouliez-vous dire « {s} » ?")),
            None => ErreurExpression::new(etendue, format!("Propriété inconnue : « {code} » (Bibliothèque › Référentiel › Propriétés des articles).")),
        })
    }

    fn reference(&self, r: &Reference, etendue: Etendue) -> ResultatExpr<TypeExpr> {
        let racine = r.racine.as_str();
        let champ = r.champ.as_ref().map(|(c, e)| (c.as_str(), *e));
        if self.dico.ouvert {
            if let Some(t) = self.dico.types_connus.get(&r.cle()) {
                return Ok(*t);
            }
        }
        match (racine, &r.index, champ) {
            ("article", None, Some((c, e))) => match c {
                "code" | "designation" | "famille" | "nature" => Ok(TypeExpr::Texte),
                "familles" => Ok(TypeExpr::Liste),
                p => self.propriete(p, e, true),
            },
            ("article", ..) => erreur(
                etendue,
                "« article » s'utilise avec un point : article.code, article.designation, article.famille, article.familles, article.nature ou article.<propriété>.",
            ),
            ("client", None, Some(("code" | "tarif", _))) => Ok(TypeExpr::Texte),
            ("client", ..) => erreur(etendue, "« client » s'utilise ainsi : client.code ou client.tarif (nom de sa liste de prix)."),
            ("ligne" | "document", None, Some(_)) if !self.dico.validation && !self.dico.ouvert => erreur(
                etendue,
                "ligne.… et document.… s'utilisent dans les règles de validation des devis (Bibliothèque › Référentiel › Règles de prix et de devis).",
            ),
            ("ligne", None, Some((c, e))) => match c {
                c if CHIFFRES_LIGNE.contains(&c) => Ok(TypeExpr::Nombre),
                c => Err(match plus_proche(c, CHIFFRES_LIGNE.to_vec()) {
                    Some(s) => ErreurExpression::new(e, format!("« ligne.{c} » n'existe pas. Vouliez-vous dire « ligne.{s} » ?")),
                    None => ErreurExpression::new(e, format!("« ligne.{c} » n'existe pas : ligne.{}.", CHIFFRES_LIGNE.join(", ligne."))),
                }),
            },
            ("ligne", ..) => erreur(etendue, format!("« ligne » s'utilise avec un point : ligne.{}.", CHIFFRES_LIGNE.join(", ligne."))),
            ("document", None, Some((c, e))) => match c {
                c if CHIFFRES_DOCUMENT.contains(&c) => Ok(TypeExpr::Nombre),
                c => Err(match plus_proche(c, CHIFFRES_DOCUMENT.to_vec()) {
                    Some(s) => ErreurExpression::new(e, format!("« document.{c} » n'existe pas. Vouliez-vous dire « document.{s} » ?")),
                    None => ErreurExpression::new(e, format!("« document.{c} » n'existe pas : document.{}.", CHIFFRES_DOCUMENT.join(", document."))),
                }),
            },
            ("document", ..) => erreur(etendue, format!("« document » s'utilise avec un point : document.{}.", CHIFFRES_DOCUMENT.join(", document."))),
            ("montant", None, Some(_)) if !self.dico.montants && !self.dico.ouvert => {
                erreur(etendue, "montant.… s'utilise dans une règle « Ajuster le prix » : montant.base, montant.total ou montant.<question>.")
            }
            ("montant", None, Some((c, e))) => match c {
                "base" | "total" => Ok(TypeExpr::Nombre),
                q if self.dico.ouvert || self.dico.questions.get(q).is_some_and(|x| x.choix_unique || x.genre == TypeExpr::Liste) => Ok(TypeExpr::Nombre),
                q => {
                    let mut candidats: Vec<&str> = self.dico.questions.iter().filter(|(_, x)| x.choix_unique || x.genre == TypeExpr::Liste).map(|(k, _)| k.as_str()).collect();
                    candidats.extend(["base", "total"]);
                    Err(match plus_proche(q, candidats) {
                        Some(s) => ErreurExpression::new(e, format!("« montant.{q} » n'existe pas. Vouliez-vous dire « montant.{s} » ?")),
                        None => ErreurExpression::new(e, format!("« montant.{q} » n'existe pas : montant.base, montant.total ou montant.<question à choix>.")),
                    })
                }
            },
            ("montant", ..) => erreur(etendue, "« montant » s'utilise avec un point : montant.base, montant.total ou montant.<question>."),
            ("reponse", None, Some((c, e))) => {
                if !self.dico.reponse && !self.dico.ouvert {
                    return erreur(
                        etendue,
                        "reponse.… s'utilise dans « Réponses proposées si » ou dans « disponible si » d'une réponse (propriété de son article).",
                    );
                }
                match c {
                    "code" | "designation" => Ok(TypeExpr::Texte),
                    p => self.propriete(p, e, false),
                }
            }
            ("reponse", ..) => erreur(etendue, "« reponse » s'utilise avec un point : reponse.<propriété> de son article, ou reponse.code."),
            ("parent", None, Some((c, e))) => self.type_code(c, e),
            ("parent", ..) => erreur(etendue, "« parent » s'utilise avec un point : parent.<code> (réponse du produit parent)."),
            ("quantite", None, None) => Ok(TypeExpr::Nombre),
            ("prix_base", None, None) => {
                if self.usage == Usage::FormuleGrille || self.dico.ouvert {
                    Ok(TypeExpr::Nombre)
                } else {
                    erreur(etendue, "prix_base ne s'utilise que dans une formule de grille de prix.")
                }
            }
            ("quantite" | "prix_base", ..) => erreur(etendue, format!("« {racine} » s'utilise seul.")),
            (f, ..) if arite(f).is_some() => erreur(etendue, format!("« {f} » est une fonction : {}.", signature(f))),
            (slot, Some(index), champ) => {
                if !self.dico.sous_produits.contains(slot) && !self.dico.ouvert {
                    return Err(self.code_inconnu(slot, r.etendue_racine, self.dico.sous_produits.iter().map(String::as_str).collect()));
                }
                let t = self.type_de(index)?;
                if !t.accepte(TypeExpr::Nombre) {
                    return erreur(index.etendue, "Le numéro d'un sous-produit est un nombre, ex. vantaux[1].");
                }
                match champ {
                    Some((c, e)) => self.type_code(c, e),
                    None => erreur(etendue, format!("Après {slot}[…], indiquez le code voulu, ex. {slot}[1].ouverture.")),
                }
            }
            (code, None, Some((c, e))) => {
                if self.dico.sous_produits.contains(code) {
                    return erreur(etendue, format!("« {code} » est un sous-produit : {code}[1].{c} pour le premier."));
                }
                match self.dico.questions.get(code) {
                    Some(q) if q.choix_unique => self.propriete(c, e, false),
                    Some(_) => erreur(
                        r.etendue_racine,
                        format!("« {code} » n'est pas une question à choix unique : elle n'a pas d'article dont lire les propriétés."),
                    ),
                    None if self.dico.ouvert && super::code_valide(code) => Ok(TypeExpr::Inconnu),
                    None => Err(self.code_inconnu(code, r.etendue_racine, self.dico.questions.keys().map(String::as_str).collect())),
                }
            }
            (code, None, None) => {
                if self.dico.sous_produits.contains(code) {
                    return erreur(etendue, format!("« {code} » est un sous-produit : count({code}), ou {code}[1].<code> pour le premier."));
                }
                if MOTS_RESERVES.contains(&code) {
                    return erreur(etendue, format!("« {code} » est un mot réservé."));
                }
                self.type_code(code, etendue)
            }
        }
    }

    /// Question à choix désignée par ce nœud (`ouverture`, `parent.ouverture`, `vantaux[1].ouverture`).
    fn question_de(&self, n: &Noeud) -> Option<(&str, &super::dictionnaire::Question)> {
        let Genre::Reference(r) = &n.genre else { return None };
        let code = match (&r.index, &r.champ) {
            (None, None) => r.racine.as_str(),
            (None, Some((c, _))) if r.racine == "parent" => c.as_str(),
            (Some(_), Some((c, _))) => c.as_str(),
            _ => return None,
        };
        self.dico.questions.get_key_value(code).map(|(k, q)| (k.as_str(), q))
    }

    /// Un texte comparé à une question à choix doit être l'une de ses réponses.
    fn verifier_reponse(&self, question: &Noeud, valeur: &Noeud) -> ResultatExpr<()> {
        let (Some((code, q)), Genre::Texte(t)) = (self.question_de(question), &valeur.genre) else { return Ok(()) };
        if q.reponses.is_empty() || q.reponses.iter().any(|r| r.to_lowercase() == t.to_lowercase()) {
            return Ok(());
        }
        let liste = q.reponses.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
        let suite = if q.reponses.len() > 8 { ", …" } else { "" };
        erreur(valeur.etendue, format!("« {t} » n'est pas une réponse de la question « {code} » (réponses : {liste}{suite})."))
    }

    fn type_de(&self, n: &Noeud) -> ResultatExpr<TypeExpr> {
        use TypeExpr::*;
        Ok(match &n.genre {
            Genre::Nombre(_) => Nombre,
            Genre::Texte(_) => Texte,
            Genre::Booleen(_) => Booleen,
            Genre::Nul => Inconnu,
            Genre::Reference(r) => self.reference(r, n.etendue)?,
            Genre::Unaire(OpUnaire::Moins, x) => {
                let t = self.type_de(x)?;
                if !t.accepte(Nombre) {
                    return erreur(x.etendue, format!("Le signe - s'applique à un nombre ; ici {}.", t.libelle()));
                }
                Nombre
            }
            Genre::Unaire(OpUnaire::Non, x) => {
                self.condition(x, "NOT")?;
                Booleen
            }
            Genre::Binaire(op @ (OpBinaire::Et | OpBinaire::Ou), g, d) => {
                self.condition(g, op.symbole())?;
                self.condition(d, op.symbole())?;
                Booleen
            }
            Genre::Binaire(op, g, d) if op.est_calcul() => {
                for x in [g, d] {
                    let t = self.type_de(x)?;
                    if !t.accepte(Nombre) {
                        return erreur(x.etendue, format!("Calcul impossible : « {} » attend des nombres ; ici {}.", op.symbole(), t.libelle()));
                    }
                }
                Nombre
            }
            Genre::Binaire(op, g, d) => {
                let (a, b) = (self.type_de(g)?, self.type_de(d)?);
                if a == Liste || b == Liste {
                    let liste = if a == Liste { g } else { d };
                    let code: String =
                        self.expression.texte.chars().skip(liste.etendue.debut).take(liste.etendue.fin - liste.etendue.debut).collect();
                    return erreur(n.etendue, format!("Une question à choix multiple se teste avec IN, ex. 'ob' IN {code}."));
                }
                if matches!(op, OpBinaire::Egal | OpBinaire::Different) {
                    if !compatibles(a, b) {
                        return erreur(n.etendue, format!("Comparaison entre {} et {} : toujours fausse.", a.libelle(), b.libelle()));
                    }
                    self.verifier_reponse(g, d)?;
                    self.verifier_reponse(d, g)?;
                } else {
                    for (x, t) in [(g, a), (d, b)] {
                        if matches!(t, Booleen) {
                            return erreur(x.etendue, format!("« {} » compare des nombres, des textes ou des dates ; ici oui/non.", op.symbole()));
                        }
                    }
                    if !compatibles(a, b) || matches!((a, b), (Booleen, Nombre) | (Nombre, Booleen)) {
                        return erreur(n.etendue, format!("Comparaison impossible entre {} et {}.", a.libelle(), b.libelle()));
                    }
                }
                Booleen
            }
            Genre::Dans(g, cible) => {
                let a = self.type_de(g)?;
                if matches!(a, Liste | Booleen) {
                    return erreur(g.etendue, format!("À gauche de IN, une valeur seule est attendue ; ici {}.", a.libelle()));
                }
                match cible {
                    CibleDans::Liste(elements) => {
                        for e in elements {
                            let t = self.type_de(e)?;
                            if !compatibles(a, t) {
                                return erreur(e.etendue, format!("Liste : {} comparé à {}.", t.libelle(), a.libelle()));
                            }
                            self.verifier_reponse(g, e)?;
                        }
                    }
                    CibleDans::Valeur(v) => {
                        let t = self.type_de(v)?;
                        if !matches!(t, Liste | Texte | Inconnu) {
                            return erreur(v.etendue, "Après IN : une liste entre parenthèses, ex. ('ob', 'fixe'), ou une question à choix multiple.");
                        }
                        self.verifier_reponse(v, g)?;
                    }
                }
                Booleen
            }
            Genre::Appel { nom, etendue_nom, arguments } => self.appel(nom, *etendue_nom, arguments, n.etendue)?,
        })
    }

    /// `ou` : où la condition est attendue (« AND », « NOT », « if(…) »…).
    fn condition(&self, n: &Noeud, ou: &str) -> ResultatExpr<()> {
        let t = self.type_de(n)?;
        if !matches!(t, TypeExpr::Booleen | TypeExpr::Inconnu) {
            return erreur(n.etendue, format!("{ou} : une condition (vrai ou faux) est attendue ; ici {}.", t.libelle()));
        }
        Ok(())
    }

    fn nombre(&self, n: &Noeud, fonction: &str) -> ResultatExpr<()> {
        let t = self.type_de(n)?;
        if !t.accepte(TypeExpr::Nombre) {
            return erreur(n.etendue, format!("{fonction}(…) attend un nombre ; ici {}.", t.libelle()));
        }
        Ok(())
    }

    /// Le premier argument désigne-t-il un emplacement de sous-produits ?
    fn emplacement(&self, n: &Noeud) -> bool {
        match &n.genre {
            Genre::Reference(Reference { racine, index: None, champ: None, .. }) => {
                self.dico.sous_produits.contains(racine) || (self.dico.ouvert && self.dico.type_code(racine).is_none())
            }
            _ => false,
        }
    }

    fn appel(&self, nom: &str, etendue_nom: Etendue, args: &[Noeud], etendue: Etendue) -> ResultatExpr<TypeExpr> {
        use TypeExpr::*;
        let Some((min, max)) = arite(nom) else {
            let suggestion = ALIAS
                .iter()
                .find(|(alias, _)| *alias == nom)
                .map(|(_, f)| *f)
                .or_else(|| plus_proche(nom, FONCTIONS.iter().map(|(f, ..)| *f)));
            return erreur(
                etendue_nom,
                match suggestion {
                    Some(f) => format!("Fonction inconnue : « {nom} ». Vouliez-vous dire {} ?", signature(f)),
                    None => format!("Fonction inconnue : « {nom} »."),
                },
            );
        };
        if args.len() < min || max.is_some_and(|m| args.len() > m) {
            let attendu = match (min, max) {
                (a, Some(b)) if a == b => format!("{a} argument{}", if a > 1 { "s" } else { "" }),
                (a, Some(b)) => format!("{a} ou {b} arguments"),
                (a, None) => format!("au moins {a} argument{}", if a > 1 { "s" } else { "" }),
            };
            return erreur(etendue, format!("{nom}(…) attend {attendu} : {}.", signature(nom)));
        }
        Ok(match nom {
            "if" => {
                self.condition(&args[0], "if(…)")?;
                let (a, b) = (self.type_de(&args[1])?, self.type_de(&args[2])?);
                if !compatibles(a, b) {
                    return erreur(
                        etendue,
                        format!("Les deux résultats de if(…) doivent être du même type ; ici {} et {}.", a.libelle(), b.libelle()),
                    );
                }
                if a == Inconnu {
                    b
                } else {
                    a
                }
            }
            "coalesce" => {
                let mut resultat = Inconnu;
                for a in args {
                    let t = self.type_de(a)?;
                    if resultat == Inconnu {
                        resultat = t;
                    } else if !compatibles(resultat, t) {
                        return erreur(a.etendue, format!("coalesce(…) mélange {} et {}.", resultat.libelle(), t.libelle()));
                    }
                }
                resultat
            }
            "is_null" => {
                self.type_de(&args[0])?;
                Booleen
            }
            "least" | "greatest" | "floor" | "ceil" => {
                for a in args {
                    self.nombre(a, nom)?;
                }
                Nombre
            }
            "round" => {
                self.nombre(&args[0], nom)?;
                if let Some(d) = args.get(1) {
                    match &d.genre {
                        Genre::Nombre(n) if !(n.fract().is_zero() && *n <= rust_decimal::Decimal::TEN) => {
                            return erreur(d.etendue, "Le nombre de décimales va de 0 à 10.");
                        }
                        _ => self.nombre(d, nom)?,
                    }
                }
                Nombre
            }
            "est_standard" | "standard_dessous" | "standard_dessus" => {
                let question_nombre = match &args[0].genre {
                    Genre::Reference(r) if r.index.is_none() && r.champ.is_none() => {
                        self.dico.ouvert || self.dico.questions.get(&r.racine).is_some_and(|q| q.genre == Nombre)
                    }
                    _ => false,
                };
                if !question_nombre {
                    return erreur(args[0].etendue, format!("{nom}(…) s'applique à une question nombre du produit, ex. {nom}(largeur)."));
                }
                if nom == "est_standard" {
                    Booleen
                } else {
                    Nombre
                }
            }
            "label" => {
                let est_choix = self.question_de(&args[0]).is_some_and(|(_, q)| q.choix_unique || q.genre == Liste);
                let ouvert = self.dico.ouvert && matches!(args[0].genre, Genre::Reference(_));
                if !est_choix && !ouvert {
                    return erreur(args[0].etendue, "label(…) s'applique à une question à choix, ex. label(poignee).");
                }
                self.type_de(&args[0])?;
                Texte
            }
            "count" => {
                if self.emplacement(&args[0]) {
                    if let Some(c) = args.get(1) {
                        self.condition(c, "count(…)")?;
                    }
                } else {
                    let multiple = self.question_de(&args[0]).is_some_and(|(_, q)| q.genre == Liste);
                    if !multiple || args.len() == 2 {
                        return erreur(
                            args[0].etendue,
                            "count(…) compte des sous-produits, ex. count(vantaux, ouverture = 'ob'), ou les réponses d'une question à choix multiple.",
                        );
                    }
                }
                Nombre
            }
            "sum" | "min" | "max" => {
                if !self.emplacement(&args[0]) {
                    let conseil = match nom {
                        "min" => " Pour le plus petit de deux nombres : least(a, b).",
                        "max" => " Pour le plus grand de deux nombres : greatest(a, b).",
                        _ => "",
                    };
                    return erreur(args[0].etendue, format!("{nom}(…) s'utilise avec des sous-produits, ex. {nom}(vantaux, largeur).{conseil}"));
                }
                self.nombre(&args[1], nom)?;
                Nombre
            }
            _ => Inconnu,
        })
    }
}
