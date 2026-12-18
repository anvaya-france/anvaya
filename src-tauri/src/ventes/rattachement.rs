//! Sous-lignes rattachées d'un document de vente (étape C4b, règles : docs/prix.md).
//!
//! Une sous-ligne se rattache à une ligne d'article :
//! - **éco-contribution** (ligne libre) : quantité = celle de la ligne + ses unités offertes,
//!   jamais remisée, même TVA ; sous une ligne d'article ou sous un article lié obligatoire ;
//! - **unités offertes** (même article, 0 €) : sous une ligne d'article de premier niveau ;
//! - **article lié obligatoire** : sous une ligne d'article de premier niveau ; prix et TVA
//!   propres, quantité = celle de la ligne × la quantité du lien ;
//! - **article ajouté par la configuration** (étape C7a, pose…) : sous une ligne d'article
//!   configurée de premier niveau ; comme un article obligatoire (quantité = celle de la ligne ×
//!   la quantité par produit de la configuration).
//!
//! Dans la saisie, une sous-ligne suit sa ligne (avec les autres sous-lignes de celle-ci) et la
//! désigne par sa position (`rattachee_a`) : une nouvelle ligne n'a pas encore d'identifiant.
//! Le serveur aligne l'éco-contribution et les unités offertes sur leur ligne.
//!
//! Étape C4b-2 : les transferts (bon de livraison, factures, avoirs) reprennent les groupes par
//! `reprendre`. Une sous-ligne dont la ligne n'est pas reprise est **détachée** (unités offertes
//! livrées après leur article, article obligatoire seul) ; son éco-contribution la suit.

use serde::{Deserialize, Serialize};

use super::model::{Ligne, SaisieLigne};
use crate::commun::calcul::TypeLigne;
use crate::commun::format;
use crate::commun::saisie::texte_sql;
use crate::error::{AppError, Resultat};
use crate::i18n::Langue;
use crate::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rattachement {
    EcoContribution,
    QuantiteOfferte,
    Obligatoire,
    /// Article ajouté par une règle de la configuration de la ligne (étape C7a).
    AjoutConfiguration,
}

impl Rattachement {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EcoContribution => "eco_contribution",
            Self::QuantiteOfferte => "quantite_offerte",
            Self::Obligatoire => "obligatoire",
            Self::AjoutConfiguration => "ajout_configuration",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "eco_contribution" => Self::EcoContribution,
            "quantite_offerte" => Self::QuantiteOfferte,
            "obligatoire" => Self::Obligatoire,
            "ajout_configuration" => Self::AjoutConfiguration,
            _ => return None,
        })
    }
}
texte_sql!(Rattachement);

/// `message` : la phrase entière, avec son « Ligne {numero} : ».
fn erreur<T>(i: usize, message: String) -> Resultat<T> {
    Err(AppError::validation(format!("lignes.{i}"), message))
}

/// Ancêtres d'une ligne (parent, grand-parent), positions dans la saisie.
fn ancetres(lignes: &[SaisieLigne], i: usize) -> Vec<usize> {
    let mut liste = Vec::new();
    let mut courante = lignes[i].rattachee_a;
    while let Some(p) = courante {
        if p >= lignes.len() || liste.contains(&p) || liste.len() > 2 {
            break;
        }
        liste.push(p);
        courante = lignes[p].rattachee_a;
    }
    liste
}

