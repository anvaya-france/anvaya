//! Ce qui rend possible une réponse grisée, ou la valeur acceptée la plus proche d'un nombre
//! refusé (étape U1). Demandé quand l'utilisateur ouvre l'explication : la configuration est
//! chargée une fois, puis des variantes sont évaluées en mémoire (une autre réponse, un autre
//! nombre) jusqu'à trouver celles qui conviennent, dans une limite d'essais et de temps.
//! Règles : docs/configurateur.md.

use std::time::{Duration, Instant};

use rusqlite::Connection;
use rust_decimal::Decimal;
use serde::Serialize;
use serde_json::Value as Json;

use super::etat::{decimal_de, emplacement, nombre_max, renseignee, valeurs_proches, Noeud, SaisieConfiguration};
use super::modele::{ActionConfiguration, Question, TypeQuestion};
use super::{preparer, DemandeConfiguration, Preparation};
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::expression::evaluation::Valeur;
use crate::expression::syntaxe::{parcourir, Genre};
use crate::expression::Expression;

/// Évaluations au plus par recherche.
pub const ESSAIS_MAX: usize = 150;
/// Durée au plus d'une recherche.
pub const DUREE_MAX: Duration = Duration::from_millis(400);
/// Réponses proposées au plus par question à choix.
const PAR_QUESTION: usize = 5;
/// Valeurs essayées au plus par question.
const VALEURS_MAX: usize = 40;
/// Pas essayés au plus de chaque côté d'un nombre refusé par sa formule de validation.
const PAS_MAX: i64 = 25;

/// Un changement qui convient : la réponse à donner, et sa phrase.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deblocage {
    /// Question à changer (« largeur », « vantaux[2].ouverture »).
    pub chemin: String,
    /// Réponse à saisir, telle que l'assistant l'envoie.
    pub valeur: Json,
    /// « Largeur : 700 mm », « Vantail 2 · Ouverture : Fixe ».
    pub texte: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatDeblocage {
    pub propositions: Vec<Deblocage>,
    /// Faux : la limite d'essais ou de temps a arrêté la recherche avant la fin.
    pub complet: bool,
}

/// Chemin d'une question → (chemin de son nœud, code) : « vantaux[2].ouverture » →
/// (« vantaux[2] », « ouverture »).
fn decouper(chemin: &str) -> (&str, &str) {
    chemin.rsplit_once('.').unwrap_or(("", chemin))
}

/// Le nœud d'un chemin (« » : le produit).
pub(crate) fn noeud_au<'a, 'm>(racine: &'a Noeud<'m>, chemin: &str) -> Option<&'a Noeud<'m>> {
    let mut n = racine;
    for segment in chemin.split('.').filter(|s| !s.is_empty()) {
        let (code, rang) = emplacement(segment)?;
        let i = n.modele.sous_produits.iter().position(|s| s.code == code)?;
        n = n.enfants.get(i)?.get(rang)?;
    }
    Some(n)
}

/// Le produit parent d'un sous-produit.
fn parent_de<'a, 'm>(racine: &'a Noeud<'m>, n: &Noeud) -> Option<&'a Noeud<'m>> {
    if n.chemin.is_empty() {
        return None;
    }
    noeud_au(racine, n.chemin.rsplit_once('.').map_or("", |(p, _)| p))
}

/// La saisie avec une autre réponse à une question.
fn avec(saisie: &SaisieConfiguration, chemin_noeud: &str, code: &str, valeur: Json) -> SaisieConfiguration {
    let mut s = saisie.clone();
    s.noeud_mut(chemin_noeud).reponses.insert(code.to_string(), valeur);
    s
}

fn nombre_json(d: Decimal) -> Json {
    serde_json::from_str(&d.normalize().to_string()).unwrap_or(Json::Null)
}

/// Ce que la variante doit obtenir.
enum Objectif {
    /// Cette réponse proposée, sa question affichée.
    Reponse { noeud: String, question: String, reponse: String },
    /// Plus d'erreur sur cette question.
    Valide { chemin: String },
}

