//! Analyse d'un fichier de tarifs : lignes lues (erreurs avec leur numéro de ligne, jamais
//! écartées en silence), puis comparaison avec le catalogue (créés, modifiés, inchangés,
//! réactivés, archivés), unités et taux de TVA reconnus ou à choisir.

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::Connection;
use serde::Serialize;

use super::correspondance::{self, Champ, ReglagesImport};
use super::fichier::{self, Encodage, Feuille, Format};
use super::valeurs::{self, Cellule, EtatArticle};
use crate::commun::calcul::diviser_arrondi;
use crate::error::{AppError, Resultat};

/// Une ligne d'article lue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneLue {
    pub ligne: usize,
    pub reference: String,
    /// Référence en minuscules ASCII (comme NOCASE) : clé de rapprochement.
    #[serde(skip)]
    pub cle: String,
    pub designation: String,
    pub description: Option<String>,
    /// Prix du fichier pour `quantite_prix` unités (1/10 000 €).
    pub prix_fichier: Option<i64>,
    /// Millièmes (QT de FAB-DIS).
    pub quantite_prix: i64,
    /// Prix public unitaire (1/10 000 €).
    pub prix_public: Option<i64>,
    pub prix_arrondi: bool,
    /// Unité du fichier, en majuscules.
    pub unite: Option<String>,
    pub ean: Option<String>,
    /// Centièmes de %.
    pub tva: Option<i64>,
    /// Familles, de la plus haute à la plus basse : (code complet « FAM1/FAM2 », nom).
    pub familles: Vec<(String, String)>,
    pub marque: Option<String>,
    pub reference_fabricant: Option<String>,
    pub date_prix: Option<String>,
    pub etat: EtatArticle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErreurLigne {
    pub ligne: usize,
    pub colonne: Option<String>,
    pub valeur: Option<String>,
    pub message: String,
    /// Bloquante : la ligne n'est pas importée ; sinon la valeur est ignorée.
    pub bloquante: bool,
}

/// Le fichier lu, prêt à comparer.
#[derive(Debug, Clone, PartialEq)]
pub struct FichierLu {
    pub format: Format,
    /// « 2.3 », « 3.0 » (feuille FAB-DIS), « colonnes » (intitulés FAB-DIS seulement).
    pub fabdis: Option<String>,
    pub feuilles: Vec<String>,
    pub feuille: Option<String>,
    pub encodage: Option<Encodage>,
    pub separateur: Option<char>,
    pub virgule_decimale: bool,
    /// Numéro de la ligne d'en-tête dans le fichier.
    pub ligne_entete: usize,
    pub intitules: Vec<String>,
    pub lignes: Vec<LigneLue>,
    pub erreurs: Vec<ErreurLigne>,
    /// Références présentes mais en erreur : leur article n'est pas archivé.
    pub ignorees: HashSet<String>,
    /// Lignes de données non vides.
    pub lignes_lues: usize,
}

/// Version FAB-DIS du fichier.
pub fn version_fabdis(feuille: &Feuille, intitules: &[String]) -> Option<String> {
    fichier::feuille_fabdis(&feuille.feuilles)
        .filter(|(f, _)| feuille.feuille.as_deref() == Some(f.as_str()))
        .map(|(_, v)| v.to_string())
        .or_else(|| correspondance::est_fabdis(intitules).then(|| "colonnes".to_string()))
}

/// Virgule décimale : les nombres en texte des colonnes de prix l'utilisent-ils plutôt que
/// le point (« 12,50 » contre « 12.50 ») ? Sans indice : oui (fichier français).
pub fn detecter_virgule(lignes: &[(usize, Vec<Cellule>)], colonnes: &[usize]) -> bool {
    let (mut virgules, mut points) = (0, 0);
    for (_, cellules) in lignes {
        for &c in colonnes {
            if let Some(Cellule::Texte(t)) = cellules.get(c) {
                match (t.contains(','), t.contains('.')) {
                    (true, false) => virgules += 1,
                    (false, true) => points += 1,
                    _ => {}
                }
            }
        }
    }
    virgules >= points
}

