//! Éléments communs aux clients et aux fournisseurs (les « tiers ») : adresses,
//! contacts, codes (comptes auxiliaires), comptes collectifs et référentiels.

pub mod adresses;
pub mod contacts;
pub mod identite;

use rusqlite::{Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};

use crate::tr;
use crate::commun::numerotation;
use crate::commun::saisie::texte_sql;
use crate::error::{AppError, Resultat};

/// Propriétaire d'une adresse ou d'un contact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proprietaire {
    Client(i64),
    Fournisseur(i64),
}

impl Proprietaire {
    /// Colonne de rattachement dans `adresses` et `contacts`.
    pub fn colonne(self) -> &'static str {
        match self {
            Self::Client(_) => "client_id",
            Self::Fournisseur(_) => "fournisseur_id",
        }
    }

    pub fn id(self) -> i64 {
        match self {
            Self::Client(id) | Self::Fournisseur(id) => id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeTiers {
    Client,
    Fournisseur,
}

/// Civilité d'une personne (« M. et Mme » réservé aux clients particuliers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Civilite {
    #[serde(rename = "M.")]
    Monsieur,
    #[serde(rename = "Mme")] // i18n-ignorer : donnée
    Madame,
    #[serde(rename = "M. et Mme")] // i18n-ignorer : donnée
    MonsieurEtMadame,
}

impl Civilite {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Monsieur => "M.",
            Self::Madame => "Mme", // i18n-ignorer : donnée
            Self::MonsieurEtMadame => "M. et Mme", // i18n-ignorer : donnée
        }
    }

    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "M." => Self::Monsieur,
            "Mme" => Self::Madame, // i18n-ignorer : donnée
            "M. et Mme" => Self::MonsieurEtMadame, // i18n-ignorer : donnée
            _ => return None,
        })
    }
}
texte_sql!(Civilite);

/// Libellés des éléments référencés par un tiers, pour l'affichage de sa fiche.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibellesTiers {
    pub taux_tva: Option<String>,
    pub condition_paiement: Option<String>,
    pub categorie_comptable: Option<String>,
    pub tarif: Option<String>,
    pub commercial: Option<String>,
    pub compte_collectif: Option<String>,
    pub compte_charge: Option<String>,
}

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

/// Attribue le code d'un nouveau tiers (compteur `client` ou `fournisseur`). Un code déjà
/// porté par un client ou un fournisseur est sauté : il sert de compte auxiliaire unique.
pub fn attribuer_code(tx: &Transaction<'_>, cle: &str) -> Resultat<String> {
    let aujourdhui: String = tx.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?;
    for _ in 0..1000 {
        let code = numerotation::prochain_numero(tx, cle, &aujourdhui)?;
        let pris: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM clients WHERE code = ?1) OR EXISTS (SELECT 1 FROM fournisseurs WHERE code = ?1)",
            [&code],
            |r| r.get(0),
        )?;
        if !pris {
            return Ok(code);
        }
    }
    Err(AppError::base(tr!("Aucun code libre : vérifiez le format des codes dans Préférences › Numérotation.")))
}

/// Le compte existe et est actif ; un compte désactivé reste accepté s'il est inchangé.
pub fn verifier_compte(conn: &Connection, champ: &str, numero: &str, ancien: Option<&str>) -> Resultat<()> {
    let actif: Option<bool> = conn
        .query_row("SELECT actif FROM comptes WHERE numero = ?1", [numero], |r| r.get(0))
        .optional()?;
    match actif {
        None => erreur(champ, tr!("Le compte {numero} n'existe pas dans le plan comptable.", numero = numero)),
        Some(false) if ancien != Some(numero) => erreur(champ, tr!("Le compte {numero} est désactivé.", numero = numero)),
        Some(_) => Ok(()),
    }
}

/// Compte collectif d'un tiers : 411… pour un client, 401… pour un fournisseur.
pub fn verifier_compte_collectif(
    conn: &Connection,
    champ: &str,
    numero: &str,
    racine: &str,
    ancien: Option<&str>,
) -> Resultat<()> {
    if !numero.starts_with(racine) {
        return erreur(champ, tr!("Le compte collectif doit commencer par {racine} (ex. {racine}, {racine}1).", racine = racine));
    }
    verifier_compte(conn, champ, numero, ancien)
}

/// Compte collectif par défaut (Préférences › Comptes par défaut) : `clients` ou `fournisseurs`.
pub fn compte_collectif_par_defaut(conn: &Connection, cle: &str, secours: &str) -> Resultat<String> {
    Ok(conn
        .query_row("SELECT compte FROM comptes_defaut WHERE cle = ?1", [cle], |r| r.get(0))
        .optional()?
        .unwrap_or_else(|| secours.to_string()))
}

