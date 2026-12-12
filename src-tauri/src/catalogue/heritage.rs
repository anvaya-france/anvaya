//! Réglages hérités des familles (étape C3a) : un article qui ne fixe pas son mode de prix,
//! son coefficient ou son taux de TVA prend ceux de sa famille, sinon des familles
//! parentes (la plus proche l'emporte). Les comptes s'héritent déjà (familles::compte_effectif).
//! Les familles des catalogues fournisseurs ne sont pas chargées ici : leurs articles prennent
//! les réglages de leur famille liée (catalogue::tarif_fournisseur, étape C5a).
//!
//! Propriétés attendues (étape C4a) : celles de la famille et de ses familles parentes, la plus
//! proche d'abord. Une propriété attendue est obligatoire si une famille de la chaîne l'exige,
//! ou si la propriété elle-même est « obligatoire dès qu'une famille l'attend ».

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use super::ModePrix;
use crate::error::Resultat;

/// Garde-fou contre une boucle dans l'arborescence (impossible, mais sans risque).
const PROFONDEUR_MAX: usize = 16;

#[derive(Debug, Clone, Default)]
struct ReglageFamille {
    code: String,
    parent: Option<i64>,
    mode: Option<ModePrix>,
    coefficient: Option<i64>,
    taux_tva_id: Option<i64>,
    /// Propriétés attendues (id, obligatoire), dans l'ordre de la famille.
    proprietes: Vec<(i64, bool)>,
}

/// Propriété attendue sur un article, et la famille la plus proche qui l'attend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attendue {
    pub propriete_id: i64,
    pub obligatoire: bool,
    pub famille_id: i64,
}

/// Réglages de toutes les familles, chargés une fois.
#[derive(Debug, Clone, Default)]
pub struct Familles(HashMap<i64, ReglageFamille>, HashMap<i64, bool>);

impl Familles {
    pub fn charger(conn: &Connection) -> Resultat<Self> {
        let mut stmt = conn.prepare(
            "SELECT id, parent_id, mode_prix, coefficient, taux_tva_id, code FROM familles_articles
              WHERE catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
        )?;
        let familles = stmt
            .query_map([], |r| {
                let mode: Option<String> = r.get(2)?;
                Ok((
                    r.get::<_, i64>(0)?,
                    ReglageFamille {
                        code: r.get(5)?,
                        parent: r.get(1)?,
                        mode: mode.as_deref().and_then(ModePrix::parse),
                        coefficient: r.get(3)?,
                        taux_tva_id: r.get(4)?,
                        proprietes: Vec::new(),
                    },
                ))
            })?
            .collect::<rusqlite::Result<HashMap<_, _>>>()?;
        let mut familles = familles;
        let mut stmt = conn.prepare(
            "SELECT famille_id, propriete_id, obligatoire FROM familles_proprietes ORDER BY famille_id, ordre, propriete_id",
        )?;
        let attendues = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, bool>(2)?)))?;
        for a in attendues {
            let (famille, propriete, obligatoire) = a?;
            if let Some(f) = familles.get_mut(&famille) {
                f.proprietes.push((propriete, obligatoire));
            }
        }
        let mut stmt = conn.prepare("SELECT id, obligatoire FROM proprietes")?;
        let globales = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, bool>(1)?)))?.collect::<rusqlite::Result<HashMap<_, _>>>()?;
        Ok(Self(familles, globales))
    }

    /// Propriétés attendues sur un article de `famille` (la plus proche d'abord, sans doublon).
    pub fn proprietes_attendues(&self, famille: Option<i64>) -> Vec<Attendue> {
        let mut attendues: Vec<Attendue> = Vec::new();
        let mut courante = famille;
        for _ in 0..PROFONDEUR_MAX {
            let Some(id) = courante else { break };
            let Some(f) = self.0.get(&id) else { break };
            for &(propriete_id, obligatoire) in &f.proprietes {
                let globale = self.1.get(&propriete_id).copied().unwrap_or(false);
                match attendues.iter_mut().find(|a| a.propriete_id == propriete_id) {
                    Some(a) => a.obligatoire |= obligatoire,
                    None => attendues.push(Attendue { propriete_id, obligatoire: obligatoire || globale, famille_id: id }),
                }
            }
            courante = f.parent;
        }
        attendues
    }

    /// Première valeur trouvée en remontant depuis `famille`.
    fn remonter<T>(&self, famille: Option<i64>, lire: impl Fn(&ReglageFamille) -> Option<T>) -> Option<T> {
        let mut courante = famille;
        for _ in 0..PROFONDEUR_MAX {
            let f = self.0.get(&courante?)?;
            if let Some(v) = lire(f) {
                return Some(v);
            }
            courante = f.parent;
        }
        None
    }

    /// Codes de la famille puis de ses familles parentes (`article.familles`).
    pub fn codes(&self, famille: Option<i64>) -> Vec<String> {
        let mut codes = Vec::new();
        let mut courante = famille;
        for _ in 0..PROFONDEUR_MAX {
            let Some(f) = courante.and_then(|id| self.0.get(&id)) else { break };
            codes.push(f.code.clone());
            courante = f.parent;
        }
        codes
    }

    pub fn mode(&self, famille: Option<i64>) -> Option<ModePrix> {
        self.remonter(famille, |f| f.mode)
    }

    pub fn coefficient(&self, famille: Option<i64>) -> Option<i64> {
        self.remonter(famille, |f| f.coefficient)
    }

    pub fn taux_tva(&self, famille: Option<i64>) -> Option<i64> {
        self.remonter(famille, |f| f.taux_tva_id)
    }

    /// Réglages effectifs d'un article à partir des siens (vides = hérités).
    pub fn reglages(&self, famille: Option<i64>, mode: Option<ModePrix>, coefficient: Option<i64>, taux_tva_id: Option<i64>) -> Reglages {
        let mode_effectif = mode.or_else(|| self.mode(famille)).unwrap_or_default();
        let coefficient_effectif = match mode_effectif {
            ModePrix::Coefficient => coefficient.or_else(|| self.coefficient(famille)),
            _ => None,
        };
        Reglages {
            mode: mode_effectif,
            mode_herite: mode.is_none(),
            coefficient: coefficient_effectif,
            coefficient_herite: mode_effectif == ModePrix::Coefficient && coefficient.is_none(),
            taux_tva_id: taux_tva_id.or_else(|| self.taux_tva(famille)),
            taux_herite: taux_tva_id.is_none(),
        }
    }
}

/// Réglages effectifs d'un article, et ce qui vient de sa famille.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reglages {
    pub mode: ModePrix,
    pub mode_herite: bool,
    pub coefficient: Option<i64>,
    pub coefficient_herite: bool,
    pub taux_tva_id: Option<i64>,
    pub taux_herite: bool,
}
