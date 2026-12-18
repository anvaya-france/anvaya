//! Correspondance entre les colonnes d'un fichier de tarifs et ce qu'anvaya importe :
//! ligne d'en-tête, noms de colonnes, reconnaissance automatique (colonnes FAB-DIS, sinon
//! intitulés courants), réglages mémorisés par catalogue. Une colonne se désigne par son
//! intitulé : la correspondance survit à des colonnes déplacées.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::fichier::Lecture;
use super::valeurs::Cellule;

/// Ce qu'une colonne peut alimenter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Champ {
    Reference,
    Designation,
    Description,
    Prix,
    QuantitePrix,
    Unite,
    Ean,
    Tva,
    Famille1,
    LibelleFamille1,
    Famille2,
    LibelleFamille2,
    Famille3,
    LibelleFamille3,
    Marque,
    ReferenceFabricant,
    DatePrix,
    Etat,
}

impl Champ {
    pub const TOUS: [Champ; 18] = [
        Champ::Reference,
        Champ::Designation,
        Champ::Description,
        Champ::Prix,
        Champ::QuantitePrix,
        Champ::Unite,
        Champ::Ean,
        Champ::Tva,
        Champ::Famille1,
        Champ::LibelleFamille1,
        Champ::Famille2,
        Champ::LibelleFamille2,
        Champ::Famille3,
        Champ::LibelleFamille3,
        Champ::Marque,
        Champ::ReferenceFabricant,
        Champ::DatePrix,
        Champ::Etat,
    ];

    /// Message qui demande la colonne du champ (une phrase entière par champ).
    pub fn colonne_a_choisir(self) -> String {
        match self {
            Champ::Reference => crate::tr!("Choisissez la colonne de la référence."),
            Champ::Designation => crate::tr!("Choisissez la colonne de la désignation."),
            Champ::Description => crate::tr!("Choisissez la colonne de la description."),
            Champ::Prix => crate::tr!("Choisissez la colonne du prix public."),
            Champ::QuantitePrix => crate::tr!("Choisissez la colonne de la quantité de prix."),
            Champ::Unite => crate::tr!("Choisissez la colonne de l'unité."),
            Champ::Ean => crate::tr!("Choisissez la colonne de l'EAN."),
            Champ::Tva => crate::tr!("Choisissez la colonne de la TVA."),
            Champ::Famille1 => crate::tr!("Choisissez la colonne de la famille."),
            Champ::LibelleFamille1 => crate::tr!("Choisissez la colonne du libellé de la famille."),
            Champ::Famille2 => crate::tr!("Choisissez la colonne de la sous-famille."),
            Champ::LibelleFamille2 => crate::tr!("Choisissez la colonne du libellé de la sous-famille."),
            Champ::Famille3 => crate::tr!("Choisissez la colonne de la sous-sous-famille."),
            Champ::LibelleFamille3 => crate::tr!("Choisissez la colonne du libellé de la sous-sous-famille."),
            Champ::Marque => crate::tr!("Choisissez la colonne de la marque."),
            Champ::ReferenceFabricant => crate::tr!("Choisissez la colonne de la référence du fabricant."),
            Champ::DatePrix => crate::tr!("Choisissez la colonne de la date du prix."),
            Champ::Etat => crate::tr!("Choisissez la colonne de l'état."),
        }
    }

    /// Champs sans lesquels rien ne s'importe.
    pub fn obligatoire(self) -> bool {
        matches!(self, Champ::Reference | Champ::Designation | Champ::Prix)
    }

