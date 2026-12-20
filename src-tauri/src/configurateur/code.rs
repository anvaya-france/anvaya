//! Codes de configuration (étape U5) : le gabarit d'un modèle (« {essence}{largeur:4}… ») écrit
//! le code d'une configuration, et le relit pour retrouver ses réponses. Un même mécanisme sert
//! aux références de fabrication, à la saisie rapide sur une ligne de devis, aux listes collées
//! et aux commandes fournisseur. Règles : docs/configurateur.md « Configuration codes (step U5) ».

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value as Json;

use super::deblocage::noeud_au;
use super::etat::{emplacement, Noeud, SaisieConfiguration};
use super::modele::{self, ModeleCharge, Question, TypeQuestion};
use super::publication;
use crate::error::{AppError, Resultat};
use crate::expression::evaluation::Valeur;
use crate::tr;

/// Champ des erreurs du gabarit (éditeur du modèle).
pub const CHAMP: &str = "gabaritCode";
pub const LONGUEUR_MAX: usize = 200;
/// Au-delà, la lecture s'arrête (gabarits très ambigus).
const ESSAIS_MAX: usize = 20_000;

/// Écriture d'un champ : telle quelle, un nombre sur n chiffres, deux textes pour oui / non.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Format {
    Libre,
    Chiffres(usize),
    OuiNon(String, String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Morceau {
    Texte(String),
    /// Le code de l'article configuré.
    Article,
    /// Une question : le chemin de son nœud (emplacements et rangs depuis 0), son code, son
    /// format, et le champ tel qu'écrit (pour les messages).
    Champ { noeud: Vec<(String, usize)>, question: String, format: Format, ecrit: String },
}

impl Morceau {
    fn chemin(noeud: &[(String, usize)]) -> String {
        noeud.iter().map(|(c, r)| format!("{c}[{}]", r + 1)).collect::<Vec<_>>().join(".")
    }
}

/// Découpe un gabarit en texte fixe et en champs ; `{{` et `}}` écrivent une accolade.
pub fn analyser(gabarit: &str) -> Result<Vec<Morceau>, String> {
    let mut morceaux = Vec::new();
    let mut texte = String::new();
    let mut it = gabarit.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '{' if it.peek() == Some(&'{') => {
                it.next();
                texte.push('{');
            }
            '}' if it.peek() == Some(&'}') => {
                it.next();
                texte.push('}');
            }
            '{' => {
                let mut dedans = String::new();
                loop {
                    match it.next() {
                        Some('}') => break,
                        Some('{') | None => return Err(tr!("Accolade « { » non fermée (écrivez {{ pour une accolade dans le texte).")),
                        Some(x) => dedans.push(x),
                    }
                }
                if !texte.is_empty() {
                    morceaux.push(Morceau::Texte(std::mem::take(&mut texte)));
                }
                morceaux.push(champ(&dedans)?);
            }
            '}' => return Err(tr!("Accolade « } » sans « { » (écrivez }} pour une accolade dans le texte).")),
            _ => texte.push(c),
        }
    }
    if !texte.is_empty() {
        morceaux.push(Morceau::Texte(texte));
    }
    if morceaux.iter().all(|m| matches!(m, Morceau::Texte(_))) {
        return Err(tr!("Le gabarit n'a aucun champ : écrivez par exemple {essence}-{largeur:4}."));
    }
    Ok(morceaux)
}

fn champ(dedans: &str) -> Result<Morceau, String> {
    let ecrit = format!("{{{dedans}}}");
    let (chemin, format) = match dedans.split_once(':') {
        Some((c, f)) => (c.trim(), Some(f.trim())),
        None => (dedans.trim(), None),
    };
    if chemin == "article" {
        return match format {
            None => Ok(Morceau::Article),
            Some(_) => Err(tr!("{article} s'écrit sans format.")),
        };
    }
    let mut segments: Vec<&str> = chemin.split('.').map(str::trim).collect();
    let question = segments.pop().unwrap_or_default();
    let code_valide = |c: &str| c.chars().next().is_some_and(|x| x.is_ascii_lowercase() || x == '_') && c.chars().all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == '_');
    if !code_valide(question) {
        return Err(tr!("{ecrit} : indiquez le code d'une question (minuscules, chiffres, _), ou {article}.", ecrit = ecrit));
    }
    let mut noeud = Vec::new();
    for s in segments {
        let Some((code, rang)) = emplacement(s) else {
            return Err(tr!("{ecrit} : un sous-produit s'écrit avec son rang, de 1 à {maximum}, ex. {vantaux[2].ouverture}.", ecrit = ecrit, maximum = super::etat::INSTANCES_MAX));
        };
        noeud.push((code.to_string(), rang));
    }
    let format = match format {
        None => Format::Libre,
        Some(f) => match f.split_once('/') {
            Some((oui, non)) => {
                let (oui, non) = (oui.trim(), non.trim());
                if oui.is_empty() || non.is_empty() || oui.eq_ignore_ascii_case(non) {
                    return Err(tr!("{ecrit} : deux textes différents pour oui et non, ex. {pose:P/-}.", ecrit = ecrit));
                }
                Format::OuiNon(oui.to_string(), non.to_string())
            }
            None => match f.parse::<usize>() {
                Ok(n) if (1..=12).contains(&n) => Format::Chiffres(n),
                _ => return Err(tr!("{ecrit} : après « : », un nombre de chiffres (1 à 12, ex. {largeur:4}) ou deux textes oui/non (ex. {pose:P/-}).", ecrit = ecrit)),
            },
        },
    };
    Ok(Morceau::Champ { noeud, question: question.to_string(), format, ecrit })
}

