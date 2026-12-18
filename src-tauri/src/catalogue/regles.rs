//! Règles de prix (étape C3b ; règles : docs/prix.md) : une condition et une action, dans
//! l'ordre de priorité décroissante puis d'id, pour une vente (quantité, client, article).
//!
//! Décision de l'utilisateur :
//! - `fixer_prix` fixe le prix de base de l'article pour la vente (la première règle qui
//!   s'applique) : les barèmes en %, les remises de liste de prix et la remise client
//!   s'appliquent ensuite à ce prix ;
//! - les règles de remise (`remise_pourcent`, `remise_montant`) donnent un candidat de plus,
//!   en concurrence avec promotions, prix par quantité et remise client (le moins cher
//!   l'emporte) ; plusieurs règles de remise se combinent entre elles (% multipliés, puis
//!   montants retirés, jamais sous 0).
//!
//! Expressions en unités courantes : prix et montants en euros, 10 pour 10 %. Une règle dont
//! l'expression ne donne pas de valeur est ignorée (jamais d'erreur sur un devis).

use rusqlite::{Connection, OptionalExtension, Transaction};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::catalogue_propre;
use crate::commun::audit::{self, ActionAudit};
use crate::commun::saisie::{texte, texte_sql};
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::expression::evaluation::{Contexte, ContexteSimple};
use crate::expression::{unites, verifier, Dictionnaire, Expression, Usage};

pub const ENTITE: &str = "regle_prix";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionPrix {
    FixerPrix,
    RemisePourcent,
    RemiseMontant,
    /// Unités offertes (étape C4b) : une ligne « dont N offert(s) » à 0 € sous la ligne payée.
    QuantiteOfferte,
}

impl ActionPrix {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FixerPrix => "fixer_prix",
            Self::RemisePourcent => "remise_pourcent",
            Self::RemiseMontant => "remise_montant",
            Self::QuantiteOfferte => "quantite_offerte",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "fixer_prix" => Self::FixerPrix,
            "remise_pourcent" => Self::RemisePourcent,
            "remise_montant" => Self::RemiseMontant,
            "quantite_offerte" => Self::QuantiteOfferte,
            _ => return None,
        })
    }
}
texte_sql!(ActionPrix);

fn vrai() -> bool {
    true
}

/// Règle de prix (Bibliothèque › Référentiel › Règles de prix et de devis).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegleDePrix {
    #[serde(default)]
    pub id: Option<i64>,
    pub nom: String,
    #[serde(default)]
    pub priorite: i64,
    #[serde(default = "vrai")]
    pub actif: bool,
    /// Vide : toujours vraie.
    pub condition: Option<String>,
    pub action: ActionPrix,
    /// Prix (€), pourcentage (10 = 10 %) ou montant (€), en unités courantes.
    pub expression: Option<String>,
    /// `fixer_prix` : prix pris dans ce barème de vente (sans expression).
    #[serde(default)]
    pub bareme_id: Option<i64>,
}

const COLONNES: &str = "id, nom, priorite, actif, condition, action, expression, bareme_id";

fn lire_regle(r: &rusqlite::Row<'_>) -> rusqlite::Result<RegleDePrix> {
    Ok(RegleDePrix {
        id: r.get(0)?,
        nom: r.get(1)?,
        priorite: r.get(2)?,
        actif: r.get(3)?,
        condition: r.get(4)?,
        action: r.get(5)?,
        expression: r.get(6)?,
        bareme_id: r.get(7)?,
    })
}

/// Règles de prix du catalogue propre, par priorité décroissante puis id.
pub fn lister(conn: &Connection, actives_seulement: bool) -> Resultat<Vec<RegleDePrix>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLONNES} FROM regles
          WHERE catalogue_id = ?1 AND evenement = 'calcul_prix' AND modele_configuration_id IS NULL
            AND (actif = 1 OR ?2 = 0)
          ORDER BY priorite DESC, id"
    ))?;
    let liste = stmt.query_map(rusqlite::params![catalogue_propre(conn)?, actives_seulement], lire_regle)?.collect::<rusqlite::Result<_>>()?;
    Ok(liste)
}