impl Objectif {
    /// Avec le changement proposé, la réponse visée une fois choisie l'est vraiment (une règle
    /// déclenchée par ce choix pourrait la retirer) ; vrai pour l'objectif « valide ».
    fn confirme(&self, preparation: &Preparation, saisie: &SaisieConfiguration) -> bool {
        let Self::Reponse { noeud, question, reponse } = self else { return true };
        let avant = preparation.racine(saisie.clone());
        let Some(n) = noeud_au(&avant, noeud) else { return false };
        let multiple = n.modele.question(question).is_some_and(|q| q.type_question == TypeQuestion::ChoixMultiple);
        let valeur = match n.valeurs.get(question) {
            Some(Valeur::Liste(l)) => Json::Array(l.iter().cloned().chain(std::iter::once(reponse.clone())).map(Json::String).collect()),
            _ if multiple => Json::Array(vec![Json::String(reponse.clone())]),
            _ => Json::String(reponse.clone()),
        };
        let racine = preparation.racine(avec(saisie, noeud, question, valeur));
        noeud_au(&racine, noeud).is_some_and(|n| match n.valeurs.get(question) {
            Some(Valeur::Texte(c)) => c.eq_ignore_ascii_case(reponse),
            Some(Valeur::Liste(l)) => l.iter().any(|c| c.eq_ignore_ascii_case(reponse)),
            _ => false,
        })
    }

    fn atteint(&self, racine: &Noeud) -> bool {
        match self {
            // Proposée, et pas verrouillée par une règle sur une autre réponse (audit).
            Self::Reponse { noeud, question, reponse } => noeud_au(racine, noeud).is_some_and(|n| {
                n.visibles.contains(question) && !n.indisponibles.get(question).is_some_and(|s| s.contains(reponse)) && !n.verrous.contains_key(question)
            }),
            Self::Valide { chemin } => {
                let (mut erreurs, mut anomalies) = (Vec::new(), Vec::new());
                racine.valider(&mut erreurs, &mut anomalies);
                !erreurs.iter().any(|(c, _)| c == chemin)
            }
        }
    }
}

/// Une valeur à essayer ; un nombre garde sa valeur pour savoir de quel côté il tombe.
struct Candidat {
    valeur: Json,
    nombre: Option<Decimal>,
}

struct Recherche<'p> {
    preparation: &'p Preparation,
    saisie: SaisieConfiguration,
    debut: Instant,
    essais: usize,
    complet: bool,
}

impl Recherche<'_> {
    fn epuisee(&mut self) -> bool {
        let finie = self.essais >= ESSAIS_MAX || self.debut.elapsed() >= DUREE_MAX;
        if finie {
            self.complet = false;
        }
        finie
    }

    /// Essaie des valeurs pour une question, dans l'ordre : au plus `PAR_QUESTION` réponses
    /// qui conviennent, ou, pour un nombre, la plus proche en dessous et au-dessus.
    fn chercher(&mut self, n: &Noeud, q: &Question, candidats: Vec<Candidat>, objectif: &Objectif) -> Vec<Deblocage> {
        let actuel = match n.valeurs.get(&q.code) {
            Some(Valeur::Nombre(v)) => Some(*v),
            _ => None,
        };
        let (mut dessous, mut dessus) = (false, false);
        let mut trouves = Vec::new();
        for c in candidats {
            let cote_dessous = matches!((c.nombre, actuel), (Some(x), Some(v)) if x < v);
            if c.nombre.is_some() && ((cote_dessous && dessous) || (!cote_dessous && dessus)) {
                continue;
            }
            if self.epuisee() {
                break;
            }
            self.essais += 1;
            let saisie = avec(&self.saisie, &n.chemin, &q.code, c.valeur.clone());
            let racine = self.preparation.racine(saisie.clone());
            if !objectif.atteint(&racine) || !objectif.confirme(self.preparation, &saisie) {
                continue;
            }
            trouves.push(Deblocage { chemin: n.chemin_de(&q.code), texte: texte_de(n, q, &c.valeur), valeur: c.valeur });
            if c.nombre.is_some() {
                if cote_dessous {
                    dessous = true;
                } else {
                    dessus = true;
                }
                if (dessous && dessus) || actuel.is_none() {
                    break;
                }
            } else if trouves.len() >= PAR_QUESTION {
                break;
            }
        }
        trouves
    }
}