/// Une question telle que le contrôle du gabarit la voit.
pub struct QuestionCode {
    pub libelle: String,
    pub type_question: TypeQuestion,
    /// (code, libellé, code externe).
    pub reponses: Vec<(String, String, Option<String>)>,
}

/// Contrôle d'un gabarit : chaque champ est une question du modèle (ou d'un sous-produit) qui
/// s'écrit dans un code (choix unique, nombre, oui/non) ; chaque réponse d'un choix a son code
/// externe ; deux champs collés exigent un premier champ de longueur fixe. `chercher` trouve une
/// question depuis les codes des emplacements et son code.
pub fn verifier(gabarit: &str, chercher: &mut dyn FnMut(&[(String, usize)], &str) -> Resultat<Option<QuestionCode>>) -> Resultat<()> {
    let erreur = |m: String| Err(AppError::validation(CHAMP, m));
    if gabarit.chars().count() > LONGUEUR_MAX {
        return erreur(tr!("{longueur_max} caractères au plus.", longueur_max = LONGUEUR_MAX));
    }
    let morceaux = analyser(gabarit).map_err(|m| AppError::validation(CHAMP, m))?;
    // Champ de longueur variable juste avant : le suivant doit en être séparé.
    let mut variable_avant: Option<String> = None;
    for m in &morceaux {
        let (ecrit, fixe) = match m {
            Morceau::Texte(_) => {
                variable_avant = None;
                continue;
            }
            Morceau::Article => ("{article}".to_string(), false),
            Morceau::Champ { noeud, question, format, ecrit } => {
                let Some(q) = chercher(noeud, question)? else {
                    return erreur(if noeud.is_empty() {
                        tr!("{ecrit} : « {question} » n'est pas une question de ce modèle.", ecrit = ecrit, question = question)
                    } else {
                        tr!(
                            "{ecrit} : « {question} » n'est pas une question du sous-produit « {sous_produit} ».",
                            ecrit = ecrit,
                            question = question,
                            sous_produit = Morceau::chemin(noeud)
                        )
                    });
                };
                let fixe = match (q.type_question, format) {
                    (TypeQuestion::ChoixUnique, Format::Libre) => {
                        let sans: Vec<&str> = q.reponses.iter().filter(|r| r.2.is_none()).map(|r| r.1.as_str()).collect();
                        if !sans.is_empty() {
                            return erreur(tr!("{ecrit} : donnez un code externe aux réponses de « {question} » : {reponses}.", ecrit = ecrit, question = q.libelle, reponses = sans.join(", ")));
                        }
                        q.reponses.iter().filter_map(|r| r.2.as_ref()).map(|c| c.chars().count()).collect::<HashSet<_>>().len() <= 1
                    }
                    (TypeQuestion::Nombre, Format::Libre) => false,
                    (TypeQuestion::Nombre, Format::Chiffres(_)) => true,
                    (TypeQuestion::Booleen, Format::Libre) => true,
                    (TypeQuestion::Booleen, Format::OuiNon(oui, non)) => oui.chars().count() == non.chars().count(),
                    (TypeQuestion::ChoixUnique, _) => return erreur(tr!("{ecrit} : « {question} » s'écrit sans format (le code externe de la réponse).", ecrit = ecrit, question = q.libelle)),
                    (TypeQuestion::Nombre, _) => {
                        return erreur(tr!("{ecrit} : un nombre s'écrit tel quel ou sur n chiffres, ex. {exemple}.", ecrit = ecrit, exemple = format!("{{{question}:4}}")))
                    }
                    (TypeQuestion::Booleen, _) => {
                        return erreur(tr!("{ecrit} : un oui/non s'écrit O ou N, ou avec deux textes, ex. {exemple}.", ecrit = ecrit, exemple = format!("{{{question}:P/-}}")))
                    }
                    _ => return erreur(tr!("{ecrit} : « {question} » ne s'écrit pas dans un code (seulement les choix uniques, les nombres et les oui/non).", ecrit = ecrit, question = q.libelle)),
                };
                (ecrit.clone(), fixe)
            }
        };
        if let Some(avant) = &variable_avant {
            return erreur(tr!(
                "{avant}{ecrit} : deux champs collés ne se relisent pas toujours ; séparez-les par un texte fixe ({avant}-{ecrit}) ou donnez une longueur fixe au premier ({largeur:4}, codes externes de même longueur).",
                avant = avant,
                ecrit = ecrit
            ));
        }
        variable_avant = (!fixe).then_some(ecrit);
    }
    Ok(())
}

