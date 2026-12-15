//! Calculs du catalogue : coût et prix de vente d'un article ou d'un ouvrage, marge,
//! prix net fournisseur. Fonctions pures, sans base de données.
//!
//! Unités (entiers, comme `commun/calcul.rs`) :
//! - prix et coûts unitaires en 1/10 000 € ;
//! - quantités et coefficients en millièmes ;
//! - pourcentages (perte, remise, taux de marge) en centièmes.
//!
//! Le miroir TypeScript est `src/app/core/catalogue/calcul-catalogue.ts` ; les cas de
//! `fixtures/catalogue/cas.json` vérifient les deux. Règles détaillées : docs/catalogue.md.

use serde::{Deserialize, Serialize};

use super::ModePrix;
use crate::commun::calcul::diviser_arrondi;

/// 100 % en centièmes.
pub const CENT_POUR_CENT: i64 = 10_000;
/// Coefficient 1 en millièmes.
pub const COEFFICIENT_UN: i64 = 1_000;

/// Une ligne de composition, avec les valeurs unitaires de l'article composant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneComposition {
    /// Coût unitaire du composant.
    pub cout: i64,
    /// Prix de vente unitaire du composant.
    pub prix: i64,
    /// Quantité pour une unité de l'ouvrage (millièmes).
    pub quantite: i64,
    /// Perte (chutes), en centièmes de %.
    #[serde(default)]
    pub perte: i64,
    /// Prix du composant inconnu (« Prix sur demande ») : `prix` vaut 0.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sur_demande: bool,
}

