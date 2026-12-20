//! Métiers du bâtiment (étape G3) : métier principal et autres métiers d'une entreprise de
//! travaux. Le métier suggère le code APE, présélectionne les catalogues de départ, propose un
//! texte de gestion des déchets et nomme le lieu des travaux à l'écran (« adresse
//! d'intervention » pour les métiers de dépannage). Une seule liste, servie aux écrans par
//! `lister_metiers`. Règles : docs/activite.md.

use serde::{Serialize, Serializer};

use crate::catalogue::depart::Depart;
use crate::tr;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metier {
    pub code: &'static str,
    /// Libellé dans la langue de l'interface.
    #[serde(serialize_with = "appeler")]
    pub libelle: fn() -> String,
    /// Code APE (NAF rév. 2) suggéré quand celui de l'entreprise est vide.
    pub code_ape: Option<&'static str>,
    /// Catalogue de départ présélectionné dans l'assistant.
    pub depart: Option<Depart>,
    /// Métier d'intervention (dépannage, chez le client) plutôt que de chantier.
    pub adresse_intervention: bool,
    /// Texte type de gestion des déchets (Préférences › Documents commerciaux), à compléter. Imprimé sur les
    /// devis dans la langue du client : sa traduction standard est `commun::textes_standard::dechets`.
    pub dechets: &'static str,
}

const fn metier(
    code: &'static str,
    libelle: fn() -> String,
    code_ape: Option<&'static str>,
    depart: Option<Depart>,
    adresse_intervention: bool,
    dechets: &'static str,
) -> Metier {
    Metier { code, libelle, code_ape, depart, adresse_intervention, dechets }
}

fn appeler<S: Serializer>(libelle: &fn() -> String, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&libelle())
}

