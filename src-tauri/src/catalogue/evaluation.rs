//! Évaluation du catalogue : coût et prix de vente de base de chaque article, ouvrages
//! imbriqués compris. Rien n'est stocké : tout est recalculé à la lecture, si bien qu'un
//! ouvrage suit toujours les prix de ses composants.
//!
//! Réglages hérités des familles (mode, coefficient) ; coût dans l'ordre : barème d'achat
//! en vigueur à la date, sinon prix d'achat (qui suit le fournisseur principal), sinon,
//! pour un ouvrage, la somme des composants. Les barèmes de vente (promotions, prix par
//! quantité) ne changent pas le prix de base : ils jouent dans `prix::proposer`.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};

use super::calcul::{self, montant_ligne, Entree, Evaluation, LigneComposition};
use super::heritage::Familles;
use super::tarif_fournisseur::{ArticleSource, PrixFournisseur, TarifsFournisseurs};
use super::tarification::{self, Bareme, ContexteTarif};
use super::{ModePrix, Nature};
use crate::tr;
use crate::error::{AppError, Resultat};
use crate::expression::evaluation::Valeur;
use crate::expression::{unites, Expression};

/// Éco-contribution d'une filière : montant (de la ligne du barème ou de l'article), ou formule.
#[derive(Debug, Clone)]
struct EcoBrute {
    filiere: String,
    /// Ligne du barème : code et libellé.
    code: Option<String>,
    libelle: Option<String>,
    montant: Option<i64>,
    expression: Option<String>,
}

/// Éco-contribution d'un article, par filière, pour une sous-ligne de document.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EcoDetail {
    /// Filière (ameublement, pmcb, deee, autre) ; `composants` pour la somme des composants.
    pub filiere: String,
    pub code: Option<String>,
    pub libelle: Option<String>,
    /// 1/10 000 € HT par unité, plus de 0.
    pub montant: i64,
}

/// Niveaux d'ouvrages imbriqués permis (un ouvrage dans un ouvrage dans un ouvrage…).
pub const PROFONDEUR_MAX: usize = 8;

#[derive(Debug, Clone)]
struct ArticleBrut {
    code: String,
    designation: String,
    nature: Nature,
    famille_id: Option<i64>,
    prix_achat: Option<i64>,
    /// Vide : celui de la famille.
    mode: Option<ModePrix>,
    coefficient: Option<i64>,
    prix_vente: Option<i64>,
}

/// Article d'un catalogue fournisseur chargé avec le catalogue propre (composant d'un ouvrage,
/// ligne de document) : évalué par `TarifsFournisseurs`, sans barème ni propriété.
#[derive(Debug, Clone)]
struct ArticleFournisseurCharge {
    code: String,
    designation: String,
    prix: PrixFournisseur,
    /// Familles du fournisseur puis famille liée et ses parentes (`article.familles`).
    familles: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct ComposantBrut {
    pub article_id: i64,
    pub quantite: i64,
    pub perte: i64,
}

/// Le catalogue chargé en mémoire, prêt à être évalué.
pub struct Catalogue {
    articles: HashMap<i64, ArticleBrut>,
    composants: HashMap<i64, Vec<ComposantBrut>>,
    familles: Familles,
    baremes: HashMap<i64, Vec<Bareme>>,
    /// Valeurs des propriétés, par article puis code.
    proprietes: HashMap<i64, HashMap<String, Valeur>>,
    /// Éco-contribution par article, une ligne par filière (dans l'ordre des filières).
    eco: HashMap<i64, Vec<EcoBrute>>,
    /// Date des barèmes d'achat (AAAA-MM-JJ).
    date: String,
    /// Articles des catalogues fournisseurs utilisés (étape C5b).
    fournisseurs: HashMap<i64, ArticleFournisseurCharge>,
}

impl Catalogue {
    /// Catalogue au jour d'aujourd'hui.
    pub fn charger(conn: &Connection) -> Resultat<Self> {
        let aujourdhui: String = conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?;
        Self::charger_au(conn, &aujourdhui)
    }

