//! Accès aux articles : liste, fiche, création, modification, archivage.

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::{named_params, Connection, OptionalExtension, Transaction};
use serde_json::json;

use super::calcul::{self, montant_ligne};
use super::evaluation::Catalogue;
use super::familles;
use super::model::{
    ArticleDetail, ArticleDuFournisseur, ArticleResume, AssociationArticle, BaremeDetail, ComposantDetail, CompteEffectif,
    EcoArticle, FournisseurArticle, LibellesArticle, OuvrageUtilisateur, PrixParticulier, ProprieteArticle, ReferenceArticle,
    SaisieArticle, SaisieAssociation, SaisieBareme, SaisieConditionGrille, SaisieLigneGrille, SaisiePalier, SourceCout,
};
use super::proprietes::{self, Propriete, ValeurEcrite};
use crate::expression::{self, ContexteSimple, Dictionnaire, ErreurExpression, Expression, TypeExpr, Usage};
use super::heritage::Familles;
use super::tarification;
use super::validation;
use super::{catalogue_propre, mode_prix_sql, ModePrix, Nature, Statut};
use crate::commun::archive::{self, TableArchivable};
use crate::commun::audit::{self, ActionAudit};
use crate::commun::numerotation;
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::tiers::{self, Referentiel};

pub const ENTITE: &str = "article";

/// Champs calculés ou techniques, ignorés pour détecter une modification.
const CHAMPS_CALCULES: &[&str] = &[
    "evaluation",
    "compteVenteEffectif",
    "compteAchatEffectif",
    "utiliseDans",
    "libelles",
    "tauxTva",
    "modifieLe",
    "creeLe",
    "statut",
    "reglages",
    "sourceCout",
    "lieesDepuis",
    "medias",
    "ecoMontants",
];

fn erreur<T>(champ: impl Into<String>, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

// ---------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------

/// Articles (par code) ; les archivés seulement si demandé. Prix effectifs calculés.
pub fn lister(conn: &Connection, inclure_archives: bool) -> Resultat<Vec<ArticleResume>> {
    let catalogue = Catalogue::charger(conn)?;
    let evaluations = catalogue.evaluer_tout()?;
    let taux = taux_par_id(conn)?;
    let filtre = if inclure_archives { "" } else { "AND a.statut <> 'archive'" };
    let mode = mode_prix_sql("a.");
    let mut stmt = conn.prepare(&format!(
        "SELECT a.id, a.code, a.designation, a.nature, a.famille_id, f.nom, u.code, a.taux_tva_id, {mode}, a.coefficient,
                (SELECT fo.raison_sociale FROM articles_fournisseurs af JOIN fournisseurs fo ON fo.id = af.fournisseur_id
                  WHERE af.article_id = a.id AND af.principal = 1),
                a.code_barre, a.statut, a.cree_le, a.modele_configuration_id IS NOT NULL
           FROM articles a
           LEFT JOIN familles_articles f ON f.id = a.famille_id
           JOIN unites u ON u.id = a.unite_id
          WHERE a.catalogue_id = ?1 {filtre}
          ORDER BY a.code COLLATE NOCASE"
    ))?;
    let liste = stmt
        .query_map([catalogue_propre(conn)?], |r| {
            let id: i64 = r.get(0)?;
            let e = evaluations.get(&id).cloned().unwrap_or_default();
            let famille_id: Option<i64> = r.get(4)?;
            let reglages = catalogue.familles().reglages(famille_id, r.get(8)?, r.get(9)?, r.get(7)?);
            Ok(ArticleResume {
                id,
                code: r.get(1)?,
                designation: r.get(2)?,
                nature: r.get(3)?,
                famille_id,
                famille: r.get(5)?,
                unite: r.get(6)?,
                taux_tva: reglages.taux_tva_id.and_then(|t| taux.get(&t)).map_or(0, |(_, t)| *t),
                mode_prix: reglages.mode,
                fournisseur_principal: r.get(10)?,
                code_barre: r.get(11)?,
                statut: r.get(12)?,
                cree_le: r.get(13)?,
                cout: e.cout,
                prix_vente: e.prix_vente,
                marge: e.marge,
                sur_demande: e.sur_demande,
                references: Vec::new(),
                proprietes: BTreeMap::new(),
                image_id: None,
                configurable: r.get(14)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut liste = liste;
    // Références (recherche), propriétés filtrables (filtres) et image principale.
    let mut references: HashMap<i64, Vec<String>> = HashMap::new();
    let mut stmt = conn.prepare("SELECT article_id, reference FROM articles_references ORDER BY article_id, type, reference COLLATE NOCASE")?;
    for l in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (article, reference) = l?;
        references.entry(article).or_default().push(reference);
    }
    let mut filtrables: HashMap<i64, BTreeMap<String, String>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT ap.article_id, p.code, p.type_donnee, ap.valeur_texte, ap.valeur_nombre, v.code
           FROM articles_proprietes ap
           JOIN proprietes p ON p.id = ap.propriete_id AND p.filtrable = 1
           LEFT JOIN proprietes_valeurs v ON v.id = ap.propriete_valeur_id",
    )?;
    for l in stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, proprietes::TypeDonnee>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<f64>>(4)?,
            r.get::<_, Option<String>>(5)?,
        ))
    })? {
        let (article, code, type_donnee, texte, nombre, valeur) = l?;
        if let Some(v) = proprietes::canonique(type_donnee, texte.as_deref(), nombre, valeur.as_deref()) {
            filtrables.entry(article).or_default().insert(code, v);
        }
    }
    let mut images: HashMap<i64, i64> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT am.article_id, am.media_id FROM articles_medias am JOIN medias m ON m.id = am.media_id
          WHERE am.role = 'principal' AND m.contenu IS NOT NULL",
    )?;
    for l in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (article, media) = l?;
        images.insert(article, media);
    }
    for a in &mut liste {
        a.references = references.remove(&a.id).unwrap_or_default();
        a.proprietes = filtrables.remove(&a.id).unwrap_or_default();
        a.image_id = images.get(&a.id).copied();
    }
    Ok(liste)
}

/// Libellé et taux de chaque taux de TVA.
fn taux_par_id(conn: &Connection) -> Resultat<HashMap<i64, (String, i64)>> {
    let mut stmt = conn.prepare("SELECT id, libelle, taux FROM taux_tva")?;
    let taux = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, (r.get::<_, String>(1)?, r.get::<_, i64>(2)?))))?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    Ok(taux)
}