/// Référentiels auxquels un tiers peut faire référence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Referentiel {
    TauxTva,
    ConditionPaiement,
    CategorieComptable,
    Tarif,
    Commercial,
}

impl Referentiel {
    fn table(self) -> &'static str {
        match self {
            Self::TauxTva => "taux_tva",
            Self::ConditionPaiement => "conditions_paiement",
            Self::CategorieComptable => "categories_comptables",
            Self::Tarif => "tarifs",
            Self::Commercial => "commerciaux",
        }
    }

    /// Messages : élément introuvable, élément désactivé.
    fn messages(self) -> (String, String) {
        match self {
            Self::TauxTva => (tr!("Ce taux de TVA n'existe pas."), tr!("Ce taux de TVA est désactivé (Préférences › TVA).")),
            Self::ConditionPaiement => (
                tr!("Cette condition de paiement n'existe pas."),
                tr!("Cette condition de paiement est désactivée (Préférences › Règlements)."),
            ),
            Self::CategorieComptable => (
                tr!("Cette catégorie comptable n'existe pas."),
                tr!("Cette catégorie comptable est désactivée."),
            ),
            Self::Tarif => (tr!("Ce tarif n'existe pas."), tr!("Ce tarif est désactivé.")),
            Self::Commercial => (tr!("Ce commercial n'existe pas."), tr!("Ce commercial est désactivé.")),
        }
    }
}

/// Vérifie qu'une référence existe et est active ; une valeur désactivée reste acceptée
/// si elle est inchangée (le tiers la portait déjà).
pub fn verifier_reference(
    conn: &Connection,
    referentiel: Referentiel,
    champ: &str,
    id: Option<i64>,
    ancien: Option<i64>,
) -> Resultat<()> {
    let Some(id) = id else { return Ok(()) };
    let actif: Option<bool> = conn
        .query_row(&format!("SELECT actif FROM {} WHERE id = ?1", referentiel.table()), [id], |r| r.get(0))
        .optional()?;
    let (inconnu, desactive) = referentiel.messages();
    match actif {
        None => erreur(champ, inconnu),
        Some(false) if ancien != Some(id) => erreur(champ, desactive),
        Some(_) => Ok(()),
    }
}

/// La catégorie comptable est-elle réservée aux clients professionnels ?
pub fn categorie_professionnelle(conn: &Connection, id: i64) -> Resultat<bool> {
    Ok(conn
        .query_row("SELECT professionnels_seulement FROM categories_comptables WHERE id = ?1", [id], |r| r.get(0))
        .optional()?
        .unwrap_or(false))
}

/// Condition de paiement proposée aux nouveaux tiers (Préférences › Règlements).
pub fn condition_par_defaut(conn: &Connection, type_tiers: TypeTiers) -> Resultat<Option<i64>> {
    let colonne = match type_tiers {
        TypeTiers::Client => "condition_clients",
        TypeTiers::Fournisseur => "condition_fournisseurs",
    };
    Ok(conn
        .query_row(&format!("SELECT {colonne} FROM parametres_documents WHERE id = 1"), [], |r| r.get(0))
        .optional()?
        .flatten())
}

#[cfg(test)]
mod tests {
    use crate::commun::numerotation;
    use crate::db::ouvrir_en_memoire;
    use crate::parametres::{comptes, reglements};

    #[test]
    fn garde_fous_des_references_des_tiers() {
        let conn = ouvrir_en_memoire();
        let condition: i64 = conn
            .query_row("SELECT id FROM conditions_paiement WHERE libelle = '60 jours'", [], |r| r.get(0))
            .unwrap();
        conn.execute(
            "INSERT INTO clients (code, type, nom, compte_collectif, condition_paiement_id)
             VALUES ('CLI00001', 'particulier', 'Dupont', '4111', ?1)",
            [condition],
        )
        .unwrap();
        // Compte collectif porté par un client : ni désactivé ni supprimé.
        assert!(comptes::changer_actif(&conn, "4111", false).is_err());
        assert!(comptes::lister(&conn).unwrap().iter().any(|c| c.numero == "4111" && c.utilise));
        // Condition attribuée à un client : message clair au lieu d'une erreur de clé étrangère.
        let erreur = reglements::supprimer_condition(&conn, condition).unwrap_err().to_string();
        assert!(erreur.contains("désactivez-la"), "{erreur}");
        // Les compteurs de codes ne se remettent jamais à zéro.
        assert!(numerotation::modifier_sequence(&conn, "client", "CLI{N:5}", "annuelle", 1).is_err());
        assert!(numerotation::modifier_sequence(&conn, "fournisseur", "F{N:4}", "jamais", 1).is_ok());
    }
}