/// Ce qu'il faut pour évaluer un article.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entree {
    /// Prix d'achat d'un article simple ; vide pour un ouvrage (coût calculé).
    pub prix_achat: Option<i64>,
    pub mode: ModePrix,
    pub coefficient: Option<i64>,
    /// Prix de vente saisi (mode fixe) ; vide = « Prix sur demande ».
    pub prix_vente: Option<i64>,
    #[serde(default)]
    pub composants: Vec<LigneComposition>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Marge {
    /// Prix de vente − coût, en 1/10 000 €.
    pub montant: i64,
    /// Taux de marge (sur le coût), en centièmes de % ; vide si le coût est nul.
    pub taux_marge: Option<i64>,
    /// Taux de marque (sur le prix de vente), en centièmes de % ; vide si le prix est nul.
    pub taux_marque: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Evaluation {
    /// Coût de chaque ligne de composition (arrondi par ligne).
    pub couts_lignes: Vec<i64>,
    /// Prix de vente de chaque ligne de composition.
    pub prix_lignes: Vec<i64>,
    /// Coût unitaire (prix d'achat, ou déboursé sec d'un ouvrage).
    pub cout: i64,
    /// Somme des prix de vente des composants (ouvrage).
    pub prix_composants: i64,
    /// Prix de vente unitaire HT retenu selon le mode (0 si « sur demande »).
    pub prix_vente: i64,
    pub marge: Marge,
    /// « Prix sur demande » : pas de prix fixe, ou un composant sans prix.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sur_demande: bool,
    /// Éco-contribution HT par unité (1/10 000 €), hors prix et hors marge (étape C4a).
    #[serde(default, skip_serializing_if = "est_nul")]
    pub eco_contribution: i64,
}

fn est_nul(v: &i64) -> bool {
    *v == 0
}

/// Arrondi au plus proche, ramené dans les limites d'un `i64` (jamais de débordement).
fn arrondir(numerateur: i128, diviseur: i128) -> i64 {
    let x = diviser_arrondi(numerateur, diviseur);
    i64::try_from(x).unwrap_or(if x < 0 { i64::MIN } else { i64::MAX })
}

/// Montant d'une ligne de composition : prix × quantité × (1 + perte), arrondi.
pub fn montant_ligne(prix: i64, quantite: i64, perte: i64) -> i64 {
    arrondir(
        prix as i128 * quantite as i128 * (CENT_POUR_CENT + perte) as i128,
        COEFFICIENT_UN as i128 * CENT_POUR_CENT as i128,
    )
}

/// Prix obtenu en appliquant un coefficient (millièmes) à un coût.
pub fn prix_coefficient(cout: i64, coefficient: i64) -> i64 {
    arrondir(cout as i128 * coefficient as i128, COEFFICIENT_UN as i128)
}

/// Prix net après une remise en centièmes de % (ex. prix fournisseur remisé).
pub fn prix_net(prix: i64, remise: i64) -> i64 {
    arrondir(prix as i128 * (CENT_POUR_CENT - remise) as i128, CENT_POUR_CENT as i128)
}

pub fn marge(cout: i64, prix: i64) -> Marge {
    let montant = prix - cout;
    let taux = |base: i64| (base > 0).then(|| arrondir(montant as i128 * CENT_POUR_CENT as i128, base as i128));
    Marge { montant, taux_marge: taux(cout), taux_marque: taux(prix) }
}

/// Évalue un article simple (prix d'achat donné) ou un ouvrage (composition).
pub fn evaluer(e: &Entree) -> Evaluation {
    let couts_lignes: Vec<i64> = e.composants.iter().map(|l| montant_ligne(l.cout, l.quantite, l.perte)).collect();
    let prix_lignes: Vec<i64> = e.composants.iter().map(|l| montant_ligne(l.prix, l.quantite, l.perte)).collect();
    let prix_composants: i64 = prix_lignes.iter().sum();
    let cout = e.prix_achat.unwrap_or_else(|| couts_lignes.iter().sum());
    // « Prix sur demande » : prix fixe absent, ou un composant sans prix (somme des composants).
    let sur_demande = match e.mode {
        ModePrix::Fixe => e.prix_vente.is_none(),
        ModePrix::Coefficient => false,
        ModePrix::Composants => e.composants.iter().any(|l| l.sur_demande),
    };
    let prix_vente = match e.mode {
        _ if sur_demande => 0,
        ModePrix::Fixe => e.prix_vente.unwrap_or(0),
        ModePrix::Coefficient => prix_coefficient(cout, e.coefficient.unwrap_or(COEFFICIENT_UN)),
        ModePrix::Composants => prix_composants,
    };
    let marge = if sur_demande { Marge::default() } else { marge(cout, prix_vente) };
    Evaluation { marge, couts_lignes, prix_lignes, cout, prix_composants, prix_vente, sur_demande, eco_contribution: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct CasEvaluation {
        description: String,
        entree: Entree,
        attendu: Evaluation,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct CasPrixNet {
        description: String,
        prix: i64,
        remise: i64,
        attendu: i64,
    }

    #[test]
    fn cas_partages_avec_le_frontend() {
        let chemin = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/catalogue/cas.json");
        let texte = std::fs::read_to_string(chemin).expect("fixtures/catalogue/cas.json");
        let tout: Value = serde_json::from_str(&texte).unwrap();
        let evaluations: Vec<CasEvaluation> = serde_json::from_value(tout["evaluations"].clone()).unwrap();
        assert!(!evaluations.is_empty());
        for cas in evaluations {
            assert_eq!(evaluer(&cas.entree), cas.attendu, "{}", cas.description);
        }
        let nets: Vec<CasPrixNet> = serde_json::from_value(tout["prixNets"].clone()).unwrap();
        for cas in nets {
            assert_eq!(prix_net(cas.prix, cas.remise), cas.attendu, "{}", cas.description);
        }
    }

    #[test]
    fn arrondi_au_plus_proche() {
        // 0,3333 € × 1,5 = 0,49995 € → 0,5000 € (au plus proche, demi vers le haut).
        assert_eq!(montant_ligne(3333, 1500, 0), 5000);
        assert_eq!(prix_coefficient(10_000, 1_333), 13_330);
        assert_eq!(marge(0, 10_000), Marge { montant: 10_000, taux_marge: None, taux_marque: Some(10_000) });
    }
}
