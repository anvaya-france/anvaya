//! Opérations sur les prix en masse (étape U6) : une sélection d'articles (famille, liste,
//! modèle de configuration, condition en formule), des prix visés (vente, achat, coefficient,
//! barèmes et tableaux, listes de prix, plus-values des réponses), un calcul (pourcentage,
//! montant ou formule du nouveau prix, arrondi), une date d'effet. L'aperçu n'écrit rien ;
//! l'application copie la base d'abord, écrit chaque prix seulement s'il vaut encore l'ancien
//! et garde l'ancien pour l'annulation ; une date future programme l'opération (appliquée à
//! l'ouverture de l'application). Règles : docs/catalogue.md « Opérations sur les prix ».

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

use super::evaluation::Catalogue;
use super::heritage::Familles;
use super::tarification::ContexteTarif;
use super::ModePrix;
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::expression::dictionnaire::Dictionnaire;
use crate::expression::evaluation::{Contexte, Valeur};
use crate::expression::types::{TypeExpr, Usage};
use crate::expression::{unites, Expression};
use crate::ventes::repo::aujourd_hui;

const ENTITE: &str = "operation_prix";
/// Lignes d'exemple et écartés montrés par l'aperçu, au plus.
const EXEMPLES_MAX: usize = 200;

fn erreur<T>(champ: impl Into<String>, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

// ---------------------------------------------------------------------------
// Saisie.
// ---------------------------------------------------------------------------

/// Les articles visés : chaque critère donné restreint la sélection.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    /// Une famille et ses sous-familles.
    #[serde(default)]
    pub famille_id: Option<i64>,
    /// Des articles choisis (sélection de la Bibliothèque).
    #[serde(default)]
    pub article_ids: Vec<i64>,
    /// Les articles d'un modèle de configuration, et les plus-values de ses réponses.
    #[serde(default)]
    pub modele_id: Option<i64>,
    /// Une condition du langage de formules sur l'article (`'BOIS' IN article.familles`).
    #[serde(default)]
    pub condition: Option<String>,
}

/// Les prix visés.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cibles {
    #[serde(default)]
    pub vente: bool,
    /// Prix d'achat de l'article et prix de son fournisseur principal.
    #[serde(default)]
    pub achat: bool,
    #[serde(default)]
    pub coefficient: bool,
    /// Barèmes de vente à prix fixe et lignes de leurs tableaux (prix par quantité, par cote).
    #[serde(default)]
    pub baremes: bool,
    /// Prix nets des listes de prix (une remise en % suit son prix de base).
    #[serde(default)]
    pub listes: bool,
    /// Plus-values des réponses du modèle choisi, et celles réglées pour ses articles.
    #[serde(default)]
    pub reponses: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModeCalcul {
    #[default]
    Pourcent,
    Montant,
    Formule,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arrondi {
    /// Au dix-millième d'euro (la précision des prix).
    #[default]
    Aucun,
    Centime,
    /// À 0,10 € près.
    Dixieme,
    Euro,
    /// Au prix finissant en ,90 juste au-dessus (10,10 → 10,90).
    Fin90,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Calcul {
    #[serde(default)]
    pub mode: ModeCalcul,
    /// Pourcentage (« 5 », « -2,5 ») ou montant en euros, selon le mode.
    #[serde(default)]
    pub valeur: Option<String>,
    /// Formule du nouveau prix, en euros : lit `prix` (l'ancien), `cout` et l'article.
    #[serde(default)]
    pub formule: Option<String>,
    #[serde(default)]
    pub arrondi: Arrondi,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieOperation {
    pub libelle: String,
    #[serde(default)]
    pub selection: Selection,
    #[serde(default)]
    pub cibles: Cibles,
    #[serde(default)]
    pub calcul: Calcul,
    /// AAAA-MM-JJ ; aujourd'hui par défaut. Plus tard : l'opération est programmée.
    #[serde(default)]
    pub date_effet: Option<String>,
    /// Après l'application : accepter les nouveaux prix des cas de test des modèles touchés et
    /// les publier (étape U2) à la date d'effet.
    #[serde(default)]
    pub publier_modeles: bool,
}

// ---------------------------------------------------------------------------
// Ce que l'opération change.
// ---------------------------------------------------------------------------

/// Un prix touché : où il est (genre et ligne de sa table), l'ancien et le nouveau.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneOperation {
    /// prix_vente, prix_achat, prix_fournisseur, coefficient, bareme, grille, liste.
    pub genre: String,
    pub objet_id: i64,
    pub article_id: Option<i64>,
    pub libelle: String,
    /// 1/10 000 € HT ; millièmes pour un coefficient.
    pub ancien: i64,
    pub nouveau: i64,
    /// appliquee, ignoree (changé entre-temps), annulee, gardee (changé depuis : pas annulé).
    pub etat: Option<String>,
    pub motif: Option<String>,
}

/// Un prix de la sélection qui ne change pas, et pourquoi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ecarte {
    pub libelle: String,
    pub motif: String,
}

/// Un devis ou une commande en cours dont des articles changent de prix de vente.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentTouche {
    pub id: i64,
    #[serde(rename = "type")]
    pub type_document: String,
    pub numero: Option<String>,
    pub client: String,
    /// Écart du total HT s'il était rechiffré (centimes) ; ses lignes gardent leur prix.
    pub ecart: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Apercu {
    /// Les prix qui changent (au plus `EXEMPLES_MAX` montrés ; `nombre` les compte tous).
    pub lignes: Vec<LigneOperation>,
    pub nombre: usize,
    /// Par genre : (genre, nombre).
    pub par_genre: Vec<(String, usize)>,
    /// Prix de la sélection que le calcul laisse identiques.
    pub inchanges: usize,
    pub ecartes: Vec<Ecarte>,
    pub documents: Vec<DocumentTouche>,
    /// Modèles de configuration touchés (réponses, tableaux de leurs articles).
    pub modeles: Vec<String>,
}

/// Un prix trouvé dans la sélection, avant le calcul.
struct Trouve {
    genre: &'static str,
    objet_id: i64,
    article_id: Option<i64>,
    libelle: String,
    valeur: i64,
    modele_id: Option<i64>,
    /// Barème « pour » N unités (millièmes : 100 000 = le cent) ; 1 000 sinon.
    pour: i64,
}

/// Table, colonne et clé de chaque genre (pour écrire et annuler).
fn emplacement(genre: &str) -> Option<(&'static str, &'static str)> {
    Some(match genre {
        "prix_vente" => ("articles", "prix_vente"),
        "prix_achat" => ("articles", "prix_achat"),
        "prix_fournisseur" => ("articles_fournisseurs", "prix_achat"),
        "coefficient" => ("articles", "coefficient"),
        "bareme" => ("baremes", "prix_base"),
        "grille" => ("grilles_prix_lignes", "prix_base"),
        "liste" => ("prix_particuliers", "prix"),
        _ => return None,
    })
}

fn texte(t: &Option<String>) -> Option<String> {
    t.as_ref().map(|x| x.trim().to_string()).filter(|x| !x.is_empty())
}

/// Nombre tapé à la française (« -2,5 ») ; `None` s'il ne se lit pas.
fn decimal(t: &str) -> Option<Decimal> {
    crate::commun::saisie::point_decimal(&t.trim().replace([' ', '\u{a0}', '\u{202f}'], "")).parse().ok()
}

fn catalogue_propre(conn: &Connection) -> Resultat<i64> {
    Ok(conn.query_row("SELECT id FROM catalogues WHERE type = 'propre'", [], |r| r.get(0))?)
}

/// Le dictionnaire des formules de l'opération : le catalogue, plus `prix` et `cout`.
fn dictionnaire(conn: &Connection) -> Resultat<Dictionnaire> {
    let mut d = Dictionnaire::du_catalogue(conn, catalogue_propre(conn)?, None)?;
    d.variables.insert("prix".into(), TypeExpr::Nombre);
    d.variables.insert("cout".into(), TypeExpr::Nombre);
    Ok(d)
}

/// Contexte d'une formule de l'opération : l'article (s'il y en a un), `prix` et `cout`.
struct ContexteOperation<'a> {
    article: &'a ContexteTarif,
    prix: Decimal,
    cout: Option<Decimal>,
}

impl Contexte for ContexteOperation<'_> {
    fn valeur(&self, cle: &str) -> Valeur {
        match cle {
            "prix" => Valeur::Nombre(self.prix),
            "cout" => self.cout.map_or(Valeur::Null, Valeur::Nombre),
            _ => self.article.valeur(cle),
        }
    }
}

