//! Configurateur (étape C6) : un article configurable a un modèle (étapes, questions,
//! réponses, sous-produits, variables, règles) ; `evaluer` calcule toute la configuration à
//! chaque changement - valeurs, visibilité, erreurs, prix, délai, textes, nomenclature et
//! dessin. L'écran affiche ce qu'il reçoit, sans refaire une seule règle.
//! Règles : docs/configurateur.md.

pub mod cas_test;
pub mod code;
pub mod commands;
pub mod controles;
pub mod deblocage;
pub mod dessin;
pub mod dessin_svg;
pub mod etat;
pub mod exemple;
pub mod explication;
pub mod fichiers;
pub mod grille;
pub mod modele;
pub mod modeles;
pub mod partage;
pub mod prix;
pub mod publication;
pub mod questions;
pub mod reglages;
pub mod texte;
pub mod usages;
pub mod variables;
pub mod variantes;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_admin;
#[cfg(test)]
mod tests_codes;
#[cfg(test)]
mod tests_explications;
#[cfg(test)]
mod tests_failles;
#[cfg(test)]
mod tests_failles2;
#[cfg(test)]
mod tests_failles3;
#[cfg(test)]
mod tests_failles4;
#[cfg(test)]
mod tests_failles5;
#[cfg(test)]
mod tests_failles6;
#[cfg(test)]
pub(crate) mod tests_photo;
#[cfg(test)]
mod tests_majorations;
#[cfg(test)]
mod tests_partage;
#[cfg(test)]
mod tests_produits;
#[cfg(test)]
mod tests_publication;
#[cfg(test)]
mod tests_variantes;

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

use self::dessin::{Dessin, Visuel};
use self::etat::{Noeud, SaisieConfiguration};
use self::explication::{Indisponibilite, Lexique};
use self::modele::{ModeleCharge, Question, TypeDessin, TypeQuestion};
use self::prix::{Ajout, LigneNomenclature, LigneOption, Sources};
use crate::catalogue::calcul::Marge;
use crate::catalogue::evaluation::{Catalogue, EcoDetail};
use crate::catalogue::prix::{self as prix_catalogue, BaseConfiguree, ContextePrix, DetailPrix};
use crate::catalogue::regles;
use crate::error::{AppError, Resultat};
use crate::i18n::Langue;
use crate::tr;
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
    /// Le brouillon (onglet « Essayer » de l'éditeur, cas de test) au lieu de la version publiée
    /// en vigueur à la date (étape U2).
    #[serde(default)]
    pub brouillon: bool,
    /// Une version précise (cas de test rejoués sur une version) ; jamais envoyée par l'écran.
    #[serde(skip)]
    pub version_id: Option<i64>,
    /// Langue du document où la ligne est ajoutée : le oui / non de la désignation et de la
    /// description. Absente : celle du client, sinon le français.
    #[serde(default)]
    pub langue: Option<Langue>,
}

/// Version publiée du modèle utilisée par une évaluation (étape U2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionEtat {
    pub numero: i64,
    pub date_effet: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReponseEtat {
    pub code: String,
    pub libelle: String,
    pub description: Option<String>,
    /// Faux : grisée (« Réponses proposées si » de la question, ou « disponible si » faux).
    pub disponible: bool,
    /// Pourquoi elle est grisée (étape U1) ; vide si elle est disponible.
    pub indisponibilite: Option<Indisponibilite>,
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
    /// Nombre refusé par ses bornes ou son pas : les valeurs acceptées les plus proches (U1).
    pub propositions: Vec<ValeurProposee>,
    /// Valeurs standard d'une question nombre (étape U3), croissantes.
    pub standards: Vec<f64>,
    /// Seules les valeurs standard sont acceptées.
    pub exactes: bool,
    /// La valeur retenue n'est pas une valeur standard.
    pub hors_standard: bool,
}