/// Intitulés et position de la ligne d'en-tête d'une feuille.
pub fn entete(feuille: &Feuille, demandee: Option<usize>) -> Resultat<(usize, Vec<String>)> {
    let i = correspondance::ligne_entete(&feuille.lignes, demandee)
        .ok_or_else(|| AppError::validation("ligneEntete", crate::tr!("Ligne d'en-tête introuvable : indiquez son numéro.")))?;
    let largeur = feuille.lignes.iter().map(|(_, c)| c.len()).max().unwrap_or(0);
    Ok((i, correspondance::intitules(&feuille.lignes[i].1, largeur)))
}

/// Lit les lignes d'article d'une feuille selon la correspondance.
pub fn extraire(feuille: &Feuille, reglages: &ReglagesImport) -> Resultat<FichierLu> {
    let (i_entete, intitules) = entete(feuille, reglages.lecture.ligne_entete)?;
    let positions = correspondance::positions(&reglages.colonnes, &intitules).map_err(|m| AppError::validation("colonnes", m))?;
    let donnees = &feuille.lignes[i_entete + 1..];
    let colonnes_nombres: Vec<usize> = [Champ::Prix, Champ::QuantitePrix]
        .iter()
        .flat_map(|c| positions.get(c).cloned().unwrap_or_default())
        .collect();
    let virgule = reglages.lecture.virgule_decimale.unwrap_or_else(|| detecter_virgule(donnees, &colonnes_nombres));
    let mut lu = FichierLu {
        format: feuille.format,
        fabdis: version_fabdis(feuille, &intitules),
        feuilles: feuille.feuilles.clone(),
        feuille: feuille.feuille.clone(),
        encodage: feuille.encodage,
        separateur: feuille.separateur,
        virgule_decimale: virgule,
        ligne_entete: feuille.lignes[i_entete].0,
        intitules: intitules.clone(),
        lignes: Vec::new(),
        erreurs: Vec::new(),
        ignorees: HashSet::new(),
        lignes_lues: 0,
    };
    let mut vues: HashMap<String, usize> = HashMap::new();
    for (numero, cellules) in donnees {
        if cellules.iter().all(Cellule::est_vide) {
            continue;
        }
        lu.lignes_lues += 1;
        let mut erreurs: Vec<ErreurLigne> = Vec::new();
        let colonne = |champ: Champ| positions.get(&champ).and_then(|p| p.first()).map(|&p| intitules[p].clone());
        let erreur = |erreurs: &mut Vec<ErreurLigne>, champ: Champ, valeur: Option<String>, message: String, bloquante: bool| {
            erreurs.push(ErreurLigne { ligne: *numero, colonne: colonne(champ), valeur, message, bloquante });
        };
        // Première cellule renseignée parmi les colonnes du champ.
        let cellule = |champ: Champ| -> Cellule {
            positions
                .get(&champ)
                .into_iter()
                .flatten()
                .filter_map(|&p| cellules.get(p))
                .find(|c| !c.est_vide())
                .cloned()
                .unwrap_or(Cellule::Vide)
        };
        let texte = |champ: Champ| -> Option<String> { Some(cellule(champ).texte()).filter(|t| !t.is_empty()) };

        let reference = match valeurs::code(&cellule(Champ::Reference)) {
            Ok(Some(r)) => Some(r),
            Ok(None) => {
                erreur(&mut erreurs, Champ::Reference, None, crate::tr!("Référence vide."), true);
                None
            }
            Err(m) => {
                erreur(&mut erreurs, Champ::Reference, Some(cellule(Champ::Reference).texte()), m, true);
                None
            }
        };
        let cle = reference.as_deref().map(|r| r.to_ascii_lowercase());
        if let Some(cle) = &cle {
            if let Some(&premiere) = vues.get(cle) {
                erreur(&mut erreurs, Champ::Reference, reference.clone(), crate::tr!("Référence en double : déjà vue ligne {premiere}.", premiere = premiere), true);
            }
        }
        let designation = texte(Champ::Designation);
        if designation.is_none() {
            erreur(&mut erreurs, Champ::Designation, None, crate::tr!("Désignation vide."), true);
        }
        let brut_prix = cellule(Champ::Prix);
        let prix = match valeurs::decimal_cellule(&brut_prix, virgule) {
            None if brut_prix.est_vide() => None,
            None => {
                erreur(&mut erreurs, Champ::Prix, Some(brut_prix.texte()), crate::tr!("Prix illisible : « {valeur} ».", valeur = brut_prix.texte()), true);
                None
            }
            Some(p) if p.is_sign_negative() && !p.is_zero() => {
                erreur(&mut erreurs, Champ::Prix, Some(brut_prix.texte()), crate::tr!("Prix négatif."), true);
                None
            }
            Some(p) => match valeurs::en_unites(p, 4) {
                Some(v) => Some(v),
                // Trop grand pour être gardé : refusé sur sa ligne, pas importé « sans prix ».
                None => {
                    erreur(&mut erreurs, Champ::Prix, Some(brut_prix.texte()), crate::tr!("Prix trop grand."), true);
                    None
                }
            },
        };
        let brut_qt = cellule(Champ::QuantitePrix);
        let quantite_prix = if brut_qt.est_vide() {
            Some(1000)
        } else {
            match valeurs::decimal_cellule(&brut_qt, virgule).and_then(|q| valeurs::en_unites(q, 3)) {
                Some(q) if q > 0 => Some(q),
                _ => {
                    erreur(&mut erreurs, Champ::QuantitePrix, Some(brut_qt.texte()), crate::tr!("Quantité de prix illisible ou nulle."), true);
                    None
                }
            }
        };
        // Prix ramené à l'unité hors des limites (prix énorme pour une quantité minuscule) :
        // refusé au lieu de déborder en un prix faux (audit).
        if let (Some(t), Some(q)) = (prix, quantite_prix) {
            if i64::try_from(diviser_arrondi(t as i128 * 1000, q as i128)).is_err() {
                erreur(&mut erreurs, Champ::Prix, Some(brut_prix.texte()), crate::tr!("Prix trop grand pour sa quantité."), true);
            }
        }
        let ean = match valeurs::ean(&cellule(Champ::Ean)) {
            Ok(e) => e,
            Err(m) => {
                erreur(&mut erreurs, Champ::Ean, Some(cellule(Champ::Ean).texte()), m, false);
                None
            }
        };
        let brut_tva = cellule(Champ::Tva);
        let tva = valeurs::taux_tva(&brut_tva, virgule);
        if tva.is_none() && !brut_tva.est_vide() {
            erreur(&mut erreurs, Champ::Tva, Some(brut_tva.texte()), crate::tr!("Taux de TVA illisible : « {valeur} » (ignoré).", valeur = brut_tva.texte()), false);
        }
        let brut_date = cellule(Champ::DatePrix);
        let date_prix = valeurs::date(&brut_date);
        if date_prix.is_none() && !brut_date.est_vide() {
            erreur(&mut erreurs, Champ::DatePrix, Some(brut_date.texte()), crate::tr!("Date illisible : « {valeur} » (ignorée).", valeur = brut_date.texte()), false);
        }
        // Familles : chemin de codes « FAM1/FAM2/FAM3 », arrêté au premier niveau vide.
        let mut familles: Vec<(String, String)> = Vec::new();
        for (code, libelle) in [
            (Champ::Famille1, Champ::LibelleFamille1),
            (Champ::Famille2, Champ::LibelleFamille2),
            (Champ::Famille3, Champ::LibelleFamille3),
        ] {
            let (c, l) = (texte(code), texte(libelle));
            let Some(c) = c.clone().or_else(|| l.clone()) else { break };
            let chemin = match familles.last() {
                Some((parent, _)) => format!("{parent}/{c}"),
                None => c.clone(),
            };
            familles.push((chemin, l.unwrap_or(c)));
        }
        let bloquante = erreurs.iter().any(|e| e.bloquante);
        lu.erreurs.extend(erreurs);
        if bloquante {
            if let Some(cle) = cle {
                lu.ignorees.insert(cle);
            }
            continue;
        }
        let (Some(reference), Some(cle), Some(designation), Some(quantite_prix)) = (reference, cle, designation, quantite_prix) else {
            continue;
        };
        vues.insert(cle.clone(), *numero);
        let prix_public = prix.map(|t| diviser_arrondi(t as i128 * 1000, quantite_prix as i128) as i64);
        let prix_arrondi = match (prix, prix_public) {
            (Some(t), Some(p)) => {
                let ecart = (p as i128 * quantite_prix as i128 - t as i128 * 1000).abs();
                ecart * 1000 > (t as i128 * 1000).abs()
            }
            _ => false,
        };
        lu.lignes.push(LigneLue {
            ligne: *numero,
            reference,
            cle,
            designation,
            description: texte(Champ::Description),
            prix_fichier: prix,
            quantite_prix,
            prix_public,
            prix_arrondi,
            unite: texte(Champ::Unite).map(|u| u.trim().to_uppercase()),
            ean,
            tva,
            familles,
            marque: texte(Champ::Marque),
            reference_fabricant: texte(Champ::ReferenceFabricant),
            date_prix,
            etat: valeurs::etat(&cellule(Champ::Etat)),
        });
    }
    Ok(lu)
}

