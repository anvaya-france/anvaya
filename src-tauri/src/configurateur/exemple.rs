//! Exemples du configurateur : « Fenêtre bois sur mesure » (étape C6), « PC assemblé » et
//! « Vélo sur mesure » (étape G1), dans donnees/configurateur-*.json - des fichiers de modèle
//! partagé (étape C6b-2), installés par l'import. La fenêtre vient avec le catalogue d'exemple
//! d'une base neuve ; chacun s'ajoute à la demande (Bibliothèque › Configurateur ›
//! Produits configurables). Ce qui existe déjà est repris ; refusé si le modèle est déjà là.
//! Chaque fichier a sa version anglaise et espagnole (mêmes codes et formules, textes traduits) :
//! l'exemple s'installe dans la langue de l'interface.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::partage;
use crate::catalogue::exemple::{fichier_traduit, FichierTraduit};
use crate::error::{AppError, Resultat};
use crate::i18n::{langue_interface, Langue};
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
    pub(crate) fn donnees(self) -> FichierTraduit {
        match self {
            Self::Fenetre => fichier_traduit!("configurateur-exemple"),
            Self::Pc => fichier_traduit!("configurateur-pc"),
            Self::Velo => fichier_traduit!("configurateur-velo"),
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
        // Le code du modèle est le même dans toutes les langues.
        let fichier = partage::lire_json(e.donnees().dans(Langue::Fr))?;
        l.push(ExempleDisponible { exemple: e, nom: e.nom(), installe: modele_present(conn, &fichier.modele)? });
    }
    Ok(l)
}

/// Installe la fenêtre bois (tests).
#[cfg(test)]
pub fn installer(conn: &mut Connection) -> Resultat<BilanExemple> {
    installer_exemple(conn, Exemple::Fenetre)
}

/// Installe un exemple dans la langue de l'interface ; refusé si son modèle existe déjà.
pub fn installer_exemple(conn: &mut Connection, exemple: Exemple) -> Resultat<BilanExemple> {
    installer_exemple_en(conn, exemple, langue_interface())
}

/// Installe un exemple dans une langue (repli sur le français) ; refusé si son modèle existe déjà.
pub fn installer_exemple_en(conn: &mut Connection, exemple: Exemple, langue: Langue) -> Resultat<BilanExemple> {
    let fichier = partage::lire_json(exemple.donnees().dans(langue))?;
    if modele_present(conn, &fichier.modele)? {
        return Err(AppError::validation("exemple", tr!("L'exemple « {exemple} » est déjà installé.", exemple = exemple.nom())));
    }
    let tx = conn.transaction()?;
    let bilan = partage::importer_dans(&tx, &fichier)?;
    tx.commit()?;
    let article_id = *bilan.produit_ids.first().ok_or_else(|| AppError::validation("exemple", tr!("Exemple du configurateur invalide : aucun produit.")))?;
    Ok(BilanExemple { article_id, articles_crees: bilan.articles_crees, questions: fichier.questions.len(), modeles: fichier.modeles.len() })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::configurateur::etat::SaisieConfiguration;
    use crate::configurateur::{evaluer, DemandeConfiguration};
    use crate::db::ouvrir_en_memoire;

    /// Chaque exemple installé dans chaque langue : même bilan et même chiffrage qu'en français
    /// (prix, coût, erreurs, règles, nomenclature) ; seuls les textes changent.
    #[test]
    fn exemples_dans_chaque_langue() {
        let chiffrer = |exemple: Exemple, langue: Langue| {
            let mut conn = ouvrir_en_memoire();
            crate::catalogue::exemple::installer_en(&mut conn, langue).unwrap();
            let bilan = installer_exemple_en(&mut conn, exemple, langue).unwrap();
            let saisie = match exemple {
                Exemple::Fenetre => json!({ "reponses": { "largeur": 1200, "hauteur": 1450, "pose": true } }),
                Exemple::Pc | Exemple::Velo => json!({}),
            };
            let demande = DemandeConfiguration {
                article_id: bilan.article_id,
                saisie: serde_json::from_value::<SaisieConfiguration>(saisie).unwrap(),
                ..Default::default()
            };
            let e = evaluer(&conn, &demande).unwrap();
            let chiffrage = (
                e.prix.prix_unitaire,
                e.prix.cout_unitaire,
                e.prix.options.iter().map(|o| o.montant).collect::<Vec<_>>(),
                e.erreurs.iter().map(|x| x.chemin.clone()).collect::<Vec<_>>(),
                (e.blocages.len(), e.avertissements.len(), e.anomalies.clone(), e.complet),
                e.nomenclature.iter().map(|l| (l.code.clone(), l.quantite)).collect::<Vec<_>>(),
            );
            ((bilan.articles_crees, bilan.questions, bilan.modeles), chiffrage, e.texte, e.article.designation)
        };
        for exemple in EXEMPLES {
            let fr = chiffrer(exemple, Langue::Fr);
            assert!(fr.1 .4 .2.is_empty(), "{exemple:?} : {:?}", fr.1 .4 .2);
            for langue in [Langue::EnGb, Langue::EsEs] {
                let tr = chiffrer(exemple, langue);
                assert_eq!((tr.0, &tr.1), (fr.0, &fr.1), "{exemple:?} {langue:?}");
                assert_ne!(tr.2, fr.2, "{exemple:?} {langue:?} : texte de devis traduit");
                assert_ne!(tr.3, fr.3, "{exemple:?} {langue:?} : désignation traduite");
            }
        }
        // La pseudo-langue installe le français.
        assert_eq!(chiffrer(Exemple::Velo, Langue::Pseudo).3, "Vélo sur mesure");
    }
}
