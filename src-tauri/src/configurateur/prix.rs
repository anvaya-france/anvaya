//! Chiffrage d'un produit configuré (étape C6) : prix catalogue HT unitaire, coût,
//! éco-contribution, délai, liste des articles (nomenclature) et plus-values par réponse.
//!
//! Prix = prix de base de l'article dans le contexte des réponses (grille largeur × hauteur…)
//! + barème de chaque réponse choisie qui n'est pas de série − barème de chaque réponse de
//! série remplacée + sous-produits. Les articles ajoutés par les règles (pose…) n'y sont pas :
//! sur une ligne de devis, ce sont des sous-lignes (étape C7a). Règles : docs/configurateur.md.

use std::collections::{HashMap, HashSet};

use rust_decimal::Decimal;
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use super::etat::{renseignee, Noeud};
use super::modele::{ActionConfiguration, RegleConfiguration, Reponse, TypeQuestion};
use crate::catalogue::calcul::{self, montant_ligne, prix_net, LigneComposition, Marge};
use crate::catalogue::evaluation::{Catalogue, EcoDetail};
use crate::catalogue::tarification::{self, Bareme, ContexteTarif};
use crate::catalogue::Nature;
use crate::error::Resultat;
use crate::tr;
use crate::expression::evaluation::{verite, Contexte, Valeur};
use crate::expression::{unites, Etendue, Expression};

/// Ligne du détail du prix (plus-value, moins-value, sous-produit, article ajouté).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneOption {
    pub libelle: String,
    /// 1/10 000 € HT, par unité du produit.
    pub montant: i64,
}

/// Article de la nomenclature d'une unité du produit configuré.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneNomenclature {
    pub article_id: i64,
    pub code: String,
    pub designation: String,
    pub unite: String,
    /// Millièmes, pour une unité du produit.
    pub quantite: i64,
    /// D'où vient la ligne : « Article », « Vitrage », « Règle « Pose » », « Vantail 2 · … ».
    pub origine: String,
    /// Article ajouté par une règle : il a sa propre sous-ligne sur le devis (la commande aux
    /// fournisseurs d'un ouvrage configuré ne le reprend pas deux fois).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ajout: bool,
}

/// Article ajouté par une règle « ajouter un article » (pose…) : hors du prix du produit, il
/// devient une sous-ligne de la ligne de devis, au prix du client (étape C7a).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ajout {
    pub article_id: i64,
    pub code: String,
    pub designation: String,
    pub unite: String,
    /// Millièmes, pour une unité du produit (somme des règles et des sous-produits).
    pub quantite: i64,
    /// Prix catalogue HT unitaire de l'article (1/10 000 €), pour l'affichage de l'essai.
    pub prix_unitaire: i64,
    /// Règle(s) qui l'ajoutent.
    pub regles: Vec<String>,
    /// La quantité par unité du produit telle que calculée (unités, sans arrondi) : la ligne
    /// l'arrondit une fois multipliée par sa quantité (audit : ⅓ h × 300 donnait 99,9 h).
    #[serde(skip)]
    pub quantite_exacte: Decimal,
}

#[derive(Debug, Clone, Default)]
pub struct Chiffrage {
    /// Prix de base de l'article ; vide : « sur demande » (pas de prix, pas de ligne de grille).
    pub base: Option<i64>,
    pub sur_demande: bool,
    pub options: Vec<LigneOption>,
    pub prix: i64,
    pub cout: i64,
    /// Somme de `eco` (jamais négative).
    pub eco_contribution: i64,
    /// Éco-contribution par filière, pour une unité du produit (sous-lignes du devis).
    pub eco: Vec<EcoDetail>,
    pub ajouts: Vec<Ajout>,
    pub delai_jours: i64,
    pub nomenclature: Vec<LigneNomenclature>,
    /// Composants retirés par une règle (codes).
    pub retires: Vec<String>,
    /// Plus-value de chaque réponse, par chemin de question puis code (pour les vignettes).
    pub surcouts: HashMap<String, HashMap<String, i64>>,
    pub avertissements: Vec<String>,
}

impl Chiffrage {
    pub fn marge(&self) -> Marge {
        calcul::marge(self.cout, self.prix)
    }

    /// Ajoute (ou retire, `signe` −1) l'éco-contribution d'un article pour `quantite` millièmes,
    /// filière par filière.
    fn eco_de(&mut self, catalogue: &Catalogue, article: i64, quantite: i64, signe: i64, reponses: &HashMap<String, Valeur>) -> Resultat<()> {
        let (lignes, echecs) = catalogue.eco_detail_au(article, Some(reponses))?;
        for e in lignes {
            self.ajouter_eco(EcoDetail { montant: signe * montant_ligne(e.montant, quantite, 0), ..e });
        }
        for f in echecs {
            let code = catalogue.contexte(article, 1000).article_code.unwrap_or_default();
            let a = tr!("Éco-contribution « {filiere} » de « {code} » : la formule ne donne pas de montant (comptée 0 €).", filiere = f, code = code);
            if !self.avertissements.contains(&a) {
                self.avertissements.push(a);
            }
        }
        Ok(())
    }