// ---------------------------------------------------------------------------
// État du catalogue et comparaison
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleExistant {
    pub id: i64,
    pub archive: bool,
    pub empreinte: Option<String>,
    pub prix_vente: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FamilleExistante {
    pub id: i64,
    pub nom: String,
    pub parent: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniteConnue {
    pub id: i64,
    pub code: String,
    pub libelle: String,
    pub cefact: Option<String>,
    pub actif: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TauxConnu {
    pub id: i64,
    pub taux: i64,
    pub categorie: String,
    pub actif: bool,
}

/// Ouvrage de « Mes articles » dont un composant vient du catalogue importé.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OuvrageTouche {
    pub ouvrage_id: i64,
    pub ouvrage: String,
    pub designation: String,
    /// Code du composant archivé par l'import.
    pub composant: String,
}

/// Ce que le catalogue contient déjà (lu en une fois, sous le verrou, puis comparé hors verrou).
#[derive(Debug, Clone, Default)]
pub struct EtatCatalogue {
    pub articles: HashMap<String, ArticleExistant>,
    /// Composant (article du catalogue) → ouvrages actifs qui l'utilisent (étape C5b).
    pub dans_ouvrages: HashMap<i64, Vec<OuvrageTouche>>,
    /// Code (en minuscules) → famille.
    pub familles: HashMap<String, FamilleExistante>,
    pub unites: Vec<UniteConnue>,
    pub taux: Vec<TauxConnu>,
}

impl EtatCatalogue {
    pub fn charger(conn: &Connection, catalogue_id: i64) -> Resultat<Self> {
        let mut etat = Self::default();
        let mut stmt = conn.prepare(
            "SELECT a.id, a.code, a.statut = 'archive', i.empreinte, a.prix_vente
               FROM articles a LEFT JOIN articles_importes i ON i.article_id = a.id
              WHERE a.catalogue_id = ?1",
        )?;
        for a in stmt.query_map([catalogue_id], |r| {
            Ok((r.get::<_, String>(1)?, ArticleExistant { id: r.get(0)?, archive: r.get(2)?, empreinte: r.get(3)?, prix_vente: r.get(4)? }))
        })? {
            let (code, a) = a?;
            etat.articles.insert(code.to_ascii_lowercase(), a);
        }
        let mut stmt = conn.prepare(
            "SELECT c.article_id, o.id, o.code, o.designation, a.code
               FROM articles_composants c JOIN articles a ON a.id = c.article_id JOIN articles o ON o.id = c.ouvrage_id
              WHERE a.catalogue_id = ?1 AND o.statut <> 'archive' ORDER BY o.code",
        )?;
        for t in stmt.query_map([catalogue_id], |r| {
            Ok((r.get::<_, i64>(0)?, OuvrageTouche { ouvrage_id: r.get(1)?, ouvrage: r.get(2)?, designation: r.get(3)?, composant: r.get(4)? }))
        })? {
            let (article, ouvrage) = t?;
            etat.dans_ouvrages.entry(article).or_default().push(ouvrage);
        }
        let mut stmt = conn.prepare("SELECT id, code, nom, parent_id FROM familles_articles WHERE catalogue_id = ?1")?;
        for f in stmt.query_map([catalogue_id], |r| {
            Ok((r.get::<_, String>(1)?, FamilleExistante { id: r.get(0)?, nom: r.get(2)?, parent: r.get(3)? }))
        })? {
            let (code, f) = f?;
            etat.familles.insert(code.to_ascii_lowercase(), f);
        }
        let mut stmt = conn.prepare("SELECT id, code, libelle, code_cefact, actif FROM unites ORDER BY actif DESC, ordre, id")?;
        etat.unites = stmt
            .query_map([], |r| Ok(UniteConnue { id: r.get(0)?, code: r.get(1)?, libelle: r.get(2)?, cefact: r.get(3)?, actif: r.get(4)? }))?
            .collect::<rusqlite::Result<_>>()?;
        let mut stmt = conn.prepare("SELECT id, taux, categorie_tva, actif FROM taux_tva ORDER BY actif DESC, ordre, id")?;
        etat.taux = stmt
            .query_map([], |r| Ok(TauxConnu { id: r.get(0)?, taux: r.get(1)?, categorie: r.get(2)?, actif: r.get(3)? }))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(etat)
    }

    fn unite_cefact(&self, cefact: &str) -> Option<i64> {
        self.unites.iter().find(|u| u.cefact.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(cefact))).map(|u| u.id)
    }

    /// Unité d'anvaya d'une unité du fichier : réglage mémorisé, code UN/ECE, synonyme
    /// courant, code ou libellé de l'unité ; vide : l'unité par défaut.
    pub fn unite(&self, brute: Option<&str>, reglages: &ReglagesImport) -> Option<i64> {
        let Some(brute) = brute.map(str::trim).filter(|b| !b.is_empty()) else {
            return reglages.unite_defaut.or_else(|| self.unite_cefact("C62")).or_else(|| self.unites.first().map(|u| u.id));
        };
        let cle = brute.to_uppercase();
        if let Some(&id) = reglages.unites.get(&cle) {
            return Some(id);
        }
        if let Some(id) = self.unite_cefact(&cle) {
            return Some(id);
        }
        let synonyme = match crate::commun::pays::sans_accents(&cle).to_uppercase().as_str() {
            "EA" | "PCE" | "H87" | "NMB" | "PCS" | "U" | "UN" | "UNITE" | "PIECE" | "PC" => Some("C62"),
            "MTR" | "M" | "ML" | "MLI" => Some("LM"),
            "M2" | "MQ" | "MCA" => Some("MTK"),
            "M3" | "MC" | "MCU" => Some("MTQ"),
            "KG" => Some("KGM"),
            "L" | "LT" | "LITRE" => Some("LTR"),
            "H" | "HR" | "HEURE" => Some("HUR"),
            "PK" | "XPK" | "BX" | "BOITE" => Some("XBX"),
            "PAI" | "PA" | "PAIRE" => Some("PR"),
            "SET" | "LOT" => Some("LO"),
            "J" | "JOUR" => Some("DAY"),
            "FORFAIT" | "FFT" | "FT" => Some("LS"),
            _ => None,
        };
        if let Some(id) = synonyme.and_then(|c| self.unite_cefact(c)) {
            return Some(id);
        }
        let simple = |s: &str| crate::commun::pays::sans_accents(s).to_lowercase();
        self.unites.iter().find(|u| simple(&u.code) == simple(brute) || simple(&u.libelle) == simple(brute)).map(|u| u.id)
    }

    /// Taux de TVA d'un taux du fichier : réglage mémorisé (ou « sans TVA »), sinon le taux
    /// actif de même valeur (catégorie normale d'abord). `Err` : inconnu.
    pub fn taux(&self, centiemes: Option<i64>, reglages: &ReglagesImport) -> Result<Option<i64>, ()> {
        let Some(c) = centiemes else { return Ok(None) };
        if let Some(choix) = reglages.tva.get(&c.to_string()) {
            return Ok(*choix);
        }
        self.taux
            .iter()
            .filter(|t| t.actif && t.taux == c)
            .min_by_key(|t| (t.categorie != "S", 0))
            .map(|t| Some(t.id))
            .ok_or(())
    }
}

/// Ce que l'import fera d'une ligne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Creation,
    Modification,
    Reactivation,
    Inchange,
    /// Article arrêté (STA = S) absent du catalogue : rien n'est créé.
    Ignore,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LignePlan {
    /// Position dans `FichierLu::lignes`.
    pub index: usize,
    pub action: Action,
    pub article_id: Option<i64>,
    pub unite_id: i64,
    pub taux_tva_id: Option<i64>,
    /// Code de la famille la plus basse.
    pub famille: Option<String>,
    pub archive: bool,
    pub empreinte: String,
}

/// Famille à créer (les parentes d'abord).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FamilleACreer {
    pub code: String,
    pub nom: String,
    pub parent: Option<String>,
}

