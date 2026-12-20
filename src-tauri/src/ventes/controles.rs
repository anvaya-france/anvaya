//! Règles de validation des devis (étape C7b ; règles : docs/prix.md) : avant la finalisation,
//! chaque règle active examine le devis ou chacune de ses lignes et donne un message, bloquant
//! (`bloquer`) ou non (`avertir`).
//!
//! Une règle est examinée **ligne par ligne** quand sa condition ou son message lit autre chose
//! que `document.…` et `client.…` (une ligne, son article, les réponses d'un produit configuré) ;
//! sinon **une fois pour le devis**. Lignes examinées : celles qui ont un montant (article ou
//! libre), sauf les éco-contributions. Une condition qui ne s'évalue pas est fausse (jamais
//! d'erreur sur un devis) ; un message qui ne se rend pas laisse le nom de la règle.

use std::collections::HashMap;
use std::str::FromStr;

use rusqlite::{Connection, OptionalExtension};
use rust_decimal::Decimal;
use serde_json::Value as Json;

use super::model::{DocumentDetail, Ligne};
use super::rattachement::Rattachement;
use crate::catalogue::calcul::{marge, prix_net};
use crate::catalogue::evaluation::Catalogue;
use crate::catalogue::regles::{lister_validation, ActionValidation, RegleValidation};
use crate::catalogue::tarification::ContexteTarif;
use crate::commun::calcul::{RemiseGlobale, TypeLigne};
use crate::configurateur::texte;
use crate::error::Resultat;
use crate::expression::evaluation::{Contexte, Valeur};
use crate::expression::{unites, Expression};

/// Résultat des règles sur un devis : messages bloquants et avertissements, dans l'ordre des
/// règles (priorité), puis des lignes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ControlesDevis {
    pub blocages: Vec<String>,
    pub avertissements: Vec<String>,
}

impl ControlesDevis {
    fn ajouter(&mut self, action: ActionValidation, message: String) {
        match action {
            ActionValidation::Bloquer => self.blocages.push(message),
            ActionValidation::Avertir => self.avertissements.push(message),
        }
    }
}

/// Ce qu'une règle de validation lit : la vente (article, client, quantité, réponses d'un
/// produit configuré) et les chiffres `ligne.…` / `document.…`.
struct ContexteValidation {
    base: ContexteTarif,
    chiffres: HashMap<String, Valeur>,
}

impl Contexte for ContexteValidation {
    fn valeur(&self, cle: &str) -> Valeur {
        match self.chiffres.get(cle) {
            Some(v) => v.clone(),
            None if cle.starts_with("ligne.") || cle.starts_with("document.") => Valeur::Null,
            None => self.base.valeur(cle),
        }
    }
    fn libelle(&self, question: &str) -> Option<String> {
        self.base.libelle(question)
    }
}

fn nombre(d: Decimal) -> Valeur {
    Valeur::Nombre(d.normalize())
}

fn euros(centimes: i64) -> Valeur {
    nombre(Decimal::new(centimes, 2))
}

fn taux(centiemes: Option<i64>) -> Valeur {
    centiemes.map_or(Valeur::Null, |t| nombre(unites::pourcentage(t)))
}

/// Une règle examinée ligne par ligne : elle lit autre chose que le devis et le client.
fn par_ligne(r: &RegleValidation) -> bool {
    let mut references = Vec::new();
    if let Some(c) = &r.condition {
        if let Ok(e) = Expression::analyser(c) {
            references.extend(e.references());
        }
    }
    for p in texte::parties(&r.message).unwrap_or_default() {
        if let Ok(e) = Expression::analyser(&p) {
            references.extend(e.references());
        }
    }
    references.iter().any(|k| !k.starts_with("document.") && !k.starts_with("client."))
}

fn condition_vraie(r: &RegleValidation, ctx: &dyn Contexte) -> bool {
    match &r.condition {
        None => true,
        Some(c) => Expression::analyser(c).and_then(|e| e.condition(ctx)).unwrap_or(false),
    }
}

fn message(r: &RegleValidation, ctx: &dyn Contexte) -> String {
    texte::rendre(&r.message, ctx, crate::i18n::langue_interface()).unwrap_or_else(|_| r.nom.clone())
}

/// Valeur d'une réponse gardée par la copie de configuration.
fn valeur_json(v: &Json) -> Valeur {
    match v {
        Json::Number(n) => Decimal::from_str(&n.to_string()).map(Valeur::Nombre).unwrap_or(Valeur::Null),
        Json::String(s) => Valeur::Texte(s.clone()),
        Json::Bool(b) => Valeur::Booleen(*b),
        Json::Array(a) => Valeur::Liste(a.iter().filter_map(|x| x.as_str().map(String::from)).collect()),
        _ => Valeur::Null,
    }
}

/// Réponses (valeurs et libellés) d'un produit configuré, depuis la copie de sa ligne.
fn reponses_de(copie: Option<&Json>) -> (HashMap<String, Valeur>, HashMap<String, String>) {
    let mut valeurs = HashMap::new();
    let mut libelles = HashMap::new();
    for r in copie.and_then(|c| c["reponses"].as_array()).into_iter().flatten() {
        let Some(code) = r["question"].as_str() else { continue };
        valeurs.insert(code.to_string(), valeur_json(&r["valeur"]));
        if let Some(t) = r["texte"].as_str() {
            libelles.insert(code.to_string(), t.to_string());
        }
    }
    (valeurs, libelles)
}