    fn ajouter_eco(&mut self, e: EcoDetail) {
        match self.eco.iter_mut().find(|x| x.filiere == e.filiere && x.code == e.code) {
            Some(x) => x.montant = x.montant.saturating_add(e.montant),
            None => self.eco.push(e),
        }
    }

    fn ajouter(&mut self, a: Ajout) {
        match self.ajouts.iter_mut().find(|x| x.article_id == a.article_id) {
            Some(x) => {
                x.quantite = x.quantite.saturating_add(a.quantite);
                x.quantite_exacte = x.quantite_exacte.checked_add(a.quantite_exacte).unwrap_or(x.quantite_exacte);
                x.regles.extend(a.regles.into_iter().filter(|r| !x.regles.contains(r)).collect::<Vec<_>>());
            }
            None => self.ajouts.push(a),
        }
    }
}

/// Ce que le chiffrage lit dans la base : barèmes des réponses, articles par code, unités, délais.
pub struct Sources<'c> {
    pub conn: &'c Connection,
    pub baremes: HashMap<i64, Bareme>,
}

impl Sources<'_> {
    /// L'article, s'il est actif, et s'il se configure.
    fn article_par_code(&self, code: &str) -> Resultat<Option<(i64, bool, bool)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, statut = 'actif', modele_configuration_id IS NOT NULL FROM articles
                  WHERE code = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
                [code],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?)
    }

    fn unite(&self, article_id: i64) -> Resultat<String> {
        Ok(self
            .conn
            .query_row("SELECT u.code FROM articles a JOIN unites u ON u.id = a.unite_id WHERE a.id = ?1", [article_id], |r| r.get(0))
            .optional()?
            .unwrap_or_default())
    }

    fn delai(&self, article_id: i64) -> Resultat<i64> {
        Ok(self.conn.query_row("SELECT coalesce(delai_jours, 0) FROM articles WHERE id = ?1", [article_id], |r| r.get(0)).optional()?.unwrap_or(0))
    }

    /// Valeur du barème d'une réponse dans le contexte (une grille peut lire les dimensions).
    fn valeur(&self, r: &Reponse, ctx: &ContexteTarif) -> Option<i64> {
        let b = self.baremes.get(&r.bareme_id?)?;
        tarification::appliquer(b, None, ctx).map(|p| prix_net(p.prix, p.remise))
    }

    /// Pourquoi le barème d'une réponse ne donne pas de prix : sa formule échoue ou donne un
    /// prix négatif (audit de l'assistant : jamais compté 0 € en silence).
    fn erreur(&self, r: &Reponse, ctx: &ContexteTarif) -> Option<String> {
        tarification::erreur_formule(self.baremes.get(&r.bareme_id?)?, ctx)
    }
}

/// Barèmes de toutes les réponses d'un modèle et de ses sous-produits.
pub fn ids_baremes(modele: &super::modele::ModeleCharge, ids: &mut Vec<i64>) {
    for q in &modele.questions {
        ids.extend(q.reponses.iter().filter_map(|r| r.bareme_id));
    }
    for sp in &modele.sous_produits {
        ids_baremes(&sp.modele, ids);
    }
}

fn infos(catalogue: &crate::catalogue::evaluation::Catalogue, id: i64) -> (String, String, Nature) {
    catalogue.infos(id).unwrap_or((String::new(), String::new(), Nature::Fourniture))
}

/// Prix de vente unitaire d'un article dans le contexte de la configuration (réponse chiffrée
/// au prix de son article, étape G1) : son prix ou son meilleur barème, le plus bas.
/// Le contexte de l'article d'une réponse (`article.famille`…), avec les réponses de la
/// configuration : son prix et son coût s'y lisent tous deux (sixième audit).
fn contexte_de(catalogue: &crate::catalogue::evaluation::Catalogue, article: i64, ctx: &ContexteTarif) -> ContexteTarif {
    let a = catalogue.contexte(article, ctx.quantite);
    ContexteTarif {
        article_code: a.article_code,
        article_designation: a.article_designation,
        article_famille: a.article_famille,
        article_familles: a.article_familles,
        article_nature: a.article_nature,
        article_proprietes: a.article_proprietes,
        ..ctx.clone()
    }
}

