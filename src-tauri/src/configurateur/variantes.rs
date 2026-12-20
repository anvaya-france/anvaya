//! Variantes d'une configuration (étape U4) : d'autres réponses proposées au client, chiffrées
//! à part et jamais comptées dans le prix retenu. Chaque variante est évaluée en mémoire sur la
//! même préparation que la configuration retenue (même version publiée, même client, même date)
//! ; « Retenir » une variante l'échange avec la configuration retenue (écran). Règles :
//! docs/configurateur.md.

use rusqlite::Connection;
use rust_decimal::Decimal;
use serde::Serialize;
use serde_json::Value as Json;

use super::deblocage::noeud_au;
use super::etat::{SaisieConfiguration, VarianteSaisie};
use super::modele::Question;
use super::prix::{self, Sources};
use super::Preparation;
use crate::catalogue::prix::{self as prix_catalogue, BaseConfiguree};
use crate::catalogue::regles::RegleDePrix;
use crate::error::Resultat;
use crate::tr;
use crate::expression::evaluation::Valeur;

/// Variantes évaluées au plus par configuration.
pub const VARIANTES_MAX: usize = 5;

/// Une variante chiffrée.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VarianteEtat {
    pub nom: String,
    /// Les réponses qui changent, lisibles : « Vitrage : Triple vitrage ».
    pub changements: Vec<String>,
    /// Prix catalogue HT unitaire de la variante, et son écart avec la configuration retenue ;
    /// vides si l'une ou l'autre est « sur demande ».
    pub prix_unitaire: Option<i64>,
    pub ecart_catalogue: Option<i64>,
    /// Prix net HT unitaire pour le client, et son écart ; vides si l'un est sur demande.
    pub prix_client: Option<i64>,
    pub ecart_client: Option<i64>,
    pub delai_jours: i64,
    pub ecart_delai: i64,
    /// Faux : une réponse demandée n'est pas possible, ou la configuration n'est pas complète.
    pub possible: bool,
    pub motif: Option<String>,
}

/// Ce que la configuration retenue coûte : la référence des écarts (prix vide : « sur demande »,
/// pas d'écart).
pub struct Reference {
    pub prix: Option<i64>,
    pub prix_client: Option<i64>,
    pub delai: i64,
    /// Ce qui s'ajoute au prix du produit sur le devis, par unité : articles ajoutés par les
    /// règles (pose…) et éco-contribution ; au prix catalogue, puis au prix du client.
    pub complement: Complement,
    /// Les articles ajoutés (article, quantité) et l'éco de la configuration retenue : une
    /// variante qui ne les change pas reprend son complément sans le recalculer.
    pub ajouts: Vec<(i64, i64)>,
    pub eco: i64,
    /// Avertissements de prix de la configuration retenue : une variante n'est « à vérifier »
    /// que pour les siens.
    pub avertissements: Vec<String>,
}

/// Articles ajoutés par les règles et éco-contribution d'une configuration, par unité du
/// produit (1/10 000 €) : ils font partie de ce que la variante change sur le devis (audit :
/// « Sans pose » s'imprimait « même prix »).
#[derive(Debug, Clone, Copy, Default)]
pub struct Complement {
    pub catalogue: i64,
    pub client: i64,
}

/// Le complément d'un chiffrage : chaque article ajouté au prix proposé au client pour sa
/// quantité sur la ligne, ramené à une unité du produit ; l'éco-contribution telle quelle.
pub(crate) fn complement(conn: &Connection, p: &Preparation, regles: &[RegleDePrix], c: &prix::Chiffrage) -> Resultat<Complement> {
    let mut total = Complement { catalogue: c.eco_contribution, client: c.eco_contribution };
    for a in &c.ajouts {
        let par_unite = |prix: i64| (i128::from(prix) * i128::from(a.quantite) / 1000).clamp(i64::MIN as i128, i64::MAX as i128) as i64;
        total.catalogue = total.catalogue.saturating_add(par_unite(a.prix_unitaire));
        let quantite = (i128::from(a.quantite) * i128::from(p.quantite.max(1)) / 1000).clamp(1, i64::MAX as i128) as i64;
        let propose = prix_catalogue::detailler_avec(conn, &p.catalogue, regles, a.article_id, &p.contexte_prix, quantite, &p.date)?.propose;
        total.client = total.client.saturating_add(par_unite(propose.prix_net));
    }
    Ok(total)
}

