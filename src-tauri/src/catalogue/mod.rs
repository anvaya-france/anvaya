//! Catalogue (Bibliothèque) : unités, familles, articles et ouvrages, prix particuliers,
//! prix fournisseurs, remises clients, proposition de prix et catalogue d'exemple.

pub mod articles_fournisseurs;
pub mod calcul;
pub mod catalogues;
pub mod commands;
pub mod depart;
pub mod eco;
pub mod evaluation;
pub mod exemple;
pub mod familles;
pub mod heritage;
pub mod import;
pub mod medias;
pub mod model;
pub mod operations_prix;
pub mod prix;
pub mod proprietes;
pub mod regles;
pub mod remises;
pub mod tarification;
pub mod tarif_fournisseur;
pub(crate) mod repo;
pub mod unites;
pub(crate) mod validation;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_operations_prix;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::commun::saisie::texte_sql;
use crate::error::Resultat;

/// Nature d'un article : elle décide des comptes par défaut et de ce qui est permis
/// (seul un ouvrage a une composition ; son coût est calculé).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nature {
    #[default]
    Fourniture,
    Produit,
    MainOeuvre,
    Prestation,
    SousTraitance,
    Ouvrage,
}

impl Nature {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fourniture => "fourniture",
            Self::Produit => "produit",
            Self::MainOeuvre => "main_oeuvre",
            Self::Prestation => "prestation",
            Self::SousTraitance => "sous_traitance",
            Self::Ouvrage => "ouvrage",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "fourniture" => Self::Fourniture,
            "produit" => Self::Produit,
            "main_oeuvre" => Self::MainOeuvre,
            "prestation" => Self::Prestation,
            "sous_traitance" => Self::SousTraitance,
            "ouvrage" => Self::Ouvrage,
            _ => return None,
        })
    }

    /// Compte de vente par défaut (clé de `comptes_defaut`).
    pub fn cle_compte_vente(self) -> &'static str {
        match self {
            Self::Fourniture => "vente_marchandises",
            Self::Produit => "vente_produits",
            Self::Prestation => "vente_services",
            Self::MainOeuvre | Self::SousTraitance | Self::Ouvrage => "travaux",
        }
    }

    /// Compte d'achat par défaut, pour ce qui s'achète.
    pub fn cle_compte_achat(self) -> Option<&'static str> {
        match self {
            Self::Fourniture => Some("achats_matieres"),
            Self::SousTraitance => Some("sous_traitance"),
            _ => None,
        }
    }
}
texte_sql!(Nature);

/// Calcul du prix de vente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModePrix {
    /// Prix de vente saisi.
    #[default]
    Fixe,
    /// Prix de revient × coefficient.
    Coefficient,
    /// Somme des prix de vente des composants (ouvrages).
    Composants,
}

impl ModePrix {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fixe => "fixe",
            Self::Coefficient => "coefficient",
            Self::Composants => "composants",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "fixe" => Self::Fixe,
            "coefficient" => Self::Coefficient,
            "composants" => Self::Composants,
            _ => return None,
        })
    }
}
texte_sql!(ModePrix);

/// Cycle de vie d'un article : un brouillon n'est pas encore proposé dans les documents,
/// un article archivé ne l'est plus (il reste lisible dans les documents existants).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Statut {
    Brouillon,
    #[default]
    Actif,
    Archive,
}

impl Statut {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Brouillon => "brouillon",
            Self::Actif => "actif",
            Self::Archive => "archive",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "brouillon" => Self::Brouillon,
            "actif" => Self::Actif,
            "archive" => Self::Archive,
            _ => return None,
        })
    }

    /// Pourquoi l'article ne peut pas être ajouté à un document ou à une composition (phrase
    /// entière ; `None` : l'article est utilisable).
    pub fn refus(self) -> Option<String> {
        match self {
            Self::Actif => None,
            Self::Brouillon => Some(crate::tr!("Cet article est en brouillon.")),
            Self::Archive => Some(crate::tr!("Cet article est archivé.")),
        }
    }
}
texte_sql!(Statut);

/// Identifiant du catalogue propre (« Mes articles »), créé par la migration 0012.
pub fn catalogue_propre(conn: &Connection) -> Resultat<i64> {
    Ok(conn.query_row("SELECT id FROM catalogues WHERE type = 'propre'", [], |r| r.get(0))?)
}

/// Nom du catalogue fournisseur d'un article ; vide pour un article du catalogue propre.
pub fn catalogue_fournisseur_de(conn: &Connection, article_id: i64) -> Resultat<Option<String>> {
    use rusqlite::OptionalExtension;
    Ok(conn
        .query_row(
            "SELECT c.nom FROM articles a JOIN catalogues c ON c.id = a.catalogue_id WHERE a.id = ?1 AND c.type = 'fournisseur'",
            [article_id],
            |r| r.get(0),
        )
        .optional()?)
}

/// Un article d'un catalogue fournisseur est en lecture seule : il se met à jour par l'import.
pub fn refuser_article_fournisseur(conn: &Connection, article_id: i64, champ: &str) -> Resultat<()> {
    match catalogue_fournisseur_de(conn, article_id)? {
        Some(nom) => Err(crate::error::AppError::validation(
            champ,
            crate::tr!("Cet article appartient au catalogue fournisseur « {nom} » : il est en lecture seule et se met à jour par l'import.", nom = nom),
        )),
        None => Ok(()),
    }
}

/// La famille appartient-elle au catalogue propre (« Mes articles ») ?
pub fn famille_propre(conn: &Connection, famille_id: i64) -> Resultat<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM familles_articles WHERE id = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre'))",
        [famille_id],
        |r| r.get(0),
    )?)
}

/// Mode de prix tel que l'écran le connaît, lu depuis la base : un article « somme des
/// composants » (prix_compose) donne `composants`, sinon son mode (fixe ou coefficient).
/// `alias` : alias SQL de la table articles (ex. « a. »), ou vide.
pub fn mode_prix_sql(alias: &str) -> String {
    format!("CASE WHEN {alias}prix_compose = 'somme_composants' THEN 'composants' ELSE {alias}mode_prix END") // i18n-ignorer : SQL
}

impl ModePrix {
    /// Colonnes `mode_prix` et `prix_compose` à écrire.
    pub fn colonnes(self) -> (Option<&'static str>, &'static str) {
        match self {
            Self::Composants => (None, "somme_composants"),
            m => (Some(m.as_str()), "propre"),
        }
    }
}

impl Nature {
    /// Type d'article : un ouvrage est composé, les autres sont simples (C1 ; le
    /// configurateur permettra d'autres articles composés).
    pub fn type_article(self) -> &'static str {
        if self == Self::Ouvrage {
            "compose"
        } else {
            "simple"
        }
    }
}
