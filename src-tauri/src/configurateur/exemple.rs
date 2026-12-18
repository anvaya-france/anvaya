//! Exemples du configurateur : « Fenêtre bois sur mesure » (étape C6), « PC assemblé » et
//! « Vélo sur mesure » (étape G1), dans donnees/configurateur-*.json - des fichiers de modèle
//! partagé (étape C6b-2), installés par l'import. La fenêtre vient avec le catalogue d'exemple
//! d'une base neuve ; chacun s'ajoute à la demande (Bibliothèque › Configurateur ›
//! Produits configurables). Ce qui existe déjà est repris ; refusé si le modèle est déjà là.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::partage;
use crate::error::{AppError, Resultat};
use crate::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Exemple {
    #[default]
    Fenetre,
    Pc,
    Velo,
}

pub const EXEMPLES: [Exemple; 3] = [Exemple::Fenetre, Exemple::Pc, Exemple::Velo];

impl Exemple {
    fn donnees(self) -> &'static str {
        match self {
            Self::Fenetre => include_str!("../../donnees/configurateur-exemple.json"),
            Self::Pc => include_str!("../../donnees/configurateur-pc.json"),
            Self::Velo => include_str!("../../donnees/configurateur-velo.json"),
        }
    }

    /// Nom affiché dans la liste des exemples (les données de l'exemple, elles, restent celles du fichier).
    pub fn nom(self) -> String {
        match self {
            Self::Fenetre => tr!("Fenêtre bois sur mesure"),
            Self::Pc => tr!("PC assemblé"),
            Self::Velo => tr!("Vélo sur mesure"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanExemple {
    pub article_id: i64,
    pub articles_crees: usize,
    pub questions: usize,
    pub modeles: usize,
}

/// Exemple proposé sur « Produits configurables ».
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExempleDisponible {
    pub exemple: Exemple,
    pub nom: String,
    pub installe: bool,
}

fn modele_present(conn: &Connection, code: &str) -> Resultat<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM modeles_configuration WHERE code = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre'))",
        [code],
        |r| r.get(0),
    )?)
}

/// Les exemples et s'ils sont déjà là.
pub fn lister(conn: &Connection) -> Resultat<Vec<ExempleDisponible>> {
    let mut l = Vec::new();
    for e in EXEMPLES {
        let fichier = partage::lire_json(e.donnees())?;
        l.push(ExempleDisponible { exemple: e, nom: e.nom(), installe: modele_present(conn, &fichier.modele)? });
    }
    Ok(l)
}

/// Installe la fenêtre bois (tests).
#[cfg(test)]
pub fn installer(conn: &mut Connection) -> Resultat<BilanExemple> {
    installer_exemple(conn, Exemple::Fenetre)
}

/// Installe un exemple ; refusé si son modèle existe déjà.
pub fn installer_exemple(conn: &mut Connection, exemple: Exemple) -> Resultat<BilanExemple> {
    let fichier = partage::lire_json(exemple.donnees())?;
    if modele_present(conn, &fichier.modele)? {
        return Err(AppError::validation("exemple", tr!("L'exemple « {exemple} » est déjà installé.", exemple = exemple.nom())));
    }
    let tx = conn.transaction()?;
    let bilan = partage::importer_dans(&tx, &fichier)?;
    tx.commit()?;
    let article_id = *bilan.produit_ids.first().ok_or_else(|| AppError::validation("exemple", tr!("Exemple du configurateur invalide : aucun produit.")))?;
    Ok(BilanExemple { article_id, articles_crees: bilan.articles_crees, questions: fichier.questions.len(), modeles: fichier.modeles.len() })
}