pub const METIERS: &[Metier] = &[
    metier(
        "maconnerie",
        || tr!("Maçonnerie, gros œuvre"),
        Some("43.99C"),
        Some(Depart::Maconnerie),
        false,
        "Gravats et déchets inertes (béton, briques, parpaings) triés sur le chantier et évacués vers une \
         installation de stockage de déchets inertes agréée ; coût d'enlèvement compris dans le devis.",
    ),
    metier(
        "charpente",
        || tr!("Charpente"),
        Some("43.91A"),
        None,
        false,
        "Chutes de bois et bois déposés triés sur le chantier et confiés à une filière de valorisation du bois ; \
         coût d'enlèvement compris dans le devis.",
    ),
    metier(
        "couverture",
        || tr!("Couverture, zinguerie"),
        Some("43.91B"),
        None,
        false,
        "Tuiles, ardoises et gravats triés en déchets inertes ; zinc et métaux repris par un ferrailleur ; \
         coût d'enlèvement compris dans le devis.",
    ),
    metier(
        "etancheite",
        || tr!("Étanchéité"),
        Some("43.99A"),
        None,
        false,
        "Membranes et isolants déposés triés et évacués en déchetterie professionnelle ; produits bitumineux \
         usagés traités comme déchets dangereux ; coût d'enlèvement compris dans le devis.",
    ),
    metier(
        "menuiserie",
        || tr!("Menuiserie, agencement"),
        Some("43.32A"),
        Some(Depart::Menuiserie),
        false,
        "Menuiseries déposées (bois, PVC, aluminium) et vitrages triés et confiés à une filière de recyclage ; \
         coût d'enlèvement compris dans le devis.",
    ),
    metier(
        "serrurerie",
        || tr!("Serrurerie, métallerie"),
        Some("43.32B"),
        None,
        false,
        "Ferrailles et éléments métalliques déposés repris par un ferrailleur pour recyclage ; coût \
         d'enlèvement compris dans le devis.",
    ),
    metier(
        "electricite",
        || tr!("Électricité"),
        Some("43.21A"),
        Some(Depart::Electricite),
        true,
        "Câbles, appareillages et équipements électriques déposés (DEEE) repris et confiés à une filière \
         agréée ; coût d'enlèvement compris dans le devis.",
    ),
    metier(
        "plomberie",
        || tr!("Plomberie, sanitaire"),
        Some("43.22A"),
        Some(Depart::Plomberie),
        true,
        "Appareils sanitaires et canalisations déposés triés : métaux repris par un ferrailleur, chauffe-eau \
         confiés à la filière DEEE, le reste en déchetterie professionnelle ; coût d'enlèvement compris dans \
         le devis.",
    ),
    metier(
        "chauffage",
        || tr!("Chauffage, climatisation, ventilation"),
        Some("43.22B"),
        Some(Depart::Chauffage),
        true,
        "Chaudières, radiateurs et équipements déposés repris par la filière DEEE ou un ferrailleur ; fluides \
         frigorigènes récupérés par un opérateur attesté ; coût d'enlèvement compris dans le devis.",
    ),
    metier(
        "platrerie",
        || tr!("Plâtrerie, isolation"),
        Some("43.31Z"),
        Some(Depart::PlatreriePeinture),
        false,
        "Chutes de plaques de plâtre triées à part et confiées à une filière de recyclage du plâtre ; isolants \
         et emballages évacués en déchetterie professionnelle ; coût d'enlèvement compris dans le devis.",
    ),
    metier(
        "carrelage",
        || tr!("Carrelage, revêtements de sols"),
        Some("43.33Z"),
        None,
        false,
        "Carrelages, faïences et gravats déposés triés en déchets inertes et évacués vers une installation de \
         stockage agréée ; coût d'enlèvement compris dans le devis.",
    ),
    metier(
        "peinture",
        || tr!("Peinture, vitrerie"),
        Some("43.34Z"),
        Some(Depart::PlatreriePeinture),
        false,
        "Pots, solvants et restes de peinture (déchets dangereux) déposés en déchetterie professionnelle ; \
         emballages vides et protections triés ; coût d'enlèvement compris dans le devis.",
    ),
    metier(
        "facade",
        || tr!("Façade, ravalement"),
        Some("43.99D"),
        None,
        false,
        "Gravats d'enduit triés en déchets inertes ; pots et produits de traitement déposés en déchetterie \
         professionnelle ; coût d'enlèvement compris dans le devis.",
    ),
    metier(
        "terrassement",
        || tr!("Terrassement, VRD"),
        Some("43.12A"),
        None,
        false,
        "Terres et matériaux excavés réemployés sur place autant que possible, l'excédent évacué vers une \
         installation de stockage de déchets inertes agréée ; coût d'évacuation compris dans le devis.",
    ),
    metier(
        "paysagisme",
        || tr!("Paysagisme, aménagements extérieurs"),
        Some("81.30Z"),
        None,
        false,
        "Déchets verts (tailles, souches, tontes) évacués vers une plateforme de compostage ; terres et \
         gravats triés en déchets inertes ; coût d'enlèvement compris dans le devis.",
    ),
    metier(
        "multi_services",
        || tr!("Tous corps d'état, multi-services"),
        None,
        None,
        true,
        "Déchets du chantier triés (inertes, bois, métaux, plâtre, DEEE, déchets dangereux) et évacués en \
         déchetterie professionnelle ; coût d'enlèvement compris dans le devis.",
    ),
];

/// Le métier d'un code de la liste.
pub fn metier_de(code: &str) -> Option<&'static Metier> {
    METIERS.iter().find(|m| m.code == code)
}

#[tauri::command]
pub fn lister_metiers() -> Vec<Metier> {
    METIERS.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commun::identifiants::ape_valide;

    #[test]
    fn liste_coherente() {
        let mut codes: Vec<&str> = METIERS.iter().map(|m| m.code).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), METIERS.len(), "codes uniques");
        for m in METIERS {
            assert!(m.code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'), "{}", m.code);
            assert!(!(m.libelle)().trim().is_empty() && !m.dechets.trim().is_empty(), "{}", m.code);
            assert!(m.dechets.ends_with('.') && !m.dechets.contains("  "), "{}", m.code);
            if let Some(ape) = m.code_ape {
                assert!(ape_valide(ape), "{} : APE {ape}", m.code);
            }
        }
        // Chaque catalogue de départ du bâtiment est proposé par au moins un métier.
        for depart in [Depart::Menuiserie, Depart::Electricite, Depart::Plomberie, Depart::Chauffage, Depart::Maconnerie, Depart::PlatreriePeinture] {
            assert!(METIERS.iter().any(|m| m.depart == Some(depart)), "{depart:?}");
        }
        assert_eq!(metier_de("electricite").map(|m| m.adresse_intervention), Some(true));
        assert!(metier_de("inconnu").is_none());
    }
}