/// Question placée dans un modèle (ou un de ses sous-produits), lue en base (le brouillon) ;
/// un rang au-delà du nombre maximum de l'emplacement est refusé.
fn question_en_base(conn: &Connection, modele_id: i64, emplacements: &[(String, usize)], code: &str) -> Resultat<Option<QuestionCode>> {
    let mut modele = modele_id;
    for (e, rang) in emplacements {
        let lu: Option<(i64, Option<i64>)> = conn
            .query_row("SELECT modele_enfant_id, nombre_max FROM modeles_sous_produits WHERE modele_id = ?1 AND code = ?2", rusqlite::params![modele, e], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        match lu {
            Some((enfant, maximum)) => {
                let maximum = maximum.unwrap_or(super::etat::INSTANCES_MAX as i64).min(super::etat::INSTANCES_MAX as i64);
                if *rang as i64 >= maximum {
                    return Err(AppError::validation(CHAMP, tr!("{emplacement}[{rang}] : « {emplacement} » a au plus {maximum} sous-produit(s).", emplacement = e, rang = rang + 1, maximum = maximum)));
                }
                modele = enfant;
            }
            None => return Ok(None),
        }
    }
    let lue: Option<(i64, String, String)> = conn
        .query_row(
            "SELECT q.id, q.libelle, q.type FROM modeles_etapes_questions m JOIN questions q ON q.id = m.question_id
              WHERE m.modele_id = ?1 AND q.code = ?2",
            rusqlite::params![modele, code],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((id, libelle, genre)) = lue else { return Ok(None) };
    let reponses = conn
        .prepare("SELECT code, libelle, code_externe FROM questions_reponses WHERE question_id = ?1 ORDER BY ordre, id")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Some(QuestionCode { libelle, type_question: TypeQuestion::parse(&genre).unwrap_or(TypeQuestion::Texte), reponses }))
}

/// Contrôle du gabarit enregistré d'un modèle, sur ce qui est en base.
pub fn verifier_en_base(conn: &Connection, modele_id: i64) -> Resultat<()> {
    let gabarit: Option<String> = conn.query_row("SELECT gabarit_code FROM modeles_configuration WHERE id = ?1", [modele_id], |r| r.get(0))?;
    match gabarit {
        None => Ok(()),
        Some(g) => verifier(&g, &mut |emplacements, question| question_en_base(conn, modele_id, emplacements, question)),
    }
}

/// Modèles dont le gabarit cite cette question (par son code, à toute profondeur).
pub fn modeles_qui_citent(conn: &Connection, question: &str) -> Resultat<Vec<(i64, String)>> {
    let lus: Vec<(i64, String, String)> = conn
        .prepare("SELECT id, nom, gabarit_code FROM modeles_configuration WHERE gabarit_code IS NOT NULL ORDER BY nom")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(lus
        .into_iter()
        .filter(|(_, _, g)| analyser(g).is_ok_and(|m| m.iter().any(|x| matches!(x, Morceau::Champ { question: q, .. } if q == question))))
        .map(|(id, nom, _)| (id, nom))
        .collect())
}

// ---------------------------------------------------------------------------
// Écrire le code d'une configuration évaluée.
// ---------------------------------------------------------------------------

/// Le code d'une configuration évaluée ; `Err` : pourquoi il ne s'écrit pas. Une question sans
/// réponse (cachée, sous-produit absent) n'écrit rien.
pub fn rendre(gabarit: &str, racine: &Noeud<'_>, article: &str) -> Result<String, String> {
    let mut code = String::new();
    // Ce que chaque champ écrit, pour le relire ensuite : (chemin, libellé, valeur attendue).
    let mut attendus: Vec<(String, String, Option<Json>)> = Vec::new();
    for m in analyser(gabarit)? {
        match m {
            Morceau::Texte(t) => code.push_str(&t),
            Morceau::Article => code.push_str(article),
            Morceau::Champ { noeud, question, format, ecrit } => {
                let chemin_noeud = Morceau::chemin(&noeud);
                let chemin = if chemin_noeud.is_empty() { question.clone() } else { format!("{chemin_noeud}.{question}") };
                let Some(n) = noeud_au(racine, &chemin_noeud) else {
                    attendus.push((chemin, question.clone(), None));
                    continue;
                };
                let Some(q) = n.modele.question(&question) else {
                    return Err(tr!("{ecrit} : « {question} » n'est pas une question de ce modèle.", ecrit = ecrit, question = question));
                };
                let mut valeur = if n.visibles.contains(question.as_str()) { n.valeurs.get(question.as_str()) } else { None };
                // Un oui/non posé sans réponse s'affiche « Non » : il s'écrit non (audit : vide,
                // il rendait le code ambigu).
                if q.type_question == TypeQuestion::Booleen && valeur.is_none_or(|v| *v == Valeur::Null) && n.visibles.contains(question.as_str()) {
                    valeur = Some(&Valeur::Booleen(false));
                }
                code.push_str(&ecrire(q, &format, valeur, &ecrit)?);
                let attendu = match valeur {
                    Some(Valeur::Texte(c)) => q.reponse(c).map(|r| Json::String(r.code.clone())),
                    Some(Valeur::Nombre(x)) => Some(Json::String(x.normalize().to_string())),
                    Some(Valeur::Booleen(b)) => Some(Json::Bool(*b)),
                    _ => None,
                };
                attendus.push((chemin, q.libelle.clone(), attendu));
            }
        }
    }
    // Le code doit se relire à l'identique : un champ vide peut faire lire le suivant à sa place
    // (audit : « O » écrit pour la motorisation se relisait pose = oui).
    if code.trim().is_empty() {
        return Ok(code);
    }
    let code = code.trim().to_string();
    let lecture = lire(gabarit, racine.modele, &[article.to_string()], &code)
        .map_err(|m| tr!("Ce code ne se relirait pas ({motif}) : rendez obligatoires les questions du code, ou séparez ses champs par un texte fixe.", motif = m))?;
    for (chemin, libelle, attendu) in attendus {
        let lu = reponse_lue(&lecture.saisie, &chemin).map(|v| match v {
            Json::Number(n) => Json::String(rust_decimal::Decimal::from_str_exact(&n.to_string()).map(|d| d.normalize().to_string()).unwrap_or_else(|_| n.to_string())),
            Json::String(t) if attendu.as_ref().is_some_and(|a| matches!(a, Json::String(_))) => Json::String(t),
            autre => autre,
        });
        let pareil = match (&attendu, &lu) {
            (Some(Json::String(a)), Some(Json::String(b))) => a.eq_ignore_ascii_case(b),
            (a, b) => a == b,
        };
        if !pareil {
            return Err(tr!(
                "Ce code se relirait autrement (« {question} ») : rendez obligatoires les questions du code, ou séparez ses champs par un texte fixe.",
                question = libelle
            ));
        }
    }
    Ok(code)
}

/// La réponse d'une saisie à un chemin (« vantaux[2].ouverture »).
fn reponse_lue(s: &SaisieConfiguration, chemin: &str) -> Option<Json> {
    let (noeud, code) = chemin.rsplit_once('.').unwrap_or(("", chemin));
    let mut n = s;
    for segment in noeud.split('.').filter(|x| !x.is_empty()) {
        let (c, rang) = super::etat::emplacement(segment)?;
        n = n.sous_produits.get(c)?.get(rang)?;
    }
    n.reponses.get(code).cloned()
}

fn oui_non(format: &Format) -> (&str, &str) {
    match format {
        Format::OuiNon(oui, non) => (oui, non),
        _ => ("O", "N"),
    }
}

fn ecrire(q: &Question, format: &Format, valeur: Option<&Valeur>, ecrit: &str) -> Result<String, String> {
    match (valeur, q.type_question) {
        (None | Some(Valeur::Null), _) => Ok(String::new()),
        (Some(Valeur::Texte(c)), TypeQuestion::ChoixUnique) => {
            let r = q.reponse(c).ok_or_else(|| tr!("« {question} » : la réponse « {reponse} » n'existe plus.", question = q.libelle, reponse = c))?;
            r.code_externe.clone().ok_or_else(|| tr!("« {question} » : la réponse « {reponse} » n'a pas de code externe.", question = q.libelle, reponse = r.libelle))
        }
        (Some(Valeur::Nombre(x)), TypeQuestion::Nombre) => {
            if !x.fract().is_zero() || x.is_sign_negative() {
                return Err(tr!("« {question} » : {nombre} ne s'écrit pas dans le code (un nombre entier attendu).", question = q.libelle, nombre = crate::commun::format::nombre(crate::i18n::langue_interface(), *x)));
            }
            let t = x.trunc().normalize().to_string();
            match format {
                Format::Chiffres(n) if t.len() > *n => Err(tr!("« {question} » : {nombre} ne tient pas sur {chiffres} chiffres.", question = q.libelle, nombre = t, chiffres = n)),
                Format::Chiffres(n) => Ok(format!("{t:0>n$}")),
                _ => Ok(t),
            }
        }
        (Some(Valeur::Booleen(b)), TypeQuestion::Booleen) => {
            let (oui, non) = oui_non(format);
            Ok(if *b { oui } else { non }.to_string())
        }
        _ => Err(tr!("{ecrit} : « {question} » ne s'écrit pas dans un code.", ecrit = ecrit, question = q.libelle)),
    }
}

// ---------------------------------------------------------------------------
// Relire un code.
// ---------------------------------------------------------------------------

/// Ce qu'un champ relu donne : une réponse au chemin, ou l'article.
#[derive(Debug, Clone)]
enum Lu {
    Reponse(String, Json),
    Article(String),
}

/// Un morceau du gabarit prêt à relire : ses écritures possibles, dans l'ordre d'essai.
struct Attente {
    /// (texte, ce qu'il donne) ; les plus longs d'abord.
    choix: Vec<(String, Option<Lu>)>,
    /// Un nombre : chemin, et nombre de chiffres imposé.
    nombre: Option<(String, Option<usize>)>,
    /// Le champ peut ne rien écrire (question cachée, sous-produit absent, facultative).
    vide: bool,
    /// Ce qui est attendu, pour les messages (une phrase entière par cas : voir `message`).
    quoi: Quoi,
    /// Codes possibles, pour « « X9 » n'est pas un code de « Essence » : CH, PI, ME ».
    codes: Option<(String, Vec<String>)>,
}

/// Ce qu'un morceau du gabarit attend, pour les messages de `message`.
enum Quoi {
    /// Un texte fixe du gabarit.
    Texte(String),
    /// Un code d'article : les codes possibles (liste courte).
    Article(String),
    /// Un code de réponse : libellé de la question, codes possibles (liste courte).
    Codes(String, String),
    /// Un nombre sur n chiffres : libellé de la question, n.
    Chiffres(String, usize),
    /// Un nombre : libellé de la question.
    Nombre(String),
    /// Un oui/non : libellé de la question, textes du oui et du non.
    OuiNon(String, String, String),
}

fn liste_courte(codes: &[String]) -> String {
    if codes.len() > 12 {
        format!("{}…", codes[..12].join(", "))
    } else {
        codes.join(", ")
    }
}

fn attentes(morceaux: &[Morceau], modele: &ModeleCharge, articles: &[String]) -> Result<Vec<Attente>, String> {
    morceaux
        .iter()
        .map(|m| match m {
            Morceau::Texte(t) => Ok(Attente { choix: vec![(t.clone(), None)], nombre: None, vide: false, quoi: Quoi::Texte(t.clone()), codes: None }),
            Morceau::Article => {
                let mut choix: Vec<(String, Option<Lu>)> = articles.iter().map(|a| (a.clone(), Some(Lu::Article(a.clone())))).collect();
                choix.sort_by_key(|(t, _)| std::cmp::Reverse(t.chars().count()));
                Ok(Attente { choix, nombre: None, vide: false, quoi: Quoi::Article(liste_courte(articles)), codes: None })
            }
            Morceau::Champ { noeud, question, format, ecrit } => {
                let mut m = modele;
                for (code, _) in noeud {
                    m = &m.sous_produits.iter().find(|s| &s.code == code).ok_or_else(|| tr!("{ecrit} : « {sous_produit} » n'est pas un sous-produit de ce modèle.", ecrit = ecrit, sous_produit = code))?.modele;
                }
                let q = m.question(question).ok_or_else(|| tr!("{ecrit} : « {question} » n'est pas une question de ce modèle.", ecrit = ecrit, question = question))?;
                let chemin = if noeud.is_empty() { question.clone() } else { format!("{}.{question}", Morceau::chemin(noeud)) };
                // Peut ne rien écrire : facultative, conditionnelle, ou montrée par une règle
                // « visibilité » (audit : le code d'une question ainsi cachée ne se relisait pas).
                let cachee_par_regle = m.regles.iter().any(|r| {
                    r.action == super::modele::ActionConfiguration::Visibilite && r.cible.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(question))
                });
                let vide = !noeud.is_empty() || !q.obligatoire || q.visible_si.is_some() || q.obligatoire_si.is_some() || cachee_par_regle;
                let libelle = &q.libelle;
                match (q.type_question, format) {
                    (TypeQuestion::ChoixUnique, _) => {
                        let mut choix: Vec<(String, Option<Lu>)> = q
                            .reponses
                            .iter()
                            .filter_map(|r| r.code_externe.clone().map(|c| (c, Some(Lu::Reponse(chemin.clone(), Json::String(r.code.clone()))))))
                            .collect();
                        let codes: Vec<String> = choix.iter().map(|(c, _)| c.clone()).collect();
                        choix.sort_by_key(|(t, _)| std::cmp::Reverse(t.chars().count()));
                        Ok(Attente { choix, nombre: None, vide, quoi: Quoi::Codes(libelle.clone(), liste_courte(&codes)), codes: Some((libelle.clone(), codes)) })
                    }
                    (TypeQuestion::Nombre, f) => {
                        let n = match f {
                            Format::Chiffres(n) => Some(*n),
                            _ => None,
                        };
                        let quoi = match n {
                            Some(n) => Quoi::Chiffres(libelle.clone(), n),
                            None => Quoi::Nombre(libelle.clone()),
                        };
                        Ok(Attente { choix: Vec::new(), nombre: Some((chemin, n)), vide, quoi, codes: None })
                    }
                    (TypeQuestion::Booleen, f) => {
                        let (oui, non) = oui_non(f);
                        Ok(Attente {
                            choix: vec![(oui.to_string(), Some(Lu::Reponse(chemin.clone(), Json::Bool(true)))), (non.to_string(), Some(Lu::Reponse(chemin, Json::Bool(false))))],
                            nombre: None,
                            vide,
                            quoi: Quoi::OuiNon(libelle.clone(), oui.to_string(), non.to_string()),
                            codes: None,
                        })
                    }
                    _ => Err(tr!("{ecrit} : « {question} » ne s'écrit pas dans un code.", ecrit = ecrit, question = libelle)),
                }
            }
        })
        .collect()
}