fn erreur_expression(champ: &str, e: crate::expression::ErreurExpression) -> AppError {
    AppError::validation(champ, e.message)
}

/// Enregistre une règle (création ou modification), tracée dans l'historique.
pub fn enregistrer(conn: &mut Connection, saisie: RegleDePrix) -> Resultat<i64> {
    let tx = conn.transaction()?;
    let id = enregistrer_dans(&tx, saisie)?;
    tx.commit()?;
    Ok(id)
}

pub(crate) fn enregistrer_dans(conn: &Transaction<'_>, saisie: RegleDePrix) -> Resultat<i64> {
    let Some(nom) = texte(Some(saisie.nom.clone())) else {
        return Err(AppError::validation("nom", tr!("Le nom de la règle est obligatoire.")));
    };
    let catalogue = catalogue_propre(conn)?;
    let pris: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM regles WHERE catalogue_id = ?1 AND nom = ?2 COLLATE NOCASE AND id IS NOT ?3)",
        rusqlite::params![catalogue, nom, saisie.id],
        |r| r.get(0),
    )?;
    if pris {
        return Err(AppError::Doublon { champ: "nom".into(), message: tr!("Une règle porte déjà ce nom.") });
    }
    let dico = Dictionnaire::du_catalogue(conn, catalogue, None)?;
    let condition = texte(saisie.condition.clone());
    if let Some(c) = &condition {
        let e = Expression::analyser(c).map_err(|e| erreur_expression("condition", e))?;
        verifier(&e, Usage::Condition, &dico).map_err(|e| erreur_expression("condition", e))?;
    }
    let expression = texte(saisie.expression.clone());
    match (&expression, saisie.action, saisie.bareme_id) {
        (None, ActionPrix::FixerPrix, Some(_)) => {}
        (None, ..) => return Err(AppError::validation("expression", tr!("Indiquez la valeur (prix, pourcentage, montant ou nombre d'unités)."))),
        (Some(t), action, _) => {
            let e = Expression::analyser(t).map_err(|e| erreur_expression("expression", e))?;
            verifier(&e, Usage::Nombre, &dico).map_err(|e| erreur_expression("expression", e))?;
            // Une valeur constante est contrôlée tout de suite.
            if e.references().is_empty() {
                if let Ok(v) = e.nombre(&ContexteSimple::default()) {
                    let hors_limites = match action {
                        ActionPrix::RemisePourcent => v < Decimal::ZERO || v > Decimal::ONE_HUNDRED,
                        _ => v < Decimal::ZERO,
                    };
                    if hors_limites {
                        return Err(AppError::validation(
                            "expression",
                            if action == ActionPrix::RemisePourcent { tr!("Un pourcentage va de 0 à 100.") } else { tr!("La valeur ne peut pas être négative.") },
                        ));
                    }
                }
            }
        }
    }
    let valeurs = rusqlite::params![catalogue, nom, saisie.priorite, saisie.actif, condition, saisie.action, expression, saisie.bareme_id];
    let id = match saisie.id {
        Some(id) => {
            let existe: bool = conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM regles WHERE id = ?1 AND evenement = 'calcul_prix')",
                [id],
                |r| r.get(0),
            )?;
            if !existe {
                return Err(AppError::validation("id", tr!("Règle introuvable.")));
            }
            conn.execute(
                "UPDATE regles SET catalogue_id = ?1, nom = ?2, priorite = ?3, actif = ?4, condition = ?5, action = ?6,
                        expression = ?7, bareme_id = ?8
                  WHERE id = ?9",
                rusqlite::params![catalogue, nom, saisie.priorite, saisie.actif, condition, saisie.action, expression, saisie.bareme_id, id],
            )?;
            audit::tracer(conn, ENTITE, id, ActionAudit::Modification, Some(&json!({ "nom": nom })))?;
            id
        }
        None => {
            conn.execute(
                "INSERT INTO regles (catalogue_id, nom, priorite, actif, condition, action, expression, bareme_id, evenement)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'calcul_prix')",
                valeurs,
            )?;
            let id = conn.last_insert_rowid();
            audit::tracer(conn, ENTITE, id, ActionAudit::Creation, Some(&json!({ "nom": nom })))?;
            id
        }
    };
    Ok(id)
}

