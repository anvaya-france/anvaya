//! Calcul des montants d'un document (devis, facture…), en nombres entiers uniquement.
//!
//! Unités :
//! - quantités en millièmes (3 décimales) : 2,5 → 2 500 ;
//! - prix unitaires HT en dix-millièmes d'euro (4 décimales) : 12,3456 € → 123 456 ;
//! - pourcentages (remise, TVA) en centièmes : 5,5 % → 550 ;
//! - montants en centimes.
//!
//! Règles (voir docs/calculs.md) :
//! - total HT d'une ligne = quantité × prix × (1 − remise), arrondi au centime,
//!   la moitié s'arrondissant en s'éloignant de zéro - sauf montant HT imposé
//!   (situation, acompte) ;
//! - les lignes sont regroupées par taux de TVA (identifiant + pourcentage) ;
//! - la remise globale est répartie sur chaque taux au prorata (sans perdre de centime) ;
//! - la TVA est calculée **par taux**, sur la somme des HT de ce taux, puis arrondie ;
//! - les déductions d'acompte reprennent le HT et la TVA facturés sur l'acompte ;
//! - retenue de garantie = TTC des travaux (avant déductions) × taux ; net à payer = TTC − retenue.
//!
//! La version TypeScript (src/app/core/calcul/calcul.ts) suit exactement les mêmes
//! règles ; les cas de fixtures/calcul/*.json vérifient les deux.

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Resultat};

pub const DECIMALES_QUANTITE: u32 = 3;
pub const DECIMALES_PRIX: u32 = 4;
pub const DECIMALES_POURCENTAGE: u32 = 2;
pub const CENT_POUR_CENT: i64 = 10_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeLigne {
    /// Article de la bibliothèque.
    Article,
    /// Ligne saisie librement.
    #[default]
    Libre,
    /// Titre de section (sans montant).
    Titre,
    /// Sous-total des lignes depuis le dernier titre ou sous-total.
    SousTotal,
    /// Texte libre (sans montant).
    Texte,
    /// Déduction d'une facture d'acompte : HT et TVA imposés, négatifs ;
    /// jamais remisée, hors sous-totaux.
    Deduction,
}