/// `motif` au début de `entree[pos..]`, sans tenir compte de la casse : la position après.
fn commence(entree: &[char], pos: usize, motif: &str) -> Option<usize> {
    let mut p = pos;
    for m in motif.chars() {
        let c = *entree.get(p)?;
        if !c.to_lowercase().eq(m.to_lowercase()) {
            return None;
        }
        p += 1;
    }
    Some(p)
}

struct Lecteur<'a> {
    entree: &'a [char],
    attentes: &'a [Attente],
    essais: usize,
    /// Le point le plus loin où la lecture a échoué, et le morceau attendu là.
    plus_loin: Option<(usize, usize)>,
}

impl Lecteur<'_> {
    fn echec(&mut self, pos: usize, morceau: usize) {
        if self.plus_loin.is_none_or(|(p, _)| pos > p) {
            self.plus_loin = Some((pos, morceau));
        }
    }

    fn lire(&mut self, i: usize, pos: usize, lus: &mut Vec<Lu>) -> bool {
        self.essais += 1;
        if self.essais > ESSAIS_MAX {
            return false;
        }
        // Au bout du code, il ne reste que des champs qui peuvent être vides et des espaces :
        // lu (un code collé perd ses espaces de fin ; audit).
        if pos == self.entree.len()
            && self.attentes[i.min(self.attentes.len())..]
                .iter()
                .all(|a| a.vide || (a.nombre.is_none() && a.choix.len() == 1 && a.choix[0].1.is_none() && a.choix[0].0.trim().is_empty()))
        {
            return true;
        }
        let Some(a) = self.attentes.get(i) else {
            if pos == self.entree.len() {
                return true;
            }
            self.echec(pos, i);
            return false;
        };
        let mut suites: Vec<(usize, Option<Lu>)> = Vec::new();
        for (t, lu) in &a.choix {
            if let Some(p) = commence(self.entree, pos, t) {
                suites.push((p, lu.clone()));
            }
        }
        if let Some((chemin, chiffres)) = &a.nombre {
            let n = self.entree[pos..].iter().take_while(|c| c.is_ascii_digit()).count();
            let longueurs: Vec<usize> = match chiffres {
                Some(k) if n >= *k => vec![*k],
                Some(_) => Vec::new(),
                None => (1..=n.min(15)).rev().collect(),
            };
            for k in longueurs {
                let t: String = self.entree[pos..pos + k].iter().collect();
                if let Ok(x) = t.parse::<u64>() {
                    suites.push((pos + k, Some(Lu::Reponse(chemin.clone(), Json::from(x)))));
                }
            }
        }
        if suites.is_empty() {
            self.echec(pos, i);
        }
        if a.vide {
            suites.push((pos, None));
        }
        for (p, lu) in suites {
            let n = lus.len();
            if let Some(l) = lu {
                lus.push(l);
            }
            if self.lire(i + 1, p, lus) {
                return true;
            }
            lus.truncate(n);
        }
        false
    }
}