/// « Largeur : 700 mm », « Vantail 2 · Ouverture : Fixe », « Accessoires : sans Porte-bagages ».
fn texte_de(n: &Noeud, q: &Question, valeur: &Json) -> String {
    let libelle = |c: &str| q.reponse(c).map_or_else(|| c.to_string(), |r| r.libelle.clone());
    let prefixe = if n.libelle.is_empty() { String::new() } else { format!("{} · ", n.libelle) };
    let question = format!("{prefixe}{}", q.libelle);
    let ecrite = match (q.type_question, valeur) {
        (TypeQuestion::ChoixMultiple, Json::Array(l)) => {
            let avant: Vec<String> = match n.valeurs.get(&q.code) {
                Some(Valeur::Liste(a)) => a.clone(),
                _ => Vec::new(),
            };
            let apres: Vec<&str> = l.iter().filter_map(Json::as_str).collect();
            match (apres.iter().find(|c| !avant.iter().any(|a| a == *c)), avant.iter().find(|a| !apres.contains(&a.as_str()))) {
                (Some(ajoute), _) => return tr!("{question} : avec {reponse}", question = question, reponse = libelle(ajoute)),
                (None, Some(retire)) => return tr!("{question} : sans {reponse}", question = question, reponse = libelle(retire)),
                _ => apres.iter().map(|c| libelle(c)).collect::<Vec<_>>().join(", "),
            }
        }
        (_, Json::String(c)) => libelle(c),
        (_, Json::Bool(b)) => if *b { tr!("Oui") } else { tr!("Non") },
        (_, Json::Number(x)) => {
            let unite = q.unite.as_deref().map(|u| format!(" {u}")).unwrap_or_default();
            format!("{}{unite}", x.to_string().parse::<Decimal>().map(|d| crate::commun::format::nombre(crate::i18n::langue_interface(), d)).unwrap_or_else(|_| x.to_string()))
        }
        (_, autre) => autre.to_string(),
    };
    tr!("{question} : {valeur}", question = question, valeur = ecrite)
}

/// Nombres écrits dans une formule (seuils à essayer : 700 dans « largeur >= 700 »).
fn nombres(e: &Expression) -> Vec<Decimal> {
    let mut liste = Vec::new();
    parcourir(&e.racine, &mut |t| {
        if let Genre::Nombre(d) = t.genre {
            liste.push(d);
        }
    });
    liste
}

/// Une question à essayer : son nœud, son code, les seuils lus près d'elle.
struct Lue {
    noeud: String,
    question: String,
    seuils: Vec<Decimal>,
}

/// Questions qu'une formule lit, vues depuis `noeud`. Une question fixée par une règle est
/// remplacée par celles que lit la règle, une variable par les questions qui la donnent ou que
/// lit sa formule (un niveau).
fn lire<'m>(racine: &Noeud<'m>, noeud: &Noeud<'m>, texte: &str, lues: &mut Vec<Lue>, remonter: bool) {
    let Ok(e) = Expression::analyser(texte) else { return };
    let seuils = nombres(&e);
    let mut ajouter = |n: &Noeud, code: &str, seuils: &[Decimal]| match lues.iter_mut().find(|l| l.noeud == n.chemin && l.question == code) {
        Some(l) => l.seuils.extend_from_slice(seuils),
        None => lues.push(Lue { noeud: n.chemin.clone(), question: code.to_string(), seuils: seuils.to_vec() }),
    };
    let mut plus_loin: Vec<(String, String)> = Vec::new();
    for cle in e.references() {
        let (tete, champ) = cle.split_once('.').map_or((cle.as_str(), None), |(a, b)| (a, Some(b)));
        let (cible, code): (&Noeud, &str) = match (tete, champ) {
            ("parent", Some(c)) => match parent_de(racine, noeud) {
                Some(p) => (p, c),
                None => continue,
            },
            ("reponse" | "article" | "client", _) => continue,
            (q, _) if noeud.modele.question(q).is_some() => (noeud, q),
            (v, None) => {
                for q in noeud.modele.questions.iter().filter(|q| q.reponses.iter().any(|r| r.variables.iter().any(|(c, _)| c == v))) {
                    ajouter(noeud, &q.code, &[]);
                }
                if let Some(f) = noeud.modele.variables.iter().find(|x| x.code == v).and_then(|x| renseignee(&x.expression)) {
                    plus_loin.push((noeud.chemin.clone(), f.to_string()));
                }
                continue;
            }
            _ => continue,
        };
        if !cible.visibles.contains(code) {
            continue;
        }
        if cible.verrous.contains_key(code) {
            for regle in cible.modele.regles.iter().filter(|r| r.action == ActionConfiguration::FixerReponse && r.cible.as_deref() == Some(code)) {
                for t in [renseignee(&regle.condition), renseignee(&regle.expression)].into_iter().flatten() {
                    plus_loin.push((cible.chemin.clone(), t.to_string()));
                }
            }
            continue;
        }
        ajouter(cible, code, &seuils);
    }
    if remonter {
        for (chemin, t) in plus_loin {
            if let Some(n) = noeud_au(racine, &chemin) {
                lire(racine, n, &t, lues, false);
            }
        }
    }
}