fn prix_de_l_article(catalogue: &crate::catalogue::evaluation::Catalogue, article: i64, ctx: &ContexteTarif) -> Option<i64> {
    let c = contexte_de(catalogue, article, ctx);
    // Article simple : son coût se lit dans la configuration (barème d'achat sur les dimensions),
    // comme le coût de la réponse ; un prix par coefficient part de ce coût (audit : il partait
    // du prix d'achat fixe et vendait sous le coût).
    // Dans le contexte de l'article de la réponse (`article.famille`…), avec les réponses
    // (relecture : celui du produit faussait un barème qui lit l'article).
    let e = match catalogue.composants(article).is_empty().then(|| catalogue.entree_configuree(article, Vec::new(), &c)).flatten() {
        Some(entree) => calcul::evaluer(&entree),
        None => catalogue.evaluer(article).ok()?,
    };
    // Comme pour l'article de base : un prix calculé sur un coût absent (coefficient sans prix
    // d'achat) ne vaut pas 0 € (audit : la réponse devenait « incluse »).
    let prix = (!e.sur_demande).then_some(e.prix_vente).filter(|p| *p > 0 || mode_fixe(catalogue, article));
    let bareme = tarification::meilleur_prix(catalogue.baremes(article), prix, &c).map(|b| prix_net(b.prix, b.remise));
    match (prix, bareme) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// Montants d'une réponse pour une unité du produit : prix, coût (pour sa quantité) et sa
/// quantité en millièmes.
#[derive(Debug, Clone, Copy, Default)]
struct MontantReponse {
    prix: i64,
    cout: i64,
    quantite: i64,
}

/// L'article a un prix de vente fixe (et non calculé par coefficient sur son coût).
fn mode_fixe(catalogue: &crate::catalogue::evaluation::Catalogue, article: i64) -> bool {
    catalogue.mode_prix(article) == Some(crate::catalogue::ModePrix::Fixe)
}

/// Somme de montants sans débordement (au pire, la plus grande valeur).
fn somme(montants: impl Iterator<Item = i64>) -> i64 {
    montants.fold(0i64, i64::saturating_add)
}

/// Quantité d'une réponse (formule) en millièmes ; vide : 1.
pub fn quantite_reponse(n: &Noeud, r: &Reponse) -> Result<i64, String> {
    let Some(f) = r.quantite.as_deref() else { return Ok(1000) };
    match n.evaluer_formule(f)? {
        Valeur::Nombre(q) if q >= rust_decimal::Decimal::ZERO => unites::vers_quantite(q).ok_or_else(|| tr!("la quantité est trop grande")),
        Valeur::Null => Ok(0),
        Valeur::Nombre(_) => Err(tr!("la quantité est négative")),
        autre => Err(tr!("la quantité doit être un nombre ; ici {type_obtenu}", type_obtenu = autre.nom_type())),
    }
}

fn montant_reponse(n: &Noeud, sources: &Sources, ctx: &ContexteTarif, q: &str, r: &Reponse, avertissements: &mut Vec<String>) -> MontantReponse {
    let catalogue = n.catalogue;
    let quantite = quantite_reponse(n, r).unwrap_or_else(|e| {
        avertissements.push(tr!("« {question} », réponse « {reponse} » : {erreur} (compté 1).", question = q, reponse = r.libelle, erreur = e));
        1000
    });
    let prix = if r.prix_article {
        let article = r.article_id.unwrap_or_default();
        prix_de_l_article(catalogue, article, ctx).unwrap_or_else(|| {
            avertissements.push(tr!("« {question} », réponse « {reponse} » : l'article est sur demande, compté 0 €.", question = q, reponse = r.libelle));
            0
        })
    } else {
        sources.valeur(r, ctx).unwrap_or_else(|| {
            if let Some(e) = sources.erreur(r, ctx) {
                avertissements.push(tr!("« {question} », réponse « {reponse} » : prix : {erreur} (compté 0 €).", question = q, reponse = r.libelle, erreur = e));
            }
            0
        })
    };
    let cout = r
        .article_id
        .and_then(|a| catalogue.cout_au_contexte(a, &contexte_de(catalogue, a, ctx)).or_else(|| catalogue.evaluer(a).ok().map(|e| e.cout)))
        .unwrap_or(0);
    MontantReponse { prix: montant_ligne(prix, quantite, 0), cout: montant_ligne(cout, quantite, 0), quantite }
}

/// Une réponse qui a un prix (barème, prix de son article).
fn a_un_prix(r: &Reponse) -> bool {
    r.bareme_id.is_some() || r.prix_article
}

/// « 16 Go DDR5 × 2 » : libellé d'une réponse choisie avec sa quantité.
fn libelle_quantite(r: &Reponse, quantite: i64) -> String {
    if quantite == 1000 {
        r.libelle.clone()
    } else {
        format!("{} × {}", r.libelle, crate::commun::format::nombre(crate::i18n::langue_interface(), unites::quantite(quantite)))
    }
}

fn codes_choisis(n: &Noeud, code: &str) -> Vec<String> {
    match n.valeurs.get(code) {
        Some(Valeur::Texte(c)) => vec![c.clone()],
        Some(Valeur::Liste(l)) => l.clone(),
        _ => Vec::new(),
    }
}

/// Contexte des règles « ajuster le prix » (étape U3) : le nœud, plus `montant.base`,
/// `montant.total` (avant la règle) et `montant.<question>` (plus-value de ses réponses), en euros.
struct ContexteMontants<'a, 'm> {
    noeud: &'a Noeud<'m>,
    base: i64,
    total: i64,
    questions: &'a HashMap<String, i64>,
}

impl Contexte for ContexteMontants<'_, '_> {
    fn valeur(&self, cle: &str) -> Valeur {
        match cle.strip_prefix("montant.") {
            Some("base") => Valeur::Nombre(unites::prix(self.base)),
            Some("total") => Valeur::Nombre(unites::prix(self.total)),
            Some(q) => Valeur::Nombre(unites::prix(self.questions.get(q).copied().unwrap_or(0))),
            None => self.noeud.valeur(cle),
        }
    }
    fn libelle(&self, question: &str) -> Option<String> {
        self.noeud.libelle(question)
    }
    fn sous_produits(&self, code: &str) -> Option<Vec<&dyn Contexte>> {
        self.noeud.sous_produits(code)
    }
    fn parent(&self) -> Option<&dyn Contexte> {
        self.noeud.parent()
    }
    fn standards(&self, question: &str) -> Vec<rust_decimal::Decimal> {
        self.noeud.standards(question)
    }
}

/// Montant d'une règle « ajuster le prix » dans ce contexte : `None` si elle ne s'applique pas ;
/// une formule qui ne se calcule pas est signalée et ne compte pas.
fn ajustement(r: &RegleConfiguration, ctx: &ContexteMontants, avertissements: &mut Vec<String>) -> Option<(String, i64)> {
    let lire = |t: &str| Expression::analyser(t).and_then(|e| e.evaluer(ctx)).map_err(|e| e.message);
    if let Some(t) = renseignee(&r.condition) {
        match lire(t).and_then(|v| verite(&v, Etendue::default()).map_err(|e| e.message)) {
            Ok(true) => {}
            Ok(false) => return None,
            Err(e) => {
                avertissements.push(tr!("Règle « {regle} », condition : {erreur}", regle = r.nom, erreur = e));
                return None;
            }
        }
    }
    let montant = match lire(renseignee(&r.expression)?) {
        Ok(Valeur::Nombre(x)) => match unites::vers_prix(x) {
            Some(m) => Some(m),
            None => {
                avertissements.push(tr!("Règle « {regle} » : le montant est trop grand, il n'est pas compté.", regle = r.nom));
                return None;
            }
        },
        Ok(Valeur::Null) => return None,
        Ok(autre) => {
            avertissements.push(tr!("Règle « {regle} » : le montant doit être un nombre ; ici {type_obtenu}.", regle = r.nom, type_obtenu = autre.nom_type()));
            return None;
        }
        Err(e) => {
            avertissements.push(tr!("Règle « {regle} » : {erreur}", regle = r.nom, erreur = e));
            return None;
        }
    }?;
    if montant == 0 {
        return None;
    }
    let libelle = match renseignee(&r.message) {
        Some(m) => super::texte::rendre(m, ctx, crate::i18n::langue_interface()).unwrap_or_else(|_| r.nom.clone()),
        None => r.nom.clone(),
    };
    Some((libelle, montant))
}

/// Chiffre un nœud et ses sous-produits.
pub fn chiffrer(n: &Noeud, sources: &Sources) -> Resultat<Chiffrage> {
    let mut c = Chiffrage::default();
    let ctx = n.contexte_tarif();
    let catalogue = n.catalogue;
    let mut ignorees = Vec::new();

    // Règles « retirer un article » : composants facultatifs et articles des réponses.
    let mut retires: HashSet<String> = HashSet::new();
    for r in n.modele.regles.iter().filter(|r| r.action == ActionConfiguration::RetirerArticle) {
        if n.condition_regle(r, &mut ignorees) {
            if let Some(code) = r.cible.as_deref() {
                retires.insert(code.to_lowercase());
            }
        }
    }

    // 1. Prix de base de l'article, dans le contexte des réponses.
    if let Some(article) = n.article_prix {
        let (code, designation, nature) = infos(catalogue, article);
        let mut lignes = Vec::new();
        let mut nomenclature = Vec::new();
        // Éco-contribution des composants gardés, à leur quantité configurée (audit : elle
        // suivait la composition du catalogue).
        let mut eco_composants = 0i64;
        if nature == Nature::Ouvrage {
            let composants: Vec<(i64, i64, Option<String>, Option<String>, i64, bool, String, String)> = sources
                .conn
                .prepare(
                    "SELECT c.article_id, c.quantite, c.expression_quantite, c.inclure_si, c.perte, c.facultatif, a.code, a.designation
                       FROM articles_composants c JOIN articles a ON a.id = c.article_id
                      WHERE c.ouvrage_id = ?1 ORDER BY c.ordre, c.id",
                )?
                .query_map([article], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for (composant, quantite, formule, inclure_si, perte, facultatif, code_c, designation_c) in composants {
                if let Some(t) = inclure_si.as_deref().filter(|t| !t.trim().is_empty()) {
                    if !n.tester(t).unwrap_or_else(|e| {
                        c.avertissements.push(tr!("Composant « {code} », condition : {erreur}", code = code_c, erreur = e));
                        false
                    }) {
                        continue;
                    }
                }
                if retires.contains(&code_c.to_lowercase()) {
                    if facultatif {
                        c.retires.push(code_c);
                        continue;
                    }
                    c.avertissements.push(tr!("« {code} » n'est pas un composant facultatif : il ne peut pas être retiré.", code = code_c));
                }
                let quantite = match formule.as_deref().filter(|t| !t.trim().is_empty()) {
                    None => quantite,
                    Some(f) => match n.evaluer_formule(f) {
                        Ok(Valeur::Nombre(q)) => match unites::vers_quantite(q) {
                            Some(q) => q,
                            None => {
                                c.avertissements.push(tr!("Quantité de « {code} » : trop grande, la quantité du catalogue est gardée.", code = code_c));
                                quantite
                            }
                        },
                        Ok(_) | Err(_) => {
                            c.avertissements.push(tr!("Quantité de « {code} » : la formule ne donne pas un nombre.", code = code_c));
                            quantite
                        }
                    },
                };
                if quantite <= 0 {
                    continue;
                }
                let e = catalogue.evaluer(composant)?;
                // Éco du composant lue dans la configuration, comme celle des réponses (audit :
                // une formule sur les dimensions valait 0 € sans prévenir).
                let (details, echecs) = catalogue.eco_detail_au(composant, Some(&ctx.reponses))?;
                let eco_unitaire = somme(details.iter().map(|d| d.montant));
                for f in echecs {
                    let a = tr!("Éco-contribution « {filiere} » de « {code} » : la formule ne donne pas de montant (comptée 0 €).", filiere = f, code = code_c);
                    if !c.avertissements.contains(&a) {
                        c.avertissements.push(a);
                    }
                }
                eco_composants = eco_composants.saturating_add(montant_ligne(eco_unitaire, quantite, perte));
                lignes.push(LigneComposition { cout: e.cout, prix: e.prix_vente, quantite, perte, sur_demande: e.sur_demande });
                nomenclature.push(LigneNomenclature {
                    article_id: composant,
                    code: code_c,
                    designation: designation_c,
                    unite: sources.unite(composant)?,
                    quantite: montant_ligne(1000, quantite, perte),
                    origine: "Composition".into(), // i18n-ignorer : donnée (figée dans la configuration de la ligne, pas affichée)
                    ajout: false,
                });
            }
        } else {
            nomenclature.push(LigneNomenclature {
                article_id: article,
                code: code.clone(),
                designation: designation.clone(),
                unite: sources.unite(article)?,
                quantite: 1000,
                origine: "Article".into(), // i18n-ignorer : donnée (figée dans la configuration de la ligne, pas affichée)
                ajout: false,
            });
        }
        let (prix_article, cout) = match catalogue.entree_configuree(article, lignes, &ctx) {
            Some(entree) => {
                let e = calcul::evaluer(&entree);
                ((!e.sur_demande).then_some(e.prix_vente), e.cout)
            }
            // Article d'un catalogue fournisseur : son prix, sans composition ni barème propre.
            None => {
                let e = catalogue.evaluer(article)?;
                ((!e.sur_demande).then_some(e.prix_vente), e.cout)
            }
        };
        // Le meilleur barème de vente à prix fixe (grille sur les dimensions…) ou le prix de
        // l'article : le plus bas l'emporte. Les remises en % (promotions) s'appliquent au prix
        // configuré, une fois, dans le prix proposé au client (`detailler_configure`).
        let bareme = tarification::meilleur_prix(catalogue.baremes(article), None, &ctx).map(|b| prix_net(b.prix, b.remise));
        // Un prix propre calculé par coefficient sur un coût nul ne vaut rien : sans lui, le
        // tableau seul compte, ou c'est « sur demande » (audit de l'assistant : il donnait 0 €).
        let prix_article = prix_article.filter(|p| *p > 0 || mode_fixe(catalogue, article));
        c.base = match (prix_article, bareme) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        c.sur_demande = c.base.is_none();
        c.cout = cout;
        if nature == Nature::Ouvrage && catalogue.mode_prix(article) == Some(crate::catalogue::ModePrix::Composants) {
            if eco_composants > 0 {
                c.ajouter_eco(EcoDetail { filiere: "composants".into(), code: None, libelle: None, montant: eco_composants });
            }
        } else {
            c.eco_de(catalogue, article, 1000, 1, &ctx.reponses)?;
        }
        c.delai_jours = sources.delai(article)?;
        c.nomenclature = nomenclature;
    }

    // 2. Réponses : plus-values, moins-values des réponses de série remplacées, délais.
    let mut montants_questions: HashMap<String, i64> = HashMap::new();
    for q in n.modele.questions.iter().filter(|q| q.type_question.est_choix() && n.visibles.contains(&q.code)) {
        let chemin = n.chemin_de(&q.code);
        let choisis = codes_choisis(n, &q.code);
        let choisies: Vec<&Reponse> = q.reponses.iter().filter(|r| choisis.iter().any(|x| x.eq_ignore_ascii_case(&r.code))).collect();
        let series: Vec<&Reponse> = q.reponses.iter().filter(|r| r.de_serie).collect();
        // Montants de chaque réponse (prix × quantité) : choisies, de série et vignettes.
        // Les avertissements (quantité, article sur demande) : ceux des réponses choisies.
        let mut montants: HashMap<String, MontantReponse> = HashMap::new();
        // Réponse choisie dont l'article est retiré par une règle : il n'est ni commandé ni
        // fourni, son coût et son éco-contribution ne comptent pas (audit). Le prix, lui, suit
        // les réponses comme les vignettes l'annoncent (sixième audit : le mettre à 0 rendait
        // prix et vignettes incohérents) ; une règle « ajuster le prix » le change si besoin.
        let retiree = |r: &Reponse| {
            choisies.iter().any(|x| x.code == r.code) && r.article_id.is_some_and(|a| retires.contains(&infos(catalogue, a).0.to_lowercase()))
        };
        // Une réponse de série choisie et retirée : son coût était dans celui du produit.
        let mut cout_series_retirees = 0i64;
        for r in &q.reponses {
            let mut avertis = Vec::new();
            let mut m = montant_reponse(n, sources, &ctx, &q.libelle, r, &mut avertis);
            if retiree(r) {
                // Un composant de l'ouvrage, retiré, a déjà quitté son coût (relecture).
                let composant = n.article_prix.is_some_and(|o| catalogue.composants(o).iter().any(|c| Some(c.article_id) == r.article_id));
                if r.de_serie && !composant {
                    cout_series_retirees = cout_series_retirees.saturating_add(m.cout);
                }
                m.cout = 0;
            }
            montants.insert(r.code.clone(), m);
            if choisies.iter().any(|x| x.code == r.code) {
                c.avertissements.extend(avertis);
            }
        }
        let montant_de = |r: &Reponse| montants.get(&r.code).copied().unwrap_or_default();
        let valeur = |r: &Reponse| montant_de(r).prix;
        let cout_article = |r: &Reponse| montant_de(r).cout;
        // Choix unique : la réponse de série de référence est la réponse choisie si elle est de
        // série, sinon la première de série (plusieurs réponses peuvent être de série).
        let (ajoutees, remplacees): (Vec<&Reponse>, Vec<&Reponse>) = if q.type_question == TypeQuestion::ChoixUnique {
            match choisies.first() {
                Some(r) if !r.de_serie => (vec![*r], series.first().copied().into_iter().collect()),
                _ => (Vec::new(), Vec::new()),
            }
        } else {
            (
                choisies.iter().filter(|r| !r.de_serie).copied().collect(),
                series.iter().filter(|s| !choisies.iter().any(|r| r.code == s.code)).copied().collect(),
            )
        };
        // Vignettes : plus-value de chaque réponse face à la série.
        // Même référence que le prix : choisir une réponse hors série remplace la première de
        // série, quelle que soit la réponse de série choisie (audit de l'assistant).
        let reference: i64 = if q.type_question == TypeQuestion::ChoixUnique { series.first().copied().map_or(0, valeur) } else { 0 };
        let mut surcouts = HashMap::new();
        for r in &q.reponses {
            if a_un_prix(r) || series.iter().any(|s| a_un_prix(s)) {
                surcouts.insert(r.code.clone(), if r.de_serie { 0 } else { valeur(r) - reference });
            }
        }
        if !surcouts.is_empty() {
            c.surcouts.insert(chemin.clone(), surcouts);
        }
        let montant: i64 = somme(ajoutees.iter().map(|r| valeur(r))).saturating_sub(somme(remplacees.iter().map(|r| valeur(r))));
        montants_questions.insert(q.code.clone(), montant);
        c.cout = c
            .cout
            .saturating_add(somme(ajoutees.iter().map(|r| cout_article(r))))
            .saturating_sub(somme(remplacees.iter().map(|r| cout_article(r))))
            .saturating_sub(cout_series_retirees);
        // Éco-contribution des réponses chiffrées au prix de leur article, filière par filière.
        for (liste, signe) in [(&ajoutees, 1), (&remplacees, -1)] {
            for r in liste.iter().filter(|r| r.prix_article && !retiree(r)) {
                if let Some(a) = r.article_id {
                    c.eco_de(catalogue, a, montant_de(r).quantite, signe, &ctx.reponses)?;
                }
            }
        }
        if !ajoutees.is_empty() || !remplacees.is_empty() {
            let question = q.libelle_devis.as_deref().unwrap_or(&q.libelle);
            let reponses = choisies.iter().map(|r| libelle_quantite(r, montant_de(r).quantite)).collect::<Vec<_>>().join(", ");
            let libelle = if remplacees.is_empty() {
                tr!("{question} : {reponses}", question = question, reponses = reponses)
            } else {
                tr!(
                    "{question} : {reponses} (au lieu de {remplacees})",
                    question = question,
                    reponses = reponses,
                    remplacees = remplacees.iter().map(|r| r.libelle.as_str()).collect::<Vec<_>>().join(", ")
                )
            };
            // Une réponse sans prix (ni barème ni série remplacée) ne charge pas le détail.
            if montant != 0 || ajoutees.iter().chain(remplacees.iter()).any(|r| a_un_prix(r)) {
                c.options.push(LigneOption { libelle, montant });
            }
        }
        for r in &choisies {
            c.delai_jours = c.delai_jours.saturating_add(r.delai);
            let quantite = montant_de(r).quantite;
            if let (Some(a), true) = (r.article_id, quantite > 0) {
                let (code, designation, _) = infos(catalogue, a);
                if retires.contains(&code.to_lowercase()) {
                    c.retires.push(code);
                    continue;
                }
                c.nomenclature.push(LigneNomenclature {
                    article_id: a,
                    code,
                    designation,
                    unite: sources.unite(a)?,
                    quantite,
                    origine: q.libelle.clone(),
                    ajout: false,
                });
            }
        }
    }

    // 3. Articles ajoutés par les règles (pose…) : hors du prix, sous-lignes sur le devis.
    for r in n.modele.regles.iter().filter(|r| r.action == ActionConfiguration::AjouterArticle) {
        if !n.condition_regle(r, &mut ignorees) {
            continue;
        }
        let Some(code) = r.cible.as_deref() else { continue };
        let Some((article, actif, configurable)) = sources.article_par_code(code)? else {
            c.avertissements.push(tr!("Règle « {regle} » : l'article « {code} » n'existe pas.", regle = r.nom, code = code));
            continue;
        };
        // Archivé, ou à configurer lui-même : il ne deviendrait pas une sous-ligne valable
        // (audit : le devis refusait ensuite de s'enregistrer).
        if !actif {
            c.avertissements.push(tr!("Règle « {regle} » : l'article « {code} » n'est plus actif, il n'est pas ajouté.", regle = r.nom, code = code));
            continue;
        }
        if configurable {
            c.avertissements.push(tr!("Règle « {regle} » : l'article « {code} » se configure, il ne s'ajoute pas par une règle.", regle = r.nom, code = code));
            continue;
        }
        let (quantite, exacte) = match r.expression.as_deref().filter(|t| !t.trim().is_empty()) {
            None => (1000, Decimal::ONE),
            Some(f) => match n.evaluer_formule(f) {
                Ok(Valeur::Nombre(q)) if unites::vers_quantite(q).is_some() => (unites::vers_quantite(q).unwrap_or_default(), q),
                Ok(Valeur::Nombre(_)) => {
                    c.avertissements.push(tr!("Règle « {regle} » : la quantité est trop grande.", regle = r.nom));
                    continue;
                }
                _ => {
                    c.avertissements.push(tr!("Règle « {regle} » : la quantité ne donne pas un nombre.", regle = r.nom));
                    continue;
                }
            },
        };
        // La quantité exacte décide : 0,0004 par unité arrondi à 0 compte quand même sur une
        // ligne de 5 000 unités (audit : l'article disparaissait).
        if exacte <= Decimal::ZERO {
            continue;
        }
        let e = catalogue.evaluer(article)?;
        if e.sur_demande {
            c.avertissements.push(tr!("Règle « {regle} » : « {code} » est sur demande, son prix sera à indiquer sur sa ligne.", regle = r.nom, code = code));
        }
        let (code, designation, _) = infos(catalogue, article);
        let unite = sources.unite(article)?;
        c.nomenclature.push(LigneNomenclature {
            article_id: article,
            code: code.clone(),
            designation: designation.clone(),
            unite: unite.clone(),
            quantite,
            origine: format!("Règle « {} »", r.nom), // i18n-ignorer : donnée (figée dans la configuration de la ligne, pas affichée)
            ajout: true,
        });
        c.ajouter(Ajout {
            article_id: article,
            code,
            designation,
            unite,
            quantite,
            prix_unitaire: if e.sur_demande { 0 } else { e.prix_vente },
            regles: vec![r.nom.clone()],
            quantite_exacte: exacte,
        });
    }

    // 4. Sous-produits.
    let mut delai_enfants = 0;
    for liste in &n.enfants {
        for e in liste {
            let ce = chiffrer(e, sources)?;
            c.cout = c.cout.saturating_add(ce.cout);
            for eco in ce.eco {
                c.ajouter_eco(eco);
            }
            for a in ce.ajouts {
                c.ajouter(a);
            }
            delai_enfants = delai_enfants.max(ce.delai_jours);
            if let Some(b) = ce.base {
                c.options.push(LigneOption { libelle: e.libelle.clone(), montant: b });
            }
            c.options.extend(ce.options.into_iter().map(|o| LigneOption { libelle: format!("{} - {}", e.libelle, o.libelle), montant: o.montant }));
            c.nomenclature.extend(ce.nomenclature.into_iter().map(|l| LigneNomenclature { origine: format!("{} · {}", e.libelle, l.origine), ..l }));
            c.retires.extend(ce.retires);
            c.surcouts.extend(ce.surcouts);
            c.avertissements.extend(ce.avertissements);
            c.sur_demande |= ce.sur_demande;
        }
    }
    c.delai_jours += delai_enfants;

    // 5. Règles « ajuster le prix » (étape U3), par priorité : chacune ajoute un montant calculé
    //    (majoration hors standard, minimum, forfait…), lu dans le détail du prix sous son nom.
    if !c.sur_demande {
        let base = c.base.unwrap_or(0);
        let mut total = base.saturating_add(somme(c.options.iter().map(|o| o.montant)));
        for r in n.modele.regles.iter().filter(|r| r.action == ActionConfiguration::AjusterPrix) {
            let ctx = ContexteMontants { noeud: n, base, total, questions: &montants_questions };
            if let Some((libelle, montant)) = ajustement(r, &ctx, &mut c.avertissements) {
                c.options.push(LigneOption { libelle, montant });
                total = total.saturating_add(montant);
            }
        }
    }
    c.prix = c.base.unwrap_or(0).saturating_add(somme(c.options.iter().map(|o| o.montant)));
    // Les montants restent signés pour les nœuds parents ; le total ne compte que les filières
    // positives (une réponse de série remplacée ne rend jamais l'éco-contribution négative).
    c.eco_contribution = eco_positive(&c).iter().map(|e| e.montant).sum();
    Ok(c)
}

/// Prix d'un produit chiffré ramené à 0 s'il est négatif (ajustements signés, réponse de série
/// retirée…) : le message dit de combien (audit de l'assistant : une ligne partait négative).
pub fn plancher(c: &mut Chiffrage) -> Option<String> {
    if c.prix >= 0 || c.sur_demande {
        return None;
    }
    let negatif = c.prix;
    c.prix = 0;
    Some(tr!(
        "Le prix calculé était négatif ({montant} € HT) : il est compté 0 €. Revoyez les règles « Ajuster le prix » ou les prix des réponses.",
        montant = unites::prix(negatif).round_dp(2)
    ))
}

/// Éco-contribution par filière d'un produit chiffré : les montants d'une même filière se
/// compensent (une réponse de série remplacée se déduit même quand son barème a un autre code :
/// audit), seules les filières positives comptent.
pub fn eco_positive(c: &Chiffrage) -> Vec<EcoDetail> {
    let mut par_filiere: Vec<EcoDetail> = Vec::new();
    for e in &c.eco {
        match par_filiere.iter_mut().find(|x| x.filiere == e.filiere) {
            Some(x) => {
                // Le code et le libellé de la première ligne positive de la filière.
                if x.montant <= 0 && e.montant > 0 {
                    x.code = e.code.clone();
                    x.libelle = e.libelle.clone();
                }
                x.montant = x.montant.saturating_add(e.montant);
            }
            None => par_filiere.push(e.clone()),
        }
    }
    par_filiere.into_iter().filter(|e| e.montant > 0).collect()
}