/// Pourquoi un code ne se lit pas, à l'endroit le plus loin atteint.
fn message(entree: &[char], attentes: &[Attente], pos: usize, morceau: usize) -> String {
    let lu: String = entree[..pos].iter().collect();
    let reste: String = entree[pos..].iter().collect();
    let apres = pos > 0;
    let Some(a) = attentes.get(morceau) else {
        return if apres {
            tr!("« {reste} » en trop à la fin du code après « {lu} ».", reste = reste, lu = lu)
        } else {
            tr!("« {reste} » en trop à la fin du code.", reste = reste)
        };
    };
    if reste.is_empty() {
        return match &a.quoi {
            Quoi::Texte(t) => tr!("« {texte} » manque à la fin du code.", texte = t),
            Quoi::Article(codes) => tr!("Un code d'article ({codes}) manque à la fin du code.", codes = codes),
            Quoi::Codes(question, codes) => tr!("Un code de « {question} » ({codes}) manque à la fin du code.", question = question, codes = codes),
            Quoi::Chiffres(question, n) => tr!("« {question} » ({chiffres} chiffres) manque à la fin du code.", question = question, chiffres = n),
            Quoi::Nombre(question) => tr!("« {question} » (un nombre) manque à la fin du code.", question = question),
            Quoi::OuiNon(question, oui, non) => tr!("« {question} » ({oui} ou {non}) manque à la fin du code.", question = question, oui = oui, non = non),
        };
    }
    let extrait = |n: usize| -> String {
        let t: String = reste.chars().take(n.max(1)).collect();
        if reste.chars().count() > n.max(1) && n > 12 { format!("{t}…") } else { t }
    };
    match &a.codes {
        Some((libelle, codes)) => {
            let long = codes.iter().map(|c| c.chars().count()).max().unwrap_or(1);
            let (lu_ici, codes) = (extrait(long), liste_courte(codes));
            if apres {
                tr!("« {extrait} » n'est pas un code de « {question} » après « {lu} » : {codes}.", extrait = lu_ici, question = libelle, lu = lu, codes = codes)
            } else {
                tr!("« {extrait} » n'est pas un code de « {question} » : {codes}.", extrait = lu_ici, question = libelle, codes = codes)
            }
        }
        None => attendu(&a.quoi, apres.then_some(lu.as_str()), &extrait(12)),
    }
}

