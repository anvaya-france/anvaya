//! Dessin d'un produit configuré (étape C6) : les données d'une menuiserie (cadre, vantaux,
//! imposte, allège, ouvertures, croisillons, couleurs, poignée), lues dans des variables aux
//! noms réservés ; l'écran trace le dessin à l'échelle. Noms : docs/configurateur.md.
//!
//! Aussi le visuel de chaque réponse (vignette) : image, symbole d'ouverture, nombre de
//! vantaux ou couleur, d'après les variables qu'elle fixe.

use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};

use super::etat::{decimal, Noeud};
use super::modele::Reponse;
use crate::expression::evaluation::{Contexte, Valeur};
use crate::tr;

/// Ouvertures dessinées ; g / d : paumelles à gauche / à droite, vu de l'intérieur.
pub const OUVERTURES: &[&str] =
    &["fixe", "francaise_g", "francaise_d", "oscillo_g", "oscillo_d", "soufflet", "basculant", "coulissant_g", "coulissant_d"];
pub const REMPLISSAGES: &[&str] = &["vitrage", "depoli", "panneau"];
/// Emplacement des vantaux.
pub const EMPLACEMENT_VANTAUX: &str = "vantaux";

// Deserialize : relu depuis la copie de configuration d'une ligne pour l'impression (C7b).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Zone {
    /// mm.
    pub hauteur: f64,
    pub ouverture: String,
    pub remplissage: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vantail {
    /// mm.
    pub largeur: f64,
    pub ouverture: String,
    pub remplissage: String,
    /// Croisillons : barres horizontales et verticales.
    pub croisillons_h: u32,
    pub croisillons_v: u32,
    /// Chemin du sous-produit (« vantaux[2] ») : cliquer sur le vantail ouvre ses questions.
    pub chemin: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dessin {
    pub largeur: f64,
    pub hauteur: f64,
    pub couleur_interieure: String,
    pub couleur_exterieure: String,
    pub imposte: Option<Zone>,
    pub allege: Option<Zone>,
    pub vantaux: Vec<Vantail>,
    /// standard, cle, aucune.
    pub poignee: String,
}

/// Visuel d'une réponse dans sa vignette.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "genre", rename_all = "camelCase")]
pub enum Visuel {
    Image {
        #[serde(rename = "mediaId")]
        media_id: i64,
    },
    Ouverture { ouverture: String },
    Vantaux { nombre: u32 },
    Couleur { couleur: String },
}

const COULEUR_DEFAUT: &str = "#e4d3b5";

fn texte(v: Valeur) -> Option<String> {
    match v {
        Valeur::Texte(t) if !t.trim().is_empty() => Some(t.trim().to_lowercase()),
        _ => None,
    }
}

fn nombre(v: Valeur) -> Option<f64> {
    match v {
        Valeur::Nombre(n) => n.to_f64(),
        Valeur::Texte(t) => decimal(&t).and_then(|d| d.to_f64()),
        _ => None,
    }
}

fn couleur(t: Option<String>) -> Option<String> {
    t.filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit()))
}

fn ouverture(t: Option<String>) -> String {
    t.filter(|o| OUVERTURES.contains(&o.as_str())).unwrap_or_else(|| "fixe".into())
}

fn remplissage(t: Option<String>, defaut: &str) -> String {
    t.filter(|r| REMPLISSAGES.contains(&r.as_str())).unwrap_or_else(|| defaut.into())
}

