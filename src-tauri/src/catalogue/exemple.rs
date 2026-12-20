//! Catalogues de départ au format de donnees/catalogue-exemple.json (menuiserie, puis les
//! métiers du bâtiment de l'étape G3 : donnees/catalogue-<métier>.json) : unités et taux
//! existants, propriétés, barème d'éco-contribution, familles, articles et ouvrages aux prix
//! indicatifs ; puis les articles liés (les articles visés sont créés après) et les règles de
//! prix.
//!
//! Installés depuis l'assistant de démarrage ou la Bibliothèque, côte à côte et dans n'importe
//! quel ordre : un fichier est refusé si l'un de ses codes de famille ou d'article (ou le nom
//! d'une de ses familles racines) existe déjà ; les propriétés, les lignes d'éco-contribution
//! et les unités sont reprises par leur code. Tout passe par les fonctions d'enregistrement
//! habituelles : un fichier invalide est refusé comme une saisie (et fait échouer les tests).

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::eco::{self, EcoContribution};
use super::familles::{self, FamilleArticle, ProprieteAttendue};
use super::model::{
    SaisieArticle, SaisieAssociation, SaisieBareme, SaisieComposant, SaisieEcoArticle, SaisiePalier, SaisieProprieteArticle,
    SaisieReference, TypeAssociation, TypeReference,
};
use super::proprietes::{self, Propriete, TypeDonnee, ValeurPropriete};
use super::tarification::{SorteBareme, TypeBareme};
use super::repo;
use super::{ModePrix, Nature};
use crate::commun::calcul::vers_unites;
use crate::db::Db;
use crate::error::{AppError, Resultat};

const DONNEES: &str = include_str!("../../donnees/catalogue-exemple.json");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Donnees {
    #[serde(default)]
    proprietes: Vec<ProprieteExemple>,
    #[serde(default)]
    eco_contributions: Vec<EcoExemple>,
    familles: Vec<FamilleExemple>,
    articles: Vec<ArticleExemple>,
    #[serde(default)]
    regles: Vec<RegleExemple>,
}

/// Propriété d'exemple ; les codes des valeurs d'une liste sont construits à partir des
/// libellés (« Chêne » → chene).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProprieteExemple {
    code: String,
    nom: String,
    groupe: Option<String>,
    #[serde(rename = "type")]
    type_donnee: TypeDonnee,
    unite: Option<String>,
    min: Option<String>,
    max: Option<String>,
    #[serde(default)]
    filtrable: bool,
    #[serde(default)]
    valeurs: Vec<String>,
}