/// « X attendu (après « lu »), pas « extrait ». » : une phrase entière par cas.
fn attendu(quoi: &Quoi, apres: Option<&str>, extrait: &str) -> String {
    match (quoi, apres) {
        (Quoi::Texte(t), None) => tr!("« {texte} » attendu, pas « {extrait} ».", texte = t, extrait = extrait),
        (Quoi::Texte(t), Some(lu)) => tr!("« {texte} » attendu après « {lu} », pas « {extrait} ».", texte = t, lu = lu, extrait = extrait),
        (Quoi::Article(codes), None) => tr!("Un code d'article ({codes}) attendu, pas « {extrait} ».", codes = codes, extrait = extrait),
        (Quoi::Article(codes), Some(lu)) => tr!("Un code d'article ({codes}) attendu après « {lu} », pas « {extrait} ».", codes = codes, lu = lu, extrait = extrait),
        (Quoi::Codes(question, codes), None) => tr!("Un code de « {question} » ({codes}) attendu, pas « {extrait} ».", question = question, codes = codes, extrait = extrait),
        (Quoi::Codes(question, codes), Some(lu)) => {
            tr!("Un code de « {question} » ({codes}) attendu après « {lu} », pas « {extrait} ».", question = question, codes = codes, lu = lu, extrait = extrait)
        }
        (Quoi::Chiffres(question, n), None) => tr!("« {question} » ({chiffres} chiffres) attendu, pas « {extrait} ».", question = question, chiffres = n, extrait = extrait),
        (Quoi::Chiffres(question, n), Some(lu)) => {
            tr!("« {question} » ({chiffres} chiffres) attendu après « {lu} », pas « {extrait} ».", question = question, chiffres = n, lu = lu, extrait = extrait)
        }
        (Quoi::Nombre(question), None) => tr!("« {question} » (un nombre) attendu, pas « {extrait} ».", question = question, extrait = extrait),
        (Quoi::Nombre(question), Some(lu)) => tr!("« {question} » (un nombre) attendu après « {lu} », pas « {extrait} ».", question = question, lu = lu, extrait = extrait),
        (Quoi::OuiNon(question, oui, non), None) => {
            tr!("« {question} » ({oui} ou {non}) attendu, pas « {extrait} ».", question = question, oui = oui, non = non, extrait = extrait)
        }
        (Quoi::OuiNon(question, oui, non), Some(lu)) => {
            tr!("« {question} » ({oui} ou {non}) attendu après « {lu} », pas « {extrait} ».", question = question, oui = oui, non = non, lu = lu, extrait = extrait)
        }
    }
}

/// Ce que la lecture d'un code donne : l'article lu par {article}, et les réponses.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lecture {
    pub article: Option<String>,
    pub saisie: SaisieConfiguration,
}