/// Structure des sous-lignes : chacune suit sa ligne, dans le groupe de celle-ci, avec le
/// bon type et à la bonne profondeur.
pub fn verifier(lignes: &[SaisieLigne]) -> Resultat<()> {
    for (i, l) in lignes.iter().enumerate() {
        let (r, p) = match (l.rattachement, l.rattachee_a) {
            (None, None) => continue,
            (Some(r), Some(p)) => (r, p),
            _ => return erreur(i, tr!("Ligne {numero} : sous-ligne sans sa ligne.", numero = i + 1)),
        };
        if p >= i {
            return erreur(i, tr!("Ligne {numero} : une sous-ligne suit la ligne à laquelle elle se rattache.", numero = i + 1));
        }
        // Toutes les lignes entre la ligne et sa sous-ligne font partie du même groupe.
        for j in p + 1..i {
            if !ancetres(lignes, j).contains(&p) {
                return erreur(j, tr!("Ligne {numero} : elle sépare une ligne de ses sous-lignes.", numero = j + 1));
            }
        }
        let parent = &lignes[p];
        let parent_article = parent.type_ligne == TypeLigne::Article;
        match r {
            Rattachement::EcoContribution => {
                if l.type_ligne != TypeLigne::Libre {
                    return erreur(i, tr!("Ligne {numero} : une éco-contribution est une ligne libre.", numero = i + 1));
                }
                if !parent_article || !matches!(parent.rattachement, None | Some(Rattachement::Obligatoire | Rattachement::AjoutConfiguration)) {
                    return erreur(i, tr!("Ligne {numero} : une éco-contribution se rattache à une ligne d'article.", numero = i + 1));
                }
            }
            Rattachement::QuantiteOfferte => {
                if l.type_ligne != TypeLigne::Article || !parent_article || parent.rattachement.is_some() {
                    return erreur(i, tr!("Ligne {numero} : des unités offertes se rattachent à une ligne d'article.", numero = i + 1));
                }
                if l.article_id != parent.article_id {
                    return erreur(i, tr!("Ligne {numero} : les unités offertes sont du même article que leur ligne.", numero = i + 1));
                }
            }
            Rattachement::Obligatoire => {
                if l.type_ligne != TypeLigne::Article || !parent_article || parent.rattachement.is_some() {
                    return erreur(i, tr!("Ligne {numero} : un article obligatoire se rattache à une ligne d'article.", numero = i + 1));
                }
            }
            Rattachement::AjoutConfiguration => {
                if l.type_ligne != TypeLigne::Article || !parent_article || parent.rattachement.is_some() || parent.configuration.is_none() {
                    return erreur(i, tr!("Ligne {numero} : un article ajouté par la configuration se rattache à une ligne d'article configurée.", numero = i + 1));
                }
            }
        }
    }
    Ok(())
}

/// « dont 1 offert », « dont 2 offerts », « dont 0,5 offert », dans la langue du document.
pub fn designation_offerte(langue: Langue, quantite: i64) -> String {
    let n = format::quantite(langue, quantite);
    if quantite > 1000 {
        tr!(langue; "dont {quantite} offerts", quantite = n)
    } else {
        tr!(langue; "dont {quantite} offert", quantite = n)
    }
}

/// Unités offertes détachées de leur ligne : « Vis inox 5×50 (boîte) - 1 offert », dans la
/// langue du document.
pub fn designation_offerte_detachee(langue: Langue, article: &str, quantite: i64) -> String {
    let article = article.lines().next().unwrap_or("").trim();
    let n = format::quantite(langue, quantite);
    match (article.is_empty(), quantite > 1000) {
        (true, false) => tr!(langue; "Unités offertes - {quantite} offert", quantite = n),
        (true, true) => tr!(langue; "Unités offertes - {quantite} offerts", quantite = n),
        (false, false) => tr!(langue; "{article} - {quantite} offert", article = article, quantite = n),
        (false, true) => tr!(langue; "{article} - {quantite} offerts", article = article, quantite = n),
    }
}

/// Aligne les sous-lignes sur leur ligne : l'éco-contribution prend la quantité de la ligne et
/// de ses unités offertes, sa TVA, son avancement et son unité, sans remise, au coût de son
/// prix (la marge ne bouge pas) ; les unités offertes sont à 0 €, sans remise, désignées dans
/// la langue du document (`langue`).
pub fn aligner(langue: Langue, lignes: &mut [SaisieLigne]) {
    for i in 0..lignes.len() {
        let (Some(r), Some(p)) = (lignes[i].rattachement, lignes[i].rattachee_a) else { continue };
        if p >= lignes.len() {
            continue;
        }
        match r {
            Rattachement::EcoContribution => {
                let offertes: i64 = lignes
                    .iter()
                    .filter(|x| x.rattachee_a == Some(p) && x.rattachement == Some(Rattachement::QuantiteOfferte))
                    .map(|x| x.quantite)
                    .sum();
                let parent = lignes[p].clone();
                let l = &mut lignes[i];
                l.quantite = parent.quantite + offertes;
                l.remise = 0;
                l.taux_tva_id = parent.taux_tva_id;
                l.taux_tva_fige = parent.taux_tva_fige;
                l.avancement = parent.avancement;
                l.unite = parent.unite.clone();
                l.cout_unitaire = Some(l.prix_unitaire);
            }
            Rattachement::QuantiteOfferte => {
                // Le même article que sa ligne : son coût suit (audit : après un changement de
                // quantité, il gardait le premier coût et faussait la marge).
                let cout = lignes[p].cout_unitaire;
                let l = &mut lignes[i];
                if cout.is_some() {
                    l.cout_unitaire = cout;
                }
                l.prix_unitaire = 0;
                l.remise = 0;
                l.designation = designation_offerte(langue, l.quantite);
            }
            Rattachement::Obligatoire | Rattachement::AjoutConfiguration => {}
        }
    }
}