/// Contrôle de la saisie (sans rien lire des prix).
fn verifier(conn: &Connection, s: &SaisieOperation) -> Resultat<()> {
    if s.libelle.trim().is_empty() {
        return erreur("libelle", tr!("Donnez un nom à l'opération (ex. Hausse menuiseries 2027)."));
    }
    let sel = &s.selection;
    if sel.famille_id.is_none() && sel.article_ids.is_empty() && sel.modele_id.is_none() && texte(&sel.condition).is_none() {
        return erreur("selection", tr!("Choisissez les articles : une famille, une sélection, un modèle ou une condition."));
    }
    let c = &s.cibles;
    if !(c.vente || c.achat || c.coefficient || c.baremes || c.listes || c.reponses) {
        return erreur("cibles", tr!("Choisissez au moins un prix à changer."));
    }
    if c.reponses && sel.modele_id.is_none() {
        return erreur("cibles.reponses", tr!("Les plus-values des réponses se changent pour un modèle de configuration : choisissez-le."));
    }
    let dico = dictionnaire(conn)?;
    if let Some(t) = texte(&sel.condition) {
        let e = Expression::analyser(&t).map_err(|e| AppError::validation("selection.condition", e.message))?;
        crate::expression::types::verifier(&e, Usage::Condition, &dico).map_err(|e| AppError::validation("selection.condition", e.message))?;
    }
    match s.calcul.mode {
        ModeCalcul::Pourcent | ModeCalcul::Montant => {
            let Some(v) = s.calcul.valeur.as_deref().and_then(decimal) else {
                return erreur("calcul.valeur", tr!("Indiquez un nombre (ex. 5 ou -2,5)."));
            };
            if s.calcul.mode == ModeCalcul::Pourcent && !(Decimal::from(-90)..=Decimal::from(1000)).contains(&v) {
                return erreur("calcul.valeur", tr!("Entre -90 et 1000 %."));
            }
            // Un montant au plus d'un million d'euros (audit : un nombre géant arrêtait
            // l'application au calcul).
            if s.calcul.mode == ModeCalcul::Montant && v.abs() > Decimal::from(1_000_000) {
                return erreur("calcul.valeur", tr!("Un montant d'au plus 1 000 000 €."));
            }
            if v.is_zero() && s.calcul.arrondi == Arrondi::Aucun {
                return erreur("calcul.valeur", tr!("Rien ne changerait : indiquez un nombre autre que 0, ou un arrondi."));
            }
        }
        ModeCalcul::Formule => {
            let Some(t) = texte(&s.calcul.formule) else {
                return erreur("calcul.formule", tr!("Écrivez la formule du nouveau prix (ex. round(prix * 1.04, 1) - 0.10)."));
            };
            let e = Expression::analyser(&t).map_err(|e| AppError::validation("calcul.formule", e.message))?;
            crate::expression::types::verifier(&e, Usage::Nombre, &dico).map_err(|e| AppError::validation("calcul.formule", e.message))?;
        }
    }
    if let Some(d) = texte(&s.date_effet) {
        if chrono::NaiveDate::parse_from_str(&d, "%Y-%m-%d").is_err() {
            return erreur("dateEffet", tr!("Date invalide."));
        }
    }
    Ok(())
}