pub fn supprimer(conn: &mut Connection, id: i64) -> Resultat<()> {
    let tx = conn.transaction()?;
    let nom: Option<String> = tx
        .query_row("SELECT nom FROM regles WHERE id = ?1 AND evenement = 'calcul_prix'", [id], |r| r.get(0))
        .optional()?;
    let Some(nom) = nom else { return Err(AppError::validation("id", tr!("Règle introuvable."))) };
    tx.execute("DELETE FROM regles WHERE id = ?1", [id])?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Suppression, Some(&json!({ "nom": nom })))?;
    tx.commit()?;
    Ok(())
}

// --- Règles de validation des devis (étape C7b) ----------------------------------------

pub const ENTITE_VALIDATION: &str = "regle_validation";

/// Action d'une règle de validation des devis : bloquer la finalisation, ou avertir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionValidation {
    Bloquer,
    Avertir,
}

impl ActionValidation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bloquer => "bloquer",
            Self::Avertir => "avertir",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "bloquer" => Self::Bloquer,
            "avertir" => Self::Avertir,
            _ => return None,
        })
    }
}
texte_sql!(ActionValidation);

/// Règle de validation des devis (Bibliothèque › Référentiel › Règles de prix et de devis) : une condition sur
/// le devis ou sur ses lignes (`ligne.…`, `document.…`, article, client, réponses d'un produit
/// configuré) et un message (avec des `{formules}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegleValidation {
    #[serde(default)]
    pub id: Option<i64>,
    pub nom: String,
    #[serde(default)]
    pub priorite: i64,
    #[serde(default = "vrai")]
    pub actif: bool,
    /// Vide : toujours vraie.
    pub condition: Option<String>,
    pub action: ActionValidation,
    pub message: String,
}

/// Dictionnaire des règles de validation : celui du catalogue, avec ligne.… et document.…
pub fn dictionnaire_validation(conn: &Connection, catalogue: i64) -> Resultat<Dictionnaire> {
    let mut dico = Dictionnaire::du_catalogue(conn, catalogue, None)?;
    dico.validation = true;
    Ok(dico)
}