    /// Catalogue à une date (barèmes d'achat en vigueur ce jour-là).
    pub fn charger_au(conn: &Connection, date: &str) -> Resultat<Self> {
        let mut stmt = conn.prepare(&format!(
            "SELECT id, code, nature, prix_achat, {}, coefficient, prix_vente, famille_id, designation FROM articles
              WHERE catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
            super::mode_prix_sql("")
        ))?;
        let articles = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    ArticleBrut {
                        code: r.get(1)?,
                        nature: r.get(2)?,
                        prix_achat: r.get(3)?,
                        mode: r.get(4)?,
                        coefficient: r.get(5)?,
                        prix_vente: r.get(6)?,
                        famille_id: r.get(7)?,
                        designation: r.get(8)?,
                    },
                ))
            })?
            .collect::<rusqlite::Result<HashMap<_, _>>>()?;
        let mut stmt = conn.prepare("SELECT ouvrage_id, article_id, quantite, perte FROM articles_composants ORDER BY ouvrage_id, ordre, id")?;
        let mut composants: HashMap<i64, Vec<ComposantBrut>> = HashMap::new();
        let lignes = stmt.query_map([], |r| {
            Ok((r.get::<_, i64>(0)?, ComposantBrut { article_id: r.get(1)?, quantite: r.get(2)?, perte: r.get(3)? }))
        })?;
        for ligne in lignes {
            let (ouvrage, composant) = ligne?;
            composants.entry(ouvrage).or_default().push(composant);
        }
        let mut eco: HashMap<i64, Vec<EcoBrute>> = HashMap::new();
        let mut stmt = conn.prepare(
            "SELECT ae.article_id, coalesce(e.montant, ae.montant), ae.expression_montant, ae.filiere, e.code, e.libelle
               FROM articles_eco_contributions ae LEFT JOIN eco_contributions e ON e.id = ae.eco_contribution_id
              ORDER BY ae.article_id, ae.filiere",
        )?;
        for l in stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                EcoBrute { montant: r.get(1)?, expression: r.get(2)?, filiere: r.get(3)?, code: r.get(4)?, libelle: r.get(5)? },
            ))
        })? {
            let (article, ligne) = l?;
            eco.entry(article).or_default().push(ligne);
        }
        let mut catalogue = Self {
            articles,
            composants,
            familles: Familles::charger(conn)?,
            baremes: tarification::charger(conn, None)?,
            proprietes: super::proprietes::valeurs_des_articles(conn)?,
            eco,
            date: date.to_string(),
            fournisseurs: HashMap::new(),
        };
        // Articles des catalogues fournisseurs entrant dans des ouvrages.
        let composants: Vec<i64> = conn
            .prepare(
                "SELECT DISTINCT c.article_id FROM articles_composants c
                   JOIN articles a ON a.id = c.article_id JOIN catalogues k ON k.id = a.catalogue_id AND k.type = 'fournisseur'",
            )?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        catalogue.ajouter_fournisseurs(conn, &composants)?;
        Ok(catalogue)
    }

    /// Charge des articles de catalogues fournisseurs (lignes d'un document) pour les évaluer
    /// avec le catalogue propre ; les autres identifiants sont ignorés.
    pub fn ajouter_fournisseurs(&mut self, conn: &Connection, ids: &[i64]) -> Resultat<()> {
        let mut lus: Vec<(i64, ArticleSource, String, String)> = Vec::new();
        let mut stmt = conn.prepare(
            "SELECT a.catalogue_id, a.famille_id, a.prix_vente, a.taux_tva_id, a.code, a.designation
               FROM articles a JOIN catalogues c ON c.id = a.catalogue_id AND c.type = 'fournisseur' WHERE a.id = ?1",
        )?;
        for &id in ids {
            if self.articles.contains_key(&id) || self.fournisseurs.contains_key(&id) || lus.iter().any(|(x, ..)| *x == id) {
                continue;
            }
            let ligne = stmt
                .query_row([id], |r| {
                    Ok((
                        ArticleSource { catalogue_id: r.get(0)?, famille_id: r.get(1)?, prix_public: r.get(2)?, taux_tva_id: r.get(3)? },
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                    ))
                })
                .optional()?;
            if let Some((source, code, designation)) = ligne {
                lus.push((id, source, code, designation));
            }
        }
        if lus.is_empty() {
            return Ok(());
        }
        let mut catalogues: Vec<i64> = lus.iter().map(|(_, s, ..)| s.catalogue_id).collect();
        catalogues.sort_unstable();
        catalogues.dedup();
        let tarifs = TarifsFournisseurs::charger(conn, &catalogues)?;
        for (id, source, code, designation) in lus {
            let familles = tarifs.codes_familles(source.catalogue_id, source.famille_id);
            self.fournisseurs.insert(id, ArticleFournisseurCharge { code, designation, prix: tarifs.evaluer(&source), familles });
        }
        Ok(())
    }

    /// Taux de TVA d'un article : le sien, sinon celui de sa famille ; un article importé prend
    /// celui de sa famille liée, sinon celui du fichier.
    pub fn taux_tva_article(&self, id: i64, taux_propre: Option<i64>, famille: Option<i64>) -> Option<i64> {
        match self.fournisseurs.get(&id) {
            Some(f) => f.prix.taux_tva_id,
            None => taux_propre.or_else(|| self.familles.taux_tva(famille)),
        }
    }

    /// Éco-contribution de l'article pour une sous-ligne de document : une entrée par filière
    /// (montant plus de 0) ; en « somme des composants », une seule, celle des composants.
    pub fn eco_detail(&self, article_id: i64) -> Resultat<Vec<EcoDetail>> {
        Ok(self.eco_detail_au(article_id, None)?.0)
    }

    /// Comme `eco_detail`, les formules lisant les réponses d'une configuration (audit : elles
    /// valaient 0 € sur un produit configuré) ; et les filières dont la formule ne donne rien.
    pub fn eco_detail_au(
        &self,
        article_id: i64,
        reponses: Option<&std::collections::HashMap<String, crate::expression::Valeur>>,
    ) -> Resultat<(Vec<EcoDetail>, Vec<String>)> {
        let Some(a) = self.articles.get(&article_id) else { return Ok((Vec::new(), Vec::new())) };
        let mode = self.familles.reglages(a.famille_id, a.mode, a.coefficient, None).mode;
        if mode == ModePrix::Composants {
            let montant = self.evaluer(article_id)?.eco_contribution;
            return Ok(((montant > 0).then(|| EcoDetail { filiere: "composants".into(), code: None, libelle: None, montant }).into_iter().collect(), Vec::new()));
        }
        let montants = self.eco_lignes_avec(article_id, reponses);
        let lignes = self.eco.get(&article_id).map(Vec::as_slice).unwrap_or(&[]);
        let echecs = lignes.iter().zip(&montants).filter(|(l, m)| l.expression.is_some() && m.is_none()).map(|(l, _)| l.filiere.clone()).collect();
        Ok((
            lignes
                .iter()
                .zip(montants)
                .filter_map(|(l, m)| {
                    m.filter(|m| *m > 0).map(|montant| EcoDetail { filiere: l.filiere.clone(), code: l.code.clone(), libelle: l.libelle.clone(), montant })
                })
                .collect(),
            echecs,
        ))
    }

    /// Montant de chaque ligne d'éco-contribution de l'article (1/10 000 € par unité) ; vide
    /// quand la formule ne donne pas de valeur.
    pub fn eco_lignes(&self, article_id: i64) -> Vec<Option<i64>> {
        self.eco_lignes_avec(article_id, None)
    }

    fn eco_lignes_avec(&self, article_id: i64, reponses: Option<&std::collections::HashMap<String, crate::expression::Valeur>>) -> Vec<Option<i64>> {
        let mut ctx = self.contexte(article_id, 1000);
        if let Some(r) = reponses {
            ctx.reponses = r.clone();
        }
        self.eco
            .get(&article_id)
            .map(|lignes| {
                lignes
                    .iter()
                    .map(|l| match (&l.expression, l.montant) {
                        (Some(e), _) => Expression::analyser(e)
                            .and_then(|e| e.nombre(&ctx))
                            .ok()
                            .and_then(unites::vers_prix)
                            .filter(|m| *m >= 0),
                        (None, m) => m,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Barèmes de l'article (vente et achat).
    pub fn baremes(&self, article_id: i64) -> &[Bareme] {
        self.baremes.get(&article_id).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn familles(&self) -> &Familles {
        &self.familles
    }

    /// Contexte des grilles pour l'article (quantité 1 sans client, à la date du catalogue).
    pub fn contexte(&self, article_id: i64, quantite: i64) -> ContexteTarif {
        if let Some(f) = self.fournisseurs.get(&article_id) {
            return ContexteTarif {
                date: self.date.clone(),
                quantite,
                article_code: Some(f.code.clone()),
                article_designation: Some(f.designation.clone()),
                article_famille: f.familles.first().cloned(),
                article_familles: f.familles.clone(),
                article_nature: Some(Nature::Fourniture.as_str().to_string()),
                ..Default::default()
            };
        }
        let a = self.articles.get(&article_id);
        let familles = self.familles.codes(a.and_then(|a| a.famille_id));
        ContexteTarif {
            date: self.date.clone(),
            quantite,
            article_code: a.map(|a| a.code.clone()),
            article_designation: a.map(|a| a.designation.clone()),
            article_famille: familles.first().cloned(),
            article_familles: familles,
            article_nature: a.map(|a| a.nature.as_str().to_string()),
            article_proprietes: self.proprietes.get(&article_id).cloned().unwrap_or_default(),
            ..Default::default()
        }
    }

    /// Remplace les barèmes d'un article (ceux figés par une version publiée de son modèle de
    /// configuration, étape U2).
    pub fn remplacer_baremes(&mut self, article_id: i64, baremes: Vec<Bareme>) {
        self.baremes.insert(article_id, baremes);
    }

    /// Le coût de l'article vient-il d'un barème d'achat ?
    pub fn cout_par_bareme(&self, article_id: i64) -> bool {
        let Some(a) = self.articles.get(&article_id) else { return false };
        a.nature != Nature::Ouvrage
            && tarification::cout_achat(self.baremes(article_id), a.prix_achat.unwrap_or(0), &self.contexte(article_id, 1000)).is_some()
    }

    /// Composants d'un ouvrage, dans l'ordre de saisie.
    /// Coût d'un article simple dans un contexte (produit configuré, étape C6) : barème
    /// d'achat qui s'applique (une grille peut lire les dimensions), sinon prix d'achat.
    pub fn cout_au_contexte(&self, id: i64, ctx: &ContexteTarif) -> Option<i64> {
        let a = self.articles.get(&id)?;
        // Ouvrage ou kit : pas de prix d'achat propre, son coût vient de sa composition
        // (`evaluer`) ; 0 le sous-estimait (audit de l'assistant).
        if a.prix_achat.is_none() && !self.composants(id).is_empty() {
            return None;
        }
        let achat = a.prix_achat.unwrap_or(0);
        Some(tarification::cout_achat(self.baremes(id), achat, ctx).unwrap_or(achat))
    }

    /// Mode de prix d'un article du catalogue propre (celui de sa famille s'il n'en a pas).
    pub fn mode_prix(&self, id: i64) -> Option<ModePrix> {
        let a = self.articles.get(&id)?;
        Some(self.familles.reglages(a.famille_id, a.mode, a.coefficient, None).mode)
    }

    /// Code, désignation et nature d'un article chargé.
    /// Valeurs des propriétés d'un article du catalogue propre (réponses du configurateur).
    pub fn proprietes_de(&self, id: i64) -> Option<&HashMap<String, Valeur>> {
        self.proprietes.get(&id)
    }

    pub fn infos(&self, id: i64) -> Option<(String, String, Nature)> {
        if let Some(f) = self.fournisseurs.get(&id) {
            return Some((f.code.clone(), f.designation.clone(), Nature::Fourniture));
        }
        self.articles.get(&id).map(|a| (a.code.clone(), a.designation.clone(), a.nature))
    }

    /// Entrée du calcul d'un article du catalogue propre avec une composition donnée (produit
    /// configuré, étape C6) : réglages hérités, coût d'achat dans le contexte.
    pub fn entree_configuree(&self, id: i64, composants: Vec<LigneComposition>, ctx: &ContexteTarif) -> Option<Entree> {
        let a = self.articles.get(&id)?;
        let reglages = self.familles.reglages(a.famille_id, a.mode, a.coefficient, None);
        let prix_achat = (a.nature != Nature::Ouvrage).then(|| self.cout_au_contexte(id, ctx).unwrap_or(0));
        Some(Entree { prix_achat, mode: reglages.mode, coefficient: reglages.coefficient, prix_vente: a.prix_vente, composants })
    }

    pub fn composants(&self, ouvrage: i64) -> &[ComposantBrut] {
        self.composants.get(&ouvrage).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Évalue tout le catalogue ; échoue sur une composition circulaire ou trop profonde.
    pub fn evaluer_tout(&self) -> Resultat<HashMap<i64, Evaluation>> {
        let mut memo = HashMap::new();
        for &id in self.articles.keys() {
            self.evaluer_avec(id, &mut memo, &mut Vec::new())?;
        }
        Ok(memo.into_iter().map(|(id, (e, _))| (id, e)).collect())
    }

    pub fn evaluer(&self, id: i64) -> Resultat<Evaluation> {
        Ok(self.evaluer_avec(id, &mut HashMap::new(), &mut Vec::new())?.0)
    }

    /// Évaluation et niveau d'imbrication (0 pour un article simple, 1 pour un ouvrage
    /// d'articles simples, puis 1 de plus que son composant le plus profond).
    fn evaluer_avec(
        &self,
        id: i64,
        memo: &mut HashMap<i64, (Evaluation, usize)>,
        pile: &mut Vec<i64>,
    ) -> Resultat<(Evaluation, usize)> {
        if let Some(e) = memo.get(&id) {
            return Ok(e.clone());
        }
        // Article d'un catalogue fournisseur : évalué à part, sans composant.
        if let Some(f) = self.fournisseurs.get(&id) {
            let e = (f.prix.evaluation(), 0);
            memo.insert(id, e.clone());
            return Ok(e);
        }
        let article = self
            .articles
            .get(&id)
            .ok_or_else(|| AppError::validation("composants", tr!("Un composant n'existe pas ou plus.")))?;
        if pile.contains(&id) {
            let mut codes: Vec<&str> = pile.iter().skip_while(|&&p| p != id).map(|p| self.articles[p].code.as_str()).collect();
            codes.push(&article.code);
            return Err(AppError::validation(
                "composants",
                tr!("Composition circulaire : {codes}. Un ouvrage ne peut pas se contenir lui-même.", codes = codes.join(" → ")),
            ));
        }
        pile.push(id);
        let mut lignes = Vec::new();
        let mut niveau = 0;
        let mut eco_composants = 0;
        if article.nature == Nature::Ouvrage {
            niveau = 1;
            for c in self.composants(id) {
                let (e, n) = self.evaluer_avec(c.article_id, memo, pile)?;
                niveau = niveau.max(n + 1);
                eco_composants += montant_ligne(e.eco_contribution, c.quantite, c.perte);
                lignes.push(LigneComposition {
                    cout: e.cout,
                    prix: e.prix_vente,
                    quantite: c.quantite,
                    perte: c.perte,
                    sur_demande: e.sur_demande,
                });
            }
        }
        pile.pop();
        if niveau > PROFONDEUR_MAX {
            return Err(AppError::validation(
                "composants",
                tr!("Trop de niveaux d'ouvrages imbriqués dans « {code} » ({maximum} au plus).", code = article.code, maximum = PROFONDEUR_MAX),
            ));
        }
        let reglages = self.familles.reglages(article.famille_id, article.mode, article.coefficient, None);
        let prix_achat = (article.nature != Nature::Ouvrage).then(|| {
            let achat = article.prix_achat.unwrap_or(0);
            tarification::cout_achat(self.baremes(id), achat, &self.contexte(id, 1000)).unwrap_or(achat)
        });
        let mut evaluation = calcul::evaluer(&Entree {
            prix_achat,
            mode: reglages.mode,
            coefficient: reglages.coefficient,
            prix_vente: article.prix_vente,
            composants: lignes,
        });
        // Éco-contribution : celle des composants (× quantité × perte) en « somme des
        // composants », sinon celle de l'article ; hors prix et hors marge.
        evaluation.eco_contribution = if reglages.mode == ModePrix::Composants {
            eco_composants
        } else {
            self.eco_lignes(id).into_iter().flatten().sum()
        };
        memo.insert(id, (evaluation.clone(), niveau));
        Ok((evaluation, niveau))
    }
}