/// Fiche complète d'un article, archivé ou non (catalogue propre : un article d'un catalogue
/// fournisseur se lit par catalogue::articles_fournisseurs).
pub fn lire(conn: &Connection, id: i64) -> Resultat<ArticleDetail> {
    super::refuser_article_fournisseur(conn, id, "id")?;
    let mut article = conn
        .query_row(
            &format!(
                "SELECT a.id, a.code, a.designation, a.description, a.nature, a.famille_id, a.unite_id, a.taux_tva_id,
                        a.prix_achat, {}, a.coefficient, a.prix_vente, a.compte_vente, a.compte_achat,
                        a.code_barre, a.longueur, a.largeur, a.epaisseur, a.perte_defaut, a.notes, a.statut,
                        a.cree_le, a.modifie_le, u.code, a.modele_configuration_id
                   FROM articles a
                   JOIN unites u ON u.id = a.unite_id
                  WHERE a.id = ?1",
                mode_prix_sql("a.")
            ),
            [id],
            |r| {
                Ok(ArticleDetail {
                    id: r.get(0)?,
                    modele_configuration_id: r.get(24)?,
                    code: r.get(1)?,
                    designation: r.get(2)?,
                    description: r.get(3)?,
                    nature: r.get(4)?,
                    famille_id: r.get(5)?,
                    unite_id: r.get(6)?,
                    taux_tva_id: r.get(7)?,
                    prix_achat: r.get(8)?,
                    mode_prix: r.get(9)?,
                    coefficient: r.get(10)?,
                    prix_vente: r.get(11)?,
                    compte_vente: r.get(12)?,
                    compte_achat: r.get(13)?,
                    code_barre: r.get(14)?,
                    longueur: r.get(15)?,
                    largeur: r.get(16)?,
                    epaisseur: r.get(17)?,
                    perte_defaut: r.get(18)?,
                    notes: r.get(19)?,
                    statut: r.get(20)?,
                    cree_le: r.get(21)?,
                    modifie_le: r.get(22)?,
                    libelles: LibellesArticle { famille: None, unite: r.get(23)?, taux_tva: None },
                    taux_tva: 0,
                    baremes: Vec::new(),
                    reglages: Default::default(),
                    source_cout: Default::default(),
                    composants: Vec::new(),
                    fournisseurs: Vec::new(),
                    prix_particuliers: Vec::new(),
                    proprietes: Vec::new(),
                    references: Vec::new(),
                    associations: Vec::new(),
                    eco_contributions: Vec::new(),
                    evaluation: Default::default(),
                    compte_vente_effectif: None,
                    compte_achat_effectif: None,
                    utilise_dans: Vec::new(),
                    liees_depuis: Vec::new(),
                    medias: Vec::new(),
                    eco_montants: Vec::new(),
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Cet article n'existe pas ou plus.")))?;

    let catalogue = Catalogue::charger(conn)?;
    let evaluations = catalogue.evaluer_tout()?;
    article.evaluation = evaluations.get(&id).cloned().unwrap_or_default();
    article.reglages = catalogue.familles().reglages(article.famille_id, article.mode_prix, article.coefficient, article.taux_tva_id);
    if let Some((libelle, taux)) = article.reglages.taux_tva_id.and_then(|t| taux_par_id(conn).ok()?.remove(&t)) {
        article.libelles.taux_tva = Some(libelle);
        article.taux_tva = taux;
    }
    article.baremes = baremes_de(conn, &catalogue, id)?;
    if let Some(f) = article.famille_id {
        article.libelles.famille = Some(familles::chemin(conn, f)?);
    }

    let mut stmt = conn.prepare(
        "SELECT c.article_id, c.quantite, c.perte, a.code, a.designation, u.code, a.nature, a.statut, k.id, k.nom
           FROM articles_composants c
           JOIN articles a ON a.id = c.article_id
           JOIN unites u ON u.id = a.unite_id
           LEFT JOIN catalogues k ON k.id = a.catalogue_id AND k.type = 'fournisseur'
          WHERE c.ouvrage_id = ?1
          ORDER BY c.ordre, c.id",
    )?;
    article.composants = stmt
        .query_map([id], |r| {
            let article_id: i64 = r.get(0)?;
            let quantite: i64 = r.get(1)?;
            let perte: i64 = r.get(2)?;
            let e = evaluations.get(&article_id).cloned().unwrap_or_default();
            Ok(ComposantDetail {
                article_id,
                quantite,
                perte,
                code: r.get(3)?,
                designation: r.get(4)?,
                unite: r.get(5)?,
                nature: r.get(6)?,
                statut: r.get(7)?,
                cout_unitaire: e.cout,
                prix_unitaire: e.prix_vente,
                cout: montant_ligne(e.cout, quantite, perte),
                prix: montant_ligne(e.prix_vente, quantite, perte),
                catalogue_id: r.get(8)?,
                catalogue: r.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut stmt = conn.prepare(
        "SELECT af.fournisseur_id, fo.code, fo.raison_sociale, fo.archive, af.reference, af.prix_achat, af.remise,
                af.conditionnement, af.delai_jours, af.date_prix, af.principal
           FROM articles_fournisseurs af
           JOIN fournisseurs fo ON fo.id = af.fournisseur_id
          WHERE af.article_id = ?1
          ORDER BY af.ordre, af.id",
    )?;
    article.fournisseurs = stmt
        .query_map([id], |r| {
            let prix_achat: i64 = r.get(5)?;
            let remise: i64 = r.get(6)?;
            Ok(FournisseurArticle {
                fournisseur_id: r.get(0)?,
                fournisseur_code: r.get(1)?,
                fournisseur_nom: r.get(2)?,
                fournisseur_archive: r.get(3)?,
                reference: r.get(4)?,
                prix_achat,
                remise,
                prix_net: calcul::prix_net(prix_achat, remise),
                conditionnement: r.get(7)?,
                delai_jours: r.get(8)?,
                date_prix: r.get(9)?,
                principal: r.get(10)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut stmt = conn.prepare(
        "SELECT p.tarif_id, t.nom, coalesce(t.actif, 1), p.quantite_min, p.prix, p.remise, p.debut, p.fin, p.libelle
           FROM prix_particuliers p
           LEFT JOIN tarifs t ON t.id = p.tarif_id
          WHERE p.article_id = ?1
          ORDER BY p.ordre, p.id",
    )?;
    article.prix_particuliers = stmt
        .query_map([id], |r| {
            Ok(PrixParticulier {
                tarif_id: r.get(0)?,
                tarif: r.get(1)?,
                tarif_actif: r.get(2)?,
                quantite_min: r.get(3)?,
                prix: r.get(4)?,
                remise: r.get(5)?,
                debut: r.get(6)?,
                fin: r.get(7)?,
                libelle: r.get(8)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut stmt = conn.prepare(
        "SELECT a.id, a.code, a.designation, c.quantite, a.statut
           FROM articles_composants c JOIN articles a ON a.id = c.ouvrage_id
          WHERE c.article_id = ?1 ORDER BY a.code COLLATE NOCASE",
    )?;
    article.utilise_dans = stmt
        .query_map([id], |r| {
            Ok(OuvrageUtilisateur { id: r.get(0)?, code: r.get(1)?, designation: r.get(2)?, quantite: r.get(3)?, statut: r.get(4)? })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    lire_donnees(conn, &catalogue, &mut article)?;

    article.source_cout = if article.nature == Nature::Ouvrage {
        SourceCout::Composants
    } else if catalogue.cout_par_bareme(id) {
        SourceCout::Bareme
    } else if article.fournisseurs.iter().any(|f| f.principal) {
        SourceCout::Fournisseur
    } else {
        SourceCout::PrixAchat
    };
    article.compte_vente_effectif =
        compte_effectif(conn, article.compte_vente.as_deref(), article.famille_id, true, Some(article.nature.cle_compte_vente()))?;
    article.compte_achat_effectif =
        compte_effectif(conn, article.compte_achat.as_deref(), article.famille_id, false, article.nature.cle_compte_achat())?;
    Ok(article)
}

/// Barèmes de l'article pour la fiche : une grille faite seulement de paliers « à partir de
/// N » se lit en paliers ; sinon ses lignes et leurs conditions.
fn baremes_de(conn: &Connection, catalogue: &Catalogue, article_id: i64) -> Resultat<Vec<BaremeDetail>> {
    let aujourdhui: String = conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?;
    let mut liste = Vec::new();
    for b in catalogue.baremes(article_id) {
        let liens: i64 = conn.query_row("SELECT count(*) FROM articles_baremes WHERE bareme_id = ?1", [b.id], |r| r.get(0))?;
        let (paliers, lignes) = match &b.grille {
            None => (Vec::new(), Vec::new()),
            Some(lignes) => {
                let simple = |l: &tarification::LigneGrille| {
                    l.formule.is_none() && l.conditions.len() == 1 && l.quantite_min().is_some()
                };
                if lignes.iter().all(simple) {
                    let mut paliers: Vec<SaisiePalier> = lignes
                        .iter()
                        .map(|l| SaisiePalier { quantite_min: l.quantite_min().unwrap_or(0), prix: l.prix_base, remise: l.remise })
                        .collect();
                    paliers.sort_by_key(|p| p.quantite_min);
                    (paliers, Vec::new())
                } else {
                    let detail = lignes
                        .iter()
                        .map(|l| SaisieLigneGrille {
                            prix: l.prix_base,
                            remise: l.remise,
                            formule: l.formule.clone(),
                            priorite: l.priorite,
                            conditions: l
                                .conditions
                                .iter()
                                .map(|c| SaisieConditionGrille {
                                    operande: c.operande.clone(),
                                    operateur: c.operateur.clone(),
                                    valeur: c.valeur.clone(),
                                    valeur_max: c.valeur_max.clone(),
                                })
                                .collect(),
                        })
                        .collect();
                    (Vec::new(), detail)
                }
            }
        };
        liste.push(BaremeDetail {
            id: b.id,
            nom: b.nom.clone(),
            sorte: b.sorte,
            type_bareme: b.type_bareme,
            prix: b.prix_base,
            remise: b.remise,
            prix_pour: b.prix_pour,
            prix_min: b.prix_min,
            en_cours: b.debut.as_deref().is_none_or(|d| d <= aujourdhui.as_str())
                && b.fin.as_deref().is_none_or(|f| aujourdhui.as_str() <= f),
            debut: b.debut.clone(),
            fin: b.fin.clone(),
            priorite: b.priorite,
            paliers,
            lignes,
            partage: liens > 1,
        });
    }
    Ok(liste)
}

/// Compte utilisé : celui de l'article, sinon celui hérité de sa famille, sinon le compte par défaut.
fn compte_effectif(
    conn: &Connection,
    propre: Option<&str>,
    famille: Option<i64>,
    vente: bool,
    cle_defaut: Option<&str>,
) -> Resultat<Option<CompteEffectif>> {
    let libelle = |numero: &str| -> Resultat<Option<String>> {
        Ok(conn.query_row("SELECT libelle FROM comptes WHERE numero = ?1", [numero], |r| r.get(0)).optional()?)
    };
    if let Some(numero) = propre {
        return Ok(Some(CompteEffectif { numero: numero.into(), libelle: libelle(numero)?, origine: "article", source: None }));
    }
    if let Some((numero, nom)) = familles::compte_herite(conn, famille, vente)? {
        return Ok(Some(CompteEffectif { libelle: libelle(&numero)?, numero, origine: "famille", source: Some(nom) }));
    }
    let Some(cle) = cle_defaut else { return Ok(None) };
    let numero: Option<String> =
        conn.query_row("SELECT compte FROM comptes_defaut WHERE cle = ?1", [cle], |r| r.get(0)).optional()?;
    Ok(match numero {
        Some(numero) => Some(CompteEffectif { libelle: libelle(&numero)?, numero, origine: "defaut", source: Some(cle.into()) }),
        None => None,
    })
}

/// Prix pratiqués par un fournisseur (fiche fournisseur, onglet Articles).
pub fn lister_du_fournisseur(conn: &Connection, fournisseur_id: i64) -> Resultat<Vec<ArticleDuFournisseur>> {
    let mut stmt = conn.prepare(
        "SELECT a.id, a.code, a.designation, u.code, af.reference, af.prix_achat, af.remise, af.date_prix, af.principal, a.statut
           FROM articles_fournisseurs af
           JOIN articles a ON a.id = af.article_id
           JOIN unites u ON u.id = a.unite_id
          WHERE af.fournisseur_id = ?1
          ORDER BY a.code COLLATE NOCASE",
    )?;
    let liste = stmt
        .query_map([fournisseur_id], |r| {
            let prix_achat: i64 = r.get(5)?;
            let remise: i64 = r.get(6)?;
            Ok(ArticleDuFournisseur {
                article_id: r.get(0)?,
                code: r.get(1)?,
                designation: r.get(2)?,
                unite: r.get(3)?,
                reference: r.get(4)?,
                prix_achat,
                remise,
                prix_net: calcul::prix_net(prix_achat, remise),
                date_prix: r.get(7)?,
                principal: r.get(8)?,
                statut: r.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

// ---------------------------------------------------------------------------
// Écriture
// ---------------------------------------------------------------------------

/// Code automatique : prochain numéro du compteur « article » qui n'est pas déjà pris.
fn attribuer_code(tx: &Transaction<'_>) -> Resultat<String> {
    let aujourdhui: String = tx.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?;
    for _ in 0..1000 {
        let code = numerotation::prochain_numero(tx, "article", &aujourdhui)?;
        let pris: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM articles
                             WHERE code = ?1 COLLATE NOCASE AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre'))",
            [&code],
            |r| r.get(0),
        )?;
        if !pris {
            return Ok(code);
        }
    }
    Err(AppError::base(tr!("Aucun code libre : vérifiez le format des codes articles (Préférences › Numérotation).")))
}

/// Contrôles qui demandent la base. `avant` : la fiche actuelle (modification). Rend les
/// valeurs des propriétés, contrôlées et converties, à écrire.
fn verifier(
    tx: &Transaction<'_>,
    a: &SaisieArticle,
    id: Option<i64>,
    avant: Option<&ArticleDetail>,
) -> Resultat<Vec<(i64, ValeurEcrite)>> {
    // Modèle de configuration (étape C6b) : du catalogue propre et actif (ou déjà le sien).
    if let Some(m) = a.modele_configuration_id {
        let actif: Option<bool> = tx
            .query_row(
                "SELECT actif FROM modeles_configuration WHERE id = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
                [m],
                |r| r.get(0),
            )
            .optional()?;
        match actif {
            None => return erreur("modeleConfigurationId", tr!("Ce modèle de configuration n'existe pas.")),
            Some(false) if avant.and_then(|av| av.modele_configuration_id) != Some(m) => {
                return erreur("modeleConfigurationId", tr!("Ce modèle de configuration est désactivé."))
            }
            _ => {}
        }
    }
    let unite = a.unite_id.unwrap_or_default();
    let actif: Option<bool> = tx.query_row("SELECT actif FROM unites WHERE id = ?1", [unite], |r| r.get(0)).optional()?;
    match actif {
        None => return erreur("uniteId", tr!("Cette unité n'existe pas.")),
        Some(false) if avant.map(|av| av.unite_id) != Some(unite) => return erreur("uniteId", tr!("Cette unité est désactivée.")),
        _ => {}
    }
    tiers::verifier_reference(tx, Referentiel::TauxTva, "tauxTvaId", a.taux_tva_id, avant.and_then(|av| av.taux_tva_id))?;
    // Réglages vides : ceux de la famille ; il en faut un quelque part.
    let familles_chargees = Familles::charger(tx)?;
    let reglages = familles_chargees.reglages(a.famille_id, a.mode_prix, a.coefficient, a.taux_tva_id);
    if reglages.taux_tva_id.is_none() {
        return erreur("tauxTvaId", tr!("Choisissez un taux de TVA : ni l'article ni sa famille n'en indiquent."));
    }
    if reglages.mode == ModePrix::Coefficient && reglages.coefficient.is_none() {
        return erreur("coefficient", tr!("Indiquez un coefficient (ex. 1,35) : ni l'article ni sa famille n'en indiquent."));
    }
    // Grilles à conditions : références connues du catalogue, valeurs du bon type, formules.
    if a.baremes.iter().any(|b| !b.lignes.is_empty()) {
        let dico = Dictionnaire::du_catalogue(tx, catalogue_propre(tx)?, None)?;
        for (i, b) in a.baremes.iter().enumerate() {
            for (j, l) in b.lignes.iter().enumerate() {
                verifier_ligne_grille(&dico, l, &format!("baremes.{i}.lignes.{j}"))?;
            }
        }
    }
    // Un barème modifié appartient à cet article.
    for (i, b) in a.baremes.iter().enumerate() {
        if let Some(bareme) = b.id {
            let lie: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM articles_baremes WHERE article_id IS ?1 AND bareme_id = ?2)",
                rusqlite::params![id, bareme],
                |r| r.get(0),
            )?;
            if !lie {
                return erreur(format!("baremes.{i}"), tr!("Ce barème n'appartient pas à cet article."));
            }
        }
    }
    if let Some(f) = a.famille_id {
        let actif: Option<bool> = tx
            .query_row(
                "SELECT actif FROM familles_articles WHERE id = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
                [f],
                |r| r.get(0),
            )
            .optional()?;
        match actif {
            None => return erreur("familleId", tr!("Cette famille n'existe pas.")),
            Some(false) if avant.and_then(|av| av.famille_id) != Some(f) => {
                return erreur("familleId", tr!("Cette famille est désactivée."))
            }
            _ => {}
        }
    }
    if let Some(c) = &a.compte_vente {
        familles::verifier_compte_catalogue(tx, "compteVente", c, true, avant.and_then(|av| av.compte_vente.as_deref()))?;
    }
    if let Some(c) = &a.compte_achat {
        familles::verifier_compte_catalogue(tx, "compteAchat", c, false, avant.and_then(|av| av.compte_achat.as_deref()))?;
    }
    if let Some(code) = &a.code {
        let existant: Option<String> = tx
            .query_row(
                "SELECT designation FROM articles
                  WHERE code = ?1 COLLATE NOCASE AND id IS NOT ?2
                    AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
                rusqlite::params![code, id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(designation) = existant {
            return Err(AppError::Doublon {
                champ: "code".into(),
                message: tr!("Ce code est déjà utilisé par l'article « {designation} ».", designation = designation),
            });
        }
    }
    for (i, c) in a.composants.iter().enumerate() {
        let article_id = c.article_id.unwrap_or_default();
        if Some(article_id) == id {
            return erreur(format!("composants.{i}.articleId"), tr!("Un ouvrage ne peut pas se contenir lui-même."));
        }
        let statut: Option<Statut> =
            tx.query_row("SELECT statut FROM articles WHERE id = ?1", [article_id], |r| r.get(0)).optional()?;
        let deja = avant.is_some_and(|av| av.composants.iter().any(|x| x.article_id == article_id));
        // Composant d'un catalogue fournisseur (étape C5b) : son catalogue doit être actif.
        let catalogue_inactif: Option<String> = tx
            .query_row(
                "SELECT c.nom FROM articles a JOIN catalogues c ON c.id = a.catalogue_id WHERE a.id = ?1 AND c.type = 'fournisseur' AND c.actif = 0",
                [article_id],
                |r| r.get(0),
            )
            .optional()?;
        if let (Some(nom), false) = (catalogue_inactif, deja) {
            return erreur(format!("composants.{i}.articleId"), tr!("Le catalogue « {nom} » est désactivé.", nom = nom));
        }
        match statut {
            None => return erreur(format!("composants.{i}.articleId"), tr!("Cet article n'existe pas.")),
            Some(Statut::Brouillon) if !deja => return erreur(format!("composants.{i}.articleId"), tr!("Cet article est en brouillon.")),
            Some(Statut::Archive) if !deja => return erreur(format!("composants.{i}.articleId"), tr!("Cet article est archivé.")),
            _ => {}
        }
    }
    for (i, f) in a.fournisseurs.iter().enumerate() {
        let fournisseur = f.fournisseur_id.unwrap_or_default();
        let archive: Option<bool> =
            tx.query_row("SELECT archive FROM fournisseurs WHERE id = ?1", [fournisseur], |r| r.get(0)).optional()?;
        let deja = avant.is_some_and(|av| av.fournisseurs.iter().any(|x| x.fournisseur_id == fournisseur));
        match archive {
            None => return erreur(format!("fournisseurs.{i}.fournisseurId"), tr!("Ce fournisseur n'existe pas.")),
            Some(true) if !deja => return erreur(format!("fournisseurs.{i}.fournisseurId"), tr!("Ce fournisseur est archivé.")),
            _ => {}
        }
    }
    for (i, p) in a.prix_particuliers.iter().enumerate() {
        let Some(tarif) = p.tarif_id else { continue };
        let actif: Option<bool> = tx.query_row("SELECT actif FROM tarifs WHERE id = ?1", [tarif], |r| r.get(0)).optional()?;
        let deja = avant.is_some_and(|av| av.prix_particuliers.iter().any(|x| x.tarif_id == Some(tarif)));
        match actif {
            None => return erreur(format!("prixParticuliers.{i}.tarifId"), tr!("Ce tarif n'existe pas.")),
            Some(false) if !deja => {
                return erreur(format!("prixParticuliers.{i}.tarifId"), tr!("Ce tarif est désactivé (Bibliothèque › Référentiel › Listes de tarifs)."))
            }
            _ => {}
        }
    }
    verifier_associations(tx, &a.associations, id, avant)?;
    verifier_eco(tx, a, reglages.mode, avant)?;
    verifier_proprietes(tx, a, &familles_chargees)
}

/// Propriétés : chaque valeur a le type, les bornes et le format de sa propriété ; une
/// propriété obligatoire attendue par la famille (ou une famille parente) est renseignée.
fn verifier_proprietes(tx: &Transaction<'_>, a: &SaisieArticle, familles: &Familles) -> Resultat<Vec<(i64, ValeurEcrite)>> {
    let definitions: HashMap<i64, Propriete> = proprietes::lister(tx)?.into_iter().filter_map(|p| Some((p.id?, p))).collect();
    let mut valeurs = Vec::new();
    for (i, p) in a.proprietes.iter().enumerate() {
        let Some(pid) = p.propriete_id else { continue };
        let Some(def) = definitions.get(&pid) else {
            return erreur(format!("proprietes.{i}.proprieteId"), tr!("Propriété introuvable."));
        };
        match proprietes::valeur_saisie(def, p.valeur.as_deref(), p.valeur_id) {
            Ok(Some(v)) => valeurs.push((pid, v)),
            Ok(None) => {}
            Err(m) => return erreur(format!("proprietes.{i}.valeur"), m),
        }
    }
    for attendue in familles.proprietes_attendues(a.famille_id).iter().filter(|x| x.obligatoire) {
        if valeurs.iter().any(|(pid, _)| *pid == attendue.propriete_id) {
            continue;
        }
        let nom = definitions.get(&attendue.propriete_id).map_or("", |d| d.nom.as_str());
        let champ = a
            .proprietes
            .iter()
            .position(|p| p.propriete_id == Some(attendue.propriete_id))
            .map_or_else(|| "proprietes".to_string(), |i| format!("proprietes.{i}.valeur"));
        return erreur(champ, tr!("« {nom} » est obligatoire pour les articles de cette famille.", nom = nom));
    }
    Ok(valeurs)
}

/// Articles liés : pas l'article lui-même, un article actif (ou déjà lié), une fois par type.
fn verifier_associations(tx: &Transaction<'_>, liste: &[SaisieAssociation], id: Option<i64>, avant: Option<&ArticleDetail>) -> Resultat<()> {
    let mut vus = HashSet::new();
    for (i, s) in liste.iter().enumerate() {
        let Some(cible) = s.article_id else { continue };
        let champ = format!("associations.{i}.articleId");
        if Some(cible) == id {
            return erreur(champ, tr!("Un article ne peut pas être lié à lui-même."));
        }
        if !vus.insert((cible, s.type_association)) {
            return erreur(champ, tr!("Cet article est déjà lié avec ce type."));
        }
        if super::catalogue_fournisseur_de(tx, cible)?.is_some() {
            return erreur(champ, tr!("Un article lié vient de « Mes articles », pas d'un catalogue fournisseur."));
        }
        let statut: Option<Statut> = tx.query_row("SELECT statut FROM articles WHERE id = ?1", [cible], |r| r.get(0)).optional()?;
        let deja = avant.is_some_and(|av| av.associations.iter().any(|x| x.article_id == cible));
        match statut {
            None => return erreur(champ, tr!("Cet article n'existe pas.")),
            Some(Statut::Brouillon) if !deja => return erreur(champ, tr!("Cet article est en brouillon.")),
            Some(Statut::Archive) if !deja => return erreur(champ, tr!("Cet article est archivé.")),
            _ => {}
        }
    }
    Ok(())
}

/// Éco-contribution : ligne du barème de la bonne filière et active (ou déjà choisie),
/// formule correcte ; rien en « somme des composants » (elle vient des composants).
fn verifier_eco(tx: &Transaction<'_>, a: &SaisieArticle, mode: ModePrix, avant: Option<&ArticleDetail>) -> Resultat<()> {
    let lignes: Vec<(usize, &super::model::SaisieEcoArticle)> =
        a.eco_contributions.iter().enumerate().filter(|(_, e)| !validation::eco_vide(e)).collect();
    if lignes.is_empty() {
        return Ok(());
    }
    if mode == ModePrix::Composants {
        return erreur(
            "ecoContributions",
            tr!("En « somme des composants », l'éco-contribution vient des composants : retirez ces lignes."),
        );
    }
    let mut dico: Option<Dictionnaire> = None;
    for (i, e) in lignes {
        if let Some(ligne) = e.eco_contribution_id {
            let champ = format!("ecoContributions.{i}.ecoContributionId");
            let trouvee: Option<(String, bool)> = tx
                .query_row("SELECT filiere, actif FROM eco_contributions WHERE id = ?1", [ligne], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            let deja = avant.is_some_and(|av| av.eco_contributions.iter().any(|x| x.eco_contribution_id == Some(ligne)));
            match trouvee {
                None => return erreur(champ, tr!("Ligne du barème introuvable.")),
                Some((f, _)) if Some(f.as_str()) != e.filiere.as_deref() => {
                    return erreur(champ, tr!("Cette ligne du barème est d'une autre filière."))
                }
                Some((_, false)) if !deja => return erreur(champ, tr!("Cette ligne du barème est désactivée.")),
                _ => {}
            }
        }
        if let Some(t) = &e.expression_montant {
            let champ = format!("ecoContributions.{i}.expressionMontant");
            if dico.is_none() {
                dico = Some(Dictionnaire::du_catalogue(tx, catalogue_propre(tx)?, None)?);
            }
            let d = dico.as_ref().expect("dictionnaire chargé");
            let expr = Expression::analyser(t).map_err(|x| AppError::validation(&champ, x.message))?;
            expression::verifier(&expr, Usage::Nombre, d).map_err(|x| AppError::validation(&champ, x.message))?;
            if expr.references().is_empty() && expr.nombre(&ContexteSimple::default()).is_ok_and(|v| v.is_sign_negative()) {
                return erreur(champ, tr!("Le montant ne peut pas être négatif."));
            }
        }
    }
    Ok(())
}

/// Écrit l'article et ses listes (composition, fournisseurs, prix particuliers).
fn ecrire(tx: &Transaction<'_>, a: &SaisieArticle, id: Option<i64>, code: &str, proprietes: &[(i64, ValeurEcrite)]) -> Resultat<i64> {
    // Le prix d'achat suit le fournisseur principal quand il y en a un.
    let prix_achat = if a.nature == Nature::Ouvrage {
        None
    } else if let Some(f) = a.fournisseurs.iter().find(|f| f.principal) {
        Some(calcul::prix_net(f.prix_achat.unwrap_or(0), f.remise))
    } else {
        Some(a.prix_achat.unwrap_or(0))
    };
    let (mode_prix, prix_compose) = a.mode_prix.map_or((None, "propre"), ModePrix::colonnes);
    let valeurs = named_params! {
        ":code": code,
        ":designation": a.designation,
        ":description": a.description,
        ":nature": a.nature,
        ":famille_id": a.famille_id,
        ":unite_id": a.unite_id,
        ":taux_tva_id": a.taux_tva_id,
        ":prix_achat": prix_achat,
        ":mode_prix": mode_prix,
        ":prix_compose": prix_compose,
        ":type": a.nature.type_article(),
        ":coefficient": a.coefficient,
        ":prix_vente": a.prix_vente,
        ":compte_vente": a.compte_vente,
        ":compte_achat": a.compte_achat,
        ":code_barre": a.code_barre,
        ":longueur": a.longueur,
        ":largeur": a.largeur,
        ":epaisseur": a.epaisseur,
        ":perte_defaut": a.perte_defaut.unwrap_or(0),
        ":notes": a.notes,
        ":modele": a.modele_configuration_id,
    };
    let id = match id {
        Some(id) => {
            let mut avec_id: Vec<(&str, &dyn rusqlite::ToSql)> = valeurs.to_vec();
            avec_id.push((":id", &id));
            tx.execute(
                "UPDATE articles SET code = :code, designation = :designation, description = :description,
                        nature = :nature, famille_id = :famille_id, unite_id = :unite_id, taux_tva_id = :taux_tva_id,
                        type = :type, prix_achat = :prix_achat, mode_prix = :mode_prix, prix_compose = :prix_compose,
                        coefficient = :coefficient,
                        prix_vente = :prix_vente, compte_vente = :compte_vente, compte_achat = :compte_achat,
                        code_barre = :code_barre, longueur = :longueur, largeur = :largeur, epaisseur = :epaisseur,
                        perte_defaut = :perte_defaut, notes = :notes, modele_configuration_id = :modele
                  WHERE id = :id",
                avec_id.as_slice(),
            )?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO articles (catalogue_id, code, designation, description, nature, type, famille_id, unite_id,
                        taux_tva_id, prix_achat, mode_prix, prix_compose, coefficient, prix_vente, compte_vente,
                        compte_achat, code_barre, longueur, largeur, epaisseur, perte_defaut, notes, modele_configuration_id)
                 VALUES ((SELECT id FROM catalogues WHERE type = 'propre'), :code, :designation, :description, :nature,
                        :type, :famille_id, :unite_id, :taux_tva_id, :prix_achat, :mode_prix, :prix_compose, :coefficient,
                        :prix_vente, :compte_vente, :compte_achat, :code_barre, :longueur, :largeur, :epaisseur,
                        :perte_defaut, :notes, :modele)",
                valeurs,
            )?;
            tx.last_insert_rowid()
        }
    };

    // Listes : rien d'autre n'y fait référence, elles sont réécrites dans l'ordre saisi.
    tx.execute("DELETE FROM articles_composants WHERE ouvrage_id = ?1", [id])?;
    for (i, c) in a.composants.iter().enumerate() {
        tx.execute(
            "INSERT INTO articles_composants (ouvrage_id, article_id, quantite, perte, ordre) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![id, c.article_id, c.quantite, c.perte, i as i64],
        )?;
    }
    tx.execute("DELETE FROM articles_fournisseurs WHERE article_id = ?1", [id])?;
    for (i, f) in a.fournisseurs.iter().enumerate() {
        tx.execute(
            "INSERT INTO articles_fournisseurs (article_id, fournisseur_id, reference, prix_achat, remise, conditionnement,
                    delai_jours, date_prix, principal, ordre)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            rusqlite::params![
                id,
                f.fournisseur_id,
                f.reference,
                f.prix_achat,
                f.remise,
                f.conditionnement,
                f.delai_jours,
                f.date_prix,
                f.principal,
                i as i64
            ],
        )?;
    }
    tx.execute("DELETE FROM prix_particuliers WHERE article_id = ?1", [id])?;
    for (i, p) in a.prix_particuliers.iter().enumerate() {
        tx.execute(
            "INSERT INTO prix_particuliers (article_id, tarif_id, quantite_min, prix, remise, debut, fin, libelle, ordre)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![id, p.tarif_id, p.quantite_min, p.prix, p.remise, p.debut, p.fin, p.libelle, i as i64],
        )?;
    }
    ecrire_baremes(tx, id, &a.baremes)?;
    ecrire_donnees(tx, id, a, proprietes)?;
    // Composition circulaire ou trop profonde : l'enregistrement est annulé.
    Catalogue::charger(tx)?.evaluer_tout()?;
    Ok(id)
}

/// Ligne de grille : chaque référence est connue (usage « opérande »), chaque valeur a le type
/// de sa référence, la formule est correcte (usage « formule de grille »).
fn verifier_ligne_grille(dico: &Dictionnaire, l: &SaisieLigneGrille, champ: &str) -> Resultat<()> {
    let message = |e: ErreurExpression| e.message;
    for (k, c) in l.conditions.iter().enumerate() {
        let ici = |x: &str| format!("{champ}.conditions.{k}.{x}");
        let expr = Expression::analyser(&c.operande).map_err(|e| AppError::validation(ici("operande"), message(e)))?;
        let genre = expression::verifier(&expr, Usage::Operande, dico).map_err(|e| AppError::validation(ici("operande"), message(e)))?;
        let nombre = |v: &str| crate::commun::saisie::point_decimal(v.trim()).parse::<rust_decimal::Decimal>().is_ok();
        if genre == TypeExpr::Nombre && c.operateur != "dans" {
            for (x, v) in [("valeur", Some(&c.valeur)), ("valeurMax", c.valeur_max.as_ref())] {
                if v.is_some_and(|v| !nombre(v)) {
                    return erreur(ici(x), tr!("« {operande} » est un nombre : indiquez un nombre (ex. 1200).", operande = c.operande));
                }
            }
        }
        if genre == TypeExpr::Liste && !matches!(c.operateur.as_str(), "egal" | "different" | "dans") {
            return erreur(ici("operateur"), tr!("« {operande} » est une liste : utilisez égal (contient), différent ou dans.", operande = c.operande));
        }
    }
    if let Some(f) = &l.formule {
        let expr = Expression::analyser(f).map_err(|e| AppError::validation(format!("{champ}.formule"), message(e)))?;
        expression::verifier(&expr, Usage::FormuleGrille, dico).map_err(|e| AppError::validation(format!("{champ}.formule"), message(e)))?;
    }
    Ok(())
}

/// Seuil « à partir de » en unités courantes (2500 → « 2.5 »), valeur d'une condition de grille.
fn seuil_texte(milliemes: i64) -> String {
    crate::expression::unites::quantite(milliemes).normalize().to_string()
}

/// Remplace les lignes d'une grille par des paliers « à partir de N » (priorité = seuil).
fn ecrire_paliers(tx: &Transaction<'_>, grille: i64, paliers: &[SaisiePalier]) -> Resultat<()> {
    tx.execute("DELETE FROM grilles_prix_lignes WHERE grille_id = ?1", [grille])?;
    for p in paliers {
        tx.execute(
            "INSERT INTO grilles_prix_lignes (grille_id, prix_base, remise, priorite) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![grille, p.prix, p.remise, p.quantite_min],
        )?;
        tx.execute(
            "INSERT INTO grilles_prix_conditions (ligne_id, operande, operateur, valeur) VALUES (?1, 'quantite', 'sup_egal', ?2)",
            rusqlite::params![tx.last_insert_rowid(), seuil_texte(p.quantite_min)],
        )?;
    }
    Ok(())
}

/// Remplace les lignes d'une grille à conditions.
pub(crate) fn ecrire_lignes(tx: &Transaction<'_>, grille: i64, lignes: &[SaisieLigneGrille]) -> Resultat<()> {
    tx.execute("DELETE FROM grilles_prix_lignes WHERE grille_id = ?1", [grille])?;
    for l in lignes {
        tx.execute(
            "INSERT INTO grilles_prix_lignes (grille_id, prix_base, remise, formule, priorite) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![grille, l.prix, l.remise, l.formule, l.priorite],
        )?;
        let ligne = tx.last_insert_rowid();
        for c in &l.conditions {
            tx.execute(
                "INSERT INTO grilles_prix_conditions (ligne_id, operande, operateur, valeur, valeur_max) VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![ligne, c.operande, c.operateur, c.valeur, c.valeur_max],
            )?;
        }
    }
    Ok(())
}

/// Barème sans article (plus-value d'une réponse du configurateur, étape C6) : créé avec
/// sa grille ; son identifiant.
pub(crate) fn inserer_bareme(tx: &Transaction<'_>, b: &SaisieBareme) -> Resultat<i64> {
    let nom = b.nom.clone().unwrap_or_default();
    let grille = if b.paliers.is_empty() && b.lignes.is_empty() {
        None
    } else {
        tx.execute(
            "INSERT INTO grilles_prix (catalogue_id, code, nom)
             VALUES ((SELECT id FROM catalogues WHERE type = 'propre'),
                     'G' || (SELECT coalesce(max(id), 0) + 1 FROM grilles_prix), ?1)",
            [&nom],
        )?;
        let g = tx.last_insert_rowid();
        if b.lignes.is_empty() {
            ecrire_paliers(tx, g, &b.paliers)?;
        } else {
            ecrire_lignes(tx, g, &b.lignes)?;
        }
        Some(g)
    };
    tx.execute(
        "INSERT INTO baremes (catalogue_id, code, nom, sorte, type, prix_base, remise, prix_pour, prix_min, grille_id,
                debut, fin, priorite)
         VALUES ((SELECT id FROM catalogues WHERE type = 'propre'),
                 'B' || (SELECT coalesce(max(id), 0) + 1 FROM baremes), ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        rusqlite::params![nom, b.sorte, b.type_bareme, b.prix, b.remise, b.prix_pour.unwrap_or(1000), b.prix_min, grille, b.debut, b.fin, b.priorite],
    )?;
    Ok(tx.last_insert_rowid())
}

/// Barèmes de l'article, enregistrés par id : modifiés, créés, ou supprimés s'ils ne sont
/// plus dans la saisie (un barème partagé avec d'autres articles est seulement détaché).
fn ecrire_baremes(tx: &Transaction<'_>, article_id: i64, saisis: &[SaisieBareme]) -> Resultat<()> {
    let existants: Vec<i64> = tx
        .prepare("SELECT bareme_id FROM articles_baremes WHERE article_id = ?1")?
        .query_map([article_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for bareme in existants.iter().filter(|e| !saisis.iter().any(|s| s.id == Some(**e))) {
        let liens: i64 = tx.query_row("SELECT count(*) FROM articles_baremes WHERE bareme_id = ?1", [bareme], |r| r.get(0))?;
        tx.execute("DELETE FROM articles_baremes WHERE article_id = ?1 AND bareme_id = ?2", [article_id, *bareme])?;
        if liens > 1 {
            continue;
        }
        let reference: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM regles WHERE bareme_id = ?1)
                 OR EXISTS (SELECT 1 FROM questions_reponses WHERE bareme_id = ?1)
                 OR EXISTS (SELECT 1 FROM articles_questions_reponses WHERE bareme_id = ?1)",
            [bareme],
            |r| r.get(0),
        )?;
        if reference {
            return Err(AppError::validation(
                "baremes",
                tr!("Un barème retiré sert à une règle ou à une réponse du configurateur : il ne peut pas être supprimé."),
            ));
        }
        let grille: Option<i64> = tx.query_row("SELECT grille_id FROM baremes WHERE id = ?1", [bareme], |r| r.get(0))?;
        tx.execute("DELETE FROM baremes WHERE id = ?1", [bareme])?;
        if let Some(g) = grille {
            tx.execute("DELETE FROM grilles_prix WHERE id = ?1", [g])?;
        }
    }
    let nouvelle_grille = |nom: &str| -> Resultat<i64> {
        tx.execute(
            "INSERT INTO grilles_prix (catalogue_id, code, nom)
             VALUES ((SELECT id FROM catalogues WHERE type = 'propre'),
                     'G' || (SELECT coalesce(max(id), 0) + 1 FROM grilles_prix), ?1)",
            [nom],
        )?;
        Ok(tx.last_insert_rowid())
    };
    for b in saisis {
        let nom = b.nom.clone().unwrap_or_default();
        let prix_pour = b.prix_pour.unwrap_or(1000);
        match b.id {
            Some(id) => {
                let grille: Option<i64> = tx.query_row("SELECT grille_id FROM baremes WHERE id = ?1", [id], |r| r.get(0))?;
                let grille = if b.paliers.is_empty() && b.lignes.is_empty() {
                    None
                } else {
                    let g = match grille {
                        Some(g) => g,
                        None => nouvelle_grille(&nom)?,
                    };
                    if b.lignes.is_empty() {
                        ecrire_paliers(tx, g, &b.paliers)?;
                    } else {
                        ecrire_lignes(tx, g, &b.lignes)?;
                    }
                    tx.execute("UPDATE grilles_prix SET nom = ?1 WHERE id = ?2", rusqlite::params![nom, g])?;
                    Some(g)
                };
                tx.execute(
                    "UPDATE baremes SET nom = ?1, sorte = ?2, type = ?3, prix_base = ?4, remise = ?5, prix_pour = ?6, prix_min = ?7,
                            grille_id = ?8, debut = ?9, fin = ?10, priorite = ?11
                      WHERE id = ?12",
                    rusqlite::params![
                        nom, b.sorte, b.type_bareme, b.prix, b.remise, prix_pour, b.prix_min, grille, b.debut, b.fin, b.priorite, id
                    ],
                )?;
            }
            None => {
                let grille = if b.paliers.is_empty() && b.lignes.is_empty() {
                    None
                } else {
                    let g = nouvelle_grille(&nom)?;
                    if b.lignes.is_empty() {
                        ecrire_paliers(tx, g, &b.paliers)?;
                    } else {
                        ecrire_lignes(tx, g, &b.lignes)?;
                    }
                    Some(g)
                };
                tx.execute(
                    "INSERT INTO baremes (catalogue_id, code, nom, sorte, type, prix_base, remise, prix_pour, prix_min, grille_id,
                            debut, fin, priorite)
                     VALUES ((SELECT id FROM catalogues WHERE type = 'propre'),
                             'B' || (SELECT coalesce(max(id), 0) + 1 FROM baremes), ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    rusqlite::params![nom, b.sorte, b.type_bareme, b.prix, b.remise, prix_pour, b.prix_min, grille, b.debut, b.fin, b.priorite],
                )?;
                let id = tx.last_insert_rowid();
                tx.execute("INSERT INTO articles_baremes (article_id, bareme_id) VALUES (?1, ?2)", [article_id, id])?;
            }
        }
    }
    // Grilles qui ne servent plus (barème passé de paliers à un prix simple) : une grille
    // n'existe que pour son barème.
    tx.execute("DELETE FROM grilles_prix WHERE id NOT IN (SELECT grille_id FROM baremes WHERE grille_id IS NOT NULL)", [])?;
    Ok(())
}

/// Données d'article (C4a) : propriétés, références, articles liés, éco-contribution ; les
/// lignes vides sont ignorées, les autres réécrites dans l'ordre saisi.
fn ecrire_donnees(tx: &Transaction<'_>, id: i64, a: &SaisieArticle, valeurs: &[(i64, ValeurEcrite)]) -> Resultat<()> {
    tx.execute("DELETE FROM articles_proprietes WHERE article_id = ?1", [id])?;
    for (propriete, v) in valeurs {
        let (texte, nombre, valeur) = match v {
            ValeurEcrite::Texte(t) => (Some(t.as_str()), None, None),
            ValeurEcrite::Nombre(n) => (None, Some(*n), None),
            ValeurEcrite::Valeur(v) => (None, None, Some(*v)),
        };
        tx.execute(
            "INSERT INTO articles_proprietes (article_id, propriete_id, valeur_texte, valeur_nombre, propriete_valeur_id)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![id, propriete, texte, nombre, valeur],
        )?;
    }
    tx.execute("DELETE FROM articles_references WHERE article_id = ?1", [id])?;
    for r in &a.references {
        if let Some(reference) = &r.reference {
            tx.execute(
                "INSERT INTO articles_references (article_id, type, reference) VALUES (?1, ?2, ?3)",
                rusqlite::params![id, r.type_reference, reference],
            )?;
        }
    }
    associer_dans(tx, id, &a.associations)?;
    tx.execute("DELETE FROM articles_eco_contributions WHERE article_id = ?1", [id])?;
    for e in a.eco_contributions.iter().filter(|e| !validation::eco_vide(e)) {
        tx.execute(
            "INSERT INTO articles_eco_contributions (article_id, filiere, eco_contribution_id, montant, expression_montant)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![id, e.filiere, e.eco_contribution_id, e.montant, e.expression_montant],
        )?;
    }
    Ok(())
}

/// Réécrit les articles liés d'un article (aussi pour le catalogue d'exemple, en deuxième
/// passe : les articles visés sont créés après).
pub(crate) fn associer_dans(tx: &Transaction<'_>, id: i64, liste: &[SaisieAssociation]) -> Resultat<()> {
    tx.execute("DELETE FROM articles_associations WHERE article_source_id = ?1", [id])?;
    for (ordre, s) in liste.iter().enumerate() {
        let Some(cible) = s.article_id else { continue };
        tx.execute(
            "INSERT INTO articles_associations (article_source_id, article_cible_id, type, quantite, ordre)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![id, cible, s.type_association, s.quantite.unwrap_or(1000), ordre as i64],
        )?;
    }
    Ok(())
}

/// Lit les données d'article (C4a) de la fiche, dans un ordre fixe (la comparaison avant /
/// après d'une modification n'y voit pas de changement qui n'en est pas un).
fn lire_donnees(conn: &Connection, catalogue: &Catalogue, article: &mut ArticleDetail) -> Resultat<()> {
    let id = article.id;
    let mut stmt = conn.prepare(
        "SELECT p.id, p.code, p.nom, p.groupe, p.type_donnee, u.code, ap.valeur_texte, ap.valeur_nombre,
                ap.propriete_valeur_id, v.code, v.libelle
           FROM articles_proprietes ap
           JOIN proprietes p ON p.id = ap.propriete_id
           LEFT JOIN unites u ON u.id = p.unite_id
           LEFT JOIN proprietes_valeurs v ON v.id = ap.propriete_valeur_id
          WHERE ap.article_id = ?1
          ORDER BY coalesce(p.groupe, ''), p.ordre, p.nom COLLATE NOCASE, p.id",
    )?;
    article.proprietes = stmt
        .query_map([id], |r| {
            let type_donnee: proprietes::TypeDonnee = r.get(4)?;
            let texte: Option<String> = r.get(6)?;
            let nombre: Option<f64> = r.get(7)?;
            let code_valeur: Option<String> = r.get(9)?;
            Ok(ProprieteArticle {
                propriete_id: r.get(0)?,
                code: r.get(1)?,
                nom: r.get(2)?,
                groupe: r.get(3)?,
                type_donnee,
                unite: r.get(5)?,
                valeur: proprietes::canonique(type_donnee, texte.as_deref(), nombre, code_valeur.as_deref()),
                valeur_id: r.get(8)?,
                libelle: r.get(10)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut stmt =
        conn.prepare("SELECT type, reference FROM articles_references WHERE article_id = ?1 ORDER BY type, reference COLLATE NOCASE")?;
    article.references = stmt
        .query_map([id], |r| Ok(ReferenceArticle { type_reference: r.get(0)?, reference: r.get(1)? }))?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    article.associations = associations_de(conn, id)?;
    article.liees_depuis = liens(
        conn,
        id,
        "SELECT a.id, a.code, a.designation, u.code, a.statut, s.type, s.quantite
           FROM articles_associations s JOIN articles a ON a.id = s.article_source_id JOIN unites u ON u.id = a.unite_id
          WHERE s.article_cible_id = ?1 ORDER BY a.code COLLATE NOCASE, s.type",
    )?;

    let mut stmt = conn.prepare(
        "SELECT ae.filiere, ae.eco_contribution_id, e.code, e.libelle, coalesce(e.actif, 1), e.montant, ae.montant,
                ae.expression_montant
           FROM articles_eco_contributions ae
           LEFT JOIN eco_contributions e ON e.id = ae.eco_contribution_id
          WHERE ae.article_id = ?1 ORDER BY ae.filiere",
    )?;
    article.eco_contributions = stmt
        .query_map([id], |r| {
            Ok(EcoArticle {
                filiere: r.get(0)?,
                eco_contribution_id: r.get(1)?,
                code: r.get(2)?,
                libelle: r.get(3)?,
                actif: r.get(4)?,
                montant_bareme: r.get(5)?,
                montant: r.get(6)?,
                expression_montant: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    article.eco_montants = catalogue.eco_lignes(id);
    article.medias = super::medias::lister_article(conn, id)?;
    Ok(())
}

fn liens(conn: &Connection, id: i64, sql: &str) -> Resultat<Vec<AssociationArticle>> {
    let mut stmt = conn.prepare(sql)?;
    let liste = stmt
        .query_map([id], |r| {
            Ok(AssociationArticle {
                article_id: r.get(0)?,
                code: r.get(1)?,
                designation: r.get(2)?,
                unite: r.get(3)?,
                statut: r.get(4)?,
                type_association: r.get(5)?,
                quantite: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Articles liés d'un article, dans l'ordre saisi (fiche, et lignes de documents : C4b).
pub(crate) fn associations_de(conn: &Connection, id: i64) -> Resultat<Vec<AssociationArticle>> {
    liens(
        conn,
        id,
        "SELECT a.id, a.code, a.designation, u.code, a.statut, s.type, s.quantite
           FROM articles_associations s JOIN articles a ON a.id = s.article_cible_id JOIN unites u ON u.id = a.unite_id
          WHERE s.article_source_id = ?1 ORDER BY s.ordre, a.code COLLATE NOCASE, s.type",
    )
}

/// Crée un article dans une transaction existante (catalogue d'exemple).
pub(crate) fn creer_dans(tx: &Transaction<'_>, saisie: SaisieArticle) -> Resultat<i64> {
    let a = validation::preparer(saisie)?;
    let valeurs = verifier(tx, &a, None, None)?;
    let code = match &a.code {
        Some(code) => code.clone(),
        None => attribuer_code(tx)?,
    };
    let id = ecrire(tx, &a, None, &code, &valeurs)?;
    audit::tracer(
        tx,
        ENTITE,
        id,
        ActionAudit::Creation,
        Some(&json!({ "code": code, "nom": a.designation, "nature": a.nature.as_str() })),
    )?;
    Ok(id)
}

pub fn creer(conn: &mut Connection, saisie: SaisieArticle) -> Resultat<ArticleDetail> {
    let tx = conn.transaction()?;
    let id = creer_dans(&tx, saisie)?;
    let fiche = lire(&tx, id)?;
    tx.commit()?;
    Ok(fiche)
}

/// Modifie un article. Sans changement réel, rien n'est écrit ; sinon le journal
/// d'audit liste les champs modifiés.
pub fn modifier(conn: &mut Connection, id: i64, saisie: SaisieArticle) -> Resultat<ArticleDetail> {
    let a = validation::preparer(saisie)?;
    let tx = conn.transaction()?;
    let avant = lire(&tx, id)?;
    let valeurs = verifier(&tx, &a, Some(id), Some(&avant))?;
    let code = a.code.clone().unwrap_or_else(|| avant.code.clone());
    // Un article qu'une règle de configuration ajoute ou retire est désigné par son code
    // (audit : renommé, la règle ne le trouvait plus, sans rien dire).
    if !code.eq_ignore_ascii_case(&avant.code) {
        if let Some(r) = crate::configurateur::usages::regles_visant(&tx, &avant.code, false)?.first() {
            return erreur("code", tr!("L'article « {code} » est ajouté ou retiré par la {regle} : changez d'abord la règle.", code = avant.code, regle = r));
        }
    }
    ecrire(&tx, &a, Some(id), &code, &valeurs)?;
    let apres = lire(&tx, id)?;
    let champs = audit::champs_modifies(
        &serde_json::to_value(&avant).map_err(|e| AppError::base(e.to_string()))?,
        &serde_json::to_value(&apres).map_err(|e| AppError::base(e.to_string()))?,
        CHAMPS_CALCULES,
    );
    if champs.is_empty() {
        return Ok(avant); // transaction abandonnée : rien n'a changé
    }
    tx.execute("UPDATE articles SET modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1", [id])?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Modification, Some(&json!({ "champs": champs })))?;
    let apres = lire(&tx, id)?;
    tx.commit()?;
    Ok(apres)
}

pub fn archiver(conn: &mut Connection, id: i64) -> Resultat<()> {
    super::refuser_article_fournisseur(conn, id, "id")?;
    let tx = conn.transaction()?;
    archive::archiver(&tx, TableArchivable::Articles, id)?;
    tx.commit()?;
    Ok(())
}

pub fn restaurer(conn: &mut Connection, id: i64) -> Resultat<()> {
    super::refuser_article_fournisseur(conn, id, "id")?;
    let tx = conn.transaction()?;
    archive::restaurer(&tx, TableArchivable::Articles, id)?;
    tx.commit()?;
    Ok(())
}

/// Compte de vente d'une ligne de facture, figé à l'émission :
/// 1. acompte ou déduction d'acompte : clients – avances et acomptes reçus (4191) ;
/// 2. compte de vente de la catégorie comptable du client ;
/// 3. compte de l'article, sinon de sa famille, sinon le compte par défaut de sa nature ;
/// 4. ligne libre : vente de marchandises (marchandise) ou travaux (temps, forfait).
pub(crate) fn compte_vente_ligne(
    conn: &Connection,
    categorie_id: Option<i64>,
    ligne: &crate::ventes::model::Ligne,
    avance: bool,
) -> Resultat<Option<String>> {
    let defaut = |cle: &str| -> Resultat<Option<String>> {
        Ok(conn.query_row("SELECT compte FROM comptes_defaut WHERE cle = ?1", [cle], |r| r.get(0)).optional()?)
    };
    if avance {
        return defaut("avances_clients");
    }
    if let Some(id) = categorie_id {
        let compte: Option<String> =
            conn.query_row("SELECT compte_vente FROM categories_comptables WHERE id = ?1", [id], |r| r.get(0)).optional()?.flatten();
        if compte.is_some() {
            return Ok(compte);
        }
    }
    if let Some(article_id) = ligne.article_id {
        let article: Option<(Option<String>, Option<i64>, Nature)> = conn
            .query_row("SELECT compte_vente, famille_id, nature FROM articles WHERE id = ?1", [article_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?;
        if let Some((propre, famille, nature)) = article {
            // Article d'un catalogue fournisseur : les comptes de sa famille liée (étape C5b).
            let famille = match super::tarif_fournisseur::famille_liee_de(conn, article_id)? {
                Some(lien) => Some(lien),
                None if super::catalogue_fournisseur_de(conn, article_id)?.is_some() => None,
                None => famille,
            };
            return Ok(compte_effectif(conn, propre.as_deref(), famille, true, Some(nature.cle_compte_vente()))?.map(|c| c.numero));
        }
    }
    let marchandise: bool = conn.query_row(
        "SELECT coalesce((SELECT grandeur FROM unites WHERE code = ?1), 'piece') NOT IN ('temps', 'forfait')",
        [ligne.unite.as_deref().unwrap_or("")],
        |r| r.get(0),
    )?;
    defaut(if marchandise { "vente_marchandises" } else { "travaux" })
}

/// Compte d'achat propre à l'article, ou hérité de sa famille (sans le compte par défaut de sa
/// nature) : le premier choix pour figer le compte d'une ligne de facture fournisseur (7C).
pub(crate) fn compte_achat_propre(conn: &Connection, article_id: i64) -> Resultat<Option<String>> {
    let lu: Option<(Option<String>, Option<i64>)> =
        conn.query_row("SELECT compte_achat, famille_id FROM articles WHERE id = ?1", [article_id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    let Some((propre, famille)) = lu else { return Ok(None) };
    if propre.is_some() {
        return Ok(propre);
    }
    Ok(familles::compte_herite(conn, famille, false)?.map(|(numero, _)| numero))
}

/// Prix d'un fournisseur relevé sur une facture (7C).
pub(crate) struct NouveauPrixFournisseur<'a> {
    pub reference: Option<&'a str>,
    pub prix_achat: i64,
    pub remise: i64,
    pub date_prix: &'a str,
}

/// Nouveau prix d'un fournisseur pour un article, depuis une facture fournisseur (7C) : la ligne
/// `articles_fournisseurs` est mise à jour (ou créée si ce fournisseur ne vendait pas encore
/// l'article) ; comme dans `ecrire`, le prix d'achat de l'article suit son fournisseur principal.
/// Les documents de vente déjà établis ne changent pas.
pub(crate) fn mettre_a_jour_prix_fournisseur(
    tx: &Transaction<'_>,
    article_id: i64,
    fournisseur_id: i64,
    p: &NouveauPrixFournisseur<'_>,
    origine: &str,
) -> Resultat<()> {
    let (reference, prix_achat, remise, date_prix) = (p.reference, p.prix_achat, p.remise, p.date_prix);
    let modifiees = tx.execute(
        "UPDATE articles_fournisseurs SET prix_achat = ?3, remise = ?4, date_prix = ?5 WHERE article_id = ?1 AND fournisseur_id = ?2",
        rusqlite::params![article_id, fournisseur_id, prix_achat, remise, date_prix],
    )?;
    if modifiees == 0 {
        tx.execute(
            "INSERT INTO articles_fournisseurs (article_id, fournisseur_id, reference, prix_achat, remise, date_prix, principal, ordre)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, (SELECT coalesce(max(ordre), -1) + 1 FROM articles_fournisseurs WHERE article_id = ?1))",
            rusqlite::params![article_id, fournisseur_id, reference, prix_achat, remise, date_prix],
        )?;
    }
    tx.execute(
        "UPDATE articles SET prix_achat = ?2 WHERE id = ?1 AND nature <> 'ouvrage'
            AND EXISTS (SELECT 1 FROM articles_fournisseurs WHERE article_id = ?1 AND fournisseur_id = ?3 AND principal = 1)",
        rusqlite::params![article_id, calcul::prix_net(prix_achat, remise), fournisseur_id],
    )?;
    tx.execute("UPDATE articles SET modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1", [article_id])?;
    audit::tracer(tx, ENTITE, article_id, ActionAudit::Modification, Some(&json!({ "champs": ["fournisseurs"], "origine": origine })))?;
    Ok(())
}