/// Les articles de la sélection (catalogue propre, non archivés), avec leur contexte de formule.
fn articles(conn: &Connection, sel: &Selection, catalogue: &Catalogue) -> Resultat<Vec<i64>> {
    let mut ids: Vec<i64> = conn
        .prepare("SELECT id FROM articles WHERE catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre') AND statut <> 'archive' ORDER BY code")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if let Some(f) = sel.famille_id {
        let dans: HashSet<i64> = conn
            .prepare(
                "SELECT id FROM articles WHERE famille_id IN (WITH RECURSIVE sous(id) AS (SELECT ?1 UNION ALL SELECT f.id FROM familles_articles f JOIN sous s ON f.parent_id = s.id) SELECT id FROM sous)",
            )?
            .query_map([f], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        ids.retain(|id| dans.contains(id));
    }
    if !sel.article_ids.is_empty() {
        let choisis: HashSet<i64> = sel.article_ids.iter().copied().collect();
        ids.retain(|id| choisis.contains(id));
    }
    if let Some(m) = sel.modele_id {
        let du_modele: HashSet<i64> =
            conn.prepare("SELECT id FROM articles WHERE modele_configuration_id = ?1")?.query_map([m], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        ids.retain(|id| du_modele.contains(id));
    }
    if let Some(t) = texte(&sel.condition) {
        let e = Expression::analyser(&t).map_err(|e| AppError::validation("selection.condition", e.message))?;
        let mut gardes = Vec::new();
        for id in ids {
            let ctx = catalogue.contexte(id, 1000);
            match e.condition(&ctx) {
                Ok(true) => gardes.push(id),
                Ok(false) => {}
                Err(x) => return erreur("selection.condition", tr!("« {article} » : {erreur}", article = ctx.article_code.unwrap_or_default(), erreur = x.message)),
            }
        }
        ids = gardes;
    }
    Ok(ids)
}

/// Recense les prix visés de la sélection et ceux écartés (avec leur raison).
fn recenser(conn: &Connection, s: &SaisieOperation, ids: &[i64]) -> Resultat<(Vec<Trouve>, Vec<Ecarte>)> {
    let mut trouves = Vec::new();
    let mut ecartes = Vec::new();
    let familles = Familles::charger(conn)?;
    let selection: HashSet<i64> = ids.iter().copied().collect();
    let mut baremes_vus: HashSet<i64> = HashSet::new();
    let c = &s.cibles;
    for &id in ids {
        #[allow(clippy::type_complexity)]
        let (code, famille, mode, coef, prix_vente, prix_achat, compose, modele): (
            String,
            Option<i64>,
            Option<String>,
            Option<i64>,
            Option<i64>,
            Option<i64>,
            String,
            Option<i64>,
        ) = conn.query_row(
            "SELECT code, famille_id, mode_prix, coefficient, prix_vente, prix_achat, prix_compose, modele_configuration_id FROM articles WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
        )?;
        let mode_effectif = mode.as_deref().and_then(ModePrix::parse).or_else(|| familles.mode(famille));
        let par_coefficient = mode_effectif == Some(ModePrix::Coefficient);
        let mut ecarter = |quoi: String, motif: String| ecartes.push(Ecarte { libelle: format!("{code} · {quoi}"), motif });
        if c.vente {
            if compose == "somme_composants" {
                ecarter(tr!("prix de vente"), tr!("ouvrage : son prix suit ses composants"));
            } else if par_coefficient {
                ecarter(tr!("prix de vente"), tr!("calculé par coefficient : changez le coefficient ou le prix d'achat"));
            } else if let Some(p) = prix_vente {
                trouves.push(Trouve { genre: "prix_vente", objet_id: id, article_id: Some(id), libelle: tr!("{code} · prix de vente", code = code), valeur: p, modele_id: None, pour: 1000 });
            } else if modele.is_some() {
                ecarter(tr!("prix de vente"), tr!("produit configurable : son prix vient de son tableau et de ses réponses (« Barèmes et tableaux »)"));
            } else {
                ecarter(tr!("prix de vente"), tr!("prix sur demande"));
            }
        }
        if c.coefficient && par_coefficient {
            match coef {
                Some(k) if s.calcul.mode == ModeCalcul::Montant => {
                    let _ = k;
                    ecarter(tr!("coefficient"), tr!("un montant en euros ne s'ajoute pas à un coefficient"));
                }
                Some(k) => trouves.push(Trouve { genre: "coefficient", objet_id: id, article_id: Some(id), libelle: tr!("{code} · coefficient", code = code), valeur: k, modele_id: None, pour: 1000 }),
                None => ecarter(tr!("coefficient"), tr!("hérité de sa famille : changez-le sur la famille")),
            }
        }
        if c.achat {
            if let Some(p) = prix_achat {
                trouves.push(Trouve { genre: "prix_achat", objet_id: id, article_id: Some(id), libelle: tr!("{code} · prix d'achat", code = code), valeur: p, modele_id: None, pour: 1000 });
            }
            let fournisseur: Option<(i64, i64, String)> = conn
                .query_row(
                    "SELECT af.id, af.prix_achat, f.raison_sociale FROM articles_fournisseurs af JOIN fournisseurs f ON f.id = af.fournisseur_id
                      WHERE af.article_id = ?1 AND af.principal = 1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            if let Some((af, p, nom)) = fournisseur {
                trouves.push(Trouve { genre: "prix_fournisseur", objet_id: af, article_id: Some(id), libelle: tr!("{code} · prix de {fournisseur}", code = code, fournisseur = nom), valeur: p, modele_id: None, pour: 1000 });
            }
        }
        if c.baremes {
            let baremes: Vec<(i64, String, Option<i64>, Option<i64>, i64)> = conn
                .prepare(
                    "SELECT b.id, b.nom, b.prix_base, b.grille_id, b.prix_pour FROM articles_baremes ab JOIN baremes b ON b.id = ab.bareme_id
                      WHERE ab.article_id = ?1 AND b.sorte = 'vente' ORDER BY b.priorite DESC, b.id",
                )?
                .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for (b, nom, prix_base, grille, pour) in baremes {
                if !baremes_vus.insert(b) {
                    continue;
                }
                if let Some(motif) = bareme_partage(conn, b, &selection)? {
                    ecartes.push(Ecarte { libelle: tr!("{code} · barème « {bareme} »", code = code, bareme = nom), motif });
                    continue;
                }
                bareme_trouve(conn, &mut trouves, &mut ecartes, b, &format!("{code} · « {nom} »"), prix_base, grille, Some(id), modele, pour)?;
            }
        }
        if c.listes {
            let lignes: Vec<(i64, String, i64, Option<i64>)> = conn
                .prepare(
                    "SELECT p.id, t.nom, p.quantite_min, p.prix FROM prix_particuliers p JOIN tarifs t ON t.id = p.tarif_id
                      WHERE p.article_id = ?1 ORDER BY t.nom, p.quantite_min",
                )?
                .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for (p, tarif, qmin, prix) in lignes {
                let libelle = if qmin > 1000 {
                    tr!("{code} · liste « {liste} » dès {quantite}", code = code, liste = tarif, quantite = crate::commun::format::quantite(crate::i18n::langue_interface(), qmin))
                } else {
                    tr!("{code} · liste « {liste} »", code = code, liste = tarif)
                };
                match prix {
                    Some(v) => trouves.push(Trouve { genre: "liste", objet_id: p, article_id: Some(id), libelle, valeur: v, modele_id: None, pour: 1000 }),
                    None => ecartes.push(Ecarte { libelle, motif: motif_remise() }),
                }
            }
        }
        if c.reponses {
            // Plus-values réglées pour l'article (« Articles » de l'éditeur du modèle).
            let propres: Vec<(i64, String, String, Option<i64>, Option<i64>, i64)> = conn
                .prepare(
                    "SELECT b.id, q.libelle, r.libelle, b.prix_base, b.grille_id, b.prix_pour
                       FROM articles_questions_reponses a JOIN questions_reponses r ON r.id = a.reponse_id
                       JOIN questions q ON q.id = r.question_id JOIN baremes b ON b.id = a.bareme_id
                      WHERE a.article_id = ?1 ORDER BY q.code, r.ordre",
                )?
                .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for (b, q, r, prix_base, grille, pour) in propres {
                if baremes_vus.insert(b) {
                    bareme_trouve(conn, &mut trouves, &mut ecartes, b, &format!("{code} · {q} › {r}"), prix_base, grille, Some(id), modele, pour)?;
                }
            }
        }
    }
    // Plus-values des réponses du modèle et de ses sous-produits.
    if let (true, Some(m)) = (c.reponses, s.selection.modele_id) {
        let arbre = "WITH RECURSIVE arbre(id) AS (SELECT ?1 UNION SELECT s.modele_enfant_id FROM modeles_sous_produits s JOIN arbre a ON s.modele_id = a.id)";
        let reponses: Vec<(i64, i64, String, String, Option<i64>, Option<i64>, i64)> = conn
            .prepare(&format!(
                "{arbre}
                 SELECT DISTINCT b.id, q.id, q.libelle, r.libelle, b.prix_base, b.grille_id, b.prix_pour
                   FROM modeles_etapes_questions m JOIN questions q ON q.id = m.question_id
                   JOIN questions_reponses r ON r.question_id = q.id JOIN baremes b ON b.id = r.bareme_id
                  WHERE m.modele_id IN (SELECT id FROM arbre) ORDER BY q.code, r.ordre"
            ))?
            .query_map([m], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (b, question, q, r, prix_base, grille, pour) in reponses {
            if !baremes_vus.insert(b) {
                continue;
            }
            // Les questions se partagent entre modèles : une réponse d'une question placée aussi
            // dans un modèle hors de la sélection changerait ses prix en silence (audit) ; et un
            // sous-modèle de la sélection peut servir aussi dans un autre modèle (tous ceux qui
            // contiennent, à toute profondeur, un modèle qui pose la question comptent).
            let autres: Vec<String> = conn
                .prepare(&format!(
                    "{arbre},
                     pose(id) AS (SELECT modele_id FROM modeles_etapes_questions WHERE question_id = ?2),
                     haut(id) AS (SELECT id FROM pose UNION SELECT s.modele_id FROM modeles_sous_produits s JOIN haut h ON s.modele_enfant_id = h.id)
                     SELECT DISTINCT mc.nom FROM haut JOIN modeles_configuration mc ON mc.id = haut.id
                      WHERE haut.id NOT IN (SELECT id FROM arbre) ORDER BY mc.nom"
                ))?
                .query_map([m, question], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            if !autres.is_empty() {
                let noms = autres.iter().map(|n| format!("« {n} »")).collect::<Vec<_>>().join(", ");
                ecartes.push(Ecarte { libelle: format!("{q} › {r}"), motif: tr!("question partagée avec {modeles}", modeles = noms) });
                continue;
            }
            if let Some(motif) = bareme_partage(conn, b, &selection)? {
                ecartes.push(Ecarte { libelle: format!("{q} › {r}"), motif });
                continue;
            }
            bareme_trouve(conn, &mut trouves, &mut ecartes, b, &format!("{q} › {r}"), prix_base, grille, None, Some(m), pour)?;
        }
    }
    Ok((trouves, ecartes))
}

/// Pourquoi un barème ne se change pas avec la sélection : il sert aussi à un article hors de
/// la sélection, à une règle, ou à plus d'une réponse (audit de l'assistant).
fn bareme_partage(conn: &Connection, bareme: i64, selection: &HashSet<i64>) -> Resultat<Option<String>> {
    let articles: Vec<i64> =
        conn.prepare("SELECT article_id FROM articles_baremes WHERE bareme_id = ?1")?.query_map([bareme], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    if articles.iter().any(|a| !selection.contains(a)) {
        return Ok(Some(tr!("partagé avec des articles hors de la sélection")));
    }
    let (regles, reponses): (i64, i64) = conn.query_row(
        "SELECT (SELECT count(*) FROM regles WHERE bareme_id = ?1),
                (SELECT count(*) FROM questions_reponses WHERE bareme_id = ?1) + (SELECT count(*) FROM articles_questions_reponses WHERE bareme_id = ?1)",
        [bareme],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if regles > 0 {
        return Ok(Some(tr!("utilisé aussi par une règle de prix")));
    }
    if reponses > 1 || (reponses > 0 && !articles.is_empty()) {
        return Ok(Some(tr!("partagé avec d'autres prix (réponses, articles)")));
    }
    Ok(None)
}

/// Un barème : son prix fixe, ou les lignes de son tableau qui ont un prix (une ligne en
/// formule seule suit sa formule).
#[allow(clippy::too_many_arguments)]
fn bareme_trouve(
    conn: &Connection,
    trouves: &mut Vec<Trouve>,
    ecartes: &mut Vec<Ecarte>,
    bareme: i64,
    libelle: &str,
    prix_base: Option<i64>,
    grille: Option<i64>,
    article_id: Option<i64>,
    modele_id: Option<i64>,
    pour: i64,
) -> Resultat<()> {
    match grille {
        None => match prix_base {
            Some(p) => trouves.push(Trouve { genre: "bareme", objet_id: bareme, article_id, libelle: libelle.to_string(), valeur: p, modele_id, pour }),
            None => ecartes.push(Ecarte { libelle: libelle.to_string(), motif: motif_remise() }),
        },
        Some(g) => {
            let lignes: Vec<(i64, Option<i64>, Option<i64>, Option<String>)> = conn
                .prepare("SELECT id, prix_base, remise, formule FROM grilles_prix_lignes WHERE grille_id = ?1 ORDER BY priorite DESC, id")?
                .query_map([g], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let n = lignes.len();
            for (k, (l, prix, remise, formule)) in lignes.into_iter().enumerate() {
                let quoi = if n > 1 { tr!("{libelle}, ligne {ligne}", libelle = libelle, ligne = k + 1) } else { libelle.to_string() };
                match (prix, remise, formule) {
                    (Some(p), ..) => trouves.push(Trouve { genre: "grille", objet_id: l, article_id, libelle: quoi, valeur: p, modele_id, pour }),
                    (None, Some(_), _) => ecartes.push(Ecarte { libelle: quoi, motif: motif_remise() }),
                    // Case vide d'un tableau de prix : rien à changer.
                    (None, None, Some(f)) if f.trim() == crate::configurateur::grille::CASE_VIDE => {}
                    (None, None, Some(_)) => ecartes.push(Ecarte { libelle: quoi, motif: tr!("formule : elle suit ce qu'elle lit") }),
                    (None, None, None) => {}
                }
            }
        }
    }
    Ok(())
}

fn motif_remise() -> String {
    tr!("remise en % : elle suit le prix de base")
}

/// Arrondi d'un prix en euros.
fn arrondir(x: Decimal, a: Arrondi) -> Decimal {
    // Un prix nul reste nul : « finir en ,90 » ne fait pas payer une plus-value « incluse »
    // (audit de l'assistant).
    if x <= Decimal::ZERO {
        return Decimal::ZERO;
    }
    let pres = |d: u32| x.round_dp_with_strategy(d, RoundingStrategy::MidpointAwayFromZero);
    match a {
        Arrondi::Aucun => pres(4),
        Arrondi::Centime => pres(2),
        Arrondi::Dixieme => pres(1),
        Arrondi::Euro => pres(0),
        Arrondi::Fin90 => {
            let neuf = Decimal::new(90, 2);
            let v = x.floor() + neuf;
            if v < x { v + Decimal::ONE } else { v }
        }
    }
}

/// Nouvelle valeur d'un prix (1/10 000 €) ou d'un coefficient (millièmes).
fn nouvelle_valeur(t: &Trouve, s: &SaisieOperation, formule: Option<&Expression>, catalogue: &Catalogue, couts: &HashMap<i64, i64>) -> Result<i64, String> {
    let coefficient = t.genre == "coefficient";
    // Barème « pour » N unités (le cent, le mille) : le calcul et l'arrondi portent sur le prix
    // unitaire (audit de l'assistant : « + 0,50 € » s'ajoutait au prix du cent).
    let pour = unites::quantite(t.pour.max(1));
    let ancien = if coefficient { unites::quantite(t.valeur) } else { unites::prix(t.valeur) / pour };
    let calcule = match s.calcul.mode {
        ModeCalcul::Pourcent => {
            let p = s.calcul.valeur.as_deref().and_then(decimal).unwrap_or_default();
            ancien.checked_mul(Decimal::ONE + p / Decimal::from(100)).ok_or_else(prix_trop_grand)?
        }
        ModeCalcul::Montant => ancien.checked_add(s.calcul.valeur.as_deref().and_then(decimal).unwrap_or_default()).ok_or_else(|| tr!("montant trop grand"))?,
        ModeCalcul::Formule => {
            let vide = ContexteTarif::default();
            let article = t.article_id.map(|a| catalogue.contexte(a, 1000));
            let ctx = ContexteOperation {
                article: article.as_ref().unwrap_or(&vide),
                prix: ancien,
                cout: t.article_id.and_then(|a| couts.get(&a)).map(|c| unites::prix(*c)),
            };
            match formule.map(|f| f.evaluer(&ctx)) {
                Some(Ok(Valeur::Nombre(x))) => x,
                Some(Ok(Valeur::Null)) => return Err(tr!("la formule ne donne rien (une valeur lue est vide)")),
                Some(Ok(autre)) => return Err(tr!("la formule donne {genre}, pas un nombre", genre = autre.nom_type())),
                Some(Err(e)) => return Err(e.message),
                None => ancien,
            }
        }
    };
    let calcule = calcule.max(Decimal::ZERO);
    // Au-delà, les arrondis et conversions déborderaient (une formule peut donner n'importe quoi).
    if calcule > Decimal::from(1_000_000_000_000i64) {
        return Err(if coefficient { coefficient_trop_grand() } else { prix_trop_grand() });
    }
    if coefficient {
        let k = calcule
            .checked_mul(Decimal::from(1000))
            .ok_or_else(coefficient_trop_grand)?
            .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
            .to_i64()
            .ok_or_else(coefficient_trop_grand)?;
        return if k <= 0 { Err(tr!("un coefficient reste positif")) } else { Ok(k) };
    }
    // L'arrondi porte sur le prix tel qu'il s'écrit, pour `prix_pour` unités (« 13 € le cent ») :
    // arrondi à l'unité, un prix de 0,12 € devenait 0 € (audit).
    let pour_n = calcule.checked_mul(pour).ok_or_else(prix_trop_grand)?;
    let euros = arrondir(pour_n, s.calcul.arrondi).max(Decimal::ZERO);
    euros
        .checked_mul(Decimal::from(10_000))
        .and_then(|x| x.round().to_i64())
        .ok_or_else(prix_trop_grand)
}

fn prix_trop_grand() -> String {
    tr!("prix trop grand")
}

fn coefficient_trop_grand() -> String {
    tr!("coefficient trop grand")
}

/// Ce que l'opération changerait, sans rien écrire.
pub fn apercu(conn: &Connection, s: &SaisieOperation) -> Resultat<Apercu> {
    verifier(conn, s)?;
    let catalogue = Catalogue::charger(conn)?;
    let ids = articles(conn, &s.selection, &catalogue)?;
    let (trouves, mut ecartes) = recenser(conn, s, &ids)?;
    let formule = match (s.calcul.mode, texte(&s.calcul.formule)) {
        (ModeCalcul::Formule, Some(t)) => Some(Expression::analyser(&t).map_err(|e| AppError::validation("calcul.formule", e.message))?),
        _ => None,
    };
    let couts: HashMap<i64, i64> =
        conn.prepare("SELECT id, prix_achat FROM articles WHERE prix_achat IS NOT NULL")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut lignes = Vec::new();
    let mut inchanges = 0;
    let mut modeles: HashSet<i64> = HashSet::new();
    for t in &trouves {
        match nouvelle_valeur(t, s, formule.as_ref(), &catalogue, &couts) {
            Ok(n) if n == t.valeur => inchanges += 1,
            Ok(n) => {
                if let Some(m) = t.modele_id {
                    modeles.insert(m);
                }
                lignes.push(LigneOperation {
                    genre: t.genre.into(),
                    objet_id: t.objet_id,
                    article_id: t.article_id,
                    libelle: t.libelle.clone(),
                    ancien: t.valeur,
                    nouveau: n,
                    etat: None,
                    motif: None,
                });
            }
            Err(m) => ecartes.push(Ecarte { libelle: t.libelle.clone(), motif: m }),
        }
    }
    // Les modèles de configuration dont un article change de tableau ou de plus-value, ou dont
    // le prix suit un article changé (réponse « prix de l'article », composant : sixième audit).
    for l in &lignes {
        if let (Some(a), true) = (l.article_id, ["bareme", "grille"].contains(&l.genre.as_str())) {
            if let Some(m) = conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [a], |r| r.get::<_, Option<i64>>(0))? {
                modeles.insert(m);
            }
        }
        if let Some(a) = l.article_id {
            modeles.extend(modeles_qui_suivent(conn, a)?);
        }
    }
    let mut par_genre: BTreeMap<&str, usize> = BTreeMap::new();
    for l in &lignes {
        *par_genre.entry(l.genre.as_str()).or_default() += 1;
    }
    let par_genre = par_genre.into_iter().map(|(g, n)| (g.to_string(), n)).collect();
    let documents = documents_touches(conn, &lignes)?;
    let mut noms: Vec<String> = Vec::new();
    for m in &modeles {
        noms.push(conn.query_row("SELECT nom FROM modeles_configuration WHERE id = ?1", [m], |r| r.get(0))?);
    }
    noms.sort();
    let nombre = lignes.len();
    lignes.truncate(EXEMPLES_MAX);
    ecartes.truncate(EXEMPLES_MAX);
    Ok(Apercu { lignes, nombre, par_genre, inchanges, ecartes, documents, modeles: noms })
}

/// Devis en cours ou en attente et commandes en cours dont un article change de prix de vente
/// (fixe, ou par coefficient) : l'écart de leur total s'ils étaient rechiffrés au prix de
/// base (leurs lignes gardent leur prix). Barèmes et listes de prix ne sont pas estimés.
fn documents_touches(conn: &Connection, lignes: &[LigneOperation]) -> Resultat<Vec<DocumentTouche>> {
    let mut ecarts: HashMap<i64, i64> =
        lignes.iter().filter(|l| l.genre == "prix_vente").filter_map(|l| l.article_id.map(|a| (a, l.nouveau - l.ancien))).collect();
    // Articles vendus par coefficient : leur prix de vente suit le coût et le coefficient (C9).
    let familles = Familles::charger(conn)?;
    let par_coefficient: HashSet<i64> = lignes.iter().filter(|l| ["prix_achat", "coefficient"].contains(&l.genre.as_str())).filter_map(|l| l.article_id).collect();
    for a in par_coefficient {
        let (famille, mode, coefficient, prix_achat): (Option<i64>, Option<String>, Option<i64>, Option<i64>) =
            conn.query_row("SELECT famille_id, mode_prix, coefficient, prix_achat FROM articles WHERE id = ?1", [a], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        let reglages = familles.reglages(famille, mode.as_deref().and_then(ModePrix::parse), coefficient, None);
        let (ModePrix::Coefficient, Some(k_avant), Some(cout_avant)) = (reglages.mode, reglages.coefficient, prix_achat) else { continue };
        let nouveau = |genre: &str, defaut: i64| lignes.iter().find(|l| l.article_id == Some(a) && l.genre == genre).map_or(defaut, |l| l.nouveau);
        let (cout_apres, k_apres) = (nouveau("prix_achat", cout_avant), nouveau("coefficient", k_avant));
        let ecart = super::calcul::prix_coefficient(cout_apres, k_apres) - super::calcul::prix_coefficient(cout_avant, k_avant);
        if ecart != 0 {
            *ecarts.entry(a).or_default() += ecart;
        }
    }
    if ecarts.is_empty() {
        return Ok(Vec::new());
    }
    let mut par_document: BTreeMap<i64, DocumentTouche> = BTreeMap::new();
    let mut stmt = conn.prepare(
        "SELECT d.id, d.type, d.numero, d.client_nom, l.article_id, l.quantite, l.remise
           FROM documents_vente_lignes l JOIN documents_vente d ON d.id = l.document_id
          WHERE l.article_id IS NOT NULL AND l.configuration IS NULL AND l.rattachement IS NULL
            AND ((d.type = 'devis' AND d.etat IN ('en_cours', 'en_attente')) OR (d.type = 'commande_client' AND d.etat = 'en_cours'))",
    )?;
    let lus = stmt.query_map([], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, String>(3)?, r.get::<_, i64>(4)?, r.get::<_, i64>(5)?, r.get::<_, i64>(6)?))
    })?;
    for l in lus {
        let (id, genre, numero, client, article, quantite, remise) = l?;
        let Some(ecart) = ecarts.get(&article) else { continue };
        // 1/10 000 € × millièmes, remise déduite → centimes.
        let dix_milliemes = i128::from(*ecart) * i128::from(quantite) / 1000 * i128::from(10_000 - remise) / 10_000;
        let centimes = ((dix_milliemes + dix_milliemes.signum() * 50) / 100) as i64;
        par_document.entry(id).or_insert(DocumentTouche { id, type_document: genre, numero, client, ecart: 0 }).ecart += centimes;
    }
    Ok(par_document.into_values().filter(|d| d.ecart != 0).collect())
}

// ---------------------------------------------------------------------------
// Opérations enregistrées : créer, appliquer, programmer, annuler.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationPrix {
    pub id: i64,
    pub libelle: String,
    pub selection: Selection,
    pub cibles: Cibles,
    pub calcul: Calcul,
    pub date_effet: String,
    pub publier_modeles: bool,
    /// programmee, appliquee, annulee.
    pub etat: String,
    pub cree_le: String,
    pub appliquee_le: Option<String>,
    pub annulee_le: Option<String>,
    /// Copie de la base faite avant l'application.
    pub sauvegarde: Option<String>,
    /// Résumé : nombre de prix changés, écartés, modèles publiés, remarques.
    pub bilan: Option<Json>,
    /// Les prix changés (fiche seulement).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lignes: Vec<LigneOperation>,
}

fn lire_ligne(r: &rusqlite::Row<'_>) -> rusqlite::Result<OperationPrix> {
    let json = |i: usize| -> rusqlite::Result<Json> { Ok(serde_json::from_str(&r.get::<_, String>(i)?).unwrap_or(Json::Null)) };
    Ok(OperationPrix {
        id: r.get(0)?,
        libelle: r.get(1)?,
        selection: serde_json::from_value(json(2)?).unwrap_or_default(),
        cibles: serde_json::from_value(json(3)?).unwrap_or_default(),
        calcul: serde_json::from_value(json(4)?).unwrap_or_default(),
        date_effet: r.get(5)?,
        publier_modeles: r.get(6)?,
        etat: r.get(7)?,
        cree_le: r.get(8)?,
        appliquee_le: r.get(9)?,
        annulee_le: r.get(10)?,
        sauvegarde: r.get(11)?,
        bilan: r.get::<_, Option<String>>(12)?.and_then(|b| serde_json::from_str(&b).ok()),
        lignes: Vec::new(),
    })
}

const COLONNES: &str = "id, libelle, selection, cibles, calcul, date_effet, publier_modeles, etat, cree_le, appliquee_le, annulee_le, sauvegarde, bilan";

pub fn lister(conn: &Connection) -> Resultat<Vec<OperationPrix>> {
    Ok(conn.prepare(&format!("SELECT {COLONNES} FROM operations_prix ORDER BY cree_le DESC, id DESC"))?.query_map([], lire_ligne)?.collect::<rusqlite::Result<_>>()?)
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<OperationPrix> {
    let mut o = conn
        .query_row(&format!("SELECT {COLONNES} FROM operations_prix WHERE id = ?1"), [id], lire_ligne)
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Opération introuvable.")))?;
    o.lignes = conn
        .prepare("SELECT genre, objet_id, article_id, libelle, ancien, nouveau, etat, motif FROM operations_prix_lignes WHERE operation_id = ?1 ORDER BY id")?
        .query_map([id], |r| {
            Ok(LigneOperation {
                genre: r.get(0)?,
                objet_id: r.get(1)?,
                article_id: r.get(2)?,
                libelle: r.get(3)?,
                ancien: r.get(4)?,
                nouveau: r.get(5)?,
                etat: r.get(6)?,
                motif: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(o)
}

/// Enregistre une opération : appliquée tout de suite si sa date est aujourd'hui (après une
/// copie de la base dans `dossier_sauvegardes`), programmée si elle est plus tard.
pub fn creer(conn: &mut Connection, s: SaisieOperation, dossier_sauvegardes: Option<&Path>) -> Resultat<OperationPrix> {
    let aujourdhui = aujourd_hui();
    let date = texte(&s.date_effet).unwrap_or_else(|| aujourdhui.clone());
    if date < aujourdhui {
        return erreur("dateEffet", tr!("Une opération ne s'applique pas dans le passé : aujourd'hui ou plus tard."));
    }
    let a = apercu(conn, &s)?;
    if a.nombre == 0 {
        return erreur("selection", tr!("Aucun prix ne change avec ces choix (voir les prix écartés)."));
    }
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO operations_prix (libelle, selection, cibles, calcul, date_effet, publier_modeles) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            s.libelle.trim(),
            json!(s.selection).to_string(),
            json!(s.cibles).to_string(),
            json!(s.calcul).to_string(),
            date,
            s.publier_modeles
        ],
    )?;
    let id = tx.last_insert_rowid();
    audit::tracer(&tx, ENTITE, id, ActionAudit::Creation, Some(&json!({ "libelle": s.libelle.trim(), "dateEffet": date })))?;
    tx.commit()?;
    if date <= aujourdhui {
        appliquer(conn, id, dossier_sauvegardes)
    } else {
        lire(conn, id)
    }
}

fn saisie_de(o: &OperationPrix) -> SaisieOperation {
    SaisieOperation {
        libelle: o.libelle.clone(),
        selection: o.selection.clone(),
        cibles: o.cibles.clone(),
        calcul: o.calcul.clone(),
        date_effet: Some(o.date_effet.clone()),
        publier_modeles: o.publier_modeles,
    }
}

/// Applique une opération programmée (à sa date, ou tout de suite) : copie de la base, puis
/// chaque prix écrit s'il vaut encore l'ancien ; modèles publiés si demandé.
pub fn appliquer(conn: &mut Connection, id: i64, dossier_sauvegardes: Option<&Path>) -> Resultat<OperationPrix> {
    let o = lire(conn, id)?;
    if o.etat != "programmee" {
        return erreur("etat", tr!("Cette opération n'est plus à appliquer."));
    }
    let saisie = saisie_de(&o);
    // Calculé sur les prix d'aujourd'hui (ceux d'une opération programmée ont pu changer).
    let a = apercu(conn, &SaisieOperation { date_effet: None, ..saisie.clone() })?;
    let tous = {
        // L'aperçu ne garde que les premiers exemples : on recalcule tout pour écrire.
        let catalogue = Catalogue::charger(conn)?;
        let ids = articles(conn, &saisie.selection, &catalogue)?;
        let (trouves, _) = recenser(conn, &saisie, &ids)?;
        let formule = match (saisie.calcul.mode, texte(&saisie.calcul.formule)) {
            (ModeCalcul::Formule, Some(t)) => Expression::analyser(&t).ok(),
            _ => None,
        };
        let couts: HashMap<i64, i64> =
            conn.prepare("SELECT id, prix_achat FROM articles WHERE prix_achat IS NOT NULL")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        trouves
            .iter()
            .filter_map(|t| match nouvelle_valeur(t, &saisie, formule.as_ref(), &catalogue, &couts) {
                Ok(n) if n != t.valeur => Some((t, n)),
                _ => None,
            })
            .map(|(t, n)| LigneOperation {
                genre: t.genre.into(),
                objet_id: t.objet_id,
                article_id: t.article_id,
                libelle: t.libelle.clone(),
                ancien: t.valeur,
                nouveau: n,
                etat: None,
                motif: None,
            })
            .collect::<Vec<_>>()
    };
    // Modèles à publier (C4 de l'audit) : seulement si leur brouillon est propre avant
    // l'opération (identique à la version en vigueur, cas de test au prix attendu) ; sinon la
    // publication emporterait d'autres changements, et les cas de test perdraient leur rôle.
    let mut a_publier = Vec::new();
    let mut refus = Vec::new();
    if o.publier_modeles {
        for m in modeles_vises(conn, &o, &tous)? {
            match brouillon_propre(conn, m)? {
                None => a_publier.push(m),
                Some(raison) => refus.push(raison),
            }
        }
    }
    let sauvegarde = match dossier_sauvegardes {
        Some(d) => Some(crate::sauvegarde::sauvegarde_avant_prix(conn, d, id)?),
        None => None,
    };
    let tx = conn.transaction()?;
    // L'opération est réservée dans la transaction : une autre fenêtre (ou l'ouverture) qui
    // l'appliquerait en même temps ne l'applique pas une seconde fois (C7).
    if tx.execute("UPDATE operations_prix SET etat = 'appliquee' WHERE id = ?1 AND etat = 'programmee'", [id])? == 0 {
        return erreur("etat", tr!("Cette opération vient d'être appliquée."));
    }
    let mut appliques = 0;
    let mut articles_touches: BTreeMap<i64, Vec<Json>> = BTreeMap::new();
    for l in &tous {
        let (table, colonne) = emplacement(&l.genre).ok_or_else(|| AppError::base(tr!("Genre de prix inconnu.")))?;
        let n = tx.execute(&format!("UPDATE {table} SET {colonne} = ?1 WHERE id = ?2 AND {colonne} = ?3"), params![l.nouveau, l.objet_id, l.ancien])?;
        let (etat, motif) = if n == 1 {
            appliques += 1;
            if let Some(a) = l.article_id {
                articles_touches.entry(a).or_default().push(json!({ "prix": l.genre, "ancien": l.ancien, "nouveau": l.nouveau }));
            }
            ("appliquee", None)
        } else {
            ("ignoree", Some(tr!("changé entre l'aperçu et l'écriture")))
        };
        tx.execute(
            "INSERT INTO operations_prix_lignes (operation_id, genre, objet_id, article_id, libelle, ancien, nouveau, etat, motif, cle)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![id, l.genre, l.objet_id, l.article_id, l.libelle, l.ancien, l.nouveau, etat, motif, cle_de(&tx, &l.genre, l.objet_id)?],
        )?;
    }
    tx.execute(
        "UPDATE articles SET modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id IN (SELECT DISTINCT article_id FROM operations_prix_lignes WHERE operation_id = ?1 AND etat = 'appliquee' AND genre IN ('prix_vente', 'prix_achat', 'coefficient'))",
        [id],
    )?;
    for (article, prix) in &articles_touches {
        audit::tracer(&tx, "article", *article, ActionAudit::Modification, Some(&json!({ "operationPrix": o.libelle, "prix": prix })))?;
    }
    let mut bilan = json!({ "appliques": appliques, "ecartes": a.ecartes.len(), "inchanges": a.inchanges, "modeles": a.modeles });
    tx.execute(
        "UPDATE operations_prix SET appliquee_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), sauvegarde = ?2, bilan = ?3 WHERE id = ?1",
        params![id, sauvegarde.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()), bilan.to_string()],
    )?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Modification, Some(&json!({ "appliquee": appliques })))?;
    tx.commit()?;

    // Modèles de configuration : nouveaux prix attendus des cas de test, puis publication ; ce
    // qu'il faut pour revenir en arrière est gardé dans le bilan (C6).
    if o.publier_modeles {
        let mut publies = Vec::new();
        let mut publications = Vec::new();
        for m in a_publier {
            match publier_modele(conn, m, &o) {
                Ok((texte, trace)) => {
                    publies.push(texte);
                    publications.push(trace);
                }
                Err(e) => refus.push(e.to_string()),
            }
        }
        bilan["publies"] = json!(publies);
        bilan["publications"] = json!(publications);
        bilan["refusPublication"] = json!(refus);
        conn.execute("UPDATE operations_prix SET bilan = ?2 WHERE id = ?1", params![id, bilan.to_string()])?;
    }
    lire(conn, id)
}

/// Clé naturelle d'une ligne de prix, pour la retrouver si elle est recréée (C5) : prix
/// fournisseur, prix de liste, ligne de tableau.
fn cle_de(conn: &Connection, genre: &str, objet: i64) -> Resultat<Option<String>> {
    let cle: Option<Json> = match genre {
        "prix_fournisseur" => conn
            .query_row("SELECT article_id, fournisseur_id FROM articles_fournisseurs WHERE id = ?1", [objet], |r| {
                Ok(json!({ "article": r.get::<_, i64>(0)?, "fournisseur": r.get::<_, i64>(1)? }))
            })
            .optional()?,
        "liste" => conn
            .query_row("SELECT article_id, tarif_id, quantite_min, debut, fin FROM prix_particuliers WHERE id = ?1", [objet], |r| {
                Ok(json!({
                    "article": r.get::<_, i64>(0)?,
                    "tarif": r.get::<_, i64>(1)?,
                    "quantiteMin": r.get::<_, i64>(2)?,
                    "debut": r.get::<_, Option<String>>(3)?,
                    "fin": r.get::<_, Option<String>>(4)?,
                }))
            })
            .optional()?,
        "grille" => {
            let ligne: Option<(i64, i64)> =
                conn.query_row("SELECT grille_id, priorite FROM grilles_prix_lignes WHERE id = ?1", [objet], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            match ligne {
                None => None,
                Some((grille, priorite)) => {
                    let bareme: Option<i64> = conn.query_row("SELECT id FROM baremes WHERE grille_id = ?1 LIMIT 1", [grille], |r| r.get(0)).optional()?;
                    let proprietaire = match bareme {
                        Some(b) => proprietaire_bareme(conn, b)?,
                        None => None,
                    };
                    Some(json!({ "grille": grille, "priorite": priorite, "conditions": conditions_de(conn, objet)?, "bareme": proprietaire }))
                }
            }
        }
        "bareme" => proprietaire_bareme(conn, objet)?.map(|p| json!({ "bareme": p })),
        _ => None,
    };
    Ok(cle.map(|c| c.to_string()))
}

/// Ce qui porte un barème, stable quand l'écran le recrée à chaque enregistrement (audit) : la
/// réponse (question, réponse), la réponse réglée pour un article, ou l'article et le nom du
/// barème.
fn proprietaire_bareme(conn: &Connection, bareme: i64) -> Resultat<Option<Json>> {
    let reponse = conn
        .query_row(
            "SELECT q.code, r.code FROM questions_reponses r JOIN questions q ON q.id = r.question_id WHERE r.bareme_id = ?1",
            [bareme],
            |r| Ok(json!({ "question": r.get::<_, String>(0)?, "reponse": r.get::<_, String>(1)? })),
        )
        .optional()?;
    if reponse.is_some() {
        return Ok(reponse);
    }
    let reglage = conn
        .query_row(
            "SELECT a.article_id, q.code, r.code FROM articles_questions_reponses a
               JOIN questions q ON q.id = a.question_id JOIN questions_reponses r ON r.id = a.reponse_id
              WHERE a.bareme_id = ?1",
            [bareme],
            |r| Ok(json!({ "article": r.get::<_, i64>(0)?, "question": r.get::<_, String>(1)?, "reponse": r.get::<_, String>(2)? })),
        )
        .optional()?;
    if reglage.is_some() {
        return Ok(reglage);
    }
    Ok(conn
        .query_row(
            "SELECT ab.article_id, b.nom FROM articles_baremes ab JOIN baremes b ON b.id = ab.bareme_id WHERE ab.bareme_id = ?1 ORDER BY ab.article_id LIMIT 1",
            [bareme],
            |r| Ok(json!({ "article": r.get::<_, i64>(0)?, "nom": r.get::<_, String>(1)? })),
        )
        .optional()?)
}

/// Le barème qui porte aujourd'hui ce propriétaire (voir `proprietaire_bareme`).
fn bareme_de(conn: &Connection, p: &Json) -> Resultat<Option<i64>> {
    let s = |k: &str| p.get(k).and_then(Json::as_str).map(String::from);
    let article = p.get("article").and_then(Json::as_i64);
    let trouve: Option<Option<i64>> = match (article, s("question"), s("reponse"), s("nom")) {
        (None, Some(q), Some(r), _) => conn
            .query_row(
                "SELECT r.bareme_id FROM questions_reponses r JOIN questions q ON q.id = r.question_id
                  WHERE q.code = ?1 COLLATE NOCASE AND r.code = ?2 COLLATE NOCASE",
                params![q, r],
                |x| x.get(0),
            )
            .optional()?,
        (Some(a), Some(q), Some(r), _) => conn
            .query_row(
                "SELECT x.bareme_id FROM articles_questions_reponses x
                   JOIN questions q ON q.id = x.question_id JOIN questions_reponses r ON r.id = x.reponse_id
                  WHERE x.article_id = ?1 AND q.code = ?2 COLLATE NOCASE AND r.code = ?3 COLLATE NOCASE",
                params![a, q, r],
                |x| x.get(0),
            )
            .optional()?,
        (Some(a), None, None, Some(nom)) => conn
            .query_row(
                "SELECT b.id FROM articles_baremes ab JOIN baremes b ON b.id = ab.bareme_id WHERE ab.article_id = ?1 AND b.nom = ?2 ORDER BY b.id DESC LIMIT 1",
                params![a, nom],
                |x| x.get(0),
            )
            .optional()?
            .map(Some),
        _ => None,
    };
    Ok(trouve.flatten())
}

/// Conditions d'une ligne de tableau, triées : sa signature.
fn conditions_de(conn: &Connection, ligne: i64) -> Resultat<Vec<String>> {
    let mut v: Vec<String> = conn
        .prepare("SELECT operande || '|' || operateur || '|' || valeur || '|' || coalesce(valeur_max, '') FROM grilles_prix_conditions WHERE ligne_id = ?1")?
        .query_map([ligne], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    v.sort();
    Ok(v)
}

/// La ligne de prix d'aujourd'hui qui porte cette clé (recréée depuis l'opération).
fn retrouver(conn: &Connection, genre: &str, cle: &str) -> Resultat<Option<i64>> {
    let c: Json = serde_json::from_str(cle).unwrap_or(Json::Null);
    let n = |k: &str| c.get(k).and_then(Json::as_i64);
    Ok(match genre {
        "prix_fournisseur" => conn
            .query_row("SELECT id FROM articles_fournisseurs WHERE article_id = ?1 AND fournisseur_id = ?2", params![n("article"), n("fournisseur")], |r| r.get(0))
            .optional()?,
        "liste" => conn
            .query_row(
                "SELECT id FROM prix_particuliers WHERE article_id = ?1 AND tarif_id = ?2 AND quantite_min = ?3 AND debut IS ?4 AND fin IS ?5",
                params![n("article"), n("tarif"), n("quantiteMin"), c.get("debut").and_then(Json::as_str), c.get("fin").and_then(Json::as_str)],
                |r| r.get(0),
            )
            .optional()?,
        "bareme" => match c.get("bareme") {
            Some(p) => bareme_de(conn, p)?,
            None => None,
        },
        "grille" => {
            let voulues: Vec<String> = c.get("conditions").and_then(Json::as_array).map(|l| l.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            // Grille recréée avec son barème : retrouvée par le propriétaire du barème (M13).
            let existe: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM grilles_prix WHERE id = ?1)", params![n("grille")], |r| r.get(0))?;
            let grille = if existe {
                n("grille")
            } else {
                match c.get("bareme").filter(|p| !p.is_null()) {
                    Some(p) => match bareme_de(conn, p)? {
                        Some(b) => conn.query_row("SELECT grille_id FROM baremes WHERE id = ?1", [b], |r| r.get::<_, Option<i64>>(0)).optional()?.flatten(),
                        None => None,
                    },
                    None => None,
                }
            };
            let lignes: Vec<i64> = conn
                .prepare("SELECT id FROM grilles_prix_lignes WHERE grille_id = ?1 AND priorite = ?2")?
                .query_map(params![grille, n("priorite")], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let mut trouvee = None;
            for l in lignes {
                if conditions_de(conn, l)? == voulues {
                    trouvee = Some(l);
                    break;
                }
            }
            trouvee
        }
        _ => None,
    })
}

/// Les modèles que l'opération touchera : réponses du modèle choisi, tableaux de leurs articles.
fn modeles_vises(conn: &Connection, o: &OperationPrix, lignes: &[LigneOperation]) -> Resultat<Vec<i64>> {
    let mut modeles: HashSet<i64> = HashSet::new();
    for l in lignes.iter().filter(|l| ["bareme", "grille"].contains(&l.genre.as_str())) {
        if let Some(a) = l.article_id {
            if let Some(m) = conn.query_row("SELECT modele_configuration_id FROM articles WHERE id = ?1", [a], |r| r.get::<_, Option<i64>>(0))? {
                modeles.insert(m);
            }
        }
    }
    if let (true, Some(m)) = (o.cibles.reponses, o.selection.modele_id) {
        modeles.insert(m);
    }
    for a in lignes.iter().filter_map(|l| l.article_id) {
        modeles.extend(modeles_qui_suivent(conn, a)?);
    }
    let mut v: Vec<i64> = modeles.into_iter().collect();
    v.sort();
    Ok(v)
}

/// Modèles utilisés par un article dont le prix suit cet article : une réponse au « prix de
/// l'article », ou un composant de l'ouvrage configuré (et les modèles qui les contiennent).
/// Seulement les modèles déjà publiés : un brouillon jamais publié suit ses prix en direct, il
/// n'est pas figé par l'opération (relecture du sixième audit).
pub(crate) fn modeles_qui_suivent(conn: &Connection, article: i64) -> Resultat<Vec<i64>> {
    Ok(conn
        .prepare(
            "WITH RECURSIVE m(id) AS (
               SELECT e.modele_id FROM questions_reponses r JOIN modeles_etapes_questions e ON e.question_id = r.question_id
                WHERE r.article_id = ?1 AND r.prix_article = 1
               UNION SELECT a.modele_configuration_id FROM articles_composants c JOIN articles a ON a.id = c.ouvrage_id
                WHERE c.article_id = ?1 AND a.modele_configuration_id IS NOT NULL
               UNION SELECT s.modele_id FROM modeles_sous_produits s JOIN m ON s.modele_enfant_id = m.id)
             SELECT id FROM m WHERE EXISTS (SELECT 1 FROM articles WHERE modele_configuration_id = m.id)
               AND EXISTS (SELECT 1 FROM modeles_versions v WHERE v.modele_id = m.id)",
        )?
        .query_map([article], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

fn nom_modele(conn: &Connection, modele: i64) -> Resultat<String> {
    Ok(conn.query_row("SELECT nom FROM modeles_configuration WHERE id = ?1", [modele], |r| r.get(0))?)
}

/// Pourquoi le brouillon d'un modèle ne se publie pas avec l'opération : il a déjà des
/// changements non publiés, ou des cas de test qui ne donnent pas leur prix attendu.
fn brouillon_propre(conn: &Connection, modele: i64) -> Resultat<Option<String>> {
    let nom = nom_modele(conn, modele)?;
    let etat = crate::configurateur::publication::etat(conn, modele)?;
    // Une version programmée : publier aujourd'hui avancerait ses prix, et elle effacerait
    // ensuite ceux de l'opération (relecture du sixième audit).
    if etat.versions.iter().any(|v| v.etat == crate::configurateur::publication::EtatVersion::Programmee) {
        return Ok(Some(tr!("« {nom} » a une version programmée : publiez les nouveaux prix après sa date d'effet, ou annulez-la d'abord.", nom = nom)));
    }
    if etat.articles.iter().any(|a| a.version.is_some() && a.modifie) {
        return Ok(Some(tr!("« {nom} » : son brouillon a déjà des changements non publiés ; publiez-le (ou annulez-les), puis publiez les nouveaux prix.", nom = nom)));
    }
    let cas = crate::configurateur::cas_test::lancer(conn, modele, None)?;
    if cas.iter().any(|r| r.statut.bloque()) {
        return Ok(Some(tr!("« {nom} » : des cas de test ne donnent pas leur prix attendu avant l'opération ; corrigez-les d'abord (onglet « Tests »).", nom = nom)));
    }
    Ok(None)
}

/// La version du modèle en vigueur aujourd'hui (la plus récente), s'il y en a une.
fn version_du_jour(conn: &Connection, modele: i64) -> Resultat<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT id FROM modeles_versions WHERE modele_id = ?1 AND date_effet <= ?2 ORDER BY date_effet DESC, numero DESC LIMIT 1",
            params![modele, aujourd_hui()],
            |r| r.get(0),
        )
        .optional()?)
}

/// Nouveaux prix attendus des cas de test (tous ensemble), puis publication : « version N »,
/// et ce qu'il faut pour revenir en arrière (version d'avant, anciens prix attendus).
fn publier_modele(conn: &mut Connection, modele: i64, o: &OperationPrix) -> Resultat<(String, Json)> {
    let nom = nom_modele(conn, modele)?;
    let resultats = crate::configurateur::cas_test::lancer(conn, modele, None)?;
    let resultats: Vec<_> = resultats.into_iter().filter(|r| r.statut != crate::configurateur::cas_test::StatutCas::HorsModele).collect();
    if let Some(r) = resultats.iter().find(|r| r.prix_obtenu.is_none()) {
        return erreur("tests", tr!("« {nom} » : le cas « {cas} » ne s'évalue pas avec les nouveaux prix ; rien n'est publié.", nom = nom, cas = r.nom));
    }
    let avant = version_du_jour(conn, modele)?;
    let mut cas = Vec::new();
    let tx = conn.transaction()?;
    for r in &resultats {
        let nouveau = r.prix_obtenu.unwrap_or(r.prix_attendu);
        if nouveau != r.prix_attendu {
            tx.execute("UPDATE modeles_cas_test SET prix_attendu = ?2, modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1", params![r.cas_id, nouveau])?;
            cas.push(json!({ "id": r.cas_id, "ancien": r.prix_attendu, "nouveau": nouveau }));
        }
    }
    audit::tracer(&tx, "modele_configuration", modele, ActionAudit::Modification, Some(&json!({ "operationPrix": o.libelle, "casDeTest": cas })))?;
    tx.commit()?;
    let date = std::cmp::max(o.date_effet.clone(), aujourd_hui());
    match crate::configurateur::publication::publier(conn, modele, Some(&date), Some(&tr!("Opération sur les prix « {operation} »", operation = o.libelle))) {
        Ok(v) => Ok((tr!("« {nom} », version {version}", nom = nom, version = v.numero), json!({ "modele": modele, "avant": avant, "version": v.id, "cas": cas }))),
        Err(e) => {
            // Publication refusée : les cas de test reprennent leurs prix d'avant.
            for c in &cas {
                conn.execute("UPDATE modeles_cas_test SET prix_attendu = ?2 WHERE id = ?1", params![c["id"].as_i64(), c["ancien"].as_i64()])?;
            }
            Err(e)
        }
    }
}

/// Applique les opérations programmées dont la date est atteinte (à l'ouverture d'une base) ;
/// renvoie celles appliquées, et les erreurs. Un échec reste visible dans l'historique
/// (`bilan.echec` : date et motif), l'opération restant programmée (C8).
pub fn appliquer_programmees(conn: &mut Connection, dossier_sauvegardes: Option<&Path>) -> Vec<Result<OperationPrix, String>> {
    let aujourdhui = aujourd_hui();
    let ids: Vec<i64> = match conn.prepare("SELECT id FROM operations_prix WHERE etat = 'programmee' AND date_effet <= ?1 ORDER BY date_effet, id") {
        Ok(mut s) => s.query_map([&aujourdhui], |r| r.get(0)).and_then(|l| l.collect()).unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    ids.into_iter()
        .map(|id| {
            appliquer(conn, id, dossier_sauvegardes).map_err(|e| {
                let message = match e {
                    AppError::Validation { message, .. } | AppError::Doublon { message, .. } => message,
                    autre => autre.to_string(),
                };
                let echec = json!({ "date": aujourdhui, "motif": message });
                let _ = conn.execute(
                    "UPDATE operations_prix SET bilan = json_set(coalesce(bilan, '{}'), '$.echec', json(?2)) WHERE id = ?1 AND etat = 'programmee'",
                    params![id, echec.to_string()],
                );
                message
            })
        })
        .collect()
}

/// Bilan d'une annulation : les prix rétablis, et ceux gardés (changés depuis).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanAnnulation {
    /// L'opération programmée a été supprimée (rien n'avait été écrit).
    pub supprimee: bool,
    pub retablis: usize,
    pub gardes: Vec<LigneOperation>,
    /// Modèles publiés par l'opération, revenus à leurs prix d'avant : « « Fenêtre bois »,
    /// version 4 » ; et ceux qui n'ont pas pu l'être, avec la raison.
    pub republies: Vec<String>,
    pub refus: Vec<String>,
}

/// Annule une opération : programmée, elle est supprimée ; appliquée, chaque prix revient à
/// l'ancien s'il vaut encore le nouveau (les autres sont gardés et listés).
pub fn annuler(conn: &mut Connection, id: i64) -> Resultat<BilanAnnulation> {
    let o = lire(conn, id)?;
    let tx = conn.transaction()?;
    match o.etat.as_str() {
        "programmee" => {
            tx.execute("DELETE FROM operations_prix WHERE id = ?1", [id])?;
            audit::tracer(&tx, ENTITE, id, ActionAudit::Suppression, Some(&json!({ "libelle": o.libelle })))?;
            tx.commit()?;
            return Ok(BilanAnnulation { supprimee: true, retablis: 0, gardes: Vec::new(), republies: Vec::new(), refus: Vec::new() });
        }
        "appliquee" => {}
        _ => return erreur("etat", tr!("Cette opération est déjà annulée.")),
    }
    let mut retablis = 0;
    let mut gardes = Vec::new();
    let lignes: Vec<(i64, LigneOperation, Option<String>)> = tx
        .prepare("SELECT id, genre, objet_id, article_id, libelle, ancien, nouveau, cle FROM operations_prix_lignes WHERE operation_id = ?1 AND etat = 'appliquee' ORDER BY id")?
        .query_map([id], |r| {
            Ok((
                r.get(0)?,
                LigneOperation { genre: r.get(1)?, objet_id: r.get(2)?, article_id: r.get(3)?, libelle: r.get(4)?, ancien: r.get(5)?, nouveau: r.get(6)?, etat: None, motif: None },
                r.get(7)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    for (lid, mut l, cle) in lignes {
        let Some((table, colonne)) = emplacement(&l.genre) else { continue };
        // Ligne recréée depuis (article réenregistré) : retrouvée par sa clé naturelle (C5).
        let existe: bool = tx.query_row(&format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE id = ?1)"), [l.objet_id], |r| r.get(0))?;
        if !existe {
            if let Some(autre) = cle.as_deref().map(|c| retrouver(&tx, &l.genre, c)).transpose()?.flatten() {
                l.objet_id = autre;
            }
        }
        let n = tx.execute(&format!("UPDATE {table} SET {colonne} = ?1 WHERE id = ?2 AND {colonne} = ?3"), params![l.ancien, l.objet_id, l.nouveau])?;
        if n == 1 {
            retablis += 1;
            tx.execute("UPDATE operations_prix_lignes SET etat = 'annulee' WHERE id = ?1", [lid])?;
        } else {
            let actuel: Option<i64> = tx.query_row(&format!("SELECT {colonne} FROM {table} WHERE id = ?1"), [l.objet_id], |r| r.get(0)).optional()?.flatten();
            let motif = match actuel {
                Some(v) if l.genre == "coefficient" => tr!("changé depuis (coefficient {coefficient}) : gardé", coefficient = unites::quantite(v).normalize()),
                Some(v) => tr!("changé depuis ({montant}) : gardé", montant = crate::commun::format::euros(crate::i18n::langue_interface(), v / 100)),
                None => tr!("supprimé depuis"),
            };
            tx.execute("UPDATE operations_prix_lignes SET etat = 'gardee', motif = ?2 WHERE id = ?1", params![lid, motif])?;
            gardes.push(LigneOperation { etat: Some("gardee".into()), motif: Some(motif), ..l });
        }
    }
    tx.execute("UPDATE operations_prix SET etat = 'annulee', annulee_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1", [id])?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Modification, Some(&json!({ "annulee": retablis, "gardes": gardes.len() })))?;
    tx.commit()?;

    // Modèles publiés par l'opération (C6) : les cas de test reprennent leurs prix d'avant, et
    // la version d'avant est republiée ; sans version d'avant, le brouillon rétabli est publié.
    let mut republies = Vec::new();
    let mut refus = Vec::new();
    let publications = o.bilan.as_ref().and_then(|b| b.get("publications")).and_then(Json::as_array).cloned().unwrap_or_default();
    for p in publications {
        let Some(modele) = p.get("modele").and_then(Json::as_i64) else { continue };
        let nom = nom_modele(conn, modele).unwrap_or_default();
        for c in p.get("cas").and_then(Json::as_array).into_iter().flatten() {
            conn.execute(
                "UPDATE modeles_cas_test SET prix_attendu = ?2 WHERE id = ?1 AND prix_attendu = ?3",
                params![c["id"].as_i64(), c["ancien"].as_i64(), c["nouveau"].as_i64()],
            )?;
        }
        let note = tr!("Annulation de l'opération sur les prix « {operation} »", operation = o.libelle);
        // La version publiée par l'opération : encore programmée (« Appliquer maintenant » d'une
        // opération datée), elle est simplement annulée ; en vigueur, la version d'avant est
        // republiée, sauf si une autre a été publiée depuis (audit : ses changements auraient
        // disparu des devis).
        let sienne = p.get("version").and_then(Json::as_i64);
        let etat_sienne: Option<(String, bool)> = match sienne {
            Some(v) => conn
                .query_row(
                    "SELECT date_effet, EXISTS (SELECT 1 FROM modeles_versions w WHERE w.modele_id = x.modele_id AND w.numero > x.numero)
                       FROM modeles_versions x WHERE x.id = ?1",
                    [v],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?,
            None => None,
        };
        let resultat = match (sienne, etat_sienne) {
            (Some(v), Some((date, _))) if date > aujourd_hui() => match crate::configurateur::publication::annuler_programmee(conn, v) {
                Ok(()) => {
                    republies.push(tr!("« {nom} » : sa version programmée par l'opération est annulée", nom = nom));
                    continue;
                }
                Err(e) => Err(e),
            },
            (Some(_), Some((_, true))) => {
                refus.push(tr!(
                    "« {nom} » : une version a été publiée depuis l'opération ; publiez le brouillon (il a repris les anciens prix) pour que les devis les retrouvent.",
                    nom = nom
                ));
                continue;
            }
            (Some(_), None) => {
                refus.push(tr!("« {nom} » : la version publiée par l'opération n'existe plus ; publiez le brouillon si besoin.", nom = nom));
                continue;
            }
            _ => match p.get("avant").and_then(Json::as_i64) {
                Some(version) => crate::configurateur::publication::republier(conn, version, None, Some(&note)),
                None => crate::configurateur::publication::publier(conn, modele, None, Some(&note)),
            },
        };
        match resultat {
            Ok(v) => republies.push(tr!("« {nom} » republié (version {version})", nom = nom, version = v.numero)),
            Err(e) => refus.push(format!("« {nom} » : {e}")),
        }
    }
    Ok(BilanAnnulation { supprimee: false, retablis, gardes, republies, refus })
}