/// Dessin de menuiserie du produit ; `Err` : ce qui manque pour le tracer.
pub fn menuiserie(n: &Noeud) -> Result<Dessin, String> {
    let largeur = nombre(n.valeur("largeur")).filter(|l| *l > 0.0);
    let hauteur = nombre(n.valeur("hauteur")).filter(|h| *h > 0.0);
    let (Some(largeur), Some(hauteur)) = (largeur, hauteur) else {
        return Err(tr!("Indiquez la largeur et la hauteur pour voir le dessin."));
    };
    let interieure = couleur(texte(n.valeur("dessin_couleur_int"))).or_else(|| couleur(texte(n.valeur("dessin_couleur"))));
    let exterieure = couleur(texte(n.valeur("dessin_couleur_ext"))).or_else(|| interieure.clone());
    let remplissage_produit = remplissage(texte(n.valeur("dessin_remplissage")), "vitrage");
    let croisillons = |n: &Noeud, cle: &str| nombre(n.valeur(cle)).map_or(0, |x| x.clamp(0.0, 10.0) as u32);
    let zone = |hauteur_cle: &str, ouverture_cle: &str, remplissage_cle: &str, defaut: &str| {
        nombre(n.valeur(hauteur_cle)).filter(|h| *h > 0.0 && *h < hauteur).map(|h| Zone {
            hauteur: h,
            ouverture: ouverture(texte(n.valeur(ouverture_cle))),
            remplissage: remplissage(texte(n.valeur(remplissage_cle)), defaut),
        })
    };
    let imposte = zone("dessin_imposte_hauteur", "dessin_imposte_ouverture", "dessin_imposte_remplissage", &remplissage_produit);
    let allege = zone("dessin_allege_hauteur", "dessin_allege_ouverture", "dessin_allege_remplissage", "panneau");

    let rang = n.modele.sous_produits.iter().position(|s| s.code == EMPLACEMENT_VANTAUX);
    let mut vantaux: Vec<Vantail> = match rang.and_then(|r| n.enfants.get(r)).filter(|l| !l.is_empty()) {
        Some(liste) => liste
            .iter()
            .map(|e| Vantail {
                largeur: nombre(e.valeur("dessin_largeur_vantail")).filter(|l| *l > 0.0).unwrap_or(0.0),
                ouverture: ouverture(texte(e.valeur("dessin_ouverture"))),
                remplissage: remplissage(texte(e.valeur("dessin_remplissage")), &remplissage_produit),
                croisillons_h: croisillons(e, "dessin_croisillons_h").max(croisillons(n, "dessin_croisillons_h")),
                croisillons_v: croisillons(e, "dessin_croisillons_v").max(croisillons(n, "dessin_croisillons_v")),
                chemin: Some(e.chemin.clone()),
            })
            .collect(),
        None => {
            let nombre_vantaux = nombre(n.valeur("dessin_vantaux")).map_or(1, |x| x.clamp(1.0, 8.0) as usize);
            (0..nombre_vantaux)
                .map(|_| Vantail {
                    largeur: 0.0,
                    ouverture: ouverture(texte(n.valeur("dessin_ouverture"))),
                    remplissage: remplissage_produit.clone(),
                    croisillons_h: croisillons(n, "dessin_croisillons_h"),
                    croisillons_v: croisillons(n, "dessin_croisillons_v"),
                    chemin: None,
                })
                .collect()
        }
    };
    // Largeurs : celles données, le reste partagé à parts égales.
    let donnees: f64 = vantaux.iter().map(|v| v.largeur).sum();
    let sans = vantaux.iter().filter(|v| v.largeur == 0.0).count();
    if sans > 0 {
        let part = ((largeur - donnees) / sans as f64).max(0.0);
        for v in vantaux.iter_mut().filter(|v| v.largeur == 0.0) {
            v.largeur = part;
        }
    }
    let poignee = texte(n.valeur("dessin_poignee")).filter(|p| ["standard", "cle", "aucune"].contains(&p.as_str())).unwrap_or_else(|| "standard".into());
    Ok(Dessin {
        largeur,
        hauteur,
        couleur_interieure: interieure.clone().unwrap_or_else(|| COULEUR_DEFAUT.into()),
        couleur_exterieure: exterieure.or(interieure).unwrap_or_else(|| COULEUR_DEFAUT.into()),
        imposte,
        allege,
        vantaux,
        poignee,
    })
}

/// Visuel d'une réponse : son image, sinon ce que fixent ses variables de dessin.
pub fn visuel(r: &Reponse) -> Option<Visuel> {
    if let Some(media_id) = r.media_id {
        return Some(Visuel::Image { media_id });
    }
    let valeur = |cle: &str| r.variables.iter().find(|(c, _)| c == cle).map(|(_, v)| v.trim().to_lowercase());
    if let Some(o) = valeur("dessin_ouverture").filter(|o| OUVERTURES.contains(&o.as_str())) {
        return Some(Visuel::Ouverture { ouverture: o });
    }
    if let Some(n) = valeur("dessin_vantaux").and_then(|v| decimal(&v)).and_then(|d| d.to_u32()).filter(|n| (1..=8).contains(n)) {
        return Some(Visuel::Vantaux { nombre: n });
    }
    ["dessin_couleur_ext", "dessin_couleur_int", "dessin_couleur", "couleur"]
        .iter()
        .find_map(|c| couleur(valeur(c)))
        .map(|couleur| Visuel::Couleur { couleur })
}
