//! Configurateur (étape C6) : un article configurable a un modèle (étapes, questions,
//! réponses, sous-produits, variables, règles) ; `evaluer` calcule toute la configuration à
//! chaque changement — valeurs, visibilité, erreurs, prix, délai, textes, nomenclature et
//! dessin. L'écran affiche ce qu'il reçoit, sans refaire une seule règle.
//! Règles : docs/configurateur.md.

pub mod commands;
pub mod controles;
pub mod dessin;
pub mod dessin_svg;
pub mod etat;
pub mod exemple;
pub mod fichiers;
pub mod grille;
pub mod modele;
pub mod modeles;
pub mod partage;
pub mod prix;
pub mod questions;
pub mod reglages;
pub mod texte;
pub mod usages;
pub mod variables;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_admin;
#[cfg(test)]
mod tests_partage;
#[cfg(test)]
mod tests_produits;

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

use self::dessin::{Dessin, Visuel};
use self::etat::{Noeud, SaisieConfiguration};
use self::modele::{ModeleCharge, Question, TypeDessin, TypeQuestion};
use self::prix::{Ajout, LigneNomenclature, LigneOption, Sources};
use crate::catalogue::calcul::Marge;
use crate::catalogue::evaluation::{Catalogue, EcoDetail};
use crate::catalogue::prix::{self as prix_catalogue, BaseConfiguree, ContextePrix, DetailPrix};
use crate::catalogue::regles;
use crate::error::Resultat;
use crate::expression::evaluation::Valeur;