/// Chiffres de la ligne : prix unitaire HT (€), remise (%), total HT (€), taux de marque et de
/// marge (%, vides sans coût ou à prix nul).
fn chiffres_ligne(l: &Ligne) -> HashMap<String, Valeur> {
    let net = prix_net(l.prix_unitaire, l.remise);
    let m = l.cout_unitaire.map(|c| marge(c, net));
    HashMap::from([
        ("ligne.prix_unitaire".to_string(), nombre(unites::prix(l.prix_unitaire))),
        ("ligne.remise".to_string(), nombre(unites::pourcentage(l.remise))),
        ("ligne.total_ht".to_string(), l.total_ht.map_or(Valeur::Null, euros)),
        ("ligne.taux_marque".to_string(), taux(m.and_then(|m| m.taux_marque))),
        ("ligne.taux_marge".to_string(), taux(m.and_then(|m| m.taux_marge))),
    ])
}

/// Chiffres du devis : total HT (€), remise globale (%, équivalent d'un montant), taux de
/// marque et de marge (%, sur les lignes qui ont un coût, comme la marge des totaux).
fn chiffres_document(d: &DocumentDetail) -> HashMap<String, Valeur> {
    let t = &d.totaux;
    let remise = match d.remise_globale {
        RemiseGlobale::Aucune => Decimal::ZERO,
        RemiseGlobale::Pourcentage(p) => unites::pourcentage(p),
        RemiseGlobale::Montant(m) if t.total_brut_ht > 0 => (Decimal::from(m) * Decimal::ONE_HUNDRED / Decimal::from(t.total_brut_ht)).round_dp(2),
        RemiseGlobale::Montant(_) => Decimal::ZERO,
    };
    let m = (t.total_cout > 0).then(|| marge(t.total_cout, t.total_ht));
    HashMap::from([
        ("document.total_ht".to_string(), euros(t.total_ht)),
        ("document.remise".to_string(), nombre(remise)),
        ("document.taux_marque".to_string(), taux(m.and_then(|m| m.taux_marque))),
        ("document.taux_marge".to_string(), taux(m.and_then(|m| m.taux_marge))),
    ])
}

/// Applique les règles de validation actives à un devis.
pub fn controler(conn: &Connection, d: &DocumentDetail) -> Resultat<ControlesDevis> {
    let regles = lister_validation(conn, true)?;
    let mut resultat = ControlesDevis::default();
    if regles.is_empty() {
        return Ok(resultat);
    }
    let client_code: Option<String> = conn.query_row("SELECT code FROM clients WHERE id = ?1", [d.client_id], |r| r.get(0)).optional()?;
    let tarif_id = match d.tarif_id {
        Some(t) => Some(t),
        None => conn.query_row("SELECT tarif_id FROM clients WHERE id = ?1", [d.client_id], |r| r.get(0)).optional()?.flatten(),
    };
    let tarif: Option<String> = match tarif_id {
        Some(t) => conn.query_row("SELECT nom FROM tarifs WHERE id = ?1", [t], |r| r.get(0)).optional()?,
        None => None,
    };
    let document = chiffres_document(d);
    let base = ContexteTarif { date: d.date.clone(), client_code: client_code.clone(), tarif: tarif.clone(), ..Default::default() };

    // Lignes examinées, avec leur contexte (article du catalogue à la date du devis).
    let examinees: Vec<(usize, &Ligne)> = d
        .lignes
        .iter()
        .enumerate()
        // Les unités offertes sont celles de leur ligne : examinées avec elle, pas deux fois.
        .filter(|(_, l)| l.type_ligne.a_un_montant() && !matches!(l.rattachement, Some(Rattachement::EcoContribution | Rattachement::QuantiteOfferte)))
        .collect();
    let mut catalogue = None;
    if regles.iter().any(par_ligne) && examinees.iter().any(|(_, l)| l.type_ligne == TypeLigne::Article) {
        let mut c = Catalogue::charger_au(conn, &d.date)?;
        let ids: Vec<i64> = examinees.iter().filter_map(|(_, l)| l.article_id).collect();
        c.ajouter_fournisseurs(conn, &ids)?;
        catalogue = Some(c);
    }
    let contextes: Vec<(usize, ContexteValidation)> = examinees
        .iter()
        .map(|(i, l)| {
            let mut ctx = match (l.article_id, &catalogue) {
                (Some(a), Some(c)) if l.type_ligne == TypeLigne::Article => c.contexte(a, l.quantite),
                _ => ContexteTarif { quantite: l.quantite, ..Default::default() },
            };
            ctx.date = d.date.clone();
            ctx.client_code = client_code.clone();
            ctx.tarif = tarif.clone();
            let (reponses, libelles) = reponses_de(l.configuration.as_ref());
            ctx.reponses = reponses;
            ctx.libelles = libelles;
            let mut chiffres = chiffres_ligne(l);
            chiffres.extend(document.clone());
            (*i, ContexteValidation { base: ctx, chiffres })
        })
        .collect();

    for r in &regles {
        if par_ligne(r) {
            for (i, ctx) in &contextes {
                if condition_vraie(r, ctx) {
                    resultat.ajouter(r.action, format!("Ligne {} : {}", i + 1, message(r, ctx)));
                }
            }
        } else {
            let ctx = ContexteValidation { base: base.clone(), chiffres: document.clone() };
            if condition_vraie(r, &ctx) {
                resultat.ajouter(r.action, message(r, &ctx));
            }
        }
    }
    Ok(resultat)
}