    /// Colonnes FAB-DIS (onglet Commerce, 2.3 et 3.0), la première renseignée l'emporte.
    fn fabdis(self) -> &'static [&'static str] {
        match self {
            Champ::Reference => &["REFCIALE"],
            Champ::Designation => &["LIBELLE80", "LIBELLE40", "LIBELLE30"],
            Champ::Description => &["LIBELLE240"],
            Champ::Prix => &["TARIF"],
            Champ::QuantitePrix => &["QT"],
            Champ::Unite => &["UB"],
            Champ::Ean => &["GTIN13"],
            Champ::Tva => &["TVA"],
            Champ::Famille1 => &["FAM1"],
            Champ::LibelleFamille1 => &["FAM1L"],
            Champ::Famille2 => &["FAM2"],
            Champ::LibelleFamille2 => &["FAM2L"],
            Champ::Famille3 => &["FAM3"],
            Champ::LibelleFamille3 => &["FAM3L"],
            Champ::Marque => &["MARQUE"],
            Champ::ReferenceFabricant => &[],
            Champ::DatePrix => &["DATETARIF", "DATEAPPLI"],
            Champ::Etat => &["STA"],
        }
    }

    /// Intitulés courants (normalisés : minuscules, sans accents, lettres et chiffres).
    fn alias(self) -> &'static [&'static str] {
        match self {
            Champ::Reference => &[
                "reference", "ref", "refciale", "code", "codearticle", "referencearticle", "refarticle", "referencefournisseur",
                "reffournisseur", "article", "sku",
            ],
            Champ::Designation => &["designation", "libelle", "libelle80", "intitule", "nom", "denomination", "libellearticle"],
            Champ::Description => &["description", "descriptif", "libellelong", "libelle240", "descriptionlongue"],
            Champ::Prix => &[
                "prixpublic", "prixpublicht", "prix", "prixht", "tarif", "tarifht", "tarifpublic", "puht", "prixunitaire", "prixunitaireht",
                "prixbrut", "prixbrutht", "prixcatalogue",
            ],
            Champ::QuantitePrix => &["qt", "quantiteprix", "prixpour", "parquantite", "quantitedeprix", "uniteprix"],
            Champ::Unite => &["unite", "ub", "uv", "unitevente", "unitedevente", "unitedemesure"],
            Champ::Ean => &["ean", "ean13", "gtin", "gtin13", "codebarre", "codebarres", "codeean"],
            Champ::Tva => &["tva", "tauxtva", "tauxdetva"],
            Champ::Famille1 => &["fam1", "famille", "famille1", "codefamille", "codefamille1"],
            Champ::LibelleFamille1 => &["fam1l", "libellefamille", "libellefamille1"],
            Champ::Famille2 => &["fam2", "sousfamille", "famille2", "codesousfamille", "codefamille2"],
            Champ::LibelleFamille2 => &["fam2l", "libellesousfamille", "libellefamille2"],
            Champ::Famille3 => &["fam3", "famille3", "soussousfamille", "codefamille3"],
            Champ::LibelleFamille3 => &["fam3l", "libellefamille3", "libellesoussousfamille"],
            Champ::Marque => &["marque", "brand"],
            Champ::ReferenceFabricant => &["referencefabricant", "reffabricant", "refconstructeur", "referenceconstructeur"],
            Champ::DatePrix => &["datetarif", "dateprix", "dateapplication", "dateappli", "date"],
            Champ::Etat => &["sta", "etat", "statut"],
        }
    }
}

/// Réglages d'un import, mémorisés par catalogue après un import réussi.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReglagesImport {
    #[serde(default)]
    pub lecture: Lecture,
    /// Champ → intitulés de colonnes (le premier renseigné l'emporte).
    #[serde(default)]
    pub colonnes: BTreeMap<Champ, Vec<String>>,
    /// Unité du fichier (en majuscules) → unité d'anvaya.
    #[serde(default)]
    pub unites: BTreeMap<String, i64>,
    /// Taux du fichier (centièmes de %, en texte) → taux d'anvaya, ou vide : sans TVA.
    #[serde(default)]
    pub tva: BTreeMap<String, Option<i64>>,
    /// Unité des lignes sans unité.
    #[serde(default)]
    pub unite_defaut: Option<i64>,
}

/// Intitulé normalisé : minuscules sans accents, lettres et chiffres seulement.
pub fn normaliser(intitule: &str) -> String {
    crate::commun::pays::sans_accents(intitule).to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// Lettre de colonne Excel : 0 → A, 26 → AA.
pub fn lettre(mut i: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (i % 26) as u8) as char);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    s
}