/// Valeur acceptée proposée sous un nombre refusé (« 64 Go », « 128 Go »).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValeurProposee {
    pub valeur: f64,
    /// À la française, avec l'unité.
    pub texte: String,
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
    /// Modèle sans dessin : la photo principale de l'article configuré (média), s'il en a une
    /// (une porte, un vélo photographiés par le fabricant).
    pub photo: Option<i64>,
    /// Ni erreur ni blocage.
    pub complet: bool,
    /// Copie gardée par la ligne de document (étape C7a) : de quoi la relire et la rouvrir sans
    /// le modèle (voir `configuration_json`).
    pub configuration: Json,
    /// Version publiée utilisée ; vide : ce qui est enregistré (brouillon, ou jamais publié).
    pub version: Option<VersionEtat>,
    /// Le brouillon a été demandé (onglet « Essayer » de l'éditeur).
    pub brouillon: bool,
    /// Variantes proposées au client, chiffrées à part (étape U4).
    pub variantes: Vec<variantes::VarianteEtat>,
    /// Code de la configuration écrit par le gabarit du modèle (étape U5) ; vide sans gabarit
    /// ou quand il ne s'écrit pas (`code_absent` dit pourquoi).
    pub code: Option<String>,
    pub code_absent: Option<String>,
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

/// Ce que l'écran affiche en plus des valeurs : erreurs, plus-values, noms lisibles.
struct Affichage<'a> {
    erreurs: &'a [(String, String)],
    surcouts: &'a HashMap<String, HashMap<String, i64>>,
    lexique: &'a Lexique,
}

/// Valeurs acceptées les plus proches d'un nombre refusé par ses bornes ou son pas.
fn propositions(n: &Noeud, q: &Question, erreur: bool) -> Vec<ValeurProposee> {
    let (true, TypeQuestion::Nombre, Some(Valeur::Nombre(v))) = (erreur, q.type_question, n.valeurs.get(&q.code)) else { return Vec::new() };
    let unite = q.unite.as_deref().map(|u| format!(" {u}")).unwrap_or_default();
    etat::valeurs_proches(q, *v)
        .into_iter()
        .filter_map(|d| {
            let valeur = rust_decimal::prelude::ToPrimitive::to_f64(&d)?;
            Some(ValeurProposee { valeur, texte: format!("{}{unite}", crate::commun::format::nombre(crate::i18n::langue_interface(), d)) })
        })
        .collect()
}

fn question_etat(n: &Noeud, q: &Question, a: &Affichage) -> QuestionEtat {
    let chemin = n.chemin_de(&q.code);
    let mut grisees = explication::indisponibilites(n, q, a.lexique);
    let surcouts = a.surcouts.get(&chemin);
    let erreur = a.erreurs.iter().find(|(c, _)| *c == chemin).map(|(_, m)| m.clone());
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
                disponible: !grisees.contains_key(&r.code),
                indisponibilite: grisees.remove(&r.code),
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
        propositions: propositions(n, q, erreur.is_some()),
        hors_standard: match n.valeurs.get(&q.code) {
            Some(Valeur::Nombre(v)) if !q.standards.is_empty() => !q.standards.iter().any(|x| etat::decimal_de(*x) == *v),
            _ => false,
        },
        standards: q.standards.clone(),
        exactes: q.exactes,
        erreur,
        chemin,
    }
}

/// Questions visibles d'un nœud, dans l'ordre de ses étapes (sous-produit : toutes ses étapes).
fn questions_visibles(n: &Noeud, a: &Affichage) -> Vec<QuestionEtat> {
    n.modele.questions.iter().filter(|q| n.visibles.contains(&q.code)).map(|q| question_etat(n, q, a)).collect()
}