/// Valeur demandée, écrite pour le client : libellé de la réponse, nombre et unité, oui/non.
fn valeur_demandee(q: &Question, v: &Json) -> String {
    let libelle = |c: &str| q.reponse(c).map_or_else(|| c.to_string(), |r| r.libelle.clone());
    match v {
        Json::Null => tr!(sens = "accord avec « réponse »"; "aucune"),
        Json::String(c) if q.type_question.est_choix() => libelle(c),
        Json::Array(l) => {
            let codes: Vec<String> = l.iter().filter_map(Json::as_str).map(libelle).collect();
            if codes.is_empty() {
                tr!(sens = "accord avec « réponse »"; "aucune")
            } else {
                codes.join(", ")
            }
        }
        Json::Bool(b) => if *b { tr!("oui") } else { tr!("non") },
        Json::Number(n) => {
            let unite = q.unite.as_deref().map(|u| format!(" {u}")).unwrap_or_default();
            format!("{}{unite}", n.to_string().parse::<Decimal>().map(|d| crate::commun::format::nombre(crate::i18n::langue_interface(), d)).unwrap_or_else(|_| n.to_string()))
        }
        Json::String(t) => t.clone(),
        Json::Object(o) => o.get("nom").and_then(Json::as_str).unwrap_or_default().to_string(),
    }
}

/// La réponse obtenue est-elle celle demandée ? (une réponse grisée est remplacée par le moteur)
fn obtenue(q: &Question, demandee: &Json, obtenue: Option<&Valeur>) -> bool {
    match (demandee, obtenue) {
        (Json::Null, None | Some(Valeur::Null)) => true,
        // Un oui/non sans réponse vaut « non » (décision du 2026-12-15) : une variante gardée
        // avant ne devient pas « impossible » pour autant (audit).
        (Json::Null, Some(Valeur::Booleen(false))) if q.type_question == super::modele::TypeQuestion::Booleen => true,
        (Json::String(c), Some(Valeur::Texte(t))) if q.type_question.est_choix() => c.eq_ignore_ascii_case(t),
        (Json::Array(l), Some(Valeur::Liste(o))) => {
            let mut a: Vec<String> = l.iter().filter_map(Json::as_str).map(str::to_lowercase).collect();
            let mut b: Vec<String> = o.iter().map(|x| x.to_lowercase()).collect();
            a.sort();
            b.sort();
            a == b
        }
        (Json::Array(l), None) => l.is_empty(),
        (Json::Number(n), Some(Valeur::Nombre(d))) => n.to_string().parse::<Decimal>().is_ok_and(|x| x == *d),
        (Json::String(t), Some(Valeur::Nombre(d))) => super::etat::decimal(t).is_some_and(|x| x == *d),
        (Json::Bool(b), Some(Valeur::Booleen(o))) => b == o,
        // Texte, date, couleur : la valeur telle quelle.
        (Json::String(t), Some(Valeur::Texte(o))) => t.trim() == o,
        _ => false,
    }
}

/// Libellé d'une question depuis son chemin (« Vantail 2 · Ouverture ») ; le chemin à défaut.
fn libelle_de(racine: &super::etat::Noeud<'_>, chemin: &str) -> String {
    let (noeud, code) = chemin.rsplit_once('.').unwrap_or(("", chemin));
    noeud_au(racine, noeud)
        .and_then(|n| n.modele.question(code).map(|q| if n.libelle.is_empty() { q.libelle.clone() } else { format!("{} · {}", n.libelle, q.libelle) }))
        .unwrap_or_else(|| chemin.to_string())
}

/// Chiffre chaque variante de la saisie (au plus `VARIANTES_MAX`).
pub fn evaluer(
    conn: &Connection,
    p: &Preparation,
    sources: &Sources,
    regles: &[RegleDePrix],
    saisie: &SaisieConfiguration,
    reference: &Reference,
) -> Resultat<Vec<VarianteEtat>> {
    saisie.variantes.iter().take(VARIANTES_MAX).map(|v| une(conn, p, sources, regles, saisie, v, reference)).collect()
}