/// Règles de validation des devis du catalogue propre, par priorité décroissante puis id.
pub fn lister_validation(conn: &Connection, actives_seulement: bool) -> Resultat<Vec<RegleValidation>> {
    let mut stmt = conn.prepare(
        "SELECT id, nom, priorite, actif, condition, action, message FROM regles
          WHERE catalogue_id = ?1 AND evenement = 'validation_devis' AND modele_configuration_id IS NULL
            AND (actif = 1 OR ?2 = 0)
          ORDER BY priorite DESC, id",
    )?;
    let liste = stmt
        .query_map(rusqlite::params![catalogue_propre(conn)?, actives_seulement], |r| {
            Ok(RegleValidation {
                id: r.get(0)?,
                nom: r.get(1)?,
                priorite: r.get(2)?,
                actif: r.get(3)?,
                condition: r.get(4)?,
                action: r.get(5)?,
                message: r.get::<_, Option<String>>(6)?.unwrap_or_default(),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(liste)
}

/// Enregistre une règle de validation (création ou modification), tracée dans l'historique.
pub fn enregistrer_validation(conn: &mut Connection, saisie: RegleValidation) -> Resultat<i64> {
    let tx = conn.transaction()?;
    let id = enregistrer_validation_dans(&tx, saisie)?;
    tx.commit()?;
    Ok(id)
}

pub(crate) fn enregistrer_validation_dans(conn: &Transaction<'_>, saisie: RegleValidation) -> Resultat<i64> {
    let Some(nom) = texte(Some(saisie.nom.clone())) else {
        return Err(AppError::validation("nom", tr!("Le nom de la règle est obligatoire.")));
    };
    let catalogue = catalogue_propre(conn)?;
    let pris: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM regles WHERE catalogue_id = ?1 AND nom = ?2 COLLATE NOCASE AND id IS NOT ?3)",
        rusqlite::params![catalogue, nom, saisie.id],
        |r| r.get(0),
    )?;
    if pris {
        return Err(AppError::Doublon { champ: "nom".into(), message: tr!("Une règle porte déjà ce nom.") });
    }
    let dico = dictionnaire_validation(conn, catalogue)?;
    let condition = texte(saisie.condition.clone());
    if let Some(c) = &condition {
        let e = Expression::analyser(c).map_err(|e| erreur_expression("condition", e))?;
        verifier(&e, Usage::Condition, &dico).map_err(|e| erreur_expression("condition", e))?;
    }
    let Some(message) = texte(Some(saisie.message.clone())) else {
        return Err(AppError::validation("message", tr!("Le message est obligatoire : il dit ce qui bloque ou ce qu'il faut vérifier.")));
    };
    let parties = crate::configurateur::texte::parties(&message).map_err(|m| AppError::validation("message", m))?;
    for p in parties {
        let e = Expression::analyser(&p).map_err(|e| AppError::validation("message", format!("{{{p}}} : {}", e.message)))?;
        verifier(&e, Usage::Valeur, &dico).map_err(|e| AppError::validation("message", format!("{{{p}}} : {}", e.message)))?;
    }
    let id = match saisie.id {
        Some(id) => {
            let existe: bool = conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM regles WHERE id = ?1 AND evenement = 'validation_devis')",
                [id],
                |r| r.get(0),
            )?;
            if !existe {
                return Err(AppError::validation("id", tr!("Règle introuvable.")));
            }
            conn.execute(
                "UPDATE regles SET nom = ?1, priorite = ?2, actif = ?3, condition = ?4, action = ?5, message = ?6 WHERE id = ?7",
                rusqlite::params![nom, saisie.priorite, saisie.actif, condition, saisie.action, message, id],
            )?;
            audit::tracer(conn, ENTITE_VALIDATION, id, ActionAudit::Modification, Some(&json!({ "nom": nom })))?;
            id
        }
        None => {
            conn.execute(
                "INSERT INTO regles (catalogue_id, nom, priorite, actif, condition, action, message, evenement)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'validation_devis')",
                rusqlite::params![catalogue, nom, saisie.priorite, saisie.actif, condition, saisie.action, message],
            )?;
            let id = conn.last_insert_rowid();
            audit::tracer(conn, ENTITE_VALIDATION, id, ActionAudit::Creation, Some(&json!({ "nom": nom })))?;
            id
        }
    };
    Ok(id)
}

pub fn supprimer_validation(conn: &mut Connection, id: i64) -> Resultat<()> {
    let tx = conn.transaction()?;
    let nom: Option<String> = tx
        .query_row("SELECT nom FROM regles WHERE id = ?1 AND evenement = 'validation_devis'", [id], |r| r.get(0))
        .optional()?;
    let Some(nom) = nom else { return Err(AppError::validation("id", tr!("Règle introuvable."))) };
    tx.execute("DELETE FROM regles WHERE id = ?1", [id])?;
    audit::tracer(&tx, ENTITE_VALIDATION, id, ActionAudit::Suppression, Some(&json!({ "nom": nom })))?;
    tx.commit()?;
    Ok(())
}

/// La condition d'une règle est-elle vraie ? Vide : oui ; mal écrite ou vide à l'évaluation : non.
fn condition_vraie(r: &RegleDePrix, ctx: &dyn Contexte) -> bool {
    match &r.condition {
        None => true,
        Some(c) => Expression::analyser(c).and_then(|e| e.condition(ctx)).unwrap_or(false),
    }
}

