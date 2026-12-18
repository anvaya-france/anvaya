//! Catalogues de départ (étapes G2 et G3), choisis dans l'assistant de démarrage ou ajoutés
//! depuis la Bibliothèque : menuiserie (catalogue d'exemple et fenêtre configurable),
//! informatique (PC assemblé), cycles (vélo sur mesure), et les métiers du bâtiment
//! (électricité, plomberie, chauffage, maçonnerie, plâtrerie-peinture : articles et ouvrages,
//! sans produit configurable). Plusieurs s'installent côte à côte. Une base neuve ne reçoit
//! rien d'office.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::configurateur::exemple::{self as exemples, Exemple};
use crate::db::Db;
use crate::tr;
use crate::error::Resultat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Depart {
    Menuiserie,
    Informatique,
    Cycles,
    Electricite,
    Plomberie,
    Chauffage,
    Maconnerie,
    PlatreriePeinture,
}

impl Depart {
    /// Nom affiché (bilan d'installation, messages).
    pub fn nom(self) -> String {
        match self {
            Self::Menuiserie => tr!("Menuiserie"),
            Self::Informatique => tr!("Informatique"),
            Self::Cycles => tr!("Cycles"),
            Self::Electricite => tr!("Électricité"),
            Self::Plomberie => tr!("Plomberie, sanitaire"),
            Self::Chauffage => tr!("Chauffage, climatisation"),
            Self::Maconnerie => tr!("Maçonnerie, gros œuvre"),
            Self::PlatreriePeinture => tr!("Plâtrerie, peinture"),
        }
    }

    /// Catalogue d'articles d'un métier du bâtiment (format de catalogue-exemple.json).
    fn donnees(self) -> Option<&'static str> {
        match self {
            Self::Electricite => Some(include_str!("../../donnees/catalogue-electricite.json")),
            Self::Plomberie => Some(include_str!("../../donnees/catalogue-plomberie.json")),
            Self::Chauffage => Some(include_str!("../../donnees/catalogue-chauffage.json")),
            Self::Maconnerie => Some(include_str!("../../donnees/catalogue-maconnerie.json")),
            Self::PlatreriePeinture => Some(include_str!("../../donnees/catalogue-platrerie-peinture.json")),
            Self::Menuiserie | Self::Informatique | Self::Cycles => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanDepart {
    pub nom: String,
    pub articles: usize,
    pub produits_configurables: usize,
}

/// Installe un catalogue de départ ; refusé si l'un de ses codes est déjà pris (déjà installé).
pub fn installer(conn: &mut Connection, depart: Depart) -> Resultat<BilanDepart> {
    let avant: i64 = conn.query_row(
        "SELECT count(*) FROM articles WHERE catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
        [],
        |r| r.get(0),
    )?;
    let exemple = match depart {
        Depart::Menuiserie => {
            super::exemple::installer(conn)?;
            Some(Exemple::Fenetre)
        }
        Depart::Informatique => Some(Exemple::Pc),
        Depart::Cycles => Some(Exemple::Velo),
        _ => None,
    };
    if let Some(json) = depart.donnees() {
        super::exemple::installer_donnees(conn, &depart.nom(), json)?;
    }
    if let Some(exemple) = exemple {
        exemples::installer_exemple(conn, exemple)?;
    }
    let apres: i64 = conn.query_row(
        "SELECT count(*) FROM articles WHERE catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
        [],
        |r| r.get(0),
    )?;
    Ok(BilanDepart { nom: depart.nom(), articles: (apres - avant) as usize, produits_configurables: usize::from(exemple.is_some()) })
}

#[tauri::command]
pub async fn installer_catalogue_depart(db: State<'_, Db>, depart: Depart) -> Resultat<BilanDepart> {
    installer(&mut *db.connexion()?, depart)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    fn articles(conn: &Connection) -> i64 {
        conn.query_row("SELECT count(*) FROM articles", [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn catalogues_de_depart() {
        // Une base neuve est vide.
        let mut conn = ouvrir_en_memoire();
        assert_eq!(articles(&conn), 0);
        let b = installer(&mut conn, Depart::Menuiserie).unwrap();
        assert_eq!((b.nom.as_str(), b.articles as i64), ("Menuiserie", articles(&conn)));
        assert!(conn.query_row("SELECT EXISTS (SELECT 1 FROM articles WHERE code = 'FEN-BOIS-SM')", [], |r| r.get::<_, bool>(0)).unwrap());
        // Le catalogue de menuiserie se refuse sur un catalogue qui a déjà des articles.
        assert!(installer(&mut conn, Depart::Menuiserie).is_err());
        // Informatique et cycles s'ajoutent à tout catalogue.
        let pc = installer(&mut conn, Depart::Informatique).unwrap();
        assert_eq!(pc.articles, 26, "25 composants et le PC");
        let velo = installer(&mut conn, Depart::Cycles).unwrap();
        assert_eq!(velo.articles, 14, "13 pièces et le vélo");

        let mut seul = ouvrir_en_memoire();
        let pc = installer(&mut seul, Depart::Informatique).unwrap();
        assert_eq!(pc.articles as i64, articles(&seul));
    }

    const BATIMENT: [Depart; 6] =
        [Depart::Menuiserie, Depart::Electricite, Depart::Plomberie, Depart::Chauffage, Depart::Maconnerie, Depart::PlatreriePeinture];

    /// Étape G3 : chaque catalogue d'un métier du bâtiment s'installe seul, chiffré ; une
    /// deuxième fois, il est refusé sans rien écrire ; les six s'installent ensemble, dans
    /// n'importe quel ordre.
    #[test]
    fn catalogues_des_metiers_du_batiment() {
        use crate::catalogue::{repo, Nature};
        for depart in &BATIMENT[1..] {
            let mut conn = ouvrir_en_memoire();
            let b = installer(&mut conn, *depart).unwrap();
            assert_eq!(b.articles as i64, articles(&conn), "{depart:?}");
            assert!((20..=40).contains(&b.articles), "{depart:?} : {} articles", b.articles);
            assert_eq!(b.produits_configurables, 0);
            let liste = repo::lister(&conn, false).unwrap();
            for a in &liste {
                assert!(a.prix_vente > 0 && a.prix_vente >= a.cout, "{depart:?} {} : coût {} prix {}", a.code, a.cout, a.prix_vente);
            }
            let ouvrages: Vec<_> = liste.iter().filter(|a| a.nature == Nature::Ouvrage).collect();
            assert!(ouvrages.len() >= 2, "{depart:?} : ouvrages");
            assert!(ouvrages.iter().all(|o| o.cout > 0), "{depart:?} : ouvrages chiffrés par leurs composants");

            let refus = installer(&mut conn, *depart).unwrap_err().to_string();
            assert!(refus.contains("déjà installé"), "{refus}");
            assert_eq!(articles(&conn), b.articles as i64, "rien d'écrit");
        }
        for ordre in [BATIMENT.to_vec(), BATIMENT.iter().rev().copied().collect()] {
            let mut conn = ouvrir_en_memoire();
            let total: usize = ordre.iter().map(|d| installer(&mut conn, *d).unwrap().articles).sum();
            assert_eq!(total as i64, articles(&conn));
        }
    }
}