/// Garde les lignes retenues (une sous-ligne part avec sa ligne) et renumérote les positions.
pub fn retenir(lignes: Vec<SaisieLigne>, garder: impl Fn(&SaisieLigne) -> bool) -> Vec<SaisieLigne> {
    let mut gardee = vec![false; lignes.len()];
    let mut nouvelle = vec![0usize; lignes.len()];
    let mut n = 0;
    for (i, l) in lignes.iter().enumerate() {
        let parent_garde = l.rattachee_a.is_none_or(|p| p < i && gardee[p]);
        if garder(l) && parent_garde {
            gardee[i] = true;
            nouvelle[i] = n;
            n += 1;
        }
    }
    lignes
        .into_iter()
        .enumerate()
        .filter(|(i, _)| gardee[*i])
        .map(|(_, mut l)| {
            l.rattachee_a = l.rattachee_a.map(|p| nouvelle[p]);
            l
        })
        .collect()
}

/// Saisie des lignes enregistrées : identifiants de lignes rattachées → positions.
pub fn saisies_depuis(lignes: &[Ligne]) -> Vec<SaisieLigne> {
    lignes
        .iter()
        .map(|l| SaisieLigne {
            rattachee_a: l.ligne_rattachee_id.and_then(|id| lignes.iter().position(|x| x.id == id)),
            ..SaisieLigne::depuis(l)
        })
        .collect()
}

/// Titres d'une reprise : tous ceux que `choix` garde, ou seulement ceux suivis d'une ligne
/// gardée de leur section (bon de livraison, facture aux quantités).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Titres {
    Tous,
    SiSuivis,
}

/// Lignes d'un nouveau document reprises d'un document enregistré, groupes compris.
///
/// `choix` décide de chaque ligne (gardée avec ses valeurs, ou laissée). Puis, dans l'ordre :
/// - une **éco-contribution** suit sa ligne si celle-ci est gardée ; sinon, sous une ligne de
///   premier niveau, elle suit les unités offertes gardées de cette ligne (détachées) ; sinon
///   elle est laissée ;
/// - des **unités offertes**, un **article obligatoire** ou **ajouté par la configuration** dont
///   la ligne est laissée sont détachés (lignes ordinaires) ; les unités offertes restent à 0 € sous une désignation
///   « article - N offert(s) ».
///
/// Chaque ligne de premier niveau est suivie de ses sous-lignes gardées, dans l'ordre d'origine.
pub fn reprendre(sources: &[Ligne], titres: Titres, mut choix: impl FnMut(&Ligne) -> Option<SaisieLigne>) -> Vec<SaisieLigne> {
    let n = sources.len();
    let parent: Vec<Option<usize>> = sources
        .iter()
        .map(|l| l.ligne_rattachee_id.and_then(|id| sources.iter().position(|x| x.id == id)))
        .collect();
    let mut gardees: Vec<Option<SaisieLigne>> = sources.iter().map(&mut choix).collect();
    let mut ancre: Vec<Option<usize>> = vec![None; n];
    for i in 0..n {
        if gardees[i].is_none() {
            continue;
        }
        let (Some(r), Some(p)) = (sources[i].rattachement, parent[i]) else {
            if let Some(l) = gardees[i].as_mut() {
                l.rattachement = None;
            }
            continue;
        };
        if gardees[p].is_some() {
            ancre[i] = Some(p);
            if let Some(l) = gardees[i].as_mut() {
                l.rattachement = Some(r);
            }
            continue;
        }
        match r {
            Rattachement::EcoContribution => {
                let offertes = (0..n).find(|&j| {
                    parent[j] == Some(p) && sources[j].rattachement == Some(Rattachement::QuantiteOfferte) && gardees[j].is_some()
                });
                match offertes {
                    Some(j) if parent[p].is_none() => ancre[i] = Some(j),
                    _ => gardees[i] = None,
                }
            }
            Rattachement::QuantiteOfferte | Rattachement::Obligatoire | Rattachement::AjoutConfiguration => {
                if let Some(l) = gardees[i].as_mut() {
                    l.rattachement = None;
                    if r == Rattachement::QuantiteOfferte {
                        l.prix_unitaire = 0;
                        l.remise = 0;
                        // Désignation provisoire en français : l'enregistrement la récrit dans la
                        // langue du document (`repo::offertes_detachees`).
                        l.designation = designation_offerte_detachee(Langue::Fr, &sources[p].designation, l.quantite);
                    }
                }
            }
        }
    }
    let mut sortie: Vec<SaisieLigne> = Vec::new();
    let mut nouvelle = vec![0usize; n];
    let mut titre: Option<SaisieLigne> = None;
    for i in 0..n {
        if ancre[i].is_some() {
            continue;
        }
        let Some(ligne) = gardees[i].take() else { continue };
        if titres == Titres::SiSuivis {
            if ligne.type_ligne == TypeLigne::Titre {
                titre = Some(ligne);
                continue;
            }
            if ligne.type_ligne.a_un_montant() {
                if let Some(t) = titre.take() {
                    sortie.push(t);
                }
            }
        }
        poser(i, ligne, &ancre, &mut gardees, &mut nouvelle, &mut sortie);
    }
    debug_assert!(verifier(&sortie).is_ok(), "reprise mal formée : {:?}", verifier(&sortie));
    sortie
}