/// Valeur de l'expression d'une règle, en unités courantes ; `None` si elle n'en donne pas.
fn valeur(r: &RegleDePrix, ctx: &dyn Contexte) -> Option<Decimal> {
    Expression::analyser(r.expression.as_deref()?).ok()?.nombre(ctx).ok()
}

fn libelle(noms: &[String]) -> String {
    match noms {
        [un] => tr!("Règle « {nom} »", nom = un),
        plusieurs => {
            let noms = plusieurs.iter().map(|n| tr!("« {nom} »", nom = n)).collect::<Vec<_>>().join(", ");
            tr!("Règles {noms}", noms = noms)
        }
    }
}

/// Effet des règles sur une vente.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EffetRegles {
    /// Prix de base fixé (1/10 000 €) et libellé de la règle.
    pub prix_fixe: Option<(i64, String)>,
    /// Candidat des règles de remise : prix unitaire, remise (centièmes de %), libellé.
    pub remise: Option<(i64, i64, String)>,
    /// Unités offertes (millièmes) et nom de la règle : la première règle « quantité
    /// offerte » qui s'applique et donne plus de 0 (une ligne à 0 € sous la ligne payée).
    pub quantite_offerte: Option<(i64, String)>,
    /// Noms des règles appliquées, dans l'ordre.
    pub appliquees: Vec<String>,
}

