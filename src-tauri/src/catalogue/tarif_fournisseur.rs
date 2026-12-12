//! Prix des articles des catalogues fournisseurs (étape C5a, docs/prix.md).
//!
//! Un article importé porte le prix public unitaire du fichier (`articles.prix_vente`), sans
//! réglage propre. Son coût et son prix de vente se calculent à la lecture :
//! - **remise fournisseur** : celle de la famille la plus proche en remontant l'arborescence
//!   du fournisseur, sinon celle du catalogue entier, sinon 0 (une remise de 0 % saisie arrête
//!   la remontée) ;
//! - **coût** = prix public × (1 − remise) ;
//! - **famille liée** : la plus proche en remontant, sinon celle du catalogue ; elle donne le
//!   mode de prix, le coefficient, la TVA et les comptes (avec ses familles parentes) ;
//! - **prix de vente** : le prix public (mode fixe, par défaut), ou coût × coefficient ;
//!   sans prix public, « prix sur demande ».

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use super::calcul::{self, Entree, Evaluation, Marge};
use super::heritage::Familles;
use super::ModePrix;
use crate::error::Resultat;

/// Garde-fou contre une boucle dans une arborescence.
const PROFONDEUR_MAX: usize = 16;

#[derive(Debug, Clone)]
struct FamilleFournisseur {
    code: String,
    parent: Option<i64>,
    nom: String,
    famille_liee: Option<i64>,
}

/// Ce qu'il faut savoir d'un article importé pour le prix.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArticleSource {
    pub catalogue_id: i64,
    pub famille_id: Option<i64>,
    /// Prix public unitaire HT (1/10 000 €) ; vide : prix sur demande.
    pub prix_public: Option<i64>,
    /// Taux de TVA lu dans le fichier.
    pub taux_tva_id: Option<i64>,
}

/// D'où vient la remise fournisseur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum OrigineRemise {
    Famille { id: i64, chemin: String },
    Catalogue,
    Aucune,
}

/// La famille du catalogue propre dont l'article prend les réglages, et d'où vient le lien.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilleLiee {
    pub id: i64,
    pub chemin: String,
    /// Famille du fournisseur qui porte le lien ; vide : le catalogue entier.
    pub depuis: Option<String>,
}

/// D'où vient le taux de TVA.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OrigineTva {
    FamilleLiee,
    Fichier,
    Aucune,
}

/// Prix d'un article importé, avec de quoi l'expliquer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrixFournisseur {
    pub prix_public: Option<i64>,
    /// Centièmes de %.
    pub remise: i64,
    pub origine_remise: OrigineRemise,
    pub cout: i64,
    pub mode: ModePrix,
    pub coefficient: Option<i64>,
    pub famille_liee: Option<FamilleLiee>,
    pub prix_vente: i64,
    pub sur_demande: bool,
    pub marge: Marge,
    pub taux_tva_id: Option<i64>,
    pub origine_tva: OrigineTva,
}

impl PrixFournisseur {
    /// L'évaluation au format du catalogue propre (composant d'un ouvrage, ligne de document).
    pub fn evaluation(&self) -> Evaluation {
        Evaluation { cout: self.cout, prix_vente: self.prix_vente, marge: self.marge, sur_demande: self.sur_demande, ..Default::default() }
    }
}