/// Ligne du barème d'éco-contribution (montant en euros HT par unité).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EcoExemple {
    filiere: String,
    code: String,
    libelle: String,
    montant: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReferenceExemple {
    #[serde(rename = "type")]
    type_reference: String,
    reference: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EcoArticleExemple {
    filiere: String,
    code: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssociationExemple {
    code: String,
    #[serde(rename = "type")]
    type_association: String,
    quantite: Option<String>,
}

/// Règle de prix d'exemple (expression en unités courantes).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegleExemple {
    nom: String,
    action: String,
    condition: Option<String>,
    expression: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FamilleExemple {
    code: String,
    chemin: String,
    coefficient: Option<String>,
    tva: Option<String>,
    /// Codes des propriétés attendues (non obligatoires).
    #[serde(default)]
    proprietes: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ArticleExemple {
    code: String,
    designation: String,
    description: Option<String>,
    nature: Nature,
    famille: Option<String>,
    unite: String,
    tva: String,
    prix_achat: Option<String>,
    coefficient: Option<String>,
    prix_vente: Option<String>,
    perte: Option<String>,
    #[serde(default)]
    composants: Vec<ComposantExemple>,
    #[serde(default)]
    baremes: Vec<BaremeExemple>,
    /// Valeurs des propriétés, par code (code de la valeur pour une liste).
    #[serde(default)]
    proprietes: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    references: Vec<ReferenceExemple>,
    #[serde(default)]
    eco: Vec<EcoArticleExemple>,
    #[serde(default)]
    associations: Vec<AssociationExemple>,
}

/// Barème d'exemple : montants en euros, remises en %, dates « +N » = dans N jours.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BaremeExemple {
    nom: String,
    #[serde(default)]
    sorte: SorteBareme,
    #[serde(default, rename = "type")]
    type_bareme: TypeBareme,
    prix: Option<String>,
    remise: Option<String>,
    prix_min: Option<String>,
    debut: Option<String>,
    fin: Option<String>,
    #[serde(default)]
    paliers: Vec<PalierExemple>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PalierExemple {
    a_partir_de: String,
    prix: Option<String>,
    remise: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComposantExemple {
    code: String,
    quantite: String,
    perte: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bilan {
    pub familles: usize,
    pub articles: usize,
}

fn invalide(quoi: &str) -> AppError {
    AppError::base(crate::tr!("Catalogue d'exemple invalide : {quoi}.", quoi = quoi))
}

fn nombre(texte: &Option<String>, decimales: u32, quoi: &str) -> Resultat<Option<i64>> {
    texte.as_deref().map(|t| vers_unites(t, decimales).ok_or_else(|| invalide(quoi))).transpose()
}

/// Date d'exemple : « +N » = dans N jours (une promotion d'exemple reste en cours).
fn date_exemple(tx: &Transaction<'_>, date: &Option<String>) -> Resultat<Option<String>> {
    match date.as_deref() {
        Some(d) if d.starts_with('+') => {
            let jours: i64 = d[1..].parse().map_err(|_| invalide("date de barème"))?;
            Ok(Some(tx.query_row("SELECT date('now', 'localtime', ?1)", [format!("+{jours} days")], |r| r.get(0))?))
        }
        autre => Ok(autre.map(String::from)),
    }
}

fn bareme_exemple(tx: &Transaction<'_>, b: &BaremeExemple) -> Resultat<SaisieBareme> {
    Ok(SaisieBareme {
        nom: Some(b.nom.clone()),
        sorte: b.sorte,
        type_bareme: b.type_bareme,
        prix: nombre(&b.prix, 4, "prix de barème")?,
        remise: nombre(&b.remise, 2, "remise de barème")?,
        prix_min: nombre(&b.prix_min, 4, "prix minimum")?,
        debut: date_exemple(tx, &b.debut)?,
        fin: date_exemple(tx, &b.fin)?,
        paliers: b
            .paliers
            .iter()
            .map(|p| {
                Ok(SaisiePalier {
                    quantite_min: nombre(&Some(p.a_partir_de.clone()), 3, "palier")?.unwrap_or(0),
                    prix: nombre(&p.prix, 4, "prix de palier")?,
                    remise: nombre(&p.remise, 2, "remise de palier")?,
                })
            })
            .collect::<Resultat<Vec<_>>>()?,
        ..Default::default()
    })
}

fn taux_tva(tx: &Transaction<'_>, pourcent: &str) -> Resultat<i64> {
    let taux = vers_unites(pourcent, 2).ok_or_else(|| invalide("taux de TVA"))?;
    tx.query_row(
        "SELECT id FROM taux_tva WHERE taux = ?1 AND actif = 1
          ORDER BY par_defaut DESC, coalesce(mention, '') LIKE '%283-2%', ordre, id LIMIT 1",
        [taux],
        |r| r.get(0),
    )
    .optional()?
    .ok_or_else(|| AppError::validation("tva", crate::tr!("Aucun taux de TVA actif à {pourcent} % : le catalogue d'exemple ne peut pas être installé.", pourcent = pourcent)))
}

/// Installe le catalogue d'exemple de menuiserie.
pub fn installer(conn: &mut Connection) -> Resultat<Bilan> {
    installer_donnees(conn, &crate::tr!("Menuiserie"), DONNEES)
}

/// Codes du fichier déjà pris dans le catalogue propre : familles, articles, noms de familles
/// racines.
fn conflits(tx: &Transaction<'_>, donnees: &Donnees) -> Resultat<Vec<String>> {
    const PROPRE: &str = "(SELECT id FROM catalogues WHERE type = 'propre')";
    let existe = |sql: &str, valeur: &str| -> Resultat<bool> { Ok(tx.query_row(sql, [valeur], |r| r.get(0))?) };
    let mut pris = Vec::new();
    for f in &donnees.familles {
        let sql = format!("SELECT EXISTS (SELECT 1 FROM familles_articles WHERE catalogue_id = {PROPRE} AND code = ?1)");
        if existe(&sql, &f.code)? {
            pris.push(format!("famille {}", f.code));
        } else if !f.chemin.contains('/') {
            let sql = format!(
                "SELECT EXISTS (SELECT 1 FROM familles_articles WHERE catalogue_id = {PROPRE} AND parent_id IS NULL AND nom = ?1 COLLATE NOCASE)"
            );
            if existe(&sql, &f.chemin)? {
                pris.push(format!("famille « {} »", f.chemin));
            }
        }
    }
    for a in &donnees.articles {
        let sql = format!("SELECT EXISTS (SELECT 1 FROM articles WHERE catalogue_id = {PROPRE} AND code = ?1)");
        if existe(&sql, &a.code)? {
            pris.push(a.code.clone());
        }
    }
    Ok(pris)
}

/// Installe un catalogue de départ (`nom` le désigne dans les messages) ; refusé si l'un de
/// ses codes est déjà pris.
pub fn installer_donnees(conn: &mut Connection, nom: &str, json: &str) -> Resultat<Bilan> {
    let donnees: Donnees = serde_json::from_str(json).map_err(|e| invalide(&e.to_string()))?;
    let tx = conn.transaction()?;
    let pris = conflits(&tx, &donnees)?;
    if !pris.is_empty() {
        let liste = pris.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
        let message = if pris.len() > 5 {
            crate::tr!("Le catalogue « {nom} » est déjà installé, ou ses codes sont déjà pris : {liste} et {autres} autres.", nom = nom, liste = liste, autres = pris.len() - 5)
        } else {
            crate::tr!("Le catalogue « {nom} » est déjà installé, ou ses codes sont déjà pris : {liste}.", nom = nom, liste = liste)
        };
        return Err(AppError::validation("catalogue", message));
    }
    let existant = |table: &str, condition: &str, valeurs: &[&str]| -> Resultat<Option<i64>> {
        let sql = format!(
            "SELECT id FROM {table} WHERE catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre') AND {condition}"
        );
        Ok(tx.query_row(&sql, rusqlite::params_from_iter(valeurs), |r| r.get(0)).optional()?)
    };

    let mut ids_proprietes: HashMap<String, i64> = HashMap::new();
    for p in &donnees.proprietes {
        // Propriété déjà là (installée par un autre catalogue de départ) : reprise telle quelle.
        if let Some(id) = existant("proprietes", "code = ?1", &[&p.code])? {
            ids_proprietes.insert(p.code.clone(), id);
            continue;
        }
        let unite_id = match &p.unite {
            Some(u) => Some(
                tx.query_row("SELECT id FROM unites WHERE code = ?1", [u], |r| r.get::<_, i64>(0))
                    .optional()?
                    .ok_or_else(|| invalide(&format!("unité {u}")))?,
            ),
            None => None,
        };
        let reel = |v: &Option<String>| -> Resultat<Option<f64>> {
            v.as_deref().map(|t| t.replace(',', ".").parse::<f64>().map_err(|_| invalide(&format!("borne de {}", p.code)))).transpose()
        };
        let id = proprietes::enregistrer_dans(
            &tx,
            Propriete {
                code: Some(p.code.clone()),
                nom: p.nom.clone(),
                groupe: p.groupe.clone(),
                type_donnee: p.type_donnee,
                unite_id,
                filtrable: p.filtrable,
                valeur_min: reel(&p.min)?,
                valeur_max: reel(&p.max)?,
                valeurs: p.valeurs.iter().map(|l| ValeurPropriete { libelle: l.clone(), ..Default::default() }).collect(),
                ..Default::default()
            },
        )?;
        ids_proprietes.insert(p.code.clone(), id);
    }
    let mut ids_eco: HashMap<(String, String), i64> = HashMap::new();
    for e in &donnees.eco_contributions {
        if let Some(id) = existant("eco_contributions", "filiere = ?1 AND code = ?2", &[&e.filiere, &e.code])? {
            ids_eco.insert((e.filiere.clone(), e.code.clone()), id);
            continue;
        }
        let id = eco::enregistrer_trace(
            &tx,
            EcoContribution {
                filiere: e.filiere.clone(),
                code: e.code.clone(),
                libelle: e.libelle.clone(),
                montant: nombre(&Some(e.montant.clone()), 4, "éco-contribution")?.unwrap_or(0),
                actif: true,
                ..Default::default()
            },
        )?;
        ids_eco.insert((e.filiere.clone(), e.code.clone()), id);
    }
    let propriete = |code: &str| ids_proprietes.get(code).copied().ok_or_else(|| invalide(&format!("propriété {code}")));

    let mut ids_familles: HashMap<String, i64> = HashMap::new();
    for f in &donnees.familles {
        let (parent, nom) = match f.chemin.rsplit_once('/') {
            Some((parent, nom)) => (Some(*ids_familles.get(parent).ok_or_else(|| invalide(&f.chemin))?), nom),
            None => (None, f.chemin.as_str()),
        };
        let taux_tva_id = f.tva.as_deref().map(|t| taux_tva(&tx, t)).transpose()?;
        let id = familles::enregistrer(
            &tx,
            FamilleArticle {
                parent_id: parent,
                code: Some(f.code.clone()),
                nom: nom.to_string(),
                coefficient: nombre(&f.coefficient, 3, "coefficient")?,
                mode_prix: f.coefficient.is_some().then_some(ModePrix::Coefficient),
                taux_tva_id,
                actif: true,
                proprietes: f
                    .proprietes
                    .iter()
                    .map(|c| Ok(ProprieteAttendue { propriete_id: propriete(c)?, obligatoire: false }))
                    .collect::<Resultat<Vec<_>>>()?,
                ..Default::default()
            },
        )?;
        ids_familles.insert(f.chemin.clone(), id);
    }

    let mut ids_articles: HashMap<String, i64> = HashMap::new();
    for a in &donnees.articles {
        let unite_id: i64 = tx
            .query_row("SELECT id FROM unites WHERE code = ?1", [&a.unite], |r| r.get(0))
            .optional()?
            .ok_or_else(|| invalide(&format!("unité {}", a.unite)))?;
        let famille_id = a.famille.as_ref().map(|f| ids_familles.get(f).copied().ok_or_else(|| invalide(f))).transpose()?;
        let coefficient = nombre(&a.coefficient, 3, "coefficient")?;
        let prix_vente = nombre(&a.prix_vente, 4, "prix de vente")?;
        let mode_prix = match (coefficient, prix_vente) {
            (Some(_), _) => ModePrix::Coefficient,
            (None, Some(_)) => ModePrix::Fixe,
            (None, None) if a.nature == Nature::Ouvrage => ModePrix::Composants,
            _ => return Err(invalide(&format!("prix de {}", a.code))),
        };
        let composants = a
            .composants
            .iter()
            .map(|c| {
                Ok(SaisieComposant {
                    article_id: Some(*ids_articles.get(&c.code).ok_or_else(|| invalide(&c.code))?),
                    quantite: nombre(&Some(c.quantite.clone()), 3, "quantité")?,
                    perte: nombre(&c.perte, 2, "perte")?.unwrap_or(0),
                })
            })
            .collect::<Resultat<Vec<_>>>()?;
        let id = repo::creer_dans(
            &tx,
            SaisieArticle {
                code: Some(a.code.clone()),
                designation: Some(a.designation.clone()),
                description: a.description.clone(),
                nature: a.nature,
                famille_id,
                unite_id: Some(unite_id),
                taux_tva_id: Some(taux_tva(&tx, &a.tva)?),
                prix_achat: nombre(&a.prix_achat, 4, "prix d'achat")?,
                mode_prix: Some(mode_prix),
                coefficient,
                prix_vente,
                perte_defaut: nombre(&a.perte, 2, "perte")?,
                composants,
                baremes: a.baremes.iter().map(|b| bareme_exemple(&tx, b)).collect::<Resultat<Vec<_>>>()?,
                proprietes: a
                    .proprietes
                    .iter()
                    .map(|(code, valeur)| {
                        Ok(SaisieProprieteArticle { propriete_id: Some(propriete(code)?), valeur: Some(valeur.clone()), valeur_id: None })
                    })
                    .collect::<Resultat<Vec<_>>>()?,
                references: a
                    .references
                    .iter()
                    .map(|r| {
                        Ok(SaisieReference {
                            type_reference: TypeReference::parse(&r.type_reference).ok_or_else(|| invalide(&r.type_reference))?,
                            reference: Some(r.reference.clone()),
                        })
                    })
                    .collect::<Resultat<Vec<_>>>()?,
                eco_contributions: a
                    .eco
                    .iter()
                    .map(|e| {
                        Ok(SaisieEcoArticle {
                            filiere: Some(e.filiere.clone()),
                            eco_contribution_id: Some(
                                *ids_eco.get(&(e.filiere.clone(), e.code.clone())).ok_or_else(|| invalide(&e.code))?,
                            ),
                            ..Default::default()
                        })
                    })
                    .collect::<Resultat<Vec<_>>>()?,
                ..Default::default()
            },
        )?;
        ids_articles.insert(a.code.clone(), id);
    }
    // Articles liés : en deuxième passe, les articles visés existent tous.
    for a in donnees.articles.iter().filter(|a| !a.associations.is_empty()) {
        let liste = a
            .associations
            .iter()
            .map(|s| {
                Ok(SaisieAssociation {
                    article_id: Some(*ids_articles.get(&s.code).ok_or_else(|| invalide(&s.code))?),
                    type_association: TypeAssociation::parse(&s.type_association).ok_or_else(|| invalide(&s.type_association))?,
                    quantite: nombre(&s.quantite, 3, "quantité liée")?,
                })
            })
            .collect::<Resultat<Vec<_>>>()?;
        repo::associer_dans(&tx, ids_articles[&a.code], &liste)?;
    }
    for r in &donnees.regles {
        super::regles::enregistrer_dans(
            &tx,
            super::regles::RegleDePrix {
                id: None,
                nom: r.nom.clone(),
                priorite: 0,
                actif: true,
                condition: r.condition.clone(),
                action: super::regles::ActionPrix::parse(&r.action).ok_or_else(|| invalide(&format!("règle {}", r.nom)))?,
                expression: Some(r.expression.clone()),
                bareme_id: None,
            },
        )?;
    }
    tx.commit()?;
    Ok(Bilan { familles: ids_familles.len(), articles: ids_articles.len() })
}

#[tauri::command]
pub async fn installer_catalogue_exemple(db: State<'_, Db>) -> Resultat<Bilan> {
    installer(&mut *db.connexion()?)
}