/// Valeur du fichier non reconnue, et combien de lignes l'utilisent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inconnue {
    /// Clé du réglage à mémoriser (unité en majuscules, taux en centièmes de %).
    pub cle: String,
    pub valeur: String,
    pub lignes: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compteurs {
    pub lignes: usize,
    pub crees: usize,
    pub modifies: usize,
    pub inchanges: usize,
    pub reactives: usize,
    pub archives: usize,
    pub arretes: usize,
    pub familles_creees: usize,
    pub sans_prix: usize,
    pub prix_arrondis: usize,
    /// Lignes non importées (erreurs bloquantes) et valeurs ignorées.
    pub erreurs: usize,
    pub avertissements: usize,
    /// Articles actifs du catalogue avant l'import.
    pub actifs_avant: usize,
}

/// Exemple de changement montré dans l'aperçu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exemple {
    pub ligne: usize,
    pub reference: String,
    pub designation: String,
    pub action: Action,
    pub ancien_prix: Option<i64>,
    pub nouveau_prix: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub lignes: Vec<LignePlan>,
    pub archiver: Vec<i64>,
    pub familles: Vec<FamilleACreer>,
    pub unites_inconnues: Vec<Inconnue>,
    pub tva_inconnues: Vec<Inconnue>,
    pub compteurs: Compteurs,
    pub exemples: Vec<Exemple>,
    /// Ouvrages dont un composant sera archivé.
    pub ouvrages_touches: Vec<OuvrageTouche>,
}