/// Valeurs à essayer pour une question, les plus proches d'abord pour un nombre.
fn candidats(n: &Noeud, q: &Question, seuils: &[Decimal]) -> Vec<Candidat> {
    let disponible = |code: &str| !n.indisponibles.get(&q.code).is_some_and(|s| s.contains(code));
    let simple = |valeur: Json| Candidat { valeur, nombre: None };
    match (q.type_question, n.valeurs.get(&q.code)) {
        (TypeQuestion::ChoixUnique, actuel) => q
            .reponses
            .iter()
            .filter(|r| disponible(&r.code) && actuel != Some(&Valeur::Texte(r.code.clone())))
            .take(VALEURS_MAX)
            .map(|r| simple(Json::String(r.code.clone())))
            .collect(),
        (TypeQuestion::ChoixMultiple, actuel) => {
            let choisies: Vec<String> = match actuel {
                Some(Valeur::Liste(l)) => l.clone(),
                _ => Vec::new(),
            };
            q.reponses
                .iter()
                .filter(|r| choisies.contains(&r.code) || disponible(&r.code))
                .take(VALEURS_MAX)
                .map(|r| {
                    let suite: Vec<Json> = if choisies.contains(&r.code) {
                        choisies.iter().filter(|c| **c != r.code).map(|c| Json::String(c.clone())).collect()
                    } else {
                        choisies.iter().chain(std::iter::once(&r.code)).map(|c| Json::String(c.clone())).collect()
                    };
                    simple(Json::Array(suite))
                })
                .collect()
        }
        // Sans réponse : oui et non sont essayés tous les deux (audit).
        (TypeQuestion::Booleen, None) => vec![simple(Json::Bool(true)), simple(Json::Bool(false))],
        (TypeQuestion::Booleen, actuel) => vec![simple(Json::Bool(actuel != Some(&Valeur::Booleen(true))))],
        (TypeQuestion::Nombre, actuel) => {
            let actuel = match actuel {
                Some(Valeur::Nombre(v)) => Some(*v),
                _ => None,
            };
            let pas = q.pas.map(decimal_de).filter(|p| *p > Decimal::ZERO).unwrap_or(Decimal::ONE);
            // Seuils écrits dans les formules : seulement ceux qu'une réponse peut prendre.
            let mut valeurs: Vec<Decimal> = seuils
                .iter()
                .filter(|s| s.abs() < nombre_max())
                .flat_map(|s| [Some(*s), s.checked_sub(pas), s.checked_add(pas)])
                .flatten()
                .collect();
            valeurs.extend(q.valeur_min.map(decimal_de));
            valeurs.extend(q.valeur_max.map(decimal_de));
            ordonner(valeurs, actuel, q)
        }
        _ => Vec::new(),
    }
}

/// Nombres acceptés par la question (bornes, pas), sans doublon ni la valeur actuelle, les
/// plus proches d'abord.
fn ordonner(mut valeurs: Vec<Decimal>, actuel: Option<Decimal>, q: &Question) -> Vec<Candidat> {
    valeurs.retain(|x| valeurs_proches(q, *x).is_empty() && Some(*x) != actuel);
    let distance = |x: &Decimal| actuel.map_or(*x, |v| x.checked_sub(v).map_or(Decimal::MAX, |d| d.abs()));
    valeurs.sort_by(|a, b| distance(a).cmp(&distance(b)).then(a.cmp(b)));
    valeurs.dedup();
    valeurs.into_iter().take(VALEURS_MAX).map(|x| Candidat { valeur: nombre_json(x), nombre: Some(x) }).collect()
}