/// Relit `texte` avec le gabarit du modèle ; `articles` : les codes que {article} accepte.
pub fn lire(gabarit: &str, modele: &ModeleCharge, articles: &[String], texte: &str) -> Result<Lecture, String> {
    let morceaux = analyser(gabarit)?;
    let attentes = attentes(&morceaux, modele, articles)?;
    let entree: Vec<char> = texte.trim().chars().collect();
    if entree.is_empty() {
        return Err(tr!("Tapez un code."));
    }
    if entree.len() > LONGUEUR_MAX {
        return Err(tr!("Un code a {longueur_max} caractères au plus.", longueur_max = LONGUEUR_MAX));
    }
    let mut l = Lecteur { entree: &entree, attentes: &attentes, essais: 0, plus_loin: None };
    let mut lus = Vec::new();
    if !l.lire(0, 0, &mut lus) {
        if l.essais > ESSAIS_MAX {
            return Err(tr!("Ce code ne se relit pas : le gabarit est trop ambigu (séparez ses champs par des textes fixes)."));
        }
        let (pos, morceau) = l.plus_loin.unwrap_or((0, 0));
        return Err(message(&entree, &attentes, pos, morceau));
    }
    let mut lecture = Lecture::default();
    for lu in lus {
        match lu {
            Lu::Article(a) => lecture.article = Some(a),
            Lu::Reponse(chemin, v) => lecture.saisie = lecture.saisie.avec_reponse(&chemin, v),
        }
    }
    Ok(lecture)
}

/// Le modèle qu'une évaluation de cet article utiliserait à cette date : la version publiée en
/// vigueur (étape U2), sinon le brouillon ; le brouillon toujours pour l'essai du modèle.
fn modele_pour(conn: &Connection, article_id: i64, date: &str, brouillon: bool) -> Resultat<ModeleCharge> {
    let modele_id = modele::modele_de(conn, article_id)?;
    match publication::version_en_vigueur(conn, modele_id, article_id, date)?.filter(|_| !brouillon) {
        Some(v) => Ok(v.instantane.modele),
        None => modele::charger(conn, modele_id, Some(article_id), true),
    }
}

/// Un produit qui peut lire un code, avec le modèle qu'il utiliserait.
struct Candidat {
    id: i64,
    code: String,
    designation: String,
    modele: ModeleCharge,
}