/// Pose une ligne puis ses sous-lignes gardées (profondeur d'abord).
fn poser(i: usize, mut ligne: SaisieLigne, ancre: &[Option<usize>], gardees: &mut [Option<SaisieLigne>], nouvelle: &mut [usize], sortie: &mut Vec<SaisieLigne>) {
    ligne.rattachee_a = ancre[i].map(|a| nouvelle[a]);
    nouvelle[i] = sortie.len();
    sortie.push(ligne);
    for j in 0..ancre.len() {
        if ancre[j] == Some(i) {
            if let Some(enfant) = gardees[j].take() {
                poser(j, enfant, ancre, gardees, nouvelle, sortie);
            }
        }
    }
}

/// Lignes de plusieurs reprises mises bout à bout (positions décalées).
pub fn concatener(parties: Vec<Vec<SaisieLigne>>) -> Vec<SaisieLigne> {
    let mut sortie: Vec<SaisieLigne> = Vec::new();
    for partie in parties {
        let decalage = sortie.len();
        sortie.extend(partie.into_iter().map(|mut l| {
            l.rattachee_a = l.rattachee_a.map(|p| p + decalage);
            l
        }));
    }
    sortie
}

#[cfg(test)]
mod tests {
    use super::*;

    fn article(id: i64, quantite: i64) -> SaisieLigne {
        SaisieLigne { type_ligne: TypeLigne::Article, article_id: Some(id), quantite, prix_unitaire: 100_000, remise: 500, taux_tva_id: Some(1), ..Default::default() }
    }

    fn sous(type_ligne: TypeLigne, r: Rattachement, p: usize, article_id: Option<i64>) -> SaisieLigne {
        SaisieLigne { type_ligne, rattachement: Some(r), rattachee_a: Some(p), article_id, quantite: 1000, prix_unitaire: 5_000, remise: 300, ..Default::default() }
    }