impl TypeLigne {
    /// Ligne de travaux ou de fourniture (porte un montant calculé ou imposé).
    pub fn a_un_montant(self) -> bool {
        matches!(self, Self::Article | Self::Libre)
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Article => "article",
            Self::Libre => "libre",
            Self::Titre => "titre",
            Self::SousTotal => "sous_total",
            Self::Texte => "texte",
            Self::Deduction => "deduction",
        }
    }

    pub fn depuis_code(code: &str) -> Option<Self> {
        Some(match code {
            "article" => Self::Article,
            "libre" => Self::Libre,
            "titre" => Self::Titre,
            "sous_total" => Self::SousTotal,
            "texte" => Self::Texte,
            "deduction" => Self::Deduction,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneCalcul {
    #[serde(rename = "type")]
    pub type_ligne: TypeLigne,
    #[serde(default)]
    pub quantite: i64,
    #[serde(default)]
    pub prix_unitaire: i64,
    #[serde(default)]
    pub remise: i64,
    #[serde(default)]
    pub taux_tva: i64,
    /// Identifiant du taux de TVA : deux taux de même pourcentage (autoliquidation,
    /// exonération) restent deux lignes du récapitulatif.
    #[serde(default)]
    pub cle_tva: Option<i64>,
    /// Montant HT imposé, en centimes (situation, acompte, déduction) :
    /// remplace quantité × prix × (1 − remise).
    #[serde(default)]
    pub montant: Option<i64>,
    /// TVA imposée, en centimes (déduction uniquement).
    #[serde(default)]
    pub tva: Option<i64>,
    /// Ligne hors remise (éco-contribution) : ni remise de ligne, ni part de la remise globale.
    #[serde(default)]
    pub hors_remise: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "valeur", rename_all = "snake_case")]
pub enum RemiseGlobale {
    #[default]
    Aucune,
    /// En centièmes de pourcent.
    Pourcentage(i64),
    /// En centimes.
    Montant(i64),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionsCalcul {
    #[serde(default)]
    pub remise_globale: RemiseGlobale,
    /// Retenue de garantie, en centièmes de pourcent (5 % → 500).
    #[serde(default)]
    pub retenue_garantie: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TotalTaux {
    pub cle_tva: Option<i64>,
    pub taux_tva: i64,
    /// Somme des HT des lignes de travaux à ce taux.
    pub base_ht: i64,
    /// Part de la remise globale.
    pub remise: i64,
    /// Acomptes déduits (négatifs).
    pub deduction_ht: i64,
    pub deduction_tva: i64,
    /// base − remise + déduction.
    pub net_ht: i64,
    /// TVA des travaux remisés + TVA déduite.
    pub tva: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatCalcul {
    /// Total HT de chaque ligne (sous-total pour une ligne `sous_total`, rien pour titre et texte).
    pub totaux_lignes: Vec<Option<i64>>,
    /// Totaux par taux de TVA, du plus élevé au plus faible.
    pub taux: Vec<TotalTaux>,
    pub total_brut_ht: i64,
    pub remise_globale: i64,
    pub total_deductions_ht: i64,
    pub total_ht: i64,
    pub total_tva: i64,
    pub total_ttc: i64,
    pub retenue_garantie: i64,
    pub net_a_payer: i64,
    /// HT des lignes hors remise (éco-contribution), compris dans le brut.
    pub total_hors_remise_ht: i64,
}

/// Division entière arrondie au plus proche, la moitié s'éloignant de zéro.
pub(crate) fn diviser_arrondi(numerateur: i128, diviseur: i128) -> i128 {
    let demi = diviseur / 2;
    if numerateur >= 0 {
        (numerateur + demi) / diviseur
    } else {
        -((-numerateur + demi) / diviseur)
    }
}

/// Applique un pourcentage (centièmes) à un montant en centimes, arrondi au centime.
pub fn pourcentage_de(montant: i64, pourcentage: i64) -> i64 {
    diviser_arrondi(montant as i128 * pourcentage as i128, CENT_POUR_CENT as i128) as i64
}

fn verifier_pourcentage(valeur: i64, champ: &str) -> Resultat<()> {
    if (0..=CENT_POUR_CENT).contains(&valeur) {
        Ok(())
    } else {
        Err(AppError::validation(champ, crate::tr!("Le pourcentage doit être compris entre 0 et 100 %.")))
    }
}

/// Total HT d'une ligne, en centimes.
pub fn total_ligne(ligne: &LigneCalcul) -> i64 {
    if let Some(montant) = ligne.montant {
        return montant;
    }
    let remise = if ligne.hors_remise { 0 } else { ligne.remise };
    // qté (×10³) × prix (×10⁴) × (100 % − remise) (×10⁴) → euros × 10¹¹ ; centimes : ÷ 10⁹.
    let produit = ligne.quantite as i128 * ligne.prix_unitaire as i128 * (CENT_POUR_CENT - remise) as i128;
    diviser_arrondi(produit, 1_000_000_000) as i64
}

/// Montant HT d'une ligne pour une situation de travaux : l'avancement cumulé
/// (centièmes de pourcent) appliqué au montant du marché, moins ce qui a déjà été
/// facturé. À 100 %, le cumul facturé égale exactement le marché.
pub fn montant_situation(marche: i64, avancement: i64, deja_facture: i64) -> i64 {
    pourcentage_de(marche, avancement) - deja_facture
}

struct Groupe {
    cle: Option<i64>,
    taux: i64,
    base: i64,
    /// Base sans les lignes hors remise : la remise globale se répartit sur elle.
    base_remisable: i64,
    deduction_ht: i64,
    deduction_tva: i64,
}

fn groupe<'a>(groupes: &'a mut Vec<Groupe>, ligne: &LigneCalcul) -> &'a mut Groupe {
    let position = groupes.iter().position(|g| g.cle == ligne.cle_tva && g.taux == ligne.taux_tva);
    let i = position.unwrap_or_else(|| {
        groupes.push(Groupe { cle: ligne.cle_tva, taux: ligne.taux_tva, base: 0, base_remisable: 0, deduction_ht: 0, deduction_tva: 0 });
        groupes.len() - 1
    });
    &mut groupes[i]
}

pub fn calculer(lignes: &[LigneCalcul], options: &OptionsCalcul) -> Resultat<ResultatCalcul> {
    verifier_pourcentage(options.retenue_garantie, "retenueGarantie")?;
    let mut totaux_lignes = Vec::with_capacity(lignes.len());
    let mut groupes: Vec<Groupe> = Vec::new();
    let mut section = 0i64;
    let mut total_hors_remise_ht = 0i64;

    for (i, ligne) in lignes.iter().enumerate() {
        if matches!(ligne.type_ligne, TypeLigne::Article | TypeLigne::Libre | TypeLigne::Deduction) && ligne.taux_tva < 0 {
            return Err(AppError::validation(format!("lignes.{i}.tauxTva"), crate::tr!("Taux de TVA invalide.")));
        }
        match ligne.type_ligne {
            t if t.a_un_montant() => {
                if ligne.montant.is_none() {
                    verifier_pourcentage(ligne.remise, &format!("lignes.{i}.remise"))?;
                }
                let total = total_ligne(ligne);
                section += total;
                let g = groupe(&mut groupes, ligne);
                g.base += total;
                if ligne.hors_remise {
                    total_hors_remise_ht += total;
                } else {
                    g.base_remisable += total;
                }
                totaux_lignes.push(Some(total));
            }
            TypeLigne::Deduction => {
                let (Some(ht), Some(tva)) = (ligne.montant, ligne.tva) else {
                    return Err(AppError::validation(
                        format!("lignes.{i}.montant"),
                        crate::tr!("Une déduction d'acompte doit porter un montant HT et une TVA."),
                    ));
                };
                if ht > 0 || tva > 0 {
                    return Err(AppError::validation(format!("lignes.{i}.montant"), crate::tr!("Une déduction est un montant négatif.")));
                }
                let g = groupe(&mut groupes, ligne);
                g.deduction_ht += ht;
                g.deduction_tva += tva;
                totaux_lignes.push(Some(ht));
            }
            TypeLigne::SousTotal => {
                totaux_lignes.push(Some(section));
                section = 0;
            }
            TypeLigne::Titre => {
                section = 0;
                totaux_lignes.push(None);
            }
            _ => totaux_lignes.push(None),
        }
    }
    // Du taux le plus élevé au plus faible ; à pourcentage égal, par identifiant.
    groupes.sort_by(|a, b| b.taux.cmp(&a.taux).then(a.cle.cmp(&b.cle)));
    let total_brut_ht: i64 = groupes.iter().map(|g| g.base).sum();
    // La remise globale ne porte que sur les lignes remisables (pas l'éco-contribution).
    let remisables: Vec<i64> = groupes.iter().map(|g| g.base_remisable).collect();
    let remises = repartir_remise(&remisables, remisables.iter().sum(), options.remise_globale, total_hors_remise_ht != 0)?;

    let mut ttc_travaux = 0i64;
    let taux: Vec<TotalTaux> = groupes
        .iter()
        .zip(remises)
        .map(|(g, remise)| {
            let net_travaux = g.base - remise;
            let tva_travaux = pourcentage_de(net_travaux, g.taux);
            ttc_travaux += net_travaux + tva_travaux;
            TotalTaux {
                cle_tva: g.cle,
                taux_tva: g.taux,
                base_ht: g.base,
                remise,
                deduction_ht: g.deduction_ht,
                deduction_tva: g.deduction_tva,
                net_ht: net_travaux + g.deduction_ht,
                tva: tva_travaux + g.deduction_tva,
            }
        })
        .collect();

    let total_ht = taux.iter().map(|t| t.net_ht).sum::<i64>();
    let total_tva = taux.iter().map(|t| t.tva).sum::<i64>();
    let total_ttc = total_ht + total_tva;
    let retenue_garantie = pourcentage_de(ttc_travaux, options.retenue_garantie);
    Ok(ResultatCalcul {
        totaux_lignes,
        total_brut_ht,
        remise_globale: taux.iter().map(|t| t.remise).sum(),
        total_deductions_ht: taux.iter().map(|t| t.deduction_ht).sum(),
        taux,
        total_ht,
        total_tva,
        total_ttc,
        retenue_garantie,
        net_a_payer: total_ttc - retenue_garantie,
        total_hors_remise_ht,
    })
}

/// Éco-contribution reprise par un avoir partiel (docs/calculs.md, règle 14). Montants en
/// centimes, prix en 1/10 000 €, quantités en millièmes, remises en centièmes de %.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EcoAvoir {
    /// Ligne de l'avoir à laquelle l'éco se rattache.
    pub quantite: i64,
    pub prix_unitaire: i64,
    pub remise: i64,
    /// Sa ligne de facture.
    pub source_quantite: i64,
    pub source_prix: i64,
    pub source_remise: i64,
    pub source_total: i64,
    /// Unités offertes reprises sous cette ligne.
    pub offertes: i64,
    /// Ligne d'éco-contribution de la facture : prix unitaire, total, montant imposé (situation).
    pub eco_prix: i64,
    pub eco_total: i64,
    pub eco_forfait: bool,
    /// Reste à créditer sur cette ligne d'éco (centimes).
    pub eco_restant: i64,
}

/// (quantité, prix unitaire) de l'éco-contribution d'un avoir partiel : elle suit les quantités
/// reprises (retour de marchandise, unités offertes comprises) ; une ligne reprise en montant
/// (déjà en partie créditée, ou geste) compte en équivalent d'unités ; une situation, au prorata
/// du montant. Jamais plus que ce qui reste à créditer.
pub fn eco_creditee(e: &EcoAvoir) -> (i64, i64) {
    let total_ancre = total_ligne(&LigneCalcul { quantite: e.quantite, prix_unitaire: e.prix_unitaire, remise: e.remise, ..Default::default() });
    let (quantite, prix) = if e.eco_forfait {
        let m = if e.source_total != 0 { diviser_arrondi(e.eco_total as i128 * total_ancre as i128, e.source_total as i128) as i64 } else { 0 };
        (1000, m * 100)
    } else {
        let meme_prix = e.prix_unitaire == e.source_prix && e.remise == e.source_remise;
        let unites = if meme_prix || e.source_total == 0 {
            e.quantite
        } else {
            diviser_arrondi(e.source_quantite as i128 * total_ancre as i128, e.source_total as i128) as i64
        };
        (unites + e.offertes, e.eco_prix)
    };
    let total = total_ligne(&LigneCalcul { quantite, prix_unitaire: prix, ..Default::default() });
    if total > e.eco_restant {
        (1000, e.eco_restant.max(0) * 100)
    } else {
        (quantite, prix)
    }
}

/// Part de la remise globale portée par chaque taux (bases remisables).
fn repartir_remise(bases: &[i64], total: i64, remise: RemiseGlobale, hors_remise: bool) -> Resultat<Vec<i64>> {
    match remise {
        RemiseGlobale::Aucune => Ok(vec![0; bases.len()]),
        RemiseGlobale::Pourcentage(p) => {
            verifier_pourcentage(p, "remiseGlobale")?;
            Ok(bases.iter().map(|&base| pourcentage_de(base, p)).collect())
        }
        RemiseGlobale::Montant(montant) => {
            if montant < 0 || (montant > 0 && montant > total) {
                return Err(AppError::validation(
                    "remiseGlobale",
                    if hors_remise {
                        crate::tr!(sens = "remise de prix"; "La remise ne peut pas dépasser le total HT du document hors éco-contribution.")
                    } else {
                        crate::tr!(sens = "remise de prix"; "La remise ne peut pas dépasser le total HT du document.")
                    },
                ));
            }
            Ok(repartir_au_prorata(montant, bases))
        }
    }
}

/// Répartit `total` (centimes) au prorata de `poids` (positifs ou nuls) sans perdre
/// de centime : chaque part est tronquée, puis les centimes restants vont aux plus
/// forts restes (à égalité, au premier). Somme des poids nulle → parts nulles.
pub fn repartir_au_prorata(total: i64, poids: &[i64]) -> Vec<i64> {
    let somme: i128 = poids.iter().map(|&p| p as i128).sum();
    if somme <= 0 || total == 0 {
        return vec![0; poids.len()];
    }
    let signe = total.signum();
    let absolu = (total as i128).abs();
    let mut parts: Vec<(i64, i128)> = poids
        .iter()
        .map(|&p| {
            let exact = absolu * p as i128;
            ((exact / somme) as i64, exact % somme)
        })
        .collect();
    let reste = absolu as i64 - parts.iter().map(|p| p.0).sum::<i64>();
    let mut ordre: Vec<usize> = (0..parts.len()).collect();
    ordre.sort_by(|&a, &b| parts[b].1.cmp(&parts[a].1).then(a.cmp(&b)));
    for &i in ordre.iter().take(reste.max(0) as usize) {
        parts[i].0 += 1;
    }
    parts.into_iter().map(|p| p.0 * signe).collect()
}

/// Convertit un nombre décimal écrit (« 12,5 », « 1 234.56 », « -3 ») en unités entières.
/// `None` si le texte n'est pas un nombre ou a trop de décimales.
pub fn vers_unites(texte: &str, decimales: u32) -> Option<i64> {
    let propre = crate::commun::saisie::point_decimal(&texte.chars().filter(|c| !c.is_whitespace()).collect::<String>());
    let (negatif, chiffres) = match propre.strip_prefix('-') {
        Some(reste) => (true, reste),
        None => (false, propre.as_str()),
    };
    let (entiere, fraction) = chiffres.split_once('.').unwrap_or((chiffres, ""));
    if entiere.is_empty() && fraction.is_empty()
        || !entiere.bytes().all(|b| b.is_ascii_digit())
        || !fraction.bytes().all(|b| b.is_ascii_digit())
        || fraction.len() > decimales as usize
    {
        return None;
    }
    let entiere: i64 = if entiere.is_empty() { 0 } else { entiere.parse().ok()? };
    let fraction: i64 = format!("{fraction:0<width$}", width = decimales as usize).parse().unwrap_or(0);
    let valeur = entiere.checked_mul(10i64.pow(decimales))?.checked_add(fraction)?;
    Some(if negatif { -valeur } else { valeur })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn conversion_des_nombres_saisis() {
        assert_eq!(vers_unites("12,5", 3), Some(12_500));
        assert_eq!(vers_unites("1 234.56", 2), Some(123_456));
        assert_eq!(vers_unites("-0.125", 4), Some(-1_250));
        assert_eq!(vers_unites(".5", 2), Some(50));
        assert_eq!(vers_unites("1,23456", 4), None, "trop de décimales");
        assert_eq!(vers_unites("abc", 2), None);
        assert_eq!(vers_unites("", 2), None);
    }

    #[test]
    fn remise_trop_forte_refusee() {
        let ligne = LigneCalcul { type_ligne: TypeLigne::Libre, quantite: 1000, prix_unitaire: 1_000_000, taux_tva: 2000, ..Default::default() };
        let avec = |remise| OptionsCalcul { remise_globale: remise, retenue_garantie: 0 };
        assert!(calculer(&[ligne], &avec(RemiseGlobale::Montant(20_000))).is_err());
        assert!(calculer(&[ligne], &avec(RemiseGlobale::Pourcentage(10_001))).is_err());
        let remise_ligne = LigneCalcul { remise: 12_000, ..ligne };
        assert!(calculer(&[remise_ligne], &OptionsCalcul::default()).is_err());
        let retenue = OptionsCalcul { retenue_garantie: 10_001, ..Default::default() };
        assert!(calculer(&[ligne], &retenue).is_err());
        // L'éco-contribution n'entre pas dans le total remisable : 100 € + 5 € d'éco, 102 € refusés.
        let eco = LigneCalcul { prix_unitaire: 50_000, hors_remise: true, ..ligne };
        let r = calculer(&[ligne, eco], &avec(RemiseGlobale::Montant(10_200)));
        assert!(r.unwrap_err().to_string().contains("hors éco-contribution"));
        assert!(calculer(&[ligne, eco], &avec(RemiseGlobale::Montant(10_000))).is_ok());
    }

    #[test]
    fn deduction_incomplete_ou_positive_refusee() {
        let base = LigneCalcul { type_ligne: TypeLigne::Deduction, taux_tva: 2000, ..Default::default() };
        let options = OptionsCalcul::default();
        assert!(calculer(&[LigneCalcul { montant: Some(-100), ..base }], &options).is_err(), "sans TVA");
        assert!(calculer(&[LigneCalcul { montant: Some(100), tva: Some(20), ..base }], &options).is_err(), "positive");
        assert!(calculer(&[LigneCalcul { montant: Some(-100), tva: Some(-20), ..base }], &options).is_ok());
    }

    #[test]
    fn repartition_au_prorata_sans_perte() {
        assert_eq!(repartir_au_prorata(100, &[1, 1, 1]), vec![34, 33, 33]);
        assert_eq!(repartir_au_prorata(-100, &[1, 1, 1]), vec![-34, -33, -33]);
        assert_eq!(repartir_au_prorata(10, &[0, 0]), vec![0, 0]);
        assert_eq!(repartir_au_prorata(7, &[200, 100]), vec![5, 2]);
    }

    // --- Cas partagés avec la version TypeScript ----------------------------

    fn texte<'a>(v: &'a Value, cle: &str) -> &'a str {
        v[cle].as_str().unwrap_or("0")
    }

    fn centimes(v: &Value) -> Option<i64> {
        v.as_str().map(|s| vers_unites(s, 2).expect("montant attendu"))
    }

    fn lire_fixture(nom: &str) -> Vec<Value> {
        let chemin = format!("{}/../fixtures/calcul/{nom}", env!("CARGO_MANIFEST_DIR"));
        let cas: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(chemin).unwrap()).unwrap();
        assert!(!cas.is_empty());
        cas
    }

    #[test]
    fn cas_partages() {
        for c in &lire_fixture("cas.json") {
            let description = c["description"].as_str().unwrap();
            let lignes: Vec<LigneCalcul> = c["entree"]["lignes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|l| LigneCalcul {
                    type_ligne: serde_json::from_value(l["type"].clone()).unwrap(),
                    quantite: vers_unites(texte(l, "quantite"), DECIMALES_QUANTITE).unwrap(),
                    prix_unitaire: vers_unites(texte(l, "prixUnitaire"), DECIMALES_PRIX).unwrap(),
                    remise: vers_unites(texte(l, "remise"), DECIMALES_POURCENTAGE).unwrap(),
                    taux_tva: vers_unites(texte(l, "tauxTva"), DECIMALES_POURCENTAGE).unwrap(),
                    cle_tva: l["cleTva"].as_i64(),
                    montant: centimes(&l["montant"]),
                    tva: centimes(&l["tva"]),
                    hors_remise: l["horsRemise"].as_bool().unwrap_or(false),
                })
                .collect();
            let r = &c["entree"]["remiseGlobale"];
            let remise_globale = match r["type"].as_str().unwrap() {
                "pourcentage" => RemiseGlobale::Pourcentage(vers_unites(texte(r, "valeur"), 2).unwrap()),
                "montant" => RemiseGlobale::Montant(vers_unites(texte(r, "valeur"), 2).unwrap()),
                _ => RemiseGlobale::Aucune,
            };
            let retenue_garantie = vers_unites(texte(&c["entree"], "retenueGarantie"), 2).unwrap();

            let resultat = calculer(&lignes, &OptionsCalcul { remise_globale, retenue_garantie }).unwrap();
            let a = &c["attendu"];
            let lignes_attendues: Vec<Option<i64>> = a["lignes"].as_array().unwrap().iter().map(centimes).collect();
            assert_eq!(resultat.totaux_lignes, lignes_attendues, "{description} : lignes");
            let taux_attendus: Vec<TotalTaux> = a["taux"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| TotalTaux {
                    cle_tva: t["cleTva"].as_i64(),
                    taux_tva: vers_unites(texte(t, "tauxTva"), 2).unwrap(),
                    base_ht: centimes(&t["baseHt"]).unwrap(),
                    remise: centimes(&t["remise"]).unwrap(),
                    deduction_ht: centimes(&t["deductionHt"]).unwrap_or(0),
                    deduction_tva: centimes(&t["deductionTva"]).unwrap_or(0),
                    net_ht: centimes(&t["netHt"]).unwrap(),
                    tva: centimes(&t["tva"]).unwrap(),
                })
                .collect();
            assert_eq!(resultat.taux, taux_attendus, "{description} : taux");
            assert_eq!(Some(resultat.total_brut_ht), centimes(&a["totalBrutHt"]), "{description} : brut");
            assert_eq!(Some(resultat.remise_globale), centimes(&a["remiseGlobale"]), "{description} : remise");
            assert_eq!(resultat.total_deductions_ht, centimes(&a["totalDeductionsHt"]).unwrap_or(0), "{description} : déductions");
            assert_eq!(Some(resultat.total_ht), centimes(&a["totalHt"]), "{description} : HT");
            assert_eq!(Some(resultat.total_tva), centimes(&a["totalTva"]), "{description} : TVA");
            assert_eq!(Some(resultat.total_ttc), centimes(&a["totalTtc"]), "{description} : TTC");
            assert_eq!(resultat.retenue_garantie, centimes(&a["retenueGarantie"]).unwrap_or(0), "{description} : retenue");
            let net = centimes(&a["netAPayer"]).unwrap_or(resultat.total_ttc);
            assert_eq!(resultat.net_a_payer, net, "{description} : net à payer");
            assert_eq!(resultat.total_hors_remise_ht, centimes(&a["totalHorsRemiseHt"]).unwrap_or(0), "{description} : hors remise");
        }
    }

    /// Mêmes cas que le test TypeScript (fixtures/calcul/eco-avoirs.json).
    #[test]
    fn eco_des_avoirs_partagee() {
        for c in &lire_fixture("eco-avoirs.json") {
            let description = c["description"].as_str().unwrap();
            let n = |v: &Value, d: u32| vers_unites(v.as_str().unwrap_or("0"), d).unwrap();
            let (a, src, eco) = (&c["ancre"], &c["source"], &c["eco"]);
            let e = EcoAvoir {
                quantite: n(&a["quantite"], 3),
                prix_unitaire: n(&a["prix"], 4),
                remise: n(&a["remise"], 2),
                source_quantite: n(&src["quantite"], 3),
                source_prix: n(&src["prix"], 4),
                source_remise: n(&src["remise"], 2),
                source_total: n(&src["total"], 2),
                offertes: n(&c["offertes"], 3),
                eco_prix: n(&eco["prix"], 4),
                eco_total: n(&eco["total"], 2),
                eco_forfait: eco["forfait"].as_bool().unwrap(),
                eco_restant: n(&eco["restant"], 2),
            };
            let attendu = (n(&c["attendu"]["quantite"], 3), n(&c["attendu"]["prix"], 4));
            assert_eq!(eco_creditee(&e), attendu, "{description}");
        }
    }

    #[test]
    fn situations_partagees() {
        for c in &lire_fixture("situations.json") {
            let description = c["description"].as_str().unwrap();
            let marche = centimes(&c["marche"]).unwrap();
            let mut deja = 0;
            for etape in c["etapes"].as_array().unwrap() {
                let avancement = vers_unites(texte(etape, "avancement"), 2).unwrap();
                let montant = montant_situation(marche, avancement, deja);
                assert_eq!(Some(montant), centimes(&etape["attendu"]), "{description} : {avancement}");
                deja += montant;
            }
            assert_eq!(deja, pourcentage_de(marche, vers_unites(texte(c["etapes"].as_array().unwrap().last().unwrap(), "avancement"), 2).unwrap()), "{description} : cumul");
        }
    }
}