/// Les produits candidats, chargés une fois (une liste collée en lit jusqu'à 200 : audit, chaque
/// code rechargeait tous les modèles).
fn candidats(conn: &Connection, article_id: Option<i64>, date: &str, brouillon: bool) -> Resultat<Vec<Candidat>> {
    let liste: Vec<(i64, String, String)> = match article_id {
        Some(id) => vec![conn.query_row("SELECT id, code, designation FROM articles WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?],
        None => conn
            .prepare(
                // Seulement les produits dont le modèle a (ou a publié) un gabarit : les autres
                // ne lisent aucun code (audit : chaque lecture chargeait tous les modèles).
                "SELECT a.id, a.code, a.designation FROM articles a JOIN modeles_configuration m ON m.id = a.modele_configuration_id
                  WHERE a.statut = 'actif' AND m.actif = 1 AND a.catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')
                    AND (coalesce(trim(m.gabarit_code), '') <> '' OR EXISTS (SELECT 1 FROM modeles_versions v WHERE v.modele_id = m.id))
                  ORDER BY a.code",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?,
    };
    let un_seul = article_id.is_some();
    let mut candidats = Vec::new();
    for (id, code, designation) in liste {
        // Un produit dont le modèle ne se charge pas ne bloque pas la lecture pour les autres
        // (quatrième audit ; le refuser bloquait toute liste collée : relecture du cinquième).
        match modele_pour(conn, id, date, brouillon) {
            Ok(modele) => candidats.push(Candidat { modele, id, code, designation }),
            Err(e) if un_seul => return Err(e),
            Err(_) => {}
        }
    }
    Ok(candidats)
}

/// Un code relu : l'article configurable et ses réponses.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeLu {
    pub article_id: i64,
    pub code: String,
    pub designation: String,
    pub saisie: SaisieConfiguration,
}

/// Lit un code de configuration : avec le gabarit de l'article donné, ou, sans article, avec
/// ceux de tous les produits configurables actifs (un seul doit le lire). `date` : celle du
/// document (la version publiée en vigueur), aujourd'hui par défaut.
pub fn lire_code(conn: &Connection, texte: &str, article_id: Option<i64>, date: Option<&str>, brouillon: bool) -> Resultat<CodeLu> {
    let aujourd_hui = crate::ventes::repo::aujourd_hui();
    let date = date.filter(|d| !d.is_empty()).unwrap_or(&aujourd_hui);
    lire_parmi(&candidats(conn, article_id, date, brouillon)?, texte, article_id.is_some())
}

fn lire_parmi(candidats: &[Candidat], texte: &str, article_donne: bool) -> Resultat<CodeLu> {
    let erreur = |m: String| AppError::validation("code", m);
    let mut lus: Vec<CodeLu> = Vec::new();
    let mut refus: Vec<String> = Vec::new();
    for c in candidats {
        let modele = &c.modele;
        let Some(gabarit) = modele.gabarit_code.as_deref().filter(|g| !g.trim().is_empty()) else {
            if article_donne {
                return Err(erreur(tr!("« {article} » n'a pas de code de configuration : écrivez son gabarit dans le modèle « {modele} ».", article = c.designation, modele = modele.nom)));
            }
            continue;
        };
        match lire(gabarit, modele, std::slice::from_ref(&c.code), texte) {
            Ok(l) => lus.push(CodeLu { article_id: c.id, code: c.code.clone(), designation: c.designation.clone(), saisie: l.saisie }),
            Err(m) => refus.push(m),
        }
    }
    match lus.len() {
        1 => Ok(lus.remove(0)),
        0 if refus.len() == 1 => Err(erreur(refus.remove(0))),
        0 => Err(erreur(tr!("Aucun article ni code de configuration ne correspond à « {code} ».", code = texte.trim()))),
        _ => Err(erreur(tr!(
            "« {code} » se lit pour plusieurs produits : {articles} ; choisissez d'abord l'article.",
            code = texte.trim(),
            articles = lus.iter().map(|l| l.code.as_str()).collect::<Vec<_>>().join(", ")
        ))),
    }
}

// ---------------------------------------------------------------------------
// Liste de codes collée dans un document de vente.
// ---------------------------------------------------------------------------

/// Au plus, par liste collée.
pub const CODES_MAX: usize = 200;

/// Une ligne de la liste collée : le code et sa quantité (millièmes ; 1 par défaut).
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeColle {
    pub texte: String,
    #[serde(default)]
    pub quantite: Option<i64>,
    /// La ligne telle que collée, quand une quantité en a été détachée (« 1200×1450 ») : elle est
    /// d'abord essayée comme code entier (audit : un code coupé en « 1200 × 1450 »).
    #[serde(default)]
    pub brut: Option<String>,
}

/// Ce que donne une ligne de la liste : la ligne préparée, ou pourquoi elle ne l'est pas.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneDeCode {
    pub texte: String,
    pub ligne: Option<crate::ventes::model::LignePreparee>,
    pub erreur: Option<String>,
}

fn message_de(e: AppError) -> String {
    match e {
        AppError::Validation { message, .. } | AppError::Doublon { message, .. } => message,
        autre => autre.to_string(),
    }
}

/// Prépare une ligne configurée par code lisible (comme « Appliquer à la ligne ») ; ceux qui ne
/// se lisent pas, ou dont la configuration n'est pas complète, disent pourquoi.
pub fn preparer_lignes(conn: &Connection, contexte: &crate::ventes::model::ContexteLignes, codes: &[CodeColle]) -> Resultat<Vec<LigneDeCode>> {
    if codes.len() > CODES_MAX {
        return Err(AppError::validation("codes", tr!("{maximum} codes au plus à la fois.", maximum = CODES_MAX)));
    }
    let aujourd_hui = crate::ventes::repo::aujourd_hui();
    let date = contexte.date.as_deref().filter(|d| !d.is_empty()).unwrap_or(&aujourd_hui);
    let candidats = candidats(conn, None, date, false)?;
    // Chaque code lu (la ligne entière d'abord, si une quantité en a été détachée).
    let lectures: Vec<(String, Result<(CodeLu, Option<i64>), String>)> = codes
        .iter()
        .map(|c| {
            let texte = c.texte.trim().to_string();
            if c.quantite.is_some_and(|q| q <= 0) {
                return (texte, Err(tr!("La quantité doit être positive.")));
            }
            if let Some(brut) = c.brut.as_deref().map(str::trim).filter(|b| !b.is_empty() && *b != texte) {
                if let Ok(lu) = lire_parmi(&candidats, brut, false) {
                    return (brut.to_string(), Ok((lu, None)));
                }
            }
            let lu = lire_parmi(&candidats, &texte, false).map(|lu| (lu, c.quantite)).map_err(message_de);
            (texte, lu)
        })
        .collect();
    let demandes: Vec<crate::ventes::model::DemandeLigne> = lectures
        .iter()
        .filter_map(|(_, l)| l.as_ref().ok())
        .map(|(lu, quantite)| crate::ventes::model::DemandeLigne { article_id: lu.article_id, quantite: *quantite, configuration: Some(lu.saisie.clone()) })
        .collect();
    let mut preparees = crate::ventes::prix::preparer_lignes_chacune(conn, contexte, &demandes)?.into_iter();
    let mut sortie = Vec::with_capacity(codes.len());
    for (texte, lecture) in lectures {
        let ligne = match lecture {
            Err(m) => Err(m),
            Ok(_) => preparees.next().unwrap_or_else(|| Err(AppError::base(tr!("Ligne non préparée.")))).map_err(message_de),
        };
        sortie.push(match ligne {
            Ok(mut l) => {
                // La configuration obtenue doit se réécrire avec le même code : une réponse
                // grisée, fixée par une règle ou retirée l'a changée (audit).
                let reecrit = l.ligne.configuration.as_ref().and_then(|c| c.get("code")).and_then(|c| c.as_str()).map(str::to_string);
                let pareil = reecrit.as_deref().is_some_and(|r| r.split_whitespace().collect::<String>().eq_ignore_ascii_case(&texte.split_whitespace().collect::<String>()));
                if !pareil {
                    let avertissement = match reecrit {
                        Some(obtenu) => tr!(
                            "« {texte} » : la configuration obtenue s'écrit « {obtenu} » (une réponse du code n'est pas possible, ou une règle l'a changée) : vérifiez la ligne.",
                            texte = texte,
                            obtenu = obtenu
                        ),
                        None => tr!(
                            "« {texte} » : la configuration obtenue s'écrit sans code (une réponse du code n'est pas possible, ou une règle l'a changée) : vérifiez la ligne.",
                            texte = texte
                        ),
                    };
                    l.avertissements.insert(0, avertissement);
                }
                LigneDeCode { texte, ligne: Some(l), erreur: None }
            }
            Err(m) => LigneDeCode { texte, ligne: None, erreur: Some(m) },
        });
    }
    Ok(sortie)
}