    #[test]
    fn structure_des_sous_lignes() {
        let eco = |p| sous(TypeLigne::Libre, Rattachement::EcoContribution, p, None);
        let offert = |p, a| sous(TypeLigne::Article, Rattachement::QuantiteOfferte, p, Some(a));
        let oblig = |p, a| sous(TypeLigne::Article, Rattachement::Obligatoire, p, Some(a));
        // Ligne, offert, obligatoire (et son éco), éco de la ligne : correct.
        let bon = vec![article(1, 10_000), offert(0, 1), oblig(0, 2), eco(2), eco(0), article(3, 1000)];
        assert!(verifier(&bon).is_ok());
        // Sous-ligne avant sa ligne, sans ligne, coupée de sa ligne, mauvais type, mauvaise profondeur.
        assert_eq!(champ(verifier(&[article(1, 1000), SaisieLigne { rattachee_a: Some(0), ..article(2, 1000) }])), "lignes.1");
        assert_eq!(champ(verifier(&[eco(1), article(1, 1000)])), "lignes.0");
        assert_eq!(champ(verifier(&[article(1, 1000), article(2, 1000), eco(0)])), "lignes.1");
        assert_eq!(champ(verifier(&[article(1, 1000), sous(TypeLigne::Article, Rattachement::EcoContribution, 0, Some(1))])), "lignes.1");
        assert_eq!(champ(verifier(&[article(1, 1000), offert(0, 9)])), "lignes.1", "autre article");
        assert_eq!(champ(verifier(&[article(1, 1000), oblig(0, 2), oblig(1, 3)])), "lignes.2", "pas d'obligatoire d'obligatoire");
        assert_eq!(champ(verifier(&[article(1, 1000), offert(0, 1), eco(1)])), "lignes.2", "pas d'éco sous des unités offertes");
        // Article ajouté par la configuration (et son éco) : seulement sous une ligne configurée.
        let ajout = |p, a| sous(TypeLigne::Article, Rattachement::AjoutConfiguration, p, Some(a));
        let configuree = SaisieLigne { configuration: Some(serde_json::json!({ "version": 1 })), ..article(1, 2000) };
        assert!(verifier(&[configuree.clone(), ajout(0, 4), eco(1), eco(0)]).is_ok());
        assert_eq!(champ(verifier(&[article(1, 1000), ajout(0, 4)])), "lignes.1", "ligne non configurée");
        assert_eq!(champ(verifier(&[configuree, oblig(0, 2), ajout(1, 4)])), "lignes.2", "pas sous une sous-ligne");
    }

    fn champ(r: Resultat<()>) -> String {
        match r {
            Err(AppError::Validation { champ, .. }) => champ,
            autre => panic!("erreur attendue : {autre:?}"),
        }
    }

    fn enregistree(id: i64, type_ligne: TypeLigne, r: Option<Rattachement>, parent: Option<i64>, designation: &str, quantite: i64) -> Ligne {
        Ligne {
            id,
            type_ligne,
            article_id: (type_ligne == TypeLigne::Article).then_some(id),
            code: None,
            designation: designation.into(),
            description: None,
            unite: Some("u".into()),
            nature: None,
            quantite,
            prix_unitaire: 50_000,
            remise: 0,
            taux_tva_id: Some(1),
            taux_tva: 2000,
            cout_unitaire: None,
            montant: None,
            tva: None,
            avancement: None,
            total_ht: None,
            ligne_source_id: None,
            ligne_pilote_id: None,
            document_deduit_id: None,
            compte_vente: None,
            rattachement: r,
            ligne_rattachee_id: parent,
            configuration: None,
        }
    }

    /// Titre, P (vis ×12), F (1 offert), E (éco de P), M (obligatoire), Me (éco de M), L (libre).
    fn groupe() -> Vec<Ligne> {
        use Rattachement::*;
        let mut f = enregistree(3, TypeLigne::Article, Some(QuantiteOfferte), Some(2), "dont 1 offert", 1000);
        f.article_id = Some(2);
        vec![
            enregistree(1, TypeLigne::Titre, None, None, "Fournitures", 0),
            enregistree(2, TypeLigne::Article, None, None, "Vis inox 5×50 (boîte)\nInox A2", 12_000),
            f,
            enregistree(4, TypeLigne::Libre, Some(EcoContribution), Some(2), "dont éco-contribution ameublement", 13_000),
            enregistree(5, TypeLigne::Article, Some(Obligatoire), Some(2), "Lambourde", 4000),
            enregistree(6, TypeLigne::Libre, Some(EcoContribution), Some(5), "dont éco-contribution PMCB", 4000),
            enregistree(7, TypeLigne::Libre, None, None, "Déplacement", 1000),
        ]
    }

    fn copie(l: &Ligne) -> SaisieLigne {
        SaisieLigne { rattachement: l.rattachement, ..SaisieLigne::depuis(l) }
    }

    fn resume(lignes: &[SaisieLigne]) -> Vec<(String, Option<Rattachement>, Option<usize>)> {
        lignes.iter().map(|l| (l.designation.clone(), l.rattachement, l.rattachee_a)).collect()
    }