impl Plan {
    /// Ce qui empêche l'import (unités ou taux à choisir, aucune ligne valide).
    pub fn blocage(&self) -> Option<String> {
        let liste = |v: &[Inconnue]| {
            v.iter()
                .map(|i| {
                    if i.lignes > 1 {
                        crate::tr!("{valeur} ({nombre} lignes)", valeur = i.valeur, nombre = i.lignes)
                    } else {
                        crate::tr!("{valeur} ({nombre} ligne)", valeur = i.valeur, nombre = i.lignes)
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        if !self.unites_inconnues.is_empty() {
            return Some(crate::tr!("Unités inconnues : {unites}. Choisissez l'unité correspondante.", unites = liste(&self.unites_inconnues)));
        }
        if !self.tva_inconnues.is_empty() {
            return Some(crate::tr!("Taux de TVA inconnus : {taux}. Choisissez le taux correspondant ou « sans TVA ».", taux = liste(&self.tva_inconnues)));
        }
        if self.lignes.is_empty() {
            return Some(crate::tr!("Ce fichier ne contient aucune ligne d'article valide : rien n'est importé."));
        }
        None
    }
}

/// Empreinte d'une ligne lue et de ce qu'elle devient (unité, TVA, famille) : une ligne
/// inchangée n'est pas réécrite ; un changement de correspondance compte comme une modification.
fn empreinte(l: &LigneLue, unite_id: i64, taux_tva_id: Option<i64>, famille: Option<&str>) -> String {
    let valeur = serde_json::json!([
        l.reference, l.designation, l.description, l.prix_fichier, l.quantite_prix, l.prix_public, unite_id, l.ean, taux_tva_id,
        famille, l.marque, l.reference_fabricant, l.date_prix, l.etat.as_str()
    ]);
    crate::impression::fichiers::empreinte(valeur.to_string().as_bytes())
}

/// Compare le fichier lu et le catalogue.
pub fn comparer(lu: &FichierLu, etat: &EtatCatalogue, reglages: &ReglagesImport, partiel: bool) -> Plan {
    let mut plan = Plan::default();
    let c = &mut plan.compteurs;
    c.lignes = lu.lignes_lues;
    c.actifs_avant = etat.articles.values().filter(|a| !a.archive).count();
    c.erreurs = lu.erreurs.iter().filter(|e| e.bloquante).map(|e| e.ligne).collect::<HashSet<_>>().len();
    c.avertissements = lu.erreurs.iter().filter(|e| !e.bloquante).count();
    let mut unites_inconnues: BTreeMap<String, usize> = BTreeMap::new();
    let mut tva_inconnues: BTreeMap<i64, usize> = BTreeMap::new();
    // Familles à créer, et noms déjà pris sous chaque parent (le nom est unique sous un parent).
    let mut familles_vues: HashSet<String> = etat.familles.keys().cloned().collect();
    let codes_par_id: HashMap<i64, &String> = etat.familles.iter().map(|(code, f)| (f.id, code)).collect();
    let mut noms_pris: HashSet<(Option<String>, String)> = etat
        .familles
        .values()
        .map(|f| (f.parent.and_then(|p| codes_par_id.get(&p).map(|c| (*c).clone())), f.nom.to_lowercase()))
        .collect();
    for (index, l) in lu.lignes.iter().enumerate() {
        let unite = etat.unite(l.unite.as_deref(), reglages);
        let Some(unite_id) = unite else {
            *unites_inconnues.entry(l.unite.clone().unwrap_or_default()).or_default() += 1;
            continue;
        };
        let taux_tva_id = match etat.taux(l.tva, reglages) {
            Ok(t) => t,
            Err(()) => {
                *tva_inconnues.entry(l.tva.unwrap_or_default()).or_default() += 1;
                continue;
            }
        };
        let mut parent: Option<String> = None;
        for (code, nom) in &l.familles {
            let cle = code.to_ascii_lowercase();
            if familles_vues.insert(cle) {
                let mut nom_libre = nom.clone();
                let dernier = code.rsplit('/').next().unwrap_or(code);
                if noms_pris.contains(&(parent.clone(), nom.to_lowercase())) {
                    nom_libre = format!("{nom} ({dernier})");
                }
                noms_pris.insert((parent.clone(), nom_libre.to_lowercase()));
                plan.familles.push(FamilleACreer { code: code.clone(), nom: nom_libre, parent: parent.clone() });
            }
            parent = Some(code.to_ascii_lowercase());
        }
        let famille = l.familles.last().map(|(code, _)| code.clone());
        let empreinte = empreinte(l, unite_id, taux_tva_id, famille.as_deref());
        let archive = l.etat == EtatArticle::Arrete;
        if l.etat == EtatArticle::Arrete {
            c.arretes += 1;
        }
        if l.prix_public.is_none() {
            c.sans_prix += 1;
        }
        if l.prix_arrondi {
            c.prix_arrondis += 1;
        }
        let existant = etat.articles.get(&l.cle);
        let action = match existant {
            None if archive => Action::Ignore,
            None => Action::Creation,
            Some(a) if a.empreinte.as_deref() == Some(empreinte.as_str()) && a.archive == archive => Action::Inchange,
            Some(a) if a.archive && !archive => Action::Reactivation,
            Some(_) => Action::Modification,
        };
        match action {
            Action::Creation => c.crees += 1,
            Action::Modification => c.modifies += 1,
            Action::Reactivation => c.reactives += 1,
            Action::Inchange => c.inchanges += 1,
            Action::Ignore => {}
        }
        if archive && existant.is_some_and(|a| !a.archive) {
            c.archives += 1;
        }
        if matches!(action, Action::Creation | Action::Modification | Action::Reactivation) && plan.exemples.len() < 50 {
            let ancien = existant.and_then(|a| a.prix_vente);
            if action != Action::Modification || ancien != l.prix_public || plan.exemples.len() < 25 {
                plan.exemples.push(Exemple {
                    ligne: l.ligne,
                    reference: l.reference.clone(),
                    designation: l.designation.clone(),
                    action,
                    ancien_prix: ancien,
                    nouveau_prix: l.prix_public,
                });
            }
        }
        plan.lignes.push(LignePlan { index, action, article_id: existant.map(|a| a.id), unite_id, taux_tva_id, famille, archive, empreinte });
    }
    plan.compteurs.familles_creees = plan.familles.len();
    // Articles absents du fichier (ni lus, ni en erreur) : archivés, sauf fichier partiel.
    if !partiel {
        let presentes: HashSet<&str> = lu.lignes.iter().map(|l| l.cle.as_str()).collect();
        let mut absents: Vec<i64> = etat
            .articles
            .iter()
            .filter(|(cle, a)| !a.archive && !presentes.contains(cle.as_str()) && !lu.ignorees.contains(cle.as_str()))
            .map(|(_, a)| a.id)
            .collect();
        absents.sort_unstable();
        plan.compteurs.archives += absents.len();
        plan.archiver = absents;
    }
    // Ouvrages dont un composant sera archivé (absent du fichier, ou arrêté).
    let archives: Vec<i64> = plan
        .archiver
        .iter()
        .copied()
        .chain(plan.lignes.iter().filter(|l| l.archive).filter_map(|l| l.article_id))
        .collect();
    for id in archives {
        if let Some(ouvrages) = etat.dans_ouvrages.get(&id) {
            plan.ouvrages_touches.extend(ouvrages.iter().cloned());
        }
    }
    plan.unites_inconnues = unites_inconnues
        .into_iter()
        .map(|(valeur, lignes)| Inconnue { cle: valeur.clone(), valeur: if valeur.is_empty() { "(vide)".into() } else { valeur }, lignes })
        .collect();
    plan.tva_inconnues = tva_inconnues
        .into_iter()
        .map(|(taux, lignes)| Inconnue { cle: taux.to_string(), valeur: crate::commun::format::pourcent(crate::i18n::langue_interface(), taux), lignes })
        .collect();
    plan
}
