//! Chiffrage d'un produit configuré (étape C6) : prix catalogue HT unitaire, coût,
//! éco-contribution, délai, liste des articles (nomenclature) et plus-values par réponse.
//!
//! Prix = prix de base de l'article dans le contexte des réponses (grille largeur × hauteur…)
//! + barème de chaque réponse choisie qui n'est pas de série − barème de chaque réponse de
//! série remplacée + sous-produits. Les articles ajoutés par les règles (pose…) n'y sont pas :
//! sur une ligne de devis, ce sont des sous-lignes (étape C7a). Règles : docs/configurateur.md.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use super::etat::Noeud;
use super::modele::{ActionConfiguration, Reponse, TypeQuestion};
use crate::catalogue::calcul::{self, montant_ligne, prix_net, LigneComposition, Marge};
use crate::catalogue::evaluation::{Catalogue, EcoDetail};
use crate::catalogue::tarification::{self, Bareme, ContexteTarif};
use crate::catalogue::Nature;
use crate::error::Resultat;
use crate::expression::evaluation::Valeur;
use crate::expression::unites;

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
    fn eco_de(&mut self, catalogue: &Catalogue, article: i64, quantite: i64, signe: i64) -> Resultat<()> {
        for e in catalogue.eco_detail(article)? {
            self.ajouter_eco(EcoDetail { montant: signe * montant_ligne(e.montant, quantite, 0), ..e });
        }
        Ok(())
    }

    fn ajouter_eco(&mut self, e: EcoDetail) {
        match self.eco.iter_mut().find(|x| x.filiere == e.filiere && x.code == e.code) {
            Some(x) => x.montant += e.montant,
            None => self.eco.push(e),
        }
    }

    fn ajouter(&mut self, a: Ajout) {
        match self.ajouts.iter_mut().find(|x| x.article_id == a.article_id) {
            Some(x) => {
                x.quantite += a.quantite;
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
    fn article_par_code(&self, code: &str) -> Resultat<Option<i64>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM articles WHERE code = ?1 AND catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
                [code],
                |r| r.get(0),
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
fn prix_de_l_article(catalogue: &crate::catalogue::evaluation::Catalogue, article: i64, ctx: &ContexteTarif) -> Option<i64> {
    let a = catalogue.contexte(article, ctx.quantite);
    let c = ContexteTarif {
        article_code: a.article_code,
        article_designation: a.article_designation,
        article_famille: a.article_famille,
        article_familles: a.article_familles,
        article_nature: a.article_nature,
        article_proprietes: a.article_proprietes,
        ..ctx.clone()
    };
    let e = catalogue.evaluer(article).ok()?;
    let prix = (!e.sur_demande).then_some(e.prix_vente);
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

/// Quantité d'une réponse (formule) en millièmes ; vide : 1.
pub fn quantite_reponse(n: &Noeud, r: &Reponse) -> Result<i64, String> {
    let Some(f) = r.quantite.as_deref() else { return Ok(1000) };
    match n.evaluer_formule(f)? {
        Valeur::Nombre(q) if q >= rust_decimal::Decimal::ZERO => Ok(unites::vers_quantite(q).unwrap_or(0)),
        Valeur::Null => Ok(0),
        Valeur::Nombre(_) => Err("la quantité est négative".into()),
        autre => Err(format!("la quantité doit être un nombre ; ici {}", autre.nom_type())),
    }
}

fn montant_reponse(n: &Noeud, sources: &Sources, ctx: &ContexteTarif, q: &str, r: &Reponse, avertissements: &mut Vec<String>) -> MontantReponse {
    let catalogue = n.catalogue;
    let quantite = quantite_reponse(n, r).unwrap_or_else(|e| {
        avertissements.push(format!("« {q} », réponse « {} » : {e} (compté 1).", r.libelle));
        1000
    });
    let prix = if r.prix_article {
        let article = r.article_id.unwrap_or_default();
        prix_de_l_article(catalogue, article, ctx).unwrap_or_else(|| {
            avertissements.push(format!("« {q} », réponse « {} » : l'article est sur demande, compté 0 €.", r.libelle));
            0
        })
    } else {
        sources.valeur(r, ctx).unwrap_or(0)
    };
    let cout = r
        .article_id
        .and_then(|a| catalogue.cout_au_contexte(a, ctx).or_else(|| catalogue.evaluer(a).ok().map(|e| e.cout)))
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
        format!("{} × {}", r.libelle, super::texte::nombre_fr(unites::quantite(quantite)))
    }
}

fn codes_choisis(n: &Noeud, code: &str) -> Vec<String> {
    match n.valeurs.get(code) {
        Some(Valeur::Texte(c)) => vec![c.clone()],
        Some(Valeur::Liste(l)) => l.clone(),
        _ => Vec::new(),
    }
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
                        c.avertissements.push(format!("Composant « {code_c} », condition : {e}"));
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
                    c.avertissements.push(format!("« {code_c} » n'est pas un composant facultatif : il ne peut pas être retiré."));
                }
                let quantite = match formule.as_deref().filter(|t| !t.trim().is_empty()) {
                    None => quantite,
                    Some(f) => match n.evaluer_formule(f) {
                        Ok(Valeur::Nombre(q)) => unites::vers_quantite(q).unwrap_or(0),
                        Ok(_) | Err(_) => {
                            c.avertissements.push(format!("Quantité de « {code_c} » : la formule ne donne pas un nombre."));
                            quantite
                        }
                    },
                };
                if quantite <= 0 {
                    continue;
                }
                let e = catalogue.evaluer(composant)?;
                lignes.push(LigneComposition { cout: e.cout, prix: e.prix_vente, quantite, perte, sur_demande: e.sur_demande });
                nomenclature.push(LigneNomenclature {
                    article_id: composant,
                    code: code_c,
                    designation: designation_c,
                    unite: sources.unite(composant)?,
                    quantite: montant_ligne(1000, quantite, perte),
                    origine: "Composition".into(),
                });
            }
        } else {
            nomenclature.push(LigneNomenclature {
                article_id: article,
                code: code.clone(),
                designation: designation.clone(),
                unite: sources.unite(article)?,
                quantite: 1000,
                origine: "Article".into(),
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
        // Le meilleur barème de vente (grille sur les dimensions…) ou le prix de l'article :
        // le plus bas l'emporte.
        let bareme = tarification::meilleur_prix(catalogue.baremes(article), prix_article, &ctx).map(|b| prix_net(b.prix, b.remise));
        c.base = match (prix_article, bareme) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        c.sur_demande = c.base.is_none();
        c.cout = cout;
        c.eco_de(catalogue, article, 1000, 1)?;
        c.delai_jours = sources.delai(article)?;
        c.nomenclature = nomenclature;
    }

    // 2. Réponses : plus-values, moins-values des réponses de série remplacées, délais.
    for q in n.modele.questions.iter().filter(|q| q.type_question.est_choix() && n.visibles.contains(&q.code)) {
        let chemin = n.chemin_de(&q.code);
        let choisis = codes_choisis(n, &q.code);
        let choisies: Vec<&Reponse> = q.reponses.iter().filter(|r| choisis.iter().any(|x| x.eq_ignore_ascii_case(&r.code))).collect();
        let series: Vec<&Reponse> = q.reponses.iter().filter(|r| r.de_serie).collect();
        // Montants de chaque réponse (prix × quantité) : choisies, de série et vignettes.
        // Les avertissements (quantité, article sur demande) : ceux des réponses choisies.
        let mut montants: HashMap<String, MontantReponse> = HashMap::new();
        for r in &q.reponses {
            let mut avertis = Vec::new();
            montants.insert(r.code.clone(), montant_reponse(n, sources, &ctx, &q.libelle, r, &mut avertis));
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
        let reference: i64 = if q.type_question == TypeQuestion::ChoixUnique {
            choisies.first().filter(|r| r.de_serie).copied().or(series.first().copied()).map_or(0, valeur)
        } else {
            0
        };
        let mut surcouts = HashMap::new();
        for r in &q.reponses {
            if a_un_prix(r) || series.iter().any(|s| a_un_prix(s)) {
                surcouts.insert(r.code.clone(), if r.de_serie { 0 } else { valeur(r) - reference });
            }
        }
        if !surcouts.is_empty() {
            c.surcouts.insert(chemin.clone(), surcouts);
        }
        let montant: i64 = ajoutees.iter().map(|r| valeur(r)).sum::<i64>() - remplacees.iter().map(|r| valeur(r)).sum::<i64>();
        c.cout += ajoutees.iter().map(|r| cout_article(r)).sum::<i64>() - remplacees.iter().map(|r| cout_article(r)).sum::<i64>();
        // Éco-contribution des réponses chiffrées au prix de leur article, filière par filière.
        for (liste, signe) in [(&ajoutees, 1), (&remplacees, -1)] {
            for r in liste.iter().filter(|r| r.prix_article) {
                if let Some(a) = r.article_id {
                    c.eco_de(catalogue, a, montant_de(r).quantite, signe)?;
                }
            }
        }
        if !ajoutees.is_empty() || !remplacees.is_empty() {
            let mut libelle = format!(
                "{} : {}",
                q.libelle_devis.as_deref().unwrap_or(&q.libelle),
                choisies.iter().map(|r| libelle_quantite(r, montant_de(r).quantite)).collect::<Vec<_>>().join(", ")
            );
            if !remplacees.is_empty() {
                libelle.push_str(&format!(" (au lieu de {})", remplacees.iter().map(|r| r.libelle.as_str()).collect::<Vec<_>>().join(", ")));
            }
            // Une réponse sans prix (ni barème ni série remplacée) ne charge pas le détail.
            if montant != 0 || ajoutees.iter().chain(remplacees.iter()).any(|r| a_un_prix(r)) {
                c.options.push(LigneOption { libelle, montant });
            }
        }
        for r in &choisies {
            c.delai_jours += r.delai;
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
        let Some(article) = sources.article_par_code(code)? else {
            c.avertissements.push(format!("Règle « {} » : l'article « {code} » n'existe pas.", r.nom));
            continue;
        };
        let quantite = match r.expression.as_deref().filter(|t| !t.trim().is_empty()) {
            None => 1000,
            Some(f) => match n.evaluer_formule(f) {
                Ok(Valeur::Nombre(q)) => unites::vers_quantite(q).unwrap_or(0),
                _ => {
                    c.avertissements.push(format!("Règle « {} » : la quantité ne donne pas un nombre.", r.nom));
                    continue;
                }
            },
        };
        if quantite <= 0 {
            continue;
        }
        let e = catalogue.evaluer(article)?;
        if e.sur_demande {
            c.avertissements.push(format!("Règle « {} » : « {code} » est sur demande, son prix sera à indiquer sur sa ligne.", r.nom));
        }
        let (code, designation, _) = infos(catalogue, article);
        let unite = sources.unite(article)?;
        c.nomenclature.push(LigneNomenclature {
            article_id: article,
            code: code.clone(),
            designation: designation.clone(),
            unite: unite.clone(),
            quantite,
            origine: format!("Règle « {} »", r.nom),
        });
        c.ajouter(Ajout {
            article_id: article,
            code,
            designation,
            unite,
            quantite,
            prix_unitaire: if e.sur_demande { 0 } else { e.prix_vente },
            regles: vec![r.nom.clone()],
        });
    }

    // 4. Sous-produits.
    let mut delai_enfants = 0;
    for liste in &n.enfants {
        for e in liste {
            let ce = chiffrer(e, sources)?;
            c.cout += ce.cout;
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
    c.prix = c.base.unwrap_or(0) + c.options.iter().map(|o| o.montant).sum::<i64>();
    // Les montants restent signés pour les nœuds parents ; le total ne compte que les filières
    // positives (une réponse de série remplacée ne rend jamais l'éco-contribution négative).
    c.eco_contribution = c.eco.iter().map(|e| e.montant).filter(|m| *m > 0).sum();
    Ok(c)
}

/// Éco-contribution par filière d'un produit chiffré : seulement les montants positifs.
pub fn eco_positive(c: &Chiffrage) -> Vec<EcoDetail> {
    c.eco.iter().filter(|e| e.montant > 0).cloned().collect()
}