/// Étapes et emplacements du produit, rangés ensemble par ordre (à égalité, l'étape d'abord) ;
/// une étape sans question visible n'est pas affichée.
fn etapes(racine: &Noeud, a: &Affichage) -> Vec<EtapeEtat> {
    let modele = racine.modele;
    let mut rangees: Vec<(i64, u8, EtapeEtat)> = Vec::new();
    for (i, e) in modele.etapes.iter().enumerate() {
        let questions: Vec<QuestionEtat> = modele
            .questions
            .iter()
            .filter(|q| q.etape == i && racine.visibles.contains(&q.code))
            .map(|q| question_etat(racine, q, a))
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
            .map(|e| InstanceEtat { chemin: e.chemin.clone(), libelle: e.libelle.clone(), questions: questions_visibles(e, a) })
            .collect();
        let prefixe = format!("{}[", sp.code);
        let complete = !a.erreurs.iter().any(|(c, _)| c.starts_with(&prefixe));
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

/// Réponse écrite dans la description de la ligne : libellés saisis en français, nombre en français.
fn valeur_lisible(n: &Noeud, q: &Question, langue: Langue) -> Option<String> {
    let v = n.valeurs.get(&q.code)?;
    Some(match (q.type_question, v) {
        (TypeQuestion::ChoixUnique | TypeQuestion::ChoixMultiple, _) => n.libelles.get(&q.code).cloned()?,
        (_, Valeur::Nombre(d)) => format!("{}{}", crate::commun::format::nombre(Langue::Fr, *d), q.unite.as_deref().map(|u| format!(" {u}")).unwrap_or_default()),
        (_, v) => texte::formater(v, langue),
    })
}

/// Description : une ligne par réponse imprimée, puis une ligne par sous-produit, à toute
/// profondeur (audit : les sous-produits des sous-produits manquaient).
fn description(n: &Noeud, langue: Langue) -> Vec<String> {
    let mut lignes: Vec<String> = n
        .modele
        .questions
        .iter()
        .filter(|q| q.imprimer_devis && n.visibles.contains(&q.code))
        .filter_map(|q| valeur_lisible(n, q, langue).map(|v| format!("{} : {v}", q.libelle_devis.as_deref().unwrap_or(&q.libelle))))
        .collect();
    sous_produits_decrits(n, "", true, &mut lignes, langue);
    lignes
}

/// Une ligne par sous-produit (« Vantail 2 · Ferrure 1 : … »), ses sous-produits ensuite ;
/// `imprimees` : seulement les réponses imprimées sur le devis.
fn sous_produits_decrits(n: &Noeud, prefixe: &str, imprimees: bool, lignes: &mut Vec<String>, langue: Langue) {
    for liste in &n.enfants {
        for e in liste {
            let nom = if prefixe.is_empty() { e.libelle.clone() } else { format!("{prefixe} · {}", e.libelle) };
            let valeurs: Vec<String> = e
                .modele
                .questions
                .iter()
                .filter(|q| (!imprimees || q.imprimer_devis) && e.visibles.contains(&q.code))
                .filter_map(|q| {
                    valeur_lisible(e, q, langue).map(|v| match (imprimees, q.type_question) {
                        // Un oui/non seul ne dit rien : il garde son libellé (audit : « Vantail 1 : non »).
                        (true, TypeQuestion::Booleen) => format!("{} : {v}", q.libelle_devis.as_deref().unwrap_or(&q.libelle)),
                        (true, _) => v,
                        (false, _) => format!("{} : {v}", q.libelle),
                    })
                })
                .collect();
            if !valeurs.is_empty() {
                lignes.push(format!("{nom} : {}", valeurs.join(", ")));
            }
            sous_produits_decrits(e, &nom, imprimees, lignes, langue);
        }
    }
}

/// Description pour le fabricant : toutes les réponses posées, imprimées ou non pour le client
/// (quincaillerie, joints…), et tous les sous-produits (audit : la commande fournisseur ne les
/// avait pas).
fn description_fabrication(n: &Noeud, langue: Langue) -> Vec<String> {
    let mut lignes: Vec<String> = n
        .modele
        .questions
        .iter()
        .filter(|q| n.visibles.contains(&q.code))
        .filter_map(|q| valeur_lisible(n, q, langue).map(|v| format!("{} : {v}", q.libelle)))
        .collect();
    sous_produits_decrits(n, "", false, &mut lignes, langue);
    lignes
}

fn reponses_json(n: &Noeud, langue: Langue) -> Json {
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
                    "texte": valeur_lisible(n, q, langue),
                })
            })
            .collect(),
    )
}