    #[test]
    fn reprise_des_groupes() {
        use Rattachement::*;
        let sources = groupe();
        // Tout gardé : même structure.
        let tout = reprendre(&sources, Titres::Tous, |l| Some(copie(l)));
        assert_eq!(tout.len(), 7);
        assert_eq!(tout.iter().map(|l| l.rattachee_a).collect::<Vec<_>>(), vec![None, None, Some(1), Some(1), Some(1), Some(4), None]);
        assert!(verifier(&tout).is_ok());
        // Ligne laissée : unités offertes et obligatoire détachés, l'éco suit les unités offertes.
        let sans_p = reprendre(&sources, Titres::SiSuivis, |l| (l.id != 2).then(|| copie(l)));
        assert_eq!(
            resume(&sans_p),
            vec![
                ("Fournitures".into(), None, None),
                ("Vis inox 5×50 (boîte) - 1 offert".into(), None, None),
                ("dont éco-contribution ameublement".into(), Some(EcoContribution), Some(1)),
                ("Lambourde".into(), None, None),
                ("dont éco-contribution PMCB".into(), Some(EcoContribution), Some(3)),
                ("Déplacement".into(), None, None),
            ]
        );
        assert_eq!((sans_p[1].prix_unitaire, sans_p[1].remise), (0, 0));
        assert!(verifier(&sans_p).is_ok());
        // Après alignement, l'éco des unités détachées porte sur leur seule quantité.
        let mut alignees = sans_p.clone();
        aligner(Langue::Fr, &mut alignees);
        assert_eq!(alignees[2].quantite, 1000);
        // Unités offertes laissées : l'éco reste sous sa ligne.
        let sans_f = reprendre(&sources, Titres::Tous, |l| (l.id != 3).then(|| copie(l)));
        assert_eq!(sans_f.iter().map(|l| l.rattachee_a).collect::<Vec<_>>(), vec![None, None, Some(1), Some(1), Some(3), None]);
        // Ligne et unités offertes laissées : l'éco part aussi ; le titre attend une ligne suivie.
        let seuls = reprendre(&sources, Titres::SiSuivis, |l| matches!(l.id, 1 | 4 | 7).then(|| copie(l)));
        assert_eq!(resume(&seuls), vec![("Fournitures".into(), None, None), ("Déplacement".into(), None, None)]);
        let sans_titre = reprendre(&sources, Titres::SiSuivis, |l| matches!(l.id, 1 | 4).then(|| copie(l)));
        assert!(sans_titre.is_empty(), "titre sans ligne suivie laissé");
        // Mises bout à bout : positions décalées.
        let deux = concatener(vec![tout.clone(), sans_f.clone()]);
        assert_eq!(deux.len(), 13);
        assert_eq!(deux[9].rattachee_a, Some(8));
        assert!(verifier(&deux).is_ok());
        assert_eq!(designation_offerte_detachee(Langue::Fr, "", 2000), "Unités offertes - 2 offerts");
    }

    #[test]
    fn alignement_et_retenue() {
        let mut lignes = vec![
            article(1, 10_000),
            sous(TypeLigne::Article, Rattachement::QuantiteOfferte, 0, Some(1)),
            sous(TypeLigne::Libre, Rattachement::EcoContribution, 0, None),
        ];
        lignes[0].unite = Some("u".into());
        lignes[0].avancement = Some(5000);
        aligner(Langue::Fr, &mut lignes);
        // Unités offertes à 0 €, désignation depuis la quantité ; éco sur payées + offertes.
        assert_eq!((lignes[1].prix_unitaire, lignes[1].remise, lignes[1].designation.as_str()), (0, 0, "dont 1 offert"));
        let eco = &lignes[2];
        assert_eq!((eco.quantite, eco.remise, eco.taux_tva_id, eco.avancement, eco.cout_unitaire), (11_000, 0, Some(1), Some(5000), Some(5_000)));
        assert_eq!(eco.unite.as_deref(), Some("u"));
        assert_eq!(designation_offerte(Langue::Fr, 2000), "dont 2 offerts");
        // Retirer une ligne emporte ses sous-lignes ; les positions sont renumérotées.
        let avec_tete = [vec![article(9, 1000)], lignes].concat();
        let avec_tete: Vec<SaisieLigne> = avec_tete
            .into_iter()
            .enumerate()
            .map(|(i, mut l)| {
                if i > 0 {
                    l.rattachee_a = l.rattachee_a.map(|p| p + 1);
                }
                l
            })
            .collect();
        let gardees = retenir(avec_tete.clone(), |l| l.article_id != Some(9));
        assert_eq!(gardees.len(), 3);
        assert_eq!(gardees[2].rattachee_a, Some(0));
        assert_eq!(retenir(avec_tete, |l| l.article_id != Some(1) || l.rattachement.is_some()).len(), 1, "sous-lignes parties avec leur ligne");
    }
}