/// Applique les règles (déjà triées) à une vente. `base` : prix de base de l'article (vide :
/// « sur demande ») ; `prix_bareme` : prix d'un barème de vente (fixer_prix sans expression).
pub fn appliquer(
    regles: &[RegleDePrix],
    base: Option<i64>,
    ctx: &dyn Contexte,
    prix_bareme: impl Fn(i64) -> Option<i64>,
) -> EffetRegles {
    let mut effet = EffetRegles::default();
    // 1. Le premier fixer_prix qui s'applique fixe le prix de base.
    for r in regles.iter().filter(|r| r.action == ActionPrix::FixerPrix && r.actif) {
        if !condition_vraie(r, ctx) {
            continue;
        }
        let prix = match (&r.expression, r.bareme_id) {
            (Some(_), _) => valeur(r, ctx).and_then(unites::vers_prix).filter(|p| *p >= 0),
            (None, Some(b)) => prix_bareme(b),
            _ => None,
        };
        if let Some(p) = prix {
            effet.prix_fixe = Some((p, libelle(std::slice::from_ref(&r.nom))));
            effet.appliquees.push(r.nom.clone());
            break;
        }
    }
    let base = effet.prix_fixe.as_ref().map(|(p, _)| *p).or(base);

    // 2. Règles de remise : % multipliés, puis montants retirés (jamais sous 0).
    let mut facteur = Decimal::ONE;
    let mut pourcentages = Vec::new();
    let mut montant = Decimal::ZERO;
    let mut noms = Vec::new();
    for r in regles.iter().filter(|r| r.action == ActionPrix::RemisePourcent && r.actif) {
        if let Some(p) = valeur(r, ctx).filter(|p| *p >= Decimal::ZERO && *p <= Decimal::ONE_HUNDRED).filter(|_| condition_vraie(r, ctx)) {
            facteur *= Decimal::ONE - p / Decimal::ONE_HUNDRED;
            pourcentages.push(p);
            noms.push(r.nom.clone());
        }
    }
    for r in regles.iter().filter(|r| r.action == ActionPrix::RemiseMontant && r.actif) {
        if let Some(m) = valeur(r, ctx).filter(|m| *m >= Decimal::ZERO).filter(|_| condition_vraie(r, ctx)) {
            // Additions bornées (audit : des montants géants arrêtaient l'application).
            montant = montant.checked_add(m).unwrap_or(Decimal::MAX);
            noms.push(r.nom.clone());
        }
    }
    if let (false, Some(base)) = (noms.is_empty(), base) {
        let remise = match (pourcentages.as_slice(), montant.is_zero()) {
            // Une seule règle en % : prix de base et remise de ligne, comme une promotion.
            ([p], true) => unites::vers_pourcentage(*p).filter(|r| unites::pourcentage(*r) == *p).map(|r| (base, r)),
            _ => None,
        };
        let candidat = remise.or_else(|| {
            let net = (unites::prix(base) * facteur - montant).max(Decimal::ZERO);
            unites::vers_prix(net).map(|p| (p, 0))
        });
        if let Some((prix, remise)) = candidat {
            effet.remise = Some((prix, remise, libelle(&noms)));
            effet.appliquees.extend(noms);
        }
    }

    // 3. Unités offertes : la première règle qui s'applique et en donne plus de 0 (arrondi au
    //    millième) ; elles ne changent pas le prix.
    for r in regles.iter().filter(|r| r.action == ActionPrix::QuantiteOfferte && r.actif) {
        if !condition_vraie(r, ctx) {
            continue;
        }
        if let Some(q) = valeur(r, ctx).and_then(unites::vers_quantite).filter(|q| *q > 0) {
            effet.quantite_offerte = Some((q, r.nom.clone()));
            effet.appliquees.push(r.nom.clone());
            break;
        }
    }
    effet
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::str::FromStr;

    use serde_json::Value;

    use super::*;
    use crate::expression::evaluation::Valeur;

    #[test]
    fn cas_partages() {
        let fichier: Value = serde_json::from_str(include_str!("../../../fixtures/tarification/cas.json")).unwrap();
        for c in fichier["regles"].as_array().unwrap() {
            let description = c["description"].as_str().unwrap();
            let regles: Vec<RegleDePrix> = c["regles"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, r)| RegleDePrix {
                    id: Some(i as i64 + 1),
                    nom: r["nom"].as_str().unwrap().into(),
                    priorite: r["priorite"].as_i64().unwrap(),
                    actif: r["actif"].as_bool().unwrap(),
                    condition: r["condition"].as_str().map(String::from),
                    action: ActionPrix::parse(r["action"].as_str().unwrap()).unwrap(),
                    expression: r["expression"].as_str().map(String::from),
                    bareme_id: None,
                })
                .collect();
            let mut triees = regles.clone();
            triees.sort_by(|a, b| b.priorite.cmp(&a.priorite).then(a.id.cmp(&b.id)));
            let valeurs: HashMap<String, Valeur> = c["valeurs"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| {
                    let valeur = match v {
                        Value::Number(n) => Valeur::Nombre(Decimal::from_str(&n.to_string()).unwrap()),
                        Value::String(s) => Valeur::Texte(s.clone()),
                        Value::Array(a) => Valeur::Liste(a.iter().map(|x| x.as_str().unwrap().to_string()).collect()),
                        _ => Valeur::Null,
                    };
                    (k.clone(), valeur)
                })
                .collect();
            let effet = appliquer(&triees, c["base"].as_i64(), &ContexteSimple { valeurs, ..Default::default() }, |_| None);
            let attendu = &c["attendu"];
            assert_eq!(effet.prix_fixe.map(|(p, _)| p), attendu["prixFixe"].as_i64(), "{description} : prix fixé");
            let remise = attendu["remise"].as_array().map(|r| (r[0].as_i64().unwrap(), r[1].as_i64().unwrap(), r[2].as_str().unwrap().to_string()));
            assert_eq!(effet.remise, remise, "{description} : remise");
            assert_eq!(effet.quantite_offerte.map(|(q, _)| q), attendu["quantiteOfferte"].as_i64(), "{description} : quantité offerte");
            let appliquees: Vec<String> = attendu["appliquees"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().into()).collect();
            assert_eq!(effet.appliquees, appliquees, "{description} : règles appliquées");
        }
    }
}