/// Ligne d'en-tête (position dans `lignes`) : celle demandée (numéro de ligne), sinon celle
/// qui contient REFCIALE (FAB-DIS), sinon, parmi les 20 premières, celle qui a le plus de
/// cellules de texte.
pub fn ligne_entete(lignes: &[(usize, Vec<Cellule>)], demandee: Option<usize>) -> Option<usize> {
    if let Some(n) = demandee {
        return lignes.iter().position(|(numero, _)| *numero == n);
    }
    let premieres = &lignes[..lignes.len().min(20)];
    if let Some(i) = premieres
        .iter()
        .position(|(_, cellules)| cellules.iter().any(|c| matches!(c, Cellule::Texte(t) if t.trim().eq_ignore_ascii_case("REFCIALE"))))
    {
        return Some(i);
    }
    let texte = |cellules: &Vec<Cellule>| {
        cellules
            .iter()
            .filter(|c| match c {
                Cellule::Texte(t) => super::valeurs::decimal(t, true).is_none() && !t.trim().is_empty(),
                _ => false,
            })
            .count()
    };
    let mut meilleure: Option<(usize, usize)> = None;
    for (i, (_, cellules)) in premieres.iter().enumerate() {
        let n = texte(cellules);
        if n > 0 && meilleure.is_none_or(|(_, m)| n > m) {
            meilleure = Some((i, n));
        }
    }
    meilleure.map(|(i, _)| i)
}

/// Intitulés des colonnes : vides → « Colonne F », doublons → « Prix (2) ».
pub fn intitules(entete: &[Cellule], largeur: usize) -> Vec<String> {
    // Noms pris et prochain numéro par intitulé : linéaire (audit : mille colonnes « Prix »
    // rendaient l'analyse cubique).
    let mut noms: Vec<String> = Vec::new();
    let mut pris: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut suivants: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for i in 0..largeur.max(entete.len()) {
        let brut = entete.get(i).map(Cellule::texte).unwrap_or_default();
        let base = if brut.trim().is_empty() { format!("Colonne {}", lettre(i)) } else { brut.trim().to_string() };
        let mut nom = base.clone();
        let suivant = suivants.entry(base.to_ascii_lowercase()).or_insert(2);
        while pris.contains(&nom.to_ascii_lowercase()) {
            nom = format!("{base} ({suivant})");
            *suivant += 1;
        }
        pris.insert(nom.to_ascii_lowercase());
        noms.push(nom);
    }
    noms
}

/// Le fichier suit-il FAB-DIS (colonne REFCIALE) ?
pub fn est_fabdis(intitules: &[String]) -> bool {
    intitules.iter().any(|i| i.eq_ignore_ascii_case("REFCIALE"))
}

/// Correspondance proposée : colonnes FAB-DIS si le fichier en suit l'écriture, sinon par
/// intitulés courants ; une colonne ne sert qu'à un champ.
pub fn proposer(intitules: &[String]) -> BTreeMap<Champ, Vec<String>> {
    let mut colonnes: BTreeMap<Champ, Vec<String>> = BTreeMap::new();
    if est_fabdis(intitules) {
        for champ in Champ::TOUS {
            let trouvees: Vec<String> =
                champ.fabdis().iter().filter_map(|code| intitules.iter().find(|i| i.eq_ignore_ascii_case(code)).cloned()).collect();
            if !trouvees.is_empty() {
                colonnes.insert(champ, trouvees);
            }
        }
        return colonnes;
    }
    let normalises: Vec<String> = intitules.iter().map(|i| normaliser(i)).collect();
    let mut prises = vec![false; intitules.len()];
    for champ in Champ::TOUS {
        for alias in champ.alias() {
            if let Some(i) = normalises.iter().enumerate().position(|(i, n)| !prises[i] && n == alias) {
                prises[i] = true;
                colonnes.insert(champ, vec![intitules[i].clone()]);
                break;
            }
        }
    }
    colonnes
}