fn une(
    conn: &Connection,
    p: &Preparation,
    sources: &Sources,
    regles: &[RegleDePrix],
    retenue: &SaisieConfiguration,
    v: &VarianteSaisie,
    reference: &Reference,
) -> Resultat<VarianteEtat> {
    let mut saisie = SaisieConfiguration { variantes: Vec::new(), ..retenue.clone() };
    for (chemin, valeur) in &v.reponses {
        saisie = saisie.avec_reponse(chemin, valeur.clone());
    }
    let racine = p.racine(saisie);
    let (mut erreurs, mut anomalies, mut blocages, mut avertissements, mut notices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    racine.valider(&mut erreurs, &mut anomalies);
    racine.remarques(&mut notices, &mut anomalies, &mut blocages);
    racine.messages(&mut blocages, &mut avertissements, &mut anomalies);

    // Les changements, lisibles ; une réponse demandée mais refusée rend la variante impossible.
    // Dans l'ordre de l'assistant : le produit, puis ses sous-produits ; les questions par étape.
    let mut demandees: Vec<(&String, &Json)> = v.reponses.iter().collect();
    demandees.sort_by_cached_key(|(chemin, _)| {
        let (noeud, code) = chemin.rsplit_once('.').unwrap_or(("", chemin));
        let rang = noeud_au(&racine, noeud).and_then(|n| n.modele.questions.iter().position(|q| q.code == code));
        (noeud.to_string(), rang.unwrap_or(usize::MAX))
    });
    let mut changements = Vec::new();
    let mut refusee: Option<String> = None;
    for (chemin, valeur) in demandees {
        let (noeud, code) = chemin.rsplit_once('.').unwrap_or(("", chemin));
        let Some(n) = noeud_au(&racine, noeud) else {
            refusee.get_or_insert_with(|| tr!("« {chemin} » n'existe pas dans cette configuration.", chemin = chemin));
            continue;
        };
        let Some(q) = n.modele.question(code) else {
            refusee.get_or_insert_with(|| tr!("« {code} » n'est pas une question de ce modèle.", code = code));
            continue;
        };
        let prefixe = if n.libelle.is_empty() { String::new() } else { format!("{} · ", n.libelle) };
        // « Vantail 2 · Ouverture » : la question, précédée de son sous-produit.
        let question = format!("{prefixe}{}", q.libelle);
        // Un fichier joint ne se propose pas en variante : il se joint à la configuration
        // (audit : la variante restait impossible, et « Retenir » perdait le fichier).
        if q.type_question == super::modele::TypeQuestion::Fichier {
            changements.push(tr!("{question} : fichier", question = question));
            refusee.get_or_insert_with(|| tr!("« {question} » : un fichier joint ne se propose pas en variante.", question = q.libelle));
            continue;
        }
        let ecrite = valeur_demandee(q, valeur);
        changements.push(tr!("{question} : {valeur}", question = question, valeur = ecrite));
        if !n.visibles.contains(code) {
            refusee.get_or_insert_with(|| tr!("« {question} » n'est pas posée avec ces choix.", question = q.libelle));
        } else if let Some((_, message)) = erreurs.iter().find(|(c, _)| c == chemin) {
            refusee.get_or_insert_with(|| tr!("{question} : {message}", question = question, message = message));
        } else if !obtenue(q, valeur, n.valeurs.get(code)) {
            refusee.get_or_insert_with(|| tr!("« {reponse} » n'est pas possible pour « {question} » avec ces choix.", reponse = ecrite, question = q.libelle));
        }
    }

    let mut c = prix::chiffrer(&racine, sources)?;
    // Un prix qui demande vérification (article « sur demande » compté 0 €, formule qui
    // échoue, prix négatif ramené à 0…) : la variante n'est pas proposée avec ce prix (audit).
    // Seulement ce que la variante apporte : un avertissement que la configuration retenue a
    // aussi ne change pas l'écart (audit : toutes les variantes devenaient impossibles).
    let a_verifier = prix::plancher(&mut c).or_else(|| c.avertissements.iter().find(|a| !reference.avertissements.contains(a)).cloned());
    let ajouts: Vec<(i64, i64)> = c.ajouts.iter().map(|a| (a.article_id, a.quantite)).collect();
    let complement = if ajouts == reference.ajouts && c.eco_contribution == reference.eco {
        reference.complement
    } else {
        complement(conn, p, regles, &c)?
    };
    let prix_client = if c.sur_demande {
        None
    } else {
        let base = BaseConfiguree { prix: Some(c.prix), eco_contribution: c.eco_contribution, reponses: racine.a_plat(), libelles: racine.libelles.clone() };
        Some(prix_catalogue::detailler_configure(conn, &p.catalogue, regles, p.article.id, &p.contexte_prix, p.quantite, &p.date, &base)?.propose.prix_net)
    };
    let motif = refusee
        .or_else(|| blocages.first().cloned())
        .or_else(|| erreurs.first().map(|(chemin, message)| tr!("{question} : {message}", question = libelle_de(&racine, chemin), message = message)))
        .or_else(|| c.sur_demande.then(|| tr!("Prix sur demande.")))
        .or_else(|| a_verifier.map(|m| tr!("Prix à vérifier : {message}", message = m)));
    let r = reference.complement;
    Ok(VarianteEtat {
        nom: v.nom.trim().to_string(),
        changements,
        prix_unitaire: (!c.sur_demande).then_some(c.prix),
        ecart_catalogue: reference.prix.filter(|_| !c.sur_demande).map(|x| c.prix.saturating_add(complement.catalogue).saturating_sub(x.saturating_add(r.catalogue))),
        ecart_client: prix_client.zip(reference.prix_client).map(|(a, b)| a.saturating_add(complement.client).saturating_sub(b.saturating_add(r.client))),
        prix_client,
        delai_jours: c.delai_jours,
        ecart_delai: c.delai_jours - reference.delai,
        possible: motif.is_none(),
        motif,
    })
}

/// Une variante qui change une seule question à choix vers une réponse : nommée d'après elle.
#[cfg(test)]
pub fn d_une_reponse(nom: &str, chemin: &str, valeur: Json) -> VarianteSaisie {
    VarianteSaisie { nom: nom.into(), reponses: std::iter::once((chemin.to_string(), valeur)).collect() }
}