/// Famille liée d'un article importé (la plus proche en remontant, sinon celle du catalogue) ;
/// vide pour un article du catalogue propre. Remises clients et comptes la suivent.
pub fn famille_liee_de(conn: &Connection, article_id: i64) -> Resultat<Option<i64>> {
    let article: Option<(i64, Option<i64>)> = conn
        .query_row(
            "SELECT a.catalogue_id, a.famille_id FROM articles a JOIN catalogues c ON c.id = a.catalogue_id AND c.type = 'fournisseur'
              WHERE a.id = ?1",
            [article_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((catalogue, mut famille)) = article else { return Ok(None) };
    for _ in 0..PROFONDEUR_MAX {
        let Some(id) = famille else { break };
        let (parent, lien): (Option<i64>, Option<i64>) =
            conn.query_row("SELECT parent_id, famille_liee_id FROM familles_articles WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        if lien.is_some() {
            return Ok(lien);
        }
        famille = parent;
    }
    Ok(conn.query_row("SELECT famille_liee_id FROM catalogues WHERE id = ?1", [catalogue], |r| r.get(0))?)
}

/// Familles, remises et liens des catalogues fournisseurs demandés, et réglages du catalogue
/// propre : chargés une fois, pour évaluer autant d'articles que voulu.
#[derive(Debug, Clone, Default)]
pub struct TarifsFournisseurs {
    familles: HashMap<i64, FamilleFournisseur>,
    /// (catalogue, famille ou vide pour le catalogue entier) → remise.
    remises: HashMap<(i64, Option<i64>), i64>,
    /// Catalogue → sa famille liée.
    liens_catalogues: HashMap<i64, i64>,
    /// Familles du catalogue propre : nom et parent (chemins lisibles).
    propres_noms: HashMap<i64, (String, Option<i64>)>,
    propres: Familles,
}

impl TarifsFournisseurs {
    pub fn charger(conn: &Connection, catalogues: &[i64]) -> Resultat<Self> {
        let mut t = Self { propres: Familles::charger(conn)?, ..Default::default() };
        let mut stmt = conn.prepare(
            "SELECT id, nom, parent_id FROM familles_articles WHERE catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
        )?;
        t.propres_noms = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, (r.get::<_, String>(1)?, r.get::<_, Option<i64>>(2)?))))?
            .collect::<rusqlite::Result<_>>()?;
        for &catalogue in catalogues {
            let mut stmt = conn.prepare("SELECT id, parent_id, nom, famille_liee_id, code FROM familles_articles WHERE catalogue_id = ?1")?;
            for f in stmt.query_map([catalogue], |r| {
                Ok((r.get::<_, i64>(0)?, FamilleFournisseur { parent: r.get(1)?, nom: r.get(2)?, famille_liee: r.get(3)?, code: r.get(4)? }))
            })? {
                let (id, f) = f?;
                t.familles.insert(id, f);
            }
            let mut stmt = conn.prepare("SELECT famille_id, remise FROM remises_fournisseurs WHERE catalogue_id = ?1")?;
            for r in stmt.query_map([catalogue], |r| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, i64>(1)?)))? {
                let (famille, remise) = r?;
                t.remises.insert((catalogue, famille), remise);
            }
            let lien: Option<Option<i64>> =
                conn.query_row("SELECT famille_liee_id FROM catalogues WHERE id = ?1", [catalogue], |r| r.get(0)).optional()?;
            if let Some(Some(lien)) = lien {
                t.liens_catalogues.insert(catalogue, lien);
            }
        }
        Ok(t)
    }

    /// Familles du fournisseur, de la plus proche à la racine.
    fn chaine(&self, famille: Option<i64>) -> Vec<i64> {
        let mut chaine = Vec::new();
        let mut courante = famille;
        while let Some(id) = courante {
            if chaine.contains(&id) || chaine.len() >= PROFONDEUR_MAX {
                break;
            }
            let Some(f) = self.familles.get(&id) else { break };
            chaine.push(id);
            courante = f.parent;
        }
        chaine
    }

    /// « Chauffage › Chaudières » (famille d'un catalogue fournisseur).
    pub fn chemin(&self, famille: i64) -> String {
        let mut noms: Vec<&str> = self.chaine(Some(famille)).iter().filter_map(|id| self.familles.get(id)).map(|f| f.nom.as_str()).collect();
        noms.reverse();
        noms.join(" › ")
    }

    /// « Bois massif › Chêne » (famille du catalogue propre).
    pub fn chemin_propre(&self, famille: i64) -> String {
        let mut noms = Vec::new();
        let mut courante = Some(famille);
        while let Some(id) = courante {
            let Some((nom, parent)) = self.propres_noms.get(&id) else { break };
            if noms.len() >= PROFONDEUR_MAX {
                break;
            }
            noms.push(nom.as_str());
            courante = *parent;
        }
        noms.reverse();
        noms.join(" › ")
    }

    /// Remise fournisseur d'une famille : la plus proche en remontant, sinon le catalogue.
    pub fn remise(&self, catalogue: i64, famille: Option<i64>) -> (i64, OrigineRemise) {
        for id in self.chaine(famille) {
            if let Some(&r) = self.remises.get(&(catalogue, Some(id))) {
                return (r, OrigineRemise::Famille { id, chemin: self.chemin(id) });
            }
        }
        match self.remises.get(&(catalogue, None)) {
            Some(&r) => (r, OrigineRemise::Catalogue),
            None => (0, OrigineRemise::Aucune),
        }
    }

    /// Famille liée : la plus proche en remontant, sinon celle du catalogue.
    pub fn famille_liee(&self, catalogue: i64, famille: Option<i64>) -> Option<FamilleLiee> {
        for id in self.chaine(famille) {
            if let Some(lien) = self.familles.get(&id).and_then(|f| f.famille_liee) {
                return Some(FamilleLiee { id: lien, chemin: self.chemin_propre(lien), depuis: Some(self.chemin(id)) });
            }
        }
        self.liens_catalogues.get(&catalogue).map(|&lien| FamilleLiee { id: lien, chemin: self.chemin_propre(lien), depuis: None })
    }

    /// Codes des familles d'un article importé (`article.familles` des règles) : celles du
    /// fournisseur, puis la famille liée et ses parentes.
    pub fn codes_familles(&self, catalogue: i64, famille: Option<i64>) -> Vec<String> {
        let mut codes: Vec<String> = self.chaine(famille).iter().filter_map(|id| self.familles.get(id)).map(|f| f.code.clone()).collect();
        if let Some(lien) = self.famille_liee(catalogue, famille) {
            codes.extend(self.propres.codes(Some(lien.id)));
        }
        codes
    }

    /// Coût, prix de vente et TVA d'un article importé.
    pub fn evaluer(&self, a: &ArticleSource) -> PrixFournisseur {
        let (remise, origine_remise) = self.remise(a.catalogue_id, a.famille_id);
        let famille_liee = self.famille_liee(a.catalogue_id, a.famille_id);
        let lien = famille_liee.as_ref().map(|f| f.id);
        let reglages = self.propres.reglages(lien, None, None, None);
        let (mode, coefficient) = (reglages.mode, reglages.coefficient);
        let cout = a.prix_public.map(|p| calcul::prix_net(p, remise)).unwrap_or(0);
        // Sans prix public : prix sur demande, même au coefficient (pas de coût connu).
        let evaluation = match a.prix_public {
            Some(p) => calcul::evaluer(&Entree { prix_achat: Some(cout), mode, coefficient, prix_vente: Some(p), composants: Vec::new() }),
            None => calcul::evaluer(&Entree { prix_achat: Some(0), mode: ModePrix::Fixe, coefficient: None, prix_vente: None, composants: Vec::new() }),
        };
        let (taux_tva_id, origine_tva) = match (self.propres.taux_tva(lien), a.taux_tva_id) {
            (Some(t), _) => (Some(t), OrigineTva::FamilleLiee),
            (None, Some(t)) => (Some(t), OrigineTva::Fichier),
            (None, None) => (None, OrigineTva::Aucune),
        };
        PrixFournisseur {
            prix_public: a.prix_public,
            remise,
            origine_remise,
            cout: evaluation.cout,
            mode: if a.prix_public.is_some() { mode } else { ModePrix::Fixe },
            coefficient: if a.prix_public.is_some() { coefficient } else { None },
            famille_liee,
            prix_vente: evaluation.prix_vente,
            sur_demande: evaluation.sur_demande,
            marge: evaluation.marge,
            taux_tva_id,
            origine_tva,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    /// Fournisseur et catalogue « Scierie » (id 2), familles Bois › Feuillus › Chêne, famille
    /// propre « Bois massif » au coefficient 1,35 (et sa TVA 10 %), famille propre « Divers ».
    fn base() -> (Connection, i64, i64, i64, i64, i64) {
        let conn = ouvrir_en_memoire();
        let exec = |sql: &str| conn.execute(sql, []).unwrap_or_else(|e| panic!("{sql} : {e}"));
        exec("INSERT INTO fournisseurs (id, code, raison_sociale, compte_collectif) VALUES (1, 'FRS1', 'Scierie', '401')");
        exec("INSERT INTO catalogues (id, code, nom, type, fournisseur_id) VALUES (2, 'SCIERIE', 'Scierie', 'fournisseur', 1)");
        let t10: i64 = conn.query_row("SELECT id FROM taux_tva WHERE taux = 1000 ORDER BY id LIMIT 1", [], |r| r.get(0)).unwrap();
        exec(&format!("INSERT INTO familles_articles (id, catalogue_id, code, nom, mode_prix, coefficient, taux_tva_id) VALUES (10, 1, 'BOIS_MASSIF', 'Bois massif', 'coefficient', 1350, {t10})"));
        exec("INSERT INTO familles_articles (id, catalogue_id, code, nom, parent_id) VALUES (11, 1, 'DIVERS', 'Divers', NULL)");
        exec("INSERT INTO familles_articles (id, catalogue_id, code, nom) VALUES (20, 2, 'BOIS', 'Bois')");
        exec("INSERT INTO familles_articles (id, catalogue_id, code, nom, parent_id) VALUES (21, 2, 'BOIS/FEUIL', 'Feuillus', 20)");
        exec("INSERT INTO familles_articles (id, catalogue_id, code, nom, parent_id) VALUES (22, 2, 'BOIS/FEUIL/CHENE', 'Chêne', 21)");
        (conn, 2, 20, 21, 22, t10)
    }

    fn article(famille: Option<i64>, prix: Option<i64>) -> ArticleSource {
        ArticleSource { catalogue_id: 2, famille_id: famille, prix_public: prix, taux_tva_id: None }
    }

    #[test]
    fn remise_la_plus_proche_et_famille_liee() {
        let (conn, cat, bois, feuillus, chene, t10) = base();
        let charger = || TarifsFournisseurs::charger(&conn, &[cat]).unwrap();
        // Rien de réglé : prix public, sans remise, sans famille liée.
        let p = charger().evaluer(&article(Some(chene), Some(18_500_000)));
        assert_eq!((p.remise, p.cout, p.prix_vente, p.mode), (0, 18_500_000, 18_500_000, ModePrix::Fixe));
        assert_eq!((p.origine_remise, p.famille_liee, p.origine_tva), (OrigineRemise::Aucune, None, OrigineTva::Aucune));
        // Remise du catalogue, puis d'une famille parente : la plus proche l'emporte.
        conn.execute("INSERT INTO remises_fournisseurs (catalogue_id, famille_id, remise) VALUES (2, NULL, 1000)", []).unwrap();
        assert_eq!(charger().evaluer(&article(Some(chene), Some(18_500_000))).origine_remise, OrigineRemise::Catalogue);
        conn.execute(&format!("INSERT INTO remises_fournisseurs (catalogue_id, famille_id, remise) VALUES (2, {feuillus}, 3000)"), []).unwrap();
        let p = charger().evaluer(&article(Some(chene), Some(18_500_000)));
        assert_eq!((p.remise, p.cout), (3000, 12_950_000));
        assert_eq!(p.origine_remise, OrigineRemise::Famille { id: feuillus, chemin: "Bois › Feuillus".into() });
        // Une remise de 0 % sur la famille arrête la remontée.
        conn.execute(&format!("INSERT INTO remises_fournisseurs (catalogue_id, famille_id, remise) VALUES (2, {chene}, 0)"), []).unwrap();
        assert_eq!(charger().evaluer(&article(Some(chene), Some(18_500_000))).remise, 0);
        conn.execute(&format!("DELETE FROM remises_fournisseurs WHERE famille_id = {chene}"), []).unwrap();
        // Famille liée sur « Feuillus » : coût × 1,35 et TVA de la famille propre.
        conn.execute(&format!("UPDATE familles_articles SET famille_liee_id = 10 WHERE id = {feuillus}"), []).unwrap();
        let p = charger().evaluer(&article(Some(chene), Some(18_500_000)));
        assert_eq!((p.mode, p.coefficient, p.prix_vente), (ModePrix::Coefficient, Some(1350), 17_482_500), "1 295,00 € × 1,35 = 1 748,25 €");
        assert_eq!(p.famille_liee, Some(FamilleLiee { id: 10, chemin: "Bois massif".into(), depuis: Some("Bois › Feuillus".into()) }));
        assert_eq!((p.taux_tva_id, p.origine_tva), (Some(t10), OrigineTva::FamilleLiee));
        // Sans famille : la famille liée du catalogue ; la TVA du fichier quand le lien n'en a pas.
        conn.execute("UPDATE catalogues SET famille_liee_id = 11 WHERE id = 2", []).unwrap();
        let t20: i64 = conn.query_row("SELECT id FROM taux_tva WHERE taux = 2000 ORDER BY id LIMIT 1", [], |r| r.get(0)).unwrap();
        let p = charger().evaluer(&ArticleSource { taux_tva_id: Some(t20), ..article(None, Some(100_000)) });
        assert_eq!(p.famille_liee.map(|f| (f.id, f.depuis)), Some((11, None)));
        assert_eq!((p.mode, p.prix_vente, p.cout, p.origine_tva), (ModePrix::Fixe, 100_000, 90_000, OrigineTva::Fichier));
        // Codes des familles : fournisseur puis famille liée ; même résultat par requête.
        let t = charger();
        assert_eq!(t.codes_familles(cat, Some(chene)), ["BOIS/FEUIL/CHENE", "BOIS/FEUIL", "BOIS", "BOIS_MASSIF"]);
        let unite: i64 = conn.query_row("SELECT id FROM unites ORDER BY id LIMIT 1", [], |r| r.get(0)).unwrap();
        conn.execute(&format!("INSERT INTO articles (id, catalogue_id, code, designation, nature, unite_id, famille_id) VALUES (900, 2, 'CHE', 'Chêne', 'fourniture', {unite}, {chene})"), []).unwrap();
        conn.execute(&format!("INSERT INTO articles (id, catalogue_id, code, designation, nature, unite_id, famille_id) VALUES (901, 2, 'SAP', 'Sapin', 'fourniture', {unite}, {bois})"), []).unwrap();
        assert_eq!(famille_liee_de(&conn, 900).unwrap(), Some(10));
        assert_eq!(famille_liee_de(&conn, 901).unwrap(), Some(11), "celle du catalogue");
    }

    #[test]
    fn sans_prix_public_sur_demande() {
        let (conn, cat, _, feuillus, chene, _) = base();
        conn.execute(&format!("UPDATE familles_articles SET famille_liee_id = 10 WHERE id = {feuillus}"), []).unwrap();
        let t = TarifsFournisseurs::charger(&conn, &[cat]).unwrap();
        let p = t.evaluer(&article(Some(chene), None));
        assert!(p.sur_demande);
        assert_eq!((p.prix_vente, p.cout, p.mode, p.coefficient), (0, 0, ModePrix::Fixe, None), "même au coefficient");

    }
}