/// Positions des colonnes de chaque champ ; erreur si un intitulé n'est plus dans le fichier
/// ou si un champ obligatoire n'a pas de colonne.
pub fn positions(colonnes: &BTreeMap<Champ, Vec<String>>, intitules: &[String]) -> Result<BTreeMap<Champ, Vec<usize>>, String> {
    let mut positions = BTreeMap::new();
    for (champ, noms) in colonnes {
        let mut liste = Vec::new();
        for nom in noms {
            match intitules.iter().position(|i| i.eq_ignore_ascii_case(nom)) {
                Some(p) => liste.push(p),
                None => return Err(crate::tr!("La colonne « {nom} » n'est plus dans le fichier : vérifiez la correspondance.", nom = nom)),
            }
        }
        if !liste.is_empty() {
            positions.insert(*champ, liste);
        }
    }
    for champ in Champ::TOUS.into_iter().filter(|c| c.obligatoire()) {
        if !positions.contains_key(&champ) {
            return Err(champ.colonne_a_choisir());
        }
    }
    Ok(positions)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> Cellule {
        Cellule::Texte(s.into())
    }

    #[test]
    fn entete_et_intitules() {
        let lignes = vec![
            (1, vec![t("Tarif Scierie du Jura 2026")]),
            (2, vec![]),
            (3, vec![t("Référence"), t("Désignation"), t("Prix public HT"), t(""), t("Prix")]),
            (4, vec![t("CHE-27"), t("Chêne"), t("1 850,00")]),
        ];
        let i = ligne_entete(&lignes, None).unwrap();
        assert_eq!(lignes[i].0, 3);
        assert_eq!(intitules(&lignes[i].1, 6), ["Référence", "Désignation", "Prix public HT", "Colonne D", "Prix", "Colonne F"]);
        assert_eq!(intitules(&[t("Prix"), t("prix")], 2), ["Prix", "prix (2)"]);
        assert_eq!(ligne_entete(&lignes, Some(4)), Some(3));
        assert_eq!(ligne_entete(&lignes, Some(9)), None);
        let fabdis = vec![(1, vec![t("Notice"), t("Catalogue"), t("Fabricant")]), (2, vec![t("REFCIALE"), t("LIBELLE80")])];
        assert_eq!(ligne_entete(&fabdis, None), Some(1), "REFCIALE l'emporte");
        assert_eq!((lettre(0), lettre(25), lettre(26), lettre(27)), ("A".into(), "Z".into(), "AA".into(), "AB".into()));
    }

    #[test]
    fn correspondance_proposee() {
        let generique: Vec<String> = ["Réf.", "Libellé", "Prix public HT", "Unité", "Famille", "Sous-famille", "EAN 13", "Taux TVA"].map(String::from).to_vec();
        let c = proposer(&generique);
        assert_eq!(c.get(&Champ::Reference), Some(&vec!["Réf.".to_string()]));
        assert_eq!(c.get(&Champ::Designation), Some(&vec!["Libellé".to_string()]));
        assert_eq!(c.get(&Champ::Prix), Some(&vec!["Prix public HT".to_string()]));
        assert_eq!(c.get(&Champ::Famille2), Some(&vec!["Sous-famille".to_string()]));
        assert_eq!(c.get(&Champ::Ean), Some(&vec!["EAN 13".to_string()]));
        assert_eq!(c.get(&Champ::Tva), Some(&vec!["Taux TVA".to_string()]));
        let fabdis: Vec<String> = ["MARQUE", "REFCIALE", "LIBELLE30", "LIBELLE80", "TARIF", "QT", "UB", "FAM1", "FAM1L", "STA", "DATETARIF"].map(String::from).to_vec();
        let c = proposer(&fabdis);
        assert_eq!(c.get(&Champ::Designation), Some(&vec!["LIBELLE80".to_string(), "LIBELLE30".to_string()]));
        assert_eq!(c.get(&Champ::QuantitePrix), Some(&vec!["QT".to_string()]));
        let p = positions(&c, &fabdis).unwrap();
        assert_eq!(p[&Champ::Prix], vec![4]);
        let mut sans_prix = c.clone();
        sans_prix.remove(&Champ::Prix);
        assert_eq!(positions(&sans_prix, &fabdis).unwrap_err(), "Choisissez la colonne du prix public.");
        let mut disparue = c;
        disparue.insert(Champ::Ean, vec!["GTIN13".into()]);
        assert!(positions(&disparue, &fabdis).unwrap_err().contains("« GTIN13 » n'est plus dans le fichier"));
    }
}