/// Sous-produits d'un nœud, à toute profondeur : réponses de chaque instance.
fn sous_produits_json(n: &Noeud, langue: Langue) -> Json {
    Json::Array(
        n.modele
            .sous_produits
            .iter()
            .enumerate()
            .map(|(rang, sp)| {
                let instances: Vec<Json> = n
                    .enfants
                    .get(rang)
                    .map(|l| l.iter().map(|e| json!({ "libelle": e.libelle, "reponses": reponses_json(e, langue), "sousProduits": sous_produits_json(e, langue) })).collect())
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
    photo: Option<i64>,
    fichiers: &'a [Json],
    version: Option<&'a VersionEtat>,
    variantes: &'a [variantes::VarianteEtat],
    code: Option<&'a str>,
    /// Langue du document : oui / non des réponses.
    langue: Langue,
}

/// Copie gardée par la ligne de document (étape C7a), version 1 : tout ce qu'il faut pour la
/// relire sans le modèle (réponses, sous-produits, prix, articles ajoutés, éco-contribution,
/// nomenclature, dessin) et la saisie brute pour rouvrir l'assistant. Jamais recalculée.
fn configuration_json(c: &Copie) -> Json {
    let modele = c.racine.modele;
    json!({
        "version": 1,
        "modele": { "id": modele.id, "code": modele.code, "nom": modele.nom, "dessin": modele.dessin, "version": c.version },
        "article": { "id": c.article.id, "code": c.article.code, "designation": c.article.designation, "unite": c.article.unite },
        "date": c.date,
        "saisie": c.saisie,
        "reponses": reponses_json(c.racine, c.langue),
        "sousProduits": sous_produits_json(c.racine, c.langue),
        "options": c.prix.options,
        "composantsRetires": c.retires,
        "ajouts": c.prix.ajouts,
        "eco": c.prix.eco,
        "prixUnitaire": c.prix.prix_unitaire,
        // « Sur demande » : le prix ci-dessus ne vaut rien (audit de l'assistant).
        "surDemande": c.prix.sur_demande,
        "coutUnitaire": c.prix.cout_unitaire,
        "ecoContribution": c.prix.eco_contribution,
        "delaiJours": c.delai,
        "texte": c.texte,
        "description": c.description,
        "descriptionFabrication": description_fabrication(c.racine, c.langue),
        "nomenclature": c.nomenclature,
        "dessin": c.dessin,
        "photo": c.photo,
        "fichiers": c.fichiers,
        "variantes": c.variantes,
        // Code de configuration (étape U5) ; imprimé sous la ligne si le modèle le demande.
        "code": c.code,
        "codeImprime": modele.imprimer_code && c.code.is_some(),
    })
}

/// Ce qu'une évaluation lit dans la base, une fois : le modèle de l'article, le catalogue à la
/// date de la vente, l'article et le contexte de ses formules (client, liste de prix, quantité).
pub(crate) struct Preparation {
    pub modele: ModeleCharge,
    pub catalogue: Catalogue,
    pub base: crate::catalogue::tarification::ContexteTarif,
    pub article: ArticleConfigure,
    pub contexte_prix: ContextePrix,
    pub date: String,
    /// Millièmes.
    pub quantite: i64,
    /// Barèmes des réponses figés par la version publiée ; vide : ceux de la base.
    pub baremes_reponses: Option<HashMap<i64, crate::catalogue::tarification::Bareme>>,
    pub version: Option<VersionEtat>,
}

impl Preparation {
    /// La configuration évaluée avec cette saisie, en mémoire (aucun accès à la base).
    pub fn racine(&self, saisie: SaisieConfiguration) -> Noeud<'_> {
        let mut racine = Noeud::nouveau(&self.modele, &self.catalogue, String::new(), String::new(), Some(self.article.id), saisie, self.base.clone());
        racine.evaluer();
        racine
    }
}

/// Réponses dont l'article a été archivé ou supprimé depuis la publication : plus proposées,
/// comme en direct.
fn retirer_archivees(conn: &Connection, catalogue: &Catalogue, modele: &mut ModeleCharge) -> Resultat<()> {
    let archives: std::collections::HashSet<i64> =
        conn.prepare("SELECT id FROM articles WHERE statut = 'archive'")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    fn retirer(m: &mut ModeleCharge, garder: &dyn Fn(i64) -> bool) {
        for q in &mut m.questions {
            q.reponses.retain(|r| r.article_id.is_none_or(garder));
        }
        for sp in &mut m.sous_produits {
            retirer(&mut sp.modele, garder);
        }
    }
    retirer(modele, &|a| !archives.contains(&a) && catalogue.infos(a).is_some());
    Ok(())
}

pub(crate) fn preparer(conn: &Connection, demande: &DemandeConfiguration) -> Resultat<Preparation> {
    let modele_id = modele::modele_de(conn, demande.article_id)?;
    let contexte_prix = ContextePrix { client_id: demande.client_id, tarif_id: demande.tarif_id, date: demande.date.clone() };
    let date = prix_catalogue::date_de(conn, &contexte_prix)?;
    let mut catalogue = Catalogue::charger_au(conn, &date)?;
    // Version publiée en vigueur à la date (étape U2), sauf pour le brouillon.
    let publiee = match (demande.brouillon, demande.version_id) {
        (true, _) => None,
        (false, Some(v)) => Some(
            publication::version_pour(conn, v, demande.article_id)?
                .ok_or_else(|| AppError::validation("version", tr!("Cet article n'est pas dans cette version du modèle.")))?,
        ),
        (false, None) => publication::version_en_vigueur(conn, modele_id, demande.article_id, &date)?,
    };
    let (modele, baremes_reponses, version) = match publiee {
        None => (modele::charger(conn, modele_id, Some(demande.article_id), true)?, None, None),
        Some(v) => {
            let (nom, actif): (String, bool) = conn.query_row("SELECT nom, actif FROM modeles_configuration WHERE id = ?1", [modele_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            if !actif {
                return Err(AppError::validation("modele", tr!("Le modèle de configuration « {modele} » est désactivé.", modele = nom)));
            }
            let mut i = v.instantane;
            catalogue.remplacer_baremes(demande.article_id, std::mem::take(&mut i.baremes_article));
            retirer_archivees(conn, &catalogue, &mut i.modele)?;
            let baremes = i.baremes_reponses.into_iter().map(|b| (b.id, b)).collect();
            (i.modele, Some(baremes), Some(VersionEtat { numero: v.numero, date_effet: v.date_effet }))
        }
    };
    modele::controler_sous_produits(&modele.nom, modele::sous_produits_au_plus(&modele))?;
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
    Ok(Preparation { modele, catalogue, base, article, contexte_prix, date, quantite, baremes_reponses, version })
}

/// Évalue une configuration : tout ce que l'écran affiche.
pub fn evaluer(conn: &Connection, demande: &DemandeConfiguration) -> Resultat<EtatConfiguration> {
    let preparation = preparer(conn, demande)?;
    let Preparation { modele, catalogue, article, contexte_prix, date, quantite, .. } = &preparation;
    let (modele, catalogue, quantite) = (modele, catalogue, *quantite);
    let racine = preparation.racine(demande.saisie.clone());
    // Langue du document : celle demandée, sinon celle du client, sinon le français.
    let langue = match (demande.langue, demande.client_id) {
        (Some(l), _) => l,
        (None, Some(c)) => conn.query_row("SELECT langue FROM clients WHERE id = ?1", [c], |r| r.get(0)).optional()?.unwrap_or_default(),
        (None, None) => Langue::Fr,
    };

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
            None => erreurs.push((chemin, tr!("Fichier joint introuvable : joignez-le à nouveau."))),
        }
    }
    racine.remarques(&mut notices, &mut anomalies, &mut blocages);
    racine.messages(&mut blocages, &mut avertissements, &mut anomalies);

    let baremes = match &preparation.baremes_reponses {
        Some(b) => b.clone(),
        None => {
            let mut ids = Vec::new();
            prix::ids_baremes(modele, &mut ids);
            crate::catalogue::tarification::charger_ids(conn, &ids)?
        }
    };
    let sources = Sources { conn, baremes };
    let mut chiffrage = prix::chiffrer(&racine, &sources)?;
    anomalies.extend(prix::plancher(&mut chiffrage));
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
        Some(t) => texte::rendre(t, &racine, langue).unwrap_or_else(|e| {
            anomalies.push(tr!("Texte du devis : {erreur}", erreur = e));
            article.designation.clone()
        }),
    };
    let description = description(&racine, langue);
    let (dessin, dessin_absent) = match modele.dessin {
        TypeDessin::Aucun => (None, None),
        TypeDessin::Menuiserie => match dessin::menuiserie(&racine) {
            Ok(d) => (Some(d), None),
            Err(m) => (None, Some(m)),
        },
    };
    let photo = match modele.dessin {
        TypeDessin::Aucun => photo_principale(conn, demande.article_id)?,
        TypeDessin::Menuiserie => None,
    };

    // Meilleur prix pour le client : le prix configuré remplace le prix de base.
    let regles_actives = regles::lister(conn, true)?;
    let propose = if chiffrage.sur_demande {
        None
    } else {
        let base = BaseConfiguree {
            prix: Some(chiffrage.prix),
            eco_contribution: chiffrage.eco_contribution,
            reponses: racine.a_plat(),
            libelles: racine.libelles.clone(),
        };
        Some(prix_catalogue::detailler_configure(conn, &catalogue, &regles_actives, demande.article_id, &contexte_prix, quantite, &date, &base)?)
    };
    // Variantes (étape U4) : chiffrées à part, avec leurs écarts face à la configuration retenue.
    let reference = variantes::Reference {
        prix: (!chiffrage.sur_demande).then_some(chiffrage.prix),
        prix_client: propose.as_ref().map(|p| p.propose.prix_net),
        delai: chiffrage.delai_jours,
        complement: if demande.saisie.variantes.is_empty() {
            variantes::Complement::default()
        } else {
            variantes::complement(conn, &preparation, &regles_actives, &chiffrage)?
        },
        ajouts: chiffrage.ajouts.iter().map(|a| (a.article_id, a.quantite)).collect(),
        eco: chiffrage.eco_contribution,
        avertissements: chiffrage.avertissements.clone(),
    };
    let variantes = variantes::evaluer(conn, &preparation, &sources, &regles_actives, &demande.saisie, &reference)?;

    // Code de configuration (étape U5), écrit par le gabarit du modèle.
    let (code, code_absent) = match modele.gabarit_code.as_deref().filter(|g| !g.trim().is_empty()) {
        None => (None, None),
        Some(g) => match code::rendre(g, &racine, &article.code) {
            Ok(c) => (Some(c), None),
            Err(m) => (None, Some(m)),
        },
    };

    // Noms lisibles des propriétés et variables : seulement si une réponse est grisée.
    let lexique = if explication::a_des_grisees(&racine) { Lexique::charger(conn)? } else { Lexique::default() };
    let etapes = etapes(&racine, &Affichage { erreurs: &erreurs, surcouts: &chiffrage.surcouts, lexique: &lexique });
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
        photo,
        fichiers: &joints,
        version: preparation.version.as_ref(),
        variantes: &variantes,
        code: code.as_deref(),
        langue,
    });
    let complet = erreurs.is_empty() && blocages.is_empty();
    Ok(EtatConfiguration {
        modele: ModeleEtat { id: modele.id, code: modele.code.clone(), nom: modele.nom.clone(), dessin: modele.dessin },
        article: article.clone(),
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
        photo,
        complet,
        configuration,
        version: preparation.version.clone(),
        brouillon: demande.brouillon,
        variantes,
        code,
        code_absent,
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
    /// Version publiée en vigueur aujourd'hui ; vide : jamais publié (en direct) (étape U2).
    pub version: Option<i64>,
}

/// Photo principale d'un article : une image embarquée (pas un lien), la seule qu'il a.
pub fn photo_principale(conn: &Connection, article_id: i64) -> Resultat<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT m.id FROM articles_medias am JOIN medias m ON m.id = am.media_id
              WHERE am.article_id = ?1 AND am.role = 'principal' AND m.type = 'image' AND m.contenu IS NOT NULL",
            [article_id],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn lister(conn: &Connection) -> Resultat<Vec<ProduitConfigurable>> {
    let versions = publication::versions_du_jour(conn)?;
    let mut liste: Vec<ProduitConfigurable> = conn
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
                version: None,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    for p in &mut liste {
        p.version = versions.get(&p.article_id).copied();
    }
    Ok(liste)
}