/// Demande d'évaluation : l'article configurable, les réponses saisies, le contexte de vente.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemandeConfiguration {
    pub article_id: i64,
    #[serde(default)]
    pub saisie: SaisieConfiguration,
    /// Millièmes ; 1 par défaut.
    pub quantite: Option<i64>,
    pub client_id: Option<i64>,
    pub tarif_id: Option<i64>,
    /// AAAA-MM-JJ ; aujourd'hui par défaut.
    pub date: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReponseEtat {
    pub code: String,
    pub libelle: String,
    pub description: Option<String>,
    /// Faux : grisée (sa condition « disponible si » est fausse).
    pub disponible: bool,
    pub de_serie: bool,
    /// Plus-value face à la réponse de série (1/10 000 € HT) ; vide : pas de prix.
    pub surcout: Option<i64>,
    pub visuel: Option<Visuel>,
    /// Quantité de la réponse (formule) ; vide : 1 (étape G1).
    pub quantite: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionEtat {
    /// « largeur », « vantaux[2].ouverture ».
    pub chemin: String,
    pub code: String,
    #[serde(rename = "type")]
    pub type_question: TypeQuestion,
    pub libelle: String,
    pub aide: Option<String>,
    pub exemple: Option<String>,
    pub obligatoire: bool,
    /// Valeur retenue (saisie, par défaut ou fixée) : texte, nombre, oui/non, liste.
    pub valeur: Json,
    /// Fixée par une règle : son nom (la question ne se modifie pas).
    pub fixee_par: Option<String>,
    pub unite: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub pas: Option<f64>,
    pub choix_min: Option<i64>,
    pub choix_max: Option<i64>,
    pub reponses: Vec<ReponseEtat>,
    pub erreur: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceEtat {
    pub chemin: String,
    pub libelle: String,
    pub questions: Vec<QuestionEtat>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmplacementEtat {
    pub code: String,
    pub nombre: usize,
    pub instances: Vec<InstanceEtat>,
}

/// Étape affichée : ses questions visibles, ou un emplacement de sous-produits.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtapeEtat {
    pub code: String,
    pub libelle: String,
    pub description: Option<String>,
    pub facultative: bool,
    /// Aucune erreur dans l'étape.
    pub complete: bool,
    pub questions: Vec<QuestionEtat>,
    pub emplacement: Option<EmplacementEtat>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrixConfiguration {
    /// Prix de base de l'article dans ces dimensions ; vide : sur demande.
    pub base: Option<i64>,
    pub options: Vec<LigneOption>,
    /// Prix catalogue HT unitaire (1/10 000 €).
    pub prix_unitaire: i64,
    pub sur_demande: bool,
    pub cout_unitaire: i64,
    pub marge: Marge,
    pub eco_contribution: i64,
    /// Éco-contribution par filière (sous-lignes du devis).
    pub eco: Vec<EcoDetail>,
    /// Articles ajoutés par les règles (pose…) : hors du prix, sous-lignes du devis.
    pub ajouts: Vec<Ajout>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleConfigure {
    pub id: i64,
    pub code: String,
    pub designation: String,
    pub unite: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeleEtat {
    pub id: i64,
    pub code: String,
    pub nom: String,
    pub dessin: TypeDessin,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErreurConfiguration {
    pub chemin: String,
    pub message: String,
}

/// Tout ce que l'écran affiche d'une configuration.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatConfiguration {
    pub article: ArticleConfigure,
    pub modele: ModeleEtat,
    pub etapes: Vec<EtapeEtat>,
    pub erreurs: Vec<ErreurConfiguration>,
    /// Règles « bloquer » (et règles qui se contredisent) : la configuration ne se valide pas.
    pub blocages: Vec<String>,
    pub avertissements: Vec<String>,
    /// Réponses retirées parce qu'elles ne sont plus possibles.
    pub notices: Vec<String>,
    /// Formules qui ne s'évaluent pas (à corriger dans le modèle).
    pub anomalies: Vec<String>,
    pub prix: PrixConfiguration,
    /// Meilleur prix pour le client (remise, listes, règles de prix).
    pub propose: Option<DetailPrix>,
    pub delai_jours: i64,
    pub texte: String,
    pub description: Vec<String>,
    pub nomenclature: Vec<LigneNomenclature>,
    pub dessin: Option<Dessin>,
    /// Ce qui manque pour tracer le dessin.
    pub dessin_absent: Option<String>,
    /// Ni erreur ni blocage.
    pub complet: bool,
    /// Copie gardée par la ligne de document (étape C7a) : de quoi la relire et la rouvrir sans
    /// le modèle (voir `configuration_json`).
    pub configuration: Json,
}

fn vers_json(v: Option<&Valeur>) -> Json {
    match v {
        None | Some(Valeur::Null) => Json::Null,
        Some(Valeur::Nombre(n)) => n.normalize().to_string().parse::<f64>().map(Json::from).unwrap_or(Json::Null),
        Some(Valeur::Texte(t)) => Json::String(t.clone()),
        Some(Valeur::Booleen(b)) => Json::Bool(*b),
        Some(Valeur::Liste(l)) => json!(l),
    }
}

fn question_etat(n: &Noeud, q: &Question, erreurs: &[(String, String)], surcouts: &HashMap<String, HashMap<String, i64>>) -> QuestionEtat {
    let chemin = n.chemin_de(&q.code);
    let indisponibles = n.indisponibles.get(&q.code);
    let surcouts = surcouts.get(&chemin);
    QuestionEtat {
        code: q.code.clone(),
        type_question: q.type_question,
        libelle: q.libelle.clone(),
        aide: q.aide.clone(),
        exemple: q.exemple.clone(),
        obligatoire: q.obligatoire,
        valeur: vers_json(n.valeurs.get(&q.code)),
        fixee_par: n.verrous.get(&q.code).cloned(),
        unite: q.unite.clone(),
        min: q.valeur_min,
        max: q.valeur_max,
        pas: q.pas,
        choix_min: q.choix_min,
        choix_max: q.choix_max,
        reponses: q
            .reponses
            .iter()
            .map(|r| ReponseEtat {
                code: r.code.clone(),
                libelle: r.libelle.clone(),
                description: r.description.clone(),
                disponible: !indisponibles.is_some_and(|s| s.contains(&r.code)),
                de_serie: r.de_serie,
                surcout: surcouts.and_then(|s| s.get(&r.code)).copied(),
                visuel: dessin::visuel(r),
                quantite: r
                    .quantite
                    .as_ref()
                    .and_then(|_| prix::quantite_reponse(n, r).ok())
                    .and_then(|q| rust_decimal::prelude::ToPrimitive::to_f64(&crate::expression::unites::quantite(q))),
            })
            .collect(),
        erreur: erreurs.iter().find(|(c, _)| *c == chemin).map(|(_, m)| m.clone()),
        chemin,
    }
}

/// Questions visibles d'un nœud, dans l'ordre de ses étapes (sous-produit : toutes ses étapes).
fn questions_visibles(n: &Noeud, erreurs: &[(String, String)], surcouts: &HashMap<String, HashMap<String, i64>>) -> Vec<QuestionEtat> {
    n.modele.questions.iter().filter(|q| n.visibles.contains(&q.code)).map(|q| question_etat(n, q, erreurs, surcouts)).collect()
}

/// Étapes et emplacements du produit, rangés ensemble par ordre (à égalité, l'étape d'abord) ;
/// une étape sans question visible n'est pas affichée.
fn etapes(racine: &Noeud, erreurs: &[(String, String)], surcouts: &HashMap<String, HashMap<String, i64>>) -> Vec<EtapeEtat> {
    let modele = racine.modele;
    let mut rangees: Vec<(i64, u8, EtapeEtat)> = Vec::new();
    for (i, e) in modele.etapes.iter().enumerate() {
        let questions: Vec<QuestionEtat> = modele
            .questions
            .iter()
            .filter(|q| q.etape == i && racine.visibles.contains(&q.code))
            .map(|q| question_etat(racine, q, erreurs, surcouts))
            .collect();
        if questions.is_empty() {
            continue;
        }
        let complete = questions.iter().all(|q| q.erreur.is_none());
        rangees.push((
            e.ordre,
            0,
            EtapeEtat { code: e.code.clone(), libelle: e.libelle.clone(), description: e.description.clone(), facultative: e.facultative, complete, questions, emplacement: None },
        ));
    }
    for (rang, sp) in modele.sous_produits.iter().enumerate() {
        let liste = racine.enfants.get(rang).map(Vec::as_slice).unwrap_or_default();
        if liste.is_empty() {
            continue;
        }
        let instances: Vec<InstanceEtat> = liste
            .iter()
            .map(|e| InstanceEtat { chemin: e.chemin.clone(), libelle: e.libelle.clone(), questions: questions_visibles(e, erreurs, surcouts) })
            .collect();
        let prefixe = format!("{}[", sp.code);
        let complete = !erreurs.iter().any(|(c, _)| c.starts_with(&prefixe));
        rangees.push((
            sp.ordre,
            1,
            EtapeEtat {
                code: sp.code.clone(),
                libelle: sp.libelle.clone(),
                description: None,
                facultative: sp.nombre_min == 0,
                complete,
                questions: Vec::new(),
                emplacement: Some(EmplacementEtat { code: sp.code.clone(), nombre: liste.len(), instances }),
            },
        ));
    }
    rangees.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    rangees.into_iter().map(|(_, _, e)| e).collect()
}

fn valeur_lisible(n: &Noeud, q: &Question) -> Option<String> {
    let v = n.valeurs.get(&q.code)?;
    Some(match (q.type_question, v) {
        (TypeQuestion::ChoixUnique | TypeQuestion::ChoixMultiple, _) => n.libelles.get(&q.code).cloned()?,
        (_, Valeur::Nombre(d)) => format!("{}{}", texte::nombre_fr(*d), q.unite.as_deref().map(|u| format!(" {u}")).unwrap_or_default()),
        (_, v) => texte::formater(v),
    })
}

/// Description : une ligne par réponse imprimée, puis une ligne par sous-produit.
fn description(n: &Noeud) -> Vec<String> {
    let mut lignes: Vec<String> = n
        .modele
        .questions
        .iter()
        .filter(|q| q.imprimer_devis && n.visibles.contains(&q.code))
        .filter_map(|q| valeur_lisible(n, q).map(|v| format!("{} : {v}", q.libelle_devis.as_deref().unwrap_or(&q.libelle))))
        .collect();
    for liste in &n.enfants {
        for e in liste {
            let valeurs: Vec<String> =
                e.modele.questions.iter().filter(|q| q.imprimer_devis && e.visibles.contains(&q.code)).filter_map(|q| valeur_lisible(e, q)).collect();
            if !valeurs.is_empty() {
                lignes.push(format!("{} : {}", e.libelle, valeurs.join(", ")));
            }
        }
    }
    lignes
}

fn reponses_json(n: &Noeud) -> Json {
    Json::Array(
        n.modele
            .questions
            .iter()
            .filter(|q| n.valeurs.contains_key(&q.code))
            .map(|q| {
                json!({
                    "question": q.code,
                    "libelle": q.libelle,
                    "valeur": vers_json(n.valeurs.get(&q.code)),
                    "texte": valeur_lisible(n, q),
                })
            })
            .collect(),
    )
}

/// Sous-produits d'un nœud, à toute profondeur : réponses de chaque instance.
fn sous_produits_json(n: &Noeud) -> Json {
    Json::Array(
        n.modele
            .sous_produits
            .iter()
            .enumerate()
            .map(|(rang, sp)| {
                let instances: Vec<Json> = n
                    .enfants
                    .get(rang)
                    .map(|l| l.iter().map(|e| json!({ "libelle": e.libelle, "reponses": reponses_json(e), "sousProduits": sous_produits_json(e) })).collect())
                    .unwrap_or_default();
                json!({ "code": sp.code, "libelle": sp.libelle, "instances": instances })
            })
            .collect(),
    )
}

/// Ce que la copie reprend de l'évaluation.
struct Copie<'a> {
    racine: &'a Noeud<'a>,
    article: &'a ArticleConfigure,
    saisie: &'a SaisieConfiguration,
    date: &'a str,
    prix: &'a PrixConfiguration,
    delai: i64,
    texte: &'a str,
    description: &'a [String],
    retires: &'a [String],
    nomenclature: &'a [LigneNomenclature],
    dessin: Option<&'a Dessin>,
    fichiers: &'a [Json],
}

/// Copie gardée par la ligne de document (étape C7a), version 1 : tout ce qu'il faut pour la
/// relire sans le modèle (réponses, sous-produits, prix, articles ajoutés, éco-contribution,
/// nomenclature, dessin) et la saisie brute pour rouvrir l'assistant. Jamais recalculée.
fn configuration_json(c: &Copie) -> Json {
    let modele = c.racine.modele;
    json!({
        "version": 1,
        "modele": { "id": modele.id, "code": modele.code, "nom": modele.nom, "dessin": modele.dessin },
        "article": { "id": c.article.id, "code": c.article.code, "designation": c.article.designation, "unite": c.article.unite },
        "date": c.date,
        "saisie": c.saisie,
        "reponses": reponses_json(c.racine),
        "sousProduits": sous_produits_json(c.racine),
        "options": c.prix.options,
        "composantsRetires": c.retires,
        "ajouts": c.prix.ajouts,
        "eco": c.prix.eco,
        "prixUnitaire": c.prix.prix_unitaire,
        "coutUnitaire": c.prix.cout_unitaire,
        "ecoContribution": c.prix.eco_contribution,
        "delaiJours": c.delai,
        "texte": c.texte,
        "description": c.description,
        "nomenclature": c.nomenclature,
        "dessin": c.dessin,
        "fichiers": c.fichiers,
    })
}

/// Évalue une configuration : tout ce que l'écran affiche.
pub fn evaluer(conn: &Connection, demande: &DemandeConfiguration) -> Resultat<EtatConfiguration> {
    let modele_id = modele::modele_de(conn, demande.article_id)?;
    let contexte_prix = ContextePrix { client_id: demande.client_id, tarif_id: demande.tarif_id, date: demande.date.clone() };
    let date = prix_catalogue::date_de(conn, &contexte_prix)?;
    let catalogue = Catalogue::charger_au(conn, &date)?;
    let modele: ModeleCharge = modele::charger(conn, modele_id, Some(demande.article_id), true)?;
    let quantite = demande.quantite.filter(|q| *q > 0).unwrap_or(1000);
    let (code, designation, unite): (String, String, String) = conn.query_row(
        "SELECT a.code, a.designation, u.code FROM articles a JOIN unites u ON u.id = a.unite_id WHERE a.id = ?1",
        [demande.article_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let article = ArticleConfigure { id: demande.article_id, code, designation, unite };

    let mut base = catalogue.contexte(demande.article_id, quantite);
    base.client_code = match demande.client_id {
        Some(c) => conn.query_row("SELECT code FROM clients WHERE id = ?1", [c], |r| r.get(0)).optional()?,
        None => None,
    };
    // client.tarif : la liste de prix du document, sinon celle du client (comme les règles de prix).
    let tarif: Option<i64> = match (demande.tarif_id, demande.client_id) {
        (Some(t), _) => Some(t),
        (None, Some(c)) => conn.query_row("SELECT tarif_id FROM clients WHERE id = ?1", [c], |r| r.get(0)).optional()?.flatten(),
        _ => None,
    };
    base.tarif = match tarif {
        Some(t) => conn.query_row("SELECT nom FROM tarifs WHERE id = ?1", [t], |r| r.get(0)).optional()?,
        None => None,
    };
    let mut racine = Noeud::nouveau(&modele, &catalogue, String::new(), String::new(), Some(demande.article_id), demande.saisie.clone(), base);
    racine.evaluer();

    let mut erreurs = Vec::new();
    let mut anomalies = Vec::new();
    let mut blocages = Vec::new();
    let mut avertissements = Vec::new();
    let mut notices = Vec::new();
    racine.valider(&mut erreurs, &mut anomalies);
    // Fichiers joints (étape C7b) : ils doivent exister ; la copie les liste.
    let mut joints = Vec::new();
    for (chemin, libelle, id, nom) in racine.fichiers_joints() {
        match fichiers::infos(conn, id)? {
            Some(f) => joints.push(json!({ "question": chemin, "libelle": libelle, "fichier": id, "nom": nom, "typeMime": f.type_mime, "taille": f.taille })),
            None => erreurs.push((chemin, "Fichier joint introuvable : joignez-le à nouveau.".to_string())),
        }
    }
    racine.remarques(&mut notices, &mut anomalies, &mut blocages);
    racine.messages(&mut blocages, &mut avertissements, &mut anomalies);

    let mut ids = Vec::new();
    prix::ids_baremes(&modele, &mut ids);
    let sources = Sources { conn, baremes: crate::catalogue::tarification::charger_ids(conn, &ids)? };
    let chiffrage = prix::chiffrer(&racine, &sources)?;
    avertissements.extend(chiffrage.avertissements.iter().cloned());
    let prix = PrixConfiguration {
        base: chiffrage.base,
        options: chiffrage.options.clone(),
        prix_unitaire: chiffrage.prix,
        sur_demande: chiffrage.sur_demande,
        cout_unitaire: chiffrage.cout,
        marge: chiffrage.marge(),
        eco_contribution: chiffrage.eco_contribution,
        eco: prix::eco_positive(&chiffrage),
        ajouts: chiffrage.ajouts.clone(),
    };

    let texte = match modele.texte_devis.as_deref().filter(|t| !t.trim().is_empty()) {
        None => article.designation.clone(),
        Some(t) => texte::rendre(t, &racine).unwrap_or_else(|e| {
            anomalies.push(format!("Texte du devis : {e}"));
            article.designation.clone()
        }),
    };
    let description = description(&racine);
    let (dessin, dessin_absent) = match modele.dessin {
        TypeDessin::Aucun => (None, None),
        TypeDessin::Menuiserie => match dessin::menuiserie(&racine) {
            Ok(d) => (Some(d), None),
            Err(m) => (None, Some(m)),
        },
    };

    // Meilleur prix pour le client : le prix configuré remplace le prix de base.
    let propose = if chiffrage.sur_demande {
        None
    } else {
        let base = BaseConfiguree {
            prix: Some(chiffrage.prix),
            eco_contribution: chiffrage.eco_contribution,
            reponses: racine.a_plat(),
            libelles: racine.libelles.clone(),
        };
        let regles_actives = regles::lister(conn, true)?;
        Some(prix_catalogue::detailler_configure(conn, &catalogue, &regles_actives, demande.article_id, &contexte_prix, quantite, &date, &base)?)
    };

    let etapes = etapes(&racine, &erreurs, &chiffrage.surcouts);
    let configuration = configuration_json(&Copie {
        racine: &racine,
        article: &article,
        saisie: &demande.saisie,
        date: &date,
        prix: &prix,
        delai: chiffrage.delai_jours,
        texte: &texte,
        description: &description,
        retires: &chiffrage.retires,
        nomenclature: &chiffrage.nomenclature,
        dessin: dessin.as_ref(),
        fichiers: &joints,
    });
    let complet = erreurs.is_empty() && blocages.is_empty();
    Ok(EtatConfiguration {
        modele: ModeleEtat { id: modele.id, code: modele.code.clone(), nom: modele.nom.clone(), dessin: modele.dessin },
        article,
        etapes,
        erreurs: erreurs.into_iter().map(|(chemin, message)| ErreurConfiguration { chemin, message }).collect(),
        blocages,
        avertissements,
        notices,
        anomalies,
        prix,
        propose,
        delai_jours: chiffrage.delai_jours,
        texte,
        description,
        nomenclature: chiffrage.nomenclature,
        dessin,
        dessin_absent,
        complet,
        configuration,
    })
}

/// Produit configurable de la liste « Produits configurables ».
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProduitConfigurable {
    pub article_id: i64,
    pub code: String,
    pub designation: String,
    pub statut: crate::catalogue::Statut,
    pub modele_id: i64,
    pub modele_code: String,
    pub modele_nom: String,
    pub modele_actif: bool,
    pub etapes: i64,
    pub questions: i64,
}

pub fn lister(conn: &Connection) -> Resultat<Vec<ProduitConfigurable>> {
    Ok(conn
        .prepare(
            "SELECT a.id, a.code, a.designation, a.statut, m.id, m.code, m.nom, m.actif,
                    (SELECT count(*) FROM modeles_etapes e WHERE e.modele_id = m.id),
                    (SELECT count(*) FROM modeles_etapes_questions q WHERE q.modele_id = m.id)
               FROM articles a JOIN modeles_configuration m ON m.id = a.modele_configuration_id
              ORDER BY a.designation COLLATE NOCASE",
        )?
        .query_map([], |r| {
            Ok(ProduitConfigurable {
                article_id: r.get(0)?,
                code: r.get(1)?,
                designation: r.get(2)?,
                statut: r.get(3)?,
                modele_id: r.get(4)?,
                modele_code: r.get(5)?,
                modele_nom: r.get(6)?,
                modele_actif: r.get(7)?,
                etapes: r.get(8)?,
                questions: r.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}