/// Ce qui rend possible la réponse `reponse` (grisée) de la question `chemin`, ou, sans
/// réponse, la valeur acceptée la plus proche du nombre refusé de la question `chemin`.
pub fn debloquer(conn: &Connection, demande: &DemandeConfiguration, chemin: &str, reponse: Option<&str>) -> Resultat<ResultatDeblocage> {
    let preparation = preparer(conn, demande)?;
    let racine = preparation.racine(demande.saisie.clone());
    let introuvable = || AppError::validation("chemin", tr!("Question introuvable dans cette configuration."));
    let (chemin_noeud, code) = decouper(chemin);
    let noeud = noeud_au(&racine, chemin_noeud).ok_or_else(introuvable)?;
    let q = noeud.modele.question(code).ok_or_else(introuvable)?;
    let mut recherche = Recherche { preparation: &preparation, saisie: demande.saisie.clone(), debut: Instant::now(), essais: 0, complet: true };
    let propositions = match reponse {
        Some(code_reponse) => pour_reponse(&mut recherche, &racine, noeud, q, code_reponse),
        None => pour_nombre(&mut recherche, noeud, q, chemin),
    };
    Ok(ResultatDeblocage { propositions, complet: recherche.complet })
}

fn pour_reponse(recherche: &mut Recherche, racine: &Noeud, noeud: &Noeud, q: &Question, code_reponse: &str) -> Vec<Deblocage> {
    let Some(r) = q.reponse(code_reponse) else { return Vec::new() };
    if !noeud.indisponibles.get(&q.code).is_some_and(|s| s.contains(&r.code)) {
        return Vec::new();
    }
    // Les conditions qui la retirent, dans l'ordre du moteur.
    let mut lues = Vec::new();
    if let Some(t) = renseignee(&q.reponses_si).filter(|t| noeud.tester_reponse(t, r) == Ok(false)) {
        lire(racine, noeud, t, &mut lues, true);
    }
    if let Some(t) = renseignee(&r.disponible_si).filter(|t| noeud.tester_reponse(t, r) != Ok(true)) {
        lire(racine, noeud, t, &mut lues, true);
    }
    lues.retain(|l| !(l.noeud == noeud.chemin && l.question == q.code));
    let objectif = Objectif::Reponse { noeud: noeud.chemin.clone(), question: q.code.clone(), reponse: r.code.clone() };
    let mut propositions = Vec::new();
    for l in lues {
        let (Some(n), true) = (noeud_au(racine, &l.noeud), !recherche.epuisee()) else { continue };
        let Some(cq) = n.modele.question(&l.question) else { continue };
        let essais = candidats(n, cq, &l.seuils);
        propositions.extend(recherche.chercher(n, cq, essais, &objectif));
    }
    propositions
}

fn pour_nombre(recherche: &mut Recherche, noeud: &Noeud, q: &Question, chemin: &str) -> Vec<Deblocage> {
    let (TypeQuestion::Nombre, Some(Valeur::Nombre(v))) = (q.type_question, noeud.valeurs.get(&q.code)) else { return Vec::new() };
    let v = *v;
    // Bornes et pas : les valeurs se calculent ; sinon (formule de validation), on cherche pas
    // à pas autour de la valeur refusée.
    let proches = valeurs_proches(q, v);
    let valeurs: Vec<Decimal> = if proches.is_empty() {
        let pas = q.pas.map(decimal_de).filter(|p| *p > Decimal::ZERO).unwrap_or(Decimal::ONE);
        (1..=PAS_MAX)
            .flat_map(|k| {
                let ecart = pas.checked_mul(Decimal::from(k));
                [ecart.and_then(|e| v.checked_sub(e)), ecart.and_then(|e| v.checked_add(e))]
            })
            .flatten()
            .collect()
    } else {
        proches
    };
    let essais = ordonner(valeurs, Some(v), q);
    recherche.chercher(noeud, q, essais, &Objectif::Valide { chemin: chemin.to_string() })
}
